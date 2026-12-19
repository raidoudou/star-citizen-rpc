# Contributing

Contributions are welcome (issues and pull requests, French or English). The project is MIT-licensed, except the Star Citizen images in `assets/game/` and `assets/fankit/` (see [assets/game/README.md](assets/game/README.md)).

To add a ship, planet or manufacturer image, follow [assets/game/README.md](assets/game/README.md). An image from the Star Citizen Wiki is CC BY-SA 4.0: credit it in [assets/game/CREDITS.md](assets/game/CREDITS.md) in the same pull request.

## Fix a log rule or add a ship

Log rules and the ships table live in one file, `data/sc-rpc-data.json`, which is also embedded in the app.

1. Edit `data/sc-rpc-data.json` (a rule in `log_rules`, or an entry in the ships table).
2. **Increment `version`** (a number). The app only accepts a data bundle newer than the one it already has.
3. Validate: `cargo run -p sc-rpc-core --example validate-data` (prints `OK version <N>`). Pass a tag to also check the version against it: `cargo run -p sc-rpc-core --example validate-data -- data-v2`.
4. Open a pull request. A log rule can only produce the event types already known to the app. If you change a pattern, mention the real `Game.log` line it matches (without your server address or shard).

After merge, the maintainer tags `data-vN` (N = `version`). The `data-release` workflow validates, signs and publishes the file, and running apps pick it up within 6 hours.

## Find which telemetry fields change in game

The telemetry has no field for some states (quantum travel, for example): the app infers them from a signature of other fields, set in `telemetry_paths.quantum_when` (every condition must hold). To find such a signature, record the stream while you play and note the times of what you do:

```
cargo run -p sc-rpc-core --example telemetry-dump -- "<game folder>\LIVE\Bin64\StarCitizen.exe" > dump.txt
```

Each line is a UTC time, a field path and its new value (`<default>` when a field drops back to `0` or `false`). Telemetry must be enabled for the game channel. Check the signature against actions that could look alike (boost, landing...) before proposing it.

## Run the tests

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm -C app install
pnpm -C app check
pnpm -C app test
```

The UI must be built (`pnpm -C app build`) before any `cargo` step that compiles the app crate.

## Maintainers: release setup

One-time setup, done by the repository owner. Never commit the private key.

1. Generate the signing key (it protects both app updates and data bundles):
   `pnpm -C app tauri signer generate -w ~/.tauri/sc-rpc.key`
2. Put the **public** key content in two places:
   - `app/src-tauri/tauri.conf.json`, `plugins.updater.pubkey` (replace `REPLACE_WITH_TAURI_SIGNER_PUBKEY`);
   - `crates/core/src/pubkey.txt` (currently `UNSET`: until then data downloads and app updates are disabled and the app silently keeps its embedded data).
3. In the GitHub repository settings (Secrets and variables, Actions), add:
   - `TAURI_SIGNING_PRIVATE_KEY`: content of the private key file;
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: its password;
   - `SCRPC_DISCORD_APP_ID`: the Discord application ID.
4. Releasing the app is automatic: every merge into `main` that changes `app/`, `crates/`, `data/` or the Cargo files runs `Auto release`. It raises the patch version (`0.2.0` → `0.2.1`), pushes the release commit and the `v<version>` tag, then runs `Release`, which builds the Windows and Linux installers and publishes them with `latest.json`. For a minor or major version, set it in the PR (`tauri.conf.json`, `app/src-tauri/Cargo.toml`, `app/package.json`): a version with no tag yet is released as is. Pushing a `v<version>` tag by hand still works. Installed apps check for updates at startup and every 6 hours, then ask, or install on their own if the user chose so in the settings.
5. Release data: push a tag `data-v<N>`.

The README's presence animation (`docs/presence.gif`) is rendered with [HyperFrames](https://github.com/heygen-com/hyperframes) from `docs/demo/index.html` (FFmpeg required):

```
npx hyperframes render docs/demo -o docs/demo/renders/presence.mp4
ffmpeg -i docs/demo/renders/presence.mp4 -vf "fps=15,scale=800:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=128:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle" -loop 0 docs/presence.gif
```

`docs/screenshot-app.png` (English) and `docs/screenshot-app.fr.png` (French) are the app window in demo mode (`sc-rpc-app.exe --demo`), with the app language set in the settings.
