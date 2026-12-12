//! A „Megnyitás ezzel” modell (#332) viselkedése, és hogy nem indít programot és nem ír lemezre.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::{
    AlmenuSor, DesktopFajl, Hiba, Kep, Kornyezet, MimeApps, Parancs, Program, Programlista,
    Rendszer, TipusTabla, ValasztasKeres, Valaszto,
};

type Eredmeny = Result<(), String>;

const SZOKOZOS_KEP: &str = "/fotok/Nyári képek/tó parti kép.jpg";

fn bejegyzes(azonosito: &str, exec: &str) -> DesktopFajl {
    let mezok = [("Type", "Application"), ("Name", azonosito), ("Exec", exec)];
    DesktopFajl {
        azonosito: azonosito.to_owned(),
        mezok: mezok
            .into_iter()
            .map(|(k, e)| (k.to_owned(), e.to_owned()))
            .collect(),
    }
}

/// A megadott programok a JPEG alapértelmezett társításai, a felsorolás sorrendjében.
fn jpeg_programok(programok: &[(&str, &str)]) -> Programlista {
    let azonositok: String = programok.iter().map(|(a, _)| format!("{a};")).collect();
    Programlista {
        mimeapps: vec![MimeApps {
            alapertelmezett: BTreeMap::from([("image/jpeg".to_owned(), azonositok)]),
            hozzaadott: BTreeMap::new(),
        }],
        gyorsitotarak: Vec::new(),
        bejegyzesek: programok.iter().map(|(a, e)| bejegyzes(a, e)).collect(),
        regisztralt: Vec::new(),
    }
}

fn kornyezet<'a>(
    tipusok: &'a TipusTabla,
    programok: &'a Programlista,
    rendszer: Rendszer,
) -> Kornyezet<'a> {
    Kornyezet {
        rendszer,
        tipusok,
        programok,
        nyelv: "hu_HU.UTF-8",
    }
}

fn kep(ut: &str) -> Kep<'_> {
    Kep {
        ut: Path::new(ut),
        elerheto: true,
    }
}

fn argv(elemek: &[&str]) -> Vec<OsString> {
    elemek.iter().map(OsString::from).collect()
}

#[test]
fn a_szokozos_programut_es_keput_egy_egy_argumentum_marad() -> Eredmeny {
    let tipusok = TipusTabla::beepitett();
    let programok = jpeg_programok(&[(
        "nezo.desktop",
        "\"/opt/Kép Néző/nezo\" --cim 'Saját kép' %f",
    )]);
    let parancs = kornyezet(&tipusok, &programok, Rendszer::Egyeb)
        .inditas(kep(SZOKOZOS_KEP), "nezo.desktop")
        .map_err(|hiba| format!("{hiba:?}"))?;
    assert_eq!(
        parancs,
        Parancs {
            argv: argv(&["/opt/Kép Néző/nezo", "--cim", "Saját kép", SZOKOZOS_KEP]),
            uj_munkamenet: true,
        }
    );
    Ok(())
}

#[test]
fn ismeretlen_tipusnal_ures_a_lista_es_nincs_mit_megnyitni() {
    let tipusok = TipusTabla::beepitett();
    let programok = jpeg_programok(&[("nezo.desktop", "nezo %f")]);
    let k = kornyezet(&tipusok, &programok, Rendszer::Egyeb);
    let ismeretlen = kep("/k/valami.ismeretlen");

    assert!(k.programok_a_kephez(ismeretlen).is_empty());
    assert_eq!(k.menu(ismeretlen), [AlmenuSor::Valaszto]);
    let valaszto = Valaszto::nyit(&k, ismeretlen);
    assert!(valaszto.ures());
    assert_eq!(valaszto.kijelolt(), None);
    assert!(valaszto.kijelolt_program().is_none());
    assert!(!valaszto.megnyithato());
    assert_eq!(valaszto.megnyitas(&k, true), None);
}

#[test]
fn ures_programlistanal_a_valasztas_nem_indit() -> Eredmeny {
    let tipusok = TipusTabla::beepitett();
    let programok = Programlista::default();
    let k = kornyezet(&tipusok, &programok, Rendszer::Egyeb);

    assert!(k.programok_a_kephez(kep("/k/kep.jpg")).is_empty());
    assert_eq!(
        k.inditas(kep("/k/kep.jpg"), "nezo.desktop"),
        Err(Hiba::NincsProgram)
    );
    let ValasztasKeres::Valaszto(valaszto) = k.valasztas_keres(kep("/k/kep.jpg")) else {
        return Err("nem a saját választó jött".to_owned());
    };
    assert!(valaszto.ures());
    Ok(())
}

#[test]
fn az_alapertelmezes_az_elso_program_es_az_ujranyitas_visszaall_ra() -> Eredmeny {
    let tipusok = TipusTabla::beepitett();
    let programok = jpeg_programok(&[("elso.desktop", "elso %f"), ("masik.desktop", "masik %f")]);
    let k = kornyezet(&tipusok, &programok, Rendszer::Egyeb);
    let nyitott = Valaszto::nyit(&k, kep(SZOKOZOS_KEP));

    assert_eq!(nyitott.ut(), Path::new(SZOKOZOS_KEP));
    assert_eq!(nyitott.kijelolt(), Some(0));
    let alap = nyitott.kijelolt_program().ok_or("nincs alapértelmezett")?;
    assert_eq!(alap.azonosito, "elso.desktop");
    assert_eq!(
        nyitott.megnyitas(&k, true),
        Some(Ok(Parancs {
            argv: argv(&["elso", SZOKOZOS_KEP]),
            uj_munkamenet: true,
        }))
    );

    let atjelolt = nyitott.with_kijeloles(1);
    assert_eq!(atjelolt.kijelolt(), Some(1));
    // a kijelölés új értéket ad, a régi nem változik
    assert_eq!(nyitott.kijelolt(), Some(0));
    assert_eq!(
        atjelolt.megnyitas(&k, true),
        Some(Ok(Parancs {
            argv: argv(&["masik", SZOKOZOS_KEP]),
            uj_munkamenet: true,
        }))
    );
    assert_eq!(Valaszto::nyit(&k, kep(SZOKOZOS_KEP)).kijelolt(), Some(0));
    Ok(())
}

#[test]
fn a_listan_kivuli_sorra_a_kijeloles_nem_valtozik() {
    let tipusok = TipusTabla::beepitett();
    let programok = jpeg_programok(&[("elso.desktop", "elso %f")]);
    let k = kornyezet(&tipusok, &programok, Rendszer::Egyeb);
    let nyitott = Valaszto::nyit(&k, kep("/k/kep.jpg"));
    assert_eq!(nyitott.with_kijeloles(1), nyitott);
}

#[test]
fn a_megnyitas_a_friss_programlistabol_indit() {
    let tipusok = TipusTabla::beepitett();
    let regi = jpeg_programok(&[("elso.desktop", "elso %f")]);
    let valaszto = Valaszto::nyit(
        &kornyezet(&tipusok, &regi, Rendszer::Egyeb),
        kep("/k/kep.jpg"),
    );
    // a program a választó nyitva tartása alatt eltűnt
    let uj = Programlista::default();
    let k = kornyezet(&tipusok, &uj, Rendszer::Egyeb);
    assert_eq!(valaszto.megnyitas(&k, true), Some(Err(Hiba::NincsProgram)));
    // az időközben eltűnt kép
    assert_eq!(valaszto.megnyitas(&k, false), Some(Err(Hiba::NincsFajl)));
}

#[test]
fn ures_utnal_nincs_programlista_es_nincs_keres() {
    let tipusok = TipusTabla::beepitett();
    let programok = jpeg_programok(&[("elso.desktop", "elso %f")]);
    for rendszer in [Rendszer::Egyeb, Rendszer::Windows] {
        let k = kornyezet(&tipusok, &programok, rendszer);
        assert_eq!(k.valasztas_keres(kep("")), ValasztasKeres::Semmi);
        assert!(k.programok_a_kephez(kep("")).is_empty());
        assert_eq!(k.inditas(kep(""), "elso.desktop"), Err(Hiba::NincsFajl));
        // a közvetlenül nyitott választó üres, mint a PicasaPy `openFor("")` listája
        let valaszto = Valaszto::nyit(&k, kep(""));
        assert!(valaszto.ures());
        assert!(!valaszto.megnyithato());
    }
}

const WINDOWS_KEP: &str = "C:\\Képek\\tó parti kép.jpg";

fn windowsos_program(azonosito: &str, nev: &str, exec: &str) -> Program {
    Program {
        azonosito: azonosito.to_owned(),
        nev: nev.to_owned(),
        exec: exec.to_owned(),
    }
}

/// A regisztrációs adatbázisból feloldott két program, a héj sorrendjében.
fn regisztralt_ketto() -> Programlista {
    Programlista {
        regisztralt: vec![
            windowsos_program(
                "Applications\\paint.exe",
                "Paint",
                "C:\\Windows\\mspaint.exe \"%1\"",
            ),
            windowsos_program(
                "jpegfile",
                "Nézőke",
                "\"C:\\Program Files\\Nézőke\\nezoke.exe\" /o \"%1\"",
            ),
        ],
        ..Programlista::default()
    }
}

#[test]
fn windowson_a_menu_a_regisztralt_programokat_adja_a_valaszto_pontig() {
    let tipusok = TipusTabla::beepitett();
    let programok = regisztralt_ketto();
    let k = kornyezet(&tipusok, &programok, Rendszer::Windows);

    assert_eq!(
        k.menu(kep(WINDOWS_KEP)),
        [
            AlmenuSor::Program(programok.regisztralt[0].clone()),
            AlmenuSor::Program(programok.regisztralt[1].clone()),
            AlmenuSor::Elvalaszto,
            AlmenuSor::Valaszto,
        ]
    );
}

#[test]
fn windowson_program_nelkul_csak_a_valaszto_pont_all_az_almenuben() {
    let tipusok = TipusTabla::beepitett();
    let programok = Programlista::default();
    let k = kornyezet(&tipusok, &programok, Rendszer::Windows);
    assert_eq!(k.menu(kep(WINDOWS_KEP)), [AlmenuSor::Valaszto]);
}

#[test]
fn windowson_az_utolso_pont_tovabbra_is_a_hej_parbeszedet_nyitja() {
    let tipusok = TipusTabla::beepitett();
    let programok = regisztralt_ketto();
    let k = kornyezet(&tipusok, &programok, Rendszer::Windows);

    assert_eq!(
        k.valasztas_keres(kep(WINDOWS_KEP)),
        ValasztasKeres::Nativ(Ok(Parancs {
            argv: argv(&["rundll32.exe", "shell32.dll,OpenAs_RunDLL", WINDOWS_KEP]),
            uj_munkamenet: false,
        }))
    );
}

#[test]
fn windowson_a_regisztralt_program_a_kep_utjaval_indul() {
    let tipusok = TipusTabla::beepitett();
    let programok = regisztralt_ketto();
    let k = kornyezet(&tipusok, &programok, Rendszer::Windows);

    assert_eq!(
        k.inditas(kep(WINDOWS_KEP), "Applications\\paint.exe"),
        Ok(Parancs {
            argv: argv(&["C:\\Windows\\mspaint.exe", WINDOWS_KEP]),
            uj_munkamenet: true,
        })
    );
    assert_eq!(
        k.inditas(kep(WINDOWS_KEP), "jpegfile"),
        Ok(Parancs {
            argv: argv(&["C:\\Program Files\\Nézőke\\nezoke.exe", "/o", WINDOWS_KEP]),
            uj_munkamenet: true,
        })
    );
    assert_eq!(
        k.inditas(kep(WINDOWS_KEP), "nincs.exe"),
        Err(Hiba::NincsProgram)
    );
    let eltunt = Kep {
        ut: Path::new(WINDOWS_KEP),
        elerheto: false,
    };
    assert_eq!(k.inditas(eltunt, "jpegfile"), Err(Hiba::NincsFajl));
}

#[test]
fn windowson_a_freedesktop_tarsitas_nem_szamit_es_maskor_a_regisztralt_nem() {
    let tipusok = TipusTabla::beepitett();
    let mut programok = jpeg_programok(&[("nezo.desktop", "nezo %f")]);
    programok.regisztralt = regisztralt_ketto().regisztralt;

    let windows = kornyezet(&tipusok, &programok, Rendszer::Windows);
    let nevek = |k: &Kornyezet<'_>| -> Vec<String> {
        k.programok_a_kephez(kep(WINDOWS_KEP))
            .into_iter()
            .map(|program| program.nev)
            .collect()
    };
    assert_eq!(nevek(&windows), ["Paint", "Nézőke"]);

    let egyeb = kornyezet(&tipusok, &programok, Rendszer::Egyeb);
    assert_eq!(nevek(&egyeb), ["nezo.desktop"]);
}

#[cfg(unix)]
#[test]
fn a_nem_utf8_fajlnev_valtozatlanul_kerul_az_argumentumba() {
    use super::parancs_argumentumai;
    use std::os::unix::ffi::OsStringExt;

    let ut = PathBuf::from(OsString::from_vec(b"/k/k\xffp.jpg".to_vec()));
    assert_eq!(
        parancs_argumentumai("nezo %f", &ut),
        Ok(vec![OsString::from("nezo"), ut.clone().into_os_string()])
    );
    assert_eq!(TipusTabla::beepitett().tipus(&ut), Some("image/jpeg"));
}

/// A modell forrásfájljai; új almodul ide is felkerül (a teszt ellenőrzi).
const MODELL_FORRASOK: [(&str, &str); 5] = [
    ("megnyitas_ezzel.rs", include_str!("megnyitas_ezzel.rs")),
    (
        "megnyitas_ezzel_exec.rs",
        include_str!("megnyitas_ezzel_exec.rs"),
    ),
    (
        "megnyitas_ezzel_programok.rs",
        include_str!("megnyitas_ezzel_programok.rs"),
    ),
    (
        "megnyitas_ezzel_regiszter.rs",
        include_str!("megnyitas_ezzel_regiszter.rs"),
    ),
    (
        "megnyitas_ezzel_windows_parancs.rs",
        include_str!("megnyitas_ezzel_windows_parancs.rs"),
    ),
];

/// A modell a szabványkönyvtárból csak ezeket éri el: folyamatot, fájlt és környezetet nem.
const ENGEDETT_STD: [&str; 3] = ["collections::", "ffi::", "path::"];

/// Más csomagok, a `Path` lemezt olvasó műveletei, és ami mellékúton programot indíthatna.
const TILTOTT: [&str; 28] = [
    "pr_",
    "crate::",
    "extern crate",
    "include!",
    "std::{",
    "Command",
    "spawn",
    ".exists(",
    ".try_exists(",
    ".is_file(",
    ".is_dir(",
    ".is_symlink(",
    ".metadata(",
    ".symlink_metadata(",
    ".canonicalize(",
    ".read_dir(",
    ".read_link(",
    // ugyanezek a műveletek útvonalas hívásként (`Path::exists(p)`)
    "::exists",
    "::try_exists",
    "::is_file",
    "::is_dir",
    "::is_symlink",
    "::metadata",
    "::symlink_metadata",
    "::canonicalize",
    "::read_dir",
    "::read_link",
    "unsafe",
];

/// A forrás tiltott elérései. A `std` szó minden előfordulása után engedélyezett modulnak kell
/// állnia, így az átnevezett elérés (`use std as s`) sem csúszik át.
fn tiltott_eleresek(forras: &str) -> Vec<String> {
    let szojel = |jel: char| jel.is_alphanumeric() || jel == '_';
    let std_eleresek = forras.match_indices("std").filter_map(|(hely, _)| {
        let (elotte, utana) = (&forras[..hely], &forras[hely + "std".len()..]);
        let onallo = !elotte.ends_with(szojel) && !utana.starts_with(szojel);
        let engedett = utana
            .strip_prefix("::")
            .is_some_and(|folytatas| ENGEDETT_STD.iter().any(|m| folytatas.starts_with(m)));
        (onallo && !engedett).then(|| format!("std{}", utana.lines().next().unwrap_or_default()))
    });
    let mintak = TILTOTT
        .iter()
        .filter(|minta| forras.contains(**minta))
        .map(|minta| (*minta).to_owned());
    std_eleresek.chain(mintak).collect()
}

#[test]
fn a_modell_nem_indit_programot_es_nem_er_el_lemezt() {
    for (nev, forras) in MODELL_FORRASOK {
        let tiltottak = tiltott_eleresek(forras);
        assert!(tiltottak.is_empty(), "{nev}: {tiltottak:?}");
    }
}

#[test]
fn a_vizsgalat_a_megkerulo_alakokat_is_elkapja() {
    for forras in [
        "use std as s; fn f() { s::fs::write(a, b) }",
        "use std::{fs, path::Path};",
        "fn f(p: &Path) -> bool { Path::exists(p) }",
        "fn f(p: &Path) -> bool { p.is_file() }",
        "fn f(p: &Path) { let _ = Path::metadata(p); }",
        "x.map(std::fs::read)",
    ] {
        assert!(!tiltott_eleresek(forras).is_empty(), "{forras}");
    }
    assert!(tiltott_eleresek("use std::path::Path; // a standard stdin nem ez").is_empty());
}

#[test]
fn a_lemez_es_folyamatmentesseg_vizsgalata_minden_almodult_lefed() {
    let almodulok: Vec<&str> = MODELL_FORRASOK
        .iter()
        .flat_map(|(_, forras)| forras.split("#[path = \"").skip(1))
        .filter_map(|resz| resz.split('"').next())
        .filter(|nev| !nev.ends_with("tesztek.rs"))
        .collect();
    assert_eq!(almodulok.len(), MODELL_FORRASOK.len() - 1);
    for almodul in almodulok {
        assert!(
            MODELL_FORRASOK.iter().any(|(nev, _)| *nev == almodul),
            "{almodul} kimaradt a vizsgálatból"
        );
    }
}

/// Próbamappa a munkafa `.tmp/` alatt; eldobáskor törlődik.
struct Probamappa(PathBuf);

impl Probamappa {
    fn uj() -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nincs meg a munkafa gyökere")?
            .join(".tmp")
            .join(format!("picarust-megnyitas-{}", std::process::id()));
        let io = |hiba: std::io::Error| hiba.to_string();
        fs::create_dir_all(gyoker.join("Nyári képek")).map_err(io)?;
        fs::create_dir_all(gyoker.join("applications")).map_err(io)?;
        fs::write(gyoker.join("Nyári képek/tó parti kép.jpg"), b"kep").map_err(io)?;
        fs::write(gyoker.join("mimeapps.list"), b"[Default Applications]\n").map_err(io)?;
        fs::write(
            gyoker.join("applications/csali.desktop"),
            b"[Desktop Entry]\n",
        )
        .map_err(io)?;
        Ok(Self(gyoker))
    }
}

impl Drop for Probamappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

type Bejegyzes = (PathBuf, Option<Vec<u8>>, SystemTime);

/// A fa minden eleme útvonal szerint rendezve: tartalom (mappánál `None`) és módosítási idő.
fn pillanatkep(ut: &Path) -> Result<Vec<Bejegyzes>, String> {
    let io = |hiba: std::io::Error| hiba.to_string();
    let adatok = fs::metadata(ut).map_err(io)?;
    let ido = adatok.modified().map_err(io)?;
    if !adatok.is_dir() {
        return Ok(vec![(ut.to_owned(), Some(fs::read(ut).map_err(io)?), ido)]);
    }
    let mut gyerekek = fs::read_dir(ut)
        .map_err(io)?
        .map(|bejegyzes| bejegyzes.map(|b| b.path()).map_err(io))
        .collect::<Result<Vec<_>, _>>()?;
    gyerekek.sort();
    let mut ki = vec![(ut.to_owned(), None, ido)];
    for gyerek in gyerekek {
        ki.extend(pillanatkep(&gyerek)?);
    }
    Ok(ki)
}

#[test]
fn a_teljes_menet_utan_a_lemez_valtozatlan_es_a_csali_nem_indult() -> Eredmeny {
    let proba = Probamappa::uj()?;
    let jel = proba.0.join("elindult");
    // ha a modell bármit elindítana, a csaliprogram nyomot hagyna a próbamappában
    let csali = format!("touch \"{}\" %f", jel.display());
    let mut programok = jpeg_programok(&[("csali.desktop", &csali), ("masik.desktop", &csali)]);
    // Windowson a lista a regisztrációs adatbázisból jön: ugyanaz a csali, Windows-parancssorban
    let csali_windowson = format!("touch \"{}\" %1", jel.display());
    programok.regisztralt = ["csali.desktop", "masik.desktop"]
        .map(|azonosito| windowsos_program(azonosito, azonosito, &csali_windowson))
        .to_vec();
    let tipusok = TipusTabla::beepitett();
    let ut = proba.0.join("Nyári képek/tó parti kép.jpg");
    let kep = Kep {
        ut: &ut,
        elerheto: true,
    };
    let elotte = pillanatkep(&proba.0)?;

    for rendszer in [Rendszer::Egyeb, Rendszer::Windows] {
        let k = kornyezet(&tipusok, &programok, rendszer);
        assert_eq!(k.programok_a_kephez(kep).len(), 2);
        let _ = k.menu(kep);
        let _ = k.valasztas_keres(kep);
        let valaszto = Valaszto::nyit(&k, kep).with_kijeloles(1);
        let parancs = valaszto
            .megnyitas(&k, true)
            .ok_or("a választó nem nyitható")?
            .map_err(|hiba| format!("{hiba:?}"))?;
        assert_eq!(parancs.argv.first(), Some(&OsString::from("touch")));
        assert!(k.inditas(kep, "csali.desktop").is_ok());
    }

    assert_eq!(pillanatkep(&proba.0)?, elotte);
    assert!(!jel.exists(), "a csaliprogram elindult");
    Ok(())
}
