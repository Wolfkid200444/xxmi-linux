use super::*;
use keyvalues_parser::Value as Kv;
use std::collections::{HashMap, HashSet};

fn convert(v: &Kv<'_>) -> Value {
    match v {
        Kv::Str(s) => Value::String(s.to_string()),
        Kv::Obj(o) => Value::Object(
            o.iter()
                .filter_map(|(k, v)| Some((k.to_ascii_lowercase(), convert(v.last()?))))
                .collect(),
        ),
    }
}
fn parse(text: &str) -> Option<Value> {
    Some(convert(
        &keyvalues_parser::parse(text.trim_start_matches('\u{feff}'))
            .ok()?
            .value,
    ))
}
pub(super) fn vdf(file: &Path) -> Value {
    fs::read_to_string(file)
        .ok()
        .and_then(|s| parse(&s))
        .unwrap_or_default()
}
fn libraries(root: &Path) -> Vec<PathBuf> {
    let mut libs = vec![root.to_owned()];
    let mut v = vdf(&root.join("steamapps/libraryfolders.vdf"));
    if v.is_null() {
        v = vdf(&root.join("config/libraryfolders.vdf"))
    }
    if let Some(o) = v.as_object() {
        for (k, val) in o {
            if k.parse::<u32>().is_err() {
                continue;
            }
            if let Some(p) = val["path"].as_str().or(val.as_str()) {
                let lib = PathBuf::from(p);
                if lib.is_absolute() && !libs.contains(&lib) {
                    libs.push(lib)
                }
            }
        }
    }
    libs
}
fn tool_paths(root: &Path, libs: &[PathBuf]) -> HashMap<String, PathBuf> {
    let mut paths = HashMap::new();
    let mut tools = entries(&root.join("compatibilitytools.d"));
    for lib in libs {
        tools.extend(
            entries(&lib.join("steamapps/common"))
                .into_iter()
                .filter(|p| p.join("proton").is_file()),
        );
    }
    for dir in tools {
        let proton = dir.join("proton");
        if !proton.is_file() {
            continue;
        }
        let Some(name) = dir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        paths.insert(name.to_ascii_lowercase(), proton.clone());
        let key = name.to_ascii_lowercase().replace(' ', "_");
        paths.insert(key.replace('.', ""), proton.clone());
        let v = vdf(&dir.join("compatibilitytool.vdf"));
        if let Some(tools) = v["compat_tools"].as_object() {
            for key in tools.keys() {
                paths.insert(key.clone(), proton.clone());
            }
        }
    }
    paths
}

// Binary KeyValues used by shortcuts.vdf. Bound recursion and reject truncated fields.
fn cstr(input: &mut &[u8]) -> Option<String> {
    let len = input.iter().position(|b| *b == 0)?;
    let value = String::from_utf8_lossy(&input[..len]).into_owned();
    *input = &input[len + 1..];
    Some(value)
}
fn binary(input: &mut &[u8], depth: u8) -> Option<Value> {
    if depth > 12 {
        return None;
    }
    let mut obj = serde_json::Map::new();
    loop {
        let (&kind, rest) = input.split_first()?;
        *input = rest;
        if kind == 8 || kind == 11 {
            break;
        }
        let key = cstr(input)?.to_ascii_lowercase();
        let value = match kind {
            0 => binary(input, depth + 1)?,
            1 => Value::String(cstr(input)?),
            2 | 3 | 4 | 6 => {
                let (bytes, rest) = input.split_at_checked(4)?;
                *input = rest;
                Value::from(u32::from_le_bytes(bytes.try_into().ok()?))
            }
            7 => {
                let (bytes, rest) = input.split_at_checked(8)?;
                *input = rest;
                Value::from(u64::from_le_bytes(bytes.try_into().ok()?))
            }
            _ => return None,
        };
        obj.insert(key, value);
    }
    Some(Value::Object(obj))
}
fn shortcuts(input: &[u8]) -> Vec<Install> {
    let mut games = vec![];
    let Some(v) = binary(&mut &input[..], 0) else {
        return games;
    };
    for entry in v["shortcuts"]
        .as_object()
        .into_iter()
        .flat_map(|o| o.values())
    {
        let Some(app) = entry["appid"].as_u64() else {
            continue;
        };
        let path = |key: &str| {
            entry[key]
                .as_str()
                .map(|s| s.trim_matches('"'))
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
        };
        games.push(Install {
            id: app.to_string(),
            app_id: Some(app.to_string()),
            name: string(entry, &["/appname"]).unwrap_or_default(),
            exe: path("exe"),
            game_path: path("startdir"),
            ..Default::default()
        });
    }
    games
}
fn mapping(v: &Value) -> Option<&Value> {
    v.get("compattoolmapping")
        .or_else(|| v.as_object()?.values().find_map(mapping))
}
// Proton records paths under the chosen tool in compatdata/config_info.
// Match only installed runners from this Steam installation.
fn previous_proton(prefix: &Path, tools: &HashMap<String, PathBuf>) -> Option<PathBuf> {
    let info = fs::read_to_string(prefix.parent()?.join("config_info")).ok()?;
    info.lines().find_map(|line| {
        let path = Path::new(line);
        tools
            .values()
            .find(|tool| tool.parent().is_some_and(|dir| path.starts_with(dir)))
            .cloned()
    })
}
fn scan_root(root: &Path, flatpak: bool, s: &mut Scan) {
    s.launcher(Kind::Steam, root, flatpak);
    let libs = libraries(root);
    let config = vdf(&root.join("config/config.vdf"));
    let map = mapping(&config).unwrap_or(&Value::Null);
    let tools = tool_paths(root, &libs);
    let mut games = Vec::new();
    for lib in &libs {
        let apps = lib.join("steamapps");
        for p in entries(&apps) {
            if !p
                .file_name()
                .is_some_and(|s| s.to_string_lossy().starts_with("appmanifest_"))
                || !p.extension().is_some_and(|e| e == "acf")
            {
                continue;
            }
            let m = vdf(&p);
            let Some(id) = string(&m, &["/appid"]) else {
                continue;
            };
            if id.parse::<u32>().is_err() {
                continue;
            }
            games.push(Install {
                id: id.clone(),
                app_id: Some(id.clone()),
                name: string(&m, &["/name"]).unwrap_or_else(|| id.clone()),
                game_path: path(&m, &["/installdir"]).map(|p| apps.join("common").join(p)),
                prefix: Some(apps.join("compatdata").join(&id).join("pfx")),
                ..Default::default()
            });
        }
    }
    for user in entries(&root.join("userdata")) {
        if let Ok(bytes) = fs::read(user.join("config/shortcuts.vdf")) {
            games.extend(shortcuts(&bytes))
        }
    }
    let mut seen = HashSet::new();
    for mut game in games {
        let id = &game.id;
        if !seen.insert(id.clone()) {
            continue;
        }
        if !game.prefix.as_ref().is_some_and(|p| p.is_dir()) {
            game.prefix = libs
                .iter()
                .map(|lib| lib.join("steamapps/compatdata").join(id).join("pfx"))
                .find(|p| p.is_dir())
                .or(game.prefix);
        }
        let tool = map[id]["name"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| map["0"]["name"].as_str());
        game.runner = tool
            .and_then(|n| tools.get(&n.to_ascii_lowercase()).cloned())
            .or_else(|| previous_proton(game.prefix.as_deref()?, &tools))
            .or_else(|| {
                (tools.values().all(|v| Some(v) == tools.values().next()))
                    .then(|| tools.values().next().cloned())
                    .flatten()
            });
        game.uri = Some(format!("steam://rungameid/{id}"));
        s.push(Kind::Steam, root, flatpak, game)
    }
}
pub(super) fn roots(r: &Roots) -> Vec<(PathBuf, bool)> {
    let mut roots = vec![];
    let app = r.apps.join("com.valvesoftware.Steam");
    let mut seen = HashSet::new();
    for (path, flatpak) in [
        (r.data.join("Steam"), false),
        (r.home.join(".steam/steam"), false),
        (r.home.join(".steam/root"), false),
        (app.join(".local/share/Steam"), true),
        (app.join("data/Steam"), true),
        (app.join(".steam/steam"), true),
    ] {
        if let Ok(root) = path.canonicalize() {
            if seen.insert(root.clone()) {
                roots.push((root, flatpak))
            }
        }
    }
    roots
}
pub(super) fn scan(r: &Roots, s: &mut Scan) {
    for (root, flatpak) in roots(r) {
        scan_root(&root, flatpak, s);
    }
}
pub fn bound_root(i: &Install) -> Option<PathBuf> {
    let candidates = roots(&super::roots().ok()?);
    let mut matching = candidates
        .iter()
        .filter(|(_, flatpak)| *flatpak == i.flatpak);
    let root = matching
        .clone()
        .find(|(root, _)| i.id.starts_with(&format!("Steam:{}:", root.display())))
        .or_else(|| matching.next())?;
    Some(root.0.clone())
}

pub fn runtime(root: &Path) -> Option<PathBuf> {
    libraries(root)
        .into_iter()
        .map(|lib| lib.join("steamapps/common/SteamLinuxRuntime_4/_v2-entry-point"))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn libraries_manifest_and_mapped_proton() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for p in [
            "steamapps",
            "config",
            "lib/steamapps/compatdata/3513350/pfx",
            "compatibilitytools.d/GE",
            "compatibilitytools.d/Other",
        ] {
            fs::create_dir_all(root.join(p)).unwrap()
        }
        fs::write(
            root.join("steamapps/libraryfolders.vdf"),
            format!(
                r#""libraryfolders" {{ "1" {{ "path" "{}/lib" }} }}"#,
                root.display()
            ),
        )
        .unwrap();
        fs::write(
            root.join("lib/steamapps/appmanifest_3513350.acf"),
            r#""AppState" { "appid" "3513350" "Name" "WuWa" "installdir" "WuWa Game" }"#,
        )
        .unwrap();
        fs::write(root.join("config/config.vdf"),r#""InstallConfigStore" { "Software" { "CompatToolMapping" { "3513350" { "name" "GE" } } } }"#).unwrap();
        for p in ["GE", "Other"] {
            fs::write(root.join("compatibilitytools.d").join(p).join("proton"), "").unwrap()
        }
        let mut s = Scan::default();
        scan_root(root, false, &mut s);
        let i = &s.installs[0];
        assert_eq!(i.importer_id.as_deref(), Some("wwmi"));
        assert!(i.prefix.as_ref().unwrap().is_dir());
        assert!(i.runner.as_ref().unwrap().ends_with("GE/proton"));
        fs::remove_file(root.join("config/config.vdf")).unwrap();
        fs::write(
            root.join("lib/steamapps/compatdata/3513350/config_info"),
            format!(
                "1.0\n{}/compatibilitytools.d/Other/files/bin/wine\n",
                root.display()
            ),
        )
        .unwrap();
        let mut s = Scan::default();
        scan_root(root, false, &mut s);
        assert!(s.installs[0]
            .runner
            .as_ref()
            .unwrap()
            .ends_with("Other/proton"));
    }
    #[test]
    fn binary_shortcut() {
        let data=b"\x00shortcuts\0\x000\0\x02appid\0\x01\0\0\x80\x01AppName\0Test\0\x01Exe\0\"/some game.exe\"\0\x08\x08\x08";
        let games = shortcuts(data);
        assert_eq!(games[0].id, "2147483649");
        assert_eq!(games[0].exe.as_deref(), Some(Path::new("/some game.exe")));
        assert!(shortcuts(&data[..25]).is_empty())
    }
}
