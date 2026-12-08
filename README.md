# SC Rich Presence

> [!WARNING]
> **Work in progress.** The app is still in development and no version has been released yet. The source code and the Windows installer will be published here with the first release.

A community, open-source (MIT) app that shows what you are doing in Star Citizen in your Discord status. It can show whether you are flying, on foot, in EVA or in the main menu, your ship and crew role, the flight phase (in space, in atmosphere, landing, landed, quantum travel), whether you are downed or dead, your active contract, whether you are in prison, Arena Commander and Star Marine modes, the star system and your session time. Session kills and deaths are optional.

> **Not affiliated with Cloud Imperium Games.** Star Citizen and Roberts Space Industries are trademarks of Cloud Imperium Games (CIG). This is an unofficial fan project. It reads the `Game.log` file and the local telemetry the game exposes, and the only game file it changes is `user.cfg`, to turn that telemetry on. It does not read game memory, inject anything or install hooks. Use it at your own risk.

## Telemetry (optional)

Without telemetry the app only reads `Game.log`. You still get the star system, the main menu and the session time, but not the ship, the crew role or the detailed activity.

To get them, open the **Telemetry** tab and click **Enable**. The app adds four keys to `user.cfg`: `grpc.client.server.enabled`, `grpc.client.server.address` (`127.0.0.1:50051`, so only your own machine can connect), `grpc.client.server.port` and `server.game.telemetry.enabled`. Each game version ignores the keys it does not know. Restart the game afterwards. The app reads the actual port from `Game.log`.

**Disable** removes these lines or puts back their original values. Your other `user.cfg` edits stay as they are.

## Privacy

- The app never shows or stores the shard or the server address.
- The aUEC balance only appears if you tick its option, which is off by default. Keep in mind that your Discord profile is public.
- You can turn each piece of information (ship, zone, region, RSI handle, buttons...) on or off in the **Settings** tab.
- The app only talks to the local Discord client and to GitHub, for app updates and log rule updates.

## Linux

Windows is the main platform; Linux support is best effort (AppImage and `.deb`). Set the game folder in the settings, and the app reads the log and the telemetry and tries the standard Discord socket. It does not detect Wine, Proton or Lutris, and Flatpak Discord may not work.

## License

[MIT](LICENSE).
