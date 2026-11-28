//! A PicasaPy 0740144f állapotának kanonikus effektnevei és paraméterkorlátai.
//!
//! Forrás: `src/picasapy/ini/filter_registry.py`, `CANONICAL_FILTER_NAMES`
//! és `MAX_PARAM_COUNTS`, a `0740144f550d87ebb29e5e62cfdb70683f141ad2`
//! commitból. Ahol a PicasaPy nem ellenőriz paraméterszámot, az effekt nincs
//! benne a második táblában.

/// A PicasaPy `filter_registry.py` `_LEGACY_ALIAS_BY_CASEFOLD` listájából.
/// A `desat` örökölt olvasói alias, külön kezelendő a 84 kanonikus névtől.
pub(crate) const OROKOLT_ALIASOK: &[&str] = &["desat"];

pub(crate) const KANONIKUS_EFFEKTEK: &[&str] = &[
    "save",
    "crop64",
    "crop",
    "redeye",
    "retouch",
    "picnik",
    "rot",
    "debug",
    "triple",
    "triple2",
    "triple3",
    "finetune",
    "finetune2",
    "colorfix",
    "autobacklight",
    "autolight",
    "autocolor",
    "bw",
    "enhance",
    "warm",
    "grain",
    "grain2",
    "sepia",
    "unsharp",
    "unsharp2",
    "autocontrast",
    "tilt",
    "rainbow",
    "radblur",
    "radsat",
    "linblur",
    "ansel",
    "tint",
    "dir_tint",
    "radtint",
    "glow",
    "glow2",
    "sat",
    "colortemp",
    "shadow",
    "blur",
    "contrast",
    "gamma",
    "backlight",
    "fill",
    "whitept",
    "dir_sat",
    "dir_brite",
    "dir_sharp",
    "focalpixelate",
    "Boost",
    "Border",
    "Cinemascope",
    "Comicize",
    "CrossProcess",
    "DropShadow",
    "PicnikFocalPixelate",
    "FocalZoom",
    "PicnikGrain",
    "HDR",
    "HeatMap",
    "Holga",
    "Invert",
    "IR",
    "LocalContrast",
    "Lomo",
    "Matte",
    "MuseumMatte",
    "Neon",
    "NightVision",
    "Orton",
    "PencilSketch",
    "Pixelate",
    "Polaroid",
    "QuantizePalette",
    "ReanimatedEyeColor",
    "RoundedEdges",
    "Sixties",
    "Soften",
    "PicnikTint",
    "TwoTone",
    "Vignette",
    "moviestart",
    "movieend",
];

pub(crate) const PARAMETER_SZAMOK: &[(&str, usize)] = &[
    ("finetune2", 5),
    ("radblur", 4),
    ("dir_tint", 5),
    ("radtint", 4),
    ("glow2", 2),
    ("tint", 2),
    ("ansel", 1),
    ("grain2", 0),
    ("sepia", 0),
    ("Vignette", 4),
    ("MuseumMatte", 4),
    ("TwoTone", 5),
    ("Holga", 3),
    ("QuantizePalette", 3),
    ("Sixties", 3),
    ("Border", 6),
    ("DropShadow", 6),
    ("Cinemascope", 1),
    ("FocalZoom", 6),
    ("Boost", 1),
    ("Soften", 2),
    ("Pixelate", 3),
    ("PencilSketch", 3),
    ("Neon", 2),
    ("Comicize", 3),
    ("Polaroid", 2),
    ("IR", 1),
    ("Lomo", 2),
    ("HDR", 3),
    ("Orton", 3),
    ("HeatMap", 2),
    ("CrossProcess", 1),
    ("Invert", 0),
    ("NightVision", 3),
    ("debug", 3),
    ("triple", 3),
    ("triple2", 3),
    ("triple3", 3),
    ("finetune", 5),
    ("unsharp", 1),
    ("unsharp2", 1),
    ("tilt", 2),
    ("rainbow", 1),
    ("radsat", 4),
    ("linblur", 3),
    ("glow", 2),
    ("sat", 1),
    ("colortemp", 2),
    ("shadow", 3),
    ("blur", 1),
    ("contrast", 1),
    ("gamma", 1),
    ("backlight", 1),
    ("fill", 1),
    ("dir_sat", 2),
    ("dir_brite", 2),
    ("dir_sharp", 2),
    ("focalpixelate", 6),
    ("LocalContrast", 2),
    ("Matte", 4),
    ("RoundedEdges", 2),
    ("PicnikGrain", 2),
    ("autobacklight", 0),
    ("autolight", 0),
    ("autocolor", 0),
    ("autocontrast", 0),
    ("bw", 0),
    ("enhance", 0),
    ("warm", 0),
    ("grain", 0),
    ("moviestart", 0),
    ("movieend", 0),
];

#[cfg(test)]
mod tesztek {
    use super::{KANONIKUS_EFFEKTEK, OROKOLT_ALIASOK, PARAMETER_SZAMOK};
    use std::collections::HashSet;

    #[test]
    fn kanonikus_adatok_nem_uresek_es_nincsenek_lancelvalasztoik() {
        assert_eq!(KANONIKUS_EFFEKTEK.len(), 84);
        assert_eq!(PARAMETER_SZAMOK.len(), 72);
        assert!(!KANONIKUS_EFFEKTEK.is_empty());
        assert_eq!(OROKOLT_ALIASOK, &["desat"]);

        for nev in KANONIKUS_EFFEKTEK {
            assert!(!nev.is_empty());
            assert!(nev.chars().all(|karakter| !";=,".contains(karakter)));
        }
        for (nev, _) in PARAMETER_SZAMOK {
            assert!(KANONIKUS_EFFEKTEK.contains(nev));
        }
    }

    #[test]
    fn kanonikus_lista_es_parametertabla_egyedi_neveket_tartalmaz() {
        let mut kanonikus_nevek = HashSet::new();
        for nev in KANONIKUS_EFFEKTEK {
            assert!(
                kanonikus_nevek.insert(*nev),
                "Ismétlődő kanonikus név: {nev}"
            );
        }

        let mut tabla_nevek = HashSet::new();
        for (nev, _) in PARAMETER_SZAMOK {
            assert!(
                tabla_nevek.insert(*nev),
                "Ismétlődő paramétertábla-név: {nev}"
            );
        }
    }
}
