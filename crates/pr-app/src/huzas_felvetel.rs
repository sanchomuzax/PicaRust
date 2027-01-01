//! Az ablakra húzott mappa és kép felvétele a képtárba (#1020), a PicasaPy
//! húzás kezelése szerint: képet ejtve a szülőmappa, mappát ejtve maga a mappa
//! kerül a figyelt mappák közé, ismétlés és egymásba ágyazott mappa nélkül. A
//! már figyelt mappa alatti almappa nem kerül be külön, a kizárt mappa új
//! felvételekor a kizárás feloldódik, ismert mappánál is újraolvasás indul. A
//! nem támogatott elem buborékban szól, a mentési hiba a hibasávon. A
//! `.picasa.ini` fájlba a felvétel nem ír, visszavonása a figyelt mappák közül
//! törléssel történik. Waylanden a húzás még nem működik, mert ott az ablak
//! eseményei nem adják át a húzott elemeket. Az ugrás kilép az albumból és a
//! keresésből, a pontos célmappa az almappa előtt áll,
//! több mappánál a kész mappák közül az utolsó a cél.

use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::{naplo, AppWindow, HibasavAllapot, HuzasAllapot, IdobelyegAllapot};
use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, Model, Timer, TimerMode};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
/// A rendszer húzás eseménye a főablakon.
pub(crate) enum RendszerHuzas {
    Felette,
    Elhagyta,
    Ejtett(PathBuf),
}
/// Az ejtések mentése egyenként fut: beolvassa, bővíti és visszaírja a listákat.
static MENTES: Mutex<()> = Mutex::new(());
/// A háttérszál üzenete a felületnek.
enum Uzenet {
    Buborek(String),
    Hiba(String),
    Kesz {
        celok: Vec<PathBuf>,
        mappak: Vec<PathBuf>,
    },
}
/// A várt ugrás céljai, a sorok változata és száma az utolsó nézéskor. A cél addig vár, amíg
/// képe meg nem jelenik (PicasaPy `_DropFolderSelection`).
#[derive(Default)]
struct VartUgras {
    celok: Vec<PathBuf>,
    valtozat: u64,
    sorok: usize,
}
/// Az ablak eseménye alapján a húzás eseménye, ha az.
fn rendszer_esemeny(ki: &Sender<RendszerHuzas>, esemeny: &winit::event::WindowEvent) {
    let huzas = match esemeny {
        winit::event::WindowEvent::HoveredFile(_) => RendszerHuzas::Felette,
        winit::event::WindowEvent::HoveredFileCancelled => RendszerHuzas::Elhagyta,
        winit::event::WindowEvent::DroppedFile(ut) => RendszerHuzas::Ejtett(ut.clone()),
        _ => return,
    };
    drop(ki.send(huzas));
}
/// Igaz, ha a mappa a másik alatt van vagy azonos vele.
fn alatta_van(ut: &Path, os: &Path) -> bool {
    ut == os || ut.starts_with(os)
}
/// A gyökérlista bővítése ismétlés nélkül: a húzás hozzáad, nem cserél.
pub(crate) fn gyokerek_hozzaad(mut lista: Vec<PathBuf>, ujak: &[PathBuf]) -> Vec<PathBuf> {
    for uj in ujak {
        if !lista.contains(uj) {
            lista.push(uj.clone());
        }
    }
    lista
}
/// Az ejtett elemekből a felveendő mappák és az elutasított elemek neve.
fn ejtett_mappak(utak: &[PathBuf]) -> (Vec<PathBuf>, Vec<String>) {
    let mut mappak: Vec<PathBuf> = Vec::new();
    let mut elutasitott: Vec<String> = Vec::new();
    for ut in utak {
        if ut.is_dir() {
            if !mappak.contains(ut) {
                mappak.push(ut.clone());
            }
        } else if ut.is_file() && pr_scan::fajltipusok::media_fajta(ut).is_some() {
            if let Some(szulo) = ut.parent() {
                let szulo = szulo.to_path_buf();
                if !mappak.contains(&szulo) {
                    mappak.push(szulo);
                }
            }
        } else {
            elutasitott.push(
                ut.file_name()
                    .map(|nev| nev.to_string_lossy().into_owned())
                    .unwrap_or_else(|| ut.to_string_lossy().into_owned()),
            );
        }
    }
    let felso_mappak = mappak
        .iter()
        .filter(|mappa| {
            !mappak
                .iter()
                .any(|masik| masik != *mappa && alatta_van(mappa, masik))
        })
        .cloned()
        .collect();
    (felso_mappak, elutasitott)
}
/// A buborék szövege: legfeljebb három név, utána jelzés.
fn elutasitas_uzenete(nevek: &[String]) -> String {
    let mut lista = nevek.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    if nevek.len() > 3 {
        lista.push('…');
    }
    format!("Nem került be (nem kép vagy mappa): {lista}")
}
/// A kizárás és a sírkövek feloldása a húzott mappára, háttérszálon (#1083).
fn kizaras_feloldasa(gyorstar: &Path, mappak: &[PathBuf]) -> Result<(), String> {
    let _scanlista_zar = crate::beallitas_tar::scanlista_iras_zar();
    let felvett: Vec<String> = mappak
        .iter()
        .map(|m| m.to_string_lossy().into_owned())
        .collect();
    crate::munkasok::figyelt_gyokerek::sirkovek_torlese(gyorstar, &felvett)?;
    let mut lista = crate::beallitas_tar::scanlista_beolvas(gyorstar);
    let elotte = lista.excluded.len();
    lista.excluded.retain(|kizart| {
        let kizart = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(Path::new(kizart));
        // csak a húzott út és az alatta lévők kizárása oldódik fel
        !mappak.iter().any(|mappa| {
            let mappa = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(mappa);
            alatta_van(&kizart, &mappa)
        })
    });
    if lista.excluded.len() == elotte {
        return Ok(());
    }
    let szoveg =
        pr_scan::scanlist::write_scan_list(&lista.scanned, &lista.excluded, &lista.included);
    std::fs::write(gyorstar.join(crate::beallitas_tar::SCANLIST_FAJL), szoveg)
        .map_err(|hiba| hiba.to_string())
}
/// A már figyelt, de a képtáron kívül álló ősök az ejtett mappákhoz. Parancssorban
/// megadott képtárnál az újraolvasás csak a képtárat és a vele átadott gyökereket
/// olvassa, ezért az ismert külső mappa őse is átmegy, különben az
/// újra húzás nem frissíti a mappát a lemez szerint. Az ős maga megy át, nem az
/// ejtett almappa, így az ős alatti kizárás továbbra is érvényes marad. A magában
/// kizárt ős nem megy át: külön gyökérként megkerülné a saját kizárását.
fn keptaron_kivuli_figyelt_osok(
    mappak: &[PathBuf],
    figyelt: &[String],
    kizart: &[String],
    gyoker: &Path,
) -> Vec<PathBuf> {
    let gyoker = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(gyoker);
    let kizart: Vec<PathBuf> = kizart
        .iter()
        .map(|ut| crate::munkasok::figyelt_gyokerek::feloldott_utvonal(Path::new(ut)))
        .collect();
    let mut osok: Vec<PathBuf> = Vec::new();
    for mappa in mappak {
        let mappa = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(mappa);
        for os in figyelt {
            let os_ut = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(Path::new(os));
            if alatta_van(&mappa, &os_ut)
                && !alatta_van(&os_ut, &gyoker)
                && !kizart.contains(&os_ut)
                && !osok.iter().any(|meglevo| {
                    crate::munkasok::figyelt_gyokerek::feloldott_utvonal(meglevo) == os_ut
                })
            {
                osok.push(PathBuf::from(os));
            }
        }
    }
    osok
}
/// Az ejtett köteg feldolgozása háttérszálon.
fn ejtest_feldolgoz(
    utak: Vec<PathBuf>,
    gyoker: PathBuf,
    gyorstar: PathBuf,
    iro: Option<crate::beallitas_tar::BeallitasIro>,
    uzenet_ki: Sender<Uzenet>,
) {
    std::thread::spawn(move || {
        // a sorban álló beállításmentést kivárjuk, mint az importálási célnál
        if iro.is_some_and(|iro| !iro.varj_hataridovel(Duration::from_secs(5))) {
            naplo("a húzott mappa felvétele a beállítások mentése előtt indul");
        }
        let (mappak, elutasitott) = ejtett_mappak(&utak);
        if !mappak.is_empty() {
            // két gyors ejtés szálai ne írják felül egymás listáját
            let _zar = MENTES.lock().unwrap_or_else(PoisonError::into_inner);
            // a figyelt ős alatti almappa nem kerül be külön
            let figyelt = crate::beallitas_tar::figyelt_gyokerek_beolvas(&gyorstar, &gyoker);
            let mut ujak: Vec<String> = Vec::new();
            let mut uj_gyokerek: Vec<PathBuf> = Vec::new();
            for mappa in &mappak {
                // a hálózati mappa ellenőrzése itt, háttérszálon történik
                let uj = if pr_index::halozati_utvonal_e(mappa) {
                    // az egyezés útvonal elemenként értendő
                    (mappa.is_dir() && !figyelt.iter().any(|gyoker| mappa.starts_with(gyoker)))
                        .then(|| mappa.to_string_lossy().into_owned())
                } else {
                    crate::beallitasok_felulet::importcel_celja(
                        &mappa.to_string_lossy(),
                        &figyelt,
                        cfg!(windows),
                        pr_index::halozati_utvonal_e,
                        crate::munkasok::figyelt_gyokerek::feloldott_utvonal,
                        |ut| ut.is_dir(),
                    )
                };
                if let Some(uj) = uj {
                    uj_gyokerek.push(mappa.clone());
                    if !ujak.contains(&uj) {
                        ujak.push(uj);
                    }
                }
            }
            // a kizárás csak új felvételnél oldódik fel
            let uj_utak: Vec<PathBuf> = ujak.iter().map(PathBuf::from).collect();
            let mentett = kizaras_feloldasa(&gyorstar, &uj_utak).and_then(|()| {
                if ujak.is_empty() {
                    Ok(())
                } else {
                    crate::picasa_atvetel_felulet::figyelt_mappak_mentese(&gyoker, &gyorstar, &ujak)
                        .map(|_| ())
                }
            });
            match mentett {
                // ismert mappánál is újraolvasás indul, ahogy a PicasaPy
                Ok(()) => {
                    let celok = mappak
                        .iter()
                        .map(|mappa| crate::munkasok::figyelt_gyokerek::feloldott_utvonal(mappa))
                        .collect();
                    // az ismert mappa nem lesz külön gyökér: az megkerülné az ős
                    // kizárását. A képtáron kívüli figyelt ős viszont átmegy az
                    // újraolvasásba, hogy parancssori képtárnál is frissüljön
                    // a mappa a lemez szerint.
                    let kizart = crate::beallitas_tar::scanlista_beolvas(&gyorstar).excluded;
                    let mappak = gyokerek_hozzaad(
                        uj_gyokerek,
                        &keptaron_kivuli_figyelt_osok(&mappak, &figyelt, &kizart, &gyoker),
                    );
                    drop(uzenet_ki.send(Uzenet::Kesz { celok, mappak }));
                }
                Err(ok) => {
                    naplo(&format!("a húzott mappa felvétele nem menthető: {ok}"));
                    drop(uzenet_ki.send(Uzenet::Hiba(format!(
                        "A húzott mappa nem került be, a mentés nem sikerült: {ok}"
                    ))));
                }
            }
        }
        if !elutasitott.is_empty() {
            // az elutasítás csak buborék, a hibasávot nem írja felül
            drop(uzenet_ki.send(Uzenet::Buborek(elutasitas_uzenete(&elutasitott))));
        }
    });
}
/// Az ugrás célja: a kész mappák közül az utolsó, pontos cél az almappa előtt.
fn ugras_celja(app: &AppWindow, celok: &[PathBuf]) -> Option<String> {
    let sorok = app.get_sorok();
    let fejlecek: Vec<String> = (0..sorok.row_count())
        .filter_map(|index| sorok.row_data(index))
        .filter(|sor| sor.fejlec)
        .map(|sor| sor.mappa_ut.to_string())
        .collect();
    celok.iter().rev().find_map(|cel| {
        fejlecek
            .iter()
            .find(|fejlec| Path::new(fejlec) == cel)
            .or_else(|| {
                fejlecek
                    .iter()
                    .find(|fejlec| Path::new(fejlec).starts_with(cel))
            })
            .cloned()
    })
}
/// A rendszer húzás bekötése a főablakra; a próba a küldőn át ejt.
pub(crate) fn bekot(
    app: &AppWindow,
    gyoker: PathBuf,
    gyorstar: PathBuf,
    felulet_ki: Sender<FeluletiEsemeny>,
    iro: Option<Rc<crate::beallitas_tar::BeallitasIro>>,
    allapot: Option<Rc<RefCell<crate::racsmodell::Allapot>>>,
) -> (Timer, Sender<RendszerHuzas>) {
    let gyenge = app.as_weak();
    bekot_bekotessel(app, gyoker, gyorstar, felulet_ki, iro, allapot, |ki| {
        app.window().on_winit_window_event(move |_, esemeny| {
            if matches!(
                esemeny,
                winit::event::WindowEvent::MouseInput { .. }
                    | winit::event::WindowEvent::MouseWheel { .. }
                    | winit::event::WindowEvent::Touch(..)
                    | winit::event::WindowEvent::KeyboardInput { .. }
            ) {
                let _ = crate::helyimenu_felulet::kulso_menu_kattintas_tortent();
            }
            // a fókuszvesztés törli a szóköz függő hatását (#1018): X11-en a
            // mesterséges felengedés a Focused(false) előtt érkezik
            if matches!(esemeny, winit::event::WindowEvent::Focused(false)) {
                if let Some(app) = gyenge.upgrade() {
                    app.global::<IdobelyegAllapot>().invoke_szokoz_nullaz();
                }
            }
            if let Some(app) = gyenge.upgrade() {
                crate::teljes_rajz::ablakesemeny(&app, esemeny);
                crate::racs_elonezet_felulet::ablakesemeny(&app, esemeny);
            }
            rendszer_esemeny(&ki, esemeny);
            EventResult::Propagate
        });
    })
}
/// A bekötés a próbában hamis is lehet.
fn bekot_bekotessel(
    app: &AppWindow,
    gyoker: PathBuf,
    gyorstar: PathBuf,
    felulet_ki: Sender<FeluletiEsemeny>,
    iro: Option<Rc<crate::beallitas_tar::BeallitasIro>>,
    allapot: Option<Rc<RefCell<crate::racsmodell::Allapot>>>,
    bekotes: impl FnOnce(Sender<RendszerHuzas>),
) -> (Timer, Sender<RendszerHuzas>) {
    let (rendszer_ki, rendszer_be) = mpsc::channel::<RendszerHuzas>();
    bekotes(rendszer_ki.clone());
    let (uzenet_ki, uzenet_be) = mpsc::channel::<Uzenet>();
    let rendszer_be: Rc<RefCell<Receiver<RendszerHuzas>>> = Rc::new(RefCell::new(rendszer_be));
    let uzenet_be = Rc::new(RefCell::new(uzenet_be));
    // az ejtett elemek kötege és a csendes ütemek száma az utolsó ejtés óta
    let varo: Rc<RefCell<(Vec<PathBuf>, u32)>> = Rc::new(RefCell::new((Vec::new(), 0)));
    // a várt ugrás céljai a sorok változása és sorszáma
    let vart_ugras: Rc<RefCell<VartUgras>> = Rc::default();
    let valtozat = move || allapot.as_ref().map_or(0, |a| a.borrow().valtozat());
    let gyenge = app.as_weak();
    let idozito = Timer::default();
    idozito.start(TimerMode::Repeated, Duration::from_millis(50), move || {
        let Some(app) = gyenge.upgrade() else { return };
        let mut esett = false;
        while let Ok(huzas) = rendszer_be.borrow().try_recv() {
            match huzas {
                RendszerHuzas::Felette => {
                    app.global::<HuzasAllapot>().set_huzas_felett(true);
                }
                RendszerHuzas::Elhagyta => {
                    app.global::<HuzasAllapot>().set_huzas_felett(false);
                }
                RendszerHuzas::Ejtett(ut) => {
                    app.global::<HuzasAllapot>().set_huzas_felett(false);
                    varo.borrow_mut().0.push(ut);
                    esett = true;
                }
            }
        }
        let kesz = {
            let mut varo = varo.borrow_mut();
            if esett {
                varo.1 = 0;
                Vec::new()
            } else if varo.0.is_empty() {
                Vec::new()
            } else {
                varo.1 += 1;
                // két csendes ütem után a köteg teljes: az elemek külön
                // eseményben, egymás után érkeznek
                if varo.1 >= 2 {
                    varo.1 = 0;
                    std::mem::take(&mut varo.0)
                } else {
                    Vec::new()
                }
            }
        };
        if !kesz.is_empty() {
            ejtest_feldolgoz(
                kesz,
                gyoker.clone(),
                gyorstar.clone(),
                iro.as_deref()
                    .map(crate::beallitas_tar::BeallitasIro::masolat),
                uzenet_ki.clone(),
            );
        }
        while let Ok(uzenet) = uzenet_be.borrow().try_recv() {
            match uzenet {
                Uzenet::Buborek(szoveg) => {
                    let allapot = app.global::<HuzasAllapot>();
                    // a sorszám léptetése újra indítja a buborék idejét
                    allapot.set_uzenet_sorszam(allapot.get_uzenet_sorszam() + 1);
                    allapot.set_uzenet(szoveg.into());
                }
                Uzenet::Hiba(szoveg) => {
                    app.global::<HibasavAllapot>().set_szoveg(szoveg.into());
                }
                Uzenet::Kesz { celok, mappak } => {
                    // a húzás csak a saját mappáit adja hozzá a gyökerekhez
                    drop(felulet_ki.send(FeluletiEsemeny::ImportUtaniUjratoltes(
                        gyorstar.clone(),
                        mappak,
                    )));
                    // az ugrás kilép az albumból és a keresésből, mint a PicasaPy
                    if let Some(utolso) = celok.last() {
                        let cel = ugras_celja(&app, std::slice::from_ref(utolso))
                            .unwrap_or_else(|| utolso.to_string_lossy().into_owned());
                        app.global::<HibasavAllapot>()
                            .set_megnyitando_mappa(cel.into());
                    }
                    let mut vart = vart_ugras.borrow_mut();
                    let varok: Vec<PathBuf> = celok
                        .into_iter()
                        .filter(|cel| ugras_celja(&app, std::slice::from_ref(cel)).is_none())
                        .collect();
                    vart.celok = gyokerek_hozzaad(std::mem::take(&mut vart.celok), &varok);
                    vart.valtozat = valtozat();
                    vart.sorok = app.get_sorok().row_count();
                }
            }
        }
        // csak új soroknál nézzük újra; ami még nem látszik, az tovább vár
        let mut vart = vart_ugras.borrow_mut();
        let most = (valtozat(), app.get_sorok().row_count());
        if !vart.celok.is_empty() && most != (vart.valtozat, vart.sorok) {
            (vart.valtozat, vart.sorok) = most;
            if let Some(cel) = ugras_celja(&app, &vart.celok) {
                vart.celok
                    .retain(|cel| ugras_celja(&app, std::slice::from_ref(cel)).is_none());
                app.global::<HibasavAllapot>()
                    .set_megnyitando_mappa(cel.into());
            }
        }
    });
    (idozito, rendszer_ki)
}
#[cfg(test)]
#[path = "huzas_felvetel_keptaron_kivul_tesztek.rs"]
mod keptaron_kivul_tesztek;
#[cfg(test)]
#[path = "huzas_felvetel_tesztek.rs"]
mod tesztek;
