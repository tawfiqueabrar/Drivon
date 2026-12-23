"""DriVon.exe on a real Windows desktop, used the way a person uses it.

    python desktop.py <DriVon.exe> <folder for the pictures>

It starts the app, types a task into its window, and talks to Live (a
recording stands in for the microphone, fake_openai.py for the model). Both
must end up as text in Notepad, and Live's before the talking stops. For a
throwaway machine: it presses keys, and saves a made-up key for OpenAI.
"""

import ctypes
import json
import math
import os
import struct
import subprocess
import sys
import tempfile
import time
from ctypes import wintypes
from pathlib import Path

from PIL import ImageGrab

user32 = ctypes.WinDLL("user32", use_last_error=True)
advapi = ctypes.WinDLL("advapi32", use_last_error=True)
user32.SendMessageW.argtypes = [wintypes.HWND, wintypes.UINT, ctypes.c_size_t, ctypes.c_void_p]
user32.SendMessageW.restype = ctypes.c_ssize_t
EACH = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
user32.EnumWindows.argtypes = [EACH, wintypes.LPARAM]
user32.EnumChildWindows.argtypes = [wintypes.HWND, EACH, wintypes.LPARAM]
HERE = Path(__file__).resolve().parent
EXE, PICTURES = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
KEYS = {"ctrl": 0x11, "alt": 0x12, "enter": 0x0D, "l": 0x4C, "esc": 0x1B, "shift": 0x10, "space": 0x20}


class Credential(ctypes.Structure):
    _fields_ = [
        ("Flags", wintypes.DWORD),
        ("Type", wintypes.DWORD),
        ("TargetName", wintypes.LPWSTR),
        ("Comment", wintypes.LPWSTR),
        ("LastWritten", wintypes.FILETIME),
        ("CredentialBlobSize", wintypes.DWORD),
        ("CredentialBlob", ctypes.c_char_p),
        ("Persist", wintypes.DWORD),
        ("AttributeCount", wintypes.DWORD),
        ("Attributes", ctypes.c_void_p),
        ("TargetAlias", wintypes.LPWSTR),
        ("UserName", wintypes.LPWSTR),
    ]


def save_key(name: str, value: bytes) -> None:
    c = Credential(Type=1, TargetName=f"DriVon/{name}", CredentialBlobSize=len(value), CredentialBlob=value)
    c.Persist, c.UserName = 1, "DriVon"
    if not advapi.CredWriteW(ctypes.byref(c), 0):
        raise ctypes.WinError(ctypes.get_last_error())


def press(*names: str) -> None:
    for n in names:
        user32.keybd_event(KEYS[n], 0, 0, 0)
    time.sleep(0.05)
    for n in reversed(names):
        user32.keybd_event(KEYS[n], 0, 2, 0)


def write(text: str) -> None:
    for ch in text:
        for up in (0, 2):
            # INPUT with a KEYBDINPUT: the character itself, not a key.
            raw = struct.pack("<IIHHIIIQQ", 1, 0, 0, ord(ch), 4 | up, 0, 0, 0, 0)
            user32.SendInput(1, raw, len(raw))
        time.sleep(0.01)


def text_of(hwnd: int) -> str:
    n = user32.SendMessageW(hwnd, 0x000E, 0, None)
    buf = ctypes.create_unicode_buffer(n + 1)
    user32.SendMessageW(hwnd, 0x000D, n + 1, ctypes.addressof(buf))
    return buf.value


def class_of(hwnd: int) -> str:
    buf = ctypes.create_unicode_buffer(256)
    user32.GetClassNameW(hwnd, buf, 256)
    return buf.value


def notepad() -> str:
    """What is written in Notepad now."""
    tops, found = [], []
    user32.EnumWindows(EACH(lambda h, _: (tops.append(h), True)[1]), 0)
    for top in tops:
        if class_of(top) == "Notepad":
            user32.EnumChildWindows(top, EACH(lambda h, _: (found.append(h), True)[1]), 0)
    return "\n".join(text_of(h) for h in found if class_of(h) in ("Edit", "RichEditD2DPT"))


def window(title: str) -> bool:
    return bool(user32.IsWindowVisible(user32.FindWindowW(None, title)))


def picture(name: str) -> None:
    ImageGrab.grab(include_layered_windows=True).save(PICTURES / f"{name}.png")
    front = user32.GetForegroundWindow()
    title = ctypes.create_unicode_buffer(256)
    user32.GetWindowTextW(front, title, 256)
    print(f"picture: {name} (in front: {title.value!r}, {class_of(front)})", flush=True)


def until(what: str, check, seconds: float = 40) -> float:
    start = time.monotonic()
    while not check():
        if time.monotonic() - start > seconds:
            picture("failed")
            raise SystemExit(f"never: {what}\nNotepad: {notepad()!r}")
        time.sleep(0.05)
    took = time.monotonic() - start
    print(f"ok: {what} ({took:.1f} s)", flush=True)
    return took


class App:
    """DriVon with a folder of its own, ended with the `with` block."""

    def __init__(self, settings: dict, **env: str):
        self.home = Path(tempfile.mkdtemp(prefix="drivon-"))
        if settings:
            (self.home / "settings.json").write_text(json.dumps(settings), encoding="utf-8")
        self.env = {**os.environ, "DRIVON_HOME": str(self.home), "DRIVON_SHOW_IN_CAPTURES": "1", **env}

    def __enter__(self):
        self.child = subprocess.Popen([EXE], env=self.env)
        return self

    def __exit__(self, *_):
        self.child.kill()
        self.child.wait()
        for log in sorted(self.home.glob("logs/*.log")):
            if log.name.count(".") > 1:
                continue
            print(f"-- {log.name}\n{log.read_text(encoding='utf-8', errors='replace')[-6000:]}", flush=True)
        history = self.home / "history.json"
        if history.exists():
            print(f"-- history\n{history.read_text(encoding='utf-8')[:6000]}", flush=True)
        time.sleep(1)

    def log(self, name: str) -> str:
        path = self.home / "logs" / name
        return path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""


def main() -> None:
    PICTURES.mkdir(parents=True, exist_ok=True)
    ctypes.windll.shcore.SetProcessDpiAwareness(2)
    with App({}):
        until("the first run shows", lambda: window("Welcome to DriVon"), 60)
        time.sleep(3)
        picture("1-first-run")

    work = Path(tempfile.mkdtemp(prefix="drivon-model-"))
    script = {
        "say": {
            "write a note": [
                'open "Notepad"\n',
                'type "Hello from DriVon."\ndone "Your note is in Notepad."\n',
            ]
        },
        "live": [
            {"after_chunks": 50, "lines": ['type " Written while you talk."']},
            {"after_chunks": 125, "lines": ['type " And you still talk."']},
        ],
    }
    (work / "script.json").write_text(json.dumps(script), encoding="utf-8")
    talk = work / "talk.pcm"
    talk.write_bytes(b"".join(struct.pack("<h", int(9000 * math.sin(i * 0.08))) for i in range(24000)))
    save_key("OPENAI_API_KEY", b"sk-not-a-real-key")
    model = subprocess.Popen(
        [sys.executable, HERE / "fake_openai.py", work / "script.json"], stdout=subprocess.PIPE, text=True
    )
    port = int(model.stdout.readline())
    settings = {
        "onboarded": True,
        "mode": "background",
        "provider": "OpenAI",
        "live_provider": "openai-realtime:gpt-realtime-2.1",
        "consent": ["OpenAI"],
    }
    try:
        with App(settings, FREEFALL_OPENAI_BASE_URL=f"http://127.0.0.1:{port}/v1", DRIVON_MIC_FILE=str(talk)) as app:
            until("the brain runs", lambda: "listening on" in app.log("brain.log"))
            time.sleep(3)
            picture("2-window")
            write("write a note")
            time.sleep(0.5)
            picture("3-asked")
            press("enter")
            until("the task opened Notepad and wrote in it", lambda: "Hello from DriVon." in notepad())
            time.sleep(1)
            picture("4-task-done")
            press("ctrl", "alt", "l")
            until("Live wrote while the user was talking", lambda: "Written while you talk." in notepad())
            picture("5-live")
            until("Live wrote again in the same breath", lambda: "And you still talk." in notepad())
            picture("6-live")
            press("ctrl", "alt", "l")
            time.sleep(2)
            picture("7-live-off")
            assert app.child.poll() is None, "the app ended on its own"
    finally:
        model.kill()
        print(model.stdout.read(), flush=True)
    print("desktop check: PASS")


if __name__ == "__main__":
    main()
