use super::*;
use std::collections::BTreeMap;
fn add_library(games: &mut BTreeMap<String, Install>, id: &str, v: &Value) {
    let game = games.entry(id.into()).or_insert_with(|| Install {
        id: id.into(),
        app_id: Some(id.into()),
        uri: Some(format!("heroic://launch/{id}")),
        ..Default::default()
    });
    game.name = string(v, &["/title", "/app_name", "/name"]).unwrap_or_else(|| id.into());
    game.game_path = path(
        v,
        &["/install_path", "/install/install_path", "/installPath"],
    );
    game.exe = path(v, &["/executable", "/install/executable", "/exe"]).map(|p| {
        if p.is_relative() && !p.to_string_lossy().contains(':') {
            if let Some(root) = &game.game_path {
                return root.join(p.to_string_lossy().replace('\\', "/"));
            }
        }
        p
    });
}
pub(super) fn scan(r: &Roots, s: &mut Scan) {
    for (cfg, _, flatpak) in r.pairs("com.heroicgameslauncher.hgl", "heroic") {
        if !cfg.is_dir() {
            continue;
        }
        s.launcher(Kind::Heroic, &cfg, flatpak);
        let mut games = BTreeMap::new();
        for file in [
            "legendaryConfig/legendary/installed.json",
            "sideload_apps/library.json",
        ] {
            let Some(v) = read(&cfg.join(file)) else {
                continue;
            };
            let lib = v.get("games").or_else(|| v.get("library")).unwrap_or(&v);
            if let Some(list) = lib.as_array() {
                for game in list {
                    if let Some(id) = string(game, &["/app_name", "/appName", "/id"]) {
                        add_library(&mut games, &id, game)
                    }
                }
            } else if let Some(map) = lib.as_object() {
                for (id, game) in map {
                    if game.is_object() {
                        add_library(&mut games, id, game)
                    }
                }
            }
        }
        for p in entries(&cfg.join("GamesConfig")) {
            if !p.extension().is_some_and(|e| e == "json") {
                continue;
            }
            let Some(v) = read(&p) else { continue };
            let id = p.file_stem().unwrap().to_string_lossy().to_string();
            if id.ends_with("-playtime") || id.ends_with("-lastPlay") {
                continue;
            }
            let settings = v.get(&id).unwrap_or(&v);
            let game = games.entry(id.clone()).or_insert_with(|| Install {
                id: id.clone(),
                name: id.clone(),
                app_id: Some(id),
                ..Default::default()
            });
            game.prefix = path(settings, &["/winePrefix", "/wineprefix", "/prefix"]);
            if let Some(p) = game.prefix.as_ref().filter(|p| p.join("pfx").is_dir()) {
                game.prefix = Some(p.join("pfx"))
            }
            game.runner = runner(
                path(
                    settings,
                    &[
                        "/wineVersion/bin",
                        "/wineVersion/path",
                        "/wineVersion/name",
                        "/runner",
                    ],
                ),
                &[cfg.join("tools/wine"), cfg.join("tools/proton")],
            );
            if let Some(exe) = path(settings, &["/alternativeExe", "/executable"]) {
                game.exe = Some(exe)
            }
        }
        for game in games.into_values() {
            s.push(Kind::Heroic, &cfg, flatpak, game)
        }
    }
}
