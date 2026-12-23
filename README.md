<p align="center"><img src="clients/app/icon.svg" width="96" alt=""></p>
<h1 align="center">DriVon</h1>
<p align="center"><b>Talk to your Windows PC, and it does the work while you are still talking.</b></p>

<p align="center">
  <a href="https://github.com/tawfiqueabrar/Drivon/releases/latest"><img src="https://img.shields.io/github/v/release/tawfiqueabrar/Drivon?label=release&color=2F4DF5" alt="Latest release"></a>
  <a href="https://github.com/tawfiqueabrar/Drivon/actions/workflows/windows.yml"><img src="https://github.com/tawfiqueabrar/Drivon/actions/workflows/windows.yml/badge.svg" alt="Windows tests"></a>
  <img src="https://img.shields.io/badge/Windows-10%20and%2011-2F4DF5" alt="Windows 10 and 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2F4DF5" alt="License: MIT"></a>
</p>

<p align="center">
  <a href="https://github.com/tawfiqueabrar/Drivon/releases/latest/download/DriVon-Windows-x64.msi"><img src="https://img.shields.io/badge/Download-DriVon%20for%20Windows-2F4DF5?style=for-the-badge" alt="Download DriVon for Windows"></a>
</p>

DriVon sees your screen, listens while you speak, and clicks and types for you.
Say "open Excel and make a list with milk and bread", and in Live it starts
before you finish the sentence. It is free and open source. You bring a key for
the model you like; Google's Gemini has a free tier.

![DriVon typed this table into LibreOffice Calc on Windows and saved it](docs/images/spreadsheet.png)

## What it does

- **Acts while you talk.** Live listens all the time and works during your
  sentence. Or hold a shortcut, or type.
- **Works in your apps.** It opens and closes apps, types, clicks, fills in
  tables, saves files and sends chats.
- **Does not ask back.** What you tell it to do is approved. See
  [when it asks](#when-it-asks).
- **Your choice of model.** Gemini, OpenAI, Anthropic, OpenRouter, DeepSeek, a
  model on your own PC, or your ChatGPT plan.
- **Always yours to stop.** Press Esc twice, or touch the mouse in Drive.
- **Private by design.** Keys stay in Windows, nothing is sent before you
  agree, and nothing goes to the makers of DriVon.

## Contents

- [Install](#install)
- [Use it](#use-it)
- [Options](#options)
- [Models and keys](#models-and-keys)
- [What leaves your PC](#what-leaves-your-pc)
- [If something goes wrong](#if-something-goes-wrong)
- [How it works](#how-it-works)
- [Build it](#build-it)
- [Help and contributing](#help-and-contributing)

## Install

You need 64-bit Windows 11, or Windows 10 version 2004 or later, a microphone
for talking to it, and a key for one model. A
[Gemini key](https://aistudio.google.com/apikey) has a free tier and runs
everything, Live included.

1. Download
   [DriVon-Windows-x64.msi](https://github.com/tawfiqueabrar/Drivon/releases/latest/download/DriVon-Windows-x64.msi)
   and open it. To check the download first, compare
   `Get-FileHash DriVon-Windows-x64.msi` with `SHA256SUMS.txt` on the
   [release page](https://github.com/tawfiqueabrar/Drivon/releases/latest).
2. The installer is not code-signed yet, so Windows may say it protected your
   PC. Choose **More info**, then **Run anyway**.
3. DriVon opens its setup, four short steps:

| 1. Model | 2. Permissions |
| --- | --- |
| Pick who does the thinking and paste its key. The page after it names every company that gets your screen or voice. Nothing is sent before you agree. | Allow the microphone, and pick how DriVon acts. **Drive** suits everyday work such as Excel and chats. |
| ![Pick your model](docs/images/setup-model.png) | ![Permissions](docs/images/setup-permissions.png) |

| 3. Voice | 4. Try it |
| --- | --- |
| See the keys to hold or press, and pick the language you speak. | Say your first task. |
| ![Voice](docs/images/setup-voice.png) | ![Try it](docs/images/setup-try.png) |

DriVon then waits next to the clock. To update, open a newer installer: your
settings and keys stay. To remove it, use Windows Settings, Apps.

## Use it

| Press | To |
| --- | --- |
| **Ctrl + Alt + L** | turn Live on or off: it listens all the time and acts while you talk |
| **Ctrl + Space** (hold) | say one task, then let go |
| **Ctrl + Shift + Space** | open DriVon and type a task |
| **Esc** twice | stop everything |

| Type or hold to talk | Live |
| --- | --- |
| ![The DriVon window](docs/images/window.png) | ![Live is on, with the words it heard](docs/images/live.png) |

Some things to say:

- "Open Chrome and look up the weather for tomorrow."
- "Open Excel, make a list with milk 2 and bread 3, and save it as shopping."
- "Open WhatsApp and tell Sara I am on my way."
- "Close Notepad."

The blue and lime arrow next to your pointer shows what DriVon is doing:
listening, thinking, working or done. While DriVon looks at the screen,
Windows may draw a thin yellow frame around it.

### Three ways to act

- **Drive** uses the real mouse and keyboard, so it works in every app. Touch
  the mouse to take over.
- **Background** clicks and types inside app windows while you keep your mouse
  and keyboard. Some apps ignore it, and shortcuts such as Ctrl+S do not work
  this way.
- **Dry-run** only shows what it would do.

### When it asks

DriVon does what you tell it without asking back: opening and closing apps,
typing, sending a chat. It asks only before it pays, deletes or uses a password
when you did not ask for that, for example because a web page told it to, and
before it types a command that weakens Windows' own protection. It refuses
to type known commands that wipe a disk or a folder.

To confirm every send, delete and purchase yourself, turn on **Ask me before
every risky step** in Settings, Safety.

## Options

Open Settings with the gear in the DriVon window.

| Page | What you can change |
| --- | --- |
| General | how it acts, the companion arrow, starting with Windows |
| Voice | spoken replies, the voice and its speed, the microphone, your language |
| Models | the model, the Live model and your keys |
| Safety | asking before every risky step, and Private mode, where DriVon sees and uses one app only |
| Shortcuts | the three key combinations |
| Privacy | who gets your data, taking your agreement back, what DriVon remembers |

| | |
| --- | --- |
| ![General](docs/images/settings-general.png) | ![Voice](docs/images/settings-voice.png) |
| ![Models](docs/images/settings-models.png) | ![Safety](docs/images/settings-safety.png) |
| ![Shortcuts](docs/images/settings-shortcuts.png) | ![Privacy](docs/images/settings-privacy.png) |

The clock button in the DriVon window opens History: every task, each step it
took and how long it needed.

## Models and keys

| Model | Tasks | Live | Key |
| --- | --- | --- | --- |
| Gemini | yes | yes | [Google AI Studio](https://aistudio.google.com/apikey), free tier |
| OpenAI | yes | yes | [OpenAI](https://platform.openai.com/api-keys) |
| OpenRouter, Anthropic, DeepSeek | yes | no | from each company |
| Local | yes | no | none, runs on your PC with [Ollama](https://ollama.com/download) |
| ChatGPT plan | yes | no | none, uses the Codex CLI you signed in to |

Hold to talk needs a Gemini or an OpenAI key as well, to turn your voice into
text: there is no speech model built in for Windows.

## What leaves your PC

| What | When | Who gets it |
| --- | --- | --- |
| Pictures of your screen and the text of the app you use | while a task or Live runs | the company whose model you picked |
| Your voice | while you hold the shortcut, or while Live is on | the company that turns it into text, or the Live model's company |
| Your keys | with each request | only the company each key belongs to |

DriVon names these companies and waits for your yes before anything is sent.
Keys are kept in Windows Credential Manager. Private mode, in Settings, Safety,
limits DriVon to one app. With the Local model, tasks you type stay on your PC.
[SECURITY.md](SECURITY.md) has the details and the limits.

## If something goes wrong

| You see | Try |
| --- | --- |
| It cannot hear you | Windows Settings, Privacy & security, Microphone: let desktop apps use it. Then pick the microphone in Settings, Voice. |
| "Live is out of quota" | The key is over its limit. Wait a little, or use a key with more quota. |
| Nothing happens in an app | Switch to **Drive**. Some apps ignore Background. |
| It cannot use a window that runs as administrator | Windows does not allow it. Start that app normally. |
| A shortcut does nothing | Another program uses it. Pick a different one in Settings, Shortcuts. |
| Anything else | Settings, About, **Open the logs**, and open an [issue](https://github.com/tawfiqueabrar/Drivon/issues). Look through a log for private text before you share it. |

## How it works

```mermaid
flowchart LR
    Y[You: voice or text] --> B
    S[Screen and app text] --> B
    B[Brain<br/>plans one step at a time] <--> M[The model you picked]
    B --> G{Safety check}
    G -->|each step, as it is written| A[DriVon acts<br/>mouse, keyboard, apps]
    A -->|fresh picture| S
    Y -.->|Esc twice| A
```

`DriVon.exe` (Rust) has the windows, the companion, screen capture, sound and
input. The brain (Python, inside the installer) plans, checks and talks to the
model. The two speak over a connection that stays on your PC.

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
`everyday.yml`, started by hand, does everyday tasks in Chrome, a spreadsheet,
Notepad and a chat page (`clients/app/tests/everyday.py`).
A tag such as `v0.3.0` runs all of `windows.yml`, and only if it passes puts the
installer on the Releases page. Create the release as a pre-release: the run
adds the files and makes it the latest one.

## Help and contributing

Questions, bugs and ideas are welcome as
[issues](https://github.com/tawfiqueabrar/Drivon/issues). For a change, open a pull request with a
test that shows it. Report a security problem privately, as
[SECURITY.md](SECURITY.md) says, and never post a key or a log with private
text.

## Licence and thanks

MIT, see [LICENSE](LICENSE). Copyright (c) 2026 Freefall contributors.

DriVon is built on [Freefall](https://github.com/walidboulanouar/freefall), the
open-source screen and voice agent. It uses Freefall's brain and Windows
backends, with its own Windows app, look and setup.
