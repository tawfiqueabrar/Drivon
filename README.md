<img src="clients/app/icon.svg" width="88" alt="">

# DriVon

Talk to your Windows PC, and it does the work. DriVon sees your screen,
listens while you speak, and clicks and types for you. In Live it starts
acting before you finish the sentence.

DriVon is the Windows version of
[Freefall](https://github.com/walidboulanouar/freefall), the open-source Mac
app. It uses Freefall's brain and Windows backends, with a new Windows app
around them. Windows 10 (version 2004 or later) and Windows 11, 64-bit.

## Install

1. Download `DriVon-<version>-x64.msi` from
   [Releases](https://github.com/tawfiqueabrar/Drivon/releases) and open it.
   To check the download, compare `Get-FileHash DriVon-*.msi` with
   `SHA256SUMS.txt` on the same page.
2. The installer is not code-signed yet, so Windows may say it protected your
   PC. Choose **More info**, then **Run anyway**.
3. DriVon opens its setup:
   1. **Model**: pick who does the thinking and paste one key. A
      [Gemini key](https://aistudio.google.com/apikey) has a free tier and also
      runs Live. The next page names every company that gets your screen or
      voice, and nothing is sent before you agree.
   2. **Permissions**: the microphone, and how far DriVon may go.
   3. **Voice**: the keys to hold or press, and the language you speak.
   4. **Try it**: say your first task.

DriVon then waits next to the clock.

## Use it

| Press | To |
| --- | --- |
| **Ctrl + Alt + L** | turn Live on or off: it listens all the time and acts while you talk |
| **Ctrl + Space** (hold) | say one task, then let go |
| **Ctrl + Shift + Space** | open DriVon and type a task |
| **Esc** twice | stop everything |

You can change the first three in Settings.

DriVon acts in one of three ways:

- **Background** clicks and types inside app windows while you keep your mouse
  and keyboard. Some apps ignore it, and shortcuts such as Ctrl+S do not work
  this way.
- **Drive** uses the real mouse and keyboard, so it works in every app. Touch
  the mouse to take over.
- **Dry-run** only shows what it would do.

Sending, deleting, paying and signing in ask you first. While DriVon looks at
the screen, Windows may draw a thin yellow frame around it.

## Models

Live needs a Gemini or an OpenAI key. Typed and push-to-talk tasks also work
with OpenRouter, Anthropic, DeepSeek, a local Ollama model, or a ChatGPT plan
through the Codex CLI. Push to talk needs a Gemini or an OpenAI key too, to
turn your voice into text: there is no speech model built in for Windows.

Keys stay in Windows Credential Manager. While you use it, DriVon sends your
screen, your voice and the text of the app you use to the company whose model
you picked, after you agree once. [SECURITY.md](SECURITY.md) has the details.

## How it works

```
 DriVon.exe (Rust)                         the brain (Python, bundled)
 tray icon, windows, companion   <----->   plans, checks risk, talks to
 screen capture, UI Automation   loopback  the model you picked, runs Live
 mouse, keyboard, mic, speakers  WebSocket
```

| Folder | Holds |
| --- | --- |
| `clients/app` | the DriVon app: its engine, the overlay, the Windows side and the screens (`ui`) |
| `clients/windows`, `clients/core` | screen capture, UI Automation and input, and the shared client code |
| `clients/windows/packaging` | the installer |
| `src/freefall` | the brain |
| `protocol` | what the two say to each other |

## Build it

You need Rust 1.92 or later with the Visual C++ build tools, Python 3.13 and
the .NET SDK.

```powershell
python -m pip install -e ".[dev]"
$env:DRIVON_PYTHON = (Get-Command python).Source
cargo run --manifest-path clients/Cargo.toml -p freefall-app --bin DriVon

pwsh clients/windows/packaging/build-msi.ps1   # the installer, in packaging\out
```

Tests:

```powershell
python -m pytest
$env:DRIVON_TEST_PYTHON = $env:DRIVON_PYTHON    # test the app against the brain too
cargo test --manifest-path clients/Cargo.toml
```

`.github/workflows/windows.yml` runs these on Windows. It also uses the built
app on a real desktop, with a scripted model and a recorded voice
(`clients/app/tests/desktop.py`), then installs it, starts it and removes it.
Pushing a tag such as `v0.3.0` puts the installer on the Releases page.

## Licence

MIT. Copyright (c) 2026 Freefall contributors. See [LICENSE](LICENSE).
