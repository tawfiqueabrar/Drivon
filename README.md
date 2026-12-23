<img src="clients/app/icon.svg" width="88" alt="">

# DriVon

Talk to your Windows PC, and it does the work. DriVon sees your screen,
listens while you speak, and clicks and types for you. In Live it starts
acting before you finish the sentence.

DriVon is the Windows version of
[Freefall](https://github.com/walidboulanouar/freefall), the open-source Mac
app. It uses Freefall's brain and Windows backends, with a new Windows app
around them.

![DriVon typed this table into LibreOffice Calc on Windows and saved it](docs/images/spreadsheet.png)

- [Install](#install)
- [Use it](#use-it)
- [Options](#options)
- [Models and keys](#models-and-keys)
- [If something goes wrong](#if-something-goes-wrong)
- [Build it](#build-it)

## Install

You need 64-bit Windows 11, or Windows 10 version 2004 or later, a microphone
for talking to it, and a key for one model. A
[Gemini key](https://aistudio.google.com/apikey) has a free tier and runs
everything, Live included.

1. Download `DriVon-<version>-x64.msi` from
   [Releases](https://github.com/tawfiqueabrar/Drivon/releases) and open it.
   To check the download, compare `Get-FileHash DriVon-*.msi` with
   `SHA256SUMS.txt` on the same page.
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

Keys stay in Windows Credential Manager. While you use it, DriVon sends your
screen, your voice and the text of the app you use to the company whose model
you picked, after you agree once. [SECURITY.md](SECURITY.md) has the details.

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
`everyday.yml`, started by hand, does everyday tasks in Chrome, a spreadsheet,
Notepad and a chat page (`clients/app/tests/everyday.py`).
Pushing a tag such as `v0.3.0` puts the installer on the Releases page.

## Licence

MIT. Copyright (c) 2026 Freefall contributors. See [LICENSE](LICENSE).
