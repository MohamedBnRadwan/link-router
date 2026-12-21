# LinkRouter

LinkRouter sends every link to the right browser. It sits in place of your
default browser: when you click a link in any app, LinkRouter shows a small
picker so you can choose which browser (and which profile) opens it, or
decline the link if you didn't mean to open it.

It is built in Rust with [Tauri](https://tauri.app). Windows is supported
first; macOS and Linux come later.

![The picker](docs/picker.png)

## What works today (step 1)

- **Picker popup** for every link, with each installed browser and each of
  its profiles (Chrome, Edge, Brave, Vivaldi, Firefox and others). Press
  `1`–`9` to pick, `Esc` to close.
- **Decline a link** with a reason: *Don't open*, *Changed my mind*, or
  *I didn't click this* (for apps that open links on their own).
- **Shows which app you clicked the link in**, with the app's icon and name,
  such as Microsoft Teams or Slack, or *Unknown app* if it can't tell.
- **Local history** of every link and what you chose, kept in
  `%LOCALAPPDATA%\LinkRouter\history.jsonl`. It never leaves your PC: the app
  makes no network requests and has no telemetry.
- **Setup screen** to register LinkRouter as a browser and jump to Windows
  Settings to make it the default, plus a **How to use** page.

![The setup screen](docs/setup.png)

## Install on Windows

1. Download the file for your PC from the
   [latest release](https://github.com/MohamedBnRadwan/link-router/releases/latest):

   | Your Windows | Download |
   | --- | --- |
   | 64-bit Intel or AMD (most PCs) | [linkrouter-windows-x64.exe](https://github.com/MohamedBnRadwan/link-router/releases/latest/download/linkrouter-windows-x64.exe) |
   | ARM64 (Snapdragon / Copilot+ PCs, Surface Pro X) | [linkrouter-windows-arm64.exe](https://github.com/MohamedBnRadwan/link-router/releases/latest/download/linkrouter-windows-arm64.exe) |
   | 32-bit (older PCs) | [linkrouter-windows-x86.exe](https://github.com/MohamedBnRadwan/link-router/releases/latest/download/linkrouter-windows-x86.exe) |

   Not sure? Open *Settings > System > About* and look at *System type*.
   Each release also has a `SHA256SUMS.txt` file to check the download.
   The app isn't code-signed yet, so Windows SmartScreen may warn you the
   first time: click *More info*, then *Run anyway*.
2. Put it somewhere permanent, such as
   `%LOCALAPPDATA%\Programs\LinkRouter\` (renaming it to `linkrouter.exe` is
   fine). Windows remembers
   this path, so if you move the file later, register again.
3. Run it. The setup screen opens.
4. Click **Register**.
5. Click **Open Settings**. On LinkRouter's page in *Settings > Apps >
   Default apps*, set LinkRouter as the default for **HTTP** and **HTTPS**.
   The setup screen shows a check mark on both steps when it's done.

WebView2 is required. It ships with Windows 11 and current Windows 10.

## How to use

Click a link in any app, such as Teams, Slack, Outlook or a PDF reader.
Instead of opening a browser straight away, Windows hands the link to
LinkRouter and the picker appears.

At the top, the picker shows **which app you clicked the link in**, with that
app's icon, for example *You clicked this link in Slack*. LinkRouter finds the
app from the process that asked Windows to open the link, skipping helpers
such as `cmd.exe`. If it can't tell, it shows *Unknown app*. Below that come
the link's site, the full link and your browsers.

| To... | Do this |
| --- | --- |
| Open the link in a browser | Click the browser, or press its number `1`–`9` |
| Open it in a specific profile | Pick the row for that profile, such as *Google Chrome (Work)* |
| Copy the link without opening it | Click **Copy** |
| Decide not to open it | Click **Don't open** |
| Drop a link you clicked but no longer need | Click **Changed my mind** |
| Report a link an app opened on its own | Click **I didn't click this** |
| Just close the picker | Press `Esc` or the window's close button |

Each choice is saved to your local history with the app that opened the
link. The *I didn't click this* entries will feed the upcoming insights
screen, so you can spot and block apps that open links by themselves.

The setup screen also has a **How to use** page with the same guide inside
the app.

![How to use page](docs/help.png)

### Your privacy

The history lives only in `%LOCALAPPDATA%\LinkRouter\history.jsonl`, with
one line per link. LinkRouter makes no network requests and has no
telemetry, and its window can't load anything from the internet. Delete the
file at any time to clear your history.

### Uninstall

Click **Unregister** on the setup screen (or run
`linkrouter.exe --unregister`), choose another default browser in Windows
Settings, then delete `linkrouter.exe` and, if you like, the
`%LOCALAPPDATA%\LinkRouter` folder.

### Command line

| Command | What it does |
| --- | --- |
| `linkrouter.exe` | Opens the setup screen |
| `linkrouter.exe <url>` | Opens the picker for that link (this is what Windows runs) |
| `linkrouter.exe --register` | Registers LinkRouter as a browser for the current user |
| `linkrouter.exe --unregister` | Removes that registration |

## Build

To publish a new release, push a version tag (for example
`git tag v0.2.0 && git push origin v0.2.0`). The Release workflow builds the
x64, x86 and ARM64 files and attaches them to a GitHub Release.

```sh
cargo build --release -p linkrouter     # target/release/linkrouter.exe
cargo test --workspace
```

Building the app on Windows needs the
[Tauri prerequisites](https://tauri.app/start/prerequisites/) (Rust with the
MSVC toolchain). The `linkrouter-core` crate builds and tests on any OS.

## Layout

| Path | What it is |
| --- | --- |
| `crates/linkrouter-core` | Links, browsers, profile parsing, the history log. Pure Rust, tested on every OS. |
| `crates/linkrouter-platform` | Windows integration: browser discovery, registration, finding the source app. Stubs elsewhere for now. |
| `src-tauri` | The app: command-line handling and the commands the UI calls. |
| `ui` | The picker and setup screens (plain HTML, CSS and JS, no build step). |

## Roadmap

1. ~~Windows core and the picker popup~~
2. Simple rules ("links from Teams open in Edge (Work)") and a
   *remember this* box in the picker
3. Private link insights built from the local history, with suggested rules
4. Tray icon, pause toggle, installer, then macOS and Linux
