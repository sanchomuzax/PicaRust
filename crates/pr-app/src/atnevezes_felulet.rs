//! Az Átnevezés (F2) párbeszéde és végrehajtása (#599), a PicasaPy szerint: F2, Fájl és
//! Kép menü, nézőben a látott képre; névmező, Dátum és Képfelbontás jelölő Példa-mintával,
//! a jelölők állása beállításban marad meg. Végrehajtás háttérszálon, ütközésnél -001-től
//! keres, az ini-szakasz és a kísérők a képpel mozognak; visszavonás nincs.

use super::{athelyezes, bezar, AthelyezesKezelo, Szakasz};
use crate::beallitas_tar;
use crate::fajlmuveletek::{FajlTeendo, FajlTerv, MuveletFajta, UtkozesHazirend, VegrehajtasiTerv};
use crate::felulet::Kezelo;
use crate::mappalista_nezet::TaroltErtek;
use crate::{AppWindow, AthelyezesAllapot, AthelyezesLap};
use slint::ComponentHandle;
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::mpsc,
};

/// A jelölők tárolt állásának kulcsai, a PicasaPy QSettings-kulcsaival egyezően.
const KULCS_DATUM: &str = "RenameUseDate";
const KULCS_MERET: &str = "RenameUseSize";

/// Egy átnevezendő kép a dátum- és méretutótaghoz ismert metaadatokkal.
pub(super) struct Atnevezendo {
    ut: PathBuf,
    datum: Option<String>,
    meret: Option<(u32, u32)>,
}

pub(super) fn szures(uj: &str, regi: &str) -> String {
    if uj.chars().any(|c| "\\/:*?\"<>|".contains(c)) {
        regi.to_owned()
    } else {
        uj.chars().take(200).collect()
    }
}

fn engedelyezett(nev: &str, nyitott: &str, jelolok: (bool, bool)) -> bool {
    !nev.trim().is_empty() && (nev.trim() != nyitott.trim() || jelolok.0 || jelolok.1)
}

/// A Példa sor rögzített mintákkal, mint a PicasaPy `renameSamplePreview`-ja.
fn minta(nev: &str, jelolok: (bool, bool)) -> String {
    if nev.trim().is_empty() {
        return String::new();
    }
    let datum = if jelolok.0 {
        " 08-01-2004 2-30-45 PM"
    } else {
        ""
    };
    let meret = if jelolok.1 { " 640x480" } else { "" };
    format!("Példa: {}{datum}{meret}.jpg", nev.trim())
}

pub(super) fn allapot_frissit(app: &AppWindow, nev: &str) {
    let f = app.global::<AthelyezesAllapot>();
    let jelolok = (f.get_atnevezes_datum(), f.get_atnevezes_meret());
    f.set_atnevezes_engedelyezett(engedelyezett(nev, &f.get_atnevezes_nyitott_nev(), jelolok));
    f.set_atnevezes_minta(minta(nev, jelolok).into());
}

/// A tárolt jelölőállás alkalmazása a nyitott párbeszédre is.
pub(super) fn jelolok_frissit(app: &AppWindow, jelolok: (bool, bool)) {
    let f = app.global::<AthelyezesAllapot>();
    f.set_atnevezes_datum(jelolok.0);
    f.set_atnevezes_meret(jelolok.1);
    if f.get_lap() == AthelyezesLap::Atnevezes {
        allapot_frissit(app, &f.get_atnevezes_nev().clone());
    }
}

/// A felvétel ideje fájlnév-utótagnak, területi formában (PicasaPy `format_taken_at`):
/// a rövid dátumforma 4 jegyű évvel, mögötte a rövid időforma másodperccel, a tiltott
/// fájlnév-karakterek `-`-re cserélve. Idő nélküli értéknél csak a dátum.
fn datum_utotag(iso: &str, nyelv: &str) -> String {
    let szoveg = iso.trim();
    let reszek: Vec<&str> = szoveg.split(['-', 'T', ':', ' ']).collect();
    let szam = |i: usize| reszek.get(i).and_then(|r| r.parse::<u32>().ok());
    let (Some(ev), Some(ho), Some(nap)) = (szam(0), szam(1), szam(2)) else {
        return biztonsagos(&szoveg.chars().take(10).collect::<String>());
    };
    if !(1..=12).contains(&ho) || !(1..=31).contains(&nap) {
        return biztonsagos(&szoveg.chars().take(10).collect::<String>());
    }
    let datum = if nyelv.starts_with("hu") {
        format!("{ev:04}. {ho:02}. {nap:02}.")
    } else if nyelv.starts_with("en_GB") {
        format!("{nap:02}/{ho:02}/{ev:04}")
    } else if nyelv.starts_with("en") {
        format!("{ho}-{nap}-{ev:04}")
    } else if nyelv.starts_with("de") {
        format!("{nap:02}.{ho:02}.{ev:04}")
    } else if nyelv.starts_with("fi") {
        // a finn rövid dátum alakja: d.M.yyyy
        format!("{nap}.{ho}.{ev:04}")
    } else {
        format!("{ev:04}-{ho:02}-{nap:02}")
    };
    match (szam(3), szam(4), szam(5)) {
        (Some(ora), Some(perc), Some(mp)) if ora < 24 && perc < 60 && mp < 60 => {
            let ido = if nyelv.starts_with("hu") {
                // a QLocale rövid időformája magyarul kezdő nulla nélkül: H:mm
                format!("{ora}-{perc:02}-{mp:02}")
            } else if nyelv.starts_with("en") && !nyelv.starts_with("en_GB") {
                let (ora12, napszak) = match ora {
                    0 => (12, "AM"),
                    1..=11 => (ora, "AM"),
                    12 => (12, "PM"),
                    _ => (ora - 12, "PM"),
                };
                format!("{ora12}-{perc:02}-{mp:02} {napszak}")
            } else if nyelv.starts_with("fi") {
                // a finn rövid idő alakja pontokkal: H.mm.ss
                format!("{ora}.{perc:02}.{mp:02}")
            } else {
                format!("{ora:02}-{perc:02}-{mp:02}")
            };
            biztonsagos(&format!("{datum} {ido}"))
        }
        _ => biztonsagos(&datum),
    }
}

fn biztonsagos(szoveg: &str) -> String {
    szoveg
        .replace(|c| "\\/:*?\"<>|".contains(c), "-")
        .trim()
        .to_owned()
}

/// A területi beállítás választása: az LC_ALL előzi az LC_TIME és a LANG
/// értékét, Windowson a rendszer beállítása jön utána, mint a QLocale.system().
fn nyelv_valasztas(kornyezet: [Option<String>; 3], rendszer: Option<String>) -> String {
    kornyezet
        .into_iter()
        .chain([rendszer])
        .flatten()
        .find(|ertek| !ertek.trim().is_empty())
        .map(|ertek| ertek.trim().replace('-', "_"))
        .unwrap_or_else(|| "hu".to_owned())
}

/// Windowson nincs LC_TIME és LANG, a felhasználó területi beállítását a
/// rendszer adja, kötőjeles alakban, például hu-HU.
#[cfg(windows)]
fn rendszer_beallitas() -> Option<String> {
    let mut parancs = std::process::Command::new("powershell.exe");
    parancs.args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "[Globalization.CultureInfo]::CurrentCulture.Name",
    ]);
    std::os::windows::process::CommandExt::creation_flags(&mut parancs, 0x0800_0000);
    let kimenet = parancs.output().ok().filter(|k| k.status.success())?;
    Some(String::from_utf8_lossy(&kimenet.stdout).trim().to_owned())
}

#[cfg(not(windows))]
fn rendszer_beallitas() -> Option<String> {
    None
}

fn rendszer_nyelv() -> String {
    nyelv_valasztas(
        [
            std::env::var("LC_ALL").ok(),
            std::env::var("LC_TIME").ok(),
            std::env::var("LANG").ok(),
        ],
        rendszer_beallitas(),
    )
}

/// Az alapnév a jelölők utótagjaival; hiányzó metaadatnál az utótag kimarad.
fn torzs(alap: &str, kep: &Atnevezendo, jelolok: (bool, bool), nyelv: &str) -> String {
    let mut reszek = vec![alap.to_owned()];
    if let (true, Some(datum)) = (jelolok.0, &kep.datum) {
        reszek.push(datum_utotag(datum, nyelv));
    }
    if let (true, Some((szel, mag))) = (jelolok.1, kep.meret) {
        if szel > 0 && mag > 0 {
            reszek.push(format!("{szel}x{mag}"));
        }
    }
    reszek.join(" ")
}

fn cel_nev(
    alap: &str,
    ut: &PathBuf,
    szabad: &dyn Fn(&PathBuf) -> Result<bool, String>,
) -> Result<String, String> {
    let ext = ut
        .extension()
        .map_or_else(String::new, |e| format!(".{}", e.to_string_lossy()));
    let nev = |torzs: &str| format!("{torzs}{ext}");
    // csak kis- és nagybetűs változásnál Windowson a cél maga a forrás,
    // ezért nem jár sorszám-utótag; máshol a külön létező cél foglalt
    #[cfg(windows)]
    let csak_betu = nev(alap).to_lowercase() == fajlnev(ut).to_lowercase();
    #[cfg(not(windows))]
    let csak_betu = nev(alap) == fajlnev(ut);
    if csak_betu || szabad(&ut.with_file_name(nev(alap)))? {
        return Ok(nev(alap));
    }
    let (gyoker, elso) = alap
        .rsplit_once('-')
        .and_then(|(g, sz)| sz.parse::<u32>().ok().map(|n| (g.to_owned(), n + 1)))
        .unwrap_or_else(|| (alap.to_owned(), 1));
    for szam in elso..4096 {
        let jelolt = format!("{gyoker}-{szam:03}");
        if szabad(&ut.with_file_name(nev(&jelolt)))? {
            return Ok(nev(&jelolt));
        }
    }
    Err("a névkeresés kimerítette a 4096 próbálkozásos keretet".to_owned())
}

fn fajlnev(ut: &Path) -> String {
    ut.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
/// Végrehajtás háttérszálon; visszaadja a kihagyottak üzenetét és a célutakat.
fn vegrehajt(
    kepek: &[Atnevezendo],
    alap: &str,
    jelolok: (bool, bool),
) -> (Option<String>, Vec<PathBuf>) {
    let szabad = |ut: &PathBuf| match ut.symlink_metadata() {
        Ok(_) => Ok(false),
        Err(hiba) if hiba.kind() == ErrorKind::NotFound => Ok(true),
        Err(hiba) => Err(format!("{}: {hiba}", ut.display())),
    };
    let nyelv = rendszer_nyelv();
    let mut kihagyott = Vec::new();
    let mut celok = Vec::new();
    for kep in kepek {
        let ut = &kep.ut;
        let nev = match cel_nev(&torzs(alap, kep, jelolok, &nyelv), ut, &szabad) {
            Ok(nev) => nev,
            // a cél ellenőrzésének hibája csak ezt a fájlt hagyja ki, a
            // köteg a következő fájllal folytatódik
            Err(hiba) => {
                crate::naplo(&format!("atnevezes: {}: {hiba}", ut.display()));
                kihagyott.push(fajlnev(ut));
                continue;
            }
        };
        let cel = ut.with_file_name(&nev);
        if cel == *ut {
            celok.push(cel);
            continue;
        }
        // árva ini-szakasz célja elutasítva, az idegen adat nem kerül a képre (rename.py:73)
        if pr_ini::iras::van_szakasz(&cel.with_file_name(".picasa.ini"), &nev).unwrap_or(true) {
            kihagyott.push(fajlnev(ut));
            continue;
        }
        let terv = VegrehajtasiTerv {
            muvelet: MuveletFajta::Athelyezes,
            hazirend: UtkozesHazirend::Atnevezes,
            celmappa: ut.parent().map(PathBuf::from).unwrap_or_default(),
            megall_hibanal: false,
            lepesek: vec![FajlTerv {
                forras: ut.clone(),
                teendo: FajlTeendo::Athelyezes,
                celnev: Some(nev),
                cel_ut: Some(cel.clone()),
            }],
        };
        let eredmeny =
            athelyezes::vegrehajt(&terv, &athelyezes::Muveletek::valodi(), &mut |_, _| {});
        if eredmeny.hibas.is_empty() {
            celok.push(cel);
        } else {
            for (forras, hiba) in &eredmeny.hibas {
                crate::naplo(&format!("atnevezes: {}: {hiba}", forras.display()));
            }
            kihagyott.push(fajlnev(ut));
        }
    }
    let uzenet = (!kihagyott.is_empty()).then(|| format!("Kihagyva: {}", kihagyott.join(", ")));
    (uzenet, celok)
}

pub(super) fn ablak(app: &AppWindow, kezelo: &mut AthelyezesKezelo, kepek: Vec<Atnevezendo>) {
    let f = app.global::<AthelyezesAllapot>();
    let nev = match kepek.as_slice() {
        [egy] => egy
            .ut
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        _ => String::new(),
    };
    f.set_atnevezes_nyitott_nev(nev.clone().into());
    f.set_atnevezes_nev(nev.clone().into());
    f.set_atnevezes_db(i32::try_from(kepek.len()).unwrap_or(0));
    jelolok_frissit(app, kezelo.jelolok);
    allapot_frissit(app, &nev);
    f.set_lap(AthelyezesLap::Atnevezes);
    kezelo.szakasz = Szakasz::Atnevezes(kepek);
}

/// Párbeszédválasz: 0 Mégse, 1 Átnevezés, 4 Dátum-jelölő, 5 Képfelbontás-jelölő.
pub(super) fn valasz(
    kezelo: &mut AthelyezesKezelo,
    app: &AppWindow,
    kepek: Vec<Atnevezendo>,
    kod: i32,
) {
    let f = app.global::<AthelyezesAllapot>();
    let alap = f.get_atnevezes_nev().trim().to_owned();
    match kod {
        4 | 5 => {
            if kod == 4 {
                kezelo.jelolok.0 = !kezelo.jelolok.0;
            } else {
                kezelo.jelolok.1 = !kezelo.jelolok.1;
            }
            jelolok_frissit(app, kezelo.jelolok);
            kezelo.szakasz = Szakasz::Atnevezes(kepek);
        }
        0 => bezar(app),
        _ if !engedelyezett(&alap, &f.get_atnevezes_nyitott_nev(), kezelo.jelolok) => {
            kezelo.szakasz = Szakasz::Atnevezes(kepek);
        }
        _ => {
            bezar(app);
            let jelolok = kezelo.jelolok;
            let (ki, be) = mpsc::channel();
            kezelo.szal = Some(std::thread::spawn(move || {
                let _ = ki.send(vegrehajt(&kepek, &alap, jelolok));
            }));
            kezelo.szakasz = Szakasz::AtnevezesVegrehajtas(be);
        }
    }
}

impl Kezelo {
    pub(crate) fn atnevezes_nyitas(&mut self, app: &AppWindow) {
        if !matches!(self.athelyezes.szakasz, Szakasz::Nyugalom) {
            return;
        }
        let kepek: Vec<Atnevezendo> = {
            let allapot = self.allapot.borrow();
            let utak = if app.get_nezo_nyitva() {
                allapot
                    .nezett
                    .and_then(|id| allapot.fotok.get(id))
                    .map(|foto| foto.ut.clone())
                    .into_iter()
                    .collect()
            } else {
                allapot.kijelolt_utak()
            };
            utak.into_iter()
                .map(|ut| {
                    let adat = allapot.felirat_adatok().get(ut.as_os_str());
                    Atnevezendo {
                        datum: adat.and_then(|a| a.felveteli_ido.clone()),
                        meret: adat.and_then(|a| match (a.szelesseg, a.magassag) {
                            (Some(szel), Some(mag)) => Some((szel, mag)),
                            _ => None,
                        }),
                        ut,
                    }
                })
                .collect()
        };
        if kepek.is_empty() {
            return;
        }
        // a jelölők tárolt állása az első nyitáskor, háttérszálon töltődik
        if self.athelyezes.jelolo_mentett.is_none() && self.athelyezes.jelolo_betoltes.is_none() {
            match self.gyorstar.clone() {
                Some(gyorstar) => {
                    let (ki, be) = mpsc::channel();
                    let _ = std::thread::spawn(move || {
                        let igaz = |kulcs: &str| {
                            beallitas_tar::ertek(&gyorstar, kulcs)
                                .is_some_and(|ertek| ertek.eq_ignore_ascii_case("true"))
                        };
                        let _ = ki.send((igaz(KULCS_DATUM), igaz(KULCS_MERET)));
                    });
                    self.athelyezes.jelolo_betoltes = Some(be);
                }
                None => self.athelyezes.jelolo_mentett = Some(self.athelyezes.jelolok),
            }
        }
        ablak(app, &mut self.athelyezes, kepek);
    }

    /// Az áthelyezés üteme, a jelölők mentésével és a kijelölés visszaállításával.
    pub(crate) fn atnevezes_utem(&mut self, app: &AppWindow) {
        // az áthelyezés ütemét ütemenként egyszer a felület hívja, így az új album nem vész el
        // kapcsoláskor mentődik, háttérszálon, mint a PicasaPy QSettings-írása
        if self
            .athelyezes
            .jelolo_mentett
            .is_some_and(|mentett| mentett != self.athelyezes.jelolok)
        {
            let jelolok = self.athelyezes.jelolok;
            self.athelyezes.jelolo_mentett = Some(jelolok);
            if let Some(gyorstar) = self.gyorstar.clone() {
                let _ = std::thread::spawn(move || {
                    let _ = beallitas_tar::kiir(
                        &gyorstar,
                        &[
                            (KULCS_DATUM, TaroltErtek::Logikai(jelolok.0)),
                            (KULCS_MERET, TaroltErtek::Logikai(jelolok.1)),
                        ],
                    );
                });
            }
        }
        // a kijelölés a célutakra áll vissza, amint a rács frissülése megérkezik
        if self.athelyezes.kijeloles_celok.is_empty() {
            return;
        }
        if self
            .athelyezes
            .kijeloles_hatarido
            .is_some_and(|hatarido| std::time::Instant::now() > hatarido)
        {
            self.athelyezes.kijeloles_celok.clear();
            return;
        }
        let idk: Option<Vec<usize>> = {
            let allapot = self.allapot.borrow();
            self.athelyezes
                .kijeloles_celok
                .iter()
                .map(|cel| allapot.fotok.iter().position(|foto| &foto.ut == cel))
                .collect()
        };
        if let Some(idk) = idk {
            self.athelyezes.kijeloles_celok.clear();
            for (i, id) in idk.into_iter().enumerate() {
                self.kijeloles.kattintas(id, i > 0, false, None);
            }
            self.kijeloles_frissites(app);
            if app.get_nezo_nyitva() {
                if let Some(Ok(id)) = self
                    .kijeloles
                    .kijelolt()
                    .first()
                    .map(|id| i32::try_from(*id))
                {
                    app.invoke_kep_megnyitva(id);
                }
            }
        }
    }
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use crate::athelyezes::tesztek::{ir, Tar};
    use crate::felulet::racs_tesztek::Proba;
    use crate::racsmodell::Allapot;
    use slint::platform::{Key, WindowEvent};
    use slint::{ComponentHandle, SharedString};
    use std::time::Duration;
    #[test]
    fn a_celnev_es_a_bevitel_a_picasapy_szabalyat_koveti() {
        let foglalt = ["nyaralas.jpg", "nyaralas-001.jpg", "kep-2.jpg"];
        let szabad = |ut: &PathBuf| {
            let nev = ut.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            Ok(!foglalt.contains(&nev))
        };
        let a = PathBuf::from("/kepek/a.jpg");
        for (alap, vart) in [("nyaralas", "nyaralas-002.jpg"), ("kep-2", "kep-003.jpg")] {
            assert_eq!(cel_nev(alap, &a, &szabad).ok().as_deref(), Some(vart));
        }
        assert!(matches!(cel_nev("b", &a, &|_| Ok(false)), Err(h) if h.contains("4096")));
        assert!(cel_nev("b", &a, &|_| Err("hiba".to_owned())).is_err());
        assert_eq!(szures("a/b", "regi"), "regi");
        assert_eq!(szures(&"x".repeat(201), "").chars().count(), 200);
        assert!(
            !engedelyezett("   ", "", (true, true))
                && !engedelyezett("a", "a", (false, false))
                && engedelyezett("a", "a", (true, false))
                && engedelyezett("b", "a", (false, false))
        );
        // területi dátumforma 14 és 9 órakor, a PicasaPy mérése szerint
        for (iso, nyelv, vart) in [
            ("2004-08-01T14:30:45", "hu_HU", "2004. 08. 01. 14-30-45"),
            ("2004-08-01T14:30:45", "en_US", "8-1-2004 2-30-45 PM"),
            ("2004-08-01T14:30:45", "de_DE", "01.08.2004 14-30-45"),
            ("2004-08-01", "hu_HU", "2004. 08. 01."),
            ("2004-08-01T09:30:45", "hu_HU", "2004. 08. 01. 9-30-45"),
            ("2004-08-01T09:30:45", "de_DE", "01.08.2004 09-30-45"),
            ("2004-08-01T09:30:45", "en_US", "8-1-2004 9-30-45 AM"),
            ("2004-08-01T09:30:45", "en_GB", "01-08-2004 09-30-45"),
            ("2004-08-01T14:30:45", "fi_FI", "1.8.2004 14.30.45"),
        ] {
            assert_eq!(datum_utotag(iso, nyelv), vart);
        }
        let kep = Atnevezendo {
            ut: a.clone(),
            datum: Some("2004-08-01T14:30:45".to_owned()),
            meret: Some((640, 480)),
        };
        assert_eq!(
            torzs("nyar", &kep, (true, true), "hu_HU"),
            "nyar 2004. 08. 01. 14-30-45 640x480"
        );
        assert_eq!(torzs("nyar", &kep, (false, false), "hu_HU"), "nyar");
        // az LC_ALL előzi az LC_TIME értékét, Windowson a rendszeré jön
        assert_eq!(
            nyelv_valasztas(
                [Some("fi_FI".into()), Some("de_DE".into()), None],
                Some("hu-HU".into())
            ),
            "fi_FI"
        );
        assert_eq!(
            nyelv_valasztas([None, None, None], Some("hu-HU".into())),
            "hu_HU"
        );
        // csak kis- és nagybetűs változásnál Windowson nincs sorszám-utótag,
        // máshol a külön létező cél foglalt, ezért sorszám jár
        #[cfg(windows)]
        let vart_betu = "A.jpg";
        #[cfg(not(windows))]
        let vart_betu = "A-001.jpg";
        assert_eq!(
            cel_nev("A", &a, &|ut| Ok(!ut.ends_with("A.jpg")))
                .ok()
                .as_deref(),
            Some(vart_betu)
        );
        assert_eq!(
            minta("a", (true, true)),
            "Példa: a 08-01-2004 2-30-45 PM 640x480.jpg"
        );
    }
    #[test]
    fn a_koteg_hibas_fajl_utan_is_folytatodik() -> Result<(), String> {
        let tar = Tar::uj("atnevezes-koteg")?;
        let mappa = tar.mappa("kepek")?;
        ir(&mappa.join("akadaly"), b"x")?;
        ir(&mappa.join("b.jpg"), b"ketto")?;
        // az első út ellenőrzése nem NotFound hibát ad, a második átneveződik
        let kepek = vec![
            Atnevezendo {
                ut: mappa.join("akadaly").join("a.jpg"),
                datum: None,
                meret: None,
            },
            Atnevezendo {
                ut: mappa.join("b.jpg"),
                datum: None,
                meret: None,
            },
        ];
        let (uzenet, celok) = vegrehajt(&kepek, "nyar", (false, false));
        assert_eq!(uzenet.as_deref(), Some("Kihagyva: a.jpg"));
        assert_eq!(celok, [mappa.join("nyar.jpg")]);
        assert!(mappa.join("nyar.jpg").exists());
        Ok(())
    }
    #[test]
    fn a_sorszamozas_a_bejovo_sorrendet_koveti() -> Result<(), String> {
        let tar = Tar::uj("atnevezes-sorrend")?;
        let mappa = tar.mappa("kepek")?;
        ir(&mappa.join("c.jpg"), b"c")?;
        ir(&mappa.join("a.jpg"), b"a")?;
        // a rács látható sorrendje c, a: az első kapja a sorszám nélküli nevet
        let kep = |nev: &str| Atnevezendo {
            ut: mappa.join(nev),
            datum: None,
            meret: None,
        };
        let (uzenet, celok) = vegrehajt(&[kep("c.jpg"), kep("a.jpg")], "kep", (false, false));
        assert_eq!(uzenet, None);
        assert_eq!(celok, [mappa.join("kep.jpg"), mappa.join("kep-001.jpg")]);
        Ok(())
    }
    fn utemek(p: &mut Proba, db: usize) {
        for _ in 0..db {
            slint::platform::update_timers_and_animations();
            p.kezelo.utem(&p.app);
        }
    }
    fn rajzol(p: &Proba) {
        let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
        p.ablak.request_redraw();
        let _ = p.ablak.draw_if_needed(|r| {
            r.render(&mut puffer, 1000);
        });
    }
    fn var(p: &mut Proba, mit: &str, f: impl Fn(&Proba) -> bool) -> Result<(), String> {
        for _ in 0..1000 {
            if f(p) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(20));
            utemek(p, 1);
        }
        Err(format!("nem következett be: {mit}"))
    }
    fn f(p: &Proba) -> AthelyezesAllapot<'_> {
        p.app.global()
    }
    fn lap_var(p: &mut Proba, vart: AthelyezesLap) -> Result<(), String> {
        var(p, "a lap", |p| f(p).get_lap() == vart)
    }
    fn billentyu(p: &mut Proba, szoveg: SharedString) {
        let ablak = p.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: szoveg.clone(),
        });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: szoveg });
        utemek(p, 2);
        rajzol(p);
    }
    #[test]
    fn a_f2_parbeszed_atnevezi_a_kijelolt_kepet_es_a_racs_frissul() -> Result<(), String> {
        let tar = Tar::uj("atnevezes-felulet")?;
        let (lib, gyorstar) = (tar.mappa("Képtár")?, tar.mappa("gyorstar")?);
        let forras = lib.join("Nyári képek");
        ir(&forras.join("a.jpg"), b"egy")?;
        ir(&forras.join("b.jpg"), b"ketto")?;
        ir(
            &forras.join(".picasa.ini"),
            "[a.jpg]\r\ncaption=Tópart\r\n[bnyar.jpg]\r\ncaption=Idegen\r\n".as_bytes(),
        )?;
        let lap = |p: &Proba| p.app.global::<AthelyezesAllapot>().get_lap();
        let mut p = Proba::uj(680)?;
        let munkak = std::sync::Arc::clone(&p.kezelo.munkak);
        *p.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
        p.kezelo.modell.ujraepit();
        p.kezelo.indulo = super::super::super::InduloAllapot::default();
        p.kezelo.gyorstar = Some(gyorstar.clone());
        p.kezelo.olvasd_be(&gyorstar, &[lib], true);
        p.kezelo.varj_indulora(&p.app, Duration::from_secs(20))?;
        utemek(&mut p, 3);
        rajzol(&p);
        // az új album eredményét az átnevezés üteme nem dobja el, egy hívás ütemenként
        let (ki, be) = mpsc::channel();
        let _ = ki.send(Ok(("album-az".to_owned(), Some("Album".to_owned()))));
        p.kezelo.athelyezes.szakasz = Szakasz::UjAlbum(be);
        p.kezelo.atnevezes_utem(&p.app);
        assert!(matches!(p.kezelo.athelyezes.szakasz, Szakasz::UjAlbum(_)));
        assert_eq!(
            p.kezelo
                .athelyezes
                .utem(&p.app)
                .map(|(az, _)| az)
                .as_deref(),
            Some("album-az")
        );
        let id = |p: &Proba, nev: &str| {
            let allapot = p.kezelo.allapot.borrow();
            allapot
                .fotok
                .iter()
                .position(|foto| foto.ut == forras.join(nev))
                .ok_or_else(|| format!("nincs a rácsban: {nev}"))
        };
        p.kep_kattintas(id(&p, "a.jpg")?, &[])?;
        utemek(&mut p, 2);
        billentyu(&mut p, Key::F2.into());
        lap_var(&mut p, AthelyezesLap::Atnevezes)?;
        assert_eq!(f(&p).get_atnevezes_nev(), "a");
        assert!(!f(&p).get_atnevezes_engedelyezett());
        for karakter in ["x", "/", "y"] {
            billentyu(&mut p, karakter.into());
        }
        assert_eq!(f(&p).get_atnevezes_nev(), "xy");
        assert!(f(&p).get_atnevezes_engedelyezett());
        p.kattint(524.0, 427.0, &[]);
        assert!(
            p.kezelo.athelyezes.szal.is_some(),
            "a szál fogantyúja megmarad"
        );
        var(&mut p, "az átnevezett fájl", |_| {
            forras.join("xy.jpg").exists()
        })?;
        assert!(!forras.join("a.jpg").exists());
        // Windowson az ini írása a fájl megjelenése után érkezhet: megvárjuk a szakaszt is
        var(&mut p, "az ini új szakasza", |_| {
            std::fs::read_to_string(forras.join(".picasa.ini"))
                .is_ok_and(|ini| ini.contains("[xy.jpg]"))
        })?;
        let ini = std::fs::read_to_string(forras.join(".picasa.ini")).map_err(|h| h.to_string())?;
        assert!(
            ini.contains("[xy.jpg]") && ini.contains("caption=Tópart"),
            "{ini}"
        );
        var(&mut p, "a rács frissülése", |p| {
            p.kezelo
                .allapot
                .borrow()
                .fotok
                .iter()
                .any(|foto| foto.ut == forras.join("xy.jpg"))
        })?;
        // a kijelölés az átnevezett képre áll vissza, kattintás nélkül
        var(&mut p, "a kijelölés visszaállítása", |p| {
            id(p, "xy.jpg").is_ok_and(|id| p.kezelo.kijeloles.kijelolt() == [id])
        })?;
        billentyu(&mut p, Key::F2.into());
        lap_var(&mut p, AthelyezesLap::Atnevezes)?;
        // Dátum jelölő: minta és engedélyezés azonos névnél is, mentéssel
        p.kattint(486.0, 349.0, &[]);
        utemek(&mut p, 2);
        assert!(f(&p).get_atnevezes_datum() && f(&p).get_atnevezes_engedelyezett());
        assert_eq!(
            f(&p).get_atnevezes_minta(),
            "Példa: xy 08-01-2004 2-30-45 PM.jpg"
        );
        var(&mut p, "a jelölő mentése", |_| {
            std::fs::read_to_string(gyorstar.join("beallitasok.ini"))
                .is_ok_and(|tartalom| tartalom.contains("RenameUseDate=true"))
        })?;
        // újraindítás után a tárolt állás töltődik vissza
        billentyu(&mut p, Key::Escape.into());
        lap_var(&mut p, AthelyezesLap::Nincs)?;
        p.kezelo.athelyezes.jelolok = (false, false);
        p.kezelo.athelyezes.jelolo_mentett = None;
        billentyu(&mut p, Key::F2.into());
        var(&mut p, "a jelölő visszatöltése", |p| {
            lap(p) == AthelyezesLap::Atnevezes && f(p).get_atnevezes_datum()
        })?;
        p.kattint(486.0, 349.0, &[]);
        utemek(&mut p, 2);
        assert!(!f(&p).get_atnevezes_datum() && !f(&p).get_atnevezes_engedelyezett());
        billentyu(&mut p, " ".into());
        assert!(!f(&p).get_atnevezes_engedelyezett());
        p.kattint(524.0, 427.0, &[]);
        utemek(&mut p, 2);
        assert_eq!(lap(&p), AthelyezesLap::Atnevezes);
        billentyu(&mut p, Key::Escape.into());
        lap_var(&mut p, AthelyezesLap::Nincs)?;
        p.app
            .invoke_kep_megnyitva(i32::try_from(id(&p, "xy.jpg")?).unwrap_or(0));
        utemek(&mut p, 3);
        billentyu(&mut p, Key::F2.into());
        lap_var(&mut p, AthelyezesLap::Atnevezes)?;
        assert_eq!(
            (f(&p).get_atnevezes_db(), f(&p).get_atnevezes_nev().as_str()),
            (1, "xy")
        );
        // nézőben végrehajtva a néző az átnevezett képet mutatja tovább
        billentyu(&mut p, "a".into());
        billentyu(&mut p, "a".into());
        assert_eq!(f(&p).get_atnevezes_nev(), "aa");
        p.kattint(524.0, 427.0, &[]);
        var(&mut p, "a nézőben átnevezett fájl", |_| {
            forras.join("aa.jpg").exists()
        })?;
        var(&mut p, "a néző az átnevezett képen", |p| {
            let allapot = p.kezelo.allapot.borrow();
            allapot
                .nezett
                .and_then(|id| allapot.fotok.get(id))
                .is_some_and(|foto| foto.ut == forras.join("aa.jpg"))
        })?;
        p.app.global::<crate::DiavetitesAllapot>().set_nyitva(true);
        billentyu(&mut p, Key::F2.into());
        utemek(&mut p, 3);
        assert_eq!(lap(&p), AthelyezesLap::Nincs);
        p.app.global::<crate::DiavetitesAllapot>().set_nyitva(false);
        // árva [bnyar.jpg] szakasz: a szakasz nélküli b.jpg átnevezése elutasítva
        p.app.set_nezo_nyitva(false);
        p.kep_kattintas(id(&p, "b.jpg")?, &[])?;
        utemek(&mut p, 2);
        billentyu(&mut p, Key::F2.into());
        lap_var(&mut p, AthelyezesLap::Atnevezes)?;
        // a megnyíló mezőben a régi név ki van jelölve, a gépelés felülírja
        for karakter in ["b", "n", "y", "a", "r"] {
            billentyu(&mut p, karakter.into());
        }
        assert_eq!(f(&p).get_atnevezes_nev(), "bnyar");
        p.kattint(524.0, 427.0, &[]);
        lap_var(&mut p, AthelyezesLap::Hiba)?;
        assert!(forras.join("b.jpg").exists() && !forras.join("bnyar.jpg").exists());
        let ini = std::fs::read_to_string(forras.join(".picasa.ini")).map_err(|h| h.to_string())?;
        assert!(
            ini.contains("[bnyar.jpg]")
                && ini.contains("caption=Idegen")
                && !ini.contains("[b.jpg]"),
            "{ini}"
        );
        Ok(())
    }
}
