//! A képtálca felületi kötése (#967) a PicasaPy `TrayScratchPanel.qml`, `MainTrayBar.qml` és
//! `tray_state_controller.py` szerint: a rács kijelölésének tükre és a megtartott képek az alsó
//! dobozban. A tartalom csak memóriában él; `.picasa.ini`-t csak az albumhoz adás és a csillag
//! ír, háttérszálon (`keptalca_album.rs`).
//!
//! A visszahívások egyszer kötődnek be, a modell végig ugyanaz a `VecModel`, csak a tartalma
//! változik: rajzolás közben új modellt kötni a `for` alá tilos (#905).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
#[cfg(test)]
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::Sender;

#[cfg(test)]
thread_local! {
    // szálanként számol, így a párhuzamosan futó próbák nem zavarják egymást
    static TELJES_FOTOLISTA_BEJARASOK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static NAGY_TALCA_MERES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(crate) fn teszt_teljes_fotolista_bejarasok() -> usize {
    TELJES_FOTOLISTA_BEJARASOK.get()
}

#[cfg(test)]
pub(crate) fn teszt_teljes_fotolista_bejarasok_nullazasa() {
    TELJES_FOTOLISTA_BEJARASOK.set(0);
}

#[cfg(test)]
pub(crate) fn teszt_nagy_talca_meres(engedelyezett: bool) {
    NAGY_TALCA_MERES.set(engedelyezett);
}

use pr_index::AllapotAdat;
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};

use super::{KepTalca, TalcaFoto};
use crate::albumlista::AlbumSorTipus;
use crate::felulet::athelyezes_felulet::{album_a_pontban, cel_a_pontban};
use crate::felulet::csoportos_szerkesztes_felulet::jelek::talca_forgatas_azonosito;
use crate::felulet::oldalsav_felulet::OldalsavKezelo;
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::felulet_generalt::{KeptalcaAllapot, LevelAllapot, TalcaKep};
use crate::racsmodell::Allapot;
use crate::{AppWindow, AthelyezesAllapot, MenuTetel};

#[path = "keptalca_album.rs"]
pub(crate) mod album;

/// Ennyi bélyegkép rajzolódik legfeljebb: a legszélesebb ablakban sem fér ki több a dobozba
/// (12 képpontos cellák, öt sor).
const MAX_LATHATO: usize = 500;

/// A helyi menü (PicasaPy `TrayContextMenu.qml`) és az „Albumhoz adás” menü tételei, amelyek
/// mögött van művelet. A Képernyővédő mögött nincs, ezért szürke.
const MENU_TETELEK: [&str; 10] = [
    "trayMenuViewAndEdit",
    "trayMenuKeepSelection",
    "trayMenuRemoveSelection",
    "trayMenuRotateRight",
    "trayMenuRotateLeft",
    "trayMenuLocate",
    "trayMenuProperties",
    "trayAddToStarredPhotosItem",
    "trayAddToAlbumItem",
    "trayAddToNewAlbumItem",
];
/// A futásidőben épülő albumtételek azonosítója: `trayAddToAlbumItem:<token>`.
const ALBUM_ELOTAG: &str = "trayAddToAlbumItem:";

/// A tálca kérése a rács kezelőjéhez, illetve a háttérszál válasza.
pub(crate) enum TalcaEsemeny {
    /// „Megjelenítés és szerkesztés”: a rács első kijelölt képe.
    Megjelenites,
    /// A rács kijelölésének csillagai fordulnak (PicasaPy `toggleStarMany`).
    Csillag,
    /// A képek a megadott albumba.
    AlbumhozAd(String, Vec<PathBuf>),
    /// A képek kikerülnek a megadott albumból (#990).
    AlbumbolKivesz(String, Vec<PathBuf>),
    /// A felső sor csillaggombja: több kijelöltnél mind, különben a fókuszkép (#967).
    CsillagGomb,
    /// Új album a rács kijelölt képeivel.
    UjAlbum,
    /// Új album a célra ejtett képekkel.
    UjAlbumKepekkel(Vec<PathBuf>),
    /// Új album a kép helyi menüjéből, a kijelölt vagy a nézett képpel (#990).
    KepmenuUjAlbum,
    /// A tálcáról mappára húzott képek.
    Athelyezes(Vec<PathBuf>, PathBuf),
    /// Az albumba írás vége: a token, a képek, a hiba és hogy vágólapról érkezett-e.
    AlbumKesz(String, Vec<PathBuf>, Result<(), String>, bool),
    /// A kivétel vége: a token, a képek és a hiba.
    AlbumbolKiveve(String, Vec<PathBuf>, Result<(), String>),
    /// Az E-mail parancs (#983): a tálca gombja, a Fájl menü és a Ctrl+E.
    Level,
    /// A 20 kép fölötti kérdés válasza.
    LevelValasz(bool),
    /// A küldés indítása véget ért: a hiba, ha volt.
    LevelKesz(Result<(), String>),
    /// A mellékletek elkészültek, a levelező most indul.
    LevelElkeszult,
    /// A mellékletek elkészültek, jön a levelező-választó (a levelező nevével).
    LevelValasztoNyit(crate::level::Mellekletek, Option<String>),
    /// A választó válasza: küldés a rendszer levelezőjével, vagy bezárás.
    LevelValaszto(bool),
    /// A csillagok írása elkészült: a megkért utak, a kiírt új állapotok és a hiba.
    CsillagKesz(Vec<PathBuf>, Vec<(PathBuf, bool)>, Result<(), String>),
}

/// A levelező-választó gombjai (#983).
fn valaszto_bekotese(app: &AppWindow, ki: &Sender<FeluletiEsemeny>) {
    let valaszto = app.global::<LevelAllapot>();
    let valaszt_ki = ki.clone();
    valaszto.on_valasztas(move || {
        let _ = valaszt_ki.send(FeluletiEsemeny::Talca(TalcaEsemeny::LevelValaszto(true)));
    });
    let megse_ki = ki.clone();
    valaszto.on_megse(move || {
        let _ = megse_ki.send(FeluletiEsemeny::Talca(TalcaEsemeny::LevelValaszto(false)));
    });
    valaszto.on_regisztracio(|| {
        let indito = crate::level::indito();
        std::thread::spawn(move || {
            if let Err(hiba) = indito.cim_megnyitasa("https://mail.google.com") {
                crate::naplo(&format!("Gmail-oldal megnyitása: {hiba}"));
            }
        });
    });
}

struct Tar {
    talca: KepTalca,
    modell: Rc<VecModel<TalcaKep>>,
    /// A rács legutóbbi kijelölése, rács szerinti sorrendben.
    racs: Vec<TalcaFoto>,
    /// A tálcára legutóbb átvezetett rácskijelölés: ugyanaz a kijelölés nem kerül át újra,
    /// különben a levett vagy kiürített kép a könyvtár minden változásakor visszatérne.
    tukrozott: Vec<TalcaFoto>,
    /// A látható elemek bélyegképe, mappaváltás után is.
    kepek: HashMap<PathBuf, Image>,
    /// A képtár útvonal-indexe; csak a képlista változásakor épül újra.
    foto_idk: HashMap<PathBuf, usize>,
    foto_valtozat: u64,
    racs_forgathato: bool,
    /// A tálca infósávjához kellő leírók a korábbi mappákból is megmaradnak.
    info_fotok: HashMap<PathBuf, (crate::munkasok::Foto, Option<AllapotAdat>)>,
    info: String,
    /// Ettől a sorszámtól még nem követtük az átnevezéseket.
    atnevezes_jel: usize,
    allapot: Rc<RefCell<Allapot>>,
    oldalsav: Rc<RefCell<OldalsavKezelo>>,
    ki: Sender<FeluletiEsemeny>,
    /// A „Keresés a lemezen” egyszeri célpontjai.
    lemez_celok: Option<Vec<PathBuf>>,
}

thread_local! {
    /// A felület szálának tálcája; a `bekot` indítja üresen.
    static TAR: RefCell<Option<Tar>> = const { RefCell::new(None) };
}

fn tarban<T>(muvelet: impl FnOnce(&mut Tar) -> T) -> Option<T> {
    TAR.with(|tar| tar.borrow_mut().as_mut().map(muvelet))
}

fn video(foto: &pr_scan::Foto) -> bool {
    matches!(foto.fajta(), Some(pr_scan::fajltipusok::Fajta::Video))
}

/// A megadott sorszámú képek leírói.
fn fotok(allapot: &Allapot, idk: impl Iterator<Item = usize>) -> Vec<TalcaFoto> {
    idk.filter_map(|id| allapot.fotok.get(id))
        .map(|foto| TalcaFoto::uj(foto.ut.clone(), video(foto)))
        .collect()
}

/// A tálcán látható útvonalakhoz később közvetlenül keressük ki a képtár sorszámát.
fn foto_idk_frissit(foto_idk: &mut HashMap<PathBuf, usize>, valtozat: &mut u64, allapot: &Allapot) {
    let uj_valtozat = allapot.valtozat();
    if *valtozat == uj_valtozat {
        return;
    }
    #[cfg(test)]
    TELJES_FOTOLISTA_BEJARASOK.set(TELJES_FOTOLISTA_BEJARASOK.get() + 1);
    *foto_idk = allapot
        .fotok
        .iter()
        .enumerate()
        .map(|(id, foto)| (foto.ut.clone(), id))
        .collect();
    *valtozat = uj_valtozat;
}

/// Ennyi elem fér ki a tálca dobozába a mostani ablakszélességnél; a többihez nem készül sor.
fn lathato_korlat(app: &AppWindow, db: usize) -> usize {
    let ablak_szel = app
        .window()
        .size()
        .to_logical(app.window().scale_factor())
        .width;
    let osztopont = (ablak_szel * 0.365).round();
    let hely = (osztopont - 75.0).max(0.0);
    for sorok in 1..=5 {
        let meret = ((71.0 - (sorok - 1) as f32 * 2.0) / sorok as f32)
            .floor()
            .min(54.0);
        let oszlop = (((hely + 2.0) / (meret + 2.0)).floor() as usize).max(1);
        let befogadott = oszlop * sorok;
        if db <= befogadott {
            return db;
        }
    }
    let meret = ((71.0 - 8.0) / 5.0_f32).floor().min(54.0);
    let oszlop = (((hely + 2.0) / (meret + 2.0)).floor() as usize).max(1);
    db.min((oszlop * 5).min(MAX_LATHATO))
}

/// A modell sorai a tálca tartalmából. A hiányzó bélyegképeket a képlista egyetlen
/// bejárásával keresi meg.
fn sorok(tar: &mut Tar, app: &AppWindow) -> Vec<TalcaKep> {
    let latszo: &[super::TalcaElem] = tar.talca.elemek();
    let latszo = &latszo[..lathato_korlat(app, latszo.len())];
    let keresett: HashSet<&Path> = latszo
        .iter()
        .map(|elem| elem.ut.as_path())
        .filter(|ut| !tar.kepek.contains_key(*ut))
        .collect();
    if !keresett.is_empty() {
        let mut allapot = tar.allapot.borrow_mut();
        foto_idk_frissit(&mut tar.foto_idk, &mut tar.foto_valtozat, &allapot);
        let idk: Vec<usize> = keresett
            .iter()
            .filter_map(|ut| Some((*ut, *tar.foto_idk.get(*ut)?)))
            .filter(|(ut, id)| allapot.fotok.get(*id).is_some_and(|foto| foto.ut == *ut))
            .map(|(_, id)| id)
            .collect();
        for id in idk {
            // a még be nem töltött kép kérése is itt indul
            let cella = allapot.cella(id);
            if cella.van {
                tar.kepek.insert(allapot.fotok[id].ut.clone(), cella.kep);
            }
        }
    }
    let lathato: HashSet<&Path> = latszo.iter().map(|elem| elem.ut.as_path()).collect();
    tar.kepek.retain(|ut, _| lathato.contains(ut.as_path()));
    let kijelolt = tar.talca.talca_kijeloles();
    latszo
        .iter()
        .enumerate()
        .map(|(hely, elem)| TalcaKep {
            kep: tar.kepek.get(&elem.ut).cloned().unwrap_or_default(),
            ut: elem.ut.to_string_lossy().as_ref().into(),
            megtartott: elem.megtartott,
            kijelolt: kijelolt.binary_search(&hely).is_ok(),
        })
        .collect()
}

/// A modell és a gombok állapotának frissítése.
fn frissit(app: &AppWindow, info_frissit: bool) {
    #[cfg(test)]
    let meres_kezdete = std::time::Instant::now();
    let Some((uj, modell, darab, van_kijeloles, info)) = tarban(|tar| {
        let uj = sorok(tar, app);
        let darab = i32::try_from(tar.talca.darab()).unwrap_or(i32::MAX);
        let info = if info_frissit {
            let allapot = tar.allapot.borrow();
            let utak: HashSet<PathBuf> = tar
                .talca
                .elemek()
                .iter()
                .map(|elem| elem.ut.clone())
                .collect();
            foto_idk_frissit(&mut tar.foto_idk, &mut tar.foto_valtozat, &allapot);
            tar.info_fotok.retain(|ut, _| utak.contains(ut));
            for elem in tar.talca.elemek() {
                let adat = allapot.felirat_adatok().get(elem.ut.as_os_str()).cloned();
                // a lemezen módosult kép új méretével és idejével; a már nem listázott kép
                // korábbi leírója marad
                let foto = tar
                    .foto_idk
                    .get(&elem.ut)
                    .and_then(|id| allapot.fotok.get(*id))
                    .filter(|foto| foto.ut == elem.ut);
                match (foto, tar.info_fotok.get_mut(&elem.ut)) {
                    (Some(foto), _) => {
                        tar.info_fotok.insert(elem.ut.clone(), (foto.clone(), adat));
                    }
                    (None, Some(info)) => info.1 = adat,
                    (None, None) => {}
                }
            }
            let info_fotok: Vec<_> = tar
                .talca
                .elemek()
                .iter()
                .filter_map(|elem| tar.info_fotok.get(&elem.ut).cloned())
                .collect();
            tar.info = crate::felulet::talca_info(&info_fotok);
            tar.info.clone()
        } else {
            tar.info.clone()
        };
        (
            uj,
            Rc::clone(&tar.modell),
            darab,
            !tar.racs.is_empty(),
            info,
        )
    }) else {
        return;
    };
    #[cfg(test)]
    let adatok_us = meres_kezdete.elapsed().as_micros();
    #[cfg(test)]
    let modell_kezdete = std::time::Instant::now();
    if modell.row_count() == uj.len() {
        for (hely, sor) in uj.into_iter().enumerate() {
            if modell.row_data(hely).as_ref() != Some(&sor) {
                modell.set_row_data(hely, sor);
            }
        }
    } else {
        modell.set_vec(uj);
    }
    #[cfg(test)]
    let modell_us = modell_kezdete.elapsed().as_micros();
    #[cfg(test)]
    let allapot_kezdete = std::time::Instant::now();
    let global = app.global::<KeptalcaAllapot>();
    global.set_darab(darab);
    global.set_van_kijeloles(van_kijeloles);
    global.set_info(info.into());
    csillag_allapot(app);
    #[cfg(test)]
    if NAGY_TALCA_MERES.get() {
        let meres = format!(
            "TALCA_NAGY_SZAKASZ: tar={adatok_us}us modell={modell_us}us global={}us\n",
            allapot_kezdete.elapsed().as_micros()
        );
        let _ = std::io::stdout().write_all(meres.as_bytes());
    }
}

/// Az időzítőütem: a felső gombok állapota, és átméretezés után a tálcán elférő képek sora.
pub(crate) fn utem(app: &AppWindow) {
    csillag_allapot(app);
    let hianyos =
        tarban(|tar| lathato_korlat(app, tar.talca.elemek().len()) != tar.modell.row_count());
    if hianyos == Some(true) {
        frissit(app, false);
    }
}

/// A felső csillaggomb célja és állapota: a nézőben a látott, rácsban a fókuszkép (PicasaPy
/// `targetRow`). Az időzítőütem is hívja, mert a csillag több útról is váltható.
pub(crate) fn csillag_allapot(app: &AppWindow) {
    let Some(Some((cel, forgatas_engedelyezett))) = tarban(|tar| {
        let allapot = tar.allapot.try_borrow().ok()?;
        let id = if app.get_nezo_nyitva() {
            allapot.nezo_horgony()
        } else {
            usize::try_from(app.get_fokuszalt_kep()).ok()
        };
        let cel = id
            .and_then(|id| allapot.fotok.get(id))
            .map(|foto| allapot.csillag_e(&foto.ut));
        // kijelölés nélkül a fókuszkép a cél, ahogy a PicasaPy `effectiveRows` útján
        let forgatas_engedelyezett = if app.get_nezo_nyitva() || tar.racs.is_empty() {
            id.and_then(|id| allapot.fotok.get(id))
                .is_some_and(|foto| !video(foto))
        } else {
            // egy kijelölt képnél a gomb a fókuszképre hat, fókusz nélkül nincs célja
            tar.racs_forgathato && (tar.racs.len() > 1 || cel.is_some())
        };
        Some((cel, forgatas_engedelyezett))
    }) else {
        return;
    };
    let global = app.global::<KeptalcaAllapot>();
    global.set_van_csillag_cel(cel.is_some());
    global.set_csillagos(cel == Some(true));
    global.set_level_engedelyezett(crate::level::engedelyezett(
        app.get_nezo_nyitva(),
        cel.is_some(),
        global.get_van_kijeloles(),
    ));
    global.set_forgatas_engedelyezett(forgatas_engedelyezett);
}

/// PicasaPy `trayRotateLeft` és `trayRotateRight`: egynél több kijelölt képnél mind fordul,
/// különben a nézett vagy a fókuszban lévő kép, akkor is, ha a kijelölését visszavonták.
fn forgatas(app: &AppWindow, jobbra: bool) {
    let tobb = !app.get_nezo_nyitva() && tarban(|tar| tar.racs.len() > 1) == Some(true);
    app.global::<crate::MenuAllapot>()
        .invoke_csoportos_kerve(talca_forgatas_azonosito(tobb, jobbra).into());
}

/// A rács kijelölése megváltozott (PicasaPy `syncSelection`).
pub(crate) fn racs_kijeloles(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    idk: impl Iterator<Item = usize>,
) {
    let uj = fotok(&allapot.borrow(), idk);
    let racs_forgathato = uj.iter().any(|foto| !foto.video);
    let mut tartalom_valtozott = false;
    tarban(|tar| {
        if tar.tukrozott != uj {
            tar.talca.kijeloles_valtozik(&uj);
            tar.tukrozott.clone_from(&uj);
            tartalom_valtozott = true;
        }
        tar.racs = uj;
        tar.racs_forgathato = racs_forgathato;
    });
    frissit(app, tartalom_valtozott);
}

/// A csillagok vagy a képadatok háttérből érkeztek, a tálca összesítőjét újra kell számolni.
pub(crate) fn adatok_frissultek(app: &AppWindow) {
    frissit(app, true);
}

/// Megérkezett a `id` sorszámú kép bélyegképe: a tálcán látszó sor azonnal megkapja.
pub(crate) fn belyegkep_erkezett(id: usize, ut: &Path) {
    let Some(Some((hely, modell, kep))) = tarban(|tar| {
        let mut latszo = tar.talca.elemek().iter().take(MAX_LATHATO);
        let hely = latszo.position(|elem| elem.ut == ut)?;
        let mut allapot = tar.allapot.borrow_mut();
        if id >= allapot.fotok.len() {
            return None;
        }
        let cella = allapot.cella(id);
        if !cella.van {
            return None;
        }
        tar.kepek.insert(ut.to_path_buf(), cella.kep.clone());
        Some((hely, Rc::clone(&tar.modell), cella.kep))
    }) else {
        return;
    };
    if let Some(sor) = modell.row_data(hely) {
        modell.set_row_data(hely, TalcaKep { kep, ..sor });
    }
}

/// A tálca képei és az infósáv adatai az új útvonalukra kerülnek.
fn kepeket_atir(tar: &mut Tar, parok: &[(PathBuf, PathBuf)]) {
    tar.talca.utakat_atir(parok);
    for (regi, uj) in parok {
        if let Some((mut foto, adat)) = tar.info_fotok.remove(regi) {
            foto.ut.clone_from(uj);
            tar.info_fotok.insert(uj.clone(), (foto, adat));
        }
    }
}

/// A könyvtár változott: az átnevezett képek az új útvonalukon maradnak, a törölt vagy
/// elmozgatott képek lekerülnek, a módosultak bélyegképe újra betöltődik.
pub(crate) fn konyvtar_valtozott(app: &AppWindow, megszunt: &[PathBuf], modosult: &[PathBuf]) {
    tarban(|tar| {
        let (atirt, jel) = {
            let allapot = tar.allapot.borrow();
            let atirt: Vec<(PathBuf, PathBuf)> = tar
                .talca
                .utak()
                .into_iter()
                .filter_map(|regi| {
                    let uj = allapot.mai_ut(regi.clone(), tar.atnevezes_jel);
                    (uj != regi).then_some((regi, uj))
                })
                .collect();
            (atirt, allapot.atnevezesek_szama())
        };
        tar.atnevezes_jel = jel;
        kepeket_atir(tar, &atirt);
        for ut in megszunt {
            tar.talca.kep_torlese(ut);
        }
        for ut in modosult {
            tar.kepek.remove(ut);
        }
    });
    frissit(app, true);
}

/// A program elmozgatta a képeket: a tálca az új helyükön tartja őket.
pub(crate) fn athelyezve(app: &AppWindow, parok: &[(PathBuf, PathBuf)]) {
    tarban(|tar| {
        kepeket_atir(tar, parok);
        tar.racs
            .retain(|foto| !parok.iter().any(|(regi, _)| *regi == foto.ut));
        tar.racs_forgathato = tar.racs.iter().any(|foto| !foto.video);
    });
    frissit(app, true);
}

/// A tálca képeinek útvonalai (az exportálás tartalma).
pub(crate) fn talca_utak() -> Vec<PathBuf> {
    tarban(|tar| tar.talca.utak()).unwrap_or_default()
}

/// A tálcán megtartott (`Hold`) képek útvonalai.
pub(crate) fn talca_megtartott_utak() -> Vec<PathBuf> {
    tarban(|tar| tar.talca.megtartott_utak()).unwrap_or_default()
}

/// Igaz, ha a pont a tálca dobozában van (`app_allapot_sav.slint`: a sáv 105 px, a doboz a
/// tetejétől 20 px-re, 81 px magas, x 5-től az osztópont - 15-ig).
pub(crate) fn talca_pontban(app: &AppWindow, x: f32, y: f32) -> bool {
    let ablak = app.window().size().to_logical(app.window().scale_factor());
    let osztopont = (ablak.width * 0.365).round();
    let teteje = ablak.height - 85.0;
    x >= 5.0 && x < osztopont - 15.0 && y >= teteje && y < teteje + 81.0
}

/// A rácsból a tálcára ejtett képek megtartása (PicasaPy `photosDroppedOnTray`): a húzott kép a
/// kijelölés része, ilyenkor az egész kijelölés megy.
pub(crate) fn ejtes_talcara(app: &AppWindow, id: usize) {
    tarban(|tar| {
        let huzott = fotok(&tar.allapot.borrow(), std::iter::once(id));
        let kijelolt = huzott.iter().any(|foto| tar.racs.contains(foto));
        let cel = if kijelolt { tar.racs.clone() } else { huzott };
        tar.talca.megtart(&cel);
    });
    frissit(app, true);
}

/// A rácsból a saját album sorára ejtett kijelölés az albumba kerül (PicasaPy
/// `photosDroppedOnAlbum`).
pub(crate) fn ejtes_albumra(id: usize, token: String) {
    let utak = racsbol_huzas_utak(id);
    if !utak.is_empty() {
        kuld(TalcaEsemeny::AlbumhozAd(token, utak));
    }
}

/// A kijelölt rácsképek, ha a húzott kép kijelölt, különben maga a húzott kép.
pub(crate) fn racsbol_huzas_utak(id: usize) -> Vec<PathBuf> {
    tarban(|tar| {
        let allapot = tar.allapot.borrow();
        let Some(huzott) = allapot.fotok.get(id) else {
            return Vec::new();
        };
        if tar.racs.iter().any(|foto| foto.ut == huzott.ut) {
            tar.racs.iter().map(|foto| foto.ut.clone()).collect()
        } else {
            vec![huzott.ut.clone()]
        }
    })
    .unwrap_or_default()
}

fn kuld(esemeny: TalcaEsemeny) {
    tarban(|tar| {
        let _ = tar.ki.send(FeluletiEsemeny::Talca(esemeny));
    });
}

/// Igaz, ha a menütétel a tálca valamelyik menüjének működő pontja.
pub(crate) fn menu_tetel(azonosito: &str) -> bool {
    MENU_TETELEK.contains(&azonosito) || azonosito.starts_with(ALBUM_ELOTAG)
}

/// Az „Albumhoz adás” menü saját albumai, a futásidőben épülő csoport helyére.
pub(crate) fn album_tetelek() -> Vec<MenuTetel> {
    tarban(|tar| {
        tar.oldalsav
            .borrow()
            .albumok
            .albumlista
            .albumok()
            .iter()
            .filter(|sor| sor.tipus() == AlbumSorTipus::Felhasznaloi)
            .map(|sor| MenuTetel {
                azonosito: format!("{ALBUM_ELOTAG}{}", sor.token()).into(),
                felirat: sor.nev().unwrap_or_default().into(),
                almenu: -1,
                lejjebb: true,
                ..MenuTetel::default()
            })
            .collect()
    })
    .unwrap_or_default()
}

/// A tálca helyi menüjének vagy „Albumhoz adás” menüjének választása. A célpontok a PicasaPy
/// `MainTrayBar.qml` szerint: a megjelenítés, a forgatás, a csillag és az új album a rács
/// kijelölésére hat; a keresés a lemezen a tálcán kijelölt képekre, ennek hiányában a rácséra.
/// A menü a rács kijelölését nem írja át.
pub(crate) fn menu_parancs(app: &AppWindow, azonosito: &str) {
    if let Some(token) = azonosito.strip_prefix(ALBUM_ELOTAG) {
        kuld(TalcaEsemeny::AlbumhozAd(token.to_owned(), talca_utak()));
        return;
    }
    let menu = app.global::<crate::MenuAllapot>();
    match azonosito {
        "trayMenuViewAndEdit" => kuld(TalcaEsemeny::Megjelenites),
        "trayMenuKeepSelection" => megtartas(app),
        "trayMenuRemoveSelection" => {
            tarban(|tar| {
                let racs = tar.racs.clone();
                tar.talca.kijeloles_eltavolitasa(&racs);
            });
            frissit(app, true);
        }
        "trayMenuRotateRight" => menu.invoke_csoportos_kerve("menuBatchRotateRight".into()),
        "trayMenuRotateLeft" => menu.invoke_csoportos_kerve("menuBatchRotateLeft".into()),
        "trayMenuLocate" => {
            tarban(|tar| {
                let kijelolt: Vec<PathBuf> = tar
                    .talca
                    .talca_kijeloles()
                    .iter()
                    .filter_map(|&hely| tar.talca.elemek().get(hely))
                    .map(|elem| elem.ut.clone())
                    .collect();
                tar.lemez_celok = (!kijelolt.is_empty()).then_some(kijelolt);
            });
            menu.invoke_lemezen_kerve("helyi-kepek".into());
        }
        "trayMenuProperties" => crate::tulajdonsag_felulet::parancs(app, false),
        "trayAddToStarredPhotosItem" => kuld(TalcaEsemeny::Csillag),
        "trayAddToNewAlbumItem" => kuld(TalcaEsemeny::UjAlbum),
        "contextMenuNewAlbum" | "viewerMenuNewAlbum" => kuld(TalcaEsemeny::KepmenuUjAlbum),
        _ => {}
    }
}

/// A „Keresés a lemezen” tálcás célpontjai, egyszeri felhasználásra.
pub(crate) fn lemez_celok() -> Option<Vec<PathBuf>> {
    tarban(|tar| tar.lemez_celok.take()).flatten()
}

fn megtartas(app: &AppWindow) {
    tarban(|tar| {
        let racs = tar.racs.clone();
        tar.talca.megtart(&racs);
    });
    frissit(app, true);
}

/// A tálcán kijelölt képek felengedése a mutatónál: albumsor fölött az albumhoz adódnak,
/// mappasor fölött áthelyezés. Csak a rácsban is meglévő kép megy (PicasaPy
/// `TrayScratchPanel.qml` `photoRows`: `rowOfPath`, a `-1` kimarad).
fn huzas_vege(app: &AppWindow, x: f32, y: f32) {
    app.global::<AthelyezesAllapot>().set_cel_sor(-1);
    app.global::<AthelyezesAllapot>().set_uj_album_cel(false);
    let utak: Vec<PathBuf> = tarban(|tar| {
        let allapot = tar.allapot.borrow();
        let kijelolt: Vec<&Path> = tar
            .talca
            .talca_kijeloles()
            .iter()
            .filter_map(|&hely| tar.talca.elemek().get(hely))
            .map(|elem| elem.ut.as_path())
            .collect();
        let racsban: HashSet<&Path> = allapot
            .fotok
            .iter()
            .enumerate()
            .filter(|(id, foto)| {
                kijelolt.contains(&foto.ut.as_path()) && allapot.foto_helye(*id).is_some()
            })
            .map(|(_, foto)| foto.ut.as_path())
            .collect();
        kijelolt
            .into_iter()
            .filter(|ut| racsban.contains(ut))
            .map(Path::to_path_buf)
            .collect()
    })
    .unwrap_or_default();
    if utak.is_empty() {
        return;
    }
    if let Some(token) = album_a_pontban(app, x, y) {
        kuld(TalcaEsemeny::AlbumhozAd(token, utak));
    } else if crate::felulet::athelyezes_felulet::uj_album_a_pontban(app, x, y) {
        kuld(TalcaEsemeny::UjAlbumKepekkel(utak));
    } else if let Some((_, cel)) = cel_a_pontban(app, x, y) {
        kuld(TalcaEsemeny::Athelyezes(utak, cel));
    }
}

/// A tálca bekötése a főablakba; üres tálcával indul.
pub(crate) fn bekot(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    oldalsav: &Rc<RefCell<OldalsavKezelo>>,
    ki: &Sender<FeluletiEsemeny>,
) {
    let modell = Rc::new(VecModel::<TalcaKep>::default());
    TAR.with(|tar| {
        *tar.borrow_mut() = Some(Tar {
            talca: KepTalca::uj(),
            modell: Rc::clone(&modell),
            racs: Vec::new(),
            tukrozott: Vec::new(),
            kepek: HashMap::new(),
            foto_idk: HashMap::new(),
            foto_valtozat: u64::MAX,
            racs_forgathato: false,
            atnevezes_jel: 0,
            allapot: Rc::clone(allapot),
            oldalsav: Rc::clone(oldalsav),
            ki: ki.clone(),
            lemez_celok: None,
            info_fotok: HashMap::new(),
            info: String::new(),
        });
    });
    let global = app.global::<KeptalcaAllapot>();
    global.set_kepek(ModelRc::from(modell));

    let csillag_ki = ki.clone();
    global.on_csillag_kapcsol(move || {
        let _ = csillag_ki.send(FeluletiEsemeny::Talca(TalcaEsemeny::CsillagGomb));
    });
    let level_ki = ki.clone();
    global.on_level_kert(move || {
        let _ = level_ki.send(FeluletiEsemeny::Talca(TalcaEsemeny::Level));
    });
    let level_valasz_ki = ki.clone();
    global.on_level_valasz(move |igen| {
        let _ = level_valasz_ki.send(FeluletiEsemeny::Talca(TalcaEsemeny::LevelValasz(igen)));
    });
    valaszto_bekotese(app, ki);
    let gyenge = app.as_weak();
    global.on_forgatas_balra(move || {
        if let Some(app) = gyenge.upgrade() {
            forgatas(&app, false);
        }
    });
    let gyenge = app.as_weak();
    global.on_forgatas_jobbra(move || {
        if let Some(app) = gyenge.upgrade() {
            forgatas(&app, true);
        }
    });
    let gyenge = app.as_weak();
    global.on_kattintas(move |hely, ctrl, shift| {
        let Some(app) = gyenge.upgrade() else { return };
        if let Ok(hely) = usize::try_from(hely) {
            tarban(|tar| tar.talca.talca_kattintas(hely, ctrl, shift));
        }
        frissit(&app, false);
    });
    let gyenge = app.as_weak();
    global.on_megtartas(move || {
        if let Some(app) = gyenge.upgrade() {
            megtartas(&app);
        }
    });
    let gyenge = app.as_weak();
    global.on_urites_valasz(move |igen| {
        let Some(app) = gyenge.upgrade() else { return };
        app.global::<KeptalcaAllapot>().set_urites_kerdes(false);
        if igen {
            tarban(|tar| tar.talca.urites());
            frissit(&app, true);
        }
    });
    let gyenge = app.as_weak();
    global.on_helyi_menu_kerve(move |x, y| {
        if let Some(app) = gyenge.upgrade() {
            crate::helyimenu_felulet::talca_menut_nyit(&app, "trayContextMenu", (x, y), false);
        }
    });
    let gyenge = app.as_weak();
    global.on_album_menu_kerve(move |x, y| {
        if let Some(app) = gyenge.upgrade() {
            crate::helyimenu_felulet::talca_menut_nyit(&app, "trayAddToMenu", (x, y), true);
        }
    });
    let gyenge = app.as_weak();
    global.on_huzas_vege(move |x, y| {
        if let Some(app) = gyenge.upgrade() {
            huzas_vege(&app, x, y);
        }
    });
}
