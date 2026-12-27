use anyhow::{ensure, Context, Result};
use nix::fcntl::{renameat2, RenameFlags};
use serde::Serialize;
use std::{fs, path::Path, time::UNIX_EPOCH};
const PREFIX: &str = "DISABLED_";
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Mod {
    pub name: String,
    pub folder: String,
    pub enabled: bool,
    pub modified: Option<u64>,
    pub ini_count: usize,
}
#[derive(Default, Serialize, Debug)]
pub struct List {
    pub count: usize,
    pub enabled: usize,
    pub mods: Vec<Mod>,
}
fn split(folder: &str) -> (&str, bool) {
    if folder
        .get(..PREFIX.len())
        .is_some_and(|s| s.eq_ignore_ascii_case(PREFIX))
    {
        (&folder[PREFIX.len()..], false)
    } else {
        (folder, true)
    }
}
pub fn list(dir: &Path) -> Result<List> {
    if !dir.try_exists()? {
        return Ok(List::default());
    }
    let mut mods = vec![];
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let Ok(folder) = entry.file_name().into_string() else {
            continue;
        };
        let (name, enabled) = split(&folder);
        let modified = entry
            .metadata()?
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        mods.push(Mod {
            name: name.into(),
            folder,
            enabled,
            modified,
            ini_count: fs::read_dir(entry.path())
                .into_iter()
                .flatten()
                .flatten()
                .filter(|file| {
                    file.path()
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("ini"))
                        && file.file_type().is_ok_and(|kind| kind.is_file())
                })
                .count(),
        });
    }
    mods.sort_by_key(|m| m.name.to_lowercase());
    Ok(List {
        count: mods.len(),
        enabled: mods.iter().filter(|m| m.enabled).count(),
        mods,
    })
}
pub fn validate(folder: &str) -> Result<()> {
    ensure!(
        Path::new(folder).file_name() == Some(folder.as_ref()),
        "Invalid mod directory"
    );
    Ok(())
}
pub fn toggle(dir: &Path, folder: &str, enabled: bool) -> Result<List> {
    validate(folder)?;
    let (name, current) = split(folder);
    ensure!(
        dir.join(folder).symlink_metadata()?.is_dir(),
        "Not a mod directory"
    );
    if current != enabled {
        let new = if enabled {
            name.to_owned()
        } else {
            format!("{PREFIX}{name}")
        };
        validate(&new)?;
        let fd = fs::File::open(dir)?;
        renameat2(
            &fd,
            folder,
            &fd,
            new.as_str(),
            RenameFlags::RENAME_NOREPLACE,
        )
        .context("Can't rename mod without overwriting an existing entry")?;
    }
    list(dir)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn toggles_by_name_without_clobbering() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        fs::create_dir(d.join("disabled_Hat")).unwrap();
        assert_eq!(list(d).unwrap().enabled, 0);
        assert_eq!(toggle(d, "disabled_Hat", true).unwrap().enabled, 1);
        assert_eq!(
            toggle(d, "Hat", false).unwrap().mods[0].folder,
            "DISABLED_Hat"
        );
        fs::create_dir(d.join("Hat")).unwrap();
        assert!(toggle(d, "DISABLED_Hat", true).is_err());
        assert!(toggle(d, "../Hat", false).is_err());
        assert_eq!(list(d).unwrap().count, 2);
    }
}
