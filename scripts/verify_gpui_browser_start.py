"""Check a real GPUI/WebView2 start on an isolated Windows desktop.

Requires Windows, pywin32, the WebView2 runtime and a visual-test build.
Run with the path to tessel-rust.exe. The test never switches desktops.
"""
import argparse
from contextlib import contextmanager
import os
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import subprocess
import tempfile
import threading
import time
import uuid

import win32api
import win32con
import win32event
import win32gui
import win32job
import win32process
import win32service


ROOT = Path(__file__).resolve().parents[1]


def serve_fixture(painted):
    source = (ROOT / "docs/parity/fixtures/browser.html").read_bytes()
    # The probe runs in the fixture origin and reports only its fixed marker.
    source += b"""<script>requestAnimationFrame(() => requestAnimationFrame(() => {
      if (document.querySelector('h1').textContent === 'Browser fixture' &&
          getComputedStyle(document.querySelector('hr')).borderTopColor === 'rgb(66, 107, 153)')
        fetch('/ready', {method:'POST'});
    }));</script>"""

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path != "/fixture.html":
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(source)))
            self.end_headers()
            self.wfile.write(source)

        def do_POST(self):
            if self.path != "/ready":
                self.send_error(404)
                return
            self.send_response(204)
            self.end_headers()
            painted.set()

        def log_message(self, *_args):
            pass

    return ThreadingHTTPServer(("127.0.0.1", 0), Handler)


def exercise(desktop, name, binary, profile, port, painted):
    desktop.SetThreadDesktop()
    startup = win32process.STARTUPINFO()
    startup.lpDesktop = "WinSta0\\" + name
    args = [str(binary), "--renderer", "gpui", "--browser-fixture", "--data-dir", str(profile)]
    env = dict(os.environ, TESSEL_BROWSER_FIXTURE_PORT=str(port),
               WEBVIEW2_USER_DATA_FOLDER=str(profile / "webview2"))
    job = win32job.CreateJobObject(None, name)
    info = win32job.QueryInformationJobObject(job, win32job.JobObjectExtendedLimitInformation)
    info["BasicLimitInformation"]["LimitFlags"] |= win32job.JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
    win32job.SetInformationJobObject(job, win32job.JobObjectExtendedLimitInformation, info)
    process, thread, pid, _ = win32process.CreateProcess(
        str(binary), subprocess.list2cmdline(args), None, None, False,
        win32con.CREATE_SUSPENDED, env, str(ROOT), startup,
    )
    try:
        win32job.AssignProcessToJobObject(job, process)
        win32process.ResumeThread(thread)
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            if win32event.WaitForSingleObject(process, 100) == win32event.WAIT_OBJECT_0:
                raise RuntimeError(f"Tessel exited with {win32process.GetExitCodeProcess(process)}")
            if not painted.is_set():
                continue
            for window in desktop.EnumDesktopWindows():
                if win32process.GetWindowThreadProcessId(window)[1] != pid:
                    continue
                children = []
                win32gui.EnumChildWindows(window, lambda h, _: children.append(h) or True, None)
                for child in children:
                    if win32gui.GetClassName(child) == "WRY_WEBVIEW" and win32gui.IsWindowVisible(child):
                        _, _, width, height = win32gui.GetClientRect(child)
                        if width > 0 and height > 0:
                            win32gui.PostMessage(window, win32con.WM_CLOSE, 0, 0)
                            win32event.WaitForSingleObject(process, 3000)
                            print(f"Fixture rendered in visible WebView2 child ({width} x {height})")
                            return
        raise TimeoutError(f"Browser startup timed out. Fixture render reported: {painted.is_set()}")
    finally:
        win32job.TerminateJobObject(job, 0)
        if win32event.WaitForSingleObject(process, 2000) != win32event.WAIT_OBJECT_0:
            win32api.TerminateProcess(process, 1)
        thread.Close()
        process.Close()
        job.Close()


@contextmanager
def isolated_profile():
    directory = tempfile.TemporaryDirectory(prefix="tessel-browser-smoke-")
    try:
        yield Path(directory.name)
    finally:
        # The WebView2 process may release its profile locks after the host exits.
        deadline = time.monotonic() + 10
        while True:
            try:
                directory.cleanup()
                break
            except PermissionError:
                if time.monotonic() >= deadline:
                    raise
                time.sleep(0.2)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    binary = parser.parse_args().binary.resolve(strict=True)
    name = "TesselBrowserTest" + uuid.uuid4().hex
    desktop = win32service.CreateDesktop(name, 0, 0x1FF, None)
    painted = threading.Event()
    with isolated_profile() as directory, serve_fixture(painted) as server:
        server_thread = threading.Thread(target=server.serve_forever, daemon=True)
        server_thread.start()
        try:
            with ThreadPoolExecutor(max_workers=1) as worker:
                worker.submit(exercise, desktop, name, binary, Path(directory),
                              server.server_port, painted).result()
        finally:
            server.shutdown()
            server_thread.join()
            desktop.CloseDesktop()


if __name__ == "__main__":
    main()
