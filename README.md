# Snipr

**Snip any text on your screen. Instantly.**

[![Latest release](https://img.shields.io/github/v/release/rkoalsi/Snipr?label=latest%20release)](https://github.com/rkoalsi/Snipr/releases/latest)
[![CI](https://github.com/rkoalsi/Snipr/actions/workflows/ci.yml/badge.svg)](https://github.com/rkoalsi/Snipr/actions/workflows/ci.yml)

## Download

| OS | Download | Requirements |
| --- | --- | --- |
| **macOS** (Apple Silicon and Intel) | [Snipr-macos-universal.dmg](https://github.com/rkoalsi/Snipr/releases/latest/download/Snipr-macos-universal.dmg) | macOS 11 Big Sur or later |
| **Windows** (x64) | [Snipr-windows-x64.zip](https://github.com/rkoalsi/Snipr/releases/latest/download/Snipr-windows-x64.zip) | Windows 10 or 11 |
| **Linux** (x86_64) | [snipr-linux-x86_64.tar.gz](https://github.com/rkoalsi/Snipr/releases/latest/download/snipr-linux-x86_64.tar.gz) | glibc 2.39+ (Ubuntu 24.04, Fedora 40, Debian 13 or newer), X11 or Wayland |

These links always point at the newest stable release; pre-releases such as `v0.2.0-beta.1` are only on the Releases page. The links start working once the first stable version is published (see [Publishing a release](#publishing-a-release)). Older versions, release notes and `SHA256SUMS.txt` are on the **[Releases page](https://github.com/rkoalsi/Snipr/releases)**. To build from source instead, see the build command in each OS's steps below; you'll need [Rust](https://rustup.rs).

## Install

### macOS (11 Big Sur or later)

1. **Get the app.** Download **[Snipr-macos-universal.dmg](https://github.com/rkoalsi/Snipr/releases/latest/download/Snipr-macos-universal.dmg)** and open it. Or build it:
   ```sh
   scripts/macos-setup-signing.sh  # once: local signing cert, so rebuilds keep permissions
   scripts/package-macos.sh        # writes dist/Snipr.app and a .dmg
   ```
2. **Install it.** Drag **Snipr** into **Applications**, or run `cp -R dist/Snipr.app /Applications/`.
3. **Open it.** Unless the release was notarized (see [Signing and notarizing](#signing-and-notarizing-the-macos-release-optional)), macOS blocks the first launch:
   1. Open Snipr once. When macOS says it can't verify the app, click **Done** (or **OK**).
   2. Go to **System Settings → Privacy & Security** (System Preferences → Security & Privacy before macOS 13), scroll down to the message about Snipr, and click **Open Anyway**. Confirm with your password.

   (On macOS 14 and earlier, **right-click Snipr → Open → Open** also works. macOS 15 Sequoia removed that shortcut.)

   A Snipr icon appears in the menu bar, and a "Snipr is running" toast confirms it started.
4. **Allow screen access.** Press **⌘⇧2**. macOS asks for **Screen Recording** permission:
   1. Turn on **Snipr** in **System Settings → Privacy & Security → Screen & System Audio Recording**.
   2. Quit Snipr from its menu-bar icon.
   3. Open Snipr again.
5. **Use it.** Press **⌘⇧2**, drag over any text, and paste. To start Snipr automatically, add it in **System Settings → General → Login Items**.

### Windows (10 and 11)

1. **Get the app.** Download **[Snipr-windows-x64.zip](https://github.com/rkoalsi/Snipr/releases/latest/download/Snipr-windows-x64.zip)** and unzip it, e.g. into `%LOCALAPPDATA%\Programs\Snipr`. Or build it:
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\package-windows.ps1   # needs Visual Studio Build Tools (C++)
   ```
2. **Open it.** Run **Snipr.exe**. If SmartScreen warns about an unrecognised app, click **More info → Run anyway**. A Snipr icon appears in the system tray (it may be under the **^** overflow arrow), and a toast confirms it started.
3. **Use it.** Press **Ctrl+Shift+2**, drag over any text, and paste.
4. **Optional:** to start Snipr when you sign in, right-click `start-with-windows.ps1` in the same folder and choose **Run with PowerShell**.

### Linux (X11 and Wayland)

1. **Get the app.** Download **[snipr-linux-x86_64.tar.gz](https://github.com/rkoalsi/Snipr/releases/latest/download/snipr-linux-x86_64.tar.gz)**. Or build it after installing the [build dependencies](#linux):
   ```sh
   scripts/package-linux.sh        # writes dist/snipr-<version>-linux-<arch>.tar.gz
   ```
2. **Install it.**
   ```sh
   tar xzf snipr-*-linux-*.tar.gz && cd snipr-*/
   ./install.sh --autostart        # installs to ~/.local (no sudo); omit --autostart to skip login start
   ```
   Make sure `~/.local/bin` is on your `PATH`.
3. **Open it.** Launch **Snipr** from your app menu, or run `snip`. The tray icon needs StatusNotifierItem support: KDE has it out of the box, and GNOME needs the *AppIndicator and KStatusNotifierItem Support* extension.
4. **Use it.**
   - **X11:** press **Ctrl+Shift+2**, drag over text, and paste.
   - **Wayland:** apps can't register global hotkeys, so bind `snip capture` to **Ctrl+Shift+2** in your desktop's keyboard settings (see [Wayland: binding a shortcut](#wayland-binding-a-shortcut)), or use **Capture Text** in the tray menu. Wayland also needs `xdg-desktop-portal` with your desktop's backend, which is installed by default on GNOME and KDE.

### Uninstall

| OS | What to remove |
| --- | --- |
| **macOS** | Delete `/Applications/Snipr.app`, `~/Library/Caches/dev.snipr.Snipr` and `~/Library/Application Support/dev.snipr.Snipr`. |
| **Windows** | Delete the Snipr folder, `%LOCALAPPDATA%\snipr`, `%APPDATA%\snipr`, and the `Snipr` shortcut in `shell:startup`. |
| **Linux** | Delete `~/.local/bin/snip`, `~/.local/share/applications/snipr.desktop`, `~/.config/autostart/snipr.desktop`, `~/.local/share/icons/hicolor/1024x1024/apps/snipr.png`, `~/.cache/snipr` and `~/.config/snipr`. |

---

Snipr is a free, open-source alternative to TextSniper that works on every desktop. Press a hotkey, drag a box around any part of your screen, and Snipr copies the text inside it to your clipboard. It works on images, video frames, scanned PDFs, error dialogs, and slides on a shared screen.

- ⚡ **Fast:** written in Rust, with the OCR model kept loaded in memory. Text is in your clipboard within a few hundred milliseconds.
- 🖥️ **Cross-platform:** macOS, Windows and Linux, including Wayland.
- 🔒 **Private:** nothing leaves your machine. No accounts, no cloud, no telemetry.
- 🔳 **QR codes:** decodes QR codes as well as text.
- ⌨️ **Your shortcut:** change the hotkey from the tray menu.
- 🕘 **Recent copies:** everything copied this session is one click away in the tray menu. It's kept in memory only.
- 🧩 **Lightweight:** a single small binary that sits in your system tray.

> **Status: proof of concept.** It works end to end, but expect rough edges. See [Known limitations](#known-limitations).

---

## Contents

- [Download](#download)
- [Install](#install)
- [How it works](#how-it-works)
- [Usage](#usage)
- [Building from source](#building-from-source)
- [Packaging: building and exporting the app](#packaging-building-and-exporting-the-app)
- [Publishing a release](#publishing-a-release)
- [Wayland: binding a shortcut](#wayland-binding-a-shortcut)
- [Benchmarks](#benchmarks)
- [Development](#development)
- [Known limitations](#known-limitations)
- [Security and privacy](#security-and-privacy)

## How it works

1. Press the hotkey: **⌘⇧2** on macOS, **Ctrl+Shift+2** on Windows and Linux (X11). You can [change it](#changing-the-shortcut).
2. Snipr freezes the monitor under your cursor and dims it.
3. Drag a box around the text. Crosshair guides help you line up the start, and the area you select stays bright, with its size shown next to it. **Esc** or right-click cancels.
4. Let go. The text (or a QR code's contents) is on your clipboard.
5. A toast near the bottom of the screen confirms it, with a preview of what was copied. If something goes wrong (no text found, missing permission, a capture error), a toast explains what to do instead.

Snipr draws the toasts itself rather than using the OS notification centre. They look the same on every system, appear even when notifications are muted, never take focus from the app you're in, and let clicks pass through.

Under the hood:

```
capture monitor ─► overlay selection ─► crop ─► greyscale / invert dark mode / upscale small text
                                                     │
                                          ┌──────────┴──────────┐
                                     QR decode (rxing)     OCR (ocrs)        ← in parallel
                                          └──────────┬──────────┘
                                        QR payload, or lines in reading order ─► clipboard + notification
```

## Usage

### Tray menu

| Item | What it does |
| --- | --- |
| **Snipr** *version* | Version, plus status while the OCR model loads |
| **Capture Text** ⌘⇧2 | Start a capture (same as the hotkey) |
| **Recent Copies** ▸ | Everything Snipr copied this session, newest first. Click one to copy it again; **Clear History** empties the list |
| **Join Lines into a Paragraph** | Toggle: merge lines into one paragraph instead of keeping line breaks (remembered) |
| **Change Shortcut…** | Record a new capture shortcut (not shown on Wayland) |
| **Quit Snipr** | Exit |

### Changing the shortcut

Choose **Change Shortcut…** in the tray menu and press the keys you want. Snipr saves the new shortcut and uses it from then on. **Reset to Default** goes back to ⌘⇧2 / Ctrl+Shift+2, and **Esc** or **Cancel** keeps the current one.

So the shortcut can't get in the way of normal typing:

- Most keys need **two modifiers**, at least one of them not Shift: ⌃⌥T, ⇧⌘2, Ctrl+Alt+T or Ctrl+Shift+Space all work, but ⌘C or Shift+T don't.
- **F1–F24**, Print Screen, Pause, Scroll Lock, Insert and Help work on their own or with any modifiers.
- **Esc** can't be used; it cancels captures.

If another app already uses the combination, Snipr says so and you can try another. Shortcuts the system grabs first (for example ⌘⇧3 on macOS or most Win-key combinations on Windows) never reach Snipr, so nothing happens when you press them in the recorder.

### Recent copies

**Recent Copies** keeps the last 50 things Snipr copied (text and QR codes), newest first. Copying the same text twice moves it to the top instead of adding it again. The list lives **in memory only**: it's never written to disk, and it's gone when Snipr quits or you choose **Clear History**.

### Settings file

The shortcut and the Join Lines toggle are saved in a small text file, which you can also edit by hand:

| OS | File |
| --- | --- |
| macOS | `~/Library/Application Support/dev.snipr.Snipr/settings.conf` |
| Windows | `%APPDATA%\snipr\Snipr\config\settings.conf` |
| Linux | `~/.config/snipr/settings.conf` |

```
hotkey = control+alt+KeyT
join_lines = true
```

Unknown keys or bad values are ignored with a warning, and a shortcut that breaks the rules above falls back to the default. `snip daemon --hotkey …` overrides the saved shortcut for that run.

### Command line

```
snip                        # same as `snip daemon`
snip daemon [--hotkey ctrl+alt+t]
                            # tray icon + global hotkey; keeps the OCR model in memory
snip capture                # one shot: select an area, copy its text, exit
snip ocr <image>...         # run OCR on image files and print the text
snip ocr --bench [<image>...] [--iterations 20]
                            # benchmark (defaults to assets/samples/*.png)

Global options:
  --join-lines              merge lines into one paragraph
  --no-notify               no confirmation/error toasts
  -v, -vv                   more logging
  -V, --version             print the version
```

Hotkeys use `global-hotkey` syntax: modifiers `ctrl`, `shift`, `alt`, `super`/`cmd` and a key such as `2`, `T` or `F9`, joined with `+`. They follow the same rules as [Change Shortcut](#changing-the-shortcut), so `--hotkey ctrl+c` is refused.

Environment variables:

| Variable | Effect |
| --- | --- |
| `SNIP_TIMINGS=1` | Print per-stage timings in release builds (always on in debug builds) |
| `SNIP_MODEL_DIR=/path` | Load and download the OCR models here instead of the cache directory |
| `SNIP_CONFIG_DIR=/path` | Read and write `settings.conf` here instead of the config directory |
| `RUST_LOG=debug` | Standard `tracing` log filter |

## Building from source

You need stable Rust ([rustup.rs](https://rustup.rs)). The whole workspace builds with:

```sh
cargo build --release        # binary: target/release/snip(.exe)
```

### macOS

You need the Xcode Command Line Tools (`xcode-select --install`). No other dependencies.

### Windows

You need the MSVC toolchain: Visual Studio Build Tools with the "Desktop development with C++" workload. Release builds are GUI apps, so no console window opens. When you run them from a terminal they still print to it.

### Linux

Install the system development packages first.

**Debian / Ubuntu**

```sh
sudo apt install build-essential pkg-config clang libclang-dev \
  libpipewire-0.3-dev libspa-0.2-dev libegl-dev libgbm-dev libdrm-dev libwayland-dev \
  libxcb1-dev libxcb-randr0-dev libxcb-shm0-dev libx11-dev libxi-dev libxtst-dev \
  libxkbcommon-dev libdbus-1-dev
```

**Fedora**

```sh
sudo dnf install gcc pkgconf clang-devel pipewire-devel mesa-libEGL-devel mesa-libgbm-devel \
  libdrm-devel wayland-devel libxcb-devel libX11-devel libXi-devel libXtst-devel \
  libxkbcommon-devel dbus-devel
```

**Arch**

```sh
sudo pacman -S base-devel clang pipewire mesa libdrm wayland libxcb libx11 libxi libxtst libxkbcommon dbus
```

At runtime you need a desktop that shows StatusNotifierItem tray icons. KDE does this out of the box; GNOME needs the *AppIndicator and KStatusNotifierItem Support* extension. On Wayland you also need `xdg-desktop-portal` with a backend for your desktop (`-gnome`, `-kde`, `-wlr`…).

## Packaging: building and exporting the app

Each script builds a release binary and writes a ready-to-share package into `dist/`. The version number comes from `[workspace.package] version` in [Cargo.toml](Cargo.toml). Change it there and every package, the tray menu, `snip --version` and the macOS `Info.plist` all pick it up.

### macOS: `Snipr.app` and a `.dmg`

```sh
scripts/package-macos.sh              # for this Mac's architecture
scripts/package-macos.sh --universal  # one binary for Apple Silicon and Intel
```

Output:

- `dist/Snipr.app`: a menu-bar app (no Dock icon) with the app icon, bundle id `dev.snipr.Snipr`, and the version in Finder's *Get Info*.
- `dist/Snipr-<version>-macos-<arch>.dmg`: a disk image with *Snipr* and an *Applications* shortcut to drag it onto.

To start it at login: **System Settings → General → Login Items → +** and choose Snipr.

**Signing and permissions.** macOS ties Screen Recording permission to the app's code signature. The script signs with the first of these it finds:

1. `$SNIPR_SIGN_IDENTITY`
2. a *Developer ID Application* or *Apple Development* certificate in your keychain
3. the local **Snipr Local Code Signing** certificate
4. otherwise, an ad-hoc signature

The first three keep the same identity across rebuilds, so you grant permission once. An ad-hoc signature changes with every build: System Settings still shows Snipr as allowed, but capture fails with "permission needed". To avoid that, run this once:

```sh
scripts/macos-setup-signing.sh   # creates "Snipr Local Code Signing" in your login keychain
```

The local certificate is self-signed. It's only good for your own machine and isn't notarized, so if someone downloads the `.dmg` on another Mac, Gatekeeper blocks the first launch. They can click **Open Anyway** in **System Settings → Privacy & Security** after the first attempt, or run `xattr -dr com.apple.quarantine /Applications/Snipr.app`.

**Permission on but still failing?** Reset Snipr's entry and grant it again:

```sh
tccutil reset ScreenCapture dev.snipr.Snipr
```

Then reopen Snipr, allow it when asked, and reopen it once more.

With a *Developer ID Application* certificate in your keychain, the script signs with the hardened runtime and signs the `.dmg` too. If `NOTARY_APPLE_ID`, `NOTARY_TEAM_ID` and `NOTARY_PASSWORD` are set, it also notarizes and staples the `.dmg`, so it opens on any Mac without warnings. The release workflow can do this for you; see [Signing and notarizing the macOS release](#signing-and-notarizing-the-macos-release-optional).

### Windows: portable `.zip`

```powershell
powershell -ExecutionPolicy Bypass -File scripts\package-windows.ps1
```

Output: `dist\Snipr-<version>-windows-x64.zip`, containing `Snipr.exe`, the README and `start-with-windows.ps1`. That script adds a Startup-folder shortcut so Snipr starts when you sign in. Windows SmartScreen may warn about an unsigned app; click **More info → Run anyway**.

### Linux: `.tar.gz`

```sh
scripts/package-linux.sh
```

Output: `dist/snipr-<version>-linux-<arch>.tar.gz`, containing the `snip` binary, a `.desktop` launcher, the icon and `install.sh`. Install it like this:

```sh
tar xzf snipr-*-linux-*.tar.gz && cd snipr-*/
./install.sh              # into ~/.local; add --autostart to start at login
```

### From CI

Every push to `main` runs [.github/workflows/ci.yml](.github/workflows/ci.yml) on macOS, Windows and Ubuntu. Each run lints, tests, benchmarks and packages, then attaches the `.dmg`, `.zip` and `.tar.gz` to the workflow run as downloadable artifacts. These are useful for testing a branch; for users, publish a release (next section).

## Publishing a release

Pushing a version tag publishes a release for every OS. [.github/workflows/release.yml](.github/workflows/release.yml) then does three things:

1. It checks that the tag matches the version in `Cargo.toml`.
2. It builds the three packages on GitHub's macOS, Windows and Ubuntu runners. The macOS build is a universal binary.
3. It creates a GitHub Release with auto-generated release notes and attaches the packages and `SHA256SUMS.txt`.

The packages always have the same file names, so the [Download](#download) links in this README pick up each new release automatically.

```sh
scripts/bump-version.sh 0.2.0             # sets the version in Cargo.toml and Cargo.lock
git commit -am "Release 0.2.0"
git tag v0.2.0
git push origin main v0.2.0               # the tag push starts the release workflow
```

A few details:

- The version shows up in the tray menu (**Snipr 0.2.0**), in `snip --version`, in Finder's *Get Info*, on the release page and in the badge at the top of this README.
- Tags with a suffix, such as `v0.2.0-beta.1`, are published as **pre-releases**.
- To rebuild a release, for example after fixing the workflow, run **Actions → Release → Run workflow** with the tag. That replaces the existing assets.
- The repository's **Settings → Actions → General → Workflow permissions** must allow *Read and write* so the workflow can create the release.

### Signing and notarizing the macOS release (optional)

Without credentials the released macOS app is **ad-hoc signed**. That has two effects:

- Users must allow it once in **System Settings → Privacy & Security → Open Anyway**.
- They have to grant Screen Recording permission again after each update, because the app's identity changes.

With an [Apple Developer Program](https://developer.apple.com/programs/) membership you can fix both. Add these repository secrets under **Settings → Secrets and variables → Actions**, and the workflow signs with your Developer ID (hardened runtime), notarizes and staples the `.dmg`:

| Secret | Value |
| --- | --- |
| `MACOS_CERTIFICATE_P12` | Your *Developer ID Application* certificate and key, exported from Keychain Access as `.p12`, base64-encoded: `base64 -i cert.p12 \| pbcopy` |
| `MACOS_CERTIFICATE_PASSWORD` | The `.p12` export password |
| `NOTARY_APPLE_ID` | Your Apple ID email |
| `NOTARY_TEAM_ID` | Your 10-character Team ID |
| `NOTARY_PASSWORD` | An [app-specific password](https://support.apple.com/102654) for that Apple ID |

Windows and Linux packages are unsigned. Windows SmartScreen warns until the app builds up reputation or is signed with a code-signing certificate.

## Wayland: binding a shortcut

Wayland doesn't let apps register global hotkeys or read the screen directly. On Wayland Snipr does two things differently:

- It captures through the **xdg-desktop-portal Screenshot** API, which may show a one-time permission prompt.
- It **skips hotkey registration**. `snip daemon` still gives you the tray icon and its *Capture Text* item.

For a keyboard shortcut, bind `snip capture` in your desktop settings:

**GNOME**

1. **Settings → Keyboard → View and Customize Shortcuts → Custom Shortcuts → +**.
2. Name: `Snipr`. Command: the full path to `snip`, e.g. `/home/you/.local/bin/snip capture`.
3. Set the shortcut, e.g. **Ctrl+Shift+2**.

Or from a terminal:

```sh
KEY=/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/snipr/
gsettings set org.gnome.settings-daemon.plugins.media-keys custom-keybindings "['$KEY']"   # replaces existing custom shortcuts
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$KEY name 'Snipr'
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$KEY command "$HOME/.local/bin/snip capture"
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$KEY binding '<Control><Shift>2'
```

**KDE Plasma**

1. **System Settings → Keyboard → Shortcuts → Add New → Command or Script**.
2. Command: `/home/you/.local/bin/snip capture`.
3. Set the trigger to **Ctrl+Shift+2**.

`snip capture` loads the OCR model while you're drawing the box, so a one-shot capture is about as fast as the daemon. On Linux the process that copies text must stay alive to keep the clipboard filled. `snip capture` therefore hands the text to a small background helper, which exits as soon as you copy something else.

## Benchmarks

`snip ocr --bench` runs the full recognition pipeline 20 times on each image in [assets/samples](assets/samples): preprocess, then QR and OCR in parallel, then joining lines. It reports latency. Capture and the overlay aren't included because they depend on the user.

Measured on an Apple M4 Pro (12 cores), release build, macOS:

| Sample | Size | p50 | p95 |
| --- | --- | --- | --- |
| `light.png`: paragraph, light mode, Retina | 900×330 | 81–98 ms | 93–124 ms |
| `dark.png`: dark-mode terminal text, Retina | 900×280 | 64–77 ms | 81 ms |
| `small.png`: 12 px UI text, 1× (upscaled 2×) | 420×120 | 84–102 ms | 98–112 ms |

Each range covers two runs. Loading and warming up the model takes about 50 ms, or a few seconds on the very first run while the models download. Expect roughly 2–3× these times on a mid-range laptop CPU, which still keeps a typical paragraph under the 300 ms target.

Run it yourself:

```sh
cargo run --release -- ocr --bench
SNIP_TIMINGS=1 cargo run --release -- ocr some-screenshot.png   # per-stage timings
```

Regenerate the samples with `python3 scripts/gen_samples.py` (needs Pillow).

## Development

```
crates/
  core/     OcrEngine trait, TextLine/Rect, preprocessing, line ordering/joining, timing
  capture/  capture_monitor_at_cursor() via xcap; xdg-portal path for Wayland
  ocr/      OcrsEngine (ocrs + rten), model download into the cache dir
  overlay/  freeze-frame selector (winit + softbuffer)
  app/      `snip` binary: CLI, tray, hotkey, pipeline, clipboard, notifications
scripts/    sample/icon generators and packaging scripts
assets/     app icon and benchmark samples
```

```sh
cargo test --workspace                 # unit tests
cargo clippy --workspace --all-targets
cargo run -p snip-overlay --example select -- assets/samples/light.png   # try the overlay on an image
cargo run -p snip-capture --example grab -- capture.png                  # test screen capture
cargo run -p snip-overlay --example preview -- screenshot.png out/       # render overlay + toast designs to PNGs
```

The unit tests cover:

- line ordering and joining, including table rows, the 50% overlap rule and de-hyphenation
- dark-mode inversion and small-text upscaling
- logical↔physical coordinate scaling, including fractional Windows scales
- QR round-trips
- hotkey parsing

Debug builds print per-stage timings to stderr. Dependencies are optimised even in debug builds, because unoptimised OCR inference is far too slow to use.

### Adding a native OCR engine

The OCR backend sits behind `snip_core::OcrEngine`. Look for `TODO(native-ocr)` markers where these would plug in:

- **Apple Vision** (`VNRecognizeTextRequest`) on macOS
- **Windows.Media.Ocr** on Windows

Both are faster and more accurate than a CPU model, and they support many more languages.

## Known limitations

- **Accuracy on tiny text.** The `ocrs` model handles normal UI and document text well. It sometimes slips on very small (≈12 px, 1×) text, e.g. `atlogin` for `at login`, and it occasionally drops punctuation such as `_` or backticks. Native engines would fix most of this.
- **English only.** The `ocrs` model only recognises Latin script.
- **No confidence scores.** `ocrs` doesn't report confidence, so every line gets `1.0`.
- **macOS permission.** Screen Recording must be granted, and Snipr restarted, before the first capture works. Ad-hoc-signed builds lose the permission on every rebuild; run `scripts/macos-setup-signing.sh` once to prevent that.
- **Wayland:**
  - There are no global hotkeys; bind `snip capture` instead.
  - The portal captures the whole desktop. With several monitors, Snipr crops to the monitor the overlay opens on, assuming every monitor uses the same scale factor.
  - Some compositors animate the fullscreen overlay in.
- **Linux tray.** Needs StatusNotifierItem support; on GNOME that means the AppIndicator extension.
- **Toasts:**
  - On Wayland the compositor decides where the toast appears, because apps can't position windows there.
  - Toasts have rounded corners on macOS and Windows 11, and square ones on Windows 10 and Linux.
  - If a toast window can't be created, Snipr falls back to a system notification. Errors are always printed to stderr too.
- **Mixed-DPI setups.** These are handled for each monitor, but they were only tested on a single Retina display during the POC. **Windows and Linux builds are verified by CI only** and haven't been tried interactively.
- **Unsigned by default.** Releases are unsigned unless you add Apple Developer credentials (macOS); Windows and Linux packages are always unsigned.
- **Not included in the POC:** a full settings window, auto-update, installers (MSI, .deb, Flatpak), text-to-speech, launch-at-login toggle.

## Security and privacy

- **No network use except one download.** On first run Snipr downloads its two OCR models (about 12 MB) over HTTPS from the `ocrs` project's bucket. Each file is checked against a SHA-256 hash built into Snipr, and a file that doesn't match is deleted, never loaded. Downloads time out instead of hanging. Nothing else ever goes over the network.
- **Screenshots stay in memory.** The frozen screen lives in memory while you select and is dropped right after. On Wayland, the portal writes a temporary file, which Snipr deletes as soon as it has read it.
- **Copied text stays in memory.** Recent Copies is never written to disk, and the logs record only how many characters were copied, never the text.
- **Settings are plain text.** The settings file holds only the shortcut and the Join Lines toggle. Snipr ignores oversized or malformed files rather than failing.
- **Release builds** come from GitHub Actions. The signing secrets are visible only to the two steps that sign and notarize, and only the final publish job can write to the repository.

Found a security problem? Please open a private report under the repository's **Security** tab rather than a public issue.

## License

[MIT](LICENSE)
