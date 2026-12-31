//! A mappa törlése, eltávolítása, elrejtése, bélyegképfrissítése és névcímke-keresése (#942, #986):
//! a menüpontok, a két kérdés szövege, a tételek engedélyezése, az eltávolítás mentése és az
//! események.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use pr_scan::mappakezelo::{set_scan_state, ScanAllapot};
use pr_scan::scanlist::ScanList;
use pr_scan::Valtozasok;

use crate::beallitas_tar::{figyelt_gyokerek_beolvas, SCANLIST_FAJL};
use crate::munkasok::figyelt_gyokerek::{
    feloldott_utvonal, lathatosagi_listak, sirko_felvetele, sirkovek, sirkovek_visszaallitasa,
};
use crate::munkasok::Mappa;

/// Mit kér a menüpont.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MappaMuvelet {
    Torles,
    Eltavolitas,
    Elrejtes,
    Megjelenites,
    Frissites,
    Nevcimkek,
}

/// Melyik mappára: amelyiknek a helyi menüje nyitva van, vagy a megnyitottra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MappaCel {
    HelyiMenu,
    Megnyitott,
}

/// A program állapotának az a része, amelytől a mappamenü tételei függenek.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct MenuAllapot {
    /// Van megnyitott mappa.
    pub(crate) mappa_nyitva: bool,
    pub(crate) album: bool,
    pub(crate) kereses: bool,
    /// A megnyitott mappa rejtett.
    pub(crate) rejtett: bool,
    /// A helyi menü egy mappáé (nem gyűjteményfejlécé).
    pub(crate) helyi_mappa: bool,
}

impl MenuAllapot {
    /// A PicasaPy szabályai: albumnézetben a főmenü tételei nem mappára hatnak, keresés közben
    /// nincs törlés, megjeleníteni csak rejtett mappát lehet.
    pub(crate) fn engedelyezett(&self, muvelet: MappaMuvelet, cel: MappaCel) -> bool {
        match cel {
            MappaCel::HelyiMenu => self.helyi_mappa,
            MappaCel::Megnyitott if muvelet == MappaMuvelet::Frissites => true,
            MappaCel::Megnyitott => {
                self.mappa_nyitva
                    && !self.album
                    && match muvelet {
                        MappaMuvelet::Torles => !self.kereses,
                        MappaMuvelet::Megjelenites => self.rejtett,
                        MappaMuvelet::Eltavolitas
                        | MappaMuvelet::Elrejtes
                        | MappaMuvelet::Frissites
                        | MappaMuvelet::Nevcimkek => true,
                    }
            }
        }
    }
}

/// A menüpont művelete; a saját mappamenün kívüli tételnek nincs.
pub(crate) fn menu_muvelet(azonosito: &str) -> Option<(MappaMuvelet, MappaCel)> {
    use MappaCel::{HelyiMenu, Megnyitott};
    use MappaMuvelet::{Elrejtes, Eltavolitas, Frissites, Megjelenites, Nevcimkek, Torles};
    Some(match azonosito {
        "folderMenuDeleteFolder" => (Torles, HelyiMenu),
        "folderMenuRemoveFromPicasa" | "hierMenuRemoveFromPicasa" => (Eltavolitas, HelyiMenu),
        "folderMenuRefreshThumbnails" => (Frissites, HelyiMenu),
        "folderMenuAddNameTags" => (Nevcimkek, HelyiMenu),
        "menuFolderDelete" => (Torles, Megnyitott),
        "menuFolderRemoveFromPicasa" => (Eltavolitas, Megnyitott),
        "menuFolderHide" => (Elrejtes, Megnyitott),
        "menuFolderShow" => (Megjelenites, Megnyitott),
        "refresh-thumbnails" => (Frissites, Megnyitott),
        _ => return None,
    })
}

/// A törlés kérdése a mappa nevével.
pub(crate) fn torles_kerdese(mappa: &Path) -> String {
    let nev = mappa
        .file_name()
        .unwrap_or(mappa.as_os_str())
        .to_string_lossy();
    format!("Biztosan a Lomtárba helyezi a(z) \u{201e}{nev}\" mappát és a teljes tartalmát?")
}

/// Az eltávolítás kérdése a mappa teljes útjával.
pub(crate) fn eltavolitas_kerdese(mappa: &Path) -> String {
    format!(
        "Eltávolítja a(z) \u{201e}{}\u{201d} mappát és a hozzá tartozó almappákat?",
        mappa.display()
    )
}

/// Az eltávolítás utáni beállítás, ahogy a Mappakezelő OK-ja is átadja.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Mentett {
    pub(crate) figyelt: Vec<String>,
    pub(crate) kizart: Vec<String>,
    pub(crate) befoglalo: Vec<String>,
}

/// A sikertelen lomtárba helyezés szövege, és hogy a mappa közben mégis eltűnt-e a lemezről. Az
/// utóbbit a törlő szál nézi meg: akadozó hálózati meghajtónál a felület szála megállna rajta.
#[derive(Debug)]
pub(crate) struct TorlesiHiba {
    pub(crate) szoveg: String,
    pub(crate) eltunt: bool,
}

impl TorlesiHiba {
    pub(crate) fn uj(ut: &Path, szoveg: String) -> Self {
        Self {
            szoveg,
            eltunt: matches!(fs::symlink_metadata(ut), Err(hiba) if hiba.kind() == io::ErrorKind::NotFound)
                && !pr_scan::levalasztottnak_latszik(ut),
        }
    }
}

/// A mappaművelet üzenetei a felület szála és a háttérszálak között.
pub(crate) enum MappaEsemeny {
    /// A felhasználó jóváhagyta a törlést; a második tag a próbák Lomtára.
    Torles(PathBuf, Option<PathBuf>),
    /// A lomtárba helyezés véget ért.
    Torolve(PathBuf, Result<(), TorlesiHiba>),
    /// A felhasználó jóváhagyta az eltávolítást.
    Eltavolitas(PathBuf),
    /// F5: a megnyitott mappa újraolvasása (PicasaPy `resyncFolder`, #1001).
    Ujraolvasas(PathBuf),
    /// Az F5 olvasása véget ért: a várakozó kérés indulhat.
    UjraolvasasVege,
    /// A mappamenü rejtési kérése után a felületi rácsban is azonnal érvényesített rejtett lista.
    RejtettMappak(Vec<PathBuf>),
    /// Az eltávolítás mentése véget ért.
    Eltavolitva(PathBuf, Result<Mentett, String>),
    BelyegFrissites(PathBuf),
    /// A névcímke-keresés az adott mappa képeire.
    Nevcimkek(PathBuf),
    /// A Mappa főmenü frissítési kérése; a teljes képtárat olvassa újra (#942).
    TeljesFrissites,
    /// Az aktív mappa bélyegképei törlődtek a teljes képtár frissítése előtt.
    TeljesBelyegekTorolve(PathBuf),
    /// A mappa képeinek gyorstárazott bélyegképe törlődött.
    BelyegekTorolve(PathBuf),
    /// A mappa és az almappái friss tartalma a lemezről.
    Ujraolvasva(PathBuf, Valtozasok, Vec<Mappa>),
    /// A képernyőfelvétel egyszeri beolvasása és a célmappa leírása együtt érkezett.
    KepernyofelvetelUjraolvasva(
        PathBuf,
        Valtozasok,
        Vec<Mappa>,
        Box<crate::munkasok::Eredmeny>,
    ),
    /// A mappa friss rácsa után következik a teljes képtár bejárása.
    UjraolvasvaTeljes(PathBuf, Valtozasok, Vec<Mappa>),
    /// Részleges törlés után a mappa teljes részfájának újraolvasása.
    ReszfaUjraolvasas(PathBuf),
}

/// A rövid beállításíró szálak: eldobáskor (kilépéskor) befejezik az írást.
#[derive(Clone, Default)]
pub(crate) struct IroSzalak(Arc<Mutex<Vec<JoinHandle<()>>>>);

impl IroSzalak {
    pub(crate) fn felvesz(&mut self, szal: JoinHandle<()>) {
        let mut g = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        g.retain(|iro| !iro.is_finished());
        g.push(szal);
    }

    /// Az írás a korábban indítottak befejezése után, a kérések sorrendjében fut.
    pub(crate) fn sorban(&mut self, iras: impl FnOnce() + Send + 'static) {
        let mut g = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let korabbiak = std::mem::take(&mut *g);
        g.push(std::thread::spawn(move || {
            for szal in korabbiak {
                let _ = szal.join();
            }
            iras();
        }));
    }

    /// Megvárja a már elindított írószálak végét (a hívó szálon fut, zárat nem tartva).
    pub(crate) fn bevar(&self) {
        loop {
            let szalak = {
                let mut g = self.0.lock().unwrap_or_else(PoisonError::into_inner);
                std::mem::take(&mut *g)
            };
            if szalak.is_empty() {
                return;
            }
            for szal in szalak {
                let _ = szal.join();
            }
        }
    }
}

impl Drop for IroSzalak {
    fn drop(&mut self) {
        self.bevar();
    }
}

/// Egyszerre egy eltávolítás olvassa és írja a két listát, különben az egyik kizárás elveszne.
static ELTAVOLITAS_ZAR: Mutex<()> = Mutex::new(());

/// A meglévő, de olvashatatlan figyelt lista megállítja az eltávolítást: az alapértékkel
/// felülírva a többi figyelt mappa elveszne.
fn figyelt_lista_olvashato(gyorstar: &Path) -> Result<(), String> {
    let uzenet = |hiba: String| format!("a figyelt mappák listája nem olvasható: {hiba}");
    match fs::read(gyorstar.join("watchedfolders.txt")) {
        Ok(bajtok) => pr_scan::watched::read_watched_folders(&bajtok)
            .map(drop)
            .map_err(|hiba| uzenet(hiba.to_string())),
        Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(hiba) => Err(uzenet(hiba.to_string())),
    }
}

/// A mappát kiveszi a programból: a lemezen a képek érintetlenek. A figyelt mappák közül
/// a külön figyelt almappáival együtt kikerül, a bejárási listán kizárt lesz, és sírkövet kap,
/// így a részfája nem tér vissza a következő frissítéskor (#1083). Háttérszálon hívandó.
pub(crate) fn eltavolitas_mentese(
    gyorstar: &Path,
    gyoker: &Path,
    mappa: &Path,
) -> Result<Mentett, String> {
    if !gyorstar.is_dir() {
        return Err("az adatmappa nem található".to_owned());
    }
    let _zar = ELTAVOLITAS_ZAR
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let _scanlista_zar = crate::beallitas_tar::scanlista_iras_zar();
    let cel = feloldott_utvonal(mappa);
    let cel_szoveg = cel
        .to_str()
        .ok_or_else(|| "a mappa útvonala nem menthető szövegként".to_owned())?;
    let alatta = |ut: &String| feloldott_utvonal(Path::new(ut)).starts_with(&cel);

    let mut scanlista = scanlista_olvas(gyorstar)?;
    scanlista.included.retain(|ut| !alatta(ut));
    scanlista.scanned.retain(|ut| !alatta(ut));
    let bajtok = set_scan_state(&mut scanlista, cel_szoveg, ScanAllapot::Kizar);

    figyelt_lista_olvashato(gyorstar)?;
    let regi = figyelt_gyokerek_beolvas(gyorstar, gyoker);
    let figyelt: Vec<String> = regi.iter().filter(|ut| !alatta(ut)).cloned().collect();

    let regi_sirkovek = sirko_felvetele(gyorstar, cel_szoveg)?;
    let uj_figyelt = (figyelt != regi).then_some(figyelt.as_slice());
    listak_irasa(gyorstar, &bajtok, uj_figyelt).map_err(|hiba| {
        match sirkovek_visszaallitasa(gyorstar, &regi_sirkovek) {
            Ok(()) => hiba,
            Err(vissza) => format!("{hiba}; {vissza}"),
        }
    })?;
    let (befoglalo, kizart) = lathatosagi_listak(gyoker, &figyelt, &scanlista, &sirkovek(gyorstar));
    Ok(Mentett {
        kizart,
        befoglalo,
        figyelt,
    })
}

/// A bejárási lista és a változott figyelt lista írása; ha a második nem sikerül, az első a
/// korábbi tartalmára áll vissza.
fn listak_irasa(gyorstar: &Path, bajtok: &[u8], figyelt: Option<&[String]>) -> Result<(), String> {
    let scan_cel = gyorstar.join(SCANLIST_FAJL);
    let regi_scan = fs::read(&scan_cel).ok();
    atomikusan_ir(&scan_cel, bajtok)?;
    if let Some(figyelt) = figyelt {
        let figyelt_cel = gyorstar.join("watchedfolders.txt");
        if let Err(hiba) = atomikusan_ir(
            &figyelt_cel,
            &pr_scan::watched::write_watched_folders(figyelt),
        ) {
            let vissza = regi_scan.map_or_else(
                || match fs::remove_file(&scan_cel) {
                    Ok(()) => Ok(()),
                    Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => Ok(()),
                    Err(hiba) => Err(hiba),
                },
                |bajtok| atomikusan_ir(&scan_cel, &bajtok).map_err(io::Error::other),
            );
            return Err(match vissza {
                Ok(()) => hiba,
                Err(vissza_hiba) => format!(
                    "{hiba}; a korábbi bejárási lista visszaállítása sem sikerült: {vissza_hiba}"
                ),
            });
        }
    }
    Ok(())
}

/// A mentett bejárási lista. Az olvashatatlan fájl hiba: az üres listával felülírva a korábbi
/// kizárások elvesznének.
fn scanlista_olvas(gyorstar: &Path) -> Result<ScanList, String> {
    match fs::read(gyorstar.join(SCANLIST_FAJL)) {
        Ok(bajtok) => pr_scan::scanlist::read_scan_list(&bajtok)
            .map_err(|_| "a bejárási lista nem olvasható".to_owned()),
        Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => Ok(ScanList::default()),
        Err(hiba) => Err(format!("a bejárási lista nem olvasható: {hiba}")),
    }
}

fn atomikusan_ir(cel: &Path, bajtok: &[u8]) -> Result<(), String> {
    let irhatatlan = |hiba: io::Error| format!("a beállítás nem menthető: {hiba}");
    if let Some(szulo) = cel.parent() {
        fs::create_dir_all(szulo).map_err(irhatatlan)?;
    }
    let ideiglenes = cel.with_extension("txt.tmp");
    if let Err(hiba) = fs::write(&ideiglenes, bajtok) {
        let _ = fs::remove_file(&ideiglenes);
        return Err(irhatatlan(hiba));
    }
    if let Err(hiba) = fs::rename(&ideiglenes, cel) {
        let _ = fs::remove_file(&ideiglenes);
        return Err(irhatatlan(hiba));
    }
    Ok(())
}

#[cfg(test)]
#[path = "mappa_muveletek_tesztek.rs"]
mod mappa_torles_942;
