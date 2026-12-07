# SC Rich Presence

[Version française](README.md)

A community, open-source (MIT) app that shows your Star Citizen activity in your Discord status: activity (flying, on foot, EVA, main menu), ship and crew role, star system, quantum travel, session time.

![Presence preview](docs/screenshot.png)

*Screenshot: coming soon (`docs/screenshot.png` does not exist yet).*

> **Not affiliated with Cloud Imperium Games.** Star Citizen and Roberts Space Industries are trademarks of Cloud Imperium Games (CIG). This is an unofficial fan project. It reads the `Game.log` file and the local telemetry the game exposes, and only modifies `user.cfg` to enable that telemetry. It does not read game memory, inject anything or install hooks. Use at your own risk.

## Installation

1. Download the latest Windows installer (`.exe`) from the [Releases](https://github.com/raidoudou/star-citizen-rpc/releases/latest) page.
2. Windows SmartScreen may show "Windows protected your PC", because the installer is not yet signed with a paid certificate. Click **More info**, then **Run anyway**.
3. Start the app: it lives in the system tray. The Discord desktop app must be running.

The app checks for updates at startup and offers to install them.

## Telemetry (optional)

Without telemetry the app only uses `Game.log`: you keep the star system, main menu and session time, but not the ship, crew role or detailed activity. To get them, open the **Telemetry** tab and click **Enable**. The app adds `server.game.telemetry.enabled` to `user.cfg` and sets two user environment variables (`GRPC_CLIENT_SERVER_ENABLED`, `GRPC_CLIENT_SERVER_PORT`). Then restart the RSI launcher, then the game. **Disable** reverts these changes. The actual port is read from `Game.log`.

## Privacy

- The shard and server address are never shown or stored.
- The aUEC balance is only shown if you tick the matching option (unticked by default). Note that your Discord profile is public.
- Each piece of information (ship, zone, region, RSI handle, buttons...) is toggled in the **Settings** tab.
- The only network access is the local Discord client and GitHub (app updates and log-rule updates).

## Linux (bonus)

Windows is the reference platform. Linux is best-effort (AppImage and `.deb`): set the game folder in the settings, and the app reads the log and telemetry and tries the standard Discord socket. No Wine/Proton/Lutris detection and no guarantee for Flatpak Discord.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) (fix a log rule, add a ship, run the tests).

## License

[MIT](LICENSE).
