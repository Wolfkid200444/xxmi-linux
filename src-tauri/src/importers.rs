use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Copy, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Auto,
    Hook,
    Inject,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Importer {
    pub id: &'static str,
    pub name: &'static str,
    pub repo: &'static str,
    pub target: &'static str,
    pub default_mode: Mode,
    pub dx11_args: &'static [&'static str],
    pub steam_id: Option<&'static str>,
}
pub const IMPORTERS: &[Importer] = &[
    Importer {
        id: "gimi",
        name: "Genshin Impact",
        repo: "SpectrumQT/GIMI-Package",
        target: "GenshinImpact.exe",
        default_mode: Mode::Hook,
        dx11_args: &[],
        steam_id: None,
    },
    Importer {
        id: "srmi",
        name: "Honkai: Star Rail",
        repo: "SpectrumQT/SRMI-Package",
        target: "StarRail.exe",
        default_mode: Mode::Hook,
        dx11_args: &[],
        steam_id: None,
    },
    Importer {
        id: "wwmi",
        name: "Wuthering Waves",
        repo: "SpectrumQT/WWMI-Package",
        target: "Client-Win64-Shipping.exe",
        default_mode: Mode::Inject,
        dx11_args: &["-dx11", "-krqlv=hd"],
        steam_id: Some("3513350"),
    },
    Importer {
        id: "zzmi",
        name: "Zenless Zone Zero",
        repo: "SpectrumQT/ZZMI-Package",
        target: "ZenlessZoneZero.exe",
        default_mode: Mode::Hook,
        dx11_args: &["-use-d3d11"],
        steam_id: None,
    },
    Importer {
        id: "himi",
        name: "Honkai Impact 3rd",
        repo: "SpectrumQT/HIMI-Package",
        target: "BH3.exe",
        default_mode: Mode::Hook,
        dx11_args: &[],
        steam_id: Some("1671200"),
    },
    Importer {
        id: "efmi",
        name: "Arknights: Endfield",
        repo: "SpectrumQT/EFMI-Package",
        target: "Endfield.exe",
        default_mode: Mode::Inject,
        dx11_args: &["-force-d3d11"],
        steam_id: None,
    },
];
pub const SHARED: [(&str, &str); 2] = [
    ("3dmloader", "TwintailTeam/3dmloader-Package"),
    ("xxmi-libs", "SpectrumQT/XXMI-Libs-Package"),
];

pub fn get(id: &str) -> Result<&'static Importer> {
    if let Some(i) = IMPORTERS.iter().find(|i| i.id == id) {
        Ok(i)
    } else {
        bail!("Unknown importer {id}. Choose gimi, srmi, wwmi, zzmi, himi or efmi")
    }
}
pub fn packages() -> impl Iterator<Item = (&'static str, &'static str)> {
    SHARED
        .into_iter()
        .chain(IMPORTERS.iter().map(|i| (i.id, i.repo)))
}
