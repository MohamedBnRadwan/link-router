<p align="center">
  <img src="docs/banner.png" alt="LinkRouter: every link in the right browser" width="100%">
</p>

<p align="center">
  <a href="https://github.com/MohamedBnRadwan/link-router/actions/workflows/ci.yml"><img src="https://github.com/MohamedBnRadwan/link-router/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
</p>

<p align="center">
  <a href="#install-on-windows">Windows</a> ·
  <a href="#install-on-linux-or-macos-beta">Linux and macOS</a> ·
  <a href="#how-to-use">How to use</a> ·
  <a href="#your-privacy">Privacy</a> ·
  <a href="#build">Build</a> ·
  <a href="#roadmap">Roadmap</a>
</p>

<p align="center">
  <a href="https://apps.microsoft.com/detail/9NC9HHRCLQ75"><img src="https://get.microsoft.com/images/en-us%20dark.svg" alt="Get it from Microsoft" width="200"></a>
</p>

<p align="center">
  <a href="#install-on-linux-or-macos-beta"><img src="docs/badges/linux.svg" alt="Get the beta for Linux" height="44"></a>
  <a href="#install-on-linux-or-macos-beta"><img src="docs/badges/macos.svg" alt="Get the beta for macOS" height="44"></a>
</p>

LinkRouter takes the place of your default browser. When you click a link in any
app, it shows a small picker so you can choose which browser and profile opens
it, or decide not to open it.

It is built in Rust with [Tauri](https://tauri.app). The Windows version
comes first; the Linux and macOS versions are in beta.

## What it does

<table>
  <tr>
    <td width="64"><img src="docs/icons/picker.svg" width="44" alt=""></td>
    <td width="50%"><b>Pick a browser</b><br>A small picker opens for every link. Click a browser or press <kbd>1</kbd> to <kbd>9</kbd>.</td>
    <td width="64"><img src="docs/icons/profiles.svg" width="44" alt=""></td>
    <td width="50%"><b>Profiles too</b><br>Each Chrome, Edge, Brave, Vivaldi or Firefox profile gets its own row, with the browser's icon and your account picture.</td>
  </tr>
  <tr>
    <td width="64"><img src="docs/icons/readable.svg" width="44" alt=""></td>
    <td width="50%"><b>Easy-to-read links</b><br>Who runs the site is in bold. The path and each parameter are shown in full.</td>
    <td width="64"><img src="docs/icons/warning.svg" width="44" alt=""></td>
    <td width="50%"><b>Fake link warnings</b><br>Spots tricks such as <i>rnicrosoft.com</i> posing as Microsoft.</td>
  </tr>
  <tr>
    <td width="64"><img src="docs/icons/remember.svg" width="44" alt=""></td>
    <td width="50%"><b>Remembered choices</b><br>Always open a whole site, one page or one exact link in the browser you chose. Change it any time.</td>
    <td width="64"><img src="docs/icons/source.svg" width="44" alt=""></td>
    <td width="50%"><b>Where it came from</b><br>Shows which app you clicked the link in, such as Slack or Teams.</td>
  </tr>
  <tr>
    <td width="64"><img src="docs/icons/decline.svg" width="44" alt=""></td>
    <td width="50%"><b>Say no</b><br>Cancel a link, or block the app or site it came from.</td>
    <td width="64"><img src="docs/icons/private.svg" width="44" alt=""></td>
    <td width="50%"><b>Private</b><br>History stays on your PC. No telemetry.</td>
  </tr>
</table>

<p align="center">
  <img src="docs/picker.png" alt="The picker, with a list of browsers for a github.com link" width="380">
  <img src="docs/warning.png" alt="A warning that login.rnicrosoft.com only looks like Microsoft" width="380">
</p>

## Install on Windows

### From the Microsoft Store

Get [LinkRouter: Browser Picker](https://apps.microsoft.com/detail/9NC9HHRCLQ75) from the Microsoft Store. It is
signed, the Store keeps it up to date, and Windows registers it as a browser
when it installs. Open **LinkRouter** from the Start menu and click **Open
Settings** to make it your default browser.

### With the installer

1. Open the latest successful [CI run](https://github.com/MohamedBnRadwan/link-router/actions/workflows/ci.yml?query=branch%3Amain+is%3Asuccess)
   and download `linkrouter-setup-x64` under *Artifacts*. You need to be signed
   in to GitHub. From version 0.4.0, the installer is also on the
   [releases page](https://github.com/MohamedBnRadwan/link-router/releases/latest).
2. Unzip it, run the installer and accept the terms. It installs LinkRouter for
   your account only, adds it to the Start menu and registers it as a browser.
3. Open **LinkRouter** from the Start menu and click **Open Settings**. Set
   LinkRouter as the default for **HTTP** and **HTTPS**. The setup screen shows
   a check mark on both steps when it's done.

The installer isn't signed yet, so Windows SmartScreen may warn you. Click *More
info*, then *Run anyway*.

<p align="center">
  <img src="docs/setup.png" alt="The setup screen" width="380">
</p>

### Without installing

Each [release](https://github.com/MohamedBnRadwan/link-router/releases/latest) has a single `.exe` that runs
without an installer:

| Your Windows | Download |
| --- | --- |
| 64-bit Intel or AMD (most PCs) | [linkrouter-windows-x64.exe](https://github.com/MohamedBnRadwan/link-router/releases/latest/download/linkrouter-windows-x64.exe) |
| ARM64 (Snapdragon and Copilot+ PCs) | [linkrouter-windows-arm64.exe](https://github.com/MohamedBnRadwan/link-router/releases/latest/download/linkrouter-windows-arm64.exe) |
| 32-bit (older PCs) | [linkrouter-windows-x86.exe](https://github.com/MohamedBnRadwan/link-router/releases/latest/download/linkrouter-windows-x86.exe) |

Not sure which one? Look at *System type* in *Settings > System > About*. Put the
file somewhere permanent, open it, click **Register**, then **Open Settings**.
Register again if you move the file. `SHA256SUMS.txt` is there to check the
download.

LinkRouter needs WebView2, which comes with Windows 11 and current Windows 10.

## Install on Linux or macOS (beta)

These versions are new and have been tried only on test machines. Please
[report](https://github.com/MohamedBnRadwan/link-router/issues/new) anything that
doesn't work, and say which system you use.

| Your system | Download |
| --- | --- |
| Ubuntu, Debian and others with `.deb` packages | [linkrouter-linux-x64.deb](https://github.com/MohamedBnRadwan/link-router/releases/download/beta-1/linkrouter-linux-x64.deb) |
| Fedora, openSUSE and others with `.rpm` packages | [linkrouter-linux-x64.rpm](https://github.com/MohamedBnRadwan/link-router/releases/download/beta-1/linkrouter-linux-x64.rpm) |
| macOS 12 or later, Intel or Apple silicon | [linkrouter-macos.dmg](https://github.com/MohamedBnRadwan/link-router/releases/download/beta-1/linkrouter-macos.dmg) |

The Linux packages are for 64-bit Intel and AMD computers, with Ubuntu 22.04,
Debian 12 or anything newer.

**On Linux**, install the package, open **LinkRouter** from your apps and click
**Make default**. On Ubuntu and Debian, you can install it with
`sudo apt install ./linkrouter-linux-x64.deb`.

**On macOS**, open the `.dmg` and drag **LinkRouter** to your Applications folder.
Apple hasn't checked this beta, so macOS blocks it the first time:

1. Open LinkRouter, and close the warning.
2. Go to *System Settings > Privacy & Security*, scroll down to the message about
   LinkRouter and click **Open Anyway**.
3. In LinkRouter, click **Make default**. macOS asks you to confirm.

Two things work differently from Windows. Links from Flatpak and Snap apps show
*Unknown app*, because Linux doesn't say which app opened them. **Check for
updates** doesn't find new betas, so look on the
[releases page](https://github.com/MohamedBnRadwan/link-router/releases).

To remove LinkRouter, choose another default browser first. Then uninstall the
package, or move the app to the Trash.

## How to use

Click a link in any app, such as Teams, Slack, Outlook or a PDF reader. Windows
hands it to LinkRouter, and the picker appears.

| To... | Do this |
| --- | --- |
| Open the link in a browser | Click the browser, or press its number `1`–`9` |
| Open it in a specific profile | Pick the row for that profile, such as *Google Chrome (Work)* |
| Skip the picker from now on | Tick **Always open in the browser I pick**, choose the whole site, this page or this exact link, then pick a browser |
| Copy the link without opening it | Click **Copy** |
| Not open it | Click **Cancel** or press `Esc` |
| Report a link an app opened on its own, and block the app or site | Click **I didn't click this** |
| Change or remove a remembered choice or a block | Open LinkRouter, then **Rules and sites** |

The same guide is inside the app, under **How to use** on the setup screen.

### Link checks

LinkRouter looks for tricks in the address itself:

- lookalike names, such as `rnicrosoft`, `paypa1` or Cyrillic letters
- names one letter away from a well-known one
- a real address used as a decoy, such as `paypal.com.example.net` or
  `microsoft.com@example.net`
- bare IP addresses, endings popular with scams, short links and unencrypted HTTP

The check runs on your PC against a built-in list of well-known names in
[`safety.rs`](crates/linkrouter-core/src/safety.rs). It can't tell whether the
page itself is safe, and it doesn't know every company, so no warning isn't a
guarantee.

For a page on shared hosting, such as `someone.github.io`, the picker names the
service and the customer, because the page isn't the hosting company's own.

### Rules and sites

<p align="center">
  <img src="docs/rules.png" alt="The Rules and sites window, with remembered choices, blocked sites, blocked apps and recently blocked links" width="460">
</p>

**Rules and sites** on the setup screen opens a window with:

- **Remembered choices.** Each covers a whole site, one page with any parameters,
  or one exact link. Choose another browser or profile, make a link or page
  cover more, or remove it. If several fit, the one that covers the least wins.
  A link that looks dangerous still shows the picker.
- **Blocked sites and apps.** Their links close without showing the picker. Type
  a site to block it here. To block an app, click **I didn't click this** when it
  opens a link.
- **Recently blocked links.** Look here if a link won't open.

A site covers its subdomains. Blocking a site also removes the choices saved for
its pages and links.

### The app a link came from

LinkRouter finds the app from the process that asked Windows to open the link,
skipping helpers such as `cmd.exe`. If it can't tell, it shows *Unknown app*.

### Start with Windows

LinkRouter doesn't need to run in the background, because Windows starts it for
each link. **Start with Windows** on the setup screen only adds a tray icon that
opens the setup screen.

### Updates

Press **Check for updates** on the setup screen. LinkRouter says whether you're up
to date, and a button opens the download page if there is a newer version. It
looks only at the [releases page](https://github.com/MohamedBnRadwan/link-router/releases),
not at CI builds, and never checks on its own. The Microsoft Store version has no
button, because the Store updates it.

### Your privacy

Your history and rules stay on this PC, in `history.jsonl` and
`rules.json` in `%LOCALAPPDATA%\LinkRouter`. LinkRouter never sends them
anywhere and has no telemetry. Delete the files at any time to clear them.
On Linux they are in `~/.local/share/LinkRouter`, and on macOS in
`~/Library/Application Support/LinkRouter`.

LinkRouter goes online only when you press **Check for updates**. It then asks
GitHub for the newest version number and sends nothing about you or your links.
The full text is in [Terms and privacy](src-tauri/terms.txt), with
[its own version](src-tauri/terms-unix.txt) for Linux and macOS.

### Uninstall

Choose another default browser in Windows Settings, then uninstall LinkRouter
from *Settings > Apps*. Tick *Delete the application data* to remove your history
too.

If you use the single `.exe`, click **Unregister** on the setup screen, then
delete the file and, if you like, the `%LOCALAPPDATA%\LinkRouter` folder.

### Command line

| Command | What it does |
| --- | --- |
| `linkrouter.exe` | Opens the setup screen |
| `linkrouter.exe <url>` | Opens the picker for that link (this is what Windows runs) |
| `linkrouter.exe --register` | Registers LinkRouter as a browser for the current user |
| `linkrouter.exe --unregister` | Removes that registration and turns off starting with Windows |
| `linkrouter.exe --accept-terms` | Records that you accept `src-tauri/terms.txt` (used by the installer) |
| `linkrouter.exe --background` | Shows only the tray icon |

## Build

Building on Windows needs the
[Tauri prerequisites](https://tauri.app/start/prerequisites/) (Rust with the MSVC
toolchain). `linkrouter-core` builds and tests on any OS.

```sh
cargo build --release -p linkrouter     # target/release/linkrouter.exe
cargo test --workspace
```

| Script | What it builds |
| --- | --- |
| `scripts/build-installer.ps1` | The installer. Also needs Node.js. |
| `scripts/build-msix.ps1` | The Microsoft Store package |
| `scripts/build-site.mjs` | The [website](https://mohamedbnradwan.github.io/link-router/), from `site` |
| `scripts/build-images.mjs` | All icons, Store images and README screenshots, from `msix/art/icon.svg` |

To publish a release, set the new version in `Cargo.toml` and
`src-tauri/tauri.conf.json`, run `cargo check` to update `Cargo.lock`, and push
it. Then push a tag with the same version, for example
`git tag v0.5.1 && git push origin v0.5.1`. The Release workflow checks that they
match, builds the installers and `.exe` files for x64, x86 and ARM64, and
attaches them to a GitHub Release. **Check for updates** finds it from there.

The Linux and macOS packages are built with `npx @tauri-apps/cli@2 build` in
`src-tauri`. To publish a new beta of them, change `beta-1` to the next number
here and in `scripts/build-site.mjs`, then push a tag with that name before the
website goes out. The Beta workflow tries the app on a Mac and publishes a
pre-release, which Windows users aren't offered.

### Microsoft Store package (MSIX)

1. Reserve the app name in [Partner Center](https://partner.microsoft.com/dashboard).
2. Copy the values from *Product identity* into `msix/identity.json`:
   *Package/Identity/Name*, *Package/Identity/Publisher* and
   *Package/Properties/PublisherDisplayName*. `displayName` is the reserved name,
   *LinkRouter: Browser Picker*.
3. Run `.\scripts\build-msix.ps1`. It builds x64, x86 and ARM64 and writes
   `target\msix\LinkRouter_<version>.msixbundle`, which is the file to upload.
   The Store signs it.

The packaged version differs from the installer in a few ways:

- Windows registers it as a browser from `msix/AppxManifest.xml`, not the
  registry.
- Its history is in `%LOCALAPPDATA%\Packages\<package>\LocalState`, and Windows
  deletes it on uninstall.
- Windows often doesn't say which app opened the link. LinkRouter then shows the
  app that was in front, as *You probably clicked this link in...*.

The images to upload to the Store listing are in `msix/store`.

## Layout

| Path | What it is |
| --- | --- |
| `crates/linkrouter-core` | Links, browsers, profile parsing, the history log. Pure Rust, tested on every OS. |
| `crates/linkrouter-platform` | Integration with Windows, Linux and macOS: browser discovery, registration, finding the source app. |
| `src-tauri` | The app: command-line handling and the commands the UI calls. |
| `msix` | Store package manifest, identity, icons and listing images. |
| `scripts` | Builds the installer, the Store package and the images. |
| `site` | The website, published by GitHub Pages. |
| `ui` | The picker, setup and rules screens (plain HTML, CSS and JS, no build step). |

## Roadmap

1. ~~Windows core and the picker popup~~
2. Simple rules ("links from Teams open in Edge (Work)"), after
   ~~remembered sites, blocking and fake link warnings~~
3. Private link insights built from the local history, with suggested rules
4. ~~Installer, Store package and tray icon~~, pause toggle, then macOS and Linux (in beta)
