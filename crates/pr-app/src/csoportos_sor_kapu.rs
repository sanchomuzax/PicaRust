//! A csoportos szerkesztési sor kiürülésének jelzője, visszavonási tára és sorindítója (#1104).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
#[cfg(test)]
use std::{cell::Cell, collections::VecDeque};

use super::{jelek, korabbi, koteg, nev, CsoportosParancs, Haladas, Kesz, OSSZES_KONYVTAR};
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::racsmodell::Allapot;
use crate::{AppWindow, MenuAllapot, MenuTetel};
use slint::{ComponentHandle, Model};

pub(super) type Korabbi = (PathBuf, Vec<(&'static str, Option<String>)>);
pub(super) type Figyelok = Rc<RefCell<Vec<(usize, Sender<()>)>>>;
type VarakozoJelzo = Rc<dyn Fn(Sender<()>)>;
type SorbanIndito = Rc<dyn Fn(CsoportosParancs, Vec<PathBuf>, bool, bool) -> bool>;

static KOVETKEZO_AZ: AtomicU64 = AtomicU64::new(1);

/// A rács az írás után azonnal az új állapotot mutatja: a forgatott és tükrözött kép bélyegképe
/// újra elkészül, a csillag jele a kiírt állapotot követi.
pub(super) fn sorok_frissitese(
    allapot: &Rc<RefCell<Allapot>>,
    ki: &Sender<FeluletiEsemeny>,
    parancs: CsoportosParancs,
    kesz: &Kesz,
) {
    use CsoportosParancs::{
        BillentyuEffekt, Csillag, Effekt, Forgatas, Rejtes, RejtesValtas, Szoveg, Tukrozes,
        Visszavonas,
    };
    let Ok(mut allapot) = allapot.try_borrow_mut() else {
        return;
    };
    let mut sorok: Vec<usize> = match parancs {
        Forgatas(_) | Tukrozes(_) => kesz
            .utak
            .iter()
            .filter_map(|ut| allapot.belyeg_ujrakerese(ut))
            .collect(),
        Csillag(_) => jelek::csillagok_atvezetese(&mut allapot, &kesz.csillagok),
        Effekt(_) | BillentyuEffekt(_) | Szoveg(_) | Visszavonas => allapot
            .fotok
            .iter()
            .enumerate()
            .filter(|(_, f)| kesz.utak.contains(&f.ut))
            .filter_map(|(id, _)| {
                allapot
                    .foto_helye(id)
                    .and_then(|h| crate::elrendezes::foto_sora(&allapot.sorok, h))
            })
            .collect(),
        Rejtes(_) | RejtesValtas => Vec::new(),
    };
    sorok.sort_unstable();
    sorok.dedup();
    if !sorok.is_empty() {
        let _ = ki.send(FeluletiEsemeny::SorokValtoztak(sorok));
    }
    if !kesz.csillagok.is_empty() {
        let _ = ki.send(FeluletiEsemeny::CsillagValtozott(kesz.csillagok.clone()));
    }
}

#[cfg(test)]
type TesztLassito = Box<dyn FnOnce() + Send>;

thread_local! {
    static VARAKOZO_JELZO: RefCell<Option<(u64, VarakozoJelzo)>> = const { RefCell::new(None) };
    static SORBAN_INDITO: RefCell<Option<(u64, SorbanIndito)>> = const { RefCell::new(None) };
    static VISSZAVONAS: RefCell<Option<Vec<Korabbi>>> = const { RefCell::new(None) };
    /// Sorban álló vagy futó, láncot író effektek száma: amíg tart, a
    /// visszavonás nem érhető el, de az előző lépés megmarad.
    static FUGGO_EFFEKT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    #[cfg(test)]
    static TESZT_KESZ_JELZES: Cell<u64> = const { Cell::new(0) };
    #[cfg(test)]
    static TESZT_LASSITOK: RefCell<VecDeque<TesztLassito>> = const { RefCell::new(VecDeque::new()) };
}

pub(super) fn uj_azonosito() -> u64 {
    KOVETKEZO_AZ.fetch_add(1, Ordering::Relaxed)
}

pub(super) fn regisztral(
    az: u64,
    figyelok: &Figyelok,
    aktiv: impl Fn() -> usize + 'static,
    indito: SorbanIndito,
) {
    let figyelok = Rc::clone(figyelok);
    VARAKOZO_JELZO.with(|jelzo| {
        *jelzo.borrow_mut() = Some((
            az,
            Rc::new(move |ki| {
                let db = aktiv();
                if db == 0 {
                    let _ = ki.send(());
                } else {
                    figyelok.borrow_mut().push((db, ki));
                }
            }),
        ));
    });
    SORBAN_INDITO.with(|tarolt| {
        *tarolt.borrow_mut() = Some((az, indito));
    });
}

pub(super) fn felold(az: u64, figyelok: &Figyelok) {
    VARAKOZO_JELZO.with(|jelzo| {
        if jelzo.borrow().as_ref().is_some_and(|(id, _)| *id == az) {
            *jelzo.borrow_mut() = None;
        }
    });
    SORBAN_INDITO.with(|indito| {
        if indito.borrow().as_ref().is_some_and(|(id, _)| *id == az) {
            *indito.borrow_mut() = None;
        }
    });
    figyelok.borrow_mut().clear();
}

pub(super) fn leptet(figyelok: &Figyelok, kesz_db: usize) {
    if kesz_db == 0 {
        return;
    }
    let mut teljesult = Vec::new();
    figyelok.borrow_mut().retain_mut(|(hatra, ki)| {
        *hatra = hatra.saturating_sub(kesz_db);
        if *hatra == 0 {
            let (uj, _) = mpsc::channel();
            teljesult.push(std::mem::replace(ki, uj));
            false
        } else {
            true
        }
    });
    for ki in teljesult {
        let _ = ki.send(());
    }
}

pub(super) fn jelzes_ha_kesz(ki: Sender<()>) {
    let f = VARAKOZO_JELZO.with(|jelzo| jelzo.borrow().as_ref().map(|(_, f)| Rc::clone(f)));
    match f {
        Some(f) => f(ki),
        None => {
            let _ = ki.send(());
        }
    }
}

pub(super) fn sorbol_indit(parancs: CsoportosParancs, utak: Vec<PathBuf>, hibasav: bool) -> bool {
    sorba_indit(parancs, utak, hibasav, true)
}
/// Közvetlen kérés sorba állítása: nem a várakozó sorból jön, kész jelet nem küld.
pub(super) fn sorba_indit(
    parancs: CsoportosParancs,
    utak: Vec<PathBuf>,
    hibasav: bool,
    sorbol: bool,
) -> bool {
    let f = SORBAN_INDITO.with(|indito| indito.borrow().as_ref().map(|(_, f)| Rc::clone(f)));
    f.is_some_and(|f| f(parancs, utak, hibasav, sorbol))
}

pub(super) fn visszavonas_van() -> bool {
    FUGGO_EFFEKT.with(|f| f.get() == 0)
        && VISSZAVONAS.with(|t| t.borrow().as_ref().is_some_and(|k| !k.is_empty()))
}

pub(super) fn fuggo_effekt() -> bool {
    FUGGO_EFFEKT.with(|f| f.get() > 0)
}

pub(super) fn fuggo_effekt_novelese() {
    FUGGO_EFFEKT.with(|f| f.set(f.get() + 1));
}

pub(super) fn fuggo_effekt_csokkentese(darab: usize) {
    FUGGO_EFFEKT.with(|f| f.set(f.get().saturating_sub(darab)));
}

#[cfg(test)]
pub(super) fn fuggo_effekt_nullazasa() {
    FUGGO_EFFEKT.with(|f| f.set(0));
}

pub(super) fn visszavonas_atvesz() -> Vec<Korabbi> {
    VISSZAVONAS.with(|t| t.borrow_mut().take().unwrap_or_default())
}

pub(super) fn visszavonas_beallit(ertek: Option<Vec<Korabbi>>) {
    VISSZAVONAS.with(|t| *t.borrow_mut() = ertek);
}

pub(super) fn visszavonas_mappat_atir(regi: &Path, uj: &Path) {
    VISSZAVONAS.with(|t| {
        if let Some(korabbi) = t.borrow_mut().as_mut() {
            for (ut, _) in korabbi {
                if let Some(cel) = crate::athelyezes::mappa::atirt_ut(ut, regi, uj) {
                    *ut = cel;
                }
            }
        }
    });
}

#[cfg(test)]
pub(super) fn teszt_kesz_sorszam() -> u64 {
    TESZT_KESZ_JELZES.with(Cell::get)
}

#[cfg(test)]
pub(super) fn teszt_kesz_jelzes_novelese() {
    TESZT_KESZ_JELZES.with(|sorszam| sorszam.set(sorszam.get().saturating_add(1)));
}

#[cfg(test)]
pub(super) fn teszt_kovetkezo_munkat_lassit(indult: Sender<()>, enged: mpsc::Receiver<()>) {
    TESZT_LASSITOK.with(|lassitok| {
        lassitok.borrow_mut().push_back(Box::new(move || {
            let _ = indult.send(());
            let _ = enged.recv();
        }));
    });
}

#[cfg(test)]
pub(super) fn kovetkezo_lassito() -> Option<TesztLassito> {
    TESZT_LASSITOK.with(|lassitok| lassitok.borrow_mut().pop_front())
}

/// Az Összes szerkesztés visszavonása (#1000) törlendő kulcsai.
pub(crate) const OSSZES_KULCSOK: [&str; 6] =
    ["filters", "crop", "flipped", "redo", "text", "textactive"];
type OsszesCsatorna = (Sender<OsszesValasz>, mpsc::Receiver<OsszesValasz>);
/// Mire szólt az utolsó engedélypróba: a célképek, a szerkesztés jele és a tartalom számlálója.
type ProbaKulcs = (Vec<PathBuf>, (u64, u64, usize), i32);
thread_local! {
    static OSSZES_ENGED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static OSSZES_CEL: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    static OSSZES_PROBALT: RefCell<Option<ProbaKulcs>> =
        const { RefCell::new(None) };
    static OSSZES_FUT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static OSSZES_CSATORNA: RefCell<Option<OsszesCsatorna>> = const { RefCell::new(None) };
}
enum OsszesValasz {
    Proba(bool),
    Kerdes(Vec<PathBuf>, bool, Vec<String>),
}
pub(crate) fn osszes_engedelyezett() -> bool {
    OSSZES_ENGED.with(std::cell::Cell::get)
}
pub(crate) fn osszes_e(effekt: &str) -> bool {
    effekt == OSSZES_KONYVTAR || effekt == super::OSSZES_NEZO
}
fn osszes_kuldo() -> Sender<OsszesValasz> {
    OSSZES_CSATORNA.with(|c| c.borrow_mut().get_or_insert_with(mpsc::channel).0.clone())
}
fn ini_mezok(utak: &[PathBuf]) -> Vec<Option<(Option<String>, u32, u8)>> {
    let mut dokumentumok: Vec<(PathBuf, Option<pr_ini::IniDocument>)> = Vec::new();
    utak.iter()
        .map(|ut| {
            let mappa = ut.parent().map(Path::to_path_buf).unwrap_or_default();
            if !dokumentumok.iter().any(|(m, _)| *m == mappa) {
                let ini = mappa.join(".picasa.ini");
                dokumentumok.push((mappa.clone(), pr_ini::iras::betolt_vagy_ures(&ini).ok()));
            }
            dokumentumok
                .iter()
                .find(|(m, _)| *m == mappa)
                .and_then(|(_, d)| d.as_ref())
                .map(|d| {
                    let m = pr_ini::mezok::photo_fields(d, &nev(ut));
                    (m.filters.map(str::to_owned), m.rotate_steps, m.flip_flags)
                })
        })
        .collect()
}
/// Él-e a tétel: az első nem szerkesztetlen kép dönt; a csak elforgatott szürkít.
fn osszes_allapot(utak: &[PathBuf], fuggoben: Option<&str>) -> bool {
    for (hely, mezo) in ini_mezok(utak).into_iter().enumerate() {
        let Some((lanc, forgatas, tukrozes)) = mezo else {
            continue;
        };
        let lanc = if hely == 0 && fuggoben.is_some() {
            fuggoben
        } else {
            lanc.as_deref()
        };
        let szerkesztett =
            lanc.is_some_and(|l| !l.trim().is_empty()) || tukrozes > 0 && forgatas % 4 == 0;
        let allapot = if szerkesztett {
            1
        } else if forgatas % 4 != 0 {
            2
        } else {
            0
        };
        if allapot != 0 {
            return allapot == 1;
        }
    }
    false
}
fn vorosszem_nevek(utak: &[PathBuf]) -> Vec<String> {
    utak.iter()
        .zip(ini_mezok(utak))
        .filter(|(_, mezo)| {
            mezo.as_ref()
                .and_then(|(lanc, ..)| lanc.as_deref())
                .is_some_and(|lanc| {
                    lanc.split(';')
                        .any(|tag| tag.split('=').next() == Some("redeye"))
                })
        })
        .map(|(ut, _)| nev(ut))
        .collect()
}
/// A szerkesztés-könyvelés törlése; a forgatás marad, a kulcsok visszavonható.
pub(super) fn osszes_torlese(utak: &[PathBuf], jel: &AtomicBool, haladas: &Haladas<'_>) -> Kesz {
    koteg(
        utak,
        false,
        None,
        true,
        (jel, haladas),
        &|regi, mut uj, ut| {
            let korabbi = korabbi(regi, ut, &OSSZES_KULCSOK);
            for kulcs in OSSZES_KULCSOK {
                uj = uj.kulcs_torolve(&nev(ut), kulcs)?;
            }
            Ok((uj, true, Some(korabbi)))
        },
    )
}
fn celkepek(app: &AppWindow, allapot: &Allapot) -> Vec<PathBuf> {
    if app.get_nezo_nyitva() {
        allapot.nezo_celkep_ut().into_iter().collect()
    } else {
        allapot.kijelolt_utak()
    }
}
/// A nyitott menük tétele is frissül a háttérben futó próba válasza szerint.
fn menu_frissitese(app: &AppWindow) {
    let allapot = app.global::<MenuAllapot>();
    for panel in allapot.get_panelek().iter() {
        for sor in 0..panel.tetelek.row_count() {
            let Some(tetel) = panel.tetelek.row_data(sor) else {
                continue;
            };
            let osszes = matches!(
                tetel.azonosito.as_str(),
                "contextMenuUndoAllEdits" | "viewerMenuUndoAllEdits" | "menuPictureUndoAllEdits"
            );
            if osszes {
                let tiltott = !crate::menusor_felulet::elerheto(app, &tetel.azonosito);
                panel
                    .tetelek
                    .set_row_data(sor, MenuTetel { tiltott, ..tetel });
            }
        }
    }
}
/// A kérdés sorai ott törve, ahol a PicasaPy 320 képpontos üzenete törik.
fn kerdes_sorai(szoveg: &str) -> Vec<slint::SharedString> {
    szoveg
        .replace("amelyet ", "amelyet\n")
        .replace(
            "vörösszemjavításokat később",
            "vörösszemjavításokat\nkésőbb",
        )
        .split('\n')
        .map(|sor| sor.trim_end().into())
        .collect()
}
fn kerdes_nyitasa(app: &AppWindow, utak: Vec<PathBuf>, konyvtar: bool, nevek: Vec<String>) {
    if utak.is_empty() {
        return;
    }
    let mut szoveg = if konyvtar {
        "Ezzel a művelettel eltávolít minden módosítást, amelyet az ÖSSZES kijelölt képre alkalmazott. Folytatja?"
    } else {
        "Ezzel a művelettel eltávolít minden módosítást, amelyet eddig az aktuális képre alkalmazott. Folytatja?"
    }.to_owned();
    if !nevek.is_empty() {
        szoveg += &format!("\n\nA(z) {} képen vörösszemjavítások történtek.\nHa eltávolít minden szerkesztést, a vörösszemjavításokat később nem lehet újra alkalmazni. \nBiztos, hogy végleg eltávolítja a javításokat?", nevek.join(", "));
    }
    OSSZES_CEL.with(|cel| *cel.borrow_mut() = utak);
    let ablak = app.global::<crate::MentesAllapot>();
    ablak.set_cim("Jóváhagyás".into());
    ablak.set_osszes_sorok(slint::ModelRc::new(slint::VecModel::from(kerdes_sorai(
        &szoveg,
    ))));
    ablak.set_szoveg(szoveg.into());
    ablak.set_fokusz(0);
    ablak.set_parbeszed(6);
}
/// A menüpont kattintása: a kérdés háttérszálon készül, ini-olvasással.
pub(crate) fn osszes_keres(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>, konyvtar: bool) {
    let Ok(allapot) = allapot.try_borrow() else {
        return;
    };
    let utak = celkepek(app, &allapot);
    if utak.is_empty() {
        return;
    }
    let ki = osszes_kuldo();
    let _ = std::thread::Builder::new()
        .name("osszes-visszavonasa".into())
        .spawn(move || {
            let nevek = vorosszem_nevek(&utak);
            let _ = ki.send(OsszesValasz::Kerdes(utak, konyvtar, nevek));
        });
}
/// A kérdés gombja: igenre sorba áll, mozgó mappánál a várakozó kérések közé.
pub(crate) fn osszes_valasz(app: &AppWindow, ki: &Sender<FeluletiEsemeny>, igen: bool) {
    // nyitott kérdés mellett a várakozó sor áll
    app.global::<crate::MentesAllapot>().set_parbeszed(0);
    let utak = OSSZES_CEL.with(|cel| std::mem::take(&mut *cel.borrow_mut()));
    if igen && !utak.is_empty() {
        let parancs = CsoportosParancs::Effekt(OSSZES_KONYVTAR);
        if app.global::<crate::AthelyezesAllapot>().get_mappa_mozog() {
            let _ = ki.send(FeluletiEsemeny::CsoportosKerelem(parancs, utak, true));
        } else {
            sorba_indit(parancs, utak, true, false);
        }
    }
}
/// Kötegelt írás, visszavonás vagy tükrözés után az engedély újra mérendő.
pub(super) fn osszes_ujraprobalas() {
    OSSZES_PROBALT.with(|p| *p.borrow_mut() = None);
}
/// Az időzítő üteme: válaszok átvétele, célkép változásakor új próba háttérben.
pub(crate) fn osszes_utem(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>) {
    let valaszok: Vec<OsszesValasz> = OSSZES_CSATORNA.with(|csatorna| {
        let mut valaszok = Vec::new();
        if let Some((_, be)) = csatorna.borrow().as_ref() {
            while let Ok(valasz) = be.try_recv() {
                valaszok.push(valasz);
            }
        }
        valaszok
    });
    for valasz in valaszok {
        match valasz {
            OsszesValasz::Proba(enged) => {
                OSSZES_FUT.with(|fut| fut.set(false));
                OSSZES_ENGED.with(|a| a.set(enged));
                menu_frissitese(app);
            }
            OsszesValasz::Kerdes(utak, konyvtar, nevek) => {
                kerdes_nyitasa(app, utak, konyvtar, nevek)
            }
        }
    }
    if OSSZES_FUT.with(std::cell::Cell::get) {
        return;
    }
    let Ok(allapot) = allapot.try_borrow() else {
        return;
    };
    let utak = celkepek(app, &allapot);
    let tartalom = app.global::<crate::MentesAllapot>().get_tartalom();
    let kulcs = (utak.clone(), allapot.szerkesztes_jele(), tartalom);
    if OSSZES_PROBALT.with(|p| p.borrow().as_ref() == Some(&kulcs)) {
        return;
    }
    // kijelöléskor és külső ini változásakor a régi érték nem maradhat
    OSSZES_ENGED.with(|a| a.set(false));
    menu_frissitese(app);
    let fuggoben = (utak.len() == 1)
        .then(|| {
            allapot
                .fuggoben_levo_szerkesztes(&utak[0])
                .map(|(lanc, _)| lanc)
        })
        .flatten();
    OSSZES_PROBALT.with(|p| *p.borrow_mut() = Some(kulcs));
    OSSZES_FUT.with(|fut| fut.set(true));
    let ki = osszes_kuldo();
    let indult = std::thread::Builder::new()
        .name("osszes-proba".into())
        .spawn(move || {
            let _ = ki.send(OsszesValasz::Proba(osszes_allapot(
                &utak,
                fuggoben.as_deref(),
            )));
        });
    if indult.is_err() {
        OSSZES_FUT.with(|fut| fut.set(false));
    }
}
