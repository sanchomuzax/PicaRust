//! A társítások lemezolvasójának tesztjei (#332). Az elvárt értékek a PicasaPy futtatásából
//! valók (`tests/megnyitas_ezzel_lemez_meres.py`).

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use super::{ini, tipussorok, Helyek, Ini, LemezForras};
use crate::megnyitas_ezzel::{Kep, Kornyezet, Rendszer};
use crate::megnyitas_ezzel_felulet::probamappa::Probamappa;
use crate::megnyitas_ezzel_felulet::Forras;

include!("../tests/data/megnyitas_ezzel_lemez_meres.rs");

fn szotar(parok: Parok) -> BTreeMap<String, String> {
    parok
        .iter()
        .map(|&(kulcs, ertek)| (kulcs.to_owned(), ertek.to_owned()))
        .collect()
}

#[test]
fn a_tarsitasi_fajlt_ugy_olvassa_mint_a_picasapy() {
    for &(nev, tartalom, vart) in INI_ESETEK {
        let vart: Option<Ini> = vart.map(|szakaszok| {
            szakaszok
                .iter()
                .map(|&(szakasz, parok)| (szakasz.to_owned(), szotar(parok)))
                .collect()
        });
        assert_eq!(ini(tartalom), vart, "{nev}");
    }
}

#[test]
fn a_mime_types_sorait_a_python_szerint_veszi_fel() {
    for &(nev, tartalom, vart) in TIPUSTABLA_ESETEK {
        let kapott: BTreeMap<String, String> = tipussorok(tartalom).into_iter().collect();
        assert_eq!(kapott, szotar(vart), "{nev}");
    }
}

#[test]
fn a_teljes_xdg_fan_a_picasapy_programlistaja_all_elo() -> Result<(), String> {
    let mappa = Probamappa::uj("fa")?;
    let io = |hiba: std::io::Error| hiba.to_string();
    let gyoker = mappa.ut();
    for &(ut, tartalom) in FA_FAJLOK {
        let cel = gyoker.join(ut);
        if ut.ends_with('/') {
            std::fs::create_dir_all(&cel).map_err(io)?;
        } else {
            std::fs::create_dir_all(cel.parent().ok_or("nincs szülő")?).map_err(io)?;
            std::fs::write(&cel, tartalom).map_err(io)?;
        }
    }
    let olvaso = LemezForras {
        helyek: Helyek {
            konfig: vec![gyoker.join("ks"), gyoker.join("kr1"), gyoker.join("kr2")],
            adat: vec![gyoker.join("as"), gyoker.join("ar1"), gyoker.join("ar2")],
            tipustablak: vec![gyoker.join("nincs.types"), gyoker.join("mime.types")],
        },
        nyelv: FA_NYELV.into(),
        regiszter: |_| None,
    };
    for &(kep, vart) in FA_EREDMENYEK {
        let ut = gyoker.join(kep);
        let t = olvaso.olvas(&ut);
        let kornyezet = Kornyezet {
            rendszer: Rendszer::Egyeb,
            tipusok: &t.tipusok,
            programok: &t.programok,
            nyelv: &t.nyelv,
        };
        let programok = kornyezet.programok_a_kephez(Kep {
            ut: &ut,
            elerheto: true,
        });
        let kapott: Vec<(&str, &str, &str)> = programok
            .iter()
            .map(|p| (p.azonosito.as_str(), p.nev.as_str(), p.exec.as_str()))
            .collect();
        assert_eq!(kapott, vart, "{kep}");
    }
    Ok(())
}

#[test]
fn elerheto_a_meglevo_fajl_es_a_halozati_utvonal() -> Result<(), String> {
    let mappa = Probamappa::uj("elerheto")?;
    let fajl = mappa.ut().join("kép.jpg");
    std::fs::write(&fajl, b"x").map_err(|hiba| hiba.to_string())?;
    let olvaso = LemezForras {
        helyek: Helyek::default(),
        nyelv: String::new(),
        regiszter: |_| None,
    };
    assert!(olvaso.olvas(&fajl).elerheto);
    assert!(!olvaso.olvas(&mappa.ut().join("nincs.jpg")).elerheto);
    assert!(!olvaso.olvas(mappa.ut()).elerheto, "a mappa nem fájl");
    // a hálózati úton a PicasaPy nem vár a fájlra
    for halozati in [r"\\szerver\megosztas\k.jpg", "//szerver/megosztas/k.jpg"] {
        assert!(
            olvaso.olvas(&PathBuf::from(halozati)).elerheto,
            "{halozati}"
        );
    }
    Ok(())
}

fn kornyezeti<'a>(valtozok: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
    move |nev| {
        valtozok
            .iter()
            .find(|(n, _)| *n == nev)
            .map(|(_, ertek)| OsString::from(ertek))
    }
}

fn utak(utak: &[&str]) -> Vec<PathBuf> {
    utak.iter().map(PathBuf::from).collect()
}

#[test]
fn a_konyvtarak_a_picasapy_xdg_rendje_szerint_allnak_ossze() {
    let helyek = Helyek::kornyezetbol(kornyezeti(&[
        ("HOME", "/o"),
        ("XDG_CONFIG_HOME", "/ks"),
        ("XDG_CONFIG_DIRS", "/kr1::/kr2:"),
        ("XDG_DATA_HOME", "/as"),
        ("XDG_DATA_DIRS", "/ar1:/ar2"),
    ]));
    assert_eq!(helyek.konfig, utak(&["/ks", "/kr1", "/kr2"]));
    assert_eq!(helyek.adat, utak(&["/as", "/ar1", "/ar2"]));
    // üres vagy hiányzó változónál az alapértékek
    let alap = Helyek::kornyezetbol(kornyezeti(&[("HOME", "/o"), ("XDG_DATA_DIRS", "")]));
    assert_eq!(
        alap.konfig,
        [PathBuf::from("/o").join(".config"), "/etc/xdg".into()]
    );
    assert_eq!(
        alap.adat,
        [
            PathBuf::from("/o").join(".local").join("share"),
            "/usr/local/share".into(),
            "/usr/share".into()
        ]
    );
    // a Python `mimetypes.knownfiles` listájának eleje, ugyanebben a sorrendben
    assert_eq!(
        alap.tipustablak.first(),
        Some(&PathBuf::from("/etc/mime.types"))
    );
}

/// A regisztráció kivonata a `.jpg` kiterjesztésre: egy program az `OpenWithList` forrásból.
const JPG_KIVONAT: &str = concat!(
    "K\tHKCR\\.jpg\\OpenWithList\n",
    "S\tpaint.exe\n",
    "K\tHKCR\\Applications\\paint.exe\\shell\\open\\command\n",
    "V\t\tC:\\Windows\\mspaint.exe \"%1\"\n",
);

fn jpg_regiszter(kiterjesztes: &str) -> Option<String> {
    (kiterjesztes == ".jpg").then(|| JPG_KIVONAT.to_owned())
}

#[test]
fn a_regisztralt_programok_a_kep_kiterjesztese_szerint_kerulnek_a_listaba() {
    let olvaso = LemezForras {
        helyek: Helyek::default(),
        nyelv: String::new(),
        regiszter: jpg_regiszter,
    };
    let regisztralt = |ut: &str| olvaso.olvas(&PathBuf::from(ut)).programok.regisztralt;

    let kapott = regisztralt("/k/kep.jpg");
    assert_eq!(kapott.len(), 1);
    assert_eq!(kapott[0].azonosito, r"Applications\paint.exe");
    assert_eq!(kapott[0].nev, "paint");
    assert_eq!(kapott[0].exec, r#"C:\Windows\mspaint.exe "%1""#);

    // más kiterjesztésre, kiterjesztés nélkülire és rejtett fájlra nincs lekérdezés eredménye
    for ut in ["/k/kep.png", "/k/kep", "/k/.jpg", "/k/kep."] {
        assert!(regisztralt(ut).is_empty(), "{ut}");
    }
}

#[test]
fn a_sikertelen_lekerdezes_ures_listat_ad() {
    let olvaso = LemezForras {
        helyek: Helyek::default(),
        nyelv: String::new(),
        regiszter: |_| None,
    };
    assert!(olvaso
        .olvas(&PathBuf::from("/k/kep.jpg"))
        .programok
        .regisztralt
        .is_empty());
}
