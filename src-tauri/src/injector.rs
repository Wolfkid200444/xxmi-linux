mod processes;
pub use processes::{running_importers, stop};

use crate::{
    cli_wrap::{self, Plan},
    config::{Paths, Settings},
    d3dx_ini, game_config,
    importers::{self, Importer},
    launchers::{game_executable, steam, steam_options, Install, Kind},
    mods, packages,
};
use anyhow::{ensure, Context, Result};
use nix::{
    sys::signal::{killpg, Signal},
    unistd::Pid,
};
use signal_hook::{
    consts::{SIGHUP, SIGINT, SIGTERM},
    iterator::Signals,
};
use std::{
    env,
    ffi::{OsStr, OsString},
    fs::File,
    os::unix::process::{CommandExt, ExitStatusExt},
    path::Path,
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::Duration,
};

#[derive(serde::Serialize)]
pub struct SystemTools {
    gamemode: bool,
    mangohud: bool,
}
pub fn system_tools() -> SystemTools {
    use std::os::unix::fs::PermissionsExt;
    let path = env::var_os("PATH").unwrap_or_default();
    let available = |name: &str| {
        env::split_paths(&path).any(|dir| {
            dir.join(name)
                .metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    };
    SystemTools {
        gamemode: available("gamemoderun"),
        mangohud: available("mangohud"),
    }
}

fn enhance_direct(plan: &mut Plan, settings: &Settings, tools: SystemTools) {
    if settings.use_gamemode && tools.gamemode {
        plan.game.insert(0, "gamemoderun".into());
    }
}

fn start_hook(script: &str, plan: &Plan, app: Option<&tauri::AppHandle>) -> Result<Child> {
    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c").arg(script).envs(&plan.env);
    if let Some(dir) = &plan.game_dir {
        cmd.current_dir(dir);
    }
    spawn(&mut cmd, app)
}

fn code(status: ExitStatus) -> i32 {
    status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or_default())
}
fn command(args: &[OsString]) -> Command {
    let mut c = Command::new(&args[0]);
    c.args(&args[1..]);
    c
}
// AppRun's GTK setup belongs to the AppImage alone. Preserve native desktop
// settings on launches that don't originate from an AppImage.
fn sanitize_appimage(cmd: &mut Command) -> Result<()> {
    let appdir = env::var_os("APPDIR").filter(|d| !d.is_empty());
    if appdir.is_none() && env::var_os("APPIMAGE").is_none() {
        return Ok(());
    }
    for key in [
        "APPIMAGE",
        "APPDIR",
        "OWD",
        "ARGV0",
        "PYTHONDONTWRITEBYTECODE",
        "GTK_DATA_PREFIX",
        "GTK_THEME",
        "GSETTINGS_SCHEMA_DIR",
        "GI_TYPELIB_PATH",
        "GIO_MODULE_DIR",
        "GTK_EXE_PREFIX",
        "GTK_PATH",
        "GTK_IM_MODULE_FILE",
        "GDK_PIXBUF_MODULE_FILE",
    ] {
        cmd.env_remove(key);
    }
    if let Some(dir) = appdir {
        if let Some(pyhome) = cmd
            .get_envs()
            .find(|(k, _)| *k == "PYTHONHOME")
            .map(|(_, v)| v.map(OsStr::to_owned))
            .unwrap_or_else(|| env::var_os("PYTHONHOME"))
        {
            if Path::new(&pyhome).starts_with(&dir) {
                cmd.env_remove("PYTHONHOME");
            }
        }
        for key in [
            "PATH",
            "LD_LIBRARY_PATH",
            "PYTHONPATH",
            "XDG_DATA_DIRS",
            "QT_PLUGIN_PATH",
            "GST_PLUGIN_SYSTEM_PATH",
            "GST_PLUGIN_SYSTEM_PATH_1_0",
            "PERLLIB",
        ] {
            let value = cmd
                .get_envs()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.map(OsStr::to_owned))
                .unwrap_or_else(|| env::var_os(key));
            if let Some(value) = value {
                let paths = env::split_paths(&value).filter(|p| !p.starts_with(&dir));
                let clean = env::join_paths(paths)?;
                if clean.is_empty() {
                    cmd.env_remove(key);
                } else {
                    cmd.env(key, clean);
                }
            }
        }
    }
    Ok(())
}

// Resolve paths after sync_mods_link has created a newly selected directory.
// Include symlink spellings too, since the loader and Mods link use those paths.
fn steam_mounts(p: &mut Plan, data: &Path, importer: &Path, mods: Option<&Path>) -> Result<()> {
    let mut mounts = Vec::new();
    for path in [data, importer].into_iter().chain(mods) {
        mounts.push(path.to_owned());
        let resolved = path.canonicalize()?;
        if resolved != path {
            mounts.push(resolved);
        }
    }
    for key in ["STEAM_COMPAT_MOUNTS", "PRESSURE_VESSEL_FILESYSTEMS_RW"] {
        let mut entries = Vec::new();
        for value in [env::var_os(key), p.env.get(OsStr::new(key)).cloned()]
            .into_iter()
            .flatten()
        {
            entries.extend(env::split_paths(&value).filter(|p| !p.as_os_str().is_empty()));
        }
        for path in &mounts {
            if !entries.contains(path) {
                entries.push(path.clone());
            }
        }
        p.env.insert(
            key.into(),
            env::join_paths(entries).with_context(|| format!("Invalid path in {key}"))?,
        );
    }
    Ok(())
}

// Only signal the process group we started for this loader. Never tear down a
// shared Wine server or kill other games in the same prefix.
struct Loader(Child);
impl Drop for Loader {
    fn drop(&mut self) {
        let group = Pid::from_raw(self.0.id() as i32);
        let _ = killpg(group, Signal::SIGTERM);
        for _ in 0..10 {
            if matches!(self.0.try_wait(), Ok(Some(_))) && killpg(group, None).is_err() {
                return;
            }
            thread::sleep(Duration::from_millis(25));
        }
        let _ = killpg(group, Signal::SIGKILL);
        let _ = self.0.wait();
    }
}
pub fn execute(
    paths: &Paths,
    meta: &Importer,
    s: &Settings,
    mut p: Plan,
    app: Option<&tauri::AppHandle>,
) -> Result<i32> {
    let headless = app.is_none();
    let dir = paths.importer(meta.id)?;
    ensure!(
        p.prefix.is_dir(),
        "Wine prefix does not exist: {}",
        p.prefix.display()
    );
    ensure!(
        paths.data.join("bin/3dmloader.exe").is_file(),
        "Install 3dmloader first"
    );
    d3dx_ini::apply(&dir, meta.id, s)?;
    packages::sync_libs(paths, meta.id)?;
    ensure!(dir.join("d3d11.dll").is_file(), "Install XXMI-Libs first");
    let mut signals = if headless {
        Some(Signals::new([SIGINT, SIGTERM, SIGHUP])?)
    } else {
        None
    };
    mods::sync_mods_link(&dir, s.mods_dir.as_deref())?;
    if let Err(e) = game_config::apply(paths, meta.id, s, p.exe_dir.as_deref()) {
        paths.log(&format!("Skipping {} game configuration: {e:#}", meta.id));
    }
    if let Some(script) = s.pre_launch.as_deref().filter(|s| !s.trim().is_empty()) {
        let status = start_hook(script, &p, app)
            .context("Pre-launch hook failed")?
            .wait()?;
        ensure!(
            status.success(),
            "Pre-launch hook exited with status {}",
            code(status)
        );
    }
    paths.log(&format!("Starting {} in {}", p.summary, p.prefix.display()));
    let _loader = if let Some(args) = &p.loader {
        let log = File::options()
            .create(true)
            .append(true)
            .open(paths.data.join("xxmi.log"))
            .context("Cannot open xxmi.log for 3dmloader")?;
        let mut loader = command(args);
        loader
            .current_dir(dir.parent().unwrap())
            .envs(&p.env)
            .envs(&p.loader_env)
            .stdout(log.try_clone()?)
            .stderr(log)
            .process_group(0);
        Some(Loader(
            spawn(&mut loader, None).context("Could not start 3dmloader")?,
        ))
    } else {
        steam_mounts(&mut p, &paths.data, &dir, s.mods_dir.as_deref())?;
        None
    };
    let mut game = command(&p.game);
    if let Some(cwd) = &p.game_dir {
        game.current_dir(cwd);
    }
    game.process_group(0).envs(&p.env);
    let mut start_game = || {
        let child = spawn(&mut game, app).context("Could not start game")?;
        // The Steam script invokes this inside the runtime after Proton starts.
        if p.loader.is_some() {
            if let Some(script) = s.post_load.as_deref().filter(|s| !s.trim().is_empty()) {
                // Never wait on a user process while holding the direct-launch registry lock.
                match start_hook(script, &p, app) {
                    Ok(mut hook) => {
                        let paths = paths.clone();
                        thread::spawn(move || match hook.wait() {
                            Ok(status) if status.success() => (),
                            Ok(status) => paths.log(&format!(
                                "Post-load hook exited with status {}",
                                code(status)
                            )),
                            Err(e) => paths.log(&format!("Post-load hook failed: {e}")),
                        });
                    }
                    Err(e) => paths.log(&format!("Post-load hook failed: {e:#}")),
                }
            }
        }
        Ok(child)
    };
    let status = if let Some(ref mut signals) = signals {
        let mut child = start_game()?;
        loop {
            for sig in signals.pending() {
                if let Ok(sig) = Signal::try_from(sig) {
                    let _ = killpg(Pid::from_raw(child.id() as i32), sig);
                }
            }
            if let Some(status) = child.try_wait()? {
                break status;
            }
            thread::sleep(Duration::from_millis(40))
        }
    } else {
        processes::run_direct(meta.id, start_game)?
    };
    let result = code(status);
    paths.log(&format!("{} exited with status {result}", meta.id));
    Ok(result)
}
enum Launch {
    Steam(Command),
    Direct(Box<(Settings, Plan)>),
}

fn resolve(paths: &Paths, id: &str) -> Result<Launch> {
    let meta = importers::get(id)?;
    let c = paths.load()?;
    let i = c
        .bindings
        .get(id)
        .context("Bind a game installation first")?;
    let root = (i.launcher == Kind::Steam)
        .then(|| steam::bound_root(i))
        .flatten();
    plan_install(paths, meta, c.settings[id].clone(), i, root.as_deref())
}

fn plan_install(
    paths: &Paths,
    meta: &Importer,
    mut s: Settings,
    i: &Install,
    root: Option<&Path>,
) -> Result<Launch> {
    let steam_app = (i.launcher == Kind::Steam)
        .then(|| steam_options::bound_app(i))
        .transpose()?;
    if let Some(app) = steam_app.filter(|app| {
        !s.direct_launch
            && root.is_some_and(|root| steam_options::status(root, app, meta.id).has_wrapper)
    }) {
        let mut cmd = if i.flatpak {
            let mut c = Command::new("flatpak");
            c.args(["run", "com.valvesoftware.Steam"]);
            c
        } else {
            Command::new("steam")
        };
        cmd.arg("-applaunch").arg(app);
        return Ok(Launch::Steam(cmd));
    }
    let prefix = s
        .prefix
        .as_ref()
        .or(i.prefix.as_ref())
        .context("Set an existing Wine prefix")?
        .clone();
    let runner = s
        .runner
        .as_ref()
        .or(i.runner.as_ref())
        .context("Select an installed Wine/Proton runner")?
        .clone();
    let exe = s
        .exe
        .clone()
        .or_else(|| i.exe.clone())
        .or_else(|| game_executable(i.game_path.as_deref()?, meta))
        .context("Select the game executable")?;
    ensure!(exe.is_absolute(), "Select an absolute game executable path");
    ensure!(
        prefix.is_absolute() && prefix.is_dir(),
        "Select an existing absolute Wine prefix"
    );
    let mut game = Vec::new();
    let proton = cli_wrap::basename(runner.as_os_str()) == "proton";
    if let Some(app) = steam_app {
        s.env.insert("SteamAppId".into(), app.to_owned());
        s.env.insert("SteamGameId".into(), app.to_owned());
        if let Some(game_dir) = i.game_path.as_deref().or_else(|| exe.parent()) {
            s.env.insert(
                "STEAM_COMPAT_INSTALL_PATH".into(),
                game_dir.display().to_string(),
            );
        }
        if let Some(root) = root {
            s.env
                .entry("STEAM_COMPAT_CLIENT_INSTALL_PATH".into())
                .or_insert_with(|| root.display().to_string());
            if proton {
                if let Some(runtime) = steam::runtime(root) {
                    game.extend([
                        runtime.into_os_string(),
                        "--verb=waitforexitandrun".into(),
                        "--".into(),
                    ]);
                }
            }
        }
    }
    game.push(runner.clone().into_os_string());
    if proton {
        let data = if prefix.ends_with("pfx") {
            prefix.parent().unwrap()
        } else {
            prefix.as_path()
        };
        ensure!(
            data.join("pfx").is_dir(),
            "Proton needs an existing compatdata directory containing pfx"
        );
        s.env
            .insert("STEAM_COMPAT_DATA_PATH".into(), data.display().to_string());
        if !s.env.contains_key("STEAM_COMPAT_CLIENT_INSTALL_PATH")
            && env::var_os("STEAM_COMPAT_CLIENT_INSTALL_PATH").is_none()
        {
            let home = dirs::home_dir().context("Missing home directory")?;
            if let Some(root) = [
                home.join(".local/share/Steam"),
                home.join(".steam/steam"),
                home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
            ]
            .into_iter()
            .find(|p| p.is_dir())
            {
                s.env.insert(
                    "STEAM_COMPAT_CLIENT_INSTALL_PATH".into(),
                    root.display().to_string(),
                );
            }
        }
        game.push("run".into());
    }
    if !proton {
        s.env
            .insert("WINEPREFIX".into(), prefix.display().to_string());
    }
    game.push(exe.clone().into_os_string());
    let mut p = cli_wrap::plan(meta, &s, game, paths, &env::vars_os().collect())?;
    if p.loader.is_none() {
        let mut mounts = Vec::new();
        if let Some(old) = s.env.get("STEAM_COMPAT_MOUNTS") {
            mounts.extend(env::split_paths(old));
        }
        mounts.extend(
            [p.prefix.parent(), runner.parent(), exe.parent()]
                .into_iter()
                .flatten()
                .filter(|p| p.is_absolute())
                .map(Path::to_owned),
        );
        p.env
            .insert("STEAM_COMPAT_MOUNTS".into(), env::join_paths(mounts)?);
    }
    enhance_direct(&mut p, &s, system_tools());
    p.game_dir = exe.parent().map(Path::to_path_buf);
    Ok(Launch::Direct(Box::new((s, p))))
}

// Only the loader writes to xxmi.log. Game output stays with the launcher
// or streams directly to the desktop UI.
fn spawn(cmd: &mut Command, app: Option<&tauri::AppHandle>) -> Result<Child> {
    sanitize_appimage(cmd)?;
    let Some(app) = app else {
        return Ok(cmd.spawn()?);
    };
    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    fn forward(
        mut pipe: impl std::io::Read + Send + 'static,
        stream: &'static str,
        app: tauri::AppHandle,
    ) {
        use tauri::Emitter;
        thread::spawn(move || {
            let mut buf = [0; 8192];
            while let Ok(n) = pipe.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let _ = app.emit(
                    "process-output",
                    (stream, String::from_utf8_lossy(&buf[..n])),
                );
            }
        });
    }
    if let Some(out) = child.stdout.take() {
        forward(out, "OUT", app.clone());
    }
    if let Some(err) = child.stderr.take() {
        forward(err, "ERR", app.clone());
    }
    Ok(child)
}

pub fn launch(paths: &Paths, id: &str, app: &tauri::AppHandle) -> Result<i32> {
    match resolve(paths, id)? {
        Launch::Steam(mut cmd) => {
            paths.log(&format!(
                "Requesting {id} via {cmd:?} with the configured Steam wrapper."
            ));
            Ok(code(spawn(&mut cmd, Some(app))?.wait()?))
        }
        Launch::Direct(plan) => {
            let (s, p) = *plan;
            execute(paths, importers::get(id)?, &s, p, Some(app))
        }
    }
}

pub fn preview(paths: &Paths, id: &str) -> Result<String> {
    fn quote(s: &std::ffi::OsStr) -> String {
        let text = s.to_string_lossy();
        if !text.is_empty()
            && text
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"/_-.:".contains(&c))
        {
            text.into_owned()
        } else {
            format!("'{}'", text.replace('\'', "'\"'\"'"))
        }
    }
    Ok(match resolve(paths, id)? {
        Launch::Steam(cmd) => std::iter::once(cmd.get_program())
            .chain(cmd.get_args())
            .map(quote)
            .collect::<Vec<_>>()
            .join(" "),
        Launch::Direct(plan) => {
            let (_, p) = *plan;
            if p.loader.is_none() {
                return Ok(format!(
                    "STEAM_COMPAT_DATA_PATH={} {}",
                    quote(&p.env[OsStr::new("STEAM_COMPAT_DATA_PATH")]),
                    p.summary
                ));
            }
            let loader = p
                .loader
                .as_ref()
                .unwrap()
                .iter()
                .map(|s| quote(s))
                .collect::<Vec<_>>()
                .join(" ");
            format!(
                "WINEPREFIX={} LOADER_MODE={} {loader}",
                quote(p.prefix.as_os_str()),
                quote(&p.loader_env[std::ffi::OsStr::new("LOADER_MODE")])
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::WindowMode;
    use std::{fs, os::unix::fs::PermissionsExt};

    #[test]
    fn window_flags_and_optional_tools_only_affect_game_command() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let paths = Paths {
            data: tmp.path().into(),
            config: tmp.path().join("config.json"),
        };
        for (id, mode, flags) in [
            ("zzmi", WindowMode::Borderless, vec!["-popupwindow"]),
            (
                "gimi",
                WindowMode::Fullscreen,
                vec!["-screen-fullscreen", "1"],
            ),
            (
                "efmi",
                WindowMode::Windowed,
                vec!["-screen-fullscreen", "0"],
            ),
            ("wwmi", WindowMode::Windowed, vec!["-windowed"]),
        ] {
            let settings = Settings {
                window_mode: mode,
                use_gamemode: true,
                use_mangohud: true,
                ..Default::default()
            };
            let mut p = cli_wrap::plan(
                importers::get(id)?,
                &settings,
                vec!["wine".into(), "game.exe".into()],
                &paths,
                &cli_wrap::Env::from([("WINEPREFIX".into(), tmp.path().into())]),
            )?;
            let expected: Vec<OsString> = flags.into_iter().map(Into::into).collect();
            assert!(p.game.ends_with(&expected));
            assert_eq!(p.env[OsStr::new("MANGOHUD")], "1");
            enhance_direct(
                &mut p,
                &settings,
                SystemTools {
                    gamemode: false,
                    mangohud: true,
                },
            );
            assert_eq!(p.game[0], "wine");
            enhance_direct(
                &mut p,
                &settings,
                SystemTools {
                    gamemode: true,
                    mangohud: true,
                },
            );
            assert_eq!(p.game[0], "gamemoderun");
            assert_eq!(p.loader.unwrap()[0], "wine");
        }
        Ok(())
    }

    #[test]
    fn steam_launch_selects_native_only_for_an_active_wrapper() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let paths = Paths {
            data: root.join("data"),
            config: root.join("config.json"),
        };
        let runtime = root.join("lib/steamapps/common/SteamLinuxRuntime_4/_v2-entry-point");
        let proton = root.join("Proton/proton");
        let prefix = root.join("steamapps/compatdata/123/pfx");
        let vdf = root.join("userdata/1/config/localconfig.vdf");
        for d in [
            runtime.parent().unwrap(),
            proton.parent().unwrap(),
            &prefix,
            vdf.parent().unwrap(),
            &paths.data.join("bin"),
            &paths.importer("efmi")?,
        ] {
            fs::create_dir_all(d)?;
        }
        fs::write(
            root.join("steamapps/libraryfolders.vdf"),
            format!(
                r#""libraryfolders" {{ "1" {{ "path" "{}/lib" }} }}"#,
                root.display()
            ),
        )?;
        let meta = importers::get("efmi")?;
        let i = Install {
            launcher: Kind::Steam,
            app_id: Some("123".into()),
            runner: Some(proton.clone()),
            exe: Some(root.join("Endfield.exe")),
            prefix: Some(prefix.clone()),
            ..Default::default()
        };
        let plan = |s| plan_install(&paths, meta, s, &i, Some(root));
        fs::write(
            &vdf,
            r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" { "123" { "LaunchOptions" "'xxmi' --wrap efmi -- %command%" } } } } } }"#,
        )?;
        let Launch::Steam(cmd) = plan(Settings::default())? else {
            panic!("missing Steam handoff")
        };
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["-applaunch", "123"]);
        assert!(matches!(
            plan(Settings {
                direct_launch: true,
                ..Default::default()
            })?,
            Launch::Direct(_)
        ));
        fs::remove_file(&vdf)?;
        fs::write(&runtime, "#!/bin/sh\nshift 2\nexec \"$@\"\n")?;
        fs::write(
            &proton,
            r#"#!/bin/sh
case "$2" in
    *3dmloader.exe) echo "$SteamAppId" > "$TEST_DIR/loader"; exec sleep 10 ;;
    *) test -f pre && test -f loader && echo "$SteamGameId" > game || exit 88 ;;
esac
"#,
        )?;
        for script in [&runtime, &proton] {
            fs::set_permissions(script, fs::Permissions::from_mode(0o755))?;
        }
        for file in [
            "bin/3dmloader.exe",
            "importers/efmi/d3dx.ini",
            "importers/efmi/d3d11.dll",
        ] {
            fs::write(paths.data.join(file), "")?;
        }
        let mut settings = Settings {
            pre_launch: Some("touch pre".into()),
            post_load: Some("touch post".into()),
            ..Default::default()
        };
        settings
            .env
            .insert("TEST_DIR".into(), root.display().to_string());
        let Launch::Direct(planned) = plan(settings)? else {
            panic!("clean Steam must launch directly")
        };
        let (s, p) = *planned;
        assert!(p.loader.is_none());
        assert_eq!(p.game[0], runtime);
        assert_eq!(
            p.env[OsStr::new("STEAM_COMPAT_DATA_PATH")],
            prefix.parent().unwrap()
        );
        assert_eq!(execute(&paths, meta, &s, p, None)?, 0);
        assert_eq!(fs::read_to_string(root.join("game"))?, "123\n");
        assert_eq!(fs::read_to_string(root.join("loader"))?, "123\n");
        assert!(root.join("post").is_file());
        assert!(!vdf.exists());
        Ok(())
    }
}
