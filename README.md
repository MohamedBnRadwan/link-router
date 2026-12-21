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
- **Shows which app opened the link**, such as Microsoft Teams or Slack.
- **Local history** of every link and what you chose, kept in
  `%LOCALAPPDATA%\LinkRouter\history.jsonl`. It never leaves your PC: the app
  makes no network requests and has no telemetry.
- **Setup screen** to register LinkRouter as a browser and jump to Windows
  Settings to make it the default.

![The setup screen](docs/setup.png)

## Try it on Windows

1. Download `linkrouter.exe` from the latest
   [CI run](https://github.com/MohamedBnRadwan/link-router/actions) (artifact
   `linkrouter-windows-x64`), or build it yourself (below). Put it somewhere
   permanent, such as `%LOCALAPPDATA%\Programs\LinkRouter\`.
2. Run it. On the setup screen, click **Register**, then **Open Settings**
   and choose LinkRouter as the default for HTTP and HTTPS.
3. Click a link in any app.

To undo, click **Unregister** on the setup screen (or run
`linkrouter.exe --unregister`) and pick another default browser in Settings.

WebView2 is required. It ships with Windows 11 and current Windows 10.

## Build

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
