use super::*;
pub(super) fn scan(r: &Roots, s: &mut Scan) {
    for (cfg, data, flatpak) in r.pairs("io.github.Faugus.faugus-launcher", "faugus-launcher") {
        if !cfg.is_dir() {
            continue;
        }
        s.launcher(Kind::Faugus, &cfg, flatpak);
        for file in entries(&cfg).into_iter().chain(entries(&cfg.join("games"))) {
            if !file.extension().is_some_and(|e| e == "json") {
                continue;
            }
            let Some(v) = read(&file) else { continue };
            let list = v.get("games").unwrap_or(&v);
            let games: Vec<_> = if let Some(arr) = list.as_array() {
                arr.iter().collect()
            } else if list.get("path").is_some() || list.get("exe").is_some() {
                vec![list]
            } else {
                list.as_object()
                    .into_iter()
                    .flat_map(|m| m.values())
                    .collect()
            };
            for (index, game) in games.into_iter().enumerate() {
                let Some(exe) = path(
                    game,
                    &["/path", "/exe", "/executable", "/game_path", "/gamePath"],
                ) else {
                    continue;
                };
                let runtime = runner(
                    path(game, &["/proton", "/proton_path", "/runner", "/wine"]),
                    &[
                        data.join("runners"),
                        r.data.join("Steam/compatibilitytools.d"),
                        r.data.join("umu"),
                    ],
                );
                let i = Install {
                    id: format!("{}:{index}", file.display()),
                    name: string(game, &["/title", "/name"])
                        .unwrap_or_else(|| exe.display().to_string()),
                    exe: Some(exe),
                    prefix: path(game, &["/prefix", "/wineprefix", "/wine_prefix"]),
                    runner: runtime,
                    ..Default::default()
                };
                s.push(Kind::Faugus, &cfg, flatpak, i)
            }
        }
    }
}
