"""Tests of scripts/viewer_server.py: validation, storage and the HTTP behaviour (standard library only).

The analysis binary is replaced by a small shell script, so the tests need neither docling-pdf nor the network.
Run: python3 -m unittest discover -s tests -p "test_*.py"
"""
from __future__ import annotations

import http.client
import importlib.util
import os
import stat
import sys
import tempfile
import threading
import unittest
import unittest.mock
from http.server import ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
_spec = importlib.util.spec_from_file_location("viewer_server", ROOT / "scripts" / "viewer_server.py")
vs = importlib.util.module_from_spec(_spec)
sys.modules["viewer_server"] = vs
_spec.loader.exec_module(vs)  # type: ignore[union-attr]

PDF = b"%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF\n"
BOUNDARY = "XBOUNDARYX"

# A fake dpdf-demo: `fake demo <pdf> --out <dir>` writes <ts>_report.html the way the real one does.
FAKE_DEMO = """#!/bin/sh
[ "$1" = "demo" ] || exit 2
out="$4"
case "$2" in *password*) exit 3 ;; *broken*) echo "boom" >&2; exit 1 ;; *slow*) sleep 5 ;; esac
mkdir -p "$out"
ts=$(date -u +%Y%m%d_%H%M%S)
echo "<html><body>Rust demo, generated $ts</body></html>" > "$out/${ts}_report.html"
echo '{}' > "$out/${ts}_doc.json"
echo "analysed $2"
"""


def multipart(filename: str | None, data: bytes, field: str = "file") -> tuple[bytes, str]:
    """A multipart/form-data body with one file part, and its Content-Type."""
    name = f'; filename="{filename}"' if filename is not None else ""
    body = (
        f"--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{field}\"{name}\r\n"
        "Content-Type: application/pdf\r\n\r\n"
    ).encode() + data + f"\r\n--{BOUNDARY}--\r\n".encode()
    return body, f"multipart/form-data; boundary={BOUNDARY}"


class HelperTests(unittest.TestCase):
    def test_safe_name_keeps_only_safe_characters_and_the_pdf_extension(self) -> None:
        self.assertEqual(vs.safe_name("report.pdf"), "report.pdf")
        self.assertEqual(vs.safe_name("My Report (final).PDF"), "My_Report_final.pdf")
        self.assertEqual(vs.safe_name("../../etc/passwd.pdf"), "passwd.pdf")
        self.assertEqual(vs.safe_name("C:\\dir\\scan 1.pdf"), "scan_1.pdf")
        self.assertEqual(vs.safe_name("..pdf.pdf"), "pdf.pdf")
        self.assertEqual(vs.safe_name("....pdf"), "document.pdf")
        self.assertLessEqual(len(vs.safe_name("a" * 500 + ".pdf")), 84)

    def test_safe_name_refuses_other_types(self) -> None:
        for bad in ("a.exe", "a.pdf.sh", "pdf", "", "a.pdf ", "a.html"):
            with self.subTest(bad=bad), self.assertRaises(vs.UploadError) as ctx:
                vs.safe_name(bad)
            self.assertEqual(ctx.exception.status, 415)

    def test_check_pdf_needs_a_header_near_the_start(self) -> None:
        vs.check_pdf(PDF)
        vs.check_pdf(b"junk\n" + PDF)
        for bad, status in ((b"", 400), (b"<html>", 415), (b"x" * 5000 + PDF, 415)):
            with self.subTest(bad=bad[:8]), self.assertRaises(vs.UploadError) as ctx:
                vs.check_pdf(bad)
            self.assertEqual(ctx.exception.status, status)

    def test_parse_upload_returns_name_and_exact_bytes(self) -> None:
        data = PDF + bytes(range(256)) + b"\r\n--not-the-boundary\r\n"
        body, ctype = multipart("a b.pdf", data)
        self.assertEqual(vs.parse_upload(ctype, body), ("a b.pdf", data))

    def test_parse_upload_rejects_malformed_requests(self) -> None:
        body, ctype = multipart("a.pdf", PDF)
        cases = {
            "not multipart": ("application/x-www-form-urlencoded", b"file=1"),
            "no boundary": ("multipart/form-data", body),
            "wrong field": multipart("a.pdf", PDF, field="other")[::-1],
            "no file chosen": multipart(None, b"")[::-1],
            "garbage": (ctype, b"this is not multipart"),
        }
        for label, (ctype_, body_) in cases.items():
            with self.subTest(label), self.assertRaises(vs.UploadError) as ctx:
                vs.parse_upload(ctype_, body_)
            self.assertEqual(ctx.exception.status, 400)

    def test_timestamp_is_utc(self) -> None:
        self.assertEqual(vs.timestamp(0), "19700101_000000")


class StorageTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.cfg = vs.Config(root=Path(self.tmp.name))

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def test_store_upload_writes_a_private_file_in_a_private_folder(self) -> None:
        path = vs.store_upload(self.cfg, "../x y.pdf", PDF, now=0)
        self.assertEqual(path, self.cfg.uploads / "19700101_000000_x_y.pdf")
        self.assertEqual(path.read_bytes(), PDF)
        self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o600)
        self.assertEqual(stat.S_IMODE(self.cfg.uploads.stat().st_mode), 0o700)
        self.assertEqual(path.parent, self.cfg.uploads)

    def test_store_upload_never_overwrites(self) -> None:
        first = vs.store_upload(self.cfg, "a.pdf", b"%PDF-1", now=0)
        second = vs.store_upload(self.cfg, "a.pdf", b"%PDF-2", now=0)
        self.assertNotEqual(first, second)
        self.assertEqual(first.read_bytes(), b"%PDF-1")
        self.assertEqual(second.name, "19700101_000000_a_2.pdf")

    def test_find_demo_prefers_the_configured_binary(self) -> None:
        self.assertIsNone(self.cfg.find_demo())
        build = self.cfg.root / "cpp" / "build"
        build.mkdir(parents=True)
        cpp = build / "dpdf-demo"
        cpp.write_text(FAKE_DEMO)
        cpp.chmod(0o755)
        self.assertEqual(self.cfg.find_demo(), cpp)
        other = self.cfg.root / "other"
        other.write_text(FAKE_DEMO)
        other.chmod(0o755)
        self.cfg.demo_bin = other
        self.assertEqual(self.cfg.find_demo(), other)

    def test_config_from_env_reads_limits_and_ignores_empty_values(self) -> None:
        cfg = vs.config_from_env({"APP_PORT": "9000", "VIEWER_MAX_UPLOAD_MB": "2.5", "VIEWER_TIMEOUT_S": "7"})
        self.assertEqual((cfg.host, cfg.port, cfg.max_bytes, cfg.timeout_s), ("127.0.0.1", 9000, 2621440, 7))
        cfg = vs.config_from_env({"APP_PORT": "", "VIEWER_DEMO_BIN": "bin/x"})
        self.assertEqual(cfg.port, 8765)
        self.assertEqual(cfg.demo_bin, vs.ROOT / "bin/x")

    def test_result_page_escapes_everything_it_shows(self) -> None:
        page = vs.result_page(vs.Result(False, "<b>t</b>", "a&b", report='x"><script>.html', log="<img src=x>")).decode()
        self.assertNotIn("<b>", page)
        self.assertNotIn("<script>", page)
        self.assertNotIn("<img", page)
        self.assertIn("&lt;b&gt;t&lt;/b&gt;", page)
        self.assertIn("%22%3E%3Cscript%3E.html", page)


class ServerTests(unittest.TestCase):
    """A real server on a free port, with a fake analysis binary."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.tmp = tempfile.TemporaryDirectory()
        root = Path(cls.tmp.name)
        (root / "scripts").mkdir()
        (root / "scripts" / "make_index.sh").write_text(
            '#!/bin/sh\nprintf "<html><body>index of %s</body></html>" "$1" > "$1/index.html"\n')
        fake = root / "fake-demo"
        fake.write_text(FAKE_DEMO)
        fake.chmod(0o755)
        cls.cfg = vs.Config(root=root, host="127.0.0.1", max_bytes=200_000, timeout_s=2, demo_bin=fake)
        cls.cfg.output.mkdir()
        (cls.cfg.output / "index.html").write_text("<html><body>landing page</body></html>")
        (cls.cfg.output / "20260101_000000_report.html").write_text("<html>report</html>")
        (cls.cfg.output / ".secret").write_text("hidden")
        (cls.cfg.output / "sub").mkdir()
        cls.server = ThreadingHTTPServer(("127.0.0.1", 0), vs.make_handler(cls.cfg))
        cls.cfg.port = cls.server.server_address[1]
        cls.thread = threading.Thread(target=cls.server.serve_forever, daemon=True)
        cls.thread.start()

    @classmethod
    def tearDownClass(cls) -> None:
        cls.server.shutdown()
        cls.server.server_close()
        cls.tmp.cleanup()

    def request(self, method: str, path: str, body: bytes | None = None, headers: dict[str, str] | None = None):
        conn = http.client.HTTPConnection("127.0.0.1", self.cfg.port, timeout=20)
        hdrs = {"Host": f"127.0.0.1:{self.cfg.port}"}
        hdrs.update(headers or {})
        conn.request(method, path, body=body, headers=hdrs)
        response = conn.getresponse()
        data = response.read()
        conn.close()
        return response.status, data, response

    def upload(self, filename: str | None, data: bytes, **extra: str):
        body, ctype = multipart(filename, data)
        return self.request("POST", "/upload", body, {"Content-Type": ctype, **extra})

    # -- GET --
    def test_root_serves_the_landing_page_not_a_listing(self) -> None:
        status, body, response = self.request("GET", "/")
        self.assertEqual(status, 200)
        self.assertTrue(b"landing page" in body or b"index of" in body, body)  # an upload may have rebuilt it
        self.assertNotIn(b"Directory listing", body)
        self.assertEqual(response.getheader("X-Content-Type-Options"), "nosniff")
        # no-referrer would make browsers post the upload form with "Origin: null", which is refused
        self.assertEqual(response.getheader("Referrer-Policy"), "same-origin")

    def test_origin_null_is_refused_but_the_real_origin_is_accepted(self) -> None:
        status, _, _ = self.upload("a.pdf", PDF, Origin="null")
        self.assertEqual(status, 403)
        status, _, _ = self.upload("a.pdf", PDF, Origin=f"http://127.0.0.1:{self.cfg.port}")
        self.assertNotEqual(status, 403)

    def test_files_of_output_are_served(self) -> None:
        status, body, _ = self.request("GET", "/20260101_000000_report.html")
        self.assertEqual((status, body), (200, b"<html>report</html>"))

    def test_directories_dot_files_and_traversal_are_refused(self) -> None:
        for path in ("/sub/", "/sub", "/.secret", "/%2e%2e/scripts/make_index.sh", "/../scripts/viewer_server.py",
                     "/missing.html"):
            with self.subTest(path=path):
                status, body, _ = self.request("GET", path)
                self.assertEqual(status, 404)
                self.assertNotIn(b"hidden", body)
                self.assertNotIn(b"make_index", body)

    def test_a_foreign_host_header_is_refused(self) -> None:
        status, _, _ = self.request("GET", "/", headers={"Host": "evil.example:80"})
        self.assertEqual(status, 403)

    # -- POST --
    def test_a_pdf_is_stored_processed_and_reported(self) -> None:
        status, body, _ = self.upload("My Doc.pdf", PDF)
        self.assertEqual(status, 200, body)
        self.assertIn(b"Upload processed", body)
        self.assertIn(b"Open the new report", body)
        stored = list(self.cfg.uploads.glob("*_My_Doc.pdf"))
        self.assertEqual(len(stored), 1)
        self.assertEqual(stored[0].read_bytes(), PDF)
        reports = sorted(self.cfg.output.glob("*_report.html"))
        self.assertGreaterEqual(len(reports), 2)
        self.assertIn(b"index of", (self.cfg.output / "index.html").read_bytes())  # the list was rebuilt

    def test_wrong_type_by_name_or_by_content_is_refused_and_not_stored(self) -> None:
        before = set(self.cfg.uploads.glob("*")) if self.cfg.uploads.exists() else set()
        for name, data in (("virus.exe", PDF), ("fake.pdf", b"<html>not a pdf</html>"), ("empty.pdf", b"")):
            with self.subTest(name=name):
                status, body, _ = self.upload(name, data)
                self.assertIn(status, (400, 415))
                self.assertIn(b"Upload refused", body)
        after = set(self.cfg.uploads.glob("*")) if self.cfg.uploads.exists() else set()
        self.assertEqual(before, after)

    def test_a_file_over_the_limit_is_refused(self) -> None:
        status, body, _ = self.upload("big.pdf", PDF + b"0" * 300_000)
        self.assertEqual(status, 413)
        self.assertIn(b"larger than the limit", body)

    def test_a_missing_content_length_is_refused(self) -> None:
        conn = http.client.HTTPConnection("127.0.0.1", self.cfg.port, timeout=10)
        conn.putrequest("POST", "/upload", skip_host=True)
        conn.putheader("Host", f"127.0.0.1:{self.cfg.port}")
        conn.putheader("Content-Type", f"multipart/form-data; boundary={BOUNDARY}")
        conn.endheaders()
        self.assertEqual(conn.getresponse().status, 411)
        conn.close()

    def test_a_cross_site_post_is_refused_and_not_stored(self) -> None:
        before = len(list(self.cfg.uploads.glob("*"))) if self.cfg.uploads.exists() else 0
        status, _, _ = self.upload("a.pdf", PDF, Origin="http://evil.example")
        self.assertEqual(status, 403)
        status, _, _ = self.upload("a.pdf", PDF, Host="evil.example:80")
        self.assertEqual(status, 403)
        after = len(list(self.cfg.uploads.glob("*"))) if self.cfg.uploads.exists() else 0
        self.assertEqual(before, after)

    def test_other_post_addresses_are_not_found(self) -> None:
        status, _, _ = self.request("POST", "/elsewhere", b"x", {"Content-Length": "1"})
        self.assertEqual(status, 404)

    def test_analysis_failures_are_reported_to_the_user(self) -> None:
        cases = {"password.pdf": b"The PDF is password protected", "broken.pdf": b"could not be processed",
                 "slow.pdf": b"took too long"}
        for name, expected in cases.items():
            with self.subTest(name=name):
                status, body, _ = self.upload(name, PDF)
                self.assertEqual(status, 422)
                self.assertIn(expected, body)

    def test_a_missing_binary_still_stores_the_file(self) -> None:
        saved = self.cfg.demo_bin
        self.cfg.demo_bin = self.cfg.root / "does-not-exist"
        try:
            with unittest.mock.patch.object(vs.Config, "find_demo", return_value=None):
                status, body, _ = self.upload("kept.pdf", PDF)
        finally:
            self.cfg.demo_bin = saved
        self.assertEqual(status, 422)
        self.assertIn(b"No dpdf-demo binary", body)
        self.assertEqual(len(list(self.cfg.uploads.glob("*_kept.pdf"))), 1)


if __name__ == "__main__":
    unittest.main()
