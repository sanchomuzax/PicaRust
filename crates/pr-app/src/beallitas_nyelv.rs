//! A kezelőfelület nyelvbeállításának értelmezése (PicasaPy `language_controller.py`, #874).

/// A PicasaPy `SUPPORTED_LANGUAGES` listája a `langnames.xml` sorrendjében.
const TAMOGATOTT_NYELVEK: [&str; 41] = [
    "ar", "fa", "iw", "id", "ca", "da", "de", "enUK", "en", "es", "fr", "hr", "it", "lv", "lt",
    "hu", "nl", "no", "pl", "pt", "pt-BR", "ro", "sk", "sl", "fi", "sv", "fil", "vi", "tr", "cs",
    "el", "ru", "sr", "uk", "bg", "hi", "th", "zh-CN", "zh-TW", "ja", "ko",
];

/// A „rendszer szerinti” választás álkódja.
const RENDSZER_NYELV: &str = "system";

/// Nyelvkód vagy területi beállítás (`hu_HU`, `sr-Latn-RS`) a támogatott kódra (PicasaPy `_normalise_language`).
fn nyelvkod(ertek: &str) -> Option<&'static str> {
    let normalt = ertek.trim().replace('-', "_").to_lowercase();
    let keres = |keresett: &str| {
        TAMOGATOTT_NYELVEK
            .iter()
            .copied()
            .find(|kod| kod.replace('-', "_").to_lowercase() == keresett)
    };
    if let Some(kod) = keres(&normalt) {
        return Some(kod);
    }
    let reszek: Vec<&str> = normalt.split('_').collect();
    let nyelv = reszek.first().copied().unwrap_or_default();
    // a PicasaPy a második részt veszi területnek, írásrendszernél is (`zh_Hans_CN`)
    let regio = reszek.get(1).copied().unwrap_or_default();
    match (nyelv, regio) {
        ("he" | "iw", _) => Some("iw"),
        ("en", "gb" | "uk") => Some("enUK"),
        ("en", _) => Some("en"),
        ("pt", "br") => Some("pt-BR"),
        ("pt", _) => Some("pt"),
        ("zh", "cn" | "sg") => Some("zh-CN"),
        ("zh", "tw" | "hk" | "mo") => Some("zh-TW"),
        ("zh", _) => None,
        _ => keres(nyelv),
    }
}

/// A következő indításra kért választás, annak híján az érvényes nyelv; a PicaRust felülete
/// magyar, ezért tárolt érték nélkül az.
pub(crate) fn megjelenitett_nyelv(varakozo: Option<&str>, ervenyes: Option<&str>) -> String {
    varakozo
        .and_then(|ertek| {
            if ertek.trim() == RENDSZER_NYELV {
                Some(RENDSZER_NYELV)
            } else {
                nyelvkod(ertek)
            }
        })
        .or_else(|| ervenyes.and_then(nyelvkod))
        .unwrap_or("hu")
        .to_owned()
}

/// A rendszer-tétel utótagja, pl. `hu-HU` vagy írásrendszeres nyelvnél (`sr-Latn-RS`) `sr-RS`
/// (PicasaPy `format_system_suffix`).
fn utotag_teruletbol(terulet: &str) -> String {
    let alap = terulet.split(['.', '@']).next().unwrap_or_default();
    let reszek: Vec<&str> = alap.split(['_', '-']).collect();
    let betus = |szoveg: &str| szoveg.chars().all(|c| c.is_ascii_alphabetic());
    let nyelv = reszek.first().copied().unwrap_or_default().to_lowercase();
    let masodik = reszek.get(1).copied().unwrap_or_default();
    // BCP-47 írásrendszer (pl. Latn, Cyrl, Hans) átugrása a 3. részen álló országkódért
    let orszag_nyers = if reszek.len() >= 3 && masodik.len() == 4 && betus(masodik) {
        reszek[2]
    } else {
        masodik
    };
    let orszag = orszag_nyers.to_uppercase();
    let nyelv = if nyelv.len() < 2 || !betus(&nyelv) {
        "en".to_owned()
    } else {
        nyelv
    };
    let orszag = if orszag.is_empty() || orszag.len() > 3 || !betus(&orszag) {
        "US".to_owned()
    } else {
        orszag
    };
    if nyelv.ends_with(&orszag) {
        nyelv
    } else {
        format!("{nyelv}-{orszag}")
    }
}

#[cfg(windows)]
fn rendszer_terulet() -> String {
    const PARANCS: &str = "[Globalization.CultureInfo]::CurrentCulture.Name";
    crate::elso_inditas::meghajtok::powershell_kimenet(PARANCS)
        .map(|kimenet| String::from_utf8_lossy(&kimenet).trim().to_owned())
        .unwrap_or_default()
}

#[cfg(not(windows))]
fn rendszer_terulet() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|valtozo| std::env::var(valtozo).ok())
        .find(|ertek| !ertek.trim().is_empty())
        .unwrap_or_default()
}

/// A gép területi beállításának utótagja; háttérszálon hívandó.
pub(crate) fn rendszer_utotag() -> String {
    utotag_teruletbol(&rendszer_terulet())
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn a_beallitasok_nyelvkodja_a_picasapy_szabalya_szerint_all_elo() {
        for (ertek, vart) in [
            ("hu_HU", Some("hu")),
            ("en_GB", Some("enUK")),
            ("en-US", Some("en")),
            ("pt_BR", Some("pt-BR")),
            ("zh_TW", Some("zh-TW")),
            ("he", Some("iw")),
            ("zh", None),
            ("xx", None),
        ] {
            assert_eq!(nyelvkod(ertek), vart, "{ertek}");
        }
        assert_eq!(megjelenitett_nyelv(Some("system"), Some("hu")), "system");
        assert_eq!(megjelenitett_nyelv(Some("xx"), Some("de")), "de");
        assert_eq!(megjelenitett_nyelv(None, None), "hu");
    }

    #[test]
    fn a_beallitasok_rendszer_utotagja_a_picasapy_alakja() {
        for (terulet, vart) in [
            ("hu_HU.UTF-8", "hu-HU"),
            ("en_GB@euro", "en-GB"),
            ("sr-Latn-RS", "sr-RS"),
            ("sr-Cyrl-RS", "sr-RS"),
            ("zh-Hans-CN", "zh-CN"),
            ("sr-Latn", "sr-US"),
            ("de", "de-US"),
            ("C", "en-US"),
            ("", "en-US"),
        ] {
            assert_eq!(utotag_teruletbol(terulet), vart, "{terulet}");
        }
    }

    #[test]
    fn az_irasrendszeres_kodot_a_picasapy_szerint_ertelmezi_874() {
        for (ertek, vart) in [
            ("zh-Hans-CN", None),
            ("zh-Hant-TW", None),
            ("zh_Hans", None),
            ("zh-CN", Some("zh-CN")),
            ("sr-Latn-RS", Some("sr")),
            ("en-Latn-GB", Some("en")),
            ("pt-Latn-BR", Some("pt")),
        ] {
            assert_eq!(nyelvkod(ertek), vart, "{ertek}");
        }
    }
}
