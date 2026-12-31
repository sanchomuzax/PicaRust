//! A szűrőgombok modelljének tesztjei (#268).
//!
//! A három táblát a `tests/szurogombok_meres.py` méri a futtatott PicasaPy-n. A mért fa a PicasaPy
//! `f344ecf32d840a245da0d379297b33a449dbe151` commitja; a mérő a commitot a kimenet első sorában
//! kiírja, és eltérésnél hibával lép ki. A mérés parancsa a PicasaPy saját `.venv`-jével:
//!
//! ```sh
//! PICASAPY_ROOT=/ut/a/PicasaPy /ut/a/PicasaPy/.venv/bin/python -B \
//!     crates/pr-app/tests/szurogombok_meres.py
//! ```
//!
//! - `PICASAPY_KEPEK`: `út|csillag|fajta|megnevezett arc|megnevezetlen arc|a mappának van névjegye`,
//!   a könyvtárnézet sorrendjében.
//! - `PICASAPY_TALALATOK`: `keresőszöveg|találatok`, a PicasaPy `search_photos` közvetlen kimenete.
//!   Ez a modell bemenete.
//! - `PICASAPY_MERES`: `jelenet|nézet|gomb|keresőszöveg|látott képek|megjegyzés`, a futó vezérlő
//!   nézete. Ez a várt kimenet; a jelenetek műveletsora külön, a `mert_sorok!` hívásban áll.
//!
//! A mérce az eredeti Picasa. Az „eltér a PicasaPy-tól, az eredeti szerint” megjegyzésű sorokban az
//! arcgomb a névjegy nélküli mappa arcait is számolja; ezt a mérő úgy kapja, hogy a PicasaPy-nak
//! ezt az egy kivételét kikapcsolja.

use super::*;
use pr_scan::fajltipusok::Fajta;

pub const PICASAPY_KEPEK: &str = r###"nevtelen/m.jpg|igen|photo|0|1|nem
nevtelen/n.jpg|nem|photo|0|1|nem
nevtelen/o.jpg|nem|photo|0|1|nem
alma/belso/i.jpg|igen|photo|0|0|nem
alma-2/h.jpg|igen|photo|0|0|nem
alma-2/v.mov|nem|video|0|0|nem
alma/a.jpg|nem|photo|0|1|igen
alma/B.jpg|igen|photo|1|0|igen
alma/c.jpg|igen|photo|0|1|igen
alma/d.jpg|nem|photo|0|0|igen
alma/e.jpg|nem|photo|1|1|igen
alma/f.mp4|nem|video|0|0|igen
alma/g.avi|igen|video|0|0|igen
alma/k.jpg|nem|photo|0|1|igen
alma/á.jpg|igen|photo|0|0|igen
Zeta/z.jpg|igen|photo|1|0|igen
"###;

pub const PICASAPY_TALALATOK: &str = r###"zqkeres|Zeta/z.jpg,alma/B.jpg,alma/a.jpg,alma/d.jpg,alma/f.mp4,nevtelen/n.jpg
zqmasik|alma/c.jpg,alma-2/h.jpg
zqnincsilyen|
...|
"###;

pub const PICASAPY_MERES: &str = r###"kezdet|folder|||nevtelen/m.jpg,nevtelen/n.jpg,nevtelen/o.jpg,alma/belso/i.jpg,alma-2/h.jpg,alma-2/v.mov,alma/a.jpg,alma/B.jpg,alma/c.jpg,alma/d.jpg,alma/e.jpg,alma/f.mp4,alma/g.avi,alma/k.jpg,alma/á.jpg,Zeta/z.jpg|
csillag_onallo|starred|starred||Zeta/z.jpg,alma/B.jpg,alma/c.jpg,alma/g.avi,alma/á.jpg,alma-2/h.jpg,alma/belso/i.jpg,nevtelen/m.jpg|
arc_onallo|faces|faces||Zeta/z.jpg,alma/B.jpg,alma/a.jpg,alma/c.jpg,alma/e.jpg,alma/k.jpg,nevtelen/m.jpg,nevtelen/n.jpg,nevtelen/o.jpg|eltér a PicasaPy-tól, az eredeti szerint
video_onallo|videos|videos||alma/f.mp4,alma/g.avi,alma-2/v.mov|
csillag_ki_kereses_nelkul|folder|||nevtelen/m.jpg,nevtelen/n.jpg,nevtelen/o.jpg,alma/belso/i.jpg,alma-2/h.jpg,alma-2/v.mov,alma/a.jpg,alma/B.jpg,alma/c.jpg,alma/d.jpg,alma/e.jpg,alma/f.mp4,alma/g.avi,alma/k.jpg,alma/á.jpg,Zeta/z.jpg|
arc_ki_kereses_nelkul|folder|||nevtelen/m.jpg,nevtelen/n.jpg,nevtelen/o.jpg,alma/belso/i.jpg,alma-2/h.jpg,alma-2/v.mov,alma/a.jpg,alma/B.jpg,alma/c.jpg,alma/d.jpg,alma/e.jpg,alma/f.mp4,alma/g.avi,alma/k.jpg,alma/á.jpg,Zeta/z.jpg|
video_ki_kereses_nelkul|folder|||nevtelen/m.jpg,nevtelen/n.jpg,nevtelen/o.jpg,alma/belso/i.jpg,alma-2/h.jpg,alma-2/v.mov,alma/a.jpg,alma/B.jpg,alma/c.jpg,alma/d.jpg,alma/e.jpg,alma/f.mp4,alma/g.avi,alma/k.jpg,alma/á.jpg,Zeta/z.jpg|
csillagbol_arcra|faces|faces||Zeta/z.jpg,alma/B.jpg,alma/a.jpg,alma/c.jpg,alma/e.jpg,alma/k.jpg,nevtelen/m.jpg,nevtelen/n.jpg,nevtelen/o.jpg|eltér a PicasaPy-tól, az eredeti szerint
arcbol_videora|videos|videos||alma/f.mp4,alma/g.avi,alma-2/v.mov|
videobol_csillagra|starred|starred||Zeta/z.jpg,alma/B.jpg,alma/c.jpg,alma/g.avi,alma/á.jpg,alma-2/h.jpg,alma/belso/i.jpg,nevtelen/m.jpg|
csere_utan_ki|folder|||nevtelen/m.jpg,nevtelen/n.jpg,nevtelen/o.jpg,alma/belso/i.jpg,alma-2/h.jpg,alma-2/v.mov,alma/a.jpg,alma/B.jpg,alma/c.jpg,alma/d.jpg,alma/e.jpg,alma/f.mp4,alma/g.avi,alma/k.jpg,alma/á.jpg,Zeta/z.jpg|
gombki_kereses_nelkul|folder|||nevtelen/m.jpg,nevtelen/n.jpg,nevtelen/o.jpg,alma/belso/i.jpg,alma-2/h.jpg,alma-2/v.mov,alma/a.jpg,alma/B.jpg,alma/c.jpg,alma/d.jpg,alma/e.jpg,alma/f.mp4,alma/g.avi,alma/k.jpg,alma/á.jpg,Zeta/z.jpg|
gombki_gomb_nelkul|folder|||nevtelen/m.jpg,nevtelen/n.jpg,nevtelen/o.jpg,alma/belso/i.jpg,alma-2/h.jpg,alma-2/v.mov,alma/a.jpg,alma/B.jpg,alma/c.jpg,alma/d.jpg,alma/e.jpg,alma/f.mp4,alma/g.avi,alma/k.jpg,alma/á.jpg,Zeta/z.jpg|
kereses|search||zqkeres|Zeta/z.jpg,alma/B.jpg,alma/a.jpg,alma/d.jpg,alma/f.mp4,nevtelen/n.jpg|
masik_kereses|search||zqmasik|alma/c.jpg,alma-2/h.jpg|
nincs_talalat|search||zqnincsilyen||
csak_irasjelek|search||...||
kereses_csillag|search|starred|zqkeres|Zeta/z.jpg,alma/B.jpg|
kereses_arc|search|faces|zqkeres|Zeta/z.jpg,alma/B.jpg,alma/a.jpg,nevtelen/n.jpg|eltér a PicasaPy-tól, az eredeti szerint
kereses_video|search|videos|zqkeres|alma/f.mp4|
kereses_gombcsere|search|faces|zqkeres|Zeta/z.jpg,alma/B.jpg,alma/a.jpg,nevtelen/n.jpg|eltér a PicasaPy-tól, az eredeti szerint
kereses_gomb_ki|search||zqkeres|Zeta/z.jpg,alma/B.jpg,alma/a.jpg,alma/d.jpg,alma/f.mp4,nevtelen/n.jpg|
kereses_gombki|search||zqkeres|Zeta/z.jpg,alma/B.jpg,alma/a.jpg,alma/d.jpg,alma/f.mp4,nevtelen/n.jpg|
kereses_gombki_gomb_nelkul|search||zqkeres|Zeta/z.jpg,alma/B.jpg,alma/a.jpg,alma/d.jpg,alma/f.mp4,nevtelen/n.jpg|
kereses_gomb_ki_majd_vissza|search|videos|zqkeres|alma/f.mp4|
gomb_utan_kereses|search|starred|zqkeres|Zeta/z.jpg,alma/B.jpg|
gomb_utan_kereses_gombki|search||zqkeres|Zeta/z.jpg,alma/B.jpg,alma/a.jpg,alma/d.jpg,alma/f.mp4,nevtelen/n.jpg|
gomb_kereses_torles|starred|starred||Zeta/z.jpg,alma/B.jpg,alma/c.jpg,alma/g.avi,alma/á.jpg,alma-2/h.jpg,alma/belso/i.jpg,nevtelen/m.jpg|
kereses_gomb_torles|faces|faces||Zeta/z.jpg,alma/B.jpg,alma/a.jpg,alma/c.jpg,alma/e.jpg,alma/k.jpg,nevtelen/m.jpg,nevtelen/n.jpg,nevtelen/o.jpg|eltér a PicasaPy-tól, az eredeti szerint
kereses_torles_gomb_nelkul|folder|||nevtelen/m.jpg,nevtelen/n.jpg,nevtelen/o.jpg,alma/belso/i.jpg,alma-2/h.jpg,alma-2/v.mov,alma/a.jpg,alma/B.jpg,alma/c.jpg,alma/d.jpg,alma/e.jpg,alma/f.mp4,alma/g.avi,alma/k.jpg,alma/á.jpg,Zeta/z.jpg|
gomb_ures_kereses|starred|starred||Zeta/z.jpg,alma/B.jpg,alma/c.jpg,alma/g.avi,alma/á.jpg,alma-2/h.jpg,alma/belso/i.jpg,nevtelen/m.jpg|
gomb_szokoz_kereses|videos|videos||alma/f.mp4,alma/g.avi,alma-2/v.mov|
gomb_python_szokoz_kereses|faces|faces||Zeta/z.jpg,alma/B.jpg,alma/a.jpg,alma/c.jpg,alma/e.jpg,alma/k.jpg,nevtelen/m.jpg,nevtelen/n.jpg,nevtelen/o.jpg|eltér a PicasaPy-tól, az eredeti szerint
szokoz_kereses_gomb_nelkul|folder|||nevtelen/m.jpg,nevtelen/n.jpg,nevtelen/o.jpg,alma/belso/i.jpg,alma-2/h.jpg,alma-2/v.mov,alma/a.jpg,alma/B.jpg,alma/c.jpg,alma/d.jpg,alma/e.jpg,alma/f.mp4,alma/g.avi,alma/k.jpg,alma/á.jpg,Zeta/z.jpg|
korulvett_szoveg_gombbal|search|starred|zqkeres|Zeta/z.jpg,alma/B.jpg|
szovegcsere_gombbal|search|starred|zqmasik|alma/c.jpg,alma-2/h.jpg|
gomb_nincs_talalat|search|starred|zqnincsilyen||
gomb_csak_irasjelek|search|starred|...||
mindent_torol_keresesbol|folder|||nevtelen/m.jpg,nevtelen/n.jpg,nevtelen/o.jpg,alma/belso/i.jpg,alma-2/h.jpg,alma-2/v.mov,alma/a.jpg,alma/B.jpg,alma/c.jpg,alma/d.jpg,alma/e.jpg,alma/f.mp4,alma/g.avi,alma/k.jpg,alma/á.jpg,Zeta/z.jpg|
mindent_torol_gombbol|folder|||nevtelen/m.jpg,nevtelen/n.jpg,nevtelen/o.jpg,alma/belso/i.jpg,alma-2/h.jpg,alma-2/v.mov,alma/a.jpg,alma/B.jpg,alma/c.jpg,alma/d.jpg,alma/e.jpg,alma/f.mp4,alma/g.avi,alma/k.jpg,alma/á.jpg,Zeta/z.jpg|
mindent_torol_utan_kereses|search||zqkeres|Zeta/z.jpg,alma/B.jpg,alma/a.jpg,alma/d.jpg,alma/f.mp4,nevtelen/n.jpg|
gomb_ki_utan_kereses|search||zqkeres|Zeta/z.jpg,alma/B.jpg,alma/a.jpg,alma/d.jpg,alma/f.mp4,nevtelen/n.jpg|
keresben_gomb_ki_utan_torles|folder|||nevtelen/m.jpg,nevtelen/n.jpg,nevtelen/o.jpg,alma/belso/i.jpg,alma-2/h.jpg,alma-2/v.mov,alma/a.jpg,alma/B.jpg,alma/c.jpg,alma/d.jpg,alma/e.jpg,alma/f.mp4,alma/g.avi,alma/k.jpg,alma/á.jpg,Zeta/z.jpg|
"###;

/// A mérő megjegyzése azon a soron, ahol a várt kimenet az eredeti szerint való, nem a PicasaPy.
const ELTERES: &str = "eltér a PicasaPy-tól, az eredeti szerint";

const GOMBOK: [Gomb; 4] = [Gomb::Csillag, Gomb::Arc, Gomb::Video, Gomb::Helyadat];

fn kep(ut: &str, csillag: bool, fajta: Fajta, arcok: ArcAdat) -> SzurhetoKep {
    let (mappa, nev) = ut.rsplit_once('/').unwrap_or(("", ut));
    SzurhetoKep {
        mappa: mappa.to_string(),
        nev: nev.to_string(),
        jellemzok: KepJellemzok {
            csillag,
            arcok,
            fajta,
            masodpeldany: false,
            helyadat: false,
        },
    }
}

fn kep_sorbol(sor: &str) -> Option<SzurhetoKep> {
    let mezok: Vec<&str> = sor.split('|').collect();
    let [ut, csillag, fajta, megnevezett, megnevezetlen, nevjegy] = mezok[..] else {
        return None;
    };
    let fajta = match fajta {
        "photo" => Fajta::Foto,
        "raw" => Fajta::Nyers,
        "video" => Fajta::Video,
        _ => return None,
    };
    // a névjegy oszlop nem bemenete a modellnek: az arcgomb minden bejelölt arcot számol
    if !matches!(nevjegy, "igen" | "nem") {
        return None;
    }
    let arcok = ArcAdat {
        megnevezett: megnevezett.parse().ok()?,
        megnevezetlen: megnevezetlen.parse().ok()?,
    };
    Some(kep(ut, csillag == "igen", fajta, arcok))
}

fn konyvtar() -> Vec<SzurhetoKep> {
    PICASAPY_KEPEK.lines().filter_map(kep_sorbol).collect()
}

fn mert_sor(jelenet: &str) -> &'static str {
    PICASAPY_MERES
        .lines()
        .find(|sor| sor.split('|').next() == Some(jelenet))
        .unwrap_or_default()
}

fn mezo(sor: &str, sorszam: usize) -> &str {
    sor.split('|').nth(sorszam).unwrap_or_default()
}

fn ut(kep: &SzurhetoKep) -> String {
    format!("{}/{}", kep.mappa, kep.nev)
}

fn utak(kepek: &[&SzurhetoKep]) -> String {
    kepek
        .iter()
        .map(|kep| ut(kep))
        .collect::<Vec<_>>()
        .join(",")
}

/// A mért kereső találatai a szövegre, a kereső sorrendjében; üres szövegnél nincs keresés.
fn talalatok(konyvtar: &[SzurhetoKep], szoveg: &str) -> Vec<SzurhetoKep> {
    if szoveg.is_empty() {
        return Vec::new();
    }
    let sor = PICASAPY_TALALATOK
        .lines()
        .find(|sor| mezo(sor, 0) == szoveg);
    assert!(sor.is_some(), "nincs mért találat a szövegre: {szoveg}");
    mezo(sor.unwrap_or_default(), 1)
        .split(',')
        .filter_map(|keresett| konyvtar.iter().find(|kep| ut(kep) == keresett))
        .cloned()
        .collect()
}

fn gomb_nevbol(nev: &str) -> Option<Gomb> {
    match nev {
        "starred" => Some(Gomb::Csillag),
        "faces" => Some(Gomb::Arc),
        "videos" => Some(Gomb::Video),
        _ => None,
    }
}

fn gomb_neve(gomb: Option<Gomb>) -> &'static str {
    match gomb {
        Some(Gomb::Csillag) => "starred",
        Some(Gomb::Arc) => "faces",
        Some(Gomb::Video) => "videos",
        Some(Gomb::Masodpeldany) => "dupes",
        Some(Gomb::Helyadat) => "geo",
        None => "",
    }
}

fn nezet_neve(nezet: Nezet) -> &'static str {
    match nezet {
        Nezet::Konyvtar => "folder",
        Nezet::GombNezet(gomb) => gomb_neve(Some(gomb)),
        Nezet::Kereses(_) => "search",
    }
}

fn beirt_szoveg(kulcs: &str) -> &'static str {
    match kulcs {
        "zqkeres" => "zqkeres",
        "zqmasik" => "zqmasik",
        "nincs" => "zqnincsilyen",
        "ures" => "",
        "szokozok" => "   ",
        "python_szokozok" => "\u{1c}\u{a0}\u{3000}\u{1f}",
        "korulvett" => "  zqkeres \u{a0}",
        "pontok" => "...",
        _ => "ismeretlen szövegkulcs",
    }
}

fn lepes(allapot: &SzuroAllapot, lepes: &str) -> SzuroAllapot {
    if let Some(gomb) = lepes.strip_prefix("nyom:").and_then(gomb_nevbol) {
        return allapot.gombnyomas(gomb);
    }
    if let Some(kulcs) = lepes.strip_prefix("keres:") {
        return allapot.kereses(beirt_szoveg(kulcs));
    }
    match lepes {
        "gombki" => allapot.gomb_ki(),
        "mindki" => allapot.mindent_torol(),
        // ismeretlen lépés: a jelző szöveg miatt a sor biztosan eltér
        _ => allapot.kereses("ismeretlen lépés"),
    }
}

/// A jelenet várt kimenete a mért táblából: `nézet|gomb|keresőszöveg|látott képek`.
fn vart_kimenet(jelenet: &str) -> String {
    let sor = mert_sor(jelenet);
    (1..=4)
        .map(|sorszam| mezo(sor, sorszam))
        .collect::<Vec<_>>()
        .join("|")
}

/// A műveletsort lejátssza a modellen, és a kimenetet a jelenet mért kimenetével veti össze.
fn ellenoriz(jelenet: &str, muveletek: &str) {
    let allapot = muveletek
        .split_whitespace()
        .fold(SzuroAllapot::default(), |allapot, jel| lepes(&allapot, jel));
    let konyvtar = konyvtar();
    let talalatok = talalatok(&konyvtar, allapot.keresoszoveg());
    let kapott = format!(
        "{}|{}|{}|{}",
        nezet_neve(allapot.nezet()),
        gomb_neve(allapot.gomb()),
        allapot.keresoszoveg(),
        utak(&allapot.lathato(&konyvtar, &talalatok))
    );
    assert_eq!(kapott, vart_kimenet(jelenet));
}

macro_rules! mert_sorok {
    ($($jelenet:ident => $muveletek:literal),+ $(,)?) => {
        const TESZTELT_JELENETEK: &[&str] = &[$(stringify!($jelenet)),+];

        mod mert {
            $(
                #[test]
                fn $jelenet() {
                    super::ellenoriz(stringify!($jelenet), $muveletek);
                }
            )+
        }
    };
}

mert_sorok!(
    kezdet => "",
    csillag_onallo => "nyom:starred",
    arc_onallo => "nyom:faces",
    video_onallo => "nyom:videos",
    csillag_ki_kereses_nelkul => "nyom:starred nyom:starred",
    arc_ki_kereses_nelkul => "nyom:faces nyom:faces",
    video_ki_kereses_nelkul => "nyom:videos nyom:videos",
    csillagbol_arcra => "nyom:starred nyom:faces",
    arcbol_videora => "nyom:faces nyom:videos",
    videobol_csillagra => "nyom:videos nyom:starred",
    csere_utan_ki => "nyom:starred nyom:faces nyom:faces",
    gombki_kereses_nelkul => "nyom:starred gombki",
    gombki_gomb_nelkul => "gombki",
    kereses => "keres:zqkeres",
    masik_kereses => "keres:zqmasik",
    nincs_talalat => "keres:nincs",
    csak_irasjelek => "keres:pontok",
    kereses_csillag => "keres:zqkeres nyom:starred",
    kereses_arc => "keres:zqkeres nyom:faces",
    kereses_video => "keres:zqkeres nyom:videos",
    kereses_gombcsere => "keres:zqkeres nyom:starred nyom:faces",
    kereses_gomb_ki => "keres:zqkeres nyom:starred nyom:starred",
    kereses_gombki => "keres:zqkeres nyom:faces gombki",
    kereses_gombki_gomb_nelkul => "keres:zqkeres gombki",
    kereses_gomb_ki_majd_vissza => "keres:zqkeres nyom:videos nyom:videos nyom:videos",
    gomb_utan_kereses => "nyom:starred keres:zqkeres",
    gomb_utan_kereses_gombki => "nyom:videos keres:zqkeres gombki",
    gomb_kereses_torles => "nyom:starred keres:zqkeres keres:ures",
    kereses_gomb_torles => "keres:zqkeres nyom:faces keres:ures",
    kereses_torles_gomb_nelkul => "keres:zqkeres keres:ures",
    gomb_ures_kereses => "nyom:starred keres:ures",
    gomb_szokoz_kereses => "nyom:videos keres:szokozok",
    gomb_python_szokoz_kereses => "nyom:faces keres:python_szokozok",
    szokoz_kereses_gomb_nelkul => "keres:szokozok",
    korulvett_szoveg_gombbal => "keres:korulvett nyom:starred",
    szovegcsere_gombbal => "keres:zqkeres nyom:starred keres:zqmasik",
    gomb_nincs_talalat => "nyom:starred keres:nincs",
    gomb_csak_irasjelek => "nyom:starred keres:pontok",
    mindent_torol_keresesbol => "keres:zqkeres nyom:starred mindki",
    mindent_torol_gombbol => "nyom:faces mindki",
    mindent_torol_utan_kereses => "nyom:starred mindki keres:zqkeres",
    gomb_ki_utan_kereses => "nyom:starred nyom:starred keres:zqkeres",
    keresben_gomb_ki_utan_torles => "keres:zqkeres nyom:starred nyom:starred keres:ures",
);

#[test]
fn minden_mert_sorra_van_teszt() {
    let mert: Vec<&str> = PICASAPY_MERES.lines().map(|sor| mezo(sor, 0)).collect();

    assert_eq!(TESZTELT_JELENETEK, mert.as_slice());
}

#[test]
fn a_jellemzotabla_minden_sora_beolvashato() {
    assert_eq!(konyvtar().len(), PICASAPY_KEPEK.lines().count());
    assert_eq!(
        utak(&konyvtar().iter().collect::<Vec<_>>()),
        mezo(mert_sor("kezdet"), 4)
    );
}

#[test]
fn a_talalattabla_minden_kepe_a_konyvtarban_van() {
    let konyvtar = konyvtar();
    for sor in PICASAPY_TALALATOK.lines() {
        let beolvasott = talalatok(&konyvtar, mezo(sor, 0));

        assert_eq!(
            utak(&beolvasott.iter().collect::<Vec<_>>()),
            mezo(sor, 1),
            "{sor}"
        );
    }
}

/// A névjegy nélküli mappák arcos képei a jellemzőtábla szerint.
fn nevjegy_nelkuli_arcos_utak() -> Vec<&'static str> {
    PICASAPY_KEPEK
        .lines()
        .filter(|sor| mezo(sor, 5) == "nem" && (mezo(sor, 3), mezo(sor, 4)) != ("0", "0"))
        .map(|sor| mezo(sor, 0))
        .collect()
}

#[test]
fn a_nevjegy_nelkuli_mappa_arcai_is_szamitanak() {
    let konyvtar = konyvtar();
    let allapot = SzuroAllapot::default().gombnyomas(Gomb::Arc);
    let latott: Vec<String> = allapot
        .lathato(&konyvtar, &[])
        .into_iter()
        .map(ut)
        .collect();
    let vart = nevjegy_nelkuli_arcos_utak();

    assert_eq!(vart, ["nevtelen/m.jpg", "nevtelen/n.jpg", "nevtelen/o.jpg"]);
    for keresett in vart {
        assert!(latott.iter().any(|talalt| talalt == keresett), "{keresett}");
    }
}

#[test]
fn az_elteres_megjegyzese_a_nevjegy_nelkuli_arcos_sorokon_all() {
    let erintett_kepek = nevjegy_nelkuli_arcos_utak();
    for sor in PICASAPY_MERES.lines() {
        let erintett = mezo(sor, 2) == "faces"
            && mezo(sor, 4)
                .split(',')
                .any(|latott| erintett_kepek.contains(&latott));
        let vart = if erintett { ELTERES } else { "" };

        assert_eq!(mezo(sor, 5), vart, "{sor}");
    }
}

#[test]
fn a_masodik_gomb_utan_csak_az_szur() {
    let konyvtar = konyvtar();
    let talalatok = talalatok(&konyvtar, "zqkeres");
    let parok = GOMBOK
        .iter()
        .flat_map(|elso| GOMBOK.iter().map(move |masodik| (*elso, *masodik)))
        .filter(|(elso, masodik)| elso != masodik);
    for (elso, masodik) in parok {
        for kiindulas in [
            SzuroAllapot::default(),
            SzuroAllapot::default().kereses("zqkeres"),
        ] {
            let ketto = kiindulas.gombnyomas(elso).gombnyomas(masodik);
            let egy = kiindulas.gombnyomas(masodik);

            assert_eq!(ketto.gomb(), Some(masodik));
            assert_eq!(
                utak(&ketto.lathato(&konyvtar, &talalatok)),
                utak(&egy.lathato(&konyvtar, &talalatok)),
                "{elso:?}, majd {masodik:?}"
            );
        }
    }
}

fn arcos(megnevezett: usize, megnevezetlen: usize) -> KepJellemzok {
    let arcok = ArcAdat {
        megnevezett,
        megnevezetlen,
    };
    kep("m/k.jpg", false, Fajta::Foto, arcok).jellemzok
}

#[test]
fn a_megnevezetlen_arc_is_arc() {
    assert!(Gomb::Arc.illeszkedik(&arcos(0, 1)));
    assert!(Gomb::Arc.illeszkedik(&arcos(1, 0)));
    assert!(!Gomb::Arc.illeszkedik(&arcos(0, 0)));
    assert_eq!(arcos(1, 2).arcok.latott(), 3);
}

#[test]
fn a_csillaggomb_csak_a_csillagot_nezi() {
    let csillagos = kep("m/a.mp4", true, Fajta::Video, ArcAdat::default()).jellemzok;
    let sima = kep("m/b.jpg", false, Fajta::Foto, ArcAdat::default()).jellemzok;

    assert!(Gomb::Csillag.illeszkedik(&csillagos));
    assert!(!Gomb::Csillag.illeszkedik(&sima));
}

#[test]
fn a_videogomb_a_fajtat_nezi() {
    for (fajta, vart) in [
        (Fajta::Video, true),
        (Fajta::Foto, false),
        (Fajta::Nyers, false),
    ] {
        let jellemzok = kep("m/a", true, fajta, ArcAdat::default()).jellemzok;

        assert_eq!(Gomb::Video.illeszkedik(&jellemzok), vart, "{fajta:?}");
    }
}

#[test]
fn a_masodpeldany_gombot_csak_a_duplikatumkulcs_jeloli() {
    let masolat = kep("m/a.jpg", false, Fajta::Foto, ArcAdat::default()).jellemzok;
    let kulonbozo = KepJellemzok {
        masodpeldany: true,
        ..masolat
    };

    assert!(Gomb::Masodpeldany.illeszkedik(&kulonbozo));
    assert!(!Gomb::Masodpeldany.illeszkedik(&masolat));
}

#[test]
fn a_masodpeldanyok_a_konyvtar_racs_sorrendjeben_maradnak() {
    let konyvtar = [
        kep("m/kutya.jpg", false, Fajta::Foto, ArcAdat::default()),
        kep("m/tenger.jpg", false, Fajta::Foto, ArcAdat::default()),
        kep("m/Árvíz.jpg", false, Fajta::Foto, ArcAdat::default()),
    ];
    let konyvtar: Vec<SzurhetoKep> = konyvtar
        .into_iter()
        .map(|mut kep| {
            kep.jellemzok.masodpeldany = true;
            kep
        })
        .collect();
    let allapot = SzuroAllapot::default().gombnyomas(Gomb::Masodpeldany);

    assert_eq!(
        utak(&allapot.lathato(&konyvtar, &[])),
        "m/kutya.jpg,m/tenger.jpg,m/Árvíz.jpg"
    );
}

#[test]
fn a_masodpeldany_nezet_kikapcsolja_a_keresest_es_a_masik_szurot() {
    let allapot = SzuroAllapot::default()
        .kereses("tenger")
        .gombnyomas(Gomb::Arc);

    let masodpeldany = allapot.masodpeldany_nezet();
    assert_eq!(masodpeldany.keresoszoveg(), "");
    assert_eq!(masodpeldany.gomb(), Some(Gomb::Masodpeldany));
    assert_eq!(masodpeldany.masodpeldany_nezet(), SzuroAllapot::default());
}

/// A mért kereső mappa, majd név szerint ad találatot, ezért a sorrend megőrzését külön,
/// fordított sorrendű bemenet védi (PicasaPy: `intersect_with_button`).
#[test]
fn a_masodpeldany_nezetbol_a_beirt_szoveg_sima_keresesbe_valt() {
    let nezet = SzuroAllapot::default().masodpeldany_nezet();
    let keresett = nezet.kereses("teng");
    assert_eq!(keresett.gomb(), None);
    assert_eq!(keresett.nezet(), Nezet::Kereses(None));
    // az üres szöveg a módot nem érinti
    assert_eq!(nezet.kereses("  ").gomb(), Some(Gomb::Masodpeldany));
}

#[test]
fn a_metszet_a_talalatok_sorrendjet_orzi() {
    let konyvtar = konyvtar();
    let forditott: Vec<SzurhetoKep> = talalatok(&konyvtar, "zqkeres").into_iter().rev().collect();
    let allapot = SzuroAllapot::default()
        .kereses("zqkeres")
        .gombnyomas(Gomb::Csillag);

    assert_eq!(
        utak(&allapot.lathato(&konyvtar, &forditott)),
        "alma/B.jpg,Zeta/z.jpg"
    );
}

#[test]
fn az_atmenet_nem_irja_at_a_regi_allapotot() {
    let regi = SzuroAllapot::default().kereses("zqkeres");

    let uj = regi.gombnyomas(Gomb::Arc);

    assert_eq!(regi.gomb(), None);
    assert_eq!(uj.gomb(), Some(Gomb::Arc));
    assert_eq!(uj.keresoszoveg(), regi.keresoszoveg());
}

#[test]
fn a_helyadat_gombot_csak_az_ervenyes_helyadat_jeloli() {
    let hellyel = KepJellemzok {
        helyadat: true,
        ..kep("m/a.jpg", false, Fajta::Foto, ArcAdat::default()).jellemzok
    };
    let hely_nelkul = kep("m/b.jpg", true, Fajta::Video, ArcAdat::default()).jellemzok;

    assert!(Gomb::Helyadat.illeszkedik(&hellyel));
    assert!(!Gomb::Helyadat.illeszkedik(&hely_nelkul));
}

/// Az érvényesség a valódi szabályt hívja (#974): EXIF-helyadat, hibás ini és
/// érvényes EXIF, tartományon kívüli EXIF.
#[test]
fn a_helyadat_ervenyeseg_a_valodi_szabalyt_koveti() {
    use crate::munkasok::kereso_szal::helyadat_ervenyes;
    assert!(helyadat_ervenyes(None, Some((47.497912, 19.040235))));
    assert!(helyadat_ervenyes(
        Some("rossz"),
        Some((47.497912, 19.040235))
    ));
    assert!(helyadat_ervenyes(Some("47.497912,19.040235"), None));
    assert!(!helyadat_ervenyes(None, Some((91.0, 19.040235))));
    assert!(!helyadat_ervenyes(None, Some((47.497912, 181.0))));
    assert!(!helyadat_ervenyes(Some("rossz"), None));
    assert!(!helyadat_ervenyes(None, None));
}

/// A helyadat-gomb kereséssel vett metszete és törlése (#974).
#[test]
fn a_helyadat_gomb_keresessel_metszetet_ad_es_torolheto() {
    let mut konyvtar = vec![
        kep("m/hegy.jpg", false, Fajta::Foto, ArcAdat::default()),
        kep("m/kutya.jpg", false, Fajta::Foto, ArcAdat::default()),
        kep("m/tenger.jpg", false, Fajta::Foto, ArcAdat::default()),
    ];
    konyvtar[0].jellemzok.helyadat = true;
    konyvtar[2].jellemzok.helyadat = true;
    let talalatok = vec![konyvtar[2].clone(), konyvtar[1].clone()];
    let allapot = SzuroAllapot::default()
        .kereses("tenger")
        .gombnyomas(Gomb::Helyadat);
    assert_eq!(
        utak(&allapot.lathato(&konyvtar, &talalatok)),
        "m/tenger.jpg"
    );
    let torolt = allapot.mindent_torol();
    assert_eq!(torolt.gomb(), None);
    assert_eq!(torolt.nezet(), Nezet::Konyvtar);
    assert_eq!(
        utak(&torolt.lathato(&konyvtar, &talalatok)),
        "m/hegy.jpg,m/kutya.jpg,m/tenger.jpg"
    );
}

/// A PicasaPy képreferenciáival veti össze a négy látható szűrőgombot (#974).
#[test]
fn a_helyadat_gomb_felulethusege() -> Result<(), String> {
    use crate::felulet::mappalista_felulet_tesztek::rajz;
    use crate::felulet::Kezelo;
    use crate::felulet_generalt::KeresoAllapot;
    use crate::mappalista_nezet::RendszerMappak;
    use crate::ures_allapot::tesztek::probaablak;
    use slint::platform::WindowEvent;
    use slint::{ComponentHandle, LogicalPosition};
    use std::io::Write;
    use std::path::Path;
    let (ablak, app) = probaablak()?;
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    let tesztmappa = gyoker
        .join(".tmp")
        .join(format!("helyadat-gomb-kep-{}", std::process::id()));
    std::fs::create_dir_all(&tesztmappa).map_err(|hiba| hiba.to_string())?;
    let _kezelo = Kezelo::teszt_uj(
        &app,
        tesztmappa.join("keptar"),
        tesztmappa.join("gyorstar"),
        RendszerMappak::default(),
        Vec::new(),
    );
    let felulet = app.global::<KeresoAllapot>();
    let meres = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .join(".tmp")
        .join(format!("helyadat-gomb-{}", std::process::id()));
    std::fs::create_dir_all(&meres).map_err(|hiba| hiba.to_string())?;
    for (nev, aktiv, van, engedelyezett, hover) in [
        ("kikapcsolt", false, true, true, false),
        ("bekapcsolt", true, true, true, false),
        ("letiltott", false, false, false, false),
        ("letiltott-ramutatva", false, false, false, true),
    ] {
        felulet.set_helyadat_aktiv(aktiv);
        felulet.set_helyadat_van(van);
        felulet.set_helyadat_engedelyezett(engedelyezett);
        let hely = LogicalPosition::new(484.0, 46.5);
        let position = if hover {
            hely
        } else {
            LogicalPosition::new(10.0, 300.0)
        };
        app.window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        slint::platform::update_timers_and_animations();
        let pixelek = rajz(&ablak);
        let szeles = ablak.size().width as usize;
        let kivagas = image::RgbImage::from_fn(97, 20, |x, y| {
            let pont = pixelek[(37 + y) as usize * szeles + (398 + x) as usize];
            image::Rgb([pont.r, pont.g, pont.b])
        });
        let kimenet = meres.join(format!("{nev}.png"));
        kivagas.save(&kimenet).map_err(|hiba| hiba.to_string())?;
        let referencia = crate::kepernyokep::picasapy_referencia_fajl(&format!(
            "picasapy-helyadat-974/{nev}.png"
        ))?;
        let elteres = crate::kepernyokep::png_osszevetese(&kimenet, &referencia, 64)?;
        let sor = format!(
            "FELULETHUSEG: helyadat-{nev} terulet=398,37,97x20 kuszob=64 eltero={}/{}\n",
            elteres.eltero_pixel, elteres.osszes_pixel
        );
        std::io::stdout()
            .write_all(sor.as_bytes())
            .map_err(|hiba| hiba.to_string())?;
        assert!(elteres.eltero_arany() <= 0.05, "helyadat-{nev}");
    }
    let _ = std::fs::remove_dir_all(meres);
    let _ = std::fs::remove_dir_all(tesztmappa);
    Ok(())
}
