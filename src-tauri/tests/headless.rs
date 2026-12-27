use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

fn cli(root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xxmi-linux"));
    cmd.env_clear()
        .env("HOME", root)
        .env("PATH", "/usr/bin:/bin")
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CONFIG_HOME", root.join("config"));
    cmd
}

#[test]
fn no_display_needed() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    for flag in ["--help", "--version", "--list-launchers"] {
        let out = cli(root).arg(flag).output().unwrap();
        assert!(out.status.success(), "{:?}", out.stderr);
        if flag == "--list-launchers" {
            let scan: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(scan, serde_json::json!({"installs":[],"launchers":[]}));
        }
    }
    assert!(!root.join("data/xxmi-linux").exists());
}
#[test]
fn wrapped_process_gets_original_args_and_loader_is_reaped() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let data = root.join("data/xxmi-linux");
    let dir = data.join("importers/wwmi");
    let prefix = root.join("prefix with spaces");
    for d in [&dir, &data.join("bin"), &prefix] {
        fs::create_dir_all(d).unwrap()
    }
    for file in ["3dmloader.exe", "d3d11.dll", "d3dcompiler_47.dll"] {
        fs::write(data.join("bin").join(file), b"fixture").unwrap()
    }
    fs::write(dir.join("d3dx.ini"), "[Loader]\nloader = old\n").unwrap();
    let runner = root.join("wine64");
    fs::write(
        &runner,
        r#"#!/bin/sh
case "$1" in
  *3dmloader.exe)
    env > "$HOME/loader-env"
    echo "loader stdout"
    echo "loader stderr" >&2
    printf '%s\n' "$PWD" "$WINEPREFIX" "$LOADER_MODE" "$2" > "$HOME/loader"
    echo $$ > "$HOME/pid"
    exec sleep 30 ;;
  *)
    env > "$HOME/game-env"
    printf '%s\n' "$WINEPREFIX" "$@" > "$HOME/game"
    for i in $(seq 1 100); do [ -f "$HOME/pid" ] && exit 37; sleep 0.01; done
    exit 99 ;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&runner, fs::Permissions::from_mode(0o755)).unwrap();
    let injected = [
        "APPIMAGE",
        "APPDIR",
        "OWD",
        "GTK_DATA_PREFIX",
        "GTK_THEME",
        "GSETTINGS_SCHEMA_DIR",
        "GI_TYPELIB_PATH",
        "GIO_MODULE_DIR",
        "GTK_EXE_PREFIX",
        "GTK_PATH",
        "GTK_IM_MODULE_FILE",
        "GDK_PIXBUF_MODULE_FILE",
    ];
    let result = cli(root)
        .envs(injected.map(|key| (key, "/tmp/AppDir")))
        .env(
            "XDG_DATA_DIRS",
            "/tmp/AppDir/usr/share:/usr/share:/tmp/AppDir-other",
        )
        .env(
            "LD_LIBRARY_PATH",
            "/keep:/tmp/AppDir/lib:/tmp/AppDir:/other",
        )
        .env("WINEPREFIX", &prefix)
        .args(["--wrap", "wwmi", "--mode", "hook", "--"])
        .arg(runner)
        .args(["My Game.exe", "-dx11"])
        .status()
        .unwrap();
    assert_eq!(result.code(), Some(37));
    for file in ["game-env", "loader-env"] {
        let vars = fs::read_to_string(root.join(file)).unwrap();
        for key in injected {
            assert!(
                !vars
                    .lines()
                    .any(|line| line.starts_with(&format!("{key}="))),
                "{vars}"
            );
        }
        assert!(vars
            .lines()
            .any(|line| line == "XDG_DATA_DIRS=/usr/share:/tmp/AppDir-other"));
        assert!(vars
            .lines()
            .any(|line| line == "LD_LIBRARY_PATH=/keep:/other"));
    }
    let log = fs::read_to_string(data.join("xxmi.log")).unwrap();
    assert!(log.contains("loader stdout") && log.contains("loader stderr"));
    let loader = fs::read_to_string(root.join("loader")).unwrap();
    assert_eq!(
        loader,
        format!(
            "{}\n{}\nhook\nwwmi\n",
            dir.parent().unwrap().display(),
            prefix.display()
        )
    );
    assert_eq!(
        fs::read_to_string(root.join("game")).unwrap(),
        format!("{}\nMy Game.exe\n-dx11\n-krqlv=hd\n", prefix.display())
    );
    assert!(fs::read_to_string(dir.join("d3dx.ini"))
        .unwrap()
        .contains("loader = 3dmloader.exe"));
    assert!(dir.join("d3dcompiler_47.dll").exists());
    let pid = fs::read_to_string(root.join("pid")).unwrap();
    assert!(!Path::new("/proc").join(pid.trim()).exists());
}

#[test]
fn wrapper_resolves_data_root_and_links_mods_before_starting_loader() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let config = root.join("config/xxmi-linux");
    let data = root.join("saved data");
    let env = root.join("environment data");
    let mods = root.join("EFMI/Skins");
    fs::create_dir_all(&config).unwrap();
    fs::create_dir_all(&mods).unwrap();
    fs::write(mods.join("example.ini"), "loaded").unwrap();
    fs::write(
        config.join("config.json"),
        serde_json::json!({"dataDir": data, "settings": {"efmi": {"modsDir": mods}}}).to_string(),
    )
    .unwrap();
    let runner = root.join("wine64");
    fs::write(
        &runner,
        r#"#!/bin/sh
case "$1" in
  *3dmloader.exe)
    cat "$2/Mods/example.ini" > "$HOME/result" ;;
  *)
    for i in $(seq 1 100); do grep -qs loaded "$HOME/result" && exit 0; sleep 0.01; done
    exit 1 ;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&runner, fs::Permissions::from_mode(0o755)).unwrap();
    for (path, override_dir) in [(&data, Path::new("relative")), (&env, env.as_path())] {
        let importer = path.join("importers/efmi");
        fs::create_dir_all(&importer).unwrap();
        fs::create_dir_all(path.join("bin")).unwrap();
        fs::write(path.join("bin/3dmloader.exe"), b"fixture").unwrap();
        fs::write(importer.join("d3dx.ini"), "[Loader]\n").unwrap();
        fs::write(importer.join("d3d11.dll"), b"fixture").unwrap();
        let status = cli(root)
            .env("WINEPREFIX", root)
            .env("XXMI_DATA_DIR", override_dir)
            .args(["--wrap", "efmi", "--"])
            .arg(&runner)
            .arg("game.exe")
            .status()
            .unwrap();
        assert!(status.success());
        assert_eq!(fs::read_link(importer.join("Mods")).unwrap(), mods);
        assert!(path.join("xxmi.log").is_file());
        fs::remove_file(root.join("result")).unwrap();
    }
}

#[test]
fn cross_launcher_scan_includes_unmatched_games() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let write = |path: &str, contents: &str| {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, contents).unwrap();
    };
    write("data/lutris/pga.db", "");
    let conn = rusqlite::Connection::open(root.join("data/lutris/pga.db")).unwrap();
    conn.execute_batch(
        "CREATE TABLE games(id INTEGER,name TEXT,slug TEXT,runner TEXT,configpath TEXT);
        INSERT INTO games VALUES(4,'Railway','railway','wine','rail-4');",
    )
    .unwrap();
    drop(conn);
    write(
        "config/lutris/games/rail-4.yml",
        "game:\n  prefix: /win\n  exe: /win/StarRail.exe",
    );
    write(".var/app/com.heroicgameslauncher.hgl/config/heroic/legendaryConfig/legendary/installed.json",r#"{"alpha":{"title":"Unmatched","install_path":"/demo","executable":"game.exe"}}"#);
    write(
        ".var/app/com.heroicgameslauncher.hgl/config/heroic/GamesConfig/alpha.json",
        r#"{"alpha":{"winePrefix":"/hero","wineVersion":{"bin":"wine64"}}}"#,
    );
    write(
        "config/faugus-launcher/games.json",
        r#"[{"title":"Sample","path":"/games/Endfield.exe","prefix":"/prefix","runner":"wine"}]"#,
    );
    write(
        ".var/app/moe.launcher.an-anime-game-launcher/data/anime-game-launcher/config.json",
        r#"{"game":{"path":{"global":"/Genshin"},"wine":{"prefix":"/pfx"}}}"#,
    );
    let output = cli(root).arg("--list-launchers").output().unwrap();
    assert!(output.status.success());
    let scan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let games = scan["installs"].as_array().unwrap();
    assert_eq!(games.len(), 4);
    let game = |kind: &str| games.iter().find(|i| i["launcher"] == kind).unwrap();
    assert_eq!(game("lutris")["uri"], "lutris:rungameid/4");
    assert_eq!(game("lutris")["importerId"], "srmi");
    assert_eq!(game("heroic")["exe"], "/demo/game.exe");
    assert_eq!(game("heroic")["prefix"], "/hero");
    assert_eq!(game("heroic")["runner"], "wine64");
    assert!(game("heroic")["importerId"].is_null());
    assert_eq!(game("heroic")["flatpak"], true);
    assert_eq!(game("faugus")["importerId"], "efmi");
    assert_eq!(game("aagl")["gamePath"], "/Genshin");
}

fn script(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/sh\nset -eu\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn steam_uses_a_single_runtime_with_shared_mounts_and_loader_log() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let data = root.join("XXMI's $data");
    let importer = data.join("importers/efmi");
    let config = root.join("config/xxmi-linux");
    let mods = root.join("Mods/EFMI Skins");
    let compat = root.join("compatdata/4732690");
    let proton = root.join("Proton-GE Latest/proton");
    let runtime = root.join("SteamLinuxRuntime_4/_v2-entry-point");
    for dir in [
        &config,
        &importer,
        &mods,
        &data.join("bin"),
        &compat.join("pfx"),
        proton.parent().unwrap(),
        runtime.parent().unwrap(),
    ] {
        fs::create_dir_all(dir).unwrap();
    }
    let link = root.join("skins");
    std::os::unix::fs::symlink(&mods, &link).unwrap();
    fs::write(
        config.join("config.json"),
        serde_json::json!({
            "dataDir": data,
            "settings": {"efmi": {"modsDir": link}}
        })
        .to_string(),
    )
    .unwrap();
    fs::write(importer.join("d3dx.ini"), "[Loader]\n").unwrap();
    fs::write(importer.join("d3d11.dll"), b"fixture").unwrap();
    fs::write(data.join("bin/3dmloader.exe"), b"fixture").unwrap();
    fs::write(data.join("xxmi.log"), "previous launch\n").unwrap();
    script(
        &root.join("steam-launch-wrapper"),
        r#"
echo wrapper >> "$HOME/outer"
[ "$1" = -- ]
shift
exec "$@"
"#,
    );
    script(
        &root.join("reaper"),
        r#"
echo reaper >> "$HOME/outer"
[ "$1 $2 $3" = "SteamLaunch AppId=4732690 --" ]
shift 3
exec "$@"
"#,
    );
    script(
        &runtime,
        r#"
echo runtime >> "$HOME/outer"
[ "$1 $2 $3 $4" = "--verb=waitforexitandrun -- /bin/sh -c" ]
! printenv WINEPREFIX
[ "$STEAM_COMPAT_DATA_PATH" = "$HOME/compatdata/4732690" ]
printf '%s\n' "$STEAM_COMPAT_MOUNTS" "$PRESSURE_VESSEL_FILESYSTEMS_RW" > "$HOME/mounts"
export RUNTIME_PID=$$
shift 2
exec "$@"
"#,
    );
    script(
        &proton,
        r#"
[ "$1" = run ]
case "$2" in
  *3dmloader.exe)
    printf '%s\n' "$RUNTIME_PID" "$PWD" "$@" "$LOADER_MODE" "$PROTONFIXES_DISABLE" "$PROTON_USE_XALIA" > "$HOME/loader"
    echo "Loaded d3d11.dll"
    echo "3DMigoto ready!" >&2
    echo $$ > "$HOME/pid"
    # Simulate a separate Wine child that ignores graceful termination.
    (trap '' TERM; exec sleep 30) &
    echo $! > "$HOME/loader-child"
    exec sleep 30 ;;
  *)
    [ -s "$HOME/pid" ]
    env | grep -E '^(LOADER_MODE|PROTONFIXES_DISABLE|PROTON_USE_XALIA)=' && exit 97
    printf '%s\n' "$RUNTIME_PID" "$PWD" "$@" > "$HOME/game"
    echo "private game output"
    exit 37 ;;
esac
"#,
    );
    let output = cli(root)
        .current_dir(root)
        .env("STEAM_COMPAT_DATA_PATH", &compat)
        .env("STEAM_COMPAT_MOUNTS", "/old:/other")
        .env("PRESSURE_VESSEL_FILESYSTEMS_RW", "/keep")
        .args(["--wrap", "efmi", "--"])
        .arg(root.join("steam-launch-wrapper"))
        .arg("--")
        .arg(root.join("reaper"))
        .args(["SteamLaunch", "AppId=4732690", "--"])
        .arg(runtime)
        .args(["--verb=waitforexitandrun", "--"])
        .arg(proton)
        .args([
            "waitforexitandrun",
            "Arknights Endfield/Endfield.exe",
            "$(touch leaked)",
            "--token=secret",
        ])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(37),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"private game output\n");
    assert!(!root.join("leaked").exists());
    let read = |name: &str| fs::read_to_string(root.join(name)).unwrap();
    assert_eq!(read("outer"), "wrapper\nreaper\nruntime\n");
    let mounts = read("mounts");
    let mut lines = mounts.lines();
    for inherited in ["/old:/other", "/keep"] {
        let value = lines.next().unwrap();
        assert!(value.starts_with(&format!("{inherited}:")));
        let entries: Vec<_> = std::env::split_paths(value).collect();
        for path in [&data, &importer, &mods] {
            assert!(entries.contains(path), "missing {path:?} in {entries:?}");
        }
    }
    let loader = read("loader");
    let runtime_pid = loader.lines().next().unwrap();
    let win_data = data.to_str().unwrap().replace('/', "\\");
    assert_eq!(loader, format!("{runtime_pid}\n{}/importers\nrun\nZ:{win_data}\\bin\\3dmloader.exe\nefmi\ninject\n1\n0\n", data.display()));
    assert_eq!(read("game"), format!("{runtime_pid}\n{}\nrun\nArknights Endfield/Endfield.exe\n$(touch leaked)\n--token=secret\n-force-d3d11\n", root.display()));
    assert!(!Path::new("/proc").join(read("pid").trim()).exists());
    let child = Path::new("/proc")
        .join(read("loader-child").trim())
        .join("cmdline");
    // An orphan can remain a zombie until the system reaper collects it.
    for _ in 0..50 {
        if fs::read(&child).unwrap_or_default().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(fs::read(child).unwrap_or_default().is_empty());
    let log = fs::read_to_string(data.join("xxmi.log")).unwrap();
    for text in [
        "previous launch",
        "Steam shared container",
        "Loaded d3d11.dll",
        "3DMigoto ready!",
        "exited with status 37",
    ] {
        assert!(log.contains(text), "{log}");
    }
    assert!(!log.contains("private game output") && !log.contains("secret"));
}
