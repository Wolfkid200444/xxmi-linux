use crate::{
    config::{Paths, Settings, WindowMode},
    importers::{self, Importer, Mode},
    injector, launchers,
};
use anyhow::{bail, ensure, Context, Result};
use std::{
    collections::BTreeMap,
    env,
    ffi::{OsStr, OsString},
    os::unix::ffi::{OsStrExt, OsStringExt},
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
    // None when the container starts both processes.
    pub loader: Option<Vec<OsString>>,
    pub summary: String,
    pub env: Env,
    pub loader_env: Env,
    pub prefix: PathBuf,
    pub game_dir: Option<PathBuf>,
    pub exe_dir: Option<PathBuf>,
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
// Keep arguments as positional parameters, including paths with shell metacharacters.
// The loader alone changes working directory and receives the Proton overrides.
const STEAM_SCRIPT: &str = r#"
xxmi_dir=$1
xxmi_log=$2
xxmi_mode=$3
xxmi_loader=$4
xxmi_id=$5
xxmi_post=$6
shift 6
# Give Proton and its Wine children a private process group when available.
loader_group=
if command -v setsid >/dev/null 2>&1; then loader_group=setsid; fi
(
    cd "$xxmi_dir" || exit 1
    export LOADER_MODE="$xxmi_mode" PROTONFIXES_DISABLE=1 PROTON_USE_XALIA=0
    exec $loader_group "$1" run "$xxmi_loader" "$xxmi_id"
) >>"$xxmi_log" 2>&1 &
loader_pid=$!
cleanup() {
    target=$loader_pid
    if [ -n "$loader_group" ]; then
        target=-$loader_pid
    elif command -v pkill >/dev/null 2>&1; then
        pkill -TERM -P "$loader_pid" 2>/dev/null || :
    fi
    if kill -TERM "$target" 2>/dev/null; then
        for i in 1 2 3 4 5; do
            kill -0 "$target" 2>/dev/null || break
            sleep 0.05
        done
        kill -KILL "$target" 2>/dev/null || :
    fi
    wait "$loader_pid" 2>/dev/null || :
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
sleep 0.5
if ! kill -0 "$loader_pid" 2>/dev/null; then
    wait "$loader_pid"
    printf '3dmloader exited before game startup with status %s\n' "$?" >>"$xxmi_log"
    # Proton can exit before its Wine children. Keep the group cleanup armed.
    [ -n "$loader_group" ] || trap - EXIT
fi
if [ -n "$xxmi_post" ]; then
    "$@" <&0 &
    game_pid=$!
    /bin/sh -c "$xxmi_post" || printf 'Post-load hook failed with status %s\n' "$?" >>"$xxmi_log"
    wait "$game_pid"
else
    "$@"
fi
exit "$?"
"#;

fn wine_path(path: &Path) -> OsString {
    let mut bytes = b"Z:".to_vec();
    bytes.extend(
        path.as_os_str()
            .as_bytes()
            .iter()
            .map(|&b| if b == b'/' { b'\\' } else { b }),
    );
    OsString::from_vec(bytes)
}

pub fn plan(
    meta: &Importer,
    settings: &Settings,
    mut game: Vec<OsString>,
    paths: &Paths,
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
    let exe_dir = game
        .get(end)
        .map(Path::new)
        .filter(|exe| exe.is_absolute())
        .and_then(Path::parent)
        .map(Path::to_owned);
    if settings.use_mangohud {
        env.insert("MANGOHUD".into(), "1".into());
    }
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
    let steam = proton
        && game[..pos].iter().any(|arg| {
            matches!(
                basename(arg),
                "_v2-entry-point"
                    | "pressure-vessel"
                    | "pressure-vessel-wrap"
                    | "steam-launch-wrapper"
                    | "reaper"
            )
        });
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
    let loader = wine_path(&paths.data.join("bin/3dmloader.exe"));
    // Resolve the runner before changing the loader's working directory.
    let binary = Path::new(&game[pos]);
    if binary.is_relative() && binary.components().count() > 1 {
        game[pos] = env::current_dir()?.join(binary).into_os_string();
    }
    let mode = match settings.mode {
        Mode::Auto => meta.default_mode,
        mode => mode,
    };
    let mode = if mode == Mode::Inject {
        "inject"
    } else {
        "hook"
    };
    let loader_env = Env::from([
        ("LOADER_MODE".into(), mode.into()),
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
    let window_args: &[&str] = match (settings.window_mode, meta.id) {
        (WindowMode::Default, _) => &[],
        (WindowMode::Borderless, "wwmi") => &["-windowed", "-borderless"],
        (WindowMode::Fullscreen, "wwmi") => &["-fullscreen"],
        (WindowMode::Windowed, "wwmi") => &["-windowed"],
        (WindowMode::Borderless, _) => &["-popupwindow"],
        (WindowMode::Fullscreen, _) => &["-screen-fullscreen", "1"],
        (WindowMode::Windowed, _) => &["-screen-fullscreen", "0"],
    };
    game.extend(window_args.iter().map(OsString::from));
    // Proton's waitforexitandrun waits for wineserver to shut down, which
    // would block on the loader. Leave the Steam runtime's --verb intact.
    if steam && game[pos + 1] == "waitforexitandrun" {
        game[pos + 1] = "run".into();
    }
    // Omit arbitrary environment assignments and game arguments (may contain tokens).
    let summary = format!(
        "{} runner={:?} loader={loader:?} importer={} mode={mode} dx11={}",
        if steam {
            "Steam shared container"
        } else {
            "Direct"
        },
        &game[pos..end],
        meta.id,
        settings.dx11
    );
    let loader = if steam {
        game.splice(
            pos..pos,
            [
                "/bin/sh".into(),
                "-c".into(),
                STEAM_SCRIPT.into(),
                "xxmi".into(),
                paths.data.join("importers").into_os_string(),
                paths.data.join("xxmi.log").into_os_string(),
                mode.into(),
                loader,
                meta.id.into(),
                settings.post_load.as_deref().unwrap_or_default().into(),
            ],
        );
        None
    } else {
        env.insert("WINEPREFIX".into(), prefix.clone().into_os_string());
        let mut cmd = game[..end].to_vec();
        if proton {
            cmd[pos + 1] = "run".into();
        }
        cmd.extend([loader, meta.id.into()]);
        Some(cmd)
    };
    Ok(Plan {
        game,
        summary,
        loader,
        env,
        loader_env,
        prefix,
        game_dir: None,
        exe_dir,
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
                &paths,
                &env::vars_os().collect(),
            );
            return plan
                .and_then(|p| injector::execute(&paths, meta, &settings, p, None))
                .inspect_err(|err| paths.log(&format!("Wrap {} failed: {err:#}", meta.id)));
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
    fn paths() -> Paths {
        Paths {
            config: "/tmp/config.json".into(),
            data: "/mnt/My Data".into(),
        }
    }

    fn proton_plan(command: &str, s: &Settings) -> Plan {
        plan(
            importers::get("wwmi").unwrap(),
            s,
            args(command),
            &paths(),
            &Env::from([("STEAM_COMPAT_DATA_PATH".into(), "/data/5".into())]),
        )
        .unwrap()
    }

    #[test]
    fn steam_uses_one_container_and_avoids_waiting_for_loader_wineserver() {
        let outer = "steam-launch-wrapper -- reaper SteamLaunch AppId=5 -- /runtime/_v2-entry-point --verb=waitforexitandrun --";
        let p = proton_plan(
            &format!("{outer} /opt/proton waitforexitandrun game.exe -DX11"),
            &Settings::default(),
        );
        assert!(p.loader.is_none());
        assert!(p.game.starts_with(&args(&format!("{outer} /bin/sh -c"))));
        assert!(p
            .game
            .ends_with(&args("/opt/proton run game.exe -DX11 -krqlv=hd")));
        assert_eq!(p.game.iter().filter(|a| basename(a) == "reaper").count(), 1);
        assert_eq!(p.prefix, Path::new("/data/5/pfx"));
        assert!(!p.env.contains_key(OsStr::new("WINEPREFIX")));
        assert!(p
            .game
            .contains(&OsString::from(r"Z:\mnt\My Data\bin\3dmloader.exe")));
    }

    #[test]
    fn steam_markers_and_overrides() {
        for marker in [
            "reaper",
            "steam-launch-wrapper",
            "pressure-vessel",
            "_v2-entry-point",
        ] {
            let p = proton_plan(
                &format!("/runtime/{marker} -- /opt/proton run game.exe"),
                &Settings {
                    mode: Mode::Hook,
                    dx11: false,
                    ..Default::default()
                },
            );
            assert!(p.loader.is_none());
            assert!(p.game.contains(&OsString::from("hook")));
            assert_eq!(p.game.last().unwrap(), "game.exe");
        }
    }

    #[test]
    fn standalone_proton_keeps_its_game_command() {
        let p = proton_plan(
            "proton waitforexitandrun game.exe reaper",
            &Settings::default(),
        );
        assert_eq!(
            p.game,
            args("proton waitforexitandrun game.exe reaper -dx11 -krqlv=hd")
        );
        assert_eq!(
            p.loader.unwrap(),
            ["proton", "run", r"Z:\mnt\My Data\bin\3dmloader.exe", "wwmi"]
        );
        assert_eq!(p.env[OsStr::new("WINEPREFIX")], "/data/5/pfx");
        assert_eq!(p.loader_env[OsStr::new("LOADER_MODE")], "inject");
        assert_eq!(p.loader_env[OsStr::new("PROTONFIXES_DISABLE")], "1");
        assert_eq!(p.loader_env[OsStr::new("PROTON_USE_XALIA")], "0");
    }

    #[test]
    fn wine_and_explicit_prefix() {
        let p = plan(
            importers::get("zzmi").unwrap(),
            &Settings::default(),
            args("env WINEPREFIX=/game wine64 Game.exe"),
            &paths(),
            &Env::new(),
        )
        .unwrap();
        assert_eq!(p.prefix, Path::new("/game"));
        assert_eq!(p.game.last().unwrap(), "-use-d3d11");
        assert_eq!(
            p.loader.unwrap(),
            [
                "env",
                "WINEPREFIX=/game",
                "wine64",
                r"Z:\mnt\My Data\bin\3dmloader.exe",
                "zzmi"
            ]
        );
    }

    #[test]
    fn umu_keeps_separate_loader() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("proton"), "").unwrap();
        let p = plan(
            importers::get("efmi").unwrap(),
            &Settings::default(),
            args("umu-run game.exe"),
            &paths(),
            &Env::from([
                ("WINEPREFIX".into(), "/prefix".into()),
                ("PROTONPATH".into(), tmp.path().into()),
            ]),
        )
        .unwrap();
        assert_eq!(p.game, args("umu-run game.exe -force-d3d11"));
        assert_eq!(
            p.loader.unwrap(),
            ["umu-run", r"Z:\mnt\My Data\bin\3dmloader.exe", "efmi"]
        );
        assert_eq!(p.env[OsStr::new("UMU_RUNTIME_UPDATE")], "0");
    }
}
