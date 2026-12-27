use super::{entries, steam, Install, Kind};
use crate::{
    cli_wrap,
    config::{atomic_write, Paths},
    importers,
};
use anyhow::{ensure, Context, Result};
use regex::Regex;
use serde::Serialize;
use std::{
    fs,
    ops::Range,
    path::{Path, PathBuf},
    sync::LazyLock,
};

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamLaunchStatus {
    pub has_wrapper: bool,
    pub current_options: Option<String>,
    pub vdf_paths: Vec<PathBuf>,
}

// Match whole shell words, including paths quoted by cli_wrap::wrap_command.
// Never split and re-join unrelated user options or evaluate them as a command.
static WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?:'[^']*'|"(?:[^"\\]|\\.)*"|\\.|[^\s'"\\])+"#).unwrap());
fn wrapper(options: &str, id: &str) -> Option<Range<usize>> {
    let words: Vec<_> = WORD.find_iter(options).collect();
    words.windows(5).find_map(|w| {
        (w[1].as_str() == "--wrap"
            && w[2].as_str() == id
            && w[3].as_str() == "--"
            && options[w[4].start()..].contains("%command%"))
        .then(|| w[0].start()..w[4].start())
    })
}
fn inject(options: &str, id: &str, command: &str) -> String {
    if wrapper(options, id).is_some() {
        return options.to_owned();
    }
    if let Some(word) = WORD
        .find_iter(options)
        .find(|w| w.as_str().contains("%command%"))
    {
        let mut result = options.to_owned();
        result.insert_str(word.start(), command.strip_suffix("%command%").unwrap());
        result
    } else if options.is_empty() {
        command.to_owned()
    } else {
        format!("{command} {options}")
    }
}
fn remove(options: &str, id: &str, original: Option<&str>) -> String {
    let Some(span) = wrapper(options, id) else {
        return options.into();
    };
    let mut result = options.to_owned();
    result.replace_range(span, "");
    // A bare argument list needs a placeholder only while wrapping is enabled.
    if let Some(old) = original {
        if !old.contains("%command%") && result.strip_prefix("%command% ") == Some(old) {
            return old.into();
        }
    }
    if result == "%command%" && original.is_none_or(str::is_empty) {
        result.clear();
    }
    result
}

struct Entry {
    span: Range<usize>,
    options: Option<String>,
}
impl Entry {
    fn replace(&self, text: &mut String, options: &str) {
        let escaped = options
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
            .replace('\t', "\\t");
        let name = if self.options.is_none() {
            if text.contains("\r\n") {
                "\r\n\t\t\t\t\t\t\"LaunchOptions\"\t\t"
            } else {
                "\n\t\t\t\t\t\t\"LaunchOptions\"\t\t"
            }
        } else {
            ""
        };
        text.replace_range(self.span.clone(), &format!("{name}\"{escaped}\""));
    }
}

// Locate only the target scalar. Rendering the entire KeyValues tree would
// reorder unrelated keys and lose comments and original whitespace.
fn entry(text: &str, app: &str) -> Result<Option<Entry>> {
    static TOKEN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"//[^\n]*|"(?:[^"\\]|\\.)*"|[{}]|[^\s"{}]+"#).unwrap());
    let body = text.trim_start_matches('\u{feff}');
    let offset = text.len() - body.len();
    let mut tokens = TOKEN
        .find_iter(body)
        .filter(|m| !m.as_str().starts_with("//"));
    let mut stack = Vec::new();
    let mut found = None;
    let target = [
        "userlocalconfigstore",
        "software",
        "valve",
        "steam",
        "apps",
        app,
    ];
    while let Some(key) = tokens.next() {
        if key.as_str() == "}" {
            stack.pop().context("Unexpected closing brace")?;
            continue;
        }
        let key = key.as_str().trim_matches('"').to_ascii_lowercase();
        let value = tokens.next().context("Missing VDF value")?;
        let start = offset + value.start();
        if value.as_str() == "{" {
            stack.push(key);
            if stack == target {
                ensure!(found.is_none(), "Duplicate Steam app block");
                found = Some(Entry {
                    span: start + 1..start + 1,
                    options: None,
                });
            }
        } else if stack == target && key == "launchoptions" {
            let field = found.as_mut().context("Missing app block")?;
            ensure!(field.options.is_none(), "Duplicate LaunchOptions");
            field.span = start..offset + value.end();
            let parsed = keyvalues_parser::parse(&format!("options {}", value.as_str()))
                .ok()
                .and_then(|pair| pair.value.get_str().map(str::to_owned))
                .context("Invalid Steam LaunchOptions")?;
            field.options = Some(parsed);
        }
    }
    ensure!(stack.is_empty(), "Incomplete localconfig.vdf");
    Ok(found)
}

fn active_files(root: &Path) -> Vec<PathBuf> {
    let users = steam::vdf(&root.join("config/loginusers.vdf"));
    let recent = users.as_object().and_then(|users| {
        users.iter().find_map(|(id, user)| {
            (user["mostrecent"].as_str() == Some("1"))
                .then(|| id.parse::<u64>().ok().map(|n| n as u32))
                .flatten()
        })
    });
    let mut files: Vec<_> = entries(&root.join("userdata"))
        .into_iter()
        .filter_map(|user| {
            let uid = user.file_name()?.to_str()?.parse::<u32>().ok()?;
            if recent.is_some_and(|active| active != uid) {
                return None;
            }
            let path = user.join("config/localconfig.vdf");
            path.is_file().then_some(path)
        })
        .collect();
    files.sort_by_key(|p| std::cmp::Reverse(fs::metadata(p).and_then(|m| m.modified()).ok()));
    files
}

pub(crate) fn status(root: &Path, app: &str, id: &str) -> SteamLaunchStatus {
    let mut result = SteamLaunchStatus::default();
    for path in active_files(root) {
        let Some(field) = fs::read_to_string(&path)
            .ok()
            .and_then(|text| entry(&text, app).ok().flatten())
        else {
            continue;
        };
        if result.vdf_paths.is_empty() {
            result.has_wrapper = field
                .options
                .as_ref()
                .is_some_and(|o| wrapper(o, id).is_some());
            result.current_options = field.options;
        }
        result.vdf_paths.push(path);
    }
    result
}
pub fn get_steam_launch_status(app_id: &str, id: &str) -> SteamLaunchStatus {
    let binding = Paths::new()
        .and_then(|p| p.load())
        .ok()
        .and_then(|mut c| c.bindings.remove(id));
    binding
        .as_ref()
        .and_then(steam::bound_root)
        .map(|r| status(&r, app_id, id))
        .unwrap_or_default()
}
fn edit(path: &Path, app: &str, id: &str, command: Option<&str>) -> Result<()> {
    let lock = fs::File::options()
        .create(true)
        .append(true)
        .open(path.with_extension("vdf.xxmi.lock"))?;
    lock.lock().context("Steam settings are busy")?;
    let original = fs::read_to_string(path)?;
    let field = entry(&original, app)?.context("Steam app not found")?;
    let options = field.options.as_deref().unwrap_or_default();
    let backup = path.with_extension("vdf.xxmi.bak");
    let next = if let Some(command) = command {
        inject(options, id, command)
    } else {
        let prior = fs::read_to_string(&backup)
            .ok()
            .and_then(|v| entry(&v, app).ok().flatten())
            .and_then(|e| e.options);
        remove(options, id, prior.as_deref())
    };
    if options == next {
        return Ok(());
    }
    let mut updated = original.clone();
    field.replace(&mut updated, &next);
    ensure!(
        keyvalues_parser::parse(updated.trim_start_matches('\u{feff}')).is_ok()
            && entry(&updated, app)?.and_then(|e| e.options).as_deref() == Some(&next),
        "Invalid Steam configuration, leaving it untouched"
    );
    atomic_write(&backup, original.as_bytes())?;
    ensure!(
        fs::read_to_string(path)? == original,
        "Steam changed localconfig.vdf. Exit Steam and try again"
    );
    atomic_write(path, updated.as_bytes())
}

pub fn bound_app(i: &Install) -> Result<&str> {
    ensure!(i.launcher == Kind::Steam, "Bind a Steam installation first");
    let app = i.app_id.as_deref().context("Missing Steam app ID")?;
    ensure!(app.parse::<u32>().is_ok(), "Invalid Steam app ID");
    Ok(app)
}
fn change(id: &str, command: Option<String>) -> Result<SteamLaunchStatus> {
    importers::get(id)?;
    let c = Paths::new()?.load()?;
    let i = c
        .bindings
        .get(id)
        .context("Bind a Steam installation first")?;
    let app = bound_app(i)?;
    let root = steam::bound_root(i).context("Steam installation not found")?;
    let current = status(&root, app, id);
    // If loginusers.vdf is unavailable, use only the most recently active profile.
    let file = current
        .vdf_paths
        .first()
        .context("No active Steam profile with this game. Run it in Steam first")?;
    edit(file, app, id, command.as_deref())?;
    Ok(status(&root, app, id))
}
pub fn apply_steam_launch_options(id: &str) -> Result<SteamLaunchStatus> {
    change(id, Some(cli_wrap::wrap_command(id)?))
}
pub fn remove_steam_launch_options(id: &str) -> Result<SteamLaunchStatus> {
    change(id, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    const COMMAND: &str = r#"'/home/a b/XXMI'"'"'s.AppImage' --wrap efmi -- %command%"#;
    fn fixture(options: &str) -> String {
        r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "Apps" {
            "1234" { "LaunchOptions" "do not touch" }
            "123" { // keep this comment
                "Other" { "LaunchOptions" "nested" }
                OPTIONS
            }
        } } } } }"#
            .replace("OPTIONS", options)
    }
    #[test]
    fn removal_keeps_quoted_placeholders_and_later_edits() {
        for opts in [r#"env VAR="a b" "%command%" --flag"#, "custom '%command%'"] {
            let wrapped = inject(opts, "efmi", COMMAND);
            assert!(wrapper(&wrapped, "efmi").is_some());
            assert_eq!(remove(&wrapped, "efmi", Some(opts)), opts);
        }
        let edited = "A=1 '/some launcher' --wrap efmi -- gamemoderun %command% --new";
        assert_eq!(
            remove(edited, "efmi", None),
            "A=1 gamemoderun %command% --new"
        );
    }

    #[test]
    fn wrap_round_trip() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("localconfig.vdf");
        for opts in [
            "MANGOHUD=1 gamemoderun %command%",
            "",
            "-arg 1",
            "%command%",
            "env  %command%  -tail",
        ] {
            let original = fixture(&format!(r#""LaunchOptions" "{opts}""#));
            fs::write(&path, &original)?;
            edit(&path, "123", "efmi", Some(COMMAND))?;
            edit(&path, "123", "efmi", Some(COMMAND))?;
            assert_eq!(
                fs::read_to_string(tmp.path().join("localconfig.vdf.xxmi.bak"))?,
                original
            );
            let text = fs::read_to_string(&path)?;
            let new = entry(&text, "123")?.unwrap().options.unwrap();
            assert_eq!(new.matches("--wrap").count(), 1);
            assert!(new.contains(COMMAND));
            if opts.starts_with("MANGOHUD") {
                assert_eq!(new, format!("MANGOHUD=1 gamemoderun {COMMAND}"));
            }
            edit(&path, "123", "wwmi", None)?;
            assert_eq!(fs::read_to_string(&path)?, text);
            edit(&path, "123", "efmi", None)?;
            assert_eq!(fs::read_to_string(&path)?, original);
        }
        Ok(())
    }
    #[test]
    fn selects_active_account_and_adds_missing_key() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        fs::create_dir(root.join("config"))?;
        fs::write(
            root.join("config/loginusers.vdf"),
            r#""users" { "76561197960265730" { "MostRecent" "1" } }"#,
        )?;
        for uid in [1, 2] {
            let dir = root.join(format!("userdata/{uid}/config"));
            fs::create_dir_all(&dir)?;
            fs::write(dir.join("localconfig.vdf"), fixture(""))?;
        }
        let path = root.join("userdata/2/config/localconfig.vdf");
        assert_eq!(active_files(root), std::slice::from_ref(&path));
        assert!(status(root, "999", "efmi").vdf_paths.is_empty());
        edit(&path, "123", "efmi", Some(COMMAND))?;
        assert!(status(root, "123", "efmi").has_wrapper);
        edit(&path, "123", "efmi", None)?;
        assert_eq!(
            status(root, "123", "efmi").current_options.as_deref(),
            Some("")
        );
        Ok(())
    }
}
