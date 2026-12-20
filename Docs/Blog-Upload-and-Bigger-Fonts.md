# Drop a PDF, Get a Report: Adding Secure Uploads and Bigger Text to a Local docling-pdf Viewer

*How a Python-standard-library server, a hash-pinned landing page and a 1.25× font change turned a command-line demo into a click-and-see tool, and why a Git badge that said "30" was a false alarm.*

**Reading time:** about 9 minutes · **Audience:** developers, reviewers and anyone who has to use the tool

---

## Introduction: the demo that needed a terminal

The docling-pdf demo analyses PDF files with the docling-pdf library. It exists twice, as a C++20 program and as a Rust program, with the same command line and the same output files: JSON, CSV, PNG page images and an HTML report.

It worked, but using it was awkward. To analyse a PDF you copied the file into `input/` and ran `scripts/run_demos.sh`. To read the result you served `output/` with `python3 -m http.server`. That server could only show files. Nothing in the browser let you hand it a new one.

Two small changes fixed that:

1. **Upload.** Choose a PDF on the landing page, press **Upload and analyse**, and a few seconds later the report opens next to the form.
2. **Larger text.** Every font in the reports and on the landing page is 25 % bigger.

A third topic came up along the way. After a push, the editor's Source Control icon showed **30 pending changes**, while `git status` said the working tree was clean. Both were right. The last section explains why.

This post combines the user's view (the functional description) with the developer's view (the technical specification). Read it top to bottom, or jump to the part you need.

| | Before | After |
|---|---|---|
| Getting a PDF analysed | Copy to `input/`, run `scripts/run_demos.sh` | Choose the file in the browser (the script route still works) |
| Viewer server | `python3 -m http.server`, files only | `scripts/viewer_server.py`, files and uploads |
| Report body text | 16 px browser default | 20 px |
| Where uploads go | – | `input/uploads/`, private, never overwritten |
| Third-party Python packages | – | **0** |

---

## The big picture

The viewer has five parts, and only the server runs for a long time.

```mermaid
flowchart LR
    B[Browser<br/>landing page + report pane] -->|1 POST /upload| S[viewer_server.py<br/>Python standard library]
    S -->|2 store, mode 0600| U[(input/uploads/)]
    S -->|3 run, with time limit| D[dpdf-demo<br/>C++ build, else Rust]
    D -->|4 JSON, CSV, PNG, HTML| O[(output/)]
    S -->|5 rebuild| M[make_index.sh]
    M --> O
    S -->|6 result page| B
    O -->|GET files| B
```

One rule shapes the design: **the server never executes uploaded content.** It stores the file, then starts the demo binary on it as a separate process with a time limit. If the PDF library crashes or hangs, the server reports a failure and keeps running.

Only `output/` is ever served. `input/uploads/` can never be fetched back through the server.

---

## The landing page: three panes, no framework

Start the viewer with `scripts/start.sh` and open the address it prints. By default that is `http://127.0.0.1:8765`.

The page is plain HTML with its own styles. It makes no requests to other sites. It has three parts:

- **A. Upload form.** Pick a PDF and press the button. A status line explains what is happening.
- **B. Run list.** Every report, newest first, labelled *C++ demo* or *Rust demo*. Each entry opens in the pane, opens in a new tab, or expands to the JSON, CSV and PNG files of that run.
- **C. Viewer pane.** Shows the selected report or the answer to an upload. Inside a report you can switch the word, line, shape, image and table boxes on and off.

The landing page is a static file written by `scripts/make_index.sh`. This keeps it simple: no build step, it works offline, and it works with scripts disabled. The form itself needs no JavaScript, because `action`, `method`, `enctype`, `required` and `accept` are all plain HTML. The form's `target="viewer"` sends the answer into the pane, so the run list stays visible.

---

## What happens when you upload a PDF

### The journey, in plain words

1. You choose a `.pdf` file. A small script in the page checks the name and size at once, so a wrong file never leaves the browser.
2. The server checks that the request really comes from its own page and that the size is within the limit.
3. It checks the file again **by content**. A real PDF contains `%PDF-` near the start. The name alone is never trusted.
4. The file is saved as `input/uploads/<UTC timestamp>_<name>.pdf`.
5. `dpdf-demo demo` writes the JSON, CSV, PNG and HTML files to `output/`.
6. The landing page is rebuilt, and the pane shows a result card with a link to the new report.

### Ten gates, in a fixed order

Technically, a `POST /upload` passes ten gates. The cheap checks run **before** the body is read, so a refused request costs almost nothing.

| Gate | Check | Refusal |
|---|---|---|
| 1 | Path is `/upload` | 404 |
| 2 | `Host` and `Origin` match this server | 403 |
| 3 | `Content-Length` present, all digits | 411 |
| 4 | `Content-Length` ≤ limit + 64 KB | 413 |
| 5 | Multipart body, field `file`, a file name | 400 |
| 6 | The file itself ≤ limit | 413 |
| 7 | Name ends in `.pdf` | 415 |
| 8 | Not empty, `%PDF-` in the first 1 KB | 400 / 415 |
| 9 | Store the file | – |
| 10 | Run the analysis | 422 on failure |

Gates 1 to 8 store nothing. The code reads in the same order as the table: each step either raises an `UploadError` or returns.

### What you see in each case

| Situation | Result in the pane | Status | Saved? |
|---|---|---|---|
| Valid PDF | Green card **Upload processed**, with *Open the new report* and *Refresh the run list* | 200 | Yes |
| Not a PDF (name or content) | Red card, "Only .pdf files are accepted" | 415 | No |
| Over the size limit | Red card, "larger than the limit of 50 MB" | 413 | No |
| Empty file or no file | Red card, "The file is empty" / "Choose a PDF file first" | 400 | No |
| Request from another site | Red card **Forbidden** | 403 | No |
| Password-protected PDF | "docling-pdf cannot open it without the password" | 422 | Yes |
| Analysis too slow | "stopped after 300 s" | 422 | Yes |
| No `dpdf-demo` built yet | **Stored, but not processed**, with the build command | 422 | Yes |

A file that is a valid PDF but can't be analysed is kept, so it isn't lost. You can process it again once the problem is fixed.

> **Why doesn't the run list update by itself?** The landing page is static. The new report is in `output/` immediately and opens from the result card. Press **Refresh the run list** to reload the page and see it in the list.

---

## Security: a localhost tool that still takes files seriously

The server is meant for one person on one computer. It still accepts files and starts a process, so every threat has a control and every control has a test.

| Threat | Control |
|---|---|
| A website reaching your server through a hostile DNS name (DNS rebinding) | `Host` must be `host`, `localhost` or `127.0.0.1`, each with the port |
| Another web page posting a form to your server | `Origin`, when sent, must be this server. `Origin: null` is refused |
| Memory exhaustion | Declared length checked before reading, hard cap of limit + 64 KB, then the content limit |
| Path traversal in the name (`../../x.pdf`) | Only the last path part is kept, then `[A-Za-z0-9._-]`, at most 80 characters, always `.pdf`. That example becomes `x.pdf` |
| A harmful file renamed to `.pdf` | `%PDF-` must appear in the first 1024 bytes. The file is stored and read by docling-pdf, never run, never served back |
| Overwriting or reading other users' files | `O_CREAT\|O_EXCL`, mode `0600`, folder `0700`, numeric suffix on a clash |
| Reading uploads, dot files or the project through GET | Only `output/` is served. No directory listing. Any dot path part gives 404 |
| Script injection through names or messages | Every dynamic value is HTML-escaped. Result pages carry `default-src 'none'` |
| Command injection | The command is an argument list with no shell. The path is the generated safe name |
| Runaway analysis | `VIEWER_TIMEOUT_S` limit, one analysis at a time |
| Inline script abuse on the landing page | CSP `script-src 'sha256-…'`: only the one known script runs |

A few implementation details are worth showing.

**Safe names.** The name is never used as given:

```python
def safe_name(raw: str) -> str:
    base = re.split(r"[\\/]", raw or "")[-1]
    stem, dot, ext = base.rpartition(".")
    if not dot or ext.lower() != "pdf":
        raise UploadError(HTTPStatus.UNSUPPORTED_MEDIA_TYPE, "Only .pdf files are accepted.")
    stem = re.sub(r"[^A-Za-z0-9._-]+", "_", stem).strip("._-")[:80] or "document"
    return f"{stem}.pdf"
```

**Multipart parsing without `cgi`.** The `cgi` module is removed in Python 3.13, and a hand-written boundary scanner is a bug risk. The server prefixes the body with a synthetic header block and hands it to `email.parser.BytesParser` with the HTTP policy. That returns the exact bytes of each part, and any parser exception becomes a 400.

**Atomic, private storage.** `O_CREAT|O_EXCL` makes file creation atomic. Two uploads with the same name in the same second can't both win, and the second one gets `_2`. The mode `0600` is applied at creation, so the file is never world-readable, not even for a moment.

**One analysis at a time.** A lock covers both the demo run and the landing-page rebuild. The demos write timestamped files, and two parallel runs could share a second. The new report is found by *difference*: the set of `*_report.html` names before the run is compared with the set after it.

**Hardening headers on every response**, static files included: `X-Content-Type-Options: nosniff`, `Referrer-Policy: same-origin`, `Cache-Control: no-store`, and a `Server` header that hides the Python version.

> **This is not a hardened internet service.** There is no login, no TLS and no rate limit. Keep `APP_HOST` on `127.0.0.1`. If you must expose it, put protection in front of it.

---

## A CSP trick: allow exactly one inline script

The landing page has one small script. It checks the file name and size, disables the button while the analysis runs, and shows "Finished" when the result loads.

A Content-Security-Policy normally forces a choice: `'unsafe-inline'` for scripts, which defeats the purpose, or a per-request nonce, which a static file can't have. The solution is to **allow the script by its SHA-256 hash**. The browser hashes the inline script and runs it only if the hash is in the `script-src` list.

```mermaid
flowchart TD
    V["SCRIPT variable<br/>(quoted heredoc, no expansion)"] --> H["openssl dgst -sha256 | base64"]
    H --> C["CSP: script-src 'sha256-…'"]
    V --> T["script tag with the same bytes"]
```

The hash and the script come from the same shell variable, so they can't drift apart. A shell test recomputes the hash from the *delivered* `index.html` with Python, so it checks what a browser would actually see.

Without `openssl`, the page simply omits the script and its hash. The form still works, and only the live feedback is lost.

The script is a convenience, not a control. The server repeats every check.

---

## Larger fonts: 1.25× everywhere, kept in step

The second change is about readability. Every size was multiplied by 1.25 and rounded to half a pixel.

| Element | Before | After |
|---|---|---|
| Report body | 16 px (browser default, no explicit size) | **20 px** |
| Report title (h1) | 20 px | 25 px |
| Header paragraph | 13 px | 16 px |
| Document title (h2) | 18 px | 22.5 px |
| Page heading (h3) | 15 px | 19 px |
| Tables and notes | 12 px | 15 px |

The landing page was written with the larger values from the start: body 17.5 px, h1 21 px. Its Git history has no earlier value, so there is no "before" for it. The server's own result page uses 17.5 px for the body and 25 px for its title.

Three small layout decisions keep larger text from breaking the page:

- Wide tables use `display:block; overflow-x:auto`. They scroll inside their section instead of widening the page.
- The page image with the box overlay is sized in PDF points, so the font zoom never shifts the overlays.
- The *new tab* link in the 420 px navigation is now `white-space:nowrap`. A long run name can no longer wrap it onto two lines.

### Three writers, one look

HTML comes from three places: the C++ demo (`cpp/src/html.cpp`), the Rust demo (`rust/dpdf-core/src/html.rs`) and `scripts/make_index.sh`. The two reports must look identical, so the **24 lines of report CSS are byte-for-byte equal** in both languages. The C++ copy sits in a raw string `R"CSS(...)CSS"`, the Rust copy in `r#"..."#`.

| Link | How it stays consistent |
|---|---|
| C++ report ↔ Rust report | Same CSS text, same markup order. Verified by a diff of the two blocks |
| Reports → landing page | `make_index.sh` labels each run by grepping "C++ demo, generated" or "Rust demo, generated" and lists files with the same timestamp prefix |
| Landing page ← callers | `start.sh`, `run_demos.sh` and the server (after every upload) all call the same script |
| Upload → demo | `find_demo()` tries `VIEWER_DEMO_BIN`, then `cpp/build/dpdf-demo`, then `rust/target/debug/dpdf-demo` |

An honest gap remains: **the identity of the two report styles is a convention, not a test.** The Rust parity test compares JSON, CSV and PNG, and skips the HTML because it names the implementation. A ten-line test that extracts and compares both CSS blocks would close the gap.

---

## Testing: including the bug the tests missed

The single gate is `bash tests/run_tests.sh`. It exits 0 only when every suite passes.

| Suite | Count | Covers |
|---|---|---|
| Python | 24 tests | Helpers, storage, and a real server on a free port with a fake demo binary |
| Shell (`test_make_index.sh`) | 37 checks | Empty state, order, labels, escaping, form, CSP, hash match, atomic write |
| C++ (`ctest`) | 2 of 2 | Demo logic |
| Rust | 51 + 6 + 16 + 4 | Unit, integration and parity tests, plus `cargo fmt` and `clippy -D warnings` |

The live-server tests use a temporary project root, so they never touch the real `input/` or `output/`. The fake binary is a tiny shell script that exits 3 when the name contains `password`, exits 1 for `broken`, and sleeps past the timeout for `slow`.

### The bug a real browser found

The first version sent `Referrer-Policy: no-referrer`. Every `curl` test passed. But in Chrome, the first real upload failed with **403**.

The cause: with `no-referrer`, Chrome posts a form with `Origin: null`, which the same-origin check correctly refuses. The fix was `Referrer-Policy: same-origin`, and a test now keeps both halves of the behaviour: `Origin: null` is refused, the real origin is accepted.

The alternative, accepting `Origin: null`, would have let sandboxed pages from other sites in. The lesson is that you should test in a real browser, because command-line tests can't reproduce browser behaviour.

The verified run uploaded `2206.01062.pdf`. The stored file had mode `-rw-------` in a `drwx------` folder, and the 9-page report opened in the pane.

---

## The mystery of the 30 changes

After pushing, the editor's Source Control icon showed a badge of **30**. Yet `git status` in the project said *working tree clean*.

Both statements are true, because they describe different repositories:

- **Your repository** (`main`): `HEAD` equals `origin/main` at `3f1ff4b`. Zero changes, nothing missing on GitHub.
- **Fourteen nested third-party repositories** under `_source/build-native/`, cloned by CMake's FetchContent while building the libraries. The editor discovers them inside the ignored `_source/` folder, and each has its own history and remotes.

Four of them have build leftovers:

| Nested repository | Changes |
|---|---|
| Little-CMS (`extlib_lcms2`) | 18 (1 modified Makefile, 17 untracked) |
| cxxopts (`extlib_cxxopts`) | 8 |
| OpenJPEG (`extlib_openjpeg`) | 3 |
| asmjit (`asmjit-src`) | 1 (`.DS_Store`) |
| 10 other clones (qpdf, utfcpp, libjpeg-turbo, freetype, loguru, blend2d, nlohmann/json, utf8proc, dlg, ftest) | 0 |

18 + 8 + 3 + 1 = **30**.

**Should you commit them?** No. They are build files inside clones whose remotes belong to other people.

**How do you clear the badge?** Any of these works:

- Set `"git.autoRepositoryDetection": false` in `.vscode/settings.json`.
- Set `"git.repositoryScanIgnoredFolders": ["_source", ".local"]`.
- Close the nested repositories in the Source Control panel.
- Run `scripts/cleanup.sh`, which removes them with the build folder.

### One real finding

The investigation turned up one genuine problem. The last push also uploaded a debug file, `.bob/artifacts/snap.txt` (a browser accessibility dump of about 114,000 lines), and two error screenshots. That is roughly 7.5 MB, because `.bob/artifacts/` was not ignored. They do no harm, but they should be removed with `git rm`.

The push script `scripts/github-push.sh` also deserves a better routine. It runs `git add .`, commits with the message "update", and pushes. It runs no tests and doesn't pull first. Run `bash tests/run_tests.sh` before pushing, and write a real commit message.

---

## Configuration: everything has a default

All settings come from `.env`. `.env.example` lists them, and nothing is required.

| Variable | Default | Effect |
|---|---|---|
| `APP_HOST` | `127.0.0.1` | Bind address and allowed host name. Keep it local |
| `APP_PORT` | `8765` | Port. Port 5000 is refused because macOS AirDrop uses it |
| `VIEWER_MAX_UPLOAD_MB` | `50` | Upload limit, enforced by the server and shown to the user |
| `VIEWER_TIMEOUT_S` | `300` | Time limit of one analysis |
| `VIEWER_DEMO_BIN` | automatic | Demo binary to use |
| `APP_START_CMD` | the viewer server | Replaces the server. With `python3 -m http.server`, the upload form cannot work |

Empty values are ignored and the default is used.

---

## Design decisions at a glance

| Decision | Why | Rejected alternative |
|---|---|---|
| Python standard library only | Nothing to install or audit | Flask or FastAPI: more code and a virtual environment for one endpoint |
| `email.parser` for multipart | Correct boundaries and encodings, raw bytes, survives Python 3.13 | A hand-written splitter, or treating the raw body as the file |
| Static HTML landing page | No framework, no build step, works offline | A single-page application |
| Hash-based CSP | One inline script without `'unsafe-inline'` and without a nonce | `script-src 'unsafe-inline'`, or an external script file |
| `Referrer-Policy: same-origin` | The check needs a real `Origin` | Accepting `Origin: null` |
| One lock around the demo and index rebuild | No shared timestamps, index always reflects a finished run | A queue or worker pool: more code, no benefit locally |
| A process per analysis, with timeout | A crash or hang can't take down the server | Linking the library into the server |
| Check name *and* content | The name decides the stored name, the content decides what the library receives | Trusting the browser's `Content-Type` |

---

## Know the limits

- **One PDF at a time.** Several uploads queue, and the browser shows only a busy button while it waits.
- **In-memory upload.** The whole file is held in memory, up to the limit plus 64 KB. Streaming to disk would lift the limit.
- **No login, no HTTPS, no rate limit.** It is made for one person on one computer.
- **Static run list.** It needs a reload after an upload.
- **Uploads are kept.** `cleanup.sh` doesn't delete `input/` or `output/`, and there is no clean-up policy yet.
- **Not an analysis engine.** docling-pdf has no layout analysis, table detection or OCR. The tables and reading order in the reports are rule-based demo post-processing, and are labelled as such.
- **One untested click.** The *Refresh the run list* link was verified by reloading `/`, but the automated browser couldn't click inside the sandboxed pane.

---

## Conclusion: key takeaways

1. **Removing a terminal step changes who can use a tool.** One form turned "copy a file, run a script" into "choose a file, press a button", with no new dependency.
2. **Validate twice, trust once.** The browser script gives quick feedback, and the server repeats every check. Names are sanitised and content is verified, so neither the file name nor the browser's claims are trusted.
3. **Constrain instead of loosening.** A SHA-256 CSP hash, a same-origin check, private file modes and a time-limited child process let a static page and a 361-line server stay small and safe.
4. **Test in a real browser.** A single `Referrer-Policy` value passed every `curl` test and still broke Chrome.
5. **Duplicated code needs a guard.** Two identical CSS blocks stay identical only by convention until a test compares them.
6. **Read the whole picture before acting on a warning.** The "30 changes" were a clean project plus 14 upstream clones. The real problem was a 7.5 MB debug dump that nobody had looked for.

The result is a local viewer where you can drop in a PDF and read the analysis seconds later, in text that is easy to read. Its limits are documented, and the design choices behind it are written down.

---

*Source documents: `Docs/Functional-Description.html` and `Docs/Technical-Specification.html`. Project license: MIT (see `LICENSE`).*
