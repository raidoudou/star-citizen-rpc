# Star Citizen images

**These images are not covered by the project's MIT license.**

Everything in this folder (ship images, manufacturer logos and any other game material) is the property of Cloud Imperium Rights LLC and Cloud Imperium Rights Ltd. or of their respective owners. They are used here under the [Star Citizen Fankit and Fandom FAQ](https://support.robertsspaceindustries.com/hc/en-us/articles/360006895793-Star-Citizen-Fankit-and-Fandom-FAQ) and the Fankit Agreement, in a free and non-commercial fan project, only to be shown in the Discord status this app sets. Do not reuse them under the project's license: anyone who wants to use them must follow the same terms.

Star Citizen®, Squadron 42®, Roberts Space Industries® and Cloud Imperium® are registered trademarks of Cloud Imperium Rights LLC. All rights reserved. This project is not endorsed by or affiliated with the Cloud Imperium or Roberts Space Industries group of companies.

Images taken from the [Star Citizen Wiki](https://starcitizen.tools) are also licensed under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), except official Cloud Imperium material, marked as such in [CREDITS.md](CREDITS.md), and so are the adapted versions in this folder: each one is credited (source, author, license, changes) in [CREDITS.md](CREDITS.md). Reusing one means following that license and crediting it the same way.

If you are a rights holder and want an image removed, open an issue and it will be taken down.

## Layout

All file names are lowercase, without spaces or accents (spaces and dashes become `_`), and every image is a 1024×1024 square. Photos (`ships/`, `locations/`) are JPEG (quality 90) to keep the repository small; planets, logos and icons are PNG, for their transparency.

| Folder | File name | Used for |
|---|---|---|
| `ships/` | in-game ship class, lowercased (`anvl_carrack.jpg`); more photos of the same ship end with a dash and a number from 2 (`anvl_carrack-2.jpg`, `anvl_carrack-3.jpg`) | large image, in that ship. When a ship has several photos, the app shows one of them, the same one for a whole game session |
| `planets/` | jurisdiction or celestial body, lowercased (`hurston.png`, `daymar.png`, `pyro_iv.png`) | large image, out of a ship in that jurisdiction, when the location is shown |
| `locations/` | city or station, lowercased (`new_babbage.jpg`, `hur_l1_green_glade_station.jpg`); a jump gateway also carries its system, since several share a name (`pyro_gateway_stanton.jpg`, `pyro_gateway_nyx.jpg`) | the place where the player is (5.0 telemetry): large image on foot, small image in a vehicle. A numbered place without its own picture takes its family's (`peoples_service_station_delta` → `peoples_service_station.jpg`) |
| `jurisdictions/` | jurisdiction, lowercased, without the company's last words (`hurston.png` for Hurston Dynamics, `peoples_alliance.png`) | small image in a ship, instead of the manufacturer's logo, when the place has no picture of its own |
| `manufacturers/` | `mfr_code` (`anvl.png`): the manufacturer code, lowercased (`xnaa` for Aopoa, `gama` for Gatac, `glsn` for Grey's Market, `grin` for Greycat) | small image, in a ship of that manufacturer (the large image when the ship has no photo); Discord shows it as a circle, so the logo sits inside the inscribed circle on a solid disc that stays readable in light and dark themes |
| `icons/` | generic key (`onfoot`, `logo`) | large image when there is no ship photo, manufacturer logo or planet image: `onfoot` on foot, `logo` (the Star Citizen logo) in every other case, menu included |

## Adding an image

1. Put the image in its folder, named and in the format given above.
2. Add its key (the file name without its extension) to the matching list under `images` in `data/sc-rpc-data.json`: `ships`, `planets`, `locations`, `jurisdictions`, `manufacturers` or `icons`. One more photo of a ship is listed the same way (`anvl_carrack-2`), next to the ship's first photo, which must exist (`anvl_carrack`).
3. If it comes from the wiki, credit it in [CREDITS.md](CREDITS.md), in the same commit.
4. Increment `version` in that file, as for any data change (see [CONTRIBUTING.md](../../CONTRIBUTING.md)): running apps get the new list with the next data release.

The app only uses an image whose key is listed: an unlisted one is sent as its bare key, which Discord only shows if the application has an Art Asset of that name; the small image is then left out. The images are served by the jsDelivr CDN from the `main` branch (`cdn.jsdelivr.net/gh/raidoudou/star-citizen-rpc@main/assets/game/...`), not from `raw.githubusercontent.com`, which Discord's image proxy often fails to fetch from. An image is live once merged, but jsDelivr caches `main` for a while: to show a new or replaced image right away, open the same path on `purge.jsdelivr.net` instead of `cdn.jsdelivr.net`. Discord may also keep showing the old version of a replaced image for a while.
