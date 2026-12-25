# SC Rich Presence

*[Version française](README.fr.md)*

A free, open-source (MIT) app that puts your Star Citizen session in your Discord status: where you are, what you fly and what you're up to, updated as you play. It's made by a player, for players, and it's still young, so bugs and ideas are welcome in the [issues](https://github.com/raidoudou/star-citizen-rpc/issues).

<p align="center">
  <img src="docs/presence.gif" alt="A Discord profile card whose Star Citizen status changes: main menu, on foot at Levski, piloting a Corsair in quantum travel with a countdown, landing on Nyx I in VTOL mode, mining at Aberdeen, then dead from lack of oxygen" width="640">
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/fankit/MadeByTheCommunity_White.png">
    <img src="assets/fankit/MadeByTheCommunity_Black.png" alt="Made By The Community" width="140">
  </picture>
</p>

> **This is an unofficial Star Citizen fan project, not affiliated with the Cloud Imperium group of companies. All content in this project not authored by its author or contributors is the property of its respective owners.**
>
> This project is not endorsed by or affiliated with the Cloud Imperium or Roberts Space Industries group of companies. All game content and materials are copyright Cloud Imperium Rights LLC and Cloud Imperium Rights Ltd. Star Citizen®, Squadron 42®, Roberts Space Industries®, and Cloud Imperium® are registered trademarks of Cloud Imperium Rights LLC. All rights reserved.
>
> The official website is [robertsspaceindustries.com](https://robertsspaceindustries.com). This project follows the [Star Citizen Fankit and Fandom FAQ](https://support.robertsspaceindustries.com/hc/en-us/articles/360006895793-Star-Citizen-Fankit-and-Fandom-FAQ) and the Fankit Agreement: it is free and non-commercial, with no paid version, donations or ads.
>
> The app reads the `Game.log` file and the local telemetry the game exposes, and the only game file it changes is `user.cfg`, to turn that telemetry on. It does not read game memory, inject anything or install hooks. Use it at your own risk.

## What your friends see

Since Star Citizen 5.0, the game shares a lot about your session through its local telemetry, and the app uses nearly all of it.

Where you are comes first: the system, the planet or moon, and the city or station, with a photo of the place when there is one. Out in space, where the game names no place, the small image shows the logo of the jurisdiction you're in (People's Alliance, UEE, Hurston, Crusader, ArcCorp or microTech), and the ship's brand in ungoverned space.

Then what you're doing:

- on foot, in EVA, flying, landed, driving a ground vehicle, or walking around inside your ship;
- your ship, with its photo, and your post aboard: pilot, co-pilot, gunner, turret or crew;
- quantum travel, with the destination, the length of the jump and a countdown to arrival;
- landing, with VTOL mode and your altitude as you come down;
- your ship's work: mining, salvage, scanning or refueling;
- "In combat" when your ship is hit or locked by a missile (weapons out on their own don't count);
- downed or dead, since when, and the cause when the game gives one, like running out of oxygen;
- your tracked contract with its objectives and deadline, your CrimeStat, and prison;
- the main menu with the channel and game version (`LIVE 5.0`, `PTU 5.0`), plus Arena Commander and Star Marine.

If you want them, the card can also show your kills and deaths for the session (`K3/D1`) and your aUEC balance. Hover the images on Discord for more: the full path of the place, and for your ship its master mode, speed, fuel, hull and shields.

Up to two buttons sit under the card, in this order: your RSI profile, if you turn it on, which carries your aUEC balance when it fits; your organization's page, or the app's page if you have not set one; and "Join the 'Verse!", to the game's sign-up page, if there is room. With your RSI profile and no organization, the last two take turns every 30 seconds.

"Join the 'Verse!" leads to the official link, without a referral. In the settings, you can use your own referral code, choose the app author's to support them (they then get rewards from RSI), or hide the button.

Without telemetry (turned off, or an older game build), the app falls back on `Game.log`. You still get the system and zone, the server region, the main menu and game modes, downed or dead, your contract, prison, your handle and your kills and deaths.

The **Presence** tab shows a live preview of the card. The window takes the colour of the chosen profile: blue for Public, black for Discreet, orange for Complete, white for Custom. A dark theme keeps these colours in deeper shades; it follows the system's, or can be set in **Settings**.

Three profiles set everything in one click: **Public** (the default), **Discreet**, against stream sniping, which shows no ship, place, destination, server or handle, and **Complete**, which shows everything except your aUEC balance. With **Custom**, every piece of information has its own switch, and your choices are kept when you switch profile.

Clicking the ship or place image opens its page on the [Star Citizen Wiki](https://starcitizen.tools).

The **Session** tab keeps a recap of your last session: vehicles piloted, places visited, jumps, kills and deaths. It stays on your computer.

<p align="center">
  <img src="docs/screenshot-app.png" alt="The app's Presence tab: the ship's picture, the Discord preview, the profile choice and what it shows or hides" width="380">
  <img src="docs/screenshot-session.png" alt="The Session tab in the dark theme: length of the session, quantum jumps, kills and deaths, vehicles piloted and places visited" width="380">
</p>

## Installation

1. Download the latest Windows installer (`.exe`) from the [Releases](https://github.com/raidoudou/star-citizen-rpc/releases/latest) page.
2. Windows SmartScreen may say "Windows protected your PC", because the installer is not signed with a paid certificate yet. Click **More info**, then **Run anyway**.
3. Start the app. It runs from the system tray, and the Discord desktop app must be open.

The app checks for updates when it starts, then every 6 hours. By default it asks before installing one. In **Settings**, under **Updates**, you can have it install updates once the game is closed, or right away, and check for one at any time. Installing restarts the app in a few seconds.

To have it start with Windows, tick **Launch at Windows startup** in **Settings**.

## Turning on telemetry

The app works with `Game.log` alone, but most of what's above comes from telemetry, so it's worth the two minutes.

At first launch, a short introduction helps you pick a profile, choose the buttons under your card and set up the game, and asks whether the app may send this telemetry to Discord. You can replay it from **Settings**. Until you allow it, it does not read telemetry at all and only uses `Game.log`. You can change your answer at any time in the **Telemetry** tab.

Then open the **Telemetry** tab and click **Enable**. The app adds four keys to `user.cfg`: `grpc.client.server.enabled`, `grpc.client.server.address` (`127.0.0.1:50051`, so only your own machine can connect), `grpc.client.server.port` and `server.game.telemetry.enabled`. Each game version ignores the keys it does not know. Restart the game afterwards. The app reads the actual port from `Game.log`.

In the game options, turn on **Game Telemetry** too (FOIP section, at the bottom). The game then makes a passphrase and keeps it in your profile (`user\client\0\Profiles\default\attributes.xml`). The app reads it on every connection, so there is nothing to copy, and a regenerated passphrase is picked up on its own. Leave **Game Telemetry Actions** off and **Local Services Access** on **Local Only**: the app only reads, and never triggers anything in game.

**Disable** removes these lines or puts back their original values. Your other `user.cfg` edits stay as they are.

> [!NOTE]
> If a game build starts no telemetry server, the **Diagnostics** tab says "Telemetry is not available in this game build". The app then uses `Game.log` and switches back to telemetry on its own once the game offers it.

## Why the card can lag a few seconds

Discord accepts 5 updates every 20 seconds, and each one makes it fetch the card's images again. Send too many in a row and it shows a "?" in their place for a while. So the app sends at most one update every 4 seconds and always sends the latest state. When only a number changed (altitude, balance, kills), it waits 15 seconds, and a whole minute when only a tooltip changed. Your friends' Discord can add a few seconds on top of that.

## Uninstalling

Before you uninstall, open the **Telemetry** tab and click **Disable** for each install where you enabled it (LIVE, PTU...). The button acts on the running game, otherwise on the folder set in the settings, otherwise on LIVE. The uninstaller does not do this for you.

If you have already uninstalled, at most this is left behind:

- the `grpc.client.server.*` and `server.game.telemetry.enabled` lines in `user.cfg`, in the channel folder (for example `C:\Program Files\Roberts Space Industries\StarCitizen\LIVE`). Delete them, along with `user.cfg.scrpc.bak` next to the file if it exists.
- with an older version of the app only, the user environment variables `GRPC_CLIENT_SERVER_ENABLED` and `GRPC_CLIENT_SERVER_PORT`. Delete them in **Edit environment variables for your account** (Start menu), or in PowerShell:

  ```powershell
  [Environment]::SetEnvironmentVariable('GRPC_CLIENT_SERVER_ENABLED', $null, 'User')
  [Environment]::SetEnvironmentVariable('GRPC_CLIENT_SERVER_PORT', $null, 'User')
  ```

  If one of these variables existed before you installed the app, set its old value back instead.

## Privacy

- The app never shows or stores the shard or the server address.
- The aUEC balance only appears if you turn it on in the Custom profile. Keep in mind that your Discord profile is public.
- The app only talks to the local Discord client and to GitHub, for app updates and for its data (log rules, ships, image list). Discord loads the card's images from this repository, through the jsDelivr CDN.

## Linux

Windows is the main platform; Linux support is best effort (AppImage and `.deb`). Set the game folder in the settings, and the app reads the log and the telemetry and tries the standard Discord socket. It does not detect Wine, Proton or Lutris, and Flatpak Discord may not work.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) to fix a log rule, add a ship or run the tests. A ship missing from the card, or a photo you like better, makes a good first contribution.

## License

The code and the project's own files are under the [MIT](LICENSE) license.

The license does not cover Star Citizen material: the images in [`assets/game/`](assets/game/README.md) (ships, places, planets, manufacturer and jurisdiction logos, the Star Citizen logo and an in-game screenshot) and the logos in `assets/fankit/` are the property of Cloud Imperium Rights LLC and Cloud Imperium Rights Ltd. or of their respective owners, and are used under the Fankit Agreement. Images taken from the [Star Citizen Wiki](https://starcitizen.tools) are also under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), like their adapted versions here; each one is credited in [assets/game/CREDITS.md](assets/game/CREDITS.md). Star Citizen names, ship names and other game content are theirs too.
