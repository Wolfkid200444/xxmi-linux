# XXMI Linux

XXMI Linux is a Tauri desktop app and command-line wrapper for existing Wine and Proton games. It manages importer packages, the shared 3DMloader runtime, mod folders, and per-game launch settings. It does not download game clients or Wine and Proton builds.

![XXMI Linux Game View](docs/screenshot-main.png)

![XXMI Linux Home Selector](docs/screenshot-home.png)

| Importer | Game |
| --- | --- |
| `gimi` | Genshin Impact |
| `srmi` | Honkai: Star Rail |
| `wwmi` | Wuthering Waves |
| `zzmi` | Zenless Zone Zero |
| `himi` | Honkai Impact 3rd |
| `efmi` | Arknights: Endfield |

## Connect an existing game

Make the AppImage executable, keep it at a stable path and open it. The examples below use `xxmi-linux` on your PATH. You can substitute the quoted absolute path to the AppImage.

1. Choose an importer and click **Install**. Missing shared packages install automatically. Use **Packages → Check Updates** to compare installed versions with the latest GitHub releases.
2. Click **Select Launcher** and choose a detected installation. **Show all detected installs** includes unmatched games. **+ Custom Prefix** takes absolute paths to an existing prefix, Wine or Proton runner and game executable.
3. Check the command preview in **Settings → Wrapper**. Set missing paths in **Settings → Advanced**. For a Steam game, **Start** uses the selected runner directly while Steam is unmodified. Once the XXMI wrapper is installed, **Start** uses Steam unless you enable **Direct Launch**. Other launchers use the selected runner directly.
4. Put each mod in a separate folder under **Mods → Open Mods Folder**, then refresh. Switching a mod off adds `DISABLED_` to its directory name. Switching it back on removes the prefix.

Automatic discovery supports Steam, An Anime Game Launcher (AAGL), The Honkers Railway Launcher (THRL), Honkers, Sleepy, Wavey, Lutris, Heroic, Bottles and Faugus. Custom Wine and Proton prefixes are bound manually. Flatpak launchers need access to the wrapper, game, runtime and data paths.

## Launch wrapper

```text
xxmi-linux --list-launchers
xxmi-linux --wrap <id> [--no-dx11] [--mode auto|hook|inject] -- <command...>
```

The wrapper takes a complete Wine, Proton or umu-run command after `--`. It starts the loader in the same prefix, forwards the original game command and waits for its exit. Choose the matching importer ID from the table. With Wine, pass the existing WINEPREFIX. For Proton, use the compatdata directory containing pfx or set WINEPREFIX to the pfx directory. For umu-run set WINEPREFIX and an absolute PROTONPATH pointing to the existing Proton installation.

```sh
WINEPREFIX="$HOME/Games/prefix" xxmi-linux --wrap gimi -- wine64 "/games/Genshin Impact/GenshinImpact.exe"
STEAM_COMPAT_DATA_PATH="/games/steamapps/compatdata/3513350" xxmi-linux --wrap wwmi --mode inject -- "/path/to/proton" run "/games/Client-Win64-Shipping.exe"
```

**Steam** — Leave Steam untouched to play unmodded from Steam and modded from XXMI. To mod both, exit Steam and choose **Settings → Wrapper → Write to Steam Launch Options**. XXMI preserves your arguments and backs up the active profile's `localconfig.vdf` to `localconfig.vdf.xxmi.bak`. **Remove from Steam** removes the wrapper. For manual setup, paste the copied wrapper into **Properties → General → Launch Options** with `%command%` intact.

```text
xxmi-linux --wrap wwmi -- %command%
```

**Lutris** — Open **Configure → System options** and set **Command prefix** to `xxmi-linux --wrap gimi --`.

**Heroic** — In the game's **Settings → Advanced → Wrapper**, set the wrapper executable to the XXMI Linux binary and its arguments to `--wrap srmi --`.

**Bottles** — In the program's launch options, prepend `xxmi-linux --wrap zzmi --` to the complete Wine command. If the field only accepts Windows executable arguments, use a custom binding or wrap the full runner command from a terminal.

Only Steam uses the literal `%command%` placeholder in these examples. The four tabs in **Settings → Wrapper** provide the corresponding snippets. Avoid moving the AppImage after copying its path.

## Settings and diagnostics

Use the eye on a Home tile to hide a game from Home and the top bar. **Show hidden** lets you restore it. **Settings → General / Launcher** also controls visible games, startup checks for launcher and package updates, and whether XXMI stays open, minimizes or closes on launch. Set the game's window mode and enable GameMode or MangoHud for direct launches there.

The importer tab controls shader and injection settings. **Auto-Configure Game** applies the WWMI level-of-detail fix or ZZMI high character quality. WWMI also has an optional 120 FPS unlock. **Advanced → Launch Hooks** accepts pre-launch and post-load shell commands.

Settings are saved in `$XDG_CONFIG_HOME/xxmi-linux/config.json` (default `~/.config/xxmi-linux/config.json`). Environment overrides are stored in plain text. Enter each launch argument in its own field to preserve spaces.

Use **Settings → General / Launcher → Data Directory** to change where XXMI stores packages, the shared runtime and `xxmi.log`. **Apply** leaves existing files in place. **Reset** restores `$XDG_DATA_HOME/xxmi-linux` (default `~/.local/share/xxmi-linux`). An absolute `XXMI_DATA_DIR` overrides the saved preference for any launcher or wrapper process that inherits it.

To keep mods elsewhere, select the game and use **Mods → Change Folder** or enter an absolute path in **Settings → Importer → Custom Mods Directory** and save. For example, EFMI can load from `/mnt/Chunky/Mods/EFMI/Skins/`. XXMI links the importer's `Mods` folder to that directory. Move or back up any existing mods and empty the original folder first. **Mods → Reset** restores an empty local folder and leaves the external files intact.

The **Live Logs** overlay shows the resolved loader or Steam command, recent history and output from direct desktop launches. Both desktop launches and external wrappers append loader output to `xxmi.log`. Wrapped games keep their own stdout and stderr. A successful Steam handoff reports the Steam command's exit status. **Clear** removes saved log history and clears the current output view.

Use Ctrl+0 for Home, Ctrl+1 through Ctrl+6 to switch visible games in top bar order, Ctrl+M for mods, Ctrl+, for settings, Ctrl+R to reload state and mods, Ctrl+F to search mods, Ctrl+L to toggle logs and Escape to dismiss a dialog.

## Build the AppImage

Use Linux with Node.js 22.12 or newer, npm, a current stable Rust toolchain, a C/C++ build toolchain, pkg-config and development packages for GTK 3 and WebKitGTK 4.1.

```sh
npm ci
npm run typecheck
npm run build
(cd src-tauri && cargo test)
npm run appimage
```

Find the executable bundle under `src-tauri/target/release/bundle/appimage/`. For development run `npm run tauri -- dev` to start Vite and the native backend together.

See [Backend integration](docs/BACKEND.md) for the command contract and package tests.


## Theme credits

The default theme wallpapers, game tiles and fonts come from [SpectrumQT/XXMI-Launcher](https://github.com/SpectrumQT/XXMI-Launcher) (GPL-3.0). Bundled fonts retain their respective copyright notices.
