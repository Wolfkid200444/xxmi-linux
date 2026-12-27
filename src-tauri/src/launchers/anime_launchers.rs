use super::*;
const APPS: &[(Kind, &str, &[&str])] = &[
    (
        Kind::Aagl,
        "gimi",
        &["an-anime-game-launcher", "anime-game-launcher"],
    ),
    (
        Kind::Thrl,
        "srmi",
        &["the-honkers-railway-launcher", "honkers-railway-launcher"],
    ),
    (Kind::Honkers, "himi", &["honkers-launcher"]),
    (Kind::Sleepy, "zzmi", &["sleepy", "sleepy-launcher"]),
    (Kind::Wavey, "wwmi", &["wavey-launcher"]),
];
fn parse(root: &Path, id: &str, v: &Value) -> Install {
    let edition = string(v, &["/launcher/edition", "/game/edition"])
        .unwrap_or_else(|| "global".into())
        .to_ascii_lowercase();
    let selected = path(
        v,
        &[
            "/game/wine/selected",
            "/game/wine/runner",
            "/game/wine/path",
            "/wine/selected",
            "/wine/runner",
            "/runner",
        ],
    );
    let builds =
        path(v, &["/game/wine/builds", "/wine/builds"]).unwrap_or_else(|| root.join("runners"));
    Install {
        id: id.into(),
        importer_id: Some(id.into()),
        name: importers::get(id).unwrap().name.into(),
        game_path: path(
            v,
            &[
                "/game/path",
                &format!("/game/path/{edition}"),
                "/game/path/global",
                "/game/path/china",
                "/game/installation/path",
                "/game/installation",
                "/game_path",
            ],
        ),
        exe: path(v, &["/game/executable", "/game/exe"]),
        prefix: path(
            v,
            &[
                "/game/wine/prefix",
                "/game/wine/prefix_path",
                "/wine/prefix",
                "/prefix",
            ],
        )
        .or_else(|| Some(root.join("prefix")).filter(|p| p.is_dir())),
        runner: runner(selected, &[builds, root.join("wine"), root.join("runners")]),
        ..Default::default()
    }
}
pub(super) fn scan(r: &Roots, s: &mut Scan) {
    let mut roots = vec![(r.data.clone(), false)];
    roots.extend(
        entries(&r.apps)
            .into_iter()
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("moe.launcher."))
            })
            .map(|p| (p.join("data"), true)),
    );
    for (base, flatpak) in roots {
        for &(kind, id, names) in APPS {
            for name in names {
                let root = base.join(name);
                if !root.is_dir() {
                    continue;
                }
                s.launcher(kind, &root, flatpak);
                if let Some(v) = read(&root.join("config.json")) {
                    s.push(kind, &root, flatpak, parse(&root, id, &v))
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selects_edition_specific_install() {
        let i = parse(
            Path::new("/app"),
            "zzmi",
            &serde_json::json!({
                "launcher":{"edition":"China"},
                "game":{"path":{"global":"/game/en","china":"/game/cn"}}
            }),
        );
        assert_eq!(i.game_path.unwrap(), Path::new("/game/cn"));
    }
    #[test]
    fn nested_aagl() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        fs::create_dir_all(root.join("runners/ge/bin")).unwrap();
        fs::write(root.join("runners/ge/bin/wine64"), "").unwrap();
        let i = parse(
            root,
            "gimi",
            &serde_json::json!({"game":{"path":"/game","wine":{"prefix":"/pfx","selected":"ge"}}}),
        );
        assert_eq!(i.game_path.unwrap(), Path::new("/game"));
        assert_eq!(i.prefix.unwrap(), Path::new("/pfx"));
        assert_eq!(i.runner.unwrap(), root.join("runners/ge/bin/wine64"));
    }
}
