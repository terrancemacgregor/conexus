#!/usr/bin/env python3
"""Small local server for the conexus test page.

Serves index.html and one endpoint, POST /run-tests, which runs `cargo test`
in the project root and returns the exit code, stdout and stderr as JSON.
"""

import json
import os
import subprocess
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
PROJECT_ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
INDEX = os.path.join(HERE, "index.html")
CARGO_CMD = ["cargo", "test", "--color", "never"]
TEST_TIMEOUT_SECONDS = 900


def cargo_path():
    """Find cargo even when the server starts without the user's shell PATH."""
    for candidate in (
        os.path.join(os.path.expanduser("~"), ".cargo", "bin", "cargo"),
        "/opt/homebrew/bin/cargo",
        "/usr/local/bin/cargo",
    ):
        if os.path.isfile(candidate) and os.access(candidate, os.X_OK):
            return candidate
    return "cargo"


def run_cargo_test():
    cmd = [cargo_path()] + CARGO_CMD[1:]
    env = dict(os.environ)
    env["PATH"] = os.path.dirname(cmd[0]) + os.pathsep + env.get("PATH", "")
    env["CARGO_TERM_COLOR"] = "never"

    started = time.monotonic()
    try:
        proc = subprocess.run(
            cmd,
            cwd=PROJECT_ROOT,
            env=env,
            capture_output=True,
            text=True,
            timeout=TEST_TIMEOUT_SECONDS,
        )
        exit_code, out, err = proc.returncode, proc.stdout, proc.stderr
    except subprocess.TimeoutExpired as exc:
        exit_code = 124
        out = exc.stdout.decode() if isinstance(exc.stdout, bytes) else (exc.stdout or "")
        err = (exc.stderr.decode() if isinstance(exc.stderr, bytes) else (exc.stderr or "")) \
            + "\ntimed out after %d seconds" % TEST_TIMEOUT_SECONDS
    except FileNotFoundError:
        exit_code = 127
        out = ""
        err = "cargo not found on PATH"

    return {
        "command": " ".join(["cargo"] + CARGO_CMD[1:]),
        "cwd": PROJECT_ROOT,
        "exit_code": exit_code,
        "stdout": out,
        "stderr": err,
        "duration_seconds": round(time.monotonic() - started, 1),
    }


class Handler(BaseHTTPRequestHandler):
    server_version = "conexus-test-page/1.0"

    def log_message(self, fmt, *args):
        sys.stderr.write("[test-page] %s\n" % (fmt % args))

    def _send(self, status, body, content_type):
        payload = body.encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(payload)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(payload)

    def do_GET(self):
        path = self.path.split("?", 1)[0]
        if path in ("/", "/index.html"):
            with open(INDEX, "r", encoding="utf-8") as fh:
                self._send(200, fh.read(), "text/html; charset=utf-8")
        elif path == "/health":
            # "here" lets the start script tell a live server for this folder from
            # a stale one left behind by an older path.
            self._send(200, json.dumps({"ok": True, "here": HERE}), "application/json")
        else:
            self._send(404, "not found", "text/plain; charset=utf-8")

    def do_POST(self):
        if self.path.split("?", 1)[0] != "/run-tests":
            self._send(404, "not found", "text/plain; charset=utf-8")
            return
        result = run_cargo_test()
        self.log_message("cargo test exit=%s in %ss", result["exit_code"], result["duration_seconds"])
        self._send(200, json.dumps(result), "application/json")


def main():
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 0
    httpd = ThreadingHTTPServer(("127.0.0.1", port), Handler)
    url = "http://127.0.0.1:%d/" % httpd.server_address[1]
    print(url, flush=True)
    print("[test-page] serving %s from %s" % (url, HERE), file=sys.stderr, flush=True)
    try:
        httpd.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        httpd.server_close()


if __name__ == "__main__":
    main()
