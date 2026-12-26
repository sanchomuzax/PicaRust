//! A Poszter papírméretei (#929): a PicasaPy a rendszer területi mértékegysége
//! szerint kínál metrikus vagy angolszász párt (Qt `measurementSystem`).

/// A metrikus területen kínált két méret, a tárolt kulcsokkal.
const METRIKUS: [&str; 2] = ["10x15", "20x25"];
/// Az angolszász területen kínált két méret.
const ANGOLSZASZ: [&str; 2] = ["4x6", "8.5x11"];
/// A futtatott PicasaPy angolszász területei.
const ANGOLSZASZ_TERULETEK: [&str; 3] = ["US", "UM", "GB"];

/// A környezetből: az `LC_ALL` az első, majd az `LC_MEASUREMENT` és a `LANG`.
fn kornyezetbol(ertek: impl Fn(&str) -> Option<String>) -> [&'static str; 2] {
    let nyelv = ["LC_ALL", "LC_MEASUREMENT", "LANG"]
        .iter()
        .find_map(|kulcs| ertek(kulcs).filter(|v| !v.is_empty()))
        .unwrap_or_default();
    // az "en_US.UTF-8" területe "US"
    let alap = nyelv.split(['.', '@']).next().unwrap_or_default();
    let terulet = alap.rsplit(['_', '-']).next().unwrap_or_default();
    if ANGOLSZASZ_TERULETEK.contains(&terulet) {
        ANGOLSZASZ
    } else {
        METRIKUS
    }
}

/// A Windows `iMeasure` értéke a `reg query` kimenetéből: 1 angolszász, 0 metrikus.
#[cfg(any(windows, test))]
fn registrybol(kimenet: &str) -> Option<[&'static str; 2]> {
    let sor = kimenet
        .lines()
        .find(|sor| sor.trim_start().starts_with("iMeasure"))?;
    match sor.split_whitespace().last()? {
        "1" => Some(ANGOLSZASZ),
        "0" => Some(METRIKUS),
        _ => None,
    }
}

/// A környezet szerinti pár, lemez és folyamatindítás nélkül.
pub(crate) fn gyors() -> [&'static str; 2] {
    kornyezetbol(|kulcs| std::env::var(kulcs).ok())
}

/// A rendszer beállítása, csak háttérszálról: Windowson a rendszerleíró
/// adatbázis mértékegysége, máshol a környezet.
pub(crate) fn rendszer() -> [&'static str; 2] {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let valasz = std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Control Panel\International",
                "/v",
                "iMeasure",
            ])
            // ablak nélkül (CREATE_NO_WINDOW)
            .creation_flags(0x0800_0000)
            .output();
        let keszlet = valasz
            .ok()
            .and_then(|valasz| registrybol(&String::from_utf8_lossy(&valasz.stdout)));
        if let Some(keszlet) = keszlet {
            return keszlet;
        }
    }
    gyors()
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn keszlet(parok: &[(&str, &str)]) -> [&'static str; 2] {
        kornyezetbol(|kulcs| {
            parok
                .iter()
                .find(|(k, _)| *k == kulcs)
                .map(|(_, v)| (*v).to_owned())
        })
    }

    #[test]
    fn a_teruletbol_a_picasapy_keszlete() {
        for nyelv in ["en_US.UTF-8", "en_GB.UTF-8", "en_UM", "es-US@euro"] {
            assert_eq!(keszlet(&[("LANG", nyelv)]), ANGOLSZASZ, "{nyelv}");
        }
        for nyelv in ["hu_HU.UTF-8", "en_LR.UTF-8", "my_MM", "en_CA", "C", ""] {
            assert_eq!(keszlet(&[("LANG", nyelv)]), METRIKUS, "{nyelv}");
        }
    }

    #[test]
    fn az_lc_all_az_elso_utana_a_mertekegyseg() {
        let mind = [
            ("LANG", "hu_HU"),
            ("LC_MEASUREMENT", "hu_HU"),
            ("LC_ALL", "en_US"),
        ];
        assert_eq!(keszlet(&mind), ANGOLSZASZ);
        let ketto = [("LANG", "hu_HU"), ("LC_MEASUREMENT", "en_US")];
        assert_eq!(keszlet(&ketto), ANGOLSZASZ);
        let ures = [("LANG", "en_US"), ("LC_ALL", "")];
        assert_eq!(keszlet(&ures), ANGOLSZASZ);
    }

    #[test]
    fn a_windows_mertekegysege_a_reg_kimenetebol() {
        let kimenet = |ertek: &str| {
            format!(
                "\r\nHKEY_CURRENT_USER\\Control Panel\\International\r\n    iMeasure    REG_SZ    {ertek}\r\n"
            )
        };
        assert_eq!(registrybol(&kimenet("1")), Some(ANGOLSZASZ));
        assert_eq!(registrybol(&kimenet("0")), Some(METRIKUS));
        assert_eq!(registrybol("ERROR: nincs ilyen kulcs"), None);
    }
}
