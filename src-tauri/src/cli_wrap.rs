use crate::{
    config::{Paths, Settings},
    importers::{self, Importer, Mode},
    injector, launchers,
};
use anyhow::{bail, ensure, Context, Result};
use std::{
    collections::BTreeMap,
    env,
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
};

const HELP: &str = "XXMI Linux — use an existing Wine/Proton installation

  xxmi-linux                                      Open the desktop app
  xxmi-linux --list-launchers                     Print detected installs as JSON
  xxmi-linux --wrap <id> [--no-dx11] [--mode auto|hook|inject] -- <command...>
  xxmi-linux --help | --version

Importers: gimi, srmi, wwmi, zzmi, himi, efmi
Steam launch options: xxmi-linux --wrap wwmi -- %command%";

pub type Env = BTreeMap<OsString, OsString>;
#[derive(Debug)]
pub struct Plan {
    pub game: Vec<OsString>,
    pub loader: Vec<OsString>,
    pub env: Env,
    pub loader_env: Env,
    pub prefix: PathBuf,
    pub game_dir: Option<PathBuf>,
}
pub fn basename(arg: &OsStr) -> &str {
    Path::new(arg)
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("")
}
fn env_path(env: &Env, key: &str) -> Option<PathBuf> {
    env.get(OsStr::new(key))
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
}
fn runner(args: &[OsString]) -> Option<(usize, usize)> {
    for (i, arg) in args.iter().enumerate() {
        match basename(arg) {
            "proton"
                if args.get(i + 1).is_some_and(|a| {
                    a == "waitforexitandrun" || a == "run" || a == "runinprefix"
                }) =>
            {
                return Some((i, i + 2))
            }
            "wine" | "wine64" | "wine-staging" | "wine64-staging" | "umu-run" | "umu-run.sh" => {
                return Some((i, i + 1))
            }
            _ => {}
        }
    }
    None
}
pub fn plan(
    meta: &Importer,
    settings: &Settings,
    mut game: Vec<OsString>,
    loader: &Path,
    inherited: &Env,
) -> Result<Plan> {
    ensure!(!game.is_empty(), "Missing wrapped command");
    settings.validate()?;
    let mut env: Env = settings
        .env
        .iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect();
    let (pos, end) =
        runner(&game).context("No Wine, Proton or umu-run runner in the wrapped command")?;
    // Keep Steam's reaper, container entry point and environment assignments intact.
    for arg in &game[..pos] {
        if let Some((key, value)) = arg.to_str().and_then(|s| s.split_once('=')) {
            if matches!(key, "WINEPREFIX" | "STEAM_COMPAT_DATA_PATH" | "PROTONPATH") {
                env.insert(key.into(), value.into());
            }
        }
    }
    let lookup = |key: &str| env_path(&env, key).or_else(|| env_path(inherited, key));
    let compat = lookup("STEAM_COMPAT_DATA_PATH");
    let wine = lookup("WINEPREFIX");
    let proton = basename(&game[pos]) == "proton";
    let umu = basename(&game[pos]).starts_with("umu-run");
    let mut cmd = game[..end].to_vec();
    if umu {
        let path = lookup("PROTONPATH").context(
            "umu-run requires PROTONPATH pointing to an existing local Proton installation",
        )?;
        ensure!(
            path.join("proton").is_file(),
            "Set PROTONPATH to a local Proton directory"
        );
        env.insert("UMU_RUNTIME_UPDATE".into(), "0".into());
    }
    let prefix = if proton {
        let data = compat
            .or_else(|| {
                wine.as_ref()
                    .filter(|p| p.ends_with("pfx"))
                    .and_then(|p| p.parent())
                    .map(Path::to_owned)
            })
            .context("Proton requires STEAM_COMPAT_DATA_PATH or a WINEPREFIX ending in /pfx")?;
        ensure!(
            data.is_absolute(),
            "STEAM_COMPAT_DATA_PATH must be absolute"
        );
        env.insert(
            "STEAM_COMPAT_DATA_PATH".into(),
            data.clone().into_os_string(),
        );
        cmd[pos + 1] = "run".into();
        for arg in &mut cmd[..pos] {
            if arg == "--verb=waitforexitandrun" {
                *arg = "--verb=run".into()
            }
        }
        data.join("pfx")
    } else {
        wine.or_else(|| compat.map(|p| p.join("pfx")))
            .or_else(|| {
                (!umu)
                    .then(|| dirs::home_dir().map(|p| p.join(".wine")))
                    .flatten()
            })
            .context("Missing WINEPREFIX")?
    };
    ensure!(prefix.is_absolute(), "WINEPREFIX must be absolute");
    env.insert("WINEPREFIX".into(), prefix.clone().into_os_string());
    // A relative runner must still resolve when the loader changes its working directory.
    let binary = Path::new(&cmd[pos]);
    if binary.is_relative() && binary.components().count() > 1 {
        cmd[pos] = env::current_dir()?.join(binary).into_os_string();
    }
    cmd.extend([loader.as_os_str().into(), meta.id.into()]);
    let mode = match settings.mode {
        Mode::Auto => meta.default_mode,
        mode => mode,
    };
    let loader_env = Env::from([
        (
            "LOADER_MODE".into(),
            if mode == Mode::Inject {
                "inject"
            } else {
                "hook"
            }
            .into(),
        ),
        ("PROTONFIXES_DISABLE".into(), "1".into()),
        ("PROTON_USE_XALIA".into(), "0".into()),
    ]);
    game.extend(settings.extra_args.iter().map(OsString::from));
    if settings.dx11 {
        for flag in meta.dx11_args {
            let key = flag.split('=').next().unwrap();
            if !game[end..].iter().any(|arg| {
                arg.to_string_lossy()
                    .split('=')
                    .next()
                    .unwrap()
                    .eq_ignore_ascii_case(key)
            }) {
                game.push(flag.into())
            }
        }
    }
    Ok(Plan {
        game,
        loader: cmd,
        env,
        loader_env,
        prefix,
        game_dir: None,
    })
}
pub fn wrap_command(id: &str) -> Result<String> {
    importers::get(id)?;
    let exe = env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .unwrap_or(env::current_exe()?);
    let text = exe
        .to_str()
        .context("Wrapper path is not UTF-8")?
        .replace('\'', "'\"'\"'");
    Ok(format!("'{text}' --wrap {id} -- %command%"))
}
pub fn run(mut args: Vec<OsString>) -> Result<i32> {
    let flag = args.remove(0);
    match flag.to_str() {
        Some("--help" | "-h") => println!("{HELP}"),
        Some("--version" | "-V") => println!("xxmi-linux {}", env!("CARGO_PKG_VERSION")),
        Some("--list-launchers") => {
            println!("{}", serde_json::to_string_pretty(&launchers::scan()?)?)
        }
        Some("--wrap") => {
            let id = args
                .first()
                .and_then(|s| s.to_str())
                .context("Missing importer ID")?;
            let meta = importers::get(id)?;
            let paths = Paths::new()?;
            let mut settings = paths.load()?.settings[id].clone();
            let mut index = 1;
            loop {
                match args.get(index).and_then(|a| a.to_str()) {
                    Some("--") => break,
                    Some("--no-dx11") => settings.dx11 = false,
                    Some("--mode") => {
                        index += 1;
                        settings.mode = match args.get(index).and_then(|a| a.to_str()) {
                            Some("auto") => Mode::Auto,
                            Some("hook") => Mode::Hook,
                            Some("inject") => Mode::Inject,
                            _ => bail!("Expected --mode auto|hook|inject"),
                        }
                    }
                    _ => bail!("Expected -- before the wrapped command. See --help"),
                }
                index += 1;
            }
            let plan = plan(
                meta,
                &settings,
                args.split_off(index + 1),
                &paths.data.join("bin/3dmloader.exe"),
                &env::vars_os().collect(),
            )?;
            return injector::execute(&paths, meta, &settings, plan, None);
        }
        _ => bail!("Unknown option. See --help"),
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(s: &str) -> Vec<OsString> {
        s.split_whitespace().map(OsString::from).collect()
    }
    fn steam(s: &Settings) -> Plan {
        plan(importers::get("wwmi").unwrap(),s,args("reaper -- pressure-vessel --verb=waitforexitandrun -- /opt/proton waitforexitandrun game.exe -DX11"),Path::new("/bin/3dmloader.exe"),&Env::from([("STEAM_COMPAT_DATA_PATH".into(),"/data/5".into())])).unwrap()
    }
    #[test]
    fn steam_preserves_container_and_game_verb() {
        let p = steam(&Settings::default());
        assert_eq!(
            p.loader,
            args("reaper -- pressure-vessel --verb=run -- /opt/proton run /bin/3dmloader.exe wwmi")
        );
        assert_eq!(p.game,args("reaper -- pressure-vessel --verb=waitforexitandrun -- /opt/proton waitforexitandrun game.exe -DX11 -krqlv=hd"));
        assert_eq!(p.prefix, Path::new("/data/5/pfx"));
        assert_eq!(p.loader_env[OsStr::new("LOADER_MODE")], "inject");
        assert_eq!(p.loader_env[OsStr::new("PROTONFIXES_DISABLE")], "1");
        assert_eq!(p.loader_env[OsStr::new("PROTON_USE_XALIA")], "0");
    }
    #[test]
    fn mode_and_dx_override() {
        let p = steam(&Settings {
            mode: Mode::Hook,
            dx11: false,
            ..Default::default()
        });
        assert_eq!(p.loader_env[OsStr::new("LOADER_MODE")], "hook");
        assert_eq!(p.game.last().unwrap(), "-DX11");
    }
    #[test]
    fn wine_and_explicit_prefix() {
        let p = plan(
            importers::get("zzmi").unwrap(),
            &Settings::default(),
            args("env WINEPREFIX=/game wine64 Game.exe"),
            Path::new("/loader"),
            &Env::new(),
        )
        .unwrap();
        assert_eq!(p.prefix, Path::new("/game"));
        assert_eq!(p.game.last().unwrap(), "-use-d3d11");
        assert_eq!(p.loader, args("env WINEPREFIX=/game wine64 /loader zzmi"));
    }
}
