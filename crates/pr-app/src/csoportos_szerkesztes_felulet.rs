//! A Kép menü Csoportos szerkesztés almenüje (#944): kijelölt képekre, nézőben a nézett
//! képre hat, mappánként egy írással, háttérszálon, panellel, egy lépéses visszavonással.
use super::racs_felulet::FeluletiEsemeny;
use crate::felulet_generalt::CsoportosSzerkesztesAllapot;
use crate::racsmodell::Allapot;
use crate::{AppWindow, HibasavAllapot, MenuAllapot, TarsitasAllapot};
use pr_ini::{IniDocument, IniError};
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;
#[path = "csoportos_jelek.rs"]
pub(crate) mod jelek;
#[path = "csoportos_sor_kapu.rs"]
pub(crate) mod sor_kapu;
#[path = "csoportos_rejtes_parancs.rs"]
mod rejtes_parancs;
use jelek::Csillagozas;
const VIDEO_SZOVEG: &str = "Néhány képet nem sikerült módosítani a fájltípusa miatt. \
    Megjegyzendő, hogy mozgóképekre nem lehet effektusokat alkalmazni.";
const FORGATAS_SZOVEG: &str = "Egy vagy több képet nem lehetett elforgatni a fájltípus miatt.";
#[cfg(test)]
pub(super) fn teszt_kesz_sorszam() -> u64 {
    sor_kapu::teszt_kesz_sorszam()
}
#[cfg(test)]
pub(in crate::felulet) fn teszt_kovetkezo_munkat_lassit(
    indult: Sender<()>,
    enged: mpsc::Receiver<()>,
) {
    sor_kapu::teszt_kovetkezo_munkat_lassit(indult, enged);
}
const PANEL_NEV_HELY: f32 = 230.0;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CsoportosParancs {
    Effekt(&'static str),
    /// A Ctrl+Shift+B és a Ctrl+Shift+E effektje, nézőben fülváltás nélkül (#944).
    BillentyuEffekt(&'static str),
    Forgatas(i32),
    Szoveg(bool),
    Tukrozes(u8),
    Csillag(Csillagozas),
    /// A kiválasztott képek elrejtése vagy megjelenítése.
    Rejtes(bool),
    /// A helyi menüben a kattintott kép állapota szerint vált.
    RejtesValtas,
    Visszavonas,
}
use CsoportosParancs::*;
pub(crate) const OSSZES_KONYVTAR: &str = "osszesVisszavonasaKonyvtar";
pub(crate) const OSSZES_NEZO: &str = "osszesVisszavonasaNezo";
const TETELEK: &[(&str, CsoportosParancs)] = &[
    ("menuBatchRotateRight", Forgatas(1)),
    ("menuBatchRotateLeft", Forgatas(-1)),
    ("menuBatchAutoContrast", Effekt("autolight")),
    ("menuBatchAutoColor", Effekt("autocolor")),
    ("menuBatchEnhance", Effekt("enhance")),
    ("menuBatchSepia", Effekt("sepia")),
    ("menuBatchSharpen", Effekt("unsharp")),
    ("menuBatchWarmify", Effekt("warm")),
    ("menuBatchFilmGrain", Effekt("grain2")),
    ("menuBatchBlackWhite", Effekt("bw")),
    ("menuPictureShowText", Szoveg(true)),
    ("menuPictureHideText", Szoveg(false)),
    ("menuPictureHide", Rejtes(true)),
    ("menuPictureUnhide", Rejtes(false)),
    ("contextMenuHide", RejtesValtas),
    ("viewerMenuHide", RejtesValtas),
    ("menuEditUndoBatchEdit", Visszavonas),
    // billentyűről és helyi menüből jönnek (`jelek`), menüsorbeli tételük nincs
    ("jelFeketeFeher", BillentyuEffekt("bw")),
    ("jelJavitas", BillentyuEffekt("enhance")),
    ("contextMenuUndoAllEdits", Effekt(OSSZES_KONYVTAR)),
    ("menuPictureUndoAllEdits", Effekt(OSSZES_KONYVTAR)),
    ("viewerMenuUndoAllEdits", Effekt(OSSZES_NEZO)),
    ("jelTukrozesVizszintes", Tukrozes(1)),
    ("jelTukrozesFuggoleges", Tukrozes(2)),
    ("jelCsillagValtas", Csillag(Csillagozas::Valt)),
    ("jelCsillagozas", Csillag(Csillagozas::Hozzaad)),
    (jelek::NEZO_FORGATAS_JOBBRA, Forgatas(1)),
    (jelek::NEZO_FORGATAS_BALRA, Forgatas(-1)),
];
impl CsoportosParancs {
    pub(crate) fn azonosito(&self) -> &'static str {
        TETELEK
            .iter()
            .find(|(_, p)| p == self)
            .map(|(a, _)| *a)
            .unwrap_or_default()
    }
}
pub(crate) fn parancs(azonosito: &str) -> Option<CsoportosParancs> {
    TETELEK
        .iter()
        .find(|(a, _)| *a == azonosito)
        .map(|(_, p)| *p)
}
/// Egy kép előző értékei a visszavonáshoz; csak az effekt vonható vissza.
use sor_kapu::Korabbi;
const KULCSOK: [&str; 2] = ["filters", "crop"];
fn korabbi(regi: &IniDocument, ut: &Path, kulcsok: &[&'static str]) -> Korabbi {
    let szakasz = regi.section(&nev(ut));
    let ertekek = kulcsok
        .iter()
        .map(|k| (*k, szakasz.and_then(|s| s.get(k)).map(str::to_owned)))
        .collect();
    (ut.to_path_buf(), ertekek)
}
#[cfg(test)]
pub(crate) fn allapot_nullazasa() {
    sor_kapu::visszavonas_beallit(None);
    sor_kapu::fuggo_effekt_nullazasa();
}
pub(crate) fn van_visszavonas() -> bool {
    sor_kapu::visszavonas_van()
}
pub(in crate::felulet) fn mappat_atir(regi: &Path, uj: &Path) {
    sor_kapu::visszavonas_mappat_atir(regi, uj);
}
/// A lánc bővítése a PicasaPy írása szerint; hibás tagú lánc mappája nem íródik.
pub(crate) fn lanc_bovitese(lanc: &str, nev: &str) -> IniEredmeny<String> {
    // az átírás új hibás tagot is adhat (`Sepia=1,0.5` helyett `sepia=1,0.5`): az sem íródik
    pr_render::lanc_or::lanc_bovitese(lanc, nev)
        .filter(|uj| pr_render::lanc_or::visszautasitas(lanc, uj, "").is_none())
        .ok_or(IniError::HibasLanc)
}
fn nev(ut: &Path) -> String {
    ut.file_name()
        .map(|nev| nev.to_string_lossy().into_owned())
        .unwrap_or_default()
}
fn video_e(ut: &Path) -> bool {
    pr_scan::fajltipusok::media_fajta(ut) == Some(pr_scan::fajltipusok::Fajta::Video)
}
fn csoportok(utak: &[PathBuf]) -> io::Result<Vec<(PathBuf, Vec<PathBuf>)>> {
    let mut csoportok: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    for ut in utak {
        let mappa = ut
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| io::Error::other("a kép mappája nem állapítható meg"))?;
        match csoportok.iter_mut().find(|(jelolt, _)| *jelolt == mappa) {
            Some((_, kepek)) => kepek.push(ut.clone()),
            None => csoportok.push((mappa, vec![ut.clone()])),
        }
    }
    Ok(csoportok)
}
pub(super) struct Kesz {
    pub(super) korabbi: Vec<Korabbi>,
    pub(super) utak: Vec<PathBuf>,
    pub(super) figyelmeztetes: Option<&'static str>,
    pub(super) hiba: Option<String>,
    /// A forgatás új lépésszáma képenként, a néző frissítéséhez.
    pub(super) forgatasok: HashMap<PathBuf, i32>,
    /// A csillag új állapota képenként, a rács azonnali frissítéséhez.
    pub(super) csillagok: HashMap<PathBuf, bool>,
}
type IniEredmeny<T> = Result<T, IniError>;
/// Egy mappa elkészült: az írt képei, a neve, a kész és az összes mappa száma.
type Haladas<'a> = dyn Fn(&[PathBuf], String, usize, usize) + 'a;
type Muvelet<'a> = &'a dyn Fn(
    &IniDocument,
    IniDocument,
    &Path,
) -> IniEredmeny<(IniDocument, bool, Option<Korabbi>)>;
// A közös köteg: mappánként egy írás; a videó a hívó kérésére kimarad.
fn koteg(
    utak: &[PathBuf],
    video_kimarad: bool,
    video_szoveg: Option<&'static str>,
    idobelyeg: bool,
    folyamat: (&AtomicBool, &Haladas<'_>),
    muvelet: Muvelet<'_>,
) -> Kesz {
    let kepek: Vec<PathBuf> = utak
        .iter()
        .filter(|ut| !video_kimarad || !video_e(ut))
        .cloned()
        .collect();
    let kihagyott = utak.len() - kepek.len();
    let (mut korabbi, mut erintett) = (Vec::new(), Vec::new());
    let figyelmeztetes = (kihagyott > 0).then_some(video_szoveg).flatten();
    // írási hiba mellett is szól a kihagyott videókról, mint a PicasaPy
    let reszleges = move |korabbi, utak, hiba: String| Kesz {
        korabbi,
        utak,
        figyelmeztetes,
        hiba: Some(hiba),
        forgatasok: HashMap::new(),
        csillagok: HashMap::new(),
    };
    let csoportok = match csoportok(&kepek) {
        Ok(csoportok) => csoportok,
        Err(hiba) => return reszleges(korabbi, erintett, hiba.to_string()),
    };
    let osszes = csoportok.len();
    for (sorszam, (mappa, kepek)) in csoportok.into_iter().enumerate() {
        if folyamat.0.load(Ordering::Relaxed) {
            break;
        }
        let belyegek: Vec<String> = if idobelyeg {
            match kepek
                .iter()
                .map(|_| crate::szerkeszto::aktualis_backuphash())
                .collect::<io::Result<Vec<_>>>()
            {
                Ok(belyegek) => belyegek,
                Err(hiba) => return reszleges(korabbi, erintett, hiba.to_string()),
            }
        } else {
            Vec::new()
        };
        let rogzitett: RefCell<(Vec<PathBuf>, Vec<Korabbi>)> = RefCell::default();
        let ini = mappa.join(".picasa.ini");
        // a kiírás és a naplózás között a saját írás ne látsszon külső felülírásnak
        let _sajat = crate::sajat_iras::SajatIras::kezd(&ini);
        let iras = pr_ini::iras::dokumentum_frissit(&ini, true, |regi| {
            let mut uj = regi.clone();
            let mut sorok = (Vec::new(), Vec::new());
            for (hely, ut) in kepek.iter().enumerate() {
                let (mut kesz, erintett_e, korabbi) = muvelet(regi, uj, ut)?;
                if erintett_e {
                    if idobelyeg {
                        kesz = kesz.ertek_beallitva(&nev(ut), "backuphash", &belyegek[hely])?;
                    }
                    sorok.0.push(ut.clone());
                    sorok.1.extend(korabbi);
                }
                uj = kesz;
            }
            *rogzitett.borrow_mut() = sorok;
            Ok(uj)
        });
        if let Err(hiba) = iras {
            let szoveg = hiba.to_string();
            let szoveg = hiba.raw_os_error().map_or(szoveg.clone(), |kod| {
                crate::mentes_eredeti_felulet::os_reszlet(kod, &szoveg, &ini, cfg!(windows))
            });
            return reszleges(korabbi, erintett, szoveg);
        }
        let (utak, regi) = rogzitett.into_inner();
        folyamat.1(&utak, nev(&mappa), sorszam + 1, osszes);
        erintett.extend(utak);
        korabbi.extend(regi);
    }
    Kesz {
        korabbi,
        utak: erintett,
        figyelmeztetes,
        hiba: None,
        forgatasok: HashMap::new(),
        csillagok: HashMap::new(),
    }
}
fn alkalmaz(utak: &[PathBuf], effekt: &str, jel: &AtomicBool, haladas: &Haladas<'_>) -> Kesz {
    koteg(
        utak,
        true,
        Some(VIDEO_SZOVEG),
        true,
        (jel, haladas),
        &|regi, uj, ut| {
            let regi_lanc = regi.section(&nev(ut)).and_then(|s| s.get("filters"));
            let lanc = lanc_bovitese(regi_lanc.unwrap_or_default(), effekt)?;
            let uj = uj.ertek_beallitva(&nev(ut), "filters", &lanc)?;
            Ok((uj, true, Some(korabbi(regi, ut, &KULCSOK))))
        },
    )
}
// A forgatás megőrző szabálya: nulla lépésnél a meglévő sor marad.
fn forgatas_mutacio(
    regi: &IniDocument,
    uj: IniDocument,
    nev: &str,
    lepes: u32,
) -> IniEredmeny<IniDocument> {
    if lepes != 0 {
        uj.ertek_beallitva(nev, "rotate", &format!("rotate({lepes})"))
    } else if regi.section(nev).is_some_and(|s| s.get("rotate").is_some()) {
        uj.ertek_beallitva(nev, "rotate", "rotate(0)")
    } else {
        uj.kulcs_torolve(nev, "rotate")
    }
}
fn forgat(utak: &[PathBuf], delta: i32, jel: &AtomicBool, haladas: &Haladas<'_>) -> Kesz {
    let forgatasok: RefCell<HashMap<PathBuf, i32>> = RefCell::default();
    let kesz = koteg(utak, true, None, true, (jel, haladas), &|regi, uj, ut| {
        // a lépésszám a meglévő olvasó útról jön, nem saját értelmezés
        let most = pr_ini::mezok::photo_fields(regi, &nev(ut)).rotate_steps as i32;
        let lepes = (most + delta).rem_euclid(4);
        forgatasok.borrow_mut().insert(ut.to_path_buf(), lepes);
        let uj = forgatas_mutacio(regi, uj, &nev(ut), lepes.unsigned_abs())?;
        Ok((uj, true, None))
    });
    Kesz {
        forgatasok: forgatasok.into_inner(),
        ..kesz
    }
}
fn szoveg_atallitando(ini: &IniDocument, ut: &Path, lathato: bool) -> bool {
    use pr_render::lanc::szoveg::{aktiv_ertelmezese, SzovegErtek};
    ini.section(&nev(ut)).is_some_and(|szakasz| {
        // a nulla blokkos `text=0;` is feliratnak számít, mint a PicasaPy `parse_text`-nél
        let szoveges = matches!(
            szakasz.get("text").map(SzovegErtek::ertelmez),
            Some(SzovegErtek::Blokkok(_))
        );
        szoveges && aktiv_ertelmezese(szakasz.get("textactive")) != lathato
    })
}
fn szoveg_lathatosag(
    utak: &[PathBuf],
    lathato: bool,
    jel: &AtomicBool,
    haladas: &Haladas<'_>,
) -> Kesz {
    // csak az átállítandó képek mappája íródik, az olvashatatlan fájlú mappa kimarad
    let atallitando: Vec<PathBuf> = csoportok(utak)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(mappa, kepek)| {
            let ini = pr_ini::iras::betolt_vagy_ures(&mappa.join(".picasa.ini")).ok()?;
            Some(
                kepek
                    .into_iter()
                    .filter(|ut| szoveg_atallitando(&ini, ut, lathato))
                    .collect::<Vec<_>>(),
            )
        })
        .flatten()
        .collect();
    let ertek = if lathato { "1" } else { "0" };
    koteg(
        &atallitando,
        true,
        None,
        false,
        (jel, haladas),
        &|regi, uj, ut| {
            if szoveg_atallitando(regi, ut, lathato) {
                let uj = uj.ertek_beallitva(&nev(ut), "textactive", ertek)?;
                Ok((uj, true, None))
            } else {
                Ok((uj, false, None))
            }
        },
    )
}
fn visszavonas(korabbi: &[Korabbi], jel: &AtomicBool, haladas: &Haladas<'_>) -> Kesz {
    let utak: Vec<PathBuf> = korabbi.iter().map(|(ut, _)| ut.clone()).collect();
    // a visszaállítás is írás: a kép friss időbélyeget kap
    koteg(
        &utak,
        false,
        None,
        true,
        (jel, haladas),
        &|_, mut uj, ut| {
            if let Some((_, ertekek)) = korabbi.iter().find(|(jelolt, _)| jelolt == ut) {
                for (kulcs, ertek) in ertekek {
                    uj = match ertek {
                        Some(ertek) => uj.ertek_beallitva(&nev(ut), kulcs, ertek)?,
                        None => uj.kulcs_torolve(&nev(ut), kulcs)?,
                    };
                }
                Ok((uj, true, None))
            } else {
                Ok((uj, false, None))
            }
        },
    )
}
enum Uzenet {
    Haladas(String, usize, usize),
    /// Az eredmény, a parancsa (új visszavonási lépést csak az effekt ad), és a sorból jött-e.
    Kesz(Kesz, CsoportosParancs, bool, bool),
}
fn tajekoztatas(app: &AppWindow, uzenet: &str) {
    let ablak = app.global::<TarsitasAllapot>();
    ablak.set_hiba_cim("Info".into());
    ablak.set_hiba(uzenet.into());
}
/// Egy kattintás: parancs, kijelölt képek, visszavonandó köteg, hibasáv, sorból jött-e.
type Keres = (CsoportosParancs, Vec<PathBuf>, Vec<Korabbi>, bool, bool);
struct Futo {
    szal: JoinHandle<()>,
    effekt: bool,
}
/// Bezáráskor a forgatás, a szöveg és a visszavonás minden mappára lefut; az effekt megszakad.
pub(crate) struct Orzo {
    az: u64,
    _idozito: Timer,
    megszakitva: Arc<AtomicBool>,
    futo: Rc<RefCell<Option<Futo>>>,
    sor: Rc<RefCell<VecDeque<Keres>>>,
    figyelok: sor_kapu::Figyelok,
    gyorstar: PathBuf,
}
impl Drop for Orzo {
    fn drop(&mut self) {
        // időkorlát nincs: a visszavonás lépése csak a memóriában él, ami félbemarad, elvész
        if let Some(futo) = self.futo.borrow_mut().take() {
            if futo.effekt {
                self.megszakitva.store(true, Ordering::Relaxed);
            }
            if futo.szal.join().is_err() {
                crate::naplo("a csoportos szerkesztés szála elszállt");
            }
        }
        let varakozok: Vec<Keres> = self.sor.borrow_mut().drain(..).collect();
        for keres in varakozok {
            if matches!(keres.0, Effekt(_) | BillentyuEffekt(_)) {
                continue;
            }
            let (ki, _) = mpsc::channel();
            let kesz = futtat(munka(keres, &self.gyorstar, Arc::default(), ki));
            if let Some(hiba) = kesz.hiba {
                crate::naplo(&format!("csoportos szerkesztés kilépéskor: {hiba}"));
            }
        }
        sor_kapu::felold(self.az, &self.figyelok);
    }
}
type Munka = Box<dyn FnOnce() -> Kesz + Send>;
/// A parancs munkája; a haladás a `ki` csatornán megy.
fn munka(
    (parancs, utak, korabbi, _, _): Keres,
    gyorstar: &Path,
    megszakitva: Arc<AtomicBool>,
    ki: Sender<Uzenet>,
) -> Munka {
    // a láncot író kötegek a szerkesztés-naplóba is bekerülnek
    let naplozando = matches!(parancs, Effekt(_) | BillentyuEffekt(_) | Visszavonas)
        .then(|| gyorstar.to_path_buf());
    let haladas = move |utak: &[PathBuf], mappa, kesz, osszes| {
        if let Some(gyorstar) = &naplozando {
            crate::figyelmezteto_felulet::koteg_naplozasa(gyorstar, utak);
        }
        let _ = ki.send(Uzenet::Haladas(mappa, kesz, osszes));
    };
    match parancs {
        Effekt(effekt) if sor_kapu::osszes_e(effekt) => {
            Box::new(move || sor_kapu::osszes_torlese(&utak, &megszakitva, &haladas))
        }
        Effekt(effekt) | BillentyuEffekt(effekt) => {
            Box::new(move || alkalmaz(&utak, effekt, &megszakitva, &haladas))
        }
        Forgatas(delta) => Box::new(move || forgat(&utak, delta, &megszakitva, &haladas)),
        Szoveg(lathato) => {
            Box::new(move || szoveg_lathatosag(&utak, lathato, &megszakitva, &haladas))
        }
        Tukrozes(bit) => Box::new(move || jelek::tukroz(&utak, bit, &megszakitva, &haladas)),
        Csillag(mod_ertek) => {
            Box::new(move || jelek::csillagoz(&utak, mod_ertek, &megszakitva, &haladas))
        }
        Rejtes(rejtett) => {
            Box::new(move || jelek::rejtes(&utak, rejtett, &megszakitva, &haladas))
        }
        RejtesValtas => unreachable!("a helyi menü váltóparancsát indítás előtt feloldjuk"),
        Visszavonas => Box::new(move || visszavonas(&korabbi, &megszakitva, &haladas)),
    }
}
fn futtat(munka: Munka) -> Kesz {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(munka)).unwrap_or_else(|_| Kesz {
        korabbi: Vec::new(),
        utak: Vec::new(),
        figyelmeztetes: None,
        hiba: Some("a művelet váratlanul megállt".into()),
        forgatasok: HashMap::new(),
        csillagok: HashMap::new(),
    })
}
/// A panel mappaneve középen rövidítve (`Text.ElideMiddle`); a szélességet a rejtett mérő adja.
fn mappa_kiirasa(app: &AppWindow, mappa: &str) {
    let rovid =
        crate::duplikatum_felulet::nev::nev_kozepen_roviditve(mappa, PANEL_NEV_HELY, |minta| {
            app.set_duplikatum_nev_minta(minta.into());
            // a mérő 10 képpontos betűre ad értéket, a panel 12 képpontos
            app.get_duplikatum_nev_szelesseg() * 1.2
        });
    app.global::<CsoportosSzerkesztesAllapot>()
        .set_mappa(rovid.into());
}
fn indit(
    app: &AppWindow,
    keres: Keres,
    gyorstar: &Path,
    uzenet_ki: &Sender<Uzenet>,
    megszakitva: &Arc<AtomicBool>,
) -> Option<Futo> {
    megszakitva.store(false, Ordering::Relaxed);
    let (parancs, utak, _, hibasav_latszik, sorbol) = &keres;
    let (parancs, hibasav_latszik, sorbol) = (*parancs, *hibasav_latszik, *sorbol);
    if parancs != Visszavonas {
        let videora_is = matches!(parancs, Csillag(_))
            || matches!(parancs, Effekt(effekt) if sor_kapu::osszes_e(effekt));
        let kepek: Vec<PathBuf> = utak
            .iter()
            .filter(|u| videora_is || !video_e(u))
            .cloned()
            .collect();
        // a forgatás és a tükrözés figyelmeztetése a PicasaPy szerint előre, az effekté a végén jön
        match parancs {
            Effekt(_) | BillentyuEffekt(_) if kepek.is_empty() => tajekoztatas(app, VIDEO_SZOVEG),
            Forgatas(_) | Tukrozes(_) if kepek.len() < utak.len() => {
                tajekoztatas(app, FORGATAS_SZOVEG);
            }
            _ => {}
        }
        if kepek.is_empty() {
            return None;
        }
        // panel és Mégse gomb csak az effektnél jár
        if matches!(parancs, Effekt(_) | BillentyuEffekt(_)) {
            let panel = app.global::<CsoportosSzerkesztesAllapot>();
            let elso = kepek.first().and_then(|u| u.parent()).map(nev);
            mappa_kiirasa(app, &elso.unwrap_or_default());
            panel.set_kesz(0);
            panel.set_osszes(csoportok(&kepek).map(|c| c.len() as i32).unwrap_or(0));
            panel.set_aktiv(true);
        }
    }
    let munka = munka(keres, gyorstar, Arc::clone(megszakitva), uzenet_ki.clone());
    #[cfg(test)]
    let lassito = sor_kapu::kovetkezo_lassito();
    let ki = uzenet_ki.clone();
    let szal = std::thread::Builder::new()
        .name("csoportos-szerkesztes".into())
        .spawn(move || {
            #[cfg(test)]
            if let Some(lassito) = lassito {
                lassito();
            }
            let _ = ki.send(Uzenet::Kesz(
                futtat(munka),
                parancs,
                hibasav_latszik,
                sorbol,
            ));
        });
    match szal {
        Ok(szal) => Some(Futo {
            szal,
            effekt: matches!(parancs, Effekt(_) | BillentyuEffekt(_)),
        }),
        Err(hiba) => {
            app.global::<CsoportosSzerkesztesAllapot>().set_aktiv(false);
            tajekoztatas(app, &hiba.to_string());
            None
        }
    }
}
fn effektet_ir((parancs, utak, ..): &Keres) -> bool {
    matches!(parancs, Effekt(effekt) if sor_kapu::osszes_e(effekt))
        || matches!(parancs, Effekt(_) | BillentyuEffekt(_)) && utak.iter().any(|ut| !video_e(ut))
}
pub(in crate::felulet) fn csoportos_sorbol(
    parancs: CsoportosParancs,
    utak: Vec<PathBuf>,
    hibasav: bool,
) -> bool {
    sor_kapu::sorbol_indit(parancs, utak, hibasav)
}

pub(in crate::felulet) fn csillagozas_sorbol(mod_ertek: Csillagozas, utak: Vec<PathBuf>) -> bool {
    let hibasav = jelek::hibasav_latszik(Csillag(mod_ertek), "", utak.len());
    csoportos_sorbol(Csillag(mod_ertek), utak, hibasav)
}

pub(in crate::felulet) fn jelzes_ha_kesz(ki: Sender<()>) {
    sor_kapu::jelzes_ha_kesz(ki);
}

pub(super) fn bekot_kezelo(app: &AppWindow, kezelo: &super::Kezelo, gyorstar: &Path) -> Orzo {
    bekot(app, &kezelo.allapot, kezelo.felulet_ki.clone(), gyorstar)
}

pub(crate) fn bekot(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    felulet_ki: Sender<FeluletiEsemeny>,
    gyorstar: &Path,
) -> Orzo {
    let (uzenet_ki, uzenet_be) = mpsc::channel::<Uzenet>();
    let szal: Rc<RefCell<Option<Futo>>> = Rc::default();
    let megszakitva = Arc::new(AtomicBool::new(false));
    let az = sor_kapu::uj_azonosito();
    let figyelok: sor_kapu::Figyelok = Rc::default();
    let megse = Arc::clone(&megszakitva);
    let sor: Rc<RefCell<VecDeque<Keres>>> = Rc::default();
    let (sor_megse, figyelok_megse) = (Rc::clone(&sor), Rc::clone(&figyelok));
    app.global::<CsoportosSzerkesztesAllapot>()
        .on_megse(move || {
            megse.store(true, Ordering::Relaxed);
            let elvetett = sor_megse
                .borrow()
                .iter()
                .filter(|keres| effektet_ir(keres))
                .count();
            sor_megse.borrow_mut().retain(|keres| !effektet_ir(keres));
            // az elvetett várakozó effekt nem ír: az előző visszavonás megmarad
            sor_kapu::fuggo_effekt_csokkentese(elvetett);
            sor_kapu::leptet(&figyelok_megse, elvetett);
        });
    jelek::tajekoztato_bezarasa(app);
    let (gyenge_valasz, ki_valasz) = (app.as_weak(), felulet_ki.clone());
    app.global::<crate::MentesAllapot>()
        .on_osszes_valasz(move |igen| {
            if let Some(app) = gyenge_valasz.upgrade() {
                sor_kapu::osszes_valasz(&app, &ki_valasz, igen);
            }
        });
    let (gyenge, futo, sor_be, ki_inditas, figyelok_kov) = (
        app.as_weak(),
        Rc::clone(&szal),
        Rc::clone(&sor),
        felulet_ki.clone(),
        Rc::clone(&figyelok),
    );
    let (jel, gyorstar) = (Arc::clone(&megszakitva), gyorstar.to_path_buf());
    let kilepeskor = (Rc::clone(&sor), gyorstar.clone());
    let kovetkezo = Rc::new(move || {
        let Some(app) = gyenge.upgrade() else { return };
        while futo.borrow().is_none() {
            let Some(keres) = sor_be.borrow_mut().pop_front() else {
                return;
            };
            let sorbol = keres.4;
            let effekt = effektet_ir(&keres);
            let uj = indit(&app, keres, &gyorstar, &uzenet_ki, &jel);
            if uj.is_none() {
                if effekt {
                    sor_kapu::fuggo_effekt_csokkentese(1);
                }
                if sorbol {
                    let _ = ki_inditas.send(FeluletiEsemeny::SorbanAlltIrasKesz);
                }
                sor_kapu::leptet(&figyelok_kov, 1);
            }
            *futo.borrow_mut() = uj;
        }
    });
    let (futo_kapu, sor_kapu_be) = (Rc::clone(&szal), Rc::clone(&sor));
    let (sor_kuldo, kov_kuldo) = (Rc::clone(&sor), Rc::clone(&kovetkezo));
    sor_kapu::regisztral(
        az,
        &figyelok,
        move || usize::from(futo_kapu.borrow().is_some()) + sor_kapu_be.borrow().len(),
        Rc::new(move |parancs, utak, hibasav, sorbol| {
            let korabbi = if parancs == Visszavonas {
                if sor_kapu::fuggo_effekt() {
                    return false;
                }
                let regi = sor_kapu::visszavonas_atvesz();
                if regi.is_empty() {
                    return false;
                }
                regi
            } else {
                Vec::new()
            };
            let keres = (parancs, utak, korabbi, hibasav, sorbol);
            if effektet_ir(&keres) {
                sor_kapu::fuggo_effekt_novelese();
            }
            sor_kuldo.borrow_mut().push_back(keres);
            kov_kuldo();
            true
        }),
    );
    let (gyenge, allapot_keres, kovetkezo_keres, felulet_ki_keres) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(&kovetkezo),
        felulet_ki.clone(),
    );
    app.global::<MenuAllapot>()
        .on_csoportos_kerve(move |azonosito| {
            let Some(app) = gyenge.upgrade() else { return };
            let Some(mut parancs) = parancs(&azonosito) else {
                return;
            };
            parancs = rejtes_parancs::valaszt(&app, &allapot_keres, parancs);
            if matches!(parancs, Effekt(effekt) if sor_kapu::osszes_e(effekt)) {
                sor_kapu::osszes_keres(&app, &allapot_keres, parancs == Effekt(OSSZES_KONYVTAR));
                return;
            }
            let (mut utak, mut korabbi) = (Vec::new(), Vec::new());
            match parancs {
                Visszavonas => {}
                Effekt(effekt) | BillentyuEffekt(effekt) if app.get_nezo_nyitva() => {
                    if !app.global::<crate::AthelyezesAllapot>().get_mappa_mozog() {
                        // a billentyű fület nem vált, a menüpont igen
                        return if matches!(parancs, BillentyuEffekt(_)) {
                            jelek::nezoben_billentyuvel(&app, effekt)
                        } else {
                            jelek::nezoben(&app, effekt)
                        };
                    }
                    let cel = jelek::celkepek(&app, &allapot_keres, &azonosito);
                    jelek::nezo_effekt_sorba(&app, effekt, cel, &felulet_ki_keres);
                    return;
                }
                _ => utak = rejtes_parancs::celkepek(&app, &allapot_keres, &azonosito),
            }
            if parancs == Visszavonas || !utak.is_empty() {
                if app.global::<crate::AthelyezesAllapot>().get_mappa_mozog() {
                    if parancs == Visszavonas && !van_visszavonas() {
                        return;
                    }
                    let hibasav = jelek::hibasav_latszik(parancs, &azonosito, utak.len());
                    let esemeny = match parancs {
                        Csillag(mod_ertek) => FeluletiEsemeny::CsillagozasKerelem(mod_ertek, utak),
                        _ => FeluletiEsemeny::CsoportosKerelem(parancs, utak, hibasav),
                    };
                    let _ = felulet_ki_keres.send(esemeny);
                    return;
                }
                if parancs == Visszavonas && !sor_kapu::fuggo_effekt() {
                    korabbi = sor_kapu::visszavonas_atvesz();
                }
            }
            if !utak.is_empty() || !korabbi.is_empty() {
                let hibasav = jelek::hibasav_latszik(parancs, &azonosito, utak.len());
                let keres = (parancs, utak, korabbi, hibasav, false);
                // függő effekt alatt a visszavonás szürke, a lépés maga megmarad
                if effektet_ir(&keres) {
                    sor_kapu::fuggo_effekt_novelese();
                }
                sor.borrow_mut().push_back(keres);
                kovetkezo_keres();
            }
        });
    let gyenge = app.as_weak();
    let allapot = Rc::clone(allapot);
    let idozito = Timer::default();
    let futo_szal = Rc::clone(&szal);
    let figyelok_ido = Rc::clone(&figyelok);
    idozito.start(TimerMode::Repeated, Duration::from_millis(30), move || {
        let Some(app) = gyenge.upgrade() else { return };
        while let Ok(uzenet) = uzenet_be.try_recv() {
            match uzenet {
                Uzenet::Haladas(mappa, kesz, osszes) => {
                    mappa_kiirasa(&app, &mappa);
                    let panel = app.global::<CsoportosSzerkesztesAllapot>();
                    panel.set_kesz(i32::try_from(kesz).unwrap_or(i32::MAX));
                    panel.set_osszes(i32::try_from(osszes).unwrap_or(i32::MAX));
                }
                Uzenet::Kesz(mut kesz, parancs, hibasav_latszik, sorbol) => {
                    // a szál az üzenettel végzett, a fogantyúja eldobható
                    drop(futo_szal.borrow_mut().take());
                    app.global::<CsoportosSzerkesztesAllapot>().set_aktiv(false);
                    // csak az írt köteg cseréli le az előző visszavonási lépést
                    if matches!(parancs, Effekt(_) | BillentyuEffekt(_)) {
                        sor_kapu::fuggo_effekt_csokkentese(1);
                        if !kesz.korabbi.is_empty() {
                            let regi = std::mem::take(&mut kesz.korabbi);
                            sor_kapu::visszavonas_beallit(Some(regi));
                        }
                    }
                    sor_kapu::osszes_ujraprobalas();
                    sor_kapu::sorok_frissitese(&allapot, &felulet_ki, parancs, &kesz);
                    if let Rejtes(rejtett) = parancs {
                        if kesz.hiba.is_none() && !kesz.utak.is_empty() {
                            let _ = felulet_ki.send(FeluletiEsemeny::SajatRejtesValtozott(
                                kesz.utak.clone(),
                                rejtett,
                            ));
                        }
                    }
                    if app.get_nezo_nyitva() {
                        jelek::nezo_frissitese(&app, &allapot, parancs, &kesz);
                    }
                    // a hiba a hibasávba vagy a naplóba kerül, a videó tájékoztatásba
                    match &kesz.hiba {
                        Some(hiba) if hibasav_latszik => {
                            app.global::<HibasavAllapot>().set_szoveg(hiba.into());
                        }
                        Some(hiba) => crate::naplo(&format!("csoportos szerkesztés: {hiba}")),
                        None => {}
                    }
                    if let Some(uzenet) = kesz.figyelmeztetes {
                        tajekoztatas(&app, uzenet);
                    }
                    if sorbol {
                        let _ = felulet_ki.send(FeluletiEsemeny::SorbanAlltIrasKesz);
                    }
                    sor_kapu::leptet(&figyelok_ido, 1);
                    #[cfg(test)]
                    sor_kapu::teszt_kesz_jelzes_novelese();
                }
            }
        }
        sor_kapu::osszes_utem(&app, &allapot);
        kovetkezo();
    });
    let (sor, gyorstar) = kilepeskor;
    Orzo {
        az,
        _idozito: idozito,
        megszakitva,
        futo: szal,
        sor,
        figyelok,
        gyorstar,
    }
}
#[cfg(test)]
#[path = "forgatas_csillag_987_tesztek.rs"]
mod forgatas_csillag_tesztek;
#[cfg(test)]
#[path = "csoportos_szerkesztes_tesztek.rs"]
mod tesztek;
