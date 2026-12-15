//! A Társítás hibaablakának és a választó módosítós billentyűinek tesztjei (#519). Minden eset a
//! PicasaPy mért tábláját olvassa (`referencia/megnyitas-ezzel-hibaablak-billentyu/meres.txt`,
//! előállítója `tests/megnyitas_ezzel_hibaablak_billentyu_picasapy.py`): a kezdőállapotot a
//! felület ugyanazzal a billentyűúttal éri el, mint a mérés, a mért billentyűt valódi
//! billentyűeseménnyel küldi, és a mért végállapotot kell kapnia. A hiányzó tábla vagy hiányzó
//! eset bukás, nem kihagyás.

use std::collections::BTreeSet;
use std::sync::atomic::Ordering;

use super::pad::{Eredmeny, Tarsitas};
use crate::kepernyokep::picasapy_referencia_fajl;

const TABLA: &str = "megnyitas-ezzel-hibaablak-billentyu/meres.txt";

const HIBA_KEZDETEK: [&str; 2] = ["nyitás után", "Tab után"];
const HIBA_BILLENTYUK: [&str; 6] = [
    "Tab",
    "Shift+Tab",
    "Szóköz",
    "Enter",
    "Számbillentyűzet Enter",
    "Esc",
];
const VALASZTO_KEZDETEK: [&str; 3] = ["gyökér", "Mégse", "Megnyitás"];
const VALASZTO_BILLENTYUK: [&str; 4] = ["Ctrl+Tab", "Ctrl+Szóköz", "Shift+Szóköz", "Ctrl+Enter"];

/// A mért állapotnak az a része, amelyet a PicaRust felülete is mutat.
#[derive(Debug, PartialEq)]
struct Allapot {
    hibaablak_nyitva: bool,
    valaszto_nyitva: bool,
    /// A választó billentyűfókusza (-1 gyökér, 0 Mégse, 1 Megnyitás); zárt választónál nincs.
    fokusz: Option<i32>,
    inditasi_kiserlet: usize,
}

/// A mért tábla egy sora.
struct Sor {
    mod_neve: String,
    kezdet: String,
    billentyu: String,
    elotte: Allapot,
    utana: Allapot,
}

impl Sor {
    fn neve(&self) -> String {
        format!("{} | {} | {}", self.mod_neve, self.kezdet, self.billentyu)
    }
}

/// A mért `kulcs=érték; ...` állapotsor a felület mezőire.
fn allapot_olvas(szoveg: &str) -> Result<Allapot, String> {
    let mezo = |kulcs: &str| -> Result<&str, String> {
        szoveg
            .split("; ")
            .find_map(|resz| resz.strip_prefix(kulcs)?.strip_prefix('='))
            .ok_or_else(|| format!("hiányzó mért mező: {kulcs} ({szoveg})"))
    };
    let logikai = |kulcs: &str| -> Result<bool, String> { Ok(mezo(kulcs)? == "True") };
    let valaszto_nyitva = logikai("valaszto_nyitva")?;
    let fokusz = if valaszto_nyitva {
        Some(match mezo("fókusz")? {
            "OpenWithDialog" => -1,
            "openWithCancelButton[Mégse]" => 0,
            "openWithOpenButton[Megnyitás]" => 1,
            egyeb => return Err(format!("ismeretlen mért fókusz: {egyeb}")),
        })
    } else {
        None
    };
    Ok(Allapot {
        hibaablak_nyitva: logikai("hibaablak_nyitva")?,
        valaszto_nyitva,
        fokusz,
        inditasi_kiserlet: mezo("indítási_kísérlet")?
            .parse()
            .map_err(|hiba| format!("az indítási kísérlet nem szám: {hiba}"))?,
    })
}

fn tabla() -> Result<Vec<Sor>, String> {
    let ut = picasapy_referencia_fajl(TABLA)?;
    let szoveg =
        std::fs::read_to_string(&ut).map_err(|hiba| format!("{}: {hiba}", ut.display()))?;
    szoveg
        .lines()
        .filter(|sor| !sor.is_empty() && !sor.starts_with('#'))
        .map(|sor| {
            let oszlopok: Vec<&str> = sor.split('\t').collect();
            let [mod_neve, kezdet, billentyu, elotte, utana] = oszlopok[..] else {
                return Err(format!("a mért sor nem öt oszlopú: {sor}"));
            };
            Ok(Sor {
                mod_neve: mod_neve.into(),
                kezdet: kezdet.into(),
                billentyu: billentyu.into(),
                elotte: allapot_olvas(elotte)?,
                utana: allapot_olvas(utana)?,
            })
        })
        .collect()
}

/// A mért billentyű neve a próbapad billentyűnevére. A Slint a két Entert nem különbözteti meg
/// (mindkettő `Key.Return`), ezért a számbillentyűzet Enterje ugyanaz az esemény.
fn pad_billentyu(nev: &str) -> Result<&'static str, String> {
    Ok(match nev {
        "Tab" => "Tab",
        "Shift+Tab" => "Shift+Tab",
        "Szóköz" => "Space",
        "Enter" | "Számbillentyűzet Enter" => "Enter",
        "Esc" => "Esc",
        "Ctrl+Tab" => "Ctrl+Tab",
        "Ctrl+Szóköz" => "Ctrl+Space",
        "Shift+Szóköz" => "Shift+Space",
        "Ctrl+Enter" => "Ctrl+Enter",
        egyeb => return Err(format!("ismeretlen mért billentyű: {egyeb}")),
    })
}

/// A felület állapota; az indítási kísérletek a `bazis` óta számítanak (a próbapad egy teszten
/// belül több sort játszik le, mert a Slint tesztplatformja szálanként egyszer indítható).
fn allapota(t: &Tarsitas, bazis: usize) -> Allapot {
    let allapot = t.allapot();
    Allapot {
        hibaablak_nyitva: allapot.get_hiba() != "",
        valaszto_nyitva: allapot.get_nyitva(),
        fokusz: allapot.get_nyitva().then(|| allapot.get_fokusz()),
        inditasi_kiserlet: t.inditasok().len() - bazis,
    }
}

/// Mindkét ablakot bezárja (az Esc a hibaablakot, majd a választót zárja), és a háttérszálat
/// bevárja: a következő sor tiszta felületről indul.
fn alaphelyzet(t: &Tarsitas) -> Eredmeny {
    for _ in 0..2 {
        if t.allapot().get_hiba() != "" || t.allapot().get_nyitva() {
            t.proba.billentyuzik("Esc")?;
        }
    }
    t.szinkron()?;
    if t.allapot().get_hiba() != "" || t.allapot().get_nyitva() {
        return Err("a sor után a Társítás ablaka nyitva maradt".into());
    }
    Ok(())
}

/// A mérés kezdőállapota ugyanazzal a billentyűúttal, mint a PicasaPy-n.
fn felall(t: &Tarsitas, sor: &Sor) -> Eredmeny {
    t.valasztot_nyit(1)?;
    let bukik = sor.mod_neve == "hiba";
    t.naplo.bukik.store(bukik, Ordering::SeqCst);
    if bukik {
        // a Megnyitás gombot a billentyűzettel nyomja, az indítás pedig bukik
        for billentyu in ["Tab", "Tab", "Space"] {
            t.proba.billentyuzik(billentyu)?;
        }
        t.varj("a hibaablak", |t| t.allapot().get_hiba() != "")?;
        t.szinkron()?;
        if sor.kezdet == "Tab után" {
            t.proba.billentyuzik("Tab")?;
        }
    } else {
        let tabok = match sor.kezdet.as_str() {
            "gyökér" => 0,
            "Mégse" => 1,
            "Megnyitás" => 2,
            egyeb => return Err(format!("ismeretlen mért kezdet: {egyeb}")),
        };
        for _ in 0..tabok {
            t.proba.billentyuzik("Tab")?;
        }
    }
    t.szinkron()
}

/// Egy mért sor lejátszása; az eltérések szövege üres, ha egyezik.
fn lejatszik(t: &Tarsitas, sor: &Sor) -> Result<Vec<String>, String> {
    let bazis = t.inditasok().len();
    felall(t, sor)?;
    let mut elteresek = Vec::new();
    let elotte = allapota(t, bazis);
    if elotte != sor.elotte {
        elteresek.push(format!(
            "{}: a kezdőállapot {elotte:?}, mérve {:?}",
            sor.neve(),
            sor.elotte
        ));
    }
    t.proba.billentyuzik(pad_billentyu(&sor.billentyu)?)?;
    t.szinkron()?;
    let utana = allapota(t, bazis);
    if utana != sor.utana {
        elteresek.push(format!(
            "{}: leütés után {utana:?}, mérve {:?}",
            sor.neve(),
            sor.utana
        ));
    }
    alaphelyzet(t)?;
    Ok(elteresek)
}

fn mod_sorai(mod_neve: &str) -> Result<Vec<String>, String> {
    let mut elteresek = Vec::new();
    let sorok = tabla()?;
    let t = Tarsitas::uj("billentyu-tabla")?;
    let mut lejatszott = 0;
    for sor in sorok.iter().filter(|sor| sor.mod_neve == mod_neve) {
        elteresek.extend(lejatszik(&t, sor)?);
        lejatszott += 1;
    }
    if lejatszott == 0 {
        return Err(format!("a mért táblában nincs {mod_neve} sor"));
    }
    Ok(elteresek)
}

#[test]
fn a_mert_tabla_minden_hibaablak_es_valaszto_esetet_tartalmaz() -> Eredmeny {
    let van: BTreeSet<(String, String, String)> = tabla()?
        .into_iter()
        .map(|sor| (sor.mod_neve, sor.kezdet, sor.billentyu))
        .collect();
    let mut kell = BTreeSet::new();
    for kezdet in HIBA_KEZDETEK {
        for billentyu in HIBA_BILLENTYUK {
            kell.insert(("hiba".to_owned(), kezdet.to_owned(), billentyu.to_owned()));
        }
    }
    for kezdet in VALASZTO_KEZDETEK {
        for billentyu in VALASZTO_BILLENTYUK {
            kell.insert((
                "valaszto".to_owned(),
                kezdet.to_owned(),
                billentyu.to_owned(),
            ));
        }
    }
    let hianyzik: Vec<_> = kell.difference(&van).collect();
    assert!(
        hianyzik.is_empty(),
        "a mért táblából hiányzik: {hianyzik:?}"
    );
    assert_eq!(van.len(), kell.len(), "a táblában váratlan sor van");
    Ok(())
}

#[test]
fn a_hibaablak_billentyui_egyeznek_a_picasapy_meresevel() -> Eredmeny {
    let elteresek = mod_sorai("hiba")?;
    assert!(elteresek.is_empty(), "{}", elteresek.join("\n"));
    Ok(())
}

#[test]
fn a_valaszto_modositos_billentyui_egyeznek_a_picasapy_meresevel() -> Eredmeny {
    let elteresek = mod_sorai("valaszto")?;
    assert!(elteresek.is_empty(), "{}", elteresek.join("\n"));
    Ok(())
}
