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
/// Ennél a hibánál a köteg leáll, mert a többi kép neve sem lenne megtalálható (rename.py).
const KERET_HIBA: &str = "a névkeresés kimerítette a 4096 próbálkozásos keretet";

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
    // a rövid dátum alakja nyelvenként, a PicasaPy méréséből
    let kod = nyelv.split('_').next().unwrap_or_default();
    let datum = match kod {
        "hu" => format!("{ev:04}. {ho:02}. {nap:02}."),
        "en" if nyelv.starts_with("en_GB") => format!("{nap:02}/{ho:02}/{ev:04}"),
        "en" => format!("{ho}-{nap}-{ev:04}"),
        "fr" | "it" | "nl" | "pt" => format!("{nap:02}-{ho:02}-{ev:04}"),
        "es" => format!("{nap}-{ho}-{ev:04}"),
        "pl" | "tr" => format!("{nap}.{ho:02}.{ev:04}"),
        "sk" | "sl" | "sr" => format!("{nap}. {ho}. {ev:04}"),
        "hr" => format!("{nap:02}. {ho:02}. {ev:04}."),
        "zh" => format!("{ev:04}-{ho}-{nap}"),
        "de" | "cs" | "da" | "nb" | "ro" | "uk" | "ru" | "et" | "lv" => {
            format!("{nap:02}.{ho:02}.{ev:04}")
        }
        "fi" if finn(nyelv) => format!("{nap}.{ho}.{ev:04}"),
        _ => format!("{ev:04}-{ho:02}-{nap:02}"),
    };
    match (szam(3), szam(4), szam(5)) {
        (Some(ora), Some(perc), Some(mp)) if ora < 24 && perc < 60 && mp < 60 => {
            let ido = if matches!(kod, "hu" | "cs" | "es" | "sk" | "sr" | "ja") {
                // a rövid időforma ezeken a nyelveken kezdő nulla nélkül áll
                format!("{ora}-{perc:02}-{mp:02}")
            } else if nyelv.starts_with("en") && !nyelv.starts_with("en_GB") {
                let (ora12, napszak) = match ora {
                    0 => (12, "AM"),
                    1..=11 => (ora, "AM"),
                    12 => (12, "PM"),
                    _ => (ora - 12, "PM"),
                };
                format!("{ora12}-{perc:02}-{mp:02} {napszak}")
            } else if finn(nyelv) {
                // a finn rövid idő alakja pontokkal: H.mm.ss
                format!("{ora}.{perc:02}.{mp:02}")
            } else if kod == "da" {
                // a da nyelv rövid idő alakja pontokkal, kezdő nullával
                format!("{ora:02}.{perc:02}.{mp:02}")
            } else {
                format!("{ora:02}-{perc:02}-{mp:02}")
            };
            biztonsagos(&format!("{datum} {ido}"))
        }
        _ => biztonsagos(&datum),
    }
}

/// A filippínó `fil_PH` nem finn.
fn finn(nyelv: &str) -> bool {
    nyelv == "fi" || nyelv.starts_with("fi_")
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
    use crate::elso_inditas::meghajtok::powershell_kimenet;
    powershell_kimenet("[Globalization.CultureInfo]::CurrentCulture.Name")
        .ok()
        .map(|kimenet| String::from_utf8_lossy(&kimenet).trim().to_owned())
}

#[cfg(not(windows))]
fn rendszer_beallitas() -> Option<String> {
    None
}

fn rendszer_nyelv() -> String {
    let kornyezet = [
        std::env::var("LC_ALL").ok(),
        std::env::var("LC_TIME").ok(),
        std::env::var("LANG").ok(),
    ];
    // a rendszer beállítása Windowson folyamatot indít, ezért csak akkor
    // kérjük le, ha a környezeti változók üresek
    let rendszer = kornyezet
        .iter()
        .all(|ertek| {
            ertek
                .as_deref()
                .is_none_or(|szoveg| szoveg.trim().is_empty())
        })
        .then(rendszer_beallitas)
        .flatten();
    nyelv_valasztas(kornyezet, rendszer)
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
    ut: &Path,
    szabad: &dyn Fn(&Path) -> Result<bool, String>,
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
    Err(KERET_HIBA.to_owned())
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
    let szabad = |ut: &Path| match ut.symlink_metadata() {
        Ok(_) => Ok(false),
        Err(hiba) if hiba.kind() == ErrorKind::NotFound => Ok(true),
        Err(hiba) => Err(format!("{}: {hiba}", ut.display())),
    };
    // a területi beállítás csak a dátumhoz kell, Windowson folyamatot indít
    let nyelv = if jelolok.0 {
        rendszer_nyelv()
    } else {
        String::new()
    };
    let mut kihagyott = Vec::new();
    let mut celok = Vec::new();
    for (sorszam, kep) in kepek.iter().enumerate() {
        let ut = &kep.ut;
        let nev = match cel_nev(&torzs(alap, kep, jelolok, &nyelv), ut, &szabad) {
            Ok(nev) => nev,
            // a cél ellenőrzésének hibája csak ezt a fájlt hagyja ki, a
            // köteg a következő fájllal folytatódik
            Err(hiba) => {
                crate::naplo(&format!("atnevezes: {}: {hiba}", ut.display()));
                if hiba == KERET_HIBA {
                    kihagyott.extend(kepek[sorszam..].iter().map(|kep| &kep.ut));
                    break;
                }
                kihagyott.push(ut);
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
            kihagyott.push(ut);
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
            kihagyott.push(ut);
        }
    }
    let nevek: Vec<String> = kihagyott.iter().map(|ut| fajlnev(ut)).collect();
    let uzenet = (!nevek.is_empty()).then(|| format!("Kihagyva: {}", nevek.join(", ")));
    // a kihagyott képek is kijelölve maradnak, csak az átnevezettek cserélődnek; az eltűnt
    // fájl kimarad, mert a rácsban már nem lesz meg
    if !celok.is_empty() {
        celok.extend(kihagyott.into_iter().filter(|ut| ut.exists()).cloned());
    }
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
            if app.get_nezo_nyitva() {
                self.nezett_atnevezve(app, &idk);
                return;
            }
            for (i, id) in idk.into_iter().enumerate() {
                self.kijeloles.kattintas(id, i > 0, false, None);
            }
            self.kijeloles_frissites(app);
        }
    }

    /// A nézőben átnevezett kép nyitva marad, a rács többi kijelölése megmarad.
    fn nezett_atnevezve(&mut self, app: &AppWindow, idk: &[usize]) {
        let Some(&id) = idk.first() else {
            return;
        };
        if !self.kijeloles.kijelolt().contains(&id) {
            self.kijeloles.kattintas(id, true, false, None);
        }
        self.kijeloles_frissites(app);
        if let Ok(id) = i32::try_from(id) {
            app.invoke_kep_megnyitva(id);
        }
    }
}

#[cfg(test)]
#[path = "atnevezes_felulet_tesztek.rs"]
mod tesztek;
