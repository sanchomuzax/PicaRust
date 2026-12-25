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

#[path = "atnevezes_datum.rs"]
mod datum;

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

/// A területi beállítás választása: Windows a rendszerkultúrát, máshol LC_ALL, LC_TIME, LANG.
fn nyelv_valasztas(
    kornyezet: [Option<String>; 3],
    rendszer: Option<String>,
    windows: bool,
) -> String {
    let kivalasztott = if windows {
        rendszer.filter(|ertek| !ertek.trim().is_empty())
    } else {
        kornyezet
            .into_iter()
            .chain([rendszer])
            .flatten()
            .find(|ertek| !ertek.trim().is_empty())
    };
    kivalasztott
        .map(|ertek| ertek.trim().replace('-', "_"))
        .unwrap_or_else(|| "hu".to_owned())
}

/// Windows a futó felhasználó rövid dátum- és időmintáit is a kultúrából veszi.
#[cfg(windows)]
fn rendszer_beallitas() -> datum::Beallitas {
    windows_kimenet().unwrap_or_else(|| datum::beallitas("hu"))
}

#[cfg(windows)]
fn windows_kimenet() -> Option<datum::Beallitas> {
    use crate::elso_inditas::meghajtok::powershell_kimenet;
    const PARANCS: &str = "[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false); $ci = [Globalization.CultureInfo]::CurrentCulture; $d = $ci.DateTimeFormat; [Console]::WriteLine(@($ci.Name, $d.ShortDatePattern, $d.ShortTimePattern, $d.DateSeparator, $d.TimeSeparator, $d.AMDesignator, $d.PMDesignator) -join [char]31)";
    let kimenet = powershell_kimenet(PARANCS).ok()?;
    let szoveg = String::from_utf8_lossy(&kimenet);
    let mut mezok = szoveg.trim_end_matches(['\r', '\n']).split('\x1f');
    let nev = mezok.next()?.to_owned();
    let datum = mezok.next()?;
    let ido = mezok.next()?;
    let datum_elvalaszto = mezok.next()?;
    let ido_elvalaszto = mezok.next()?;
    let delelott = mezok.next()?;
    let delutan = mezok.next()?;
    let nyelv = nyelv_valasztas([None, None, None], Some(nev), true);
    Some(
        datum::windows_beallitas(
            &nyelv,
            datum,
            ido,
            datum_elvalaszto,
            ido_elvalaszto,
            delelott,
            delutan,
        )
        .unwrap_or_else(|| datum::beallitas(&nyelv)),
    )
}

#[cfg(not(windows))]
fn rendszer_beallitas() -> datum::Beallitas {
    let kornyezet = [
        std::env::var("LC_ALL").ok(),
        std::env::var("LC_TIME").ok(),
        std::env::var("LANG").ok(),
    ];
    datum::beallitas(&nyelv_valasztas(kornyezet, None, false))
}

/// Az alapnév a jelölők utótagjaival; hiányzó metaadatnál az utótag kimarad.
fn torzs(
    alap: &str,
    kep: &Atnevezendo,
    jelolok: (bool, bool),
    beallitas: Option<&datum::Beallitas>,
) -> String {
    let mut reszek = vec![alap.to_owned()];
    if let (true, Some(felvetel), Some(beallitas)) = (jelolok.0, &kep.datum, beallitas) {
        reszek.push(datum::datum_utotag_beallitassal(felvetel, beallitas));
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
    let beallitas = jelolok.0.then(rendszer_beallitas);
    let mut kihagyott = Vec::new();
    let mut celok = Vec::new();
    for (sorszam, kep) in kepek.iter().enumerate() {
        let ut = &kep.ut;
        let nev = match cel_nev(&torzs(alap, kep, jelolok, beallitas.as_ref()), ut, &szabad) {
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
        // árva ini-szakasz célja elutasítva, az idegen adat nem kerül a képre;
        // csak betűt váltó átnevezésnél a kép saját szakasza nem akadály
        let foglalt = if athelyezes::sajat_nev(ut, &cel) {
            athelyezes::mas_szakasz_all(ut, &cel)
        } else {
            pr_ini::iras::van_szakasz(&cel.with_file_name(".picasa.ini"), &nev)
        };
        if foglalt.unwrap_or(true) {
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
                allapot.nezo_celkep_ut().into_iter().collect()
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
        // a változás már követte az átnevezést (#718); a kép csak akkor nyílik újra, ha a
        // párosítás nem sikerült
        let nyitando = {
            let allapot = self.allapot.borrow();
            allapot.nezett != Some(id) && allapot.nezo_rejtett_hely().is_none()
        };
        if let Some(id) = i32::try_from(id).ok().filter(|_| nyitando) {
            app.invoke_kep_megnyitva(id);
        }
    }
}

#[cfg(test)]
#[path = "atnevezes_felulet_tesztek.rs"]
mod tesztek;
