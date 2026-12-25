<div align="center">
  <img src="assets/IsleCue.svg" alt="IsleCue" width="160">
  <h1>IsleCue</h1>
  <p>A compact desktop island for Windows 11.</p>
  <p>Windows 11 x64 · Rust · GPL-3.0-or-later · v0.1.1</p>
  <p><strong>English</strong> | <a href="README.ru.md">Русский</a></p>
</div>

**[Download IsleCue 0.1.1 for Windows 11 x64](https://github.com/inspirejk/IsleCue/releases/download/v0.1.1/IsleCue-0.1.1-Windows-x64.zip)** · [Release notes](https://github.com/inspirejk/IsleCue/releases/tag/v0.1.1)

IsleCue keeps everyday controls and system information within reach without taking up a large part of the desktop. It stays as a small island at the edge of the screen, expands when you hover over it, and collapses when the pointer leaves.

Check your peripheral batteries, change a song, start a timer, translate text or view game performance without opening several separate windows. You can move the island to the top, left or right edge of your display and adjust its size to suit your workspace.

## Screenshots

Screenshots of version 0.1.1. Desktop background and weather location removed for privacy.

![Compact island with device indicators](docs/screenshots/compact.png)

![Expanded island with clock, weather and media controls](docs/screenshots/home.png)

![Offline English-to-Russian translation](docs/screenshots/translator.png)

![Island settings](docs/screenshots/settings.png)

## Features

| Feature | What you can do |
| --- | --- |
| Desktop island | Expand on hover, move and dock, resize, adjust opacity and reorder tabs. |
| Clock and weather | View the date, time of day and local weather; choose 12- or 24-hour time and Celsius or Fahrenheit. |
| Media controls | View the current track and artwork, pause, skip, seek and control the active application's volume when supported by the Windows media session. |
| Timer and stopwatch | Set hours, minutes and seconds using a scrollable time picker; start, pause or reset a timer or stopwatch. |
| Notes and reminders | Write notes and schedule a reminder that appears directly inside the island. |
| Offline translator | Translate English to Russian and Russian to English as you type, paste text or use optional automatic clipboard translation. |
| Peripheral monitor | Check battery levels and connection status of compatible mice, headsets, earbuds and controllers. Assign your own display names to devices. |
| Game performance | View FPS, GPU/CPU load and RAM in use when a recognized game is in the foreground. Add games to the supported list in settings. |
| Notifications | Display supported Telegram and Discord notifications inside the island, subject to Windows notification access. |
| Personalization | Use the English or Russian interface, choose visible device indicators, adjust scale and enable Windows autostart. |

## Why IsleCue?

- **More room on the desktop.** Controls remain accessible without a permanent, expanded widget or a separate window for each function.
- **An interface that adapts.** The island can sit horizontally at the top or vertically along a side. Change its scale, opacity and tab order to match your setup.
- **Designed to avoid unnecessary background work.** The UI is written in native Rust. Static content is not redrawn continuously at the animation frame rate; device, weather and media data use separate update intervals. FPS capture runs only for a recognized foreground game.
- **Local translation and device monitoring.** Translation runs on your PC using the English/Russian models downloaded during optional one-time setup. The integrated battery library does not need a separate monitoring application or custom kernel driver.
- **A portable setup.** Extract the release ZIP into a folder and run the executable. No installer is required. Preferences are stored locally so you can keep your configuration between updates.

Actual system overhead depends on the hardware, enabled features and display refresh rate. IsleCue does not promise a fixed CPU or RAM cost.

## How it works

IsleCue uses native Windows APIs rather than a browser-based desktop shell. The UI adapts its animation timing to the monitor's refresh rate, while background workers collect data independently of rendering.

- **Performance:** Intel PresentMon observes Windows ETW graphics events for the active game to derive FPS; Windows system and performance counters supply resource usage. IsleCue does not inject code into the game.
- **Peripherals:** The embedded BatteryHub library and Windows Bluetooth APIs read supported battery and connection information. Compatibility depends on the device, firmware and connection mode. If a reliable percentage is unavailable, IsleCue shows that rather than inventing a reading.
- **Translation:** Two quantized OPUS-MT models run locally through ONNX Runtime after their one-time download. No translation server or online translation service is required. Automatic clipboard translation is optional and disabled on a fresh setup.
- **Media and weather:** Windows media sessions supply track metadata and supported playback controls; local audio sessions expose volume controls. Weather is retrieved from Open-Meteo over HTTPS and can be disabled in the configuration file.

## Installation

1. Download [IsleCue-0.1.1-Windows-x64.zip](https://github.com/inspirejk/IsleCue/releases/download/v0.1.1/IsleCue-0.1.1-Windows-x64.zip) from the release assets. GitHub's automatically generated source archives are intended for developers.
2. Extract the entire ZIP into a permanent folder. Keep the supplied DLLs and `PresentMon.exe` beside `IsleCue.exe`.
3. Launch `IsleCue.exe`. Hover over the island to open its menu.
4. **Optional: enable offline translation.** Run `Install-TranslationModels.cmd` once and confirm the download. It retrieves about 235 MB of English/Russian model files from Hugging Face and checks their SHA-256 hashes. After setup, translation runs offline; other features do not require the models. Keep the created `models` folder beside the executable.

The ZIP includes the corresponding source code, license notices, `START-HERE.txt` and `SHA256SUMS.txt`. No Python or separate translation server is needed for regular use.

Version 0.1.1 is distributed without an Authenticode publisher signature. Windows may display a warning or block it depending on the security policy. Verify the source and SHA-256 checksums; do not turn off Windows security features to run it.

FPS capture uses an elevated Windows process, so IsleCue requests administrator permission. Enable autostart only from a protected installation directory. The Microsoft Visual C++ x64 Redistributable may be required by ONNX Runtime.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| Ctrl + Alt + I | Show the island |
| Ctrl + Alt + H | Show or hide the island |
| Ctrl + Alt + L | Translate clipboard text |
| Ctrl + Alt + T | Start a 25-minute timer |
| Ctrl + Alt + Q | Exit IsleCue |

## Build from source

Install Rust 1.100.1 or a compatible newer toolchain, Visual Studio C++ Build Tools, and the Windows SDK. From a developer PowerShell prompt:

~~~powershell
cargo test --locked
.\scripts\build-release.ps1
~~~

The executable is built at <code>target/x86_64-pc-windows-msvc/release/IsleCue.exe</code>. To prepare the complete runtime bundle, use the verified assets from an existing distribution or run the developer-only downloader with Python 3.11 or later:

~~~powershell
python scripts/fetch-assets.py dist
Copy-Item target/x86_64-pc-windows-msvc/release/IsleCue.exe dist/
Copy-Item island.ini.example dist/island.ini
~~~

The downloader checks the pinned asset hashes. Python is not needed to run IsleCue.

## Privacy and compatibility

Translation runs locally; clipboard translation and notification access can be turned off. Weather requests contain the configured coordinates, while device information and preferences stay on the PC. Media controls, battery readings and notifications depend on the capabilities exposed by Windows, applications and connected devices.

See [Privacy](PRIVACY.md), [Security](SECURITY.md), [Device support](DEVICE_SUPPORT.md), [Audit report](AUDIT.md), and [Release notes](CHANGELOG.md) for details.

## License

IsleCue is distributed under [GPL-3.0-or-later](LICENSE). The included BatteryHub source retains its upstream license and attribution. PresentMon, ONNX Runtime and the translation models are subject to their own licenses; see [third-party notices](third-party/).
