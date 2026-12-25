//! Rendszer-betűtípusok felderítése és betöltése háttérszálon (#751).
//! A felületi szál nem végez lemezműveletet: a beágyazott Open Sans és
//! Liberation Sans azonnal elérhető, a rendszer TTF/TTC/OTF fájljai a
//! háttérből érkeznek.

use crate::{AppWindow, SzovegAllapot, SzovegRenderEredmeny};
use image::RgbaImage;
use pr_render::lanc::szoveg::{SzovegBlokk, VALASZTHATO_BETUTIPUSOK};
use pr_render::szoveg_forgato::{szoveg_fogantyu, szoveg_kijeloles};
use pr_render::szoveg_keret::szoveg_keret;
use pr_render::szoveg_rajz::{beepitett_bajtok, beepitett_betu, BetuBajtok, ValasztottBetu};
use pr_render::szoveg_rajzolo::{szoveg_rendereles, ttf_betuk_adat, BetuAdat, SzovegRajzolasParam};
use slint::{Color, ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, Once, OnceLock};

#[cfg(test)]
const OPEN_SANS_REGULAR: &[u8] = include_bytes!("../ui/fonts/OpenSans-Regular.ttf");
#[cfg(test)]
const LIBERATION_REGULAR: &[u8] = include_bytes!("../ui/fonts/LiberationSans-Regular.ttf");

#[derive(Clone)]
enum BetuForras {
    Beagyazott(&'static [u8]),
    Fajl(PathBuf),
}

#[derive(Clone)]
struct BetuVarians {
    forras: BetuForras,
    subfont: u32,
    van_felkover: bool,
    van_dolt: bool,
    suly: u16,
    szelesseg: u16,
}

impl BetuVarians {
    /// Mennyire messze van a normál szélességtől és a kért súlytól.
    fn tavolsag(&self) -> (u16, u16) {
        let cel_suly = if self.van_felkover { 700 } else { 400 };
        (self.szelesseg.abs_diff(5), self.suly.abs_diff(cel_suly))
    }
}

#[derive(Clone)]
struct BetuCsalad {
    nev: String,
    normal: Option<BetuVarians>,
    felkover: Option<BetuVarians>,
    dolt: Option<BetuVarians>,
    felkover_dolt: Option<BetuVarians>,
    /// Csak régi családnéven ismert: feloldható, de a listában nem szerepel.
    rejtett: bool,
}

impl BetuCsalad {
    fn uj(nev: String) -> Self {
        Self {
            nev,
            normal: None,
            felkover: None,
            dolt: None,
            felkover_dolt: None,
            rejtett: false,
        }
    }

    fn hozzaad(&mut self, varians: BetuVarians) {
        let cel = match (varians.van_felkover, varians.van_dolt) {
            (false, false) => &mut self.normal,
            (true, false) => &mut self.felkover,
            (false, true) => &mut self.dolt,
            (true, true) => &mut self.felkover_dolt,
        };
        // Egyező távolságnál az elsőként látott marad.
        if cel
            .as_ref()
            .is_none_or(|regi| varians.tavolsag() < regi.tavolsag())
        {
            *cel = Some(varians);
        }
    }

    fn valaszt(&self, felkover: bool, dolt: bool) -> Option<&BetuVarians> {
        match (felkover, dolt) {
            (true, true) => self
                .felkover_dolt
                .as_ref()
                .or(self.felkover.as_ref())
                .or(self.dolt.as_ref())
                .or(self.normal.as_ref()),
            (true, false) => self
                .felkover
                .as_ref()
                .or(self.normal.as_ref())
                .or(self.felkover_dolt.as_ref())
                .or(self.dolt.as_ref()),
            (false, true) => self
                .dolt
                .as_ref()
                .or(self.normal.as_ref())
                .or(self.felkover_dolt.as_ref())
                .or(self.felkover.as_ref()),
            (false, false) => self
                .normal
                .as_ref()
                .or(self.felkover.as_ref())
                .or(self.dolt.as_ref())
                .or(self.felkover_dolt.as_ref()),
        }
    }
}

struct BetuTar {
    kereses_elinditva: bool,
    katalogus_kesz: bool,
    csaladok: Vec<BetuCsalad>,
    fajl_tar: HashMap<PathBuf, Arc<Vec<u8>>>,
    toltes_alatt: HashSet<PathBuf>,
    uj_eredmeny: bool,
}

impl BetuTar {
    fn alap() -> Self {
        let mut tar = BTreeMap::<String, BetuCsalad>::new();
        beagyazottak_regisztralasa(&mut tar);
        Self {
            kereses_elinditva: false,
            katalogus_kesz: false,
            csaladok: rendezett_csaladok(tar),
            fajl_tar: HashMap::new(),
            toltes_alatt: HashSet::new(),
            uj_eredmeny: false,
        }
    }
}

static TAR: OnceLock<Mutex<BetuTar>> = OnceLock::new();
/// A rendszerbetűk bejárása; aki a listát várja, az itt várja meg.
static BEJARAS: Once = Once::new();

fn tar() -> &'static Mutex<BetuTar> {
    TAR.get_or_init(|| Mutex::new(BetuTar::alap()))
}

fn beagyazottak_regisztralasa(gyujto: &mut BTreeMap<String, BetuCsalad>) {
    let stilusok = [(false, false), (true, false), (false, true), (true, true)];
    for (nev, db) in [("Arial", 4), ("Liberation Sans", 4), ("Open Sans", 2)] {
        let csalad = gyujto
            .entry(nev.to_lowercase())
            .or_insert_with(|| BetuCsalad::uj(nev.to_owned()));
        csalad.rejtett = false;
        for &(felkover, dolt) in stilusok.iter().take(db) {
            csalad.hozzaad(BetuVarians {
                forras: BetuForras::Beagyazott(beepitett_bajtok(nev, felkover, dolt)),
                subfont: 0,
                van_felkover: felkover,
                van_dolt: dolt,
                suly: if felkover { 700 } else { 400 },
                szelesseg: 5,
            });
        }
    }
}

fn rendezett_csaladok(gyujto: BTreeMap<String, BetuCsalad>) -> Vec<BetuCsalad> {
    let mut lista: Vec<BetuCsalad> = gyujto.into_values().collect();
    lista.sort_by(|a, b| {
        a.nev
            .to_lowercase()
            .cmp(&b.nev.to_lowercase())
            .then_with(|| a.nev.cmp(&b.nev))
    });
    lista
}

fn betu_mappak() -> Vec<PathBuf> {
    let mut mappak = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Some(win) = std::env::var_os("WINDIR") {
            mappak.push(PathBuf::from(win).join("Fonts"));
        } else {
            mappak.push(PathBuf::from(r"C:\Windows\Fonts"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            mappak.push(PathBuf::from(local).join("Microsoft/Windows/Fonts"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        mappak.push(PathBuf::from("/System/Library/Fonts"));
        mappak.push(PathBuf::from("/Library/Fonts"));
        if let Some(home) = std::env::var_os("HOME") {
            mappak.push(PathBuf::from(home).join("Library/Fonts"));
        }
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        mappak.push(PathBuf::from("/usr/share/fonts"));
        mappak.push(PathBuf::from("/usr/local/share/fonts"));
        if let Some(home) = std::env::var_os("HOME") {
            let h = PathBuf::from(home);
            mappak.push(h.join(".fonts"));
            mappak.push(h.join(".local/share/fonts"));
        }
    }
    mappak
}

fn fajlok_gyujtese(mappa: &Path, melyseg: u8, gyujto: &mut Vec<PathBuf>) {
    if melyseg > 6 {
        return;
    }
    let Ok(bejaras) = std::fs::read_dir(mappa) else {
        return;
    };
    for elem in bejaras.flatten() {
        let ut = elem.path();
        let Ok(meta) = std::fs::metadata(&ut) else {
            continue;
        };
        if meta.is_dir() {
            fajlok_gyujtese(&ut, melyseg + 1, gyujto);
        } else if meta.is_file() {
            let ttf_e = ut.extension().and_then(|k| k.to_str()).is_some_and(|k| {
                ["ttf", "ttc", "otf"]
                    .iter()
                    .any(|kiterjesztes| k.eq_ignore_ascii_case(kiterjesztes))
            });
            if ttf_e {
                gyujto.push(ut);
            }
        }
    }
}

fn hatter_katalogus_epites() {
    let mut fajlok = Vec::new();
    for mappa in betu_mappak() {
        if mappa.is_dir() {
            // Rendezve: a könyvtárbejárás sorrendje nem dönthet a változatról.
            let mut mappa_fajljai = Vec::new();
            fajlok_gyujtese(&mappa, 0, &mut mappa_fajljai);
            mappa_fajljai.sort();
            fajlok.extend(mappa_fajljai);
        }
    }
    let mut gyujto = BTreeMap::<String, BetuCsalad>::new();
    // A képpróbák mércéje a beágyazott betűkkel készült: a próbában ezek az elsők, különben
    // Windowson a menet közben betöltődő valódi Arial leváltaná őket.
    if cfg!(test) {
        beagyazottak_regisztralasa(&mut gyujto);
    }
    for ut in fajlok {
        let Ok(bajtok) = std::fs::read(&ut) else {
            continue;
        };
        for adat in ttf_betuk_adat(&bajtok) {
            adat_regisztralasa(&mut gyujto, &ut, adat);
        }
    }
    // A beágyazott Open Sans és Liberation Sans maradnak tartaléknak is.
    beagyazottak_regisztralasa(&mut gyujto);
    let rendezett = rendezett_csaladok(gyujto);
    if let Ok(mut zart) = tar().lock() {
        zart.csaladok = rendezett;
        zart.katalogus_kesz = true;
        zart.uj_eredmeny = true;
    }
}

fn adat_regisztralasa(gyujto: &mut BTreeMap<String, BetuCsalad>, ut: &Path, adat: BetuAdat) {
    let kulcs = adat.csalad.to_lowercase();
    let alnev = adat.alnev;
    let csalad = gyujto.entry(kulcs).or_insert_with(|| BetuCsalad {
        rejtett: alnev,
        ..BetuCsalad::uj(adat.csalad)
    });
    csalad.rejtett &= alnev;
    csalad.hozzaad(BetuVarians {
        forras: BetuForras::Fajl(ut.to_path_buf()),
        subfont: adat.subfont,
        van_felkover: adat.felkover,
        van_dolt: adat.dolt,
        suly: adat.suly,
        szelesseg: adat.szelesseg,
    });
}

/// Elindítja a rendszer-betűtípusok egyszeri háttérbejárását.
pub(crate) fn elokeszit() {
    let indits = match tar().lock() {
        Ok(mut zart) => {
            if zart.kereses_elinditva {
                false
            } else {
                zart.kereses_elinditva = true;
                true
            }
        }
        Err(_) => false,
    };
    if indits {
        std::thread::spawn(|| BEJARAS.call_once(hatter_katalogus_epites));
    }
}

/// Próbacsalád a megadott fájlból (#815): a háttérbejárás után kerül a listába, hogy a bejárás
/// ne írja felül.
#[cfg(test)]
pub(crate) fn proba_csalad(nev: &str, ut: PathBuf) -> Result<(), String> {
    elokeszit();
    for _ in 0..6000 {
        let mut zart = tar()
            .lock()
            .map_err(|_| "a betűtár zárja sérült".to_owned())?;
        if zart.katalogus_kesz {
            let mut csalad = BetuCsalad::uj(nev.to_owned());
            // a listában nem látszik, hogy a párhuzamos próbák rendezett listáját ne rontsa el
            csalad.rejtett = true;
            csalad.hozzaad(BetuVarians {
                forras: BetuForras::Fajl(ut),
                subfont: 0,
                van_felkover: false,
                van_dolt: false,
                suly: 400,
                szelesseg: 5,
            });
            zart.csaladok.push(csalad);
            return Ok(());
        }
        drop(zart);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    Err("a betűlista nem készült el".to_owned())
}

/// A jelenleg ismert rendezett betűcsalád-lista (nem érint lemezt).
pub(crate) fn csalad_nevek() -> Vec<String> {
    elokeszit();
    tar().lock().map_or_else(
        |_| {
            VALASZTHATO_BETUTIPUSOK
                .iter()
                .map(|s| (*s).to_owned())
                .collect()
        },
        |zart| {
            zart.csaladok
                .iter()
                .filter(|c| !c.rejtett)
                .map(|c| c.nev.clone())
                .collect()
        },
    )
}

/// Igaz, ha a háttérből új betűlista vagy betöltött betűfájl érkezett.
pub(crate) fn uj_eredmeny_erkezett() -> bool {
    tar().lock().is_ok_and(|mut zart| {
        let volt = zart.uj_eredmeny;
        zart.uj_eredmeny = false;
        volt
    })
}

/// A választott változat és a fájlja, ha már be van olvasva; `None`, ha nincs ilyen család.
fn valtozat(nev: &str, felkover: bool, dolt: bool) -> Option<(BetuVarians, Option<Arc<Vec<u8>>>)> {
    let keresett = nev.trim().to_lowercase();
    let zart = tar().lock().ok()?;
    let csalad = zart
        .csaladok
        .iter()
        .find(|c| c.nev.to_lowercase() == keresett)?;
    let varians = csalad.valaszt(felkover, dolt)?.clone();
    let tarolt = match &varians.forras {
        BetuForras::Fajl(ut) => zart.fajl_tar.get(ut).cloned(),
        BetuForras::Beagyazott(_) => None,
    };
    Some((varians, tarolt))
}

fn valasztott(
    varians: &BetuVarians,
    bajtok: BetuBajtok,
    felkover: bool,
    dolt: bool,
) -> ValasztottBetu {
    ValasztottBetu {
        bajtok,
        subfont: varians.subfont,
        szintetikus_felkover: felkover && !varians.van_felkover,
        szintetikus_dolt: dolt && !varians.van_dolt,
    }
}

/// A betűfájl beolvasása háttérszálon; egy fájlt egyszerre egy szál olvas.
fn hatterben_beolvas(ut: PathBuf) {
    let uj = tar()
        .lock()
        .is_ok_and(|mut zart| zart.toltes_alatt.insert(ut.clone()));
    if !uj {
        return;
    }
    std::thread::spawn(move || {
        let olvasott = std::fs::read(&ut).ok().map(Arc::new);
        if let Ok(mut zart) = tar().lock() {
            zart.toltes_alatt.remove(&ut);
            if let Some(bajtok) = olvasott {
                zart.fajl_tar.insert(ut, bajtok);
                zart.uj_eredmeny = true;
            }
        }
    });
}

/// A kért család a memóriából; `None`, ha nincs ilyen, vagy a fájlja még nincs beolvasva (ekkor
/// háttérben kéri). Lemezhez nem nyúl, a felület szálán is hívható.
fn keres_betu(nev: &str, felkover: bool, dolt: bool) -> Option<ValasztottBetu> {
    elokeszit();
    let (varians, tarolt) = valtozat(nev, felkover, dolt)?;
    let bajtok = match (&varians.forras, tarolt) {
        (BetuForras::Beagyazott(b), _) => BetuBajtok::Statikus(b),
        (BetuForras::Fajl(_), Some(tarolt)) => BetuBajtok::Tarolt(tarolt),
        (BetuForras::Fajl(ut), None) => {
            hatterben_beolvas(ut.clone());
            return None;
        }
    };
    Some(valasztott(&varians, bajtok, felkover, dolt))
}

/// A kért betűcsalád és stílus adata; ha nincs a memóriában, a beépített.
pub(crate) fn felold_betu(nev: &str, felkover: bool, dolt: bool) -> ValasztottBetu {
    keres_betu(nev, felkover, dolt).unwrap_or_else(|| beepitett_betu(nev.trim(), felkover, dolt))
}

/// A mentett felirat betűje a felület szálán (#815): ugyanaz, mint a piszkozaté.
pub(crate) fn mentett_betu(blokk: &SzovegBlokk) -> Option<ValasztottBetu> {
    keres_betu(&blokk.betutipus, blokk.felkover(), blokk.dolt())
}

/// Ugyanaz háttérmunkán (bélyegkép, export, diavetítés): megvárja a betűlistát, és a fájlt
/// beolvassa, hogy a mentett képre ne a tartalék kerüljön.
pub(crate) fn mentett_betu_betoltve(blokk: &SzovegBlokk) -> Option<ValasztottBetu> {
    elokeszit();
    BEJARAS.call_once(hatter_katalogus_epites);
    let (felkover, dolt) = (blokk.felkover(), blokk.dolt());
    let (varians, tarolt) = valtozat(&blokk.betutipus, felkover, dolt)?;
    let bajtok = match (&varians.forras, tarolt) {
        (BetuForras::Beagyazott(b), _) => BetuBajtok::Statikus(b),
        (BetuForras::Fajl(_), Some(tarolt)) => BetuBajtok::Tarolt(tarolt),
        (BetuForras::Fajl(ut), None) => {
            let olvasott = Arc::new(std::fs::read(ut).ok()?);
            tar()
                .lock()
                .ok()?
                .fajl_tar
                .insert(ut.clone(), Arc::clone(&olvasott));
            BetuBajtok::Tarolt(olvasott)
        }
    };
    Some(valasztott(&varians, bajtok, felkover, dolt))
}

fn rgb_szinbol(c: Color) -> u32 {
    (u32::from(c.red()) << 16) | (u32::from(c.green()) << 8) | u32::from(c.blue())
}

pub(crate) fn betutipusok_szinkron(app: &AppWindow) {
    let nevek: Vec<SharedString> = csalad_nevek().into_iter().map(SharedString::from).collect();
    app.global::<SzovegAllapot>()
        .set_betutipusok(Rc::new(VecModel::from(nevek)).into());
}

/// A háttérben felderített vagy betöltött betűtípusok átvétele az ütemből.
pub(crate) fn utem(app: &AppWindow) {
    if uj_eredmeny_erkezett() {
        betutipusok_szinkron(app);
        let globalis = app.global::<SzovegAllapot>();
        globalis.set_betu_verzio(globalis.get_betu_verzio() + 1);
        // a néző beégetett feliratai is a megérkezett betűvel (#815)
        crate::nezo_felirat::betu_erkezett(app);
    }
}

/// A Slint szövegrajzoló hívásának bekötése és a betűkeresés indítása.
pub(crate) fn bekot_rajzolo(app: &AppWindow) {
    elokeszit();
    betutipusok_szinkron(app);
    app.global::<SzovegAllapot>().on_szoveg_render(
        |tartalom,
         betutipus,
         betu_px,
         felkover,
         dolt,
         alahuzott,
         igazitas,
         kitolto,
         korvonal,
         korvonal_vastagsag,
         csak_korvonal,
         atlatszosag,
         forgatas,
         _betu_verzio,
         kurzor,
         horgony| {
            let valasztott = felold_betu(betutipus.as_str(), felkover, dolt);
            let param = SzovegRajzolasParam {
                tartalom: tartalom.as_str(),
                betu_bajtok: valasztott.bajtok.as_slice(),
                subfont: valasztott.subfont,
                betu_px: f64::from(betu_px),
                szintetikus_felkover: valasztott.szintetikus_felkover,
                szintetikus_dolt: valasztott.szintetikus_dolt,
                alahuzott,
                igazitas: igazitas.max(0) as u32,
                kitolto_rgb: rgb_szinbol(kitolto),
                korvonal_rgb: rgb_szinbol(korvonal),
                korvonal_vastagsag: f64::from(korvonal_vastagsag),
                csak_korvonal,
                atlatszosag: f64::from(atlatszosag),
                forgatas: f64::from(forgatas),
                kurzor: usize::try_from(kurzor).ok(),
                kijeloles: usize::try_from(horgony)
                    .ok()
                    .zip(usize::try_from(kurzor).ok())
                    .filter(|(a, b)| a != b)
                    .map(|(a, b)| (a.min(b), a.max(b))),
            };
            let eredmeny = szoveg_rendereles(&param);
            let kep = eredmeny
                .kep
                .map_or_else(Image::default, |rgba| slint_kep(&rgba));
            SzovegRenderEredmeny {
                kep,
                eltolas_x: eredmeny.eltolas_x as f32,
                eltolas_y: eredmeny.eltolas_y as f32,
                doboz_szel: eredmeny.doboz_szel as f32,
                doboz_mag: eredmeny.doboz_mag as f32,
                forgatott_szel: eredmeny.forgatott_szel as f32,
                forgatott_mag: eredmeny.forgatott_mag as f32,
            }
        },
    );
    app.global::<SzovegAllapot>()
        .on_keret_render(|szel, mag, forgatas| {
            slint_kep(&szoveg_keret(
                f64::from(szel.round()),
                f64::from(mag.round()),
                f64::from(forgatas),
                false,
            ))
        });
    app.global::<SzovegAllapot>()
        .on_kijeloles_render(|szel, mag, forgatas| {
            slint_kep(&szoveg_kijeloles(
                f64::from(szel),
                f64::from(mag),
                f64::from(forgatas),
            ))
        });
    app.global::<SzovegAllapot>()
        .on_fogantyu_kep(|forgatas| slint_kep(&szoveg_fogantyu(f64::from(forgatas))));
}

fn slint_kep(rgba: &RgbaImage) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
    ))
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn tdd751_a_regi_csaladnev_rejtve_marad_a_valodi_mellett() {
        let adat = |csalad: &str, alnev| BetuAdat {
            csalad: csalad.to_owned(),
            felkover: false,
            dolt: false,
            subfont: 0,
            suly: 300,
            szelesseg: 5,
            alnev,
        };
        let mut gyujto = BTreeMap::new();
        for (nev, alnev) in [("Proba", false), ("Proba Light", true), ("Proba", true)] {
            adat_regisztralasa(&mut gyujto, Path::new("a.ttf"), adat(nev, alnev));
        }
        let rejtettek: Vec<(&str, bool)> = gyujto
            .values()
            .map(|c| (c.nev.as_str(), c.rejtett))
            .collect();
        assert_eq!(rejtettek, vec![("Proba", false), ("Proba Light", true)]);
    }

    #[test]
    fn tdd751_az_otf_betufajl_a_rendszerkatalogusba_kerul() -> Result<(), String> {
        let mappa = std::env::current_dir()
            .map_err(|h| h.to_string())?
            .join("../../.tmp")
            .join(format!("751-otf-{}", std::process::id()));
        std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
        let fajl = mappa.join("Proba.otf");
        std::fs::write(&fajl, LIBERATION_REGULAR).map_err(|h| h.to_string())?;
        let mut talalt = Vec::new();
        fajlok_gyujtese(&mappa, 0, &mut talalt);
        std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())?;
        assert_eq!(
            talalt,
            [fajl],
            "az OTF kiterjesztésű betűt beolvassa a katalógus"
        );
        Ok(())
    }

    #[test]
    fn tdd751_a_lemezen_levo_betu_hatterben_betoltodik() -> Result<(), String> {
        let varj = |feltetel: &dyn Fn() -> bool| {
            for _ in 0..3000 {
                if feltetel() {
                    return Ok(());
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err("időtúllépés a betű betöltésében".to_owned())
        };
        let mappa = std::env::current_dir()
            .map_err(|h| h.to_string())?
            .join("../../.tmp")
            .join(format!("751-lemez-{}", std::process::id()));
        std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
        let fajl = mappa.join("Lemez.ttf");
        std::fs::write(&fajl, OPEN_SANS_REGULAR).map_err(|h| h.to_string())?;
        elokeszit();
        // a háttérbejárás a végén lecseréli a listát: előbb azt várjuk meg
        varj(&|| tar().lock().is_ok_and(|zart| zart.katalogus_kesz))?;
        let nev = "Lemez Proba 751";
        let mut csalad = BetuCsalad::uj(nev.to_owned());
        // a betűtár közös: a látható próbacsalád a párhuzamos próbák listáját rontaná el
        csalad.rejtett = true;
        csalad.hozzaad(BetuVarians {
            forras: BetuForras::Fajl(fajl),
            subfont: 0,
            van_felkover: false,
            van_dolt: false,
            suly: 400,
            szelesseg: 5,
        });
        tar()
            .lock()
            .map_err(|_| "a betűtár zárja sérült".to_owned())?
            .csaladok
            .push(csalad);
        // az első kérés még a tartalékkal felel, és háttérben olvas
        let elso = felold_betu(nev, false, false);
        assert!(elso.bajtok.as_slice() == LIBERATION_REGULAR, "tartalék");
        varj(&|| felold_betu(nev, false, false).bajtok.as_slice() == OPEN_SANS_REGULAR)?;
        std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
    }

    fn varians(suly: u16, szelesseg: u16, felkover: bool, subfont: u32) -> BetuVarians {
        BetuVarians {
            forras: BetuForras::Beagyazott(LIBERATION_REGULAR),
            subfont,
            van_felkover: felkover,
            van_dolt: false,
            suly,
            szelesseg,
        }
    }

    #[test]
    fn tdd751_a_betulista_tiszta_abecerendben_all() {
        let nevek = [
            "Zilla",
            "Arial",
            "abel",
            "Liberation Sans",
            "DejaVu Sans",
            "Abyssinica SIL",
        ];
        let gyujto = nevek
            .iter()
            .map(|nev| (nev.to_lowercase(), BetuCsalad::uj((*nev).to_owned())))
            .collect();
        let sorrend: Vec<String> = rendezett_csaladok(gyujto)
            .into_iter()
            .map(|c| c.nev)
            .collect();
        assert_eq!(
            sorrend,
            [
                "abel",
                "Abyssinica SIL",
                "Arial",
                "DejaVu Sans",
                "Liberation Sans",
                "Zilla"
            ]
        );
    }

    #[test]
    fn tdd751_a_valtozat_sulyosztaly_es_szelesseg_szerint_valasztott() {
        let mut csalad = BetuCsalad::uj("Proba".to_owned());
        for (suly, szelesseg, felkover, subfont) in [
            (300, 5, false, 1),
            (500, 5, false, 2),
            (400, 3, false, 3),
            (400, 5, false, 4),
            (400, 5, false, 5),
            (900, 5, true, 6),
            (700, 5, true, 7),
            (800, 5, true, 8),
        ] {
            csalad.hozzaad(varians(suly, szelesseg, felkover, subfont));
        }
        assert_eq!(csalad.normal.map(|v| v.subfont), Some(4));
        assert_eq!(csalad.felkover.map(|v| v.subfont), Some(7));
    }

    #[test]
    fn tdd751_a_valodi_rendszerbetuk_listaja_rendezett() -> Result<(), String> {
        elokeszit();
        for _ in 0..3000 {
            if tar().lock().is_ok_and(|zart| zart.katalogus_kesz) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if !tar().lock().is_ok_and(|zart| zart.katalogus_kesz) {
            return Err("időtúllépés a rendszerbetűk bejárásában".to_owned());
        }
        let nevek = csalad_nevek();
        assert!(nevek.len() >= 4, "kevés család: {}", nevek.len());
        if Path::new("/usr/share/fonts").is_dir() {
            assert!(
                nevek.len() > 4,
                "rendszerbetűk is kellenek a listába: {nevek:?}"
            );
        }
        for par in nevek.windows(2) {
            let (a, b) = (&par[0], &par[1]);
            let ord = a
                .to_lowercase()
                .cmp(&b.to_lowercase())
                .then_with(|| a.cmp(b));
            assert!(
                ord == std::cmp::Ordering::Less,
                "nem szigorúan rendezett pár: {a:?}, {b:?}"
            );
        }
        Ok(())
    }
}
