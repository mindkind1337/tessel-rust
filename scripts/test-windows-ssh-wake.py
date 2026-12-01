"""Wake a restored SSH pane in the normal Windows package on a private desktop.

Requires Python, pywin32 and Pillow. Only the SSH identification is read from a
one-use loopback listener. Closing before key exchange leaves host trust untouched.
"""
import ctypes
from importlib import import_module
import json
from pathlib import Path
import select
import socket
import sys
import tempfile
import time

import win32gui
import win32ui
from PIL import Image, ImageChops

desktop = import_module("test-windows-desktop")


def wake_button(hwnd):
    _, _, width, height = win32gui.GetClientRect(hwnd)
    if min(width, height) <= 0:
        return None
    dc = win32gui.GetDC(hwnd)
    source = win32ui.CreateDCFromHandle(dc)
    memory = source.CreateCompatibleDC()
    bitmap = win32ui.CreateBitmap()
    bitmap.CreateCompatibleBitmap(source, width, height)
    old = memory.SelectObject(bitmap)
    try:
        if not ctypes.windll.user32.PrintWindow(hwnd, memory.GetSafeHdc(), 3):
            return None
        image = Image.frombytes("RGB", (width, height), bitmap.GetBitmapBits(True), "raw", "BGRX")
    finally:
        memory.SelectObject(old)
        memory.DeleteDC()
        win32gui.DeleteObject(bitmap.GetHandle())
        win32gui.ReleaseDC(hwnd, dc)
    # With one sleeping pane and closed sidebars the wake button is the only
    # accent-coloured surface in the middle of the terminal.
    top = height // 3
    center = image.crop((0, top, width, 2 * height // 3))
    channels = [c.point([255 if abs(i - target) <= 2 else 0 for i in range(256)])
                for c, target in zip(center.split(), (108, 156, 255))]
    box = ImageChops.multiply(ImageChops.multiply(*channels[:2]), channels[2]).getbbox()
    if box:
        x, y, right, bottom = box
        if 45 <= right - x <= 360 and 13 <= bottom - y <= 110:
            return ((x + right) // 2, top + (y + bottom) // 2)
    return None


def run(exe, persistent):
    with tempfile.TemporaryDirectory(prefix="tessel-ssh-wake-") as folder, socket.socket() as server:
        profile = Path(folder)
        server.bind(("127.0.0.1", 0))
        server.listen(1)
        host = {"alias": "127.0.0.1", "folder": "~", "persistent_sessions": persistent,
                "host_daemon": False, "profile": {"host": "127.0.0.1", "port": server.getsockname()[1]}}
        state = {"schema": 1, "hosts": [host], "next_pane": 2, "theme": "classic", "dark": True,
                 "panels": {"left_open": False, "right_open": False},
                 "sessions": [{"id": 1, "title": "SSH loopback", "cwd": folder,
                               "project": None, "launch": {"Ssh": host}}]}
        (profile / "workspace.json").write_text(json.dumps(state), encoding="utf-8")

        def observe(hwnd, process, _profile):
            desktop.await_state(lambda: desktop.is_maximized(hwnd), process, "maximizing the window")
            def stable_button():
                button = wake_button(hwnd)
                if button:
                    time.sleep(0.15)
                    if wake_button(hwnd) == button:
                        return button
                return None
            x, y = desktop.await_state(stable_button, process, "rendering Wake terminal")
            server.setblocking(False)
            try:
                unexpected, _ = server.accept()
            except BlockingIOError:
                pass
            else:
                unexpected.close()
                raise AssertionError("Dormant SSH pane connected before Wake")
            position = x | (y << 16)
            for message, flags in [(0x200, 0), (0x201, 1), (0x202, 0)]:
                desktop.check(desktop.post_message(hwnd, message, flags, position))
                time.sleep(0.05)
            desktop.await_state(lambda: not wake_button(hwnd), process, "starting the terminal after clicking Wake")
            server.settimeout(30)
            connection, _ = server.accept()
            with connection:
                connection.settimeout(5)
                with connection.makefile("rb") as stream:
                    identification = stream.readline(256)
                if not identification.startswith(b"SSH-2.0-"):
                    raise AssertionError("Wake did not start an SSH transport")
            # A connection closed before authentication must not schedule the
            # first automatic retry (normally due after one second).
            readable, _, _ = select.select([server], [], [], 3)
            if readable:
                raise AssertionError("Pre-authentication failure started another connection")

        desktop.exercise(exe, profile, observe)


if __name__ == "__main__":
    ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    binary = Path(sys.argv[1]).resolve(strict=True)
    for mode in [False, True]:
        run(binary, mode)
        print(f"Restored pane stayed asleep, then started SSH on click (persistence={mode}).")
