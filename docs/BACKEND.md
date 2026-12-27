# XXMI Linux backend

## Build and test

Use a Linux host with a current Rust toolchain, Node.js 22.12 or later, npm, pkg-config, GTK 3 and WebKitGTK 4.1 development files.

```sh
npm ci
npm run build
(cd src-tauri && cargo test)
(cd src-tauri && cargo clippy --all-targets -- -D warnings)
npm run appimage
```

The bundle lands under `src-tauri/target/release/bundle/appimage/`. The npm script sets the GTK library directory from pkg-config and skips linuxdeploy's second strip pass. Rust already strips the release binary. For the Cargo CLI use the same settings.

```sh
NO_STRIP=1 LD_GTK_LIBRARY_PATH="$(pkg-config --variable=libdir gtk+-3.0)" cargo tauri build
```

Run `npm run tauri -- dev` for the desktop window. To exercise the real release APIs and installation into a temporary directory, run the opt-in test from `src-tauri`.

```sh
cargo test live_package_installation -- --ignored --nocapture
```

## Desktop integration

Use the typed `backend` object and exported interfaces in [src/backend.ts](../src/backend.ts). All invocations return promises. Errors reject with a message. The scan returns detected launcher roots and games, including installations whose `importerId` is null. Bind a selected record to any importer. For a custom binding, use launcher `custom`, a stable id, a name, absolute `prefix`, `runner` and `exe` paths, `flatpak: false`, and null for unused fields.

Subscribe to `backend.onProgress` before installing. Its return value resolves to an unsubscribe function. Each package, including missing shared dependencies, reports its own progress. Refresh state after completion. The installer checks release asset size and available GitHub SHA-256 digests, skips Mods entries and backs up an existing d3dx.ini to d3dx.ini.bak on upgrade. Three requested SpectrumQT release endpoints currently return 404. Fallbacks follow the XXMI Launcher definitions for [GIMI](https://github.com/SpectrumQT/XXMI-Launcher/blob/main/src/xxmi_launcher/core/packages/model_importers/gimi_package.py), [ZZMI](https://github.com/SpectrumQT/XXMI-Launcher/blob/main/src/xxmi_launcher/core/packages/model_importers/zzmi_package.py) and [HIMI](https://github.com/SpectrumQT/XXMI-Launcher/blob/main/src/xxmi_launcher/core/packages/model_importers/himi_package.py).

The desktop saves `lastView` through `set_last_view` whenever you choose Home or a game. Startup restores `"home"` or a known importer ID from the config, with webview storage as a fallback.

The config file stays at `$XDG_CONFIG_HOME/xxmi-linux/config.json`. Both desktop and wrapper use the first absolute path from `XXMI_DATA_DIR` and the saved `dataDir`, falling back to `$XDG_DATA_HOME/xxmi-linux`. The XDG defaults are `~/.config` and `~/.local/share`. Environment overrides in importer settings are stored in plain text.

`backend.setDataDir(path)` creates and saves the chosen directory. Pass `null` or an empty string to reset. The returned app state reports the active `dataDir`, `defaultDataDir`, saved `customDataDir` and `dataDirFromEnv`. Package versions are tracked separately for each data directory. Changing paths leaves files in place.

Shared executables and libraries live in `bin/`. Each importer has its own `importers/<id>/d3dx.ini` and `Mods/`. An absolute `settings[id].modsDir` makes `Mods` a symlink to the selected folder. Saving settings, installing the importer and starting the loader synchronize the link. A nonempty local folder blocks linking. Clearing the setting replaces the link with an empty local directory.

## Launching

Install the chosen importer before launching. The wrapper uses existing prefixes and runners. No game or Proton installer is included.

```sh
xxmi-linux --list-launchers
WINEPREFIX=/absolute/path/to/prefix xxmi-linux --wrap gimi -- wine64 "/path/to/GenshinImpact.exe"
xxmi-linux --wrap wwmi --no-dx11 --mode hook -- /path/to/proton run "/path/to/Client-Win64-Shipping.exe"
```

For Proton, set `STEAM_COMPAT_DATA_PATH` to the directory containing the existing `pfx` or set `WINEPREFIX` to that pfx. For umu-run, supply `WINEPREFIX` and an absolute `PROTONPATH` pointing to a local Proton directory. Use separate array elements for custom arguments, including paths containing spaces.

For Steam, paste the result of `getWrapCommand(id)` into the game's launch options. When Steam supplies a runtime wrapper, XXMI starts the loader and game together in one container. The runtime keeps its original verb. The inner Proton commands use `run` because `waitforexitandrun` would wait for the loader's Wine server to stop. XXMI adds the data, importer and custom mods directories to both Steam mount lists. Launching through Steam returns the Steam command status. Direct launch waits for the game and returns its exit code. If a sandbox hides the AppImage, data directory, or runner, provide paths visible to that launcher or choose an accessible direct runner. The scan leaves unresolved paths null for manual selection.

The desktop polls `get_running_importers` every 1.5 seconds and refreshes on focus, launch and stop. It tracks direct process groups and checks the current user's visible Linux processes for game executable names, including the configured override or bound executable. Hover over **Running** and click **Kill** to call `stop_importer`. This stops the direct group, all matching game instances, and loaders with that importer ID. Games with identical executable names can match even when launched separately. The Steam wrapper also cleans up its loader group on exit.

## Desktop diagnostics

`get_app_state` includes `prefixReady`, keyed by importer, for the currently selected prefix. `launch_preview` resolves the same Steam command or loader arguments used by the launch path. It omits arbitrary environment overrides. A missing binding or incomplete configuration rejects the preview without adding a log entry.

`get_logs` reads the most recent 64 KiB of activity history. `log-history` sends a replacement string array when that file changes, including writes from external wrappers. XXMI appends launch summaries and loader stdout and stderr to `xxmi.log`. Each `process-output` event carries a tuple of stream (`OUT` or `ERR`) and text from the game or Steam client during desktop launches. This game and client output stays in memory. `clear_logs` removes the history file.

`list_mods` and `toggle_mod` include each mod's top-level `iniCount`. `open_importer_item` opens the selected importer's d3dx.ini or, when passed a single mod folder name, that mod directory.
