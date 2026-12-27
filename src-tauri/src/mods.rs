use anyhow::{ensure, Context, Result};
use nix::fcntl::{renameat2, RenameFlags};
use serde::Serialize;
use std::{fs, io::ErrorKind, os::unix::fs::symlink, path::Path, time::UNIX_EPOCH};

pub fn sync_mods_link(importer_dir: &Path, custom_mods_dir: Option<&Path>) -> Result<()> {
    if !importer_dir.try_exists()? {
        return Ok(());
    }
    let link = importer_dir.join("Mods");
    // Inspect the link itself, including when its old target is missing.
    let existing = match link.symlink_metadata() {
        Ok(meta) => Some(meta.file_type()),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let linked = existing.is_some_and(|kind| kind.is_symlink());
    let Some(target) = custom_mods_dir else {
        ensure!(
            linked || existing.is_none_or(|kind| kind.is_dir()),
            "Refusing to replace {}",
            link.display()
        );
        if linked {
            fs::remove_file(&link)?;
        }
        if linked || existing.is_none() {
            fs::create_dir(&link)?;
        }
        return Ok(());
    };

    ensure!(
        target.is_absolute(),
        "Mods directory must be an absolute path"
    );
    ensure!(
        !target.starts_with(&link),
        "Choose a folder outside {}",
        link.display()
    );
    if let Some(kind) = existing.filter(|_| !linked) {
        ensure!(kind.is_dir(), "Refusing to replace {}", link.display());
        ensure!(
            fs::read_dir(&link)?.next().transpose()?.is_none(),
            "Move or back up the existing mods in {} and empty the folder before linking a custom mods directory.",
            link.display()
        );
    }
    fs::create_dir_all(target)
        .with_context(|| format!("Cannot create mods directory {}", target.display()))?;
    let resolved = target.canonicalize()?;
    let importer = importer_dir.canonicalize()?;
    ensure!(
        !importer.starts_with(&resolved) && !resolved.starts_with(importer.join("Mods")),
        "Choose a mods directory that won't create a circular link at {}",
        link.display()
    );
    if linked {
        if fs::read_link(&link)? == target {
            return Ok(());
        }
        fs::remove_file(&link)?;
    } else if existing.is_some() {
        // remove_dir also refuses if a file appeared after the check above.
        fs::remove_dir(&link)?;
    }
    symlink(target, &link)
        .with_context(|| format!("Cannot link {} to {}", link.display(), target.display()))
}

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
    fn links_retargets_and_resets_without_moving_mods() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("efmi");
        let link = dir.join("Mods");
        let skins = tmp.path().join("Skins");
        let other = tmp.path().join("Other");
        sync_mods_link(&dir, Some(&skins))?;
        assert!(!dir.exists());
        fs::create_dir_all(&link)?;
        sync_mods_link(&dir, Some(&skins))?;
        assert_eq!(fs::read_link(&link)?, skins);
        fs::write(link.join("first.ini"), "first")?;
        sync_mods_link(&dir, Some(&skins))?;
        sync_mods_link(&dir, Some(&other))?;
        assert_eq!(fs::read_link(&link)?, other);
        fs::write(link.join("second.ini"), "second")?;
        sync_mods_link(&dir, None)?;
        assert!(link.symlink_metadata()?.is_dir());
        assert!(fs::read_dir(&link)?.next().is_none());
        assert_eq!(fs::read_to_string(skins.join("first.ini"))?, "first");
        assert_eq!(fs::read_to_string(other.join("second.ini"))?, "second");
        Ok(())
    }
    #[test]
    fn handles_missing_and_dangling_links() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let link = dir.join("Mods");
        let target = dir.join("Skins");
        sync_mods_link(dir, Some(&target))?;
        fs::remove_dir(&target)?;
        sync_mods_link(dir, Some(&dir.join("Other")))?;
        assert_eq!(fs::read_link(&link)?, dir.join("Other"));
        fs::remove_dir(dir.join("Other"))?;
        sync_mods_link(dir, None)?;
        assert!(link.symlink_metadata()?.is_dir());
        assert!(sync_mods_link(dir, Some(&link)).is_err());
        assert!(sync_mods_link(dir, Some(&link.join("nested"))).is_err());
        assert!(!link.is_symlink());
        Ok(())
    }
    #[test]
    fn refuses_to_replace_existing_mods() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let link = dir.join("Mods");
        fs::create_dir(&link)?;
        fs::write(link.join("user.ini"), "mine")?;
        let error = sync_mods_link(dir, Some(&dir.join("Skins")))
            .unwrap_err()
            .to_string();
        assert!(error.contains("back up") && error.contains(link.to_str().unwrap()));
        assert_eq!(fs::read_to_string(link.join("user.ini"))?, "mine");
        Ok(())
    }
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
