use crate::{
    importers::{self, Mode},
    launchers::Install,
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum OnLaunch {
    #[default]
    Keep,
    Minimize,
    Close,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum WindowMode {
    #[default]
    Default,
    Borderless,
    Fullscreen,
    Windowed,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub mode: Mode,
    pub dx11: bool,
    pub hunting: u8,
    pub show_warnings: bool,
    pub mute_warnings: bool,
    pub enforce_rendering: bool,
    pub dump_shaders: bool,
    pub overwrite_ini: bool,
    pub init_delay: u32,
    pub configure_game: bool,
    pub unlock_fps: bool,
    pub window_mode: WindowMode,
    pub use_gamemode: bool,
    pub use_mangohud: bool,
    pub pre_launch: Option<String>,
    pub post_load: Option<String>,
    pub cache_shaders: bool,
    pub mods_dir: Option<PathBuf>,
    pub prefix: Option<PathBuf>,
    pub runner: Option<PathBuf>,
    pub exe: Option<PathBuf>,
    pub direct_launch: bool,
    pub extra_args: Vec<String>,
    pub env: BTreeMap<String, String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::Auto,
            dx11: true,
            hunting: 0,
            show_warnings: false,
            mute_warnings: true,
            enforce_rendering: true,
            dump_shaders: false,
            overwrite_ini: true,
            init_delay: 0,
            configure_game: true,
            unlock_fps: false,
            window_mode: WindowMode::Default,
            use_gamemode: false,
            use_mangohud: false,
            pre_launch: None,
            post_load: None,
            cache_shaders: true,
            mods_dir: None,
            prefix: None,
            runner: None,
            exe: None,
            direct_launch: false,
            extra_args: vec![],
            env: BTreeMap::new(),
        }
    }
}
impl Settings {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.init_delay <= 60_000,
            "Initialization delay must be at most 60000 ms"
        );
        ensure!(self.hunting <= 2, "Hunting must be 0, 1 or 2");
        if let Some(path) = &self.mods_dir {
            ensure!(
                path.is_absolute(),
                "Mods directory must be an absolute path"
            );
        }
        for (key, value) in &self.env {
            ensure!(
                !key.is_empty() && !key.contains(['=', '\0']) && !value.contains('\0'),
                "Invalid environment variable"
            )
        }
        Ok(())
    }
}
type Versions = BTreeMap<String, String>;
#[derive(Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub hidden_importers: Vec<String>,
    pub check_updates_on_startup: bool,
    pub on_launch: OnLaunch,
    pub last_view: Option<String>,
    pub data_dir: Option<PathBuf>,
    pub settings: BTreeMap<String, Settings>,
    pub bindings: BTreeMap<String, Install>,
    // Keep legacy package versions associated with the XDG data directory.
    versions: Versions,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    versions_by_dir: BTreeMap<PathBuf, Versions>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            hidden_importers: vec![],
            check_updates_on_startup: true,
            on_launch: OnLaunch::Keep,
            last_view: None,
            data_dir: None,
            settings: BTreeMap::new(),
            bindings: BTreeMap::new(),
            versions: BTreeMap::new(),
            versions_by_dir: BTreeMap::new(),
        }
    }
}

#[derive(Clone)]
pub struct Paths {
    pub config: PathBuf,
    pub data: PathBuf,
}
impl Paths {
    pub fn new() -> Result<Self> {
        Self::resolve(
            dirs::config_dir()
                .context("No config directory")?
                .join("xxmi-linux/config.json"),
            Self::default_data_dir()?,
            Self::env_data_dir(),
        )
    }
    pub fn default_data_dir() -> Result<PathBuf> {
        Ok(dirs::data_dir()
            .context("No data directory")?
            .join("xxmi-linux"))
    }
    pub fn env_data_dir() -> Option<PathBuf> {
        std::env::var_os("XXMI_DATA_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    }
    fn resolve(config: PathBuf, default: PathBuf, env: Option<PathBuf>) -> Result<Self> {
        let mut paths = Self {
            config,
            data: default,
        };
        if let Some(path) = env {
            paths.data = path;
        } else if let Some(path) = paths.load()?.data_dir.filter(|p| p.is_absolute()) {
            paths.data = path;
        }
        Ok(paths)
    }
    pub fn set_last_view(&self, view: String) -> Result<()> {
        if view != "home" {
            importers::get(&view)?;
        }
        self.update(|c| c.last_view = Some(view))
    }
    pub fn set_data_dir(&self, path: Option<&str>) -> Result<()> {
        let path = path
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(PathBuf::from);
        if let Some(p) = &path {
            ensure!(p.is_absolute(), "Data directory must be an absolute path");
            fs::create_dir_all(p)
                .with_context(|| format!("Cannot create data directory {}", p.display()))?;
            ensure!(p.is_dir(), "{} is not a directory", p.display());
        }
        self.update(|c| c.data_dir = path)
    }
    pub fn versions(&self, config: &Config) -> Result<Versions> {
        if self.data == Self::default_data_dir()? {
            Ok(config.versions.clone())
        } else {
            Ok(config
                .versions_by_dir
                .get(&self.data)
                .cloned()
                .unwrap_or_default())
        }
    }
    pub fn record_version(&self, id: &str, tag: &str) -> Result<()> {
        let default = Self::default_data_dir()?;
        self.update(|c| {
            let versions = if self.data == default {
                &mut c.versions
            } else {
                c.versions_by_dir.entry(self.data.clone()).or_default()
            };
            versions.insert(id.into(), tag.into());
        })
    }
    pub fn importer(&self, id: &str) -> Result<PathBuf> {
        Ok(self.data.join("importers").join(importers::get(id)?.id))
    }
    pub fn mods_dir(&self, id: &str, settings: &Settings) -> Result<PathBuf> {
        let dir = self.importer(id)?;
        Ok(settings
            .mods_dir
            .clone()
            .unwrap_or_else(|| dir.join("Mods")))
    }
    pub fn load(&self) -> Result<Config> {
        let mut c: Config = match fs::read(&self.config) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .with_context(|| format!("Invalid JSON in {}", self.config.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::default(),
            Err(e) => return Err(e.into()),
        };
        for i in importers::IMPORTERS {
            c.settings.entry(i.id.into()).or_default().validate()?;
        }
        Ok(c)
    }
    pub fn update(&self, f: impl FnOnce(&mut Config)) -> Result<()> {
        fs::create_dir_all(self.config.parent().unwrap())?;
        let lock = File::options()
            .create(true)
            .append(true)
            .open(self.config.with_extension("lock"))?;
        lock.lock()?;
        let mut c = self.load()?;
        f(&mut c);
        atomic_write(&self.config, &serde_json::to_vec_pretty(&c)?)
    }
    pub fn log(&self, msg: &str) {
        if fs::create_dir_all(&self.data).is_err() {
            return;
        }
        if let Ok(mut file) = File::options()
            .create(true)
            .append(true)
            .open(self.data.join("xxmi.log"))
        {
            let now = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            let _ = writeln!(file, "[{}.{:03}] {msg}", now / 1000, now % 1000);
        }
    }
    pub fn logs(&self) -> Result<Vec<String>> {
        let path = self.data.join("xxmi.log");
        if !path.exists() {
            return Ok(vec![]);
        }
        let mut f = File::open(path)?;
        f.seek(SeekFrom::Start(f.metadata()?.len().saturating_sub(65536)))?;
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes)?;
        Ok(String::from_utf8_lossy(&bytes)
            .lines()
            .map(str::to_owned)
            .collect())
    }
}
pub fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    let mut tmp =
        tempfile::NamedTempFile::new_in(path.parent().context("Missing parent directory")?)?;
    tmp.write_all(data)?;
    if let Ok(meta) = path.symlink_metadata() {
        ensure!(meta.is_file(), "Refusing to replace {}", path.display());
        tmp.as_file().set_permissions(meta.permissions())?;
    }
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_settings_get_defaults() -> Result<()> {
        let c: Config = serde_json::from_str(r#"{"settings":{"wwmi":{"hunting":2}}}"#)?;
        assert!(c.check_updates_on_startup && c.hidden_importers.is_empty());
        assert_eq!(c.on_launch, OnLaunch::Keep);
        let mut s = c.settings["wwmi"].clone();
        assert!(s.mute_warnings && s.enforce_rendering && s.overwrite_ini && s.configure_game);
        assert_eq!(s.window_mode, WindowMode::Default);
        assert_eq!(s.hunting, 2);
        s.init_delay = 60_001;
        assert!(s.validate().is_err());
        Ok(())
    }
    #[test]
    fn last_view_survives_other_updates_and_rejects_unknown_importers() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let paths = Paths {
            config: tmp.path().join("config.json"),
            data: tmp.path().to_owned(),
        };
        fs::write(&paths.config, b"{}")?;
        assert_eq!(paths.load()?.last_view, None);
        paths.set_last_view("efmi".into())?;
        paths.set_data_dir(None)?;
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&paths.config)?)?;
        assert_eq!(json["lastView"], "efmi");
        paths.set_last_view("home".into())?;
        assert!(paths.set_last_view("unknown".into()).is_err());
        assert_eq!(paths.load()?.last_view.as_deref(), Some("home"));
        Ok(())
    }
    #[test]
    fn data_directory_priority_and_reset() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let config = tmp.path().join("config/xxmi-linux/config.json");
        let default = tmp.path().join("data/xxmi-linux");
        let custom = tmp.path().join("custom data");
        let resolve = |env| Paths::resolve(config.clone(), default.clone(), env);
        let paths = resolve(None)?;
        assert_eq!(paths.data, default);
        paths.set_data_dir(Some(&format!("  {}  ", custom.display())))?;
        assert!(custom.is_dir());
        let paths = resolve(None)?;
        assert_eq!(paths.data, custom);
        assert_eq!(paths.config, config);
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&config)?)?;
        assert_eq!(json["dataDir"], custom.to_str().unwrap());
        assert!(json["settings"]["efmi"]["modsDir"].is_null());
        let env = tmp.path().join("env");
        assert_eq!(resolve(Some(env.clone()))?.data, env);
        assert!(paths.set_data_dir(Some("relative/path")).is_err());
        assert!(paths.set_data_dir(config.to_str()).is_err());
        assert_eq!(resolve(None)?.data, custom);
        paths.set_data_dir(None)?;
        assert_eq!(resolve(None)?.data, default);
        paths.update(|c| c.data_dir = Some("relative".into()))?;
        assert_eq!(resolve(None)?.data, default);
        paths.set_data_dir(Some(" "))?;
        assert_eq!(paths.load()?.data_dir, None);
        Ok(())
    }
    #[test]
    fn package_versions_follow_data_directory() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let config = tmp.path().join("config.json");
        let default = Paths::default_data_dir()?;
        let resolve = || Paths::resolve(config.clone(), default.clone(), None);
        let paths = resolve()?;
        paths.update(|c| {
            c.versions.insert("efmi".into(), "v1".into());
        })?;
        paths.set_data_dir(tmp.path().join("custom").to_str())?;
        let custom = resolve()?;
        assert!(custom.versions(&custom.load()?)?.is_empty());
        custom.record_version("efmi", "v2")?;
        custom.set_data_dir(None)?;
        let config = resolve()?.load()?;
        assert_eq!(paths.versions(&config)?["efmi"], "v1");
        assert_eq!(custom.versions(&config)?["efmi"], "v2");
        Ok(())
    }
    #[test]
    fn mods_directory_is_per_importer() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let paths = Paths {
            config: tmp.path().join("config.json"),
            data: tmp.path().into(),
        };
        let skins = tmp.path().join("Skins");
        paths.update(|c| c.settings.get_mut("efmi").unwrap().mods_dir = Some(skins.clone()))?;
        let mut c = paths.load()?;
        assert_eq!(paths.mods_dir("efmi", &c.settings["efmi"])?, skins);
        assert_eq!(
            paths.mods_dir("gimi", &c.settings["gimi"])?,
            tmp.path().join("importers/gimi/Mods")
        );
        c.settings.get_mut("efmi").unwrap().mods_dir = Some("relative".into());
        assert!(c.settings["efmi"].validate().is_err());
        Ok(())
    }
    #[test]
    fn updates_merge_and_invalid_files_are_preserved() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let paths = Paths {
            config: tmp.path().join("config/config.json"),
            data: tmp.path().join("data"),
        };
        paths.update(|c| {
            c.settings
                .get_mut("wwmi")
                .unwrap()
                .extra_args
                .push("a b".into())
        })?;
        paths.update(|c| {
            c.versions.insert("wwmi".into(), "v1".into());
        })?;
        let cfg = paths.load()?;
        assert_eq!(cfg.settings.len(), 6);
        assert_eq!(cfg.settings["wwmi"].extra_args, ["a b"]);
        assert_eq!(cfg.versions["wwmi"], "v1");
        fs::write(&paths.config, "broken")?;
        assert!(paths.update(|_| {}).is_err());
        assert_eq!(fs::read_to_string(&paths.config)?, "broken");
        Ok(())
    }
}
