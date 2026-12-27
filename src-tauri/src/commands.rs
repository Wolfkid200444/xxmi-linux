use crate::{
    cli_wrap,
    config::{Config, Paths, Settings},
    d3dx_ini,
    importers::{self, Importer},
    injector,
    launchers::{self, Install, Scan},
    mods, packages,
};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::PathBuf};
use tauri::Emitter;
use tauri_plugin_opener::OpenerExt;

type Reply<T> = Result<T, String>;
fn call<T>(f: impl FnOnce(&Paths) -> Result<T>) -> Reply<T> {
    let paths = Paths::new().map_err(|e| e.to_string())?;
    f(&paths).map_err(|e| {
        paths.log(&format!("Error: {e:#}"));
        format!("{e:#}")
    })
}
async fn blocking<T: Send + 'static>(
    f: impl FnOnce(&Paths) -> Result<T> + Send + 'static,
) -> Reply<T> {
    tauri::async_runtime::spawn_blocking(move || call(f))
        .await
        .map_err(|e| e.to_string())?
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    data_dir: PathBuf,
    config_path: PathBuf,
    importers: &'static [Importer],
    #[serde(flatten)]
    config: Config,
    prefix_ready: BTreeMap<&'static str, bool>,
    installed: BTreeMap<&'static str, bool>,
}
#[tauri::command]
pub fn get_app_state() -> Reply<AppState> {
    call(|p| {
        let config = p.load()?;
        let prefix_ready = importers::IMPORTERS
            .iter()
            .map(|i| {
                let ready = config.bindings.get(i.id).is_some_and(|binding| {
                    let s = &config.settings[i.id];
                    let prefix = if binding.launcher == launchers::Kind::Steam && !s.direct_launch {
                        binding.prefix.as_ref()
                    } else {
                        s.prefix.as_ref().or(binding.prefix.as_ref())
                    };
                    prefix.is_some_and(|p| p.is_absolute() && p.is_dir() && fs::read_dir(p).is_ok())
                });
                (i.id, ready)
            })
            .collect();
        Ok(AppState {
            data_dir: p.data.clone(),
            config_path: p.config.clone(),
            importers: importers::IMPORTERS,
            config,
            prefix_ready,
            installed: importers::packages()
                .map(|(id, _)| (id, packages::installed(p, id)))
                .collect(),
        })
    })
}
#[tauri::command]
pub async fn scan_launchers() -> Reply<Scan> {
    blocking(|_| launchers::scan()).await
}
#[tauri::command]
pub fn bind_install(id: String, install: Install) -> Reply<()> {
    call(|p| {
        importers::get(&id)?;
        p.update(|c| {
            c.bindings.insert(id, install);
        })
    })
}
#[tauri::command]
pub fn unbind_install(id: String) -> Reply<()> {
    call(|p| {
        importers::get(&id)?;
        p.update(|c| {
            c.bindings.remove(&id);
        })
    })
}
#[tauri::command]
pub fn save_importer_settings(id: String, settings: Settings) -> Reply<()> {
    call(|p| {
        let dir = p.importer(&id)?;
        settings.validate()?;
        if dir.join("d3dx.ini").is_file() {
            d3dx_ini::apply(&dir, &settings)?
        }
        p.update(|c| {
            c.settings.insert(id, settings);
        })
    })
}
#[tauri::command]
pub async fn install_or_update_package(app: tauri::AppHandle, id: String) -> Reply<String> {
    blocking(move |p| {
        packages::install(p, &id, |event| {
            let _ = app.emit("package-progress", event);
        })
    })
    .await
}
#[tauri::command]
pub async fn check_updates() -> Reply<Vec<packages::Update>> {
    blocking(packages::check).await
}
#[tauri::command]
pub fn list_mods(id: String) -> Reply<mods::List> {
    call(|p| mods::list(&p.importer(&id)?.join("Mods")))
}
#[tauri::command]
pub fn toggle_mod(id: String, folder: String, enabled: bool) -> Reply<mods::List> {
    call(|p| mods::toggle(&p.importer(&id)?.join("Mods"), &folder, enabled))
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Folder {
    Mods,
    Importer,
    Data,
    Config,
    Bin,
}
#[tauri::command]
pub fn open_folder(app: tauri::AppHandle, folder: Folder, id: Option<String>) -> Reply<()> {
    call(|p| {
        let dir = match folder {
            Folder::Data => p.data.clone(),
            Folder::Config => p.config.parent().unwrap().into(),
            Folder::Bin => p.data.join("bin"),
            Folder::Importer | Folder::Mods => {
                let root = p.importer(id.as_deref().context("Importer ID required")?)?;
                if matches!(folder, Folder::Mods) {
                    root.join("Mods")
                } else {
                    root
                }
            }
        };
        fs::create_dir_all(&dir)?;
        if !dir.is_dir() {
            bail!("Not a directory")
        }
        app.opener()
            .open_path(dir.to_string_lossy(), None::<&str>)?;
        Ok(())
    })
}
#[tauri::command]
pub async fn launch_importer(app: tauri::AppHandle, id: String) -> Reply<i32> {
    blocking(move |p| injector::launch(p, &id, &app)).await
}
#[tauri::command]
pub fn get_wrap_command(id: String) -> Reply<String> {
    call(|_| cli_wrap::wrap_command(&id))
}
#[tauri::command]
pub fn get_logs() -> Reply<Vec<String>> {
    call(Paths::logs)
}

#[tauri::command]
pub fn launch_preview(id: String) -> Reply<String> {
    // Missing paths are normal during setup. Don't log every preflight miss.
    Paths::new()
        .and_then(|p| injector::preview(&p, &id))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_importer_item(app: tauri::AppHandle, id: String, folder: Option<String>) -> Reply<()> {
    call(|p| {
        let root = p.importer(&id)?;
        let path = match folder {
            Some(name) => {
                mods::validate(&name)?;
                let path = root.join("Mods").join(name);
                anyhow::ensure!(path.symlink_metadata()?.is_dir(), "Invalid mod directory");
                path
            }
            None => {
                let path = root.join("d3dx.ini");
                anyhow::ensure!(path.symlink_metadata()?.is_file(), "Invalid d3dx.ini");
                path
            }
        };
        app.opener()
            .open_path(path.to_string_lossy(), None::<&str>)?;
        Ok(())
    })
}

#[tauri::command]
pub fn clear_logs() -> Reply<()> {
    call(|p| match fs::remove_file(p.data.join("xxmi.log")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        result => Ok(result?),
    })
}

// Also see activity from separate --wrap processes launched by Steam.
pub fn watch_logs(app: tauri::AppHandle) -> Result<()> {
    let paths = Paths::new()?;
    let path = paths.data.join("xxmi.log");
    std::thread::spawn(move || {
        let mut previous = None;
        loop {
            let current = fs::metadata(&path)
                .ok()
                .map(|m| (m.len(), m.modified().ok()));
            if current != previous {
                if let Ok(lines) = paths.logs() {
                    let _ = app.emit("log-history", lines);
                    previous = current;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
    });
    Ok(())
}
