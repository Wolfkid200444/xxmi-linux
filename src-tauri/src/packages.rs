use crate::{
    config::{atomic_write, Paths},
    d3dx_ini, importers, mods,
};
use anyhow::{bail, ensure, Context, Result};
use reqwest::{blocking::Client, StatusCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    time::Duration,
};
use zip::ZipArchive;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}
#[derive(Serialize, Clone)]
pub struct Progress<'a> {
    id: &'a str,
    phase: &'static str,
    percent: u8,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    id: &'static str,
    installed: Option<String>,
    latest: Option<String>,
    update_available: bool,
    error: Option<String>,
}

fn client() -> Result<Client> {
    Ok(Client::builder()
        .https_only(true)
        .user_agent(concat!("xxmi-linux/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(90))
        .build()?)
}
#[derive(Serialize)]
pub struct AppUpdate {
    version: String,
    url: String,
}

fn newer_release(tag: &str, current: &str) -> Result<Option<AppUpdate>> {
    let version = semver::Version::parse(tag.strip_prefix('v').unwrap_or(tag))?;
    let installed = semver::Version::parse(current)?;
    Ok(version
        .cmp_precedence(&installed)
        .is_gt()
        .then(|| AppUpdate {
            version: version.to_string(),
            url: format!("https://github.com/Wolfkid200444/xxmi-linux/releases/tag/{tag}"),
        }))
}

pub fn check_app_update() -> Result<Option<AppUpdate>> {
    #[derive(Deserialize)]
    struct Latest {
        tag_name: String,
    }
    let response = client()?
        .get("https://api.github.com/repos/Wolfkid200444/xxmi-linux/releases/latest")
        .timeout(Duration::from_secs(15))
        .send()?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let release: Latest = response.error_for_status()?.json()?;
    newer_release(&release.tag_name, env!("CARGO_PKG_VERSION"))
}

fn release(client: &Client, id: &str) -> Result<(String, Asset)> {
    let (_, repo) = importers::packages()
        .find(|(key, _)| *key == id)
        .context("Unknown package")?;
    let get = |repo: &str| {
        client
            .get(format!(
                "https://api.github.com/repos/{repo}/releases/latest"
            ))
            .send()
    };
    let mut response = get(repo)?;
    // Several original SpectrumQT endpoints have no published releases.
    // Match XXMI Launcher's pinned package owners, never search for arbitrary forks.
    if response.status() == StatusCode::NOT_FOUND {
        let fallback = match id {
            "gimi" => "SilentNightSound/GIMI-Package",
            "himi" => "leotorrez/HIMI-Package",
            "zzmi" => "leotorrez/ZZMI-Package",
            _ => bail!("No release found for {repo}"),
        };
        response = get(fallback)?;
    }
    let release: Release = response.error_for_status()?.json()?;
    let asset = release
        .assets
        .into_iter()
        .find(|a| {
            let name = a.name.to_ascii_lowercase();
            if id == "3dmloader" {
                name == "3dmloader.exe"
            } else {
                name.ends_with(".zip")
                    && name.starts_with(if id == "xxmi-libs" { "xxmi-" } else { id })
            }
        })
        .context("No matching release asset")?;
    ensure!(
        asset
            .browser_download_url
            .starts_with("https://github.com/"),
        "Unexpected release URL"
    );
    Ok((release.tag_name, asset))
}
pub fn installed(paths: &Paths, id: &str) -> bool {
    match id {
        "3dmloader" => paths.data.join("bin/3dmloader.exe").is_file(),
        "xxmi-libs" => ["d3d11.dll", "d3dcompiler_47.dll"]
            .iter()
            .all(|n| paths.data.join("bin").join(n).is_file()),
        _ => paths
            .importer(id)
            .is_ok_and(|d| d.join("d3dx.ini").is_file()),
    }
}
pub fn check(paths: &Paths) -> Result<Vec<Update>> {
    let client = client()?;
    let versions = paths.versions(&paths.load()?)?;
    Ok(importers::packages()
        .map(|(id, _)| {
            let installed = versions.get(id).filter(|_| installed(paths, id)).cloned();
            let (latest, error) = match release(&client, id) {
                Ok((tag, _)) => (Some(tag), None),
                Err(e) => (None, Some(format!("{e:#}"))),
            };
            let update_available = installed.is_some() && latest.is_some() && installed != latest;
            Update {
                id,
                installed,
                latest,
                update_available,
                error,
            }
        })
        .collect())
}
fn download(client: &Client, asset: &Asset, report: impl Fn(u8)) -> Result<Vec<u8>> {
    ensure!(
        asset.size > 0 && asset.size <= 128 * 1024 * 1024,
        "Invalid asset size"
    );
    let mut response = client
        .get(&asset.browser_download_url)
        .send()?
        .error_for_status()?;
    let mut data = Vec::with_capacity(asset.size as usize);
    let mut buffer = [0; 65536];
    let mut last = 0;
    loop {
        let n = response.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        ensure!(
            data.len() + n <= asset.size as usize,
            "Download exceeds expected size"
        );
        data.extend_from_slice(&buffer[..n]);
        let percent = (data.len() as u64 * 90 / asset.size) as u8;
        if percent > last {
            report(percent);
            last = percent
        }
    }
    ensure!(data.len() == asset.size as usize, "Truncated download");
    if let Some(hash) = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
    {
        ensure!(
            format!("{:x}", Sha256::digest(&data)) == hash,
            "Release digest mismatch"
        );
    }
    Ok(data)
}

// Validate and decompress before changing the installed tree. No archive-provided
// permissions, symlinks, absolute paths or Mods entries are applied.
fn unpack(bytes: &[u8], libs: bool) -> Result<Vec<(PathBuf, Vec<u8>)>> {
    let mut zip = ZipArchive::new(Cursor::new(bytes))?;
    ensure!(zip.len() <= 10000, "Too many package files");
    let mut files = vec![];
    let mut remaining = 256 * 1024 * 1024u64;
    for i in 0..zip.len() {
        let mut item = zip.by_index(i)?;
        let name = item.enclosed_name().context("Unsafe path in archive")?;
        ensure!(
            name.components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
                && !item.name().contains('\\')
                && !item.is_symlink(),
            "Unsafe archive member"
        );
        if item.is_dir()
            || name
                .components()
                .any(|c| c.as_os_str().eq_ignore_ascii_case("Mods"))
        {
            continue;
        }
        if libs && !matches!(name.to_str(), Some("d3d11.dll" | "d3dcompiler_47.dll")) {
            continue;
        }
        let mut data = vec![];
        ensure!(
            item.size() <= remaining,
            "Package expanded size limit exceeded"
        );
        (&mut item).take(remaining + 1).read_to_end(&mut data)?;
        remaining = remaining
            .checked_sub(data.len() as u64)
            .context("Package too large")?;
        files.push((name, data))
    }
    for required in if libs {
        &["d3d11.dll", "d3dcompiler_47.dll"][..]
    } else {
        &["d3dx.ini"][..]
    } {
        ensure!(
            files.iter().any(|(path, _)| path == Path::new(required)),
            "Archive missing {required}"
        );
    }
    Ok(files)
}
fn directory(path: &Path) -> Result<()> {
    fs::create_dir_all(path)?;
    ensure!(
        path.symlink_metadata()?.is_dir(),
        "Refusing symlink {}",
        path.display()
    );
    Ok(())
}
fn deploy(dir: &Path, files: Vec<(PathBuf, Vec<u8>)>) -> Result<()> {
    directory(dir)?;
    for (relative, bytes) in files {
        let mut subdir = dir.to_owned();
        for part in relative.parent().unwrap().components() {
            subdir.push(part);
            directory(&subdir)?
        }
        let file = dir.join(relative);
        if file.ends_with("d3dx.ini") && file.is_file() {
            atomic_write(&dir.join("d3dx.ini.bak"), &fs::read(&file)?)?
        }
        atomic_write(&file, &bytes)?;
    }
    Ok(())
}
pub fn sync_libs(paths: &Paths, id: &str) -> Result<()> {
    let dir = paths.importer(id)?;
    let bin = paths.data.join("bin");
    for dll in ["d3d11.dll", "d3dcompiler_47.dll"] {
        if dll == "d3dcompiler_47.dll" && id != "wwmi" {
            continue;
        }
        if bin.join(dll).is_file() {
            let data = fs::read(bin.join(dll))?;
            if fs::read(dir.join(dll)).ok().as_ref() != Some(&data) {
                atomic_write(&dir.join(dll), &data)?
            }
        }
    }
    Ok(())
}
pub fn install(paths: &Paths, id: &str, emit: impl Fn(Progress)) -> Result<String> {
    let client = client()?;
    if paths.data == Paths::default_data_dir()? {
        directory(&paths.data)?;
    } else {
        // An explicitly selected data root may itself be a symlink.
        // Package-controlled subdirectories still go through directory().
        fs::create_dir_all(&paths.data)?;
    }
    let lock = fs::File::options()
        .create(true)
        .append(true)
        .open(paths.data.join("install.lock"))?;
    lock.try_lock()
        .context("Another installation is in progress")?;
    let mut targets = vec![];
    if importers::get(id).is_ok() {
        for (shared, _) in importers::SHARED {
            if !installed(paths, shared) {
                targets.push(shared)
            }
        }
    }
    targets.push(id);
    let mut version = String::new();
    for id in targets {
        let report = |phase, percent| emit(Progress { id, phase, percent });
        report("checking", 0);
        let (tag, asset) = release(&client, id)?;
        let data = download(&client, &asset, |p| report("downloading", p))?;
        report("installing", 95);
        let bin = paths.data.join("bin");
        match id {
            "3dmloader" => {
                ensure!(data.starts_with(b"MZ"), "Invalid Windows loader");
                deploy(&bin, vec![("3dmloader.exe".into(), data)])?;
            }
            "xxmi-libs" => {
                deploy(&bin, unpack(&data, true)?)?;
                for i in importers::IMPORTERS {
                    if installed(paths, i.id) {
                        sync_libs(paths, i.id)?
                    }
                }
            }
            _ => {
                let dir = paths.importer(id)?;
                directory(&paths.data.join("importers"))?;
                let mut files = unpack(&data, false)?;
                let c = paths.load()?;
                if !c.settings[id].overwrite_ini && dir.join("d3dx.ini").exists() {
                    files.retain(|(name, _)| name != Path::new("d3dx.ini"));
                }
                for (name, bytes) in &mut files {
                    if c.settings[id].overwrite_ini && name == Path::new("d3dx.ini") {
                        *bytes = d3dx_ini::patch(std::str::from_utf8(bytes)?, id, &c.settings[id])
                            .into_bytes()
                    }
                }
                deploy(&dir, files)?;
                if let Some(target) = &c.settings[id].mods_dir {
                    mods::sync_mods_link(&dir, Some(target))?;
                } else if !dir.join("Mods").is_symlink() {
                    directory(&dir.join("Mods"))?;
                }
                sync_libs(paths, id)?;
            }
        }
        paths.record_version(id, &tag)?;
        paths.log(&format!("Installed {id} {tag}"));
        version = tag;
        report("complete", 100)
    }
    Ok(version)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn app_update_compares_semantic_versions() -> Result<()> {
        assert!(newer_release("v0.1.2", "0.1.10")?.is_none());
        assert!(newer_release("v0.1.3+build", "0.1.3")?.is_none());
        assert!(newer_release("0.1.3-rc.1", "0.1.3")?.is_none());
        let update = newer_release("v0.1.10", "0.1.3")?.unwrap();
        assert_eq!(update.version, "0.1.10");
        assert!(update.url.ends_with("/tag/v0.1.10"));
        Ok(())
    }
    fn archive(name: &str) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for path in ["d3dx.ini", name] {
            zip.start_file(path, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"new").unwrap();
        }
        zip.finish().unwrap().into_inner()
    }
    #[test]
    fn extraction_leaves_linked_mods_untouched() -> Result<()> {
        let root = tempfile::tempdir()?;
        let target = tempfile::tempdir()?;
        let link = root.path().join("Mods");
        std::os::unix::fs::symlink(target.path(), &link)?;
        fs::write(target.path().join("user.ini"), "mine")?;
        deploy(root.path(), unpack(&archive("Mods/user.ini"), false)?)?;
        deploy(root.path(), unpack(&archive("Mods/new.ini"), false)?)?;
        assert_eq!(fs::read_link(link)?, target.path());
        assert_eq!(fs::read_to_string(target.path().join("user.ini"))?, "mine");
        assert!(!target.path().join("new.ini").exists());
        Ok(())
    }
    #[test]
    fn protects_mods_and_rejects_traversal() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        fs::create_dir(root.join("Mods")).unwrap();
        fs::write(root.join("Mods/user.ini"), "mine").unwrap();
        deploy(root, unpack(&archive("Mods/user.ini"), false).unwrap()).unwrap();
        assert_eq!(
            fs::read_to_string(root.join("Mods/user.ini")).unwrap(),
            "mine"
        );
        assert_eq!(unpack(&archive("mods/user.ini"), false).unwrap().len(), 1);
        assert!(unpack(&archive("../evil"), false).is_err());
        std::os::unix::fs::symlink(root.join("Mods"), root.join("Core")).unwrap();
        assert!(deploy(root, unpack(&archive("Core/user.ini"), false).unwrap()).is_err());
    }
}

#[test]
#[ignore = "downloads the current upstream packages into a temporary directory"]
fn live_package_installation() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let paths = Paths {
        config: tmp.path().join("config.json"),
        data: tmp.path().join("data"),
    };
    for importer in importers::IMPORTERS {
        let id = importer.id;
        let version = install(&paths, id, |_| {})?;
        eprintln!("{id}: {version}");
        let dir = paths.importer(id)?;
        assert!(dir.join("d3d11.dll").is_file());
        assert!(fs::read_to_string(dir.join("d3dx.ini"))?.contains("3dmloader.exe"));
    }
    assert_eq!(paths.versions(&paths.load()?)?.len(), 8);
    Ok(())
}
