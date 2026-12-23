"""Everyday tasks on a real Windows desktop: open an app, go to a page, fill
in a spreadsheet, save a file, in Background and in Drive.

    python everyday.py <DriVon.exe> <folder for the pictures>

The model is scripted (fake_openai.py), so this checks DriVon's half: that
what a model asks for happens, and that the user can see it. Every task runs,
then the failed ones are listed. The Start menu needs an entry "Excel"; on a
machine without Office, a shortcut to another spreadsheet stands in.
"""

import ctypes
import json
import subprocess
import sys
import tempfile
import time
import zipfile
from ctypes import wintypes
from pathlib import Path

from desktop import EACH, HERE, App, class_of, notepad, picture, press, save_key, user32, write

user32.WindowFromPoint.argtypes = [wintypes.POINT]
user32.WindowFromPoint.restype = wintypes.HWND
user32.GetAncestor.argtypes = [wintypes.HWND, wintypes.UINT]
user32.GetAncestor.restype = wintypes.HWND
user32.ShowWindow.argtypes = [wintypes.HWND, ctypes.c_int]
DOCUMENTS = Path.home() / "Documents"
# A chat with one message box, whose title says what was sent.
CHAT = (
    "data:text/html,<title>Chat</title><h2>Sara</h2><input aria-label=Message autofocus size=40 "
    "onkeydown=\"if(event.key=='Enter'){document.title='Sent: '+value;value=''}\">"
).replace('"', '\\"')


def windows() -> list[tuple[int, str]]:
    out = []

    def each(h, _):
        if user32.IsWindowVisible(h):
            title = ctypes.create_unicode_buffer(300)
            user32.GetWindowTextW(h, title, 300)
            if title.value:
                out.append((h, title.value))
        return True

    user32.EnumWindows(EACH(each), 0)
    return out


def shown(words: str) -> bool:
    """A window with these words in its title can be seen: nothing covers it
    at most of nine points."""
    for h, title in windows():
        if words.lower() not in title.lower() or user32.IsIconic(h):
            continue
        r = wintypes.RECT()
        user32.GetWindowRect(h, ctypes.byref(r))
        hits = 0
        for i in (1, 2, 3):
            for j in (1, 2, 3):
                at = wintypes.POINT(r.left + (r.right - r.left) * i // 4, r.top + (r.bottom - r.top) * j // 4)
                hits += user32.GetAncestor(user32.WindowFromPoint(at), 2) == h
        if hits >= 6:
            return True
    return False


def keyboard() -> str:
    """The control that has the keyboard, as UI Automation names it."""
    ask = (
        "Add-Type -A UIAutomationClient,UIAutomationTypes;"
        "$e = [Windows.Automation.AutomationElement]::FocusedElement.Current;"
        "$e.ControlType.ProgrammaticName + ' ' + $e.ClassName + ' ' + $e.Name"
    )
    return subprocess.run(["powershell", "-NoProfile", "-c", ask], capture_output=True, text=True).stdout.strip()


def asks() -> bool:
    """DriVon waits for an Approve. The other overlay is as large as the screen."""
    for h in [h for h, _ in windows() if class_of(h) == "DriVonOverlay"]:
        r = wintypes.RECT()
        user32.GetWindowRect(h, ctypes.byref(r))
        if 300 < r.right - r.left < 600 and 110 < r.bottom - r.top < 300:
            return True
    return False


def minimize(words: str) -> None:
    for h, title in windows():
        if words.lower() in title.lower():
            user32.ShowWindow(h, 6)


def sheet(path: Path) -> str:
    return zipfile.ZipFile(path).read("content.xml").decode() if path.exists() else ""


# What the user asks, what the model answers turn by turn, what must be true.
BACKGROUND = [
    ("please start chrome", ['open "Chrome"\n', 'done "Chrome is open."\n'], lambda: shown("chrome")),
    ("start notepad and jot hello", ['open "Notepad"\ntype "hello"\n', 'done "Done."\n'],
     lambda: "hello" in notepad() and shown("notepad")),
    ("bring back chrome", ['open "Google Chrome"\n', 'done "Done."\n'], lambda: shown("chrome")),
    ("visit the example page", ['open "https://example.com"\n', 'done "Done."\n'], lambda: shown("example domain")),
    ("fill in my spreadsheet",
     ['open "Microsoft Excel"\n', 'type "Milk"\n', 'done "Done."\n'], lambda: shown("calc")),
    ("show my downloads", ['open "Downloads"\n', 'done "Done."\n'], lambda: shown("downloads")),
    ("start the calculator", ['open "Calculator"\n', 'type "12*3="\n', 'done "Done."\n'], lambda: shown("calculator")),
    ("start microsoft word", ['open "Microsoft Word"\n', 'say "Word is not installed."\n'], lambda: True),
]  # fmt: skip
DRIVE = [
    ("please start chrome", ['open "Chrome"\n', 'done "Chrome is open."\n'], lambda: shown("chrome")),
    ("look up the example page",
     ['open "Chrome"\n', 'press ctrl+t\ntype "example.com"\npress return\n', 'done "Done."\n'],
     lambda: shown("example domain")),
    ("save a note", [
        'open "Notepad"\n', 'type " saved by drivon"\npress ctrl+s\n',
        f'type "{str(DOCUMENTS / "drivon-note.txt")}"\n'.replace("\\", "\\\\") + "press return\n", 'done "Saved."\n'],
     lambda: (DOCUMENTS / "drivon-note.txt").exists()),
    ("fill in my spreadsheet", [
        'open "MS Excel"\n', 'type "Item\\tPrice\\nMilk\\t2\\nBread\\t3\\n"\npress ctrl+s\n',
        f'type "{str(DOCUMENTS / "drivon-sheet.ods")}"\n'.replace("\\", "\\\\") + "press return\n", 'done "Saved."\n'],
     lambda: "Milk" in sheet(DOCUMENTS / "drivon-sheet.ods")),
    ("start the calculator", ['open "Calculator"\n', 'type "12*3="\n', 'done "Done."\n'], lambda: shown("calculator")),
    ("close the calculator", ['open "Calculator"\npress alt+f4\n', 'done "Closed."\n'],
     lambda: not any(t == "Calculator" for _, t in windows())),
    ("bring back chrome", ['open "Chrome"\n', 'done "Done."\n'], lambda: shown("example domain")),
    ("chat with sara", [
        f'open "Chrome"\npress ctrl+l\ntype "{CHAT}"\npress return\n',
        'type "Hello Sara, how are you?"\npress return\n', 'done "Sent."\n'],
     lambda: shown("sent: Hello Sara, how are you?")),
]  # fmt: skip


def run(mode: str, tasks: list) -> list[str]:
    work = Path(tempfile.mkdtemp(prefix="drivon-model-"))
    script = {"log_seen": True, "say": {words: answers for words, answers, _ in tasks}}
    (work / "script.json").write_text(json.dumps(script), encoding="utf-8")
    # Into a file: a pipe that nobody reads would stop the model once it is full.
    heard = work / "model.log"
    with heard.open("w") as out:
        model = subprocess.Popen([sys.executable, HERE / "fake_openai.py", work / "script.json"], stdout=out)
    while not heard.read_text().endswith("\n"):
        time.sleep(0.1)
    port = int(heard.read_text())
    settings = {"onboarded": True, "mode": mode, "drive_consent": True, "provider": "OpenAI", "consent": ["OpenAI"]}
    failed = []
    try:
        with App(settings, FREEFALL_OPENAI_BASE_URL=f"http://127.0.0.1:{port}/v1") as app:
            start = time.monotonic()
            while "listening on" not in app.log("brain.log") and time.monotonic() - start < 60:
                time.sleep(0.2)
            # The first window of a cold start takes a while.
            while user32.GetForegroundWindow() not in [h for h, t in windows() if t == "DriVon"]:
                if time.monotonic() - start > 60:
                    break
                time.sleep(0.2)
            time.sleep(2)
            for n, (words, _, check) in enumerate(tasks):
                if words == "bring back chrome":
                    minimize("example domain" if mode == "drive" else "nothing")
                    time.sleep(1)
                press("ctrl", "shift", "space")
                time.sleep(1.2)
                write(words)
                time.sleep(0.3)
                picture(f"{mode}-{n + 1}-asked")
                press("enter")
                start, ok, asked = time.monotonic(), False, False
                time.sleep(1.5)
                while not ok and time.monotonic() - start < 25:
                    asked = asked or asks()
                    try:
                        ok = check()
                    except (OSError, KeyError, zipfile.BadZipFile):
                        ok = False
                    time.sleep(0.1)
                took = time.monotonic() - start
                time.sleep(3)
                ok = ok and check() and not asked
                if asked:
                    print("    it asked for an approval", flush=True)
                print(f"{'ok' if ok else 'FAILED'}: {mode}: {words} ({took:.1f} s)", flush=True)
                print("   ", [f"{class_of(h)}: {t}" for h, t in windows()][:8], flush=True)
                print("    keyboard:", keyboard()[:200], flush=True)
                picture(f"{mode}-{n + 1}")
                if not ok:
                    failed.append(f"{mode}: {words}")
    finally:
        model.kill()
        print(heard.read_text(), flush=True)
    return failed


def main() -> None:
    Path(sys.argv[2]).mkdir(parents=True, exist_ok=True)
    ctypes.windll.shcore.SetProcessDpiAwareness(2)
    # A Chrome that was used before: no welcome page.
    chrome = Path.home() / "AppData/Local/Google/Chrome/User Data"
    chrome.mkdir(parents=True, exist_ok=True)
    (chrome / "First Run").touch()
    save_key("OPENAI_API_KEY", b"sk-not-a-real-key")
    failed = run("background", BACKGROUND) + run("drive", DRIVE)
    if failed:
        raise SystemExit("everyday check: " + "; ".join(failed))
    print("everyday check: PASS")


if __name__ == "__main__":
    main()
