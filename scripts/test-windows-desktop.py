"""Exercise the Windows desktop executable on a private, never-activated desktop."""
import ctypes
from ctypes import wintypes as wt
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import uuid

user = ctypes.WinDLL("user32", use_last_error=True)
kernel = ctypes.WinDLL("kernel32", use_last_error=True)


class StartupInfo(ctypes.Structure):
    _fields_ = [
        ("cb", wt.DWORD), ("reserved", wt.LPWSTR), ("desktop", wt.LPWSTR),
        ("title", wt.LPWSTR), ("x", wt.DWORD), ("y", wt.DWORD),
        ("width", wt.DWORD), ("height", wt.DWORD), ("chars_x", wt.DWORD),
        ("chars_y", wt.DWORD), ("fill", wt.DWORD), ("flags", wt.DWORD),
        ("show", wt.WORD), ("reserved_size", wt.WORD), ("reserved_data", wt.LPVOID),
        ("stdin", wt.HANDLE), ("stdout", wt.HANDLE), ("stderr", wt.HANDLE),
    ]


class ProcessInfo(ctypes.Structure):
    _fields_ = [("process", wt.HANDLE), ("thread", wt.HANDLE),
                ("pid", wt.DWORD), ("thread_id", wt.DWORD)]


def bind(dll, name, result, *params):
    fn = getattr(dll, name)
    fn.restype = result
    fn.argtypes = params
    return fn


enum_callback = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
create_desktop = bind(user, "CreateDesktopW", wt.HANDLE, wt.LPCWSTR, wt.LPCWSTR,
                      wt.LPVOID, wt.DWORD, wt.DWORD, wt.LPVOID)
close_desktop = bind(user, "CloseDesktop", wt.BOOL, wt.HANDLE)
enumerate_windows = bind(user, "EnumDesktopWindows", wt.BOOL, wt.HANDLE, enum_callback, wt.LPARAM)
window_pid = bind(user, "GetWindowThreadProcessId", wt.DWORD, wt.HWND, ctypes.POINTER(wt.DWORD))
window_title = bind(user, "GetWindowTextW", ctypes.c_int, wt.HWND, wt.LPWSTR, ctypes.c_int)
window_class = bind(user, "GetClassNameW", ctypes.c_int, wt.HWND, wt.LPWSTR, ctypes.c_int)
is_visible = bind(user, "IsWindowVisible", wt.BOOL, wt.HWND)
is_minimized = bind(user, "IsIconic", wt.BOOL, wt.HWND)
is_maximized = bind(user, "IsZoomed", wt.BOOL, wt.HWND)
post_message = bind(user, "PostMessageW", wt.BOOL, wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM)
start = bind(kernel, "CreateProcessW", wt.BOOL, wt.LPCWSTR, wt.LPWSTR, wt.LPVOID,
             wt.LPVOID, wt.BOOL, wt.DWORD, wt.LPVOID, wt.LPCWSTR,
             ctypes.POINTER(StartupInfo), ctypes.POINTER(ProcessInfo))
wait = bind(kernel, "WaitForSingleObject", wt.DWORD, wt.HANDLE, wt.DWORD)
exit_code = bind(kernel, "GetExitCodeProcess", wt.BOOL, wt.HANDLE, ctypes.POINTER(wt.DWORD))
terminate = bind(kernel, "TerminateProcess", wt.BOOL, wt.HANDLE, wt.UINT)
close_handle = bind(kernel, "CloseHandle", wt.BOOL, wt.HANDLE)


def check(value):
    if not value:
        raise ctypes.WinError(ctypes.get_last_error())
    return value


def await_state(probe, process, description):
    deadline = time.monotonic() + 60
    while time.monotonic() < deadline:
        result = probe()
        if result:
            return result
        if wait(process, 0) != 258:  # WAIT_TIMEOUT means the child is running
            raise RuntimeError(f"Desktop exited before {description}")
        time.sleep(0.05)
    raise TimeoutError(description)


def fresh_workspace(hwnd, process, profile):
    def workspace_ready():
        try:
            state = json.loads((profile / "workspace.json").read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return False
        sessions = state["sessions"]
        return (
            state.get("initial_workspace_name") in {"Workspace 1", "Espace de travail 1"}
            and state["active_project"] is None
            and len(sessions) == 6
            and all(session["project"] is None for session in sessions)
            and not state["panels"]["right_open"]
        )

    await_state(workspace_ready, process, "initializing the six-pane workspace")
    await_state(lambda: is_maximized(hwnd), process, "opening maximized")
    check(post_message(hwnd, 0x0112, 0xF020, 0))  # WM_SYSCOMMAND, SC_MINIMIZE
    await_state(lambda: is_minimized(hwnd), process, "minimizing")
    check(post_message(hwnd, 0x0112, 0xF120, 0))  # SC_RESTORE
    await_state(lambda: is_visible(hwnd) and not is_minimized(hwnd), process, "restoring")


def exercise(exe, profile, scenario=fresh_workspace):
    name = "TesselAcceptance-" + uuid.uuid4().hex
    desktop = check(create_desktop(name, None, None, 0, 0x01FF, None))
    process = ProcessInfo()
    try:
        info = StartupInfo()
        info.cb = ctypes.sizeof(info)
        info.desktop = name
        args = [str(exe), "--renderer", "gpui", "--data-dir", str(profile)]
        command = ctypes.create_unicode_buffer(subprocess.list2cmdline(args))
        check(start(str(exe), command, None, None, False, 0, None, str(exe.parent),
                    ctypes.byref(info), ctypes.byref(process)))
        close_handle(process.thread)

        def main_window():
            matches = []

            @enum_callback
            def collect(hwnd, _):
                pid = wt.DWORD()
                window_pid(hwnd, ctypes.byref(pid))
                if pid.value == process.pid and is_visible(hwnd):
                    title = ctypes.create_unicode_buffer(512)
                    window_title(hwnd, title, len(title))
                    if title.value == "Tessel Rust":
                        matches.append(hwnd)
                return True

            enumerate_windows(desktop, collect, 0)
            return matches[0] if matches else None

        hwnd = await_state(main_window, process.process, "opening the native workspace")
        cls = ctypes.create_unicode_buffer(256)
        window_class(hwnd, cls, len(cls))
        if cls.value != "Zed::Window":
            raise RuntimeError(f"Expected the primary GPUI window, found {cls.value!r}")
        scenario(hwnd, process.process, profile)
        # Direct the Alt+F4 messages only to this window on the isolated desktop.
        check(post_message(hwnd, 0x0104, 0x73, 0x203E0001))  # WM_SYSKEYDOWN
        check(post_message(hwnd, 0x0105, 0x73, 0xE03E0001))  # WM_SYSKEYUP
        if wait(process.process, 1500) == 258 and is_visible(hwnd):
            # A fresh profile can already have running shell panes. Quit is
            # the focused button of the GPUI running-session confirmation.
            check(post_message(hwnd, 0x0100, 0x0D, 0x001C0001))  # Enter down
            check(post_message(hwnd, 0x0101, 0x0D, 0xC01C0001))  # Enter up
        if wait(process.process, 30000) != 0:
            raise RuntimeError("Desktop did not exit after closing its last window")
        code = wt.DWORD()
        check(exit_code(process.process, ctypes.byref(code)))
        if code.value:
            raise RuntimeError(f"Desktop exited with status {code.value}")
        if not (profile / "workspace.lock").is_file():
            raise RuntimeError("The isolated workspace profile was not opened")
    finally:
        if process.process:
            if wait(process.process, 0) == 258:
                check(terminate(process.process, 1))
                wait(process.process, 10000)
            close_handle(process.process)
        close_desktop(desktop)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="tessel-desktop-") as profile:
        exercise(Path(sys.argv[1]).resolve(strict=True), Path(profile))
    print("Fresh workspace opened, minimized, restored, and closed with Alt+F4.")
