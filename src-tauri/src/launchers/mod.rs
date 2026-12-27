mod anime_launchers;
mod bottles;
mod faugus;
mod heroic;
mod lutris;
pub mod steam;
pub mod steam_options;

use crate::importers::{self, IMPORTERS};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize, Debug, Clone, Copy, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Steam,
    Aagl,
    Thrl,
    Honkers,
    Sleepy,
    Wavey,
    Lutris,
    Heroic,
    Bottles,
    Faugus,
    #[default]
    Custom,
}
#[derive(Serialize, Debug)]
pub struct Launcher {
    kind: Kind,
    root: PathBuf,
    flatpak: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Install {
    pub id: String,
    pub launcher: Kind,
    pub name: String,
    pub flatpak: bool,
    pub importer_id: Option<String>,
    pub game_path: Option<PathBuf>,
    pub exe: Option<PathBuf>,
    pub prefix: Option<PathBuf>,
    pub runner: Option<PathBuf>,
    pub app_id: Option<String>,
    pub slug: Option<String>,
    pub uri: Option<String>,
}
#[derive(Default, Serialize)]
pub struct Scan {
    pub launchers: Vec<Launcher>,
    pub installs: Vec<Install>,
}
impl Scan {
    fn launcher(&mut self, kind: Kind, root: &Path, flatpak: bool) {
        if !self
            .launchers
            .iter()
            .any(|l| l.kind == kind && l.root == root)
        {
            self.launchers.push(Launcher {
                kind,
                root: root.into(),
                flatpak,
            });
        }
    }
    fn push(&mut self, kind: Kind, root: &Path, flatpak: bool, mut i: Install) {
        i.launcher = kind;
        i.flatpak = flatpak;
        i.id = format!("{kind:?}:{}:{}", root.display(), i.id);
        if i.name.is_empty() {
            i.name = i.id.clone()
        }
        if i.importer_id.is_none() {
            i.importer_id = identify(&i).map(str::to_string)
        }
        if let Some(prefix) = &i.prefix {
            if let Some(exe) = &i.exe {
                let path = exe.to_string_lossy().replace('\\', "/");
                if path.to_lowercase().starts_with("c:/") {
                    i.exe = Some(prefix.join("drive_c").join(&path[3..]))
                } else if path.to_lowercase().starts_with("z:/") {
                    i.exe = Some(PathBuf::from(&path[2..]))
                }
            }
        }
        if i.game_path.is_none() {
            i.game_path = i.exe.as_ref().and_then(|p| p.parent()).map(Path::to_owned)
        }
        if let (None, Some(game), Some(id)) = (&i.exe, &i.game_path, &i.importer_id) {
            if let Ok(meta) = importers::get(id) {
                i.exe = game_executable(game, meta);
            }
        }
        self.installs.push(i)
    }
}
pub fn game_executable(game: &Path, meta: &importers::Importer) -> Option<PathBuf> {
    let dirs: &[&str] = match meta.id {
        "wwmi" => &[
            "",
            "Client/Binaries/Win64",
            "Wuthering Waves Game/Client/Binaries/Win64",
        ],
        "efmi" => &["", "EndField Game", "Endfield Game"],
        "zzmi" => &["", "ZenlessZoneZero Game"],
        _ => &[""],
    };
    dirs.iter()
        .map(|dir| game.join(dir).join(meta.target))
        .find(|p| p.is_file())
}
fn normalize(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}
fn identify(i: &Install) -> Option<&'static str> {
    if i.launcher == Kind::Steam && i.app_id.is_some() {
        if let Some(meta) = IMPORTERS.iter().find(|m| m.steam_id == i.app_id.as_deref()) {
            return Some(meta.id);
        }
    }
    let exe = i.exe.as_deref().unwrap_or(Path::new("")).to_string_lossy();
    if let Some(meta) = IMPORTERS.iter().find(|m| {
        exe.rsplit(['/', '\\'])
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case(m.target))
    }) {
        return Some(meta.id);
    }
    let combined = normalize(&format!(
        "{} {} {} {}",
        i.name,
        exe,
        i.game_path.as_deref().unwrap_or(Path::new("")).display(),
        i.slug.as_deref().unwrap_or_default()
    ));
    IMPORTERS
        .iter()
        .find(|m| {
            combined.contains(&normalize(m.name))
                || combined.contains(&normalize(m.target.trim_end_matches(".exe")))
        })
        .map(|m| m.id)
}
struct Roots {
    home: PathBuf,
    config: PathBuf,
    data: PathBuf,
    apps: PathBuf,
}
impl Roots {
    fn pairs(&self, id: &str, name: &str) -> [(PathBuf, PathBuf, bool); 2] {
        let app = self.apps.join(id);
        [
            (self.config.join(name), self.data.join(name), false),
            (
                app.join("config").join(name),
                app.join("data").join(name),
                true,
            ),
        ]
    }
    fn proton_dirs(&self) -> Vec<PathBuf> {
        vec![
            self.home.join(".local/share/Steam/compatibilitytools.d"),
            self.home.join(".steam/steam/compatibilitytools.d"),
            self.home.join(".steam/root/compatibilitytools.d"),
            self.apps
                .join("com.valvesoftware.Steam/.local/share/Steam/compatibilitytools.d"),
            PathBuf::from("/usr/share/steam/compatibilitytools.d"),
        ]
    }
}
fn roots() -> Result<Roots> {
    let home = dirs::home_dir().context("No home directory")?;
    Ok(Roots {
        apps: home.join(".var/app"),
        config: dirs::config_dir().unwrap_or_else(|| home.join(".config")),
        data: dirs::data_dir().unwrap_or_else(|| home.join(".local/share")),
        home,
    })
}
pub fn scan() -> Result<Scan> {
    let roots = roots()?;
    let mut s = Scan::default();
    steam::scan(&roots, &mut s);
    anime_launchers::scan(&roots, &mut s);
    lutris::scan(&roots, &mut s);
    heroic::scan(&roots, &mut s);
    bottles::scan(&roots, &mut s);
    faugus::scan(&roots, &mut s);
    s.installs.sort_by_key(|i| i.name.to_lowercase());
    Ok(s)
}
fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    paths.sort();
    paths
}
fn read(file: &Path) -> Option<Value> {
    let bytes = fs::read(file).ok()?;
    match file.extension()?.to_str()? {
        "yml" | "yaml" => serde_yaml::from_slice(&bytes).ok(),
        _ => serde_json::from_slice(&bytes).ok(),
    }
}
fn string(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| {
        value
            .pointer(k)?
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    })
}
fn path(value: &Value, keys: &[&str]) -> Option<PathBuf> {
    let text = string(value, keys)?;
    if let Some(tail) = text.strip_prefix("~/") {
        return Some(dirs::home_dir()?.join(tail));
    }
    Some(text.into())
}
fn runner(version: Option<PathBuf>, roots: &[PathBuf]) -> Option<PathBuf> {
    let version = version?;
    let mut dirs = vec![version.clone()];
    for root in roots {
        dirs.push(root.join(&version));
        if let Some(name) = version.to_str() {
            if !name.contains('/') {
                for entry in entries(root) {
                    if entry
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.eq_ignore_ascii_case(name))
                        && !dirs.contains(&entry)
                    {
                        dirs.push(entry);
                    }
                }
            }
        }
    }
    for dir in dirs {
        if dir.is_absolute() && dir.is_file() {
            return Some(dir);
        }
        for file in [
            "proton",
            "bin/wine64",
            "bin/wine",
            "files/bin/wine64",
            "files/bin/wine",
        ] {
            let candidate = dir.join(file);
            if candidate.is_absolute() && candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    match version.to_str()? {
        "wine" | "wine64" | "umu-run" | "system" => Some(if version == Path::new("system") {
            "wine".into()
        } else {
            version
        }),
        _ => None,
    }
}
