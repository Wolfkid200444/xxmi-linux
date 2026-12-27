use crate::config::{atomic_write, Settings};
use anyhow::{Context, Result};
use std::{fs, path::Path};

fn header(line: &str) -> Option<&str> {
    let line = line.trim_start().strip_prefix('[')?;
    let (section, rest) = line.split_once(']')?;
    let rest = rest.trim();
    (rest.is_empty() || rest.starts_with([';', '#'])).then(|| section.trim())
}

// Keep the original bytes outside active value spans, including mixed line endings.
fn set(text: &str, section: &str, key: &str, value: &str) -> String {
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = String::new();
    let mut active = false;
    let mut found = false;
    let mut insert = None;
    for line in text.split_inclusive('\n') {
        if let Some(name) = header(line) {
            active = name.eq_ignore_ascii_case(section);
            if active {
                insert = Some(out.len() + line.len());
            }
        } else if active {
            if let Some((lhs, rhs)) = line.split_once('=') {
                if lhs.trim().eq_ignore_ascii_case(key) {
                    let raw = rhs.split([';', '#', '\r', '\n']).next().unwrap();
                    let start = lhs.len() + 1 + raw.len() - raw.trim_start().len();
                    out.push_str(&line[..start]);
                    out.push_str(value);
                    out.push_str(&line[start + raw.trim().len()..]);
                    found = true;
                    continue;
                }
            }
        }
        out.push_str(line)
    }
    if !found {
        let entry = format!("{key} = {value}");
        if let Some(pos) = insert {
            if out[..pos].ends_with('\n') {
                out.insert_str(pos, &format!("{entry}{eol}"))
            } else {
                out.push_str(&format!("{eol}{entry}"))
            }
        } else {
            let trailing = out.ends_with('\n') || out.is_empty();
            if !trailing {
                out.push_str(eol)
            }
            out.push_str(&format!("[{section}]{eol}{entry}"));
            if trailing {
                out.push_str(eol)
            }
        }
    }
    out
}
pub fn patch(text: &str, s: &Settings) -> String {
    let body = text.trim_start_matches('\u{feff}');
    let mut out = set(body, "Loader", "loader", "3dmloader.exe");
    out = set(&out, "Hunting", "hunting", &s.hunting.to_string());
    out = set(
        &out,
        "Logging",
        "show_warnings",
        if s.show_warnings { "1" } else { "0" },
    );
    out = set(
        &out,
        "Rendering",
        "cache_shaders",
        if s.cache_shaders { "1" } else { "0" },
    );
    format!("{}{out}", &text[..text.len() - body.len()])
}
pub fn apply(dir: &Path, s: &Settings) -> Result<()> {
    let path = dir.join("d3dx.ini");
    let text = fs::read_to_string(&path)
        .with_context(|| format!("Can't read {}. Install the importer first", path.display()))?;
    let updated = patch(&text, s);
    if updated != text {
        atomic_write(&path, updated.as_bytes())?
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_comments_format_bom_and_repeated_keys() {
        let text="\u{feff}[LOADER] ; hello\r\n; loader = old\r\n Loader\t=  old.exe  ; note\r\n[Other]\nloader = same\n[Hunting]\nhunting=2\nhunting=1\n[Logging]\nshow_warnings=0 # test\n[Rendering]\ncache_shaders = 0";
        let out = patch(text, &Settings::default());
        assert_eq!(
            out,
            text.replace("old.exe", "3dmloader.exe")
                .replace("hunting=2", "hunting=0")
                .replace("hunting=1", "hunting=0")
                .replace("warnings=0", "warnings=1")
                .replace("shaders = 0", "shaders = 1")
        );
    }
    #[test]
    fn adds_missing_settings_once() {
        let out = patch("[Loader]\r\ntarget = game.exe\r\n", &Settings::default());
        assert!(out.contains("loader = 3dmloader.exe\r\n"));
        assert!(out.ends_with("[Rendering]\r\ncache_shaders = 1\r\n"));
        assert_eq!(out, patch(&out, &Settings::default()));
    }
}
