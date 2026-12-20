#!/usr/bin/env python3
"""Local viewer server: serves output/ and accepts PDF uploads (standard library only).

GET  /          output/index.html, the landing page written by scripts/make_index.sh
GET  /<file>    any file of output/ (reports, JSON, CSV, PNG); no directory listings, no dot files
POST /upload    one PDF in a multipart form field "file": validated, stored in input/uploads/,
                processed by `dpdf-demo demo <pdf>`, and answered with a result page

Security: bound to APP_HOST only; the Host and Origin headers must match (DNS rebinding, cross-site posts);
size limit; file name reduced to [A-Za-z0-9._-]; the content must start with %PDF-; files are written with
mode 0600 into a 0700 folder, never executed, and never served (only output/ is served).

Configuration comes from the environment (see .env.example): APP_HOST, APP_PORT, VIEWER_MAX_UPLOAD_MB,
VIEWER_TIMEOUT_S and VIEWER_DEMO_BIN.
"""
from __future__ import annotations

import argparse
import email.parser
import email.policy
import html
import os
import re
import subprocess
import sys
import threading
import time
from dataclasses import dataclass, field
from http import HTTPStatus
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import urllib.parse
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parent.parent
FIELD_NAME = "file"
MULTIPART_OVERHEAD = 64 * 1024  # headers and boundaries around the file in the request body
PDF_HEADER_WINDOW = 1024  # the PDF specification allows a little junk before "%PDF-"


class UploadError(Exception):
    """A request that is refused; carries the HTTP status and a message for the user."""

    def __init__(self, status: int, message: str) -> None:
        super().__init__(message)
        self.status = status
        self.message = message


@dataclass
class Config:
    root: Path = ROOT
    host: str = "127.0.0.1"
    port: int = 8765
    max_bytes: int = 50 * 1024 * 1024
    timeout_s: int = 300
    demo_bin: Path | None = None
    output: Path = field(init=False)
    uploads: Path = field(init=False)

    def __post_init__(self) -> None:
        self.output = self.root / "output"
        self.uploads = self.root / "input" / "uploads"

    def allowed_hosts(self) -> set[str]:
        names = {self.host, "localhost", "127.0.0.1"}
        return {f"{n}:{self.port}" for n in names}

    def find_demo(self) -> Path | None:
        """The configured binary, else the C++ build, else the Rust debug build."""
        for candidate in (self.demo_bin, self.root / "cpp/build/dpdf-demo", self.root / "rust/target/debug/dpdf-demo"):
            if candidate and candidate.is_file() and os.access(candidate, os.X_OK):
                return candidate
        return None


def timestamp(now: float | None = None) -> str:
    """YYYYmmdd_HHMMSS in UTC, like the demos."""
    return time.strftime("%Y%m%d_%H%M%S", time.gmtime(now))


def safe_name(raw: str) -> str:
    """A file name that is safe to store: no folders, only [A-Za-z0-9._-], always ending in .pdf."""
    base = re.split(r"[\\/]", raw or "")[-1]
    stem, dot, ext = base.rpartition(".")
    if not dot or ext.lower() != "pdf":
        raise UploadError(HTTPStatus.UNSUPPORTED_MEDIA_TYPE, "Only .pdf files are accepted.")
    stem = re.sub(r"[^A-Za-z0-9._-]+", "_", stem).strip("._-")[:80] or "document"
    return f"{stem}.pdf"


def check_pdf(data: bytes) -> None:
    """The content must look like a PDF, whatever the name says."""
    if not data:
        raise UploadError(HTTPStatus.BAD_REQUEST, "The file is empty.")
    if b"%PDF-" not in data[:PDF_HEADER_WINDOW]:
        raise UploadError(HTTPStatus.UNSUPPORTED_MEDIA_TYPE, "The file is not a PDF (no %PDF- header).")


def parse_upload(content_type: str, body: bytes) -> tuple[str, bytes]:
    """The (file name, content) of the form field "file" of a multipart/form-data body."""
    if not content_type.lower().startswith("multipart/form-data") or "boundary=" not in content_type.lower():
        raise UploadError(HTTPStatus.BAD_REQUEST, "The request is not a multipart form upload.")
    raw = b"MIME-Version: 1.0\r\nContent-Type: " + content_type.encode("latin-1", "replace") + b"\r\n\r\n" + body
    try:
        message = email.parser.BytesParser(policy=email.policy.HTTP).parsebytes(raw)
        parts = list(message.iter_parts()) if message.is_multipart() else []
    except Exception as exc:  # the parser reports many kinds of malformed input
        raise UploadError(HTTPStatus.BAD_REQUEST, "The upload could not be read.") from exc
    for part in parts:
        if part.get_param("name", header="content-disposition") == FIELD_NAME:
            filename = part.get_filename()
            if not filename:
                raise UploadError(HTTPStatus.BAD_REQUEST, "Choose a PDF file first.")
            payload = part.get_payload(decode=True)
            return filename, payload if isinstance(payload, bytes) else b""
    raise UploadError(HTTPStatus.BAD_REQUEST, "The form has no file field.")


def store_upload(cfg: Config, filename: str, data: bytes, now: float | None = None) -> Path:
    """Write the upload to input/uploads/<timestamp>_<name>.pdf (mode 0600), never overwriting a file."""
    cfg.uploads.mkdir(mode=0o700, parents=True, exist_ok=True)
    stem = f"{timestamp(now)}_{safe_name(filename)[:-4]}"
    for n in range(1, 1000):
        path = cfg.uploads / (f"{stem}.pdf" if n == 1 else f"{stem}_{n}.pdf")
        try:
            fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        except FileExistsError:
            continue
        with os.fdopen(fd, "wb") as handle:
            handle.write(data)
        return path
    raise UploadError(HTTPStatus.INTERNAL_SERVER_ERROR, "Could not find a free file name.")


# One analysis at a time: the demos write timestamped files and the landing page is rebuilt afterwards.
_PROCESS_LOCK = threading.Lock()


@dataclass
class Result:
    """What happened to an upload; rendered as the answer page."""

    ok: bool
    title: str
    detail: str
    report: str | None = None  # file name of the new report in output/
    log: str = ""


def rebuild_index(cfg: Config) -> None:
    """Refresh output/index.html so the new run shows up in the run list."""
    script = cfg.root / "scripts" / "make_index.sh"
    subprocess.run(["bash", str(script), str(cfg.output)], check=True, capture_output=True, timeout=60)


def find_report(output: Path, before: set[str]) -> str | None:
    """The newest report.html that did not exist before the run."""
    fresh = sorted(p.name for p in output.glob("*_report.html") if p.name not in before)
    return fresh[-1] if fresh else None


def process_pdf(cfg: Config, pdf: Path) -> Result:
    """Run `dpdf-demo demo <pdf>` on the stored upload, then refresh the landing page."""
    binary = cfg.find_demo()
    if binary is None:
        return Result(False, "Stored, but not processed", "No dpdf-demo binary found. Build one with "
                      "scripts/run_demos.sh, then process the file again.")
    cfg.output.mkdir(parents=True, exist_ok=True)
    with _PROCESS_LOCK:
        before = {p.name for p in cfg.output.glob("*_report.html")}
        command = [str(binary), "demo", str(pdf), "--out", str(cfg.output)]
        try:
            done = subprocess.run(command, capture_output=True, text=True, timeout=cfg.timeout_s, cwd=cfg.root,
                                  check=False)
        except subprocess.TimeoutExpired:
            return Result(False, "Processing took too long", f"The analysis was stopped after {cfg.timeout_s} s.")
        log = (done.stdout + done.stderr)[-4000:]
        report = find_report(cfg.output, before)
        try:
            rebuild_index(cfg)
        except (subprocess.SubprocessError, OSError):
            log += "\n(the landing page could not be refreshed)"
    if done.returncode == 3:
        return Result(False, "The PDF is password protected", "docling-pdf cannot open it without the password.",
                      log=log)
    if done.returncode != 0 or report is None:
        return Result(False, "The PDF could not be processed", "docling-pdf reported an error for this file.",
                      report=report, log=log)
    return Result(True, "Upload processed", f"{pdf.name} was analysed.", report=report, log=log)


# ---- pages ---------------------------------------------------------------------------------------------------

PAGE_STYLE = (
    "body{margin:0;font:17.5px/1.5 system-ui,-apple-system,'Segoe UI',sans-serif;color:#161616;background:#f4f4f4}"
    "main{max-width:760px;margin:40px auto;background:#fff;border-left:4px solid %s;padding:24px 28px}"
    "h1{margin:0 0 8px;font-size:25px}a{color:#0f62fe}pre{background:#f4f4f4;padding:10px;overflow:auto;"
    "font-size:15px;max-height:260px}code{background:#ececec;padding:0 4px;border-radius:3px}"
)


def result_page(result: Result) -> bytes:
    """A small static page for the answer of an upload; every dynamic value is escaped."""
    colour = "#24a148" if result.ok else "#da1e28"
    # The page is shown inside the viewer pane: the report link stays in the pane, the list link reloads the page.
    refresh = '<a href="/" target="_top">Refresh the run list</a>'
    if result.report:
        href = "/" + urllib.parse.quote(result.report)
        links = f'<p><a href="{html.escape(href, quote=True)}">Open the new report</a> &middot; {refresh}</p>'
    else:
        links = f"<p>{refresh}</p>"
    log = f"<details><summary>Details</summary><pre>{html.escape(result.log)}</pre></details>" if result.log else ""
    page = (
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">"
        "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\">"
        f"<title>{html.escape(result.title)}</title><style>{PAGE_STYLE % colour}</style></head><body><main>"
        f"<h1>{html.escape(result.title)}</h1><p>{html.escape(result.detail)}</p>{links}{log}</main></body></html>"
    )
    return page.encode("utf-8")


def error_page(error: UploadError) -> bytes:
    return result_page(Result(False, "Upload refused", error.message))


# ---- HTTP handler --------------------------------------------------------------------------------------------


def make_handler(cfg: Config) -> type[SimpleHTTPRequestHandler]:
    """A request handler bound to one configuration."""

    class Handler(SimpleHTTPRequestHandler):
        server_version = "dpdf-viewer"
        sys_version = ""

        def __init__(self, *args: object, **kwargs: object) -> None:
            super().__init__(*args, directory=str(cfg.output), **kwargs)  # type: ignore[arg-type]

        # -- helpers --
        def end_headers(self) -> None:
            """Every response, static files included, gets the same hardening headers."""
            self.send_header("X-Content-Type-Options", "nosniff")
            # same-origin, not no-referrer: with no-referrer browsers post forms with "Origin: null", which the
            # same-origin check must (and does) refuse.
            self.send_header("Referrer-Policy", "same-origin")
            self.send_header("Cache-Control", "no-store")
            super().end_headers()

        def _send(self, status: int, body: bytes, content_type: str = "text/html; charset=utf-8") -> None:
            self.send_response(status)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def _same_origin(self) -> bool:
            """Host (and Origin when sent) must be this server: blocks DNS rebinding and cross-site posts."""
            if self.headers.get("Host", "") not in cfg.allowed_hosts():
                return False
            origin = self.headers.get("Origin")
            return origin is None or urlsplit(origin).netloc in cfg.allowed_hosts()

        def log_message(self, fmt: str, *args: object) -> None:  # one line per request, no client names
            sys.stderr.write("%s %s\n" % (self.log_date_time_string(), fmt % args))

        # -- GET: only files of output/, never a listing or a dot file --
        def do_GET(self) -> None:  # noqa: N802 (name fixed by the base class)
            if not self._same_origin():
                self._send(HTTPStatus.FORBIDDEN, result_page(Result(False, "Forbidden", "Unexpected Host header.")))
                return
            path = urllib.parse.unquote(urlsplit(self.path).path)
            if any(part.startswith(".") for part in path.split("/") if part):
                self._send(HTTPStatus.NOT_FOUND, result_page(Result(False, "Not found", "No such file.")))
                return
            if path == "/":
                self.path = "/index.html"
            target = Path(self.translate_path(self.path))
            if target.is_dir() or not target.is_file():
                self._send(HTTPStatus.NOT_FOUND, result_page(Result(False, "Not found", "No such file.")))
                return
            super().do_GET()

        # -- POST /upload --
        def do_POST(self) -> None:  # noqa: N802
            if urlsplit(self.path).path != "/upload":
                self._send(HTTPStatus.NOT_FOUND, result_page(Result(False, "Not found", "No such address.")))
                return
            if not self._same_origin():
                self._send(HTTPStatus.FORBIDDEN, result_page(Result(False, "Forbidden", "Cross-site request refused.")))
                return
            try:
                result = self._handle_upload()
            except UploadError as error:
                self._send(error.status, error_page(error))
                return
            self._send(HTTPStatus.OK if result.ok else HTTPStatus.UNPROCESSABLE_ENTITY, result_page(result))

        def _handle_upload(self) -> Result:
            length_text = self.headers.get("Content-Length", "")
            if not length_text.isdigit():
                raise UploadError(HTTPStatus.LENGTH_REQUIRED, "The request has no valid Content-Length.")
            length = int(length_text)
            if length > cfg.max_bytes + MULTIPART_OVERHEAD:
                raise UploadError(HTTPStatus.REQUEST_ENTITY_TOO_LARGE,
                                  f"The file is larger than the limit of {cfg.max_bytes // (1024 * 1024)} MB.")
            body = self.rfile.read(length)
            filename, data = parse_upload(self.headers.get("Content-Type", ""), body)
            if len(data) > cfg.max_bytes:
                raise UploadError(HTTPStatus.REQUEST_ENTITY_TOO_LARGE,
                                  f"The file is larger than the limit of {cfg.max_bytes // (1024 * 1024)} MB.")
            safe_name(filename)  # file type by name
            check_pdf(data)  # file type by content
            stored = store_upload(cfg, filename, data)
            return process_pdf(cfg, stored)

    return Handler


def config_from_env(env: dict[str, str] | None = None) -> Config:
    """Read the settings from the environment (the scripts export them from .env)."""
    env = dict(os.environ) if env is None else env
    demo = env.get("VIEWER_DEMO_BIN", "").strip()
    return Config(
        host=env.get("APP_HOST", "127.0.0.1") or "127.0.0.1",
        port=int(env.get("APP_PORT", "8765") or "8765"),
        max_bytes=int(float(env.get("VIEWER_MAX_UPLOAD_MB", "50") or "50") * 1024 * 1024),
        timeout_s=int(env.get("VIEWER_TIMEOUT_S", "300") or "300"),
        demo_bin=(ROOT / demo if demo and not os.path.isabs(demo) else Path(demo)) if demo else None,
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Serve output/ and accept PDF uploads on APP_HOST:APP_PORT.")
    parser.add_argument("--host", help="bind address (default: APP_HOST or 127.0.0.1)")
    parser.add_argument("--port", type=int, help="port (default: APP_PORT or 8765)")
    args = parser.parse_args(argv)
    cfg = config_from_env()
    if args.host:
        cfg.host = args.host
    if args.port:
        cfg.port = args.port
    if cfg.port == 5000:
        print("error: port 5000 is reserved for AirDrop on macOS", file=sys.stderr)
        return 1
    cfg.output.mkdir(parents=True, exist_ok=True)
    server = ThreadingHTTPServer((cfg.host, cfg.port), make_handler(cfg))
    print(f"serving {cfg.output} on http://{cfg.host}:{cfg.port} (uploads: {cfg.max_bytes // (1024 * 1024)} MB max)",
          flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
