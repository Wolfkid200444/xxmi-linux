use crate::{
    cli_wrap,
    config::{OnLaunch, Paths, Settings},
    d3dx_ini,
    importers::{self, Importer},
    injector,
    launchers::{
        self,
        steam_options::{self, SteamLaunchStatus},
        Install, Scan,
    },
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
    hidden_importers: Vec<String>,
    check_updates_on_startup: bool,
    on_launch: OnLaunch,
    system_tools: injector::SystemTools,
    last_view: Option<String>,
    data_dir: PathBuf,
    default_data_dir: PathBuf,
    custom_data_dir: Option<PathBuf>,
    data_dir_from_env: bool,
    config_path: PathBuf,
    importers: &'static [Importer],
    settings: BTreeMap<String, Settings>,
    bindings: BTreeMap<String, Install>,
    versions: BTreeMap<String, String>,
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
            versions: p.versions(&config)?,
            hidden_importers: config.hidden_importers,
            check_updates_on_startup: config.check_updates_on_startup,
            on_launch: config.on_launch,
            system_tools: injector::system_tools(),
            last_view: config.last_view,
            data_dir: p.data.clone(),
            default_data_dir: Paths::default_data_dir()?,
            custom_data_dir: config.data_dir.filter(|p| p.is_absolute()),
            data_dir_from_env: Paths::env_data_dir().is_some(),
            config_path: p.config.clone(),
            importers: importers::IMPORTERS,
            settings: config.settings,
            bindings: config.bindings,
            prefix_ready,
            installed: importers::packages()
                .map(|(id, _)| (id, packages::installed(p, id)))
                .collect(),
        })
    })
}
#[tauri::command]
pub fn save_app_preferences(
    hidden_importers: Vec<String>,
    check_updates_on_startup: bool,
    on_launch: OnLaunch,
) -> Reply<AppState> {
    call(|p| {
        for id in &hidden_importers {
            importers::get(id)?;
        }
        p.update(|c| {
            c.hidden_importers = hidden_importers;
            c.check_updates_on_startup = check_updates_on_startup;
            c.on_launch = on_launch;
        })
    })?;
    get_app_state()
}
#[tauri::command]
pub async fn check_app_update() -> Reply<Option<packages::AppUpdate>> {
    blocking(|_| packages::check_app_update()).await
}
#[tauri::command]
pub async fn get_steam_launch_status(id: String) -> Reply<SteamLaunchStatus> {
    blocking(move |p| {
        importers::get(&id)?;
        let c = p.load()?;
        let install = c
            .bindings
            .get(&id)
            .context("Bind a Steam installation first")?;
        let app_id = steam_options::bound_app(install)?;
        Ok(steam_options::get_steam_launch_status(app_id, &id))
    })
    .await
}
#[tauri::command]
pub async fn apply_steam_launch_options(id: String) -> Reply<SteamLaunchStatus> {
    blocking(move |_| steam_options::apply_steam_launch_options(&id)).await
}
#[tauri::command]
pub async fn remove_steam_launch_options(id: String) -> Reply<SteamLaunchStatus> {
    blocking(move |_| steam_options::remove_steam_launch_options(&id)).await
}
#[tauri::command]
pub fn set_last_view(view: String) -> Reply<()> {
    call(|p| p.set_last_view(view))
}
#[tauri::command]
pub fn set_data_dir(path: Option<String>) -> Reply<AppState> {
    call(|p| p.set_data_dir(path.as_deref()))?;
    get_app_state()
}
#[tauri::command]
pub async fn scan_launchers() -> Reply<Scan> {
    blocking(|p| {
        let scan = launchers::scan()?;
        let _ = p.update(|c| {
            for binding in c.bindings.values_mut() {
                if let Some(found) = scan.installs.iter().find(|i| i.id == binding.id) {
                    if binding.runner.is_none() && found.runner.is_some() {
                        binding.runner = found.runner.clone();
                    }
                    if binding.prefix.is_none() && found.prefix.is_some() {
                        binding.prefix = found.prefix.clone();
                    }
                    if binding.exe.is_none() && found.exe.is_some() {
                        binding.exe = found.exe.clone();
                    }
                }
            }
        });
        Ok(scan)
    })
    .await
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
        mods::sync_mods_link(&dir, settings.mods_dir.as_deref())?;
        if dir.join("d3dx.ini").is_file() {
            d3dx_ini::apply(&dir, &id, &settings)?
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
fn mods_dir(p: &Paths, id: &str) -> Result<PathBuf> {
    let config = p.load()?;
    let settings = config.settings.get(id).context("Unknown importer")?;
    p.mods_dir(id, settings)
}
#[tauri::command]
pub fn list_mods(id: String) -> Reply<mods::List> {
    call(|p| mods::list(&mods_dir(p, &id)?))
}
#[tauri::command]
pub fn toggle_mod(id: String, folder: String, enabled: bool) -> Reply<mods::List> {
    call(|p| mods::toggle(&mods_dir(p, &id)?, &folder, enabled))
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
            Folder::Importer => p.importer(id.as_deref().context("Importer ID required")?)?,
            Folder::Mods => mods_dir(p, id.as_deref().context("Importer ID required")?)?,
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
pub async fn get_running_importers() -> Reply<Vec<String>> {
    blocking(|p| injector::running_importers(&p.load()?)).await
}
#[tauri::command]
pub async fn stop_importer(id: String) -> Reply<()> {
    blocking(move |p| injector::stop(p, &id)).await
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
        let path = match folder {
            Some(name) => {
                mods::validate(&name)?;
                let path = mods_dir(p, &id)?.join(name);
                anyhow::ensure!(path.symlink_metadata()?.is_dir(), "Invalid mod directory");
                path
            }
            None => {
                let path = p.importer(&id)?.join("d3dx.ini");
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
pub fn watch_logs(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut paths = None::<Paths>;
        let mut config_time = None;
        let mut previous = None;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(400));
            let modified = paths
                .as_ref()
                .and_then(|p| fs::metadata(&p.config).ok()?.modified().ok());
            if paths.is_none() || config_time != modified {
                if let Ok(next) = Paths::new() {
                    config_time = modified;
                    paths = Some(next);
                }
            }
            let Some(paths) = &paths else { continue };
            let path = paths.data.join("xxmi.log");
            let metadata = fs::metadata(&path)
                .ok()
                .map(|m| (m.len(), m.modified().ok()));
            let current = Some((path, metadata));
            if current != previous {
                if let Ok(lines) = paths.logs() {
                    let _ = app.emit("log-history", lines);
                    previous = current;
                }
            }
        }
    });
}
