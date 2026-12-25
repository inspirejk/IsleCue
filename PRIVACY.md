# Privacy

- Weather: when enabled, requests to Open-Meteo include configured coordinates and the ordinary network data visible to that service (such as IP address). The weather request does not contain clipboard, notes or media data. Set `weather=false` in `island.ini` to turn requests off.
- Translation: the two translation models run locally, without a cloud translation service. Text and automatic clipboard translation results are processed in memory. Automatic clipboard translation must be enabled in the interface. Do not copy secrets into the clipboard while this feature is enabled; private clipboard formats are skipped where Windows exposes them.
- Messaging: optional Windows notification access is used to display recent Discord and Telegram notifications in memory. It may require Windows package identity. IsleCue does not connect to their accounts or save notification history.
- Media and games: Windows local media sessions, application identity and ETW performance data are used for the overlay. FPS collection uses the packaged CLI only while a recognized foreground game is active.
- Peripheral battery status: HID and Bluetooth are queried locally. Device names and preferences are stored locally; the app does not upload a device inventory.
- Local data: notes, timers/preferences, device aliases, audio volume preferences, docking and clipboard settings are stored in the application directory. Media diagnostics are written only when requested. These files are not intended for publication; do not include them in source control, bug reports or a distributed release.
- The vendor library includes upstream code for other BatteryHub editions. This program uses the battery polling path, not its standalone updater, installer or CPU helper.
