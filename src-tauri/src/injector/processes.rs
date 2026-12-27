use crate::{
    config::{Config, Paths},
    importers::{self, Importer, IMPORTERS},
};
use anyhow::{ensure, Context, Result};
use rustix::{
    io::Errno,
    process::{
        geteuid, getpid, kill_process_group, pidfd_open, pidfd_send_signal, Pid, PidfdFlags, Signal,
    },
};
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::MetadataExt,
    path::Path,
    process::{Child, ExitStatus},
    sync::Mutex,
    thread,
    time::Duration,
};

// Only desktop direct launches get an entry. The Steam client is shared.
static DIRECT: Mutex<BTreeMap<String, Pid>> = Mutex::new(BTreeMap::new());

pub(super) fn run_direct(id: &str, spawn: impl FnOnce() -> Result<Child>) -> Result<ExitStatus> {
    let mut child = {
        let mut groups = DIRECT.lock().unwrap();
        ensure!(!groups.contains_key(id), "{id} is already running");
        let child = spawn()?;
        groups.insert(id.to_owned(), Pid::from_child(&child));
        child
    };
    let result = child.wait();
    DIRECT.lock().unwrap().remove(id);
    Ok(result?)
}

fn basename(arg: &str) -> &str {
    arg.trim_matches('"')
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
}

struct Process {
    pid: Pid,
    exe: String,
    loader_id: Option<String>,
}

impl Process {
    // Only inspect the executable position. Steam, shell scripts, xxmi-linux
    // --wrap and file managers can all have game paths in unrelated arguments.
    fn parse(pid: Pid, cmdline: &str, comm: &str) -> Option<Self> {
        let mut args = cmdline.split_terminator('\0');
        let mut exe = basename(args.next()?);
        if comm == "xxmi-linux" || exe == "xxmi-linux" {
            return None;
        }
        if exe.starts_with("python") && args.clone().next().map(basename) == Some("proton") {
            exe = basename(args.next()?);
        }
        if exe == "proton"
            && matches!(
                args.clone().next(),
                Some("run" | "waitforexitandrun" | "runinprefix")
            )
        {
            args.next();
            exe = basename(args.next()?);
        } else if matches!(
            exe,
            "wine"
                | "wine64"
                | "wine-staging"
                | "wine64-staging"
                | "wine-preloader"
                | "wine64-preloader"
                | "umu-run"
                | "umu-run.sh"
        ) {
            exe = basename(args.next()?);
        }
        let mut exe = exe.to_ascii_lowercase();
        if !exe.ends_with(".exe") {
            exe = comm.to_ascii_lowercase();
            if !exe.ends_with(".exe") {
                return None;
            }
        }
        let loader_id = if exe == "3dmloader.exe" {
            Some(args.next()?.to_ascii_lowercase())
        } else {
            None
        };
        Some(Self {
            pid,
            exe,
            loader_id,
        })
    }

    fn read(pid: Pid) -> Option<Self> {
        let dir = Path::new("/proc").join(pid.as_raw_pid().to_string());
        let cmd = fs::read(dir.join("cmdline")).ok()?;
        if cmd.is_empty() {
            return None;
        }
        let comm = fs::read_to_string(dir.join("comm")).ok()?;
        Self::parse(pid, &String::from_utf8_lossy(&cmd), comm.trim_end())
    }

    fn is_game(&self, meta: &Importer, custom: Option<&Path>) -> bool {
        self.loader_id.is_none()
            && (self.exe.eq_ignore_ascii_case(meta.target)
                || custom
                    .and_then(Path::to_str)
                    .is_some_and(|path| self.exe.eq_ignore_ascii_case(basename(path))))
    }
}

struct Snapshot(Vec<Process>);
impl Snapshot {
    fn scan() -> Result<Self> {
        let uid = geteuid().as_raw();
        let own_pid = getpid();
        let processes = fs::read_dir("/proc")?
            .flatten()
            .filter_map(|entry| {
                let pid = Pid::from_raw(entry.file_name().to_str()?.parse().ok()?)?;
                if pid == own_pid || pid.is_init() || entry.metadata().ok()?.uid() != uid {
                    return None;
                }
                Process::read(pid)
            })
            .collect();
        Ok(Self(processes))
    }

    fn is_importer_running(&self, meta: &Importer, custom: Option<&Path>) -> bool {
        DIRECT.lock().unwrap().contains_key(meta.id)
            || self.0.iter().any(|process| process.is_game(meta, custom))
    }
}

fn custom_exe<'a>(config: &'a Config, id: &str) -> Option<&'a Path> {
    config.settings[id]
        .exe
        .as_deref()
        .or_else(|| config.bindings.get(id)?.exe.as_deref())
}

pub fn running_importers(config: &Config) -> Result<Vec<String>> {
    let snapshot = Snapshot::scan()?;
    Ok(IMPORTERS
        .iter()
        .filter(|meta| snapshot.is_importer_running(meta, custom_exe(config, meta.id)))
        .map(|meta| meta.id.to_owned())
        .collect())
}

pub fn stop(paths: &Paths, id: &str) -> Result<()> {
    let meta = importers::get(id)?;
    let config = paths.load()?;
    let custom = custom_exe(&config, id);
    stop_snapshot(paths, meta, custom, Snapshot::scan()?)
}

fn stop_snapshot(
    paths: &Paths,
    meta: &Importer,
    custom: Option<&Path>,
    snapshot: Snapshot,
) -> Result<()> {
    let id = meta.id;
    let matches = |p: &Process| p.is_game(meta, custom) || p.loader_id.as_deref() == Some(id);
    let mut targets = Vec::new();
    for process in snapshot.0.iter().filter(|p| matches(p)) {
        // Pin the PID before rechecking its identity. A new process taking its
        // number during the grace period must never receive SIGKILL.
        let fd = match pidfd_open(process.pid, PidfdFlags::empty()) {
            Err(Errno::SRCH) => continue,
            result => result.context("Cannot open game process")?,
        };
        if Process::read(process.pid).as_ref().is_some_and(matches) {
            targets.push(fd);
        }
    }
    let group = DIRECT.lock().unwrap().get(id).copied();
    paths.log(&format!(
        "Stopping {id} (direct group: {group:?}, matched processes: {})",
        targets.len()
    ));
    if group.is_none() && targets.is_empty() {
        return Ok(());
    }
    for signal in [Signal::TERM, Signal::KILL] {
        if signal == Signal::KILL {
            thread::sleep(Duration::from_millis(300));
        }
        if let Some(group) = group {
            ignore_exited(kill_process_group(group, signal))?;
        }
        for fd in &targets {
            ignore_exited(pidfd_send_signal(fd, signal))?;
        }
    }
    Ok(())
}

fn ignore_exited(result: rustix::io::Result<()>) -> Result<()> {
    match result {
        Ok(()) | Err(Errno::SRCH) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        os::unix::process::{CommandExt, ExitStatusExt},
        process::{Command, Stdio},
        sync::mpsc,
    };

    #[test]
    fn matches_game_executables_in_linux_and_wine_argv() {
        for meta in IMPORTERS {
            for command in [
                format!("Z:\\My Games\\{}\0-arg\0", meta.target.to_uppercase()),
                format!("/opt/wine64\0/games/{}\0", meta.target),
                format!("/usr/bin/python3\0/opt/proton\0run\0{}\0", meta.target),
            ] {
                let process = Process::parse(getpid(), &command, "wine64").unwrap();
                assert!(process.is_game(meta, None));
            }
        }
        let meta = importers::get("efmi").unwrap();
        let custom = Path::new("/games/My Game.exe");
        let process = Process::parse(getpid(), "wine\0C:\\MY GAME.EXE\0", "wine").unwrap();
        assert!(process.is_game(meta, Some(custom)));
        assert!(!process.is_game(meta, None));
        assert!(Process::parse(getpid(), "runner\0", "Endfield.exe")
            .unwrap()
            .is_game(meta, None));
        for command in [
            "xxmi-linux\0--wrap\0efmi\0--\0wine\0Endfield.exe\0",
            "sh\0-c\0run\0Endfield.exe\0",
            "editor\0/games/Endfield.exe\0",
            "NotEndfield.exe\0",
            "Endfield.exe.old\0",
            "3dmloader.exe\0efmi\0",
        ] {
            assert!(
                !Process::parse(getpid(), command, "other").is_some_and(|p| p.is_game(meta, None))
            );
        }
    }

    #[test]
    fn stop_only_signals_our_fixture_group_game_and_its_loader() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let paths = Paths {
            config: tmp.path().join("config.json"),
            data: tmp.path().to_owned(),
        };
        let meta = importers::get("efmi")?;
        // Block on a pipe instead of launching real games. Pass only the test
        // children to stop_snapshot, even if real games are running on the host.
        let fixture = |exe: &str, arg: &str| -> Result<Child> {
            fs::write(tmp.path().join(arg), "read line\n")?;
            Ok(Command::new("/bin/sh")
                .current_dir(tmp.path())
                .arg0(exe)
                .arg(arg)
                .stdin(Stdio::piped())
                .spawn()?)
        };
        let mut game = fixture("XXMI fixture.exe", "game")?;
        let mut loader = fixture("3dmloader.exe", "efmi")?;
        let mut other = fixture("3dmloader.exe", "wwmi")?;
        let read_ready = |child: &Child| {
            let pid = Pid::from_child(child);
            for _ in 0..40 {
                if let Some(p) = Process::read(pid) {
                    return p;
                }
                thread::sleep(Duration::from_millis(10));
            }
            Process::read(pid).expect("fixture process should be readable")
        };
        let snapshot = Snapshot(vec![
            read_ready(&game),
            read_ready(&loader),
            read_ready(&other),
        ]);
        let custom = Some(Path::new("/games/xxmi fixture.exe"));
        assert!(snapshot.is_importer_running(meta, custom));

        let (tx, rx) = mpsc::channel();
        let direct = thread::spawn(move || {
            run_direct(meta.id, || {
                let child = Command::new("sleep").arg("10").process_group(0).spawn()?;
                tx.send(())?;
                Ok(child)
            })
        });
        rx.recv_timeout(Duration::from_secs(2))?;
        assert!(Snapshot(vec![]).is_importer_running(meta, None));
        stop_snapshot(&paths, meta, custom, snapshot)?;
        assert!(!direct.join().unwrap()?.success());
        assert!(!Snapshot(vec![]).is_importer_running(meta, None));
        assert!(other.try_wait()?.is_none());
        other.kill()?;
        other.wait()?;
        assert!(game.wait()?.signal().is_some());
        assert!(loader.wait()?.signal().is_some());
        assert!(paths
            .logs()?
            .iter()
            .any(|line| line.contains("Stopping efmi")));
        Ok(())
    }
}
