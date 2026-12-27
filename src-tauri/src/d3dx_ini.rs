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
pub(crate) fn set(text: &str, section: &str, key: &str, value: &str) -> String {
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = String::new();
    let mut active = false;
    let mut found = false;
    let mut insert = None;
    for line in text.split_inclusive('\n') {
        if let Some(name) = header(line.trim_start_matches('\u{feff}')) {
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
pub fn patch(text: &str, id: &str, s: &Settings) -> String {
    if !s.overwrite_ini {
        return text.into();
    }
    let flag = |v| if v { "1" } else { "0" };
    let mut out = set(text, "Loader", "loader", "3dmloader.exe");
    out = set(&out, "Loader", "delay", &s.init_delay.to_string());
    // WWMI requires a nonzero DLL initialization delay even with no loader delay.
    let delay = if id == "wwmi" && s.init_delay == 0 {
        500
    } else {
        s.init_delay
    };
    out = set(
        &out,
        "System",
        "dll_initialization_delay",
        &delay.to_string(),
    );
    out = set(&out, "Hunting", "hunting", &s.hunting.to_string());
    out = set(
        &out,
        "Hunting",
        "marking_actions",
        if s.dump_shaders {
            "clipboard hlsl asm regex"
        } else {
            "clipboard"
        },
    );
    // Legacy showWarnings is the positive form of the same XXMI switch.
    out = set(
        &out,
        "Logging",
        "show_warnings",
        flag(s.show_warnings || !s.mute_warnings),
    );
    out = set(&out, "Logging", "mute_warnings", flag(s.mute_warnings));
    if s.enforce_rendering {
        for (key, enabled) in [
            ("texture_hash", id == "wwmi"),
            ("track_texture_updates", id == "wwmi"),
            ("track_region_hashes", id == "efmi"),
            ("allow_buffer_resize", id != "efmi"),
        ] {
            out = set(&out, "Rendering", key, flag(enabled));
        }
        if matches!(id, "srmi" | "efmi") {
            out = set(&out, "Rendering", "track_implicit_index_buffers", "1");
        }
    }
    set(&out, "Rendering", "cache_shaders", flag(s.cache_shaders))
}
pub fn apply(dir: &Path, id: &str, s: &Settings) -> Result<()> {
    if !s.overwrite_ini {
        return Ok(());
    }
    let path = dir.join("d3dx.ini");
    let text = fs::read_to_string(&path)
        .with_context(|| format!("Can't read {}. Install the importer first", path.display()))?;
    let updated = patch(&text, id, s);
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
        let text="\u{feff}[LOADER] ; hello\r\n; loader = old\r\n Loader\t=  old.exe  ; note\r\n[Other]\nloader = same\n[Hunting]\nhunting=2\nhunting=1\n[Logging]\nshow_warnings=1 # test\n[Rendering]\ncache_shaders = 0";
        let out = set(text, "Loader", "loader", "3dmloader.exe");
        let out = set(&out, "Hunting", "hunting", "0");
        let out = set(&out, "Logging", "show_warnings", "0");
        let out = set(&out, "Rendering", "cache_shaders", "1");
        assert_eq!(
            out,
            text.replace("old.exe", "3dmloader.exe")
                .replace("hunting=2", "hunting=0")
                .replace("hunting=1", "hunting=0")
                .replace("warnings=1", "warnings=0")
                .replace("shaders = 0", "shaders = 1")
        );
    }
    #[test]
    fn importer_keys_and_overrides() {
        let mut s = Settings {
            init_delay: 350,
            dump_shaders: true,
            ..Default::default()
        };
        let out = patch("[Loader]\r\ntarget = game.exe\r\n", "wwmi", &s);
        for entry in [
            "loader = 3dmloader.exe",
            "delay = 350",
            "dll_initialization_delay = 350",
            "marking_actions = clipboard hlsl asm regex",
            "show_warnings = 0",
            "mute_warnings = 1",
            "texture_hash = 1",
            "track_texture_updates = 1",
            "cache_shaders = 1",
        ] {
            assert!(out.contains(&format!("{entry}\r\n")), "{entry}");
        }
        assert_eq!(out, patch(&out, "wwmi", &s));
        s.mute_warnings = false;
        s.dump_shaders = false;
        let zz = patch(&out, "zzmi", &s);
        assert!(zz.contains("texture_hash = 0") && zz.contains("show_warnings = 1"));
        assert!(!zz.contains("clipboard hlsl"));
        let ef = patch(&zz, "efmi", &s);
        assert!(
            ef.contains("track_implicit_index_buffers = 1")
                && ef.contains("allow_buffer_resize = 0")
        );
        s.enforce_rendering = false;
        assert_eq!(ef, patch(&ef, "wwmi", &s));
        s.overwrite_ini = false;
        assert_eq!("untouched", patch("untouched", "wwmi", &s));
        apply(tempfile::tempdir().unwrap().path(), "wwmi", &s).unwrap();
    }
}
