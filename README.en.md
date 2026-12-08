# SC Rich Presence

[Version française](README.md)

A community, open-source (MIT) app that shows your Star Citizen activity in your Discord status: activity (flying, on foot, EVA, main menu), ship and crew role, flight (in space, in atmosphere, landing, landed, quantum travel), downed or dead, active contract, prison, Arena Commander and Star Marine, star system, session time, and optionally session kills/deaths.

> **Not affiliated with Cloud Imperium Games.** Star Citizen and Roberts Space Industries are trademarks of Cloud Imperium Games (CIG). This is an unofficial fan project. It reads the `Game.log` file and the local telemetry the game exposes, and only modifies `user.cfg` to enable that telemetry. It does not read game memory, inject anything or install hooks. Use at your own risk.

## Status

In development. No version has been released yet: the source code and the Windows installer will land here with the first release. Until then, this repository describes the project.

## Telemetry (optional)

Without telemetry the app only uses `Game.log`: you keep the star system, main menu and session time, but not the ship, crew role or detailed activity. To get them, open the **Telemetry** tab and click **Enable**. The app adds the keys `grpc.client.server.enabled`, `grpc.client.server.address` (`127.0.0.1:50051`, local machine only), `grpc.client.server.port` and `server.game.telemetry.enabled` to `user.cfg`; the game ignores the ones its version does not know. Then restart the game. **Disable** reverts these changes: only these lines are removed or set back to their original values, and your other `user.cfg` edits are kept. The actual port is read from `Game.log`.

## Privacy

- The shard and server address are never shown or stored.
- The aUEC balance is only shown if you tick the matching option (unticked by default). Note that your Discord profile is public.
- Each piece of information (ship, zone, region, RSI handle, buttons...) is toggled in the **Settings** tab.
- The only network access is the local Discord client and GitHub (app updates and log-rule updates).

## Linux (bonus)

Windows is the reference platform. Linux is best-effort (AppImage and `.deb`): set the game folder in the settings, and the app reads the log and telemetry and tries the standard Discord socket. No Wine/Proton/Lutris detection and no guarantee for Flatpak Discord.

## License

[MIT](LICENSE).
