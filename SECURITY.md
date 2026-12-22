# Security

DriVon sees your screen, hears you, and can use your mouse and keyboard. Treat
it like any tool with those powers.

Report a vulnerability privately through this repository's **Security** tab,
not in a public issue.

## What it does to protect you

- **Nothing leaves before you agree.** DriVon names the companies that will
  get your screen, voice and app text, and connects only after you say yes.
  You can take that back in Settings, Privacy. Nothing goes to the makers of
  DriVon.
- **You can always stop it.** Esc twice ends the task and Live. In Drive,
  touching the mouse or keyboard pauses it.
- **It asks first** before it sends a message, deletes, pays or signs in. You
  can turn this off in Settings, Safety.
- **Passwords.** What is in a password field is never read. Password fields of
  the app in front are painted black in the pictures the model gets. That is
  best effort: a field an app does not report to Windows, or one that appeared
  less than about half a second ago, can still show, as the dots you see.
- **Keys** are in Windows Credential Manager, never in a file or a log. The
  brain gets only the keys that the chosen models need.
- **Only this PC can reach the brain.** It listens on 127.0.0.1, and the app
  and the brain prove to each other that they belong together.
- **`open` is narrow.** The model can open web links, mail drafts, your own
  folders and installed apps, never a file, a script or a command.

## Good to know

- Your task history and logs are plain files in `%LOCALAPPDATA%\DriVon`. They
  hold what you asked for and what was typed.
- The installer and `DriVon.exe` are not code-signed yet.
- With the Local model, the screen stays on this PC. Live always needs Google
  or OpenAI.
