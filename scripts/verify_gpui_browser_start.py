"""Check a real GPUI/WebView2 start on an isolated Windows desktop.

Requires Windows, pywin32, the WebView2 runtime and a visual-test build.
Optional --comparison uses Pillow to save a measured two-surface panel crop.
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


def capture_comparison(window, child, profile, output):
    """Pair parent chrome and native page pixels at measured, unscaled client coordinates."""
    import ctypes
    import win32ui
    from PIL import Image

    width, height = 2854, 1498
    left, top, right, bottom = win32gui.GetWindowRect(window)
    _, _, cw, ch = win32gui.GetClientRect(window)
    win32gui.SetWindowPos(window, 0, 0, 0, width + right - left - cw,
                          height + bottom - top - ch, win32con.SWP_NOACTIVATE | win32con.SWP_NOZORDER)
    time.sleep(0.8)
    if win32gui.GetClientRect(window)[2:] != (width, height):
        raise RuntimeError("Window did not reach the reference client size.")
    x, y = win32gui.ScreenToClient(window, win32gui.ClientToScreen(child, (0, 0)))
    _, _, w, h = win32gui.GetClientRect(child)
    if not (x >= 0 and y >= 0 and x + w <= width and y + h <= height and w == 658):
        raise RuntimeError(f"Unexpected WebView2 placement: {x},{y} {w}x{h}")

    dc = win32gui.GetDC(window)
    source = win32ui.CreateDCFromHandle(dc)
    memory = source.CreateCompatibleDC()
    bitmap = win32ui.CreateBitmap()
    bitmap.CreateCompatibleBitmap(source, width, height)
    old = memory.SelectObject(bitmap)
    try:
        if not ctypes.windll.user32.PrintWindow(int(window), memory.GetSafeHdc(), 3):
            raise RuntimeError("Could not capture GPUI parent chrome.")
        frame = Image.frombytes("RGB", (width, height), bitmap.GetBitmapBits(True), "raw", "BGRX", 0, 1)
    finally:
        memory.SelectObject(old)
        memory.DeleteDC()
        win32gui.DeleteObject(bitmap.GetHandle())
        win32gui.ReleaseDC(window, dc)

    # Camera in this 200%-scale fixture. Post only to the test window on its isolated desktop.
    pos = win32api.MAKELONG(x + 236, y - 108)
    for msg, button in [(win32con.WM_MOUSEMOVE, 0), (win32con.WM_LBUTTONDOWN, 1), (win32con.WM_LBUTTONUP, 0)]:
        win32gui.PostMessage(window, msg, button, pos)
        time.sleep(0.1)
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        files = list(profile.rglob("browser-*.png"))
        if files:
            try:
                with Image.open(files[0]) as png:
                    page = png.convert("RGB")
            except OSError:
                time.sleep(0.1)
                continue
            break
        time.sleep(0.1)
    else:
        raise TimeoutError("The fixture camera did not save a page capture.")
    if page.size != (w, h) or not any(color == (66, 107, 153) for _, color in page.getcolors(w*h)):
        raise RuntimeError("Captured page does not match the fixture size or marker.")
    frame.paste(page, (x, y))
    # Same 660 x 1370 panel crop as the Vue reference on the 2854 x 1498 client.
    frame.crop((width - 660, height - 48 - 1370, width, height - 48)).save(output)
    print(f"Saved two-surface comparison at {output}. Page rectangle {x},{y} {w}x{h}.")
    return w, h


def exercise(desktop, name, binary, profile, port, painted, comparison):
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
                            if comparison:
                                width, height = capture_comparison(window, child, profile, comparison)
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
    parser.add_argument("--comparison", type=Path, help="Save the matched panel crop at 200%% DPI (requires Pillow).")
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    if args.comparison:
        import ctypes
        ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    name = "TesselBrowserTest" + uuid.uuid4().hex
    desktop = win32service.CreateDesktop(name, 0, 0x1FF, None)
    painted = threading.Event()
    with isolated_profile() as directory, serve_fixture(painted) as server:
        server_thread = threading.Thread(target=server.serve_forever, daemon=True)
        server_thread.start()
        try:
            with ThreadPoolExecutor(max_workers=1) as worker:
                worker.submit(exercise, desktop, name, binary, Path(directory),
                              server.server_port, painted, args.comparison).result()
        finally:
            server.shutdown()
            server_thread.join()
            desktop.CloseDesktop()


if __name__ == "__main__":
    main()
