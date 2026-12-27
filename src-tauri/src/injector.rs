use crate::{
    cli_wrap::{self, Plan},
    config::{Paths, Settings},
    d3dx_ini,
    importers::{self, Importer},
    launchers::Kind,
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
    ffi::OsString,
    os::unix::process::{CommandExt, ExitStatusExt},
    path::Path,
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::Duration,
};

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
    p: Plan,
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
    d3dx_ini::apply(&dir, s)?;
    packages::sync_libs(paths, meta.id)?;
    ensure!(dir.join("d3d11.dll").is_file(), "Install XXMI-Libs first");
    let mut signals = if headless {
        Some(Signals::new([SIGINT, SIGTERM, SIGHUP])?)
    } else {
        None
    };
    // Both desktop launches and --wrap start the loader here.
    mods::sync_mods_link(&dir, s.mods_dir.as_deref())?;
    paths.log(&format!("Starting {} in {}", meta.id, p.prefix.display()));
    let _loader = Loader(
        spawn(
            command(&p.loader)
                .current_dir(dir.parent().unwrap())
                .envs(&p.env)
                .envs(&p.loader_env)
                .process_group(0),
            app,
        )
        .context("Could not start 3dmloader")?,
    );
    let mut game = command(&p.game);
    if let Some(cwd) = &p.game_dir {
        game.current_dir(cwd);
    }
    if headless {
        game.process_group(0);
    }
    let mut child = spawn(game.envs(&p.env), app).context("Could not start game")?;
    let status = if let Some(ref mut signals) = signals {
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
        child.wait()?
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
    let mut s = c.settings[id].clone();
    let i = c
        .bindings
        .get(id)
        .context("Bind a game installation first")?;
    if i.launcher == Kind::Steam && !s.direct_launch {
        let app = i
            .app_id
            .as_deref()
            .context("Missing Steam app ID")?
            .parse::<u32>()?;
        let mut cmd = if i.flatpak {
            let mut c = Command::new("flatpak");
            c.args(["run", "com.valvesoftware.Steam"]);
            c
        } else {
            Command::new("steam")
        };
        cmd.arg("-applaunch").arg(app.to_string());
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
        .as_ref()
        .or(i.exe.as_ref())
        .context("Select the game executable")?
        .clone();
    ensure!(exe.is_absolute(), "Select an absolute game executable path");
    ensure!(
        prefix.is_absolute() && prefix.is_dir(),
        "Select an existing absolute Wine prefix"
    );
    let mut game = vec![runner.clone().into_os_string()];
    if cli_wrap::basename(runner.as_os_str()) == "proton" {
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
    s.env
        .insert("WINEPREFIX".into(), prefix.display().to_string());
    game.push(exe.clone().into_os_string());
    let mut p = cli_wrap::plan(
        meta,
        &s,
        game,
        &paths.data.join("bin/3dmloader.exe"),
        &env::vars_os().collect(),
    )?;
    p.game_dir = exe.parent().map(Path::to_path_buf);
    Ok(Launch::Direct(Box::new((s, p))))
}

// Desktop launches stream output to the UI only. CLI wrappers inherit the
// launcher's standard streams. Never persist potentially sensitive game output.
fn spawn(cmd: &mut Command, app: Option<&tauri::AppHandle>) -> Result<Child> {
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
                "Requesting {id} via Steam. Steam launch options must include the XXMI wrapper."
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
            let loader = p
                .loader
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
