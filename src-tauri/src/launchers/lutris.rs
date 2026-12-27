use super::*;
use rusqlite::{Connection, OpenFlags};
use std::collections::BTreeMap;
fn database(file: &Path) -> BTreeMap<String, Install> {
    let mut games = BTreeMap::new();
    let Ok(db) = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return games;
    };
    let Ok(mut q) = db.prepare("SELECT * FROM games") else {
        return games;
    };
    let Ok(rows) = q.query_map([], |row| {
        let id = row.get::<_, i64>("id")?.to_string();
        let config = row
            .get::<_, String>("configpath")
            .unwrap_or_else(|_| id.clone());
        let game = Install {
            id: id.clone(),
            name: row.get("name").unwrap_or_default(),
            slug: row.get("slug").ok(),
            app_id: Some(id.clone()),
            uri: Some(format!("lutris:rungameid/{id}")),
            game_path: row.get::<_, String>("directory").ok().map(Into::into),
            runner: row.get::<_, String>("runner").ok().map(Into::into),
            ..Default::default()
        };
        Ok((config.trim_end_matches(".yml").to_owned(), game))
    }) else {
        return games;
    };
    games.extend(rows.flatten());
    games
}
pub(super) fn scan(r: &Roots, s: &mut Scan) {
    for (cfg, data, flatpak) in r.pairs("net.lutris.Lutris", "lutris") {
        if !data.is_dir() && !cfg.is_dir() {
            continue;
        }
        s.launcher(Kind::Lutris, &cfg, flatpak);
        let global_wine = read(&cfg.join("runners/wine.yml"))
            .or_else(|| read(&data.join("runners/wine.yml")))
            .and_then(|v| path(&v, &["/wine/custom_wine_path", "/wine/version"]));
        let mut runner_roots = vec![data.join("runners/wine"), data.join("runners/proton")];
        runner_roots.extend(r.proton_dirs());
        let mut games = database(&data.join("pga.db"));
        for p in entries(&cfg.join("games"))
            .into_iter()
            .chain(entries(&data.join("games")))
        {
            if !p.extension().is_some_and(|s| s == "yml" || s == "yaml") {
                continue;
            }
            let Some(v) = read(&p) else { continue };
            let id = p.file_stem().unwrap().to_string_lossy().into_owned();
            let game = games.entry(id.clone()).or_insert_with(|| Install {
                id: id.clone(),
                name: string(&v, &["/name", "/game/name"]).unwrap_or(id),
                slug: string(&v, &["/slug"]),
                ..Default::default()
            });
            game.prefix = path(&v, &["/game/prefix", "/wine/prefix"]);
            game.exe = path(&v, &["/game/exe", "/game/executable"]);
            if let Some(exe) = &game.exe {
                if exe.is_relative() && !exe.to_string_lossy().contains(':') {
                    if let Some(root) = game.game_path.as_ref().or(game.prefix.as_ref()) {
                        game.exe = Some(root.join(exe))
                    }
                }
            }
            game.runner = runner(
                path(&v, &["/wine/custom_wine_path", "/wine/version", "/runner"])
                    .or_else(|| global_wine.clone())
                    .or_else(|| game.runner.clone()),
                &runner_roots,
            );
        }
        for i in games.into_values() {
            s.push(Kind::Lutris, &cfg, flatpak, i)
        }
    }
}
