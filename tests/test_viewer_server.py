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
