use super::*;
fn parse(base: &Path, bottle: &Path, v: &Value) -> Vec<Install> {
    let runtime = runner(path(v, &["/Runner", "/runner"]), &[base.join("runners")]);
    let mut games = vec![];
    if let Some(programs) = v["External_Programs"].as_object() {
        for (id, p) in programs {
            games.push(Install {
                id: format!("{}:{id}", bottle.display()),
                name: string(p, &["/name", "/Name"]).unwrap_or_else(|| id.clone()),
                exe: path(p, &["/path", "/executable", "/Path"]),
                ..Default::default()
            });
        }
    }
    if games.is_empty() {
        games.push(Install {
            id: bottle.display().to_string(),
            name: string(v, &["/Name"]).unwrap_or_else(|| {
                bottle
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into()
            }),
            ..Default::default()
        })
    }
    for game in &mut games {
        game.prefix = Some(bottle.into());
        game.runner = runtime.clone()
    }
    games
}
pub(super) fn scan(r: &Roots, s: &mut Scan) {
    for (_, base, flatpak) in r.pairs("com.usebottles.bottles", "bottles") {
        if !base.is_dir() {
            continue;
        }
        s.launcher(Kind::Bottles, &base, flatpak);
        for bottle in entries(&base.join("bottles")) {
            if let Some(v) = read(&bottle.join("bottle.yml")) {
                for game in parse(&base, &bottle, &v) {
                    s.push(Kind::Bottles, &base, flatpak, game)
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bottles_yaml() {
        let v=serde_yaml::from_str("Name: Test\nRunner: wine\nExternal_Programs:\n  a:\n    name: Game\n    path: 'C:\\Games\\StarRail.exe'").unwrap();
        let mut s = Scan::default();
        for game in parse(Path::new("/b"), Path::new("/b/pfx"), &v) {
            s.push(Kind::Bottles, Path::new("/b"), false, game)
        }
        assert_eq!(s.installs[0].importer_id.as_deref(), Some("srmi"));
        assert_eq!(
            s.installs[0].exe.as_deref(),
            Some(Path::new("/b/pfx/drive_c/Games/StarRail.exe"))
        );
    }
}
