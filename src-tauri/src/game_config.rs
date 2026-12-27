use crate::{
    config::{atomic_write, Paths, Settings},
    d3dx_ini,
};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{fs, io::ErrorKind, path::Path};

const LOD: &str = "r.Kuro.SkeletalMesh.DistanceLODBaseFOV";
const ZZZ_DATA: &str = "ZenlessZoneZero_Data/Persistent/LocalStorage/GENERAL_DATA.bin";

fn update_ini(path: &Path, section: &str, key: &str, value: &str) -> Result<()> {
    let text = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    ensure!(!text.contains('\0'), "Unsupported INI encoding");
    let next = d3dx_ini::set(&text, section, key, value);
    if next != text {
        atomic_write(path, next.as_bytes())?;
    }
    Ok(())
}

fn wwmi(root: &Path, fps: bool) -> Result<()> {
    let dir = root.join("Client/Saved/Config/WindowsNoEditor");
    fs::create_dir_all(&dir)?;
    update_ini(&dir.join("Engine.ini"), "ConsoleVariables", LOD, "165")?;
    if fps {
        update_ini(
            &dir.join("GameUserSettings.ini"),
            "/Script/Engine.GameUserSettings",
            "FrameRateLimit",
            "120.000000",
        )?;
    }
    Ok(())
}

// XXMI's Sleepy serializer stores JSON as a single .NET string record.
// Accept only this fixed layout, never deserialize arbitrary .NET objects.
const HEADER: &[u8] = &[
    0, 1, 0, 0, 0, 255, 255, 255, 255, 1, 0, 0, 0, 0, 0, 0, 0, 6, 1, 0, 0, 0,
];
const MAGIC: &[u8] = &[
    85, 110, 209, 150, 116, 209, 131, 206, 149, 110, 103, 105, 110, 208, 181, 46, 71, 208, 176,
    109, 101, 206, 159, 98, 106, 101, 209, 129, 116,
];

fn encode(json: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    for &byte in json {
        let mut b = byte;
        let marker = MAGIC[body.len() % MAGIC.len()];
        if marker >= 192 {
            body.push(marker ^ u8::from(b > 64));
            if b > 64 {
                b -= 64;
            }
        }
        body.push(b ^ MAGIC[body.len() % MAGIC.len()]);
    }
    let mut out = HEADER.to_vec();
    let mut len = body.len();
    while len >= 128 {
        out.push(len as u8 | 128);
        len >>= 7;
    }
    out.push(len as u8);
    out.extend(body);
    out.push(11);
    out
}
fn decode(data: &[u8]) -> Result<Vec<u8>> {
    let framed = data
        .strip_prefix(HEADER)
        .and_then(|d| d.strip_suffix(&[11]))
        .context("Unknown GENERAL_DATA.bin format")?;
    let start = framed
        .iter()
        .take(5)
        .position(|b| *b < 128)
        .context("Bad settings length")?
        + 1;
    let mut json = Vec::new();
    let mut offset = 0u8;
    for (&b, &marker) in framed[start..].iter().zip(MAGIC.iter().cycle()) {
        let value = b ^ marker;
        if marker >= 192 {
            ensure!(value <= 1, "Invalid settings marker");
            offset = value * 64;
        } else {
            json.push(value.checked_add(offset).context("Invalid settings byte")?);
            offset = 0;
        }
    }
    ensure!(encode(&json) == data, "Invalid settings record or length");
    Ok(json)
}

fn zzmi(path: &Path) -> Result<()> {
    let original = fs::read(path)?;
    let mut settings: Value = serde_json::from_slice(&decode(&original)?)?;
    let map = settings["SystemSettingDataMap"]
        .as_object_mut()
        .context("Missing SystemSettingDataMap")?;
    let mut changed = false;
    // Custom image quality, high precision animation off, character quality high.
    for (key, value) in [("3", 3), ("13162", 0), ("99", 1)] {
        if let Some(entry) = map.get_mut(key) {
            ensure!(entry["Data"].is_number(), "Unknown graphics setting format");
            if entry["Data"] == value {
                continue;
            }
            entry["Data"] = json!(value);
        } else {
            map.insert(
                key.into(),
                json!({"$Type":"MoleMole.SystemSettingLocalData","Version":0,"Data":value}),
            );
        }
        changed = true;
    }
    if changed {
        let updated = encode(&serde_json::to_vec(&settings)?);
        ensure!(
            serde_json::from_slice::<Value>(&decode(&updated)?)? == settings,
            "Settings verification failed"
        );
        atomic_write(&path.with_extension("bin.xxmi.bak"), &original)?;
        ensure!(
            fs::read(path)? == original,
            "Settings changed during update"
        );
        atomic_write(path, &updated)?;
    }
    Ok(())
}

pub fn apply(paths: &Paths, id: &str, s: &Settings, exe_dir: Option<&Path>) -> Result<()> {
    if !s.configure_game || !matches!(id, "wwmi" | "zzmi") {
        return Ok(());
    }
    let config = paths.load()?;
    let install = config.bindings.get(id);
    let dir = exe_dir
        .or_else(|| s.exe.as_deref()?.parent())
        .or_else(|| install?.exe.as_deref()?.parent());
    let bound = install.and_then(|i| i.game_path.as_deref());
    for root in dir.into_iter().chain(bound).filter(|p| p.is_absolute()) {
        if id == "wwmi" {
            let root = if root.ends_with("Client/Binaries/Win64") {
                root.ancestors().nth(3).unwrap()
            } else {
                root
            };
            for game in [root.to_owned(), root.join("Wuthering Waves Game")] {
                if game.join("Client").is_dir() {
                    return wwmi(&game, s.unlock_fps);
                }
            }
        } else {
            let path = root.join(ZZZ_DATA);
            if path.is_file() {
                return zzmi(&path);
            }
        }
    }
    if id == "zzmi" {
        paths.log("ZZMI: GENERAL_DATA.bin not found yet, skipping game configuration")
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wwmi_preserves_unrelated_values_and_only_unlocks_on_request() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let dir = root.join("Client/Saved/Config/WindowsNoEditor");
        fs::create_dir_all(&dir)?;
        let engine = dir.join("Engine.ini");
        let user = dir.join("GameUserSettings.ini");
        fs::write(
            &engine,
            format!("\u{feff}[ConsoleVariables]\r\n{LOD}=42 ; keep\r\nOther=7\r\n"),
        )?;
        fs::write(
            &user,
            "[/Script/Engine.GameUserSettings]\nFrameRateLimit=60\n[Other]\nFrameRateLimit=30",
        )?;
        wwmi(root, false)?;
        assert!(fs::read_to_string(&user)?.contains("FrameRateLimit=60"));
        wwmi(root, true)?;
        assert_eq!(
            fs::read_to_string(&engine)?,
            format!("\u{feff}[ConsoleVariables]\r\n{LOD}=165 ; keep\r\nOther=7\r\n")
        );
        assert_eq!(fs::read_to_string(&user)?,"[/Script/Engine.GameUserSettings]\nFrameRateLimit=120.000000\n[Other]\nFrameRateLimit=30");
        Ok(())
    }
    #[test]
    fn skips_disabled_and_missing_game_settings() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let paths = Paths {
            data: root.join("data"),
            config: root.join("config.json"),
        };
        fs::create_dir(root.join("Client"))?;
        let disabled = Settings {
            configure_game: false,
            unlock_fps: true,
            ..Default::default()
        };
        apply(&paths, "wwmi", &disabled, Some(root))?;
        assert!(!root.join("Client/Saved").exists());
        apply(&paths, "zzmi", &Settings::default(), Some(root))?;
        assert!(!root.join(ZZZ_DATA).exists());
        assert!(paths
            .logs()?
            .iter()
            .any(|line| line.contains("GENERAL_DATA.bin not found")));
        Ok(())
    }
    #[test]
    fn zzz_preserves_other_settings_and_skips_unknown_formats() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("GENERAL_DATA.bin");
        let old = encode(br#"{"unrelated":true,"SystemSettingDataMap":{"99":{"Version":7,"Data":0},"4":{"Data":55}}}"#);
        fs::write(&path, &old)?;
        zzmi(&path)?;
        zzmi(&path)?;
        assert_eq!(fs::read(path.with_extension("bin.xxmi.bak"))?, old);
        let settings: Value = serde_json::from_slice(&decode(&fs::read(&path)?)?)?;
        assert_eq!(
            settings["SystemSettingDataMap"]["99"],
            json!({"Version":7,"Data":1})
        );
        assert_eq!(settings["SystemSettingDataMap"]["4"]["Data"], 55);
        assert_eq!(settings["unrelated"], true);
        fs::write(&path, b"unknown")?;
        assert!(zzmi(&path).is_err());
        assert_eq!(fs::read(&path)?, b"unknown");
        Ok(())
    }
}
