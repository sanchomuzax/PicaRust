//! A fájl-vágólap menükéréseinek felületkezelőbe irányítása.

use std::cell::RefCell;
use std::io::{Cursor, Error};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::Sender;

use pr_thumbs::belyegkep::Pixelek;
use slint::{ComponentHandle, Model, ModelRc, ModelTracker, SharedString, VecModel};

use crate::belyeg_szerkesztes::forgat_es_tukroz;
use crate::racsmodell::Allapot;
use crate::{AppWindow, AthelyezesAllapot};

use super::{super::effektus_vagolap_felulet as effektus, super::Kezelo, FeluletiEsemeny};

/// A képek útja a rács mostani állapotából, kérésre: kijelöléskor nem készül másolat a teljes
/// képtárról, és átrendezés után sem mutat régi képre.
pub(super) struct FotoUtak(pub(super) Rc<RefCell<Allapot>>);

impl Model for FotoUtak {
    type Data = SharedString;

    fn row_count(&self) -> usize {
        self.0.try_borrow().map_or(0, |a| a.fotok.len())
    }

    fn row_data(&self, id: usize) -> Option<SharedString> {
        let allapot = self.0.try_borrow().ok()?;
        let foto = allapot.fotok.get(id)?;
        Some(foto.ut.to_string_lossy().into_owned().into())
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &()
    }
}

impl Kezelo {
    /// A kép helyi menüje innen tudja a kijelölés első képét és darabszámát.
    pub(crate) fn kijeloles_kozzetetele(&self, app: &AppWindow) {
        let kijelolt = self.kijeloles.kijelolt();
        kijelolt_utak_beallit(app, &self.allapot.borrow(), kijelolt, &self.felulet_ki);
        let kijelolt_db = i32::try_from(kijelolt.len()).unwrap_or(i32::MAX);
        app.set_kijelolt_db(kijelolt_db);
        let elso = kijelolt.iter().min().and_then(|&id| i32::try_from(id).ok());
        let helyi = app.global::<crate::HelyiMenuAllapot>();
        helyi.set_kijelolt_db(kijelolt_db);
        helyi.set_elso_kijelolt(elso.unwrap_or(-1));
        app.set_fokuszalt_kep(
            self.kijeloles
                .kurzor()
                .and_then(|id| i32::try_from(id).ok())
                .unwrap_or(-1),
        );
        app.set_van_foto_kijeloles(crate::mentes_masolat::van_foto_kijeloles(
            &self.allapot.borrow(),
        ));
        // a fókuszkép beállítása után: a tálca csillaggombja abból olvas
        crate::keptalca::felulet::racs_kijeloles(app, &self.allapot, kijelolt.iter().copied());
        self.allapotsor(app);
    }
}

pub(super) fn kijelolt_utak_beallit(
    app: &AppWindow,
    allapot: &Allapot,
    kijelolt: &[usize],
    felulet_ki: &Sender<FeluletiEsemeny>,
) {
    let mut idk = kijelolt.to_vec();
    idk.sort_unstable();
    let kijelolt_utak: Vec<SharedString> = idk
        .iter()
        .filter_map(|&id| allapot.fotok.get(id))
        .map(|foto| foto.ut.to_string_lossy().into_owned().into())
        .collect();
    let felulet = app.global::<AthelyezesAllapot>();
    felulet.set_kijelolt_utak(ModelRc::new(VecModel::from(kijelolt_utak)));
    // a PicasaPy a kijelölés első elemét nézi: ha az videó, nincs másolható réteg
    let szoveg_ut = felulet
        .get_kijelolt_utak()
        .row_data(0)
        .map(|ut| PathBuf::from(ut.as_str()))
        .filter(|ut| !video_e(ut));
    // húzott kijelölésnél az első kép ritkán változik: csak akkor kell újra olvasni
    let valtozatlan = szoveg_ut
        .as_ref()
        .is_some_and(|ut| ut.to_string_lossy() == felulet.get_kijelolt_szoveg_ut().as_str());
    if valtozatlan {
        return;
    }
    jelzot_beallit(app, szoveg_ut.as_deref(), false);
    if let Some(ut) = szoveg_ut {
        szovegreteg_elerheto(&ut, felulet_ki.clone());
    }
}

pub(super) fn menu_olvasas_inditasa(kezelo: &mut Kezelo, app: &AppWindow) {
    let cel = crate::lemezen_megkeres_felulet::megnyitott_mappa(app);
    let sajat = app
        .global::<AthelyezesAllapot>()
        .get_fajl_vagolap_utak()
        .iter()
        .map(|ut| PathBuf::from(ut.as_str()))
        .collect();
    kezelo
        .athelyezes
        .rendszer_vagolap
        .menu_olvasast_indit(cel, sajat);
}

pub(in crate::felulet) fn fajlmuvelet_keres(kezelo: &mut Kezelo, app: &AppWindow, kod: i32) {
    match kod {
        0 => {
            let album = app.get_aktiv_album();
            if !album.is_empty() && !album.starts_with(']') {
                kezelo
                    .athelyezes
                    .vagolap_beillesztes_albumba(app, album.to_string());
            } else {
                let cel = crate::lemezen_megkeres_felulet::megnyitott_mappa(app);
                let kozonseges_mappacel = album.is_empty()
                    && !kezelo.kereses.borrow().szuro_aktiv()
                    && !kezelo.allapot.borrow().szurt();
                kezelo
                    .athelyezes
                    .vagolap_beillesztes(app, cel, kozonseges_mappacel);
            }
        }
        1 => szovegreteg_masolasa(kezelo, app),
        2 => szovegreteg_beillesztese(kezelo, app),
        3 => {
            let szoveg = app
                .global::<AthelyezesAllapot>()
                .get_utvonal_vagolap_szoveg()
                .to_string();
            kezelo
                .athelyezes
                .rendszer_vagolap
                .irj("a teljes útvonal", move |vagolap| {
                    vagolap.szoveg_ir(&szoveg)
                });
        }
        4 => nezo_masolasa(kezelo, app),
        5 => {
            let felulet = app.global::<AthelyezesAllapot>();
            let utak = felulet
                .get_fajl_vagolap_utak()
                .iter()
                .map(|ut| PathBuf::from(ut.as_str()))
                .collect();
            kezelo
                .athelyezes
                .rendszer_vagolap
                .fajlok_vagolapra(utak, felulet.get_fajl_vagolap_vagas());
        }
        _ => {}
    }
}

/// Nézőbeli Másolás (PicasaPy `copyActionToClipboard`): a megjelenített kép kerül a rendszer
/// vágólapjára; videónál és sikertelen képírásnál a fájl. Rendszer-vágólap nélkül a program
/// saját listája marad.
fn nezo_masolasa(kezelo: &mut Kezelo, app: &AppWindow) {
    let vagolap = &mut kezelo.athelyezes.rendszer_vagolap;
    if vagolap.program.is_none() {
        return;
    }
    let utak = celutak(app);
    let video = utak.first().is_some_and(|ut| video_e(ut));
    if video || crate::nezo_felirat::nagy_kep_elmaradt_e() {
        vagolap.fajlok_vagolapra(utak, false);
        return;
    }
    if crate::nezo_felirat::elonezet_e() {
        crate::nezo_felirat::masolast_var();
        return;
    }
    let pixelek = app
        .get_nezo_kep()
        .to_rgb8()
        .map(|kep| (kep.width(), kep.height(), kep.as_bytes().to_vec()));
    let forgatas = app.get_nezo_forgatas();
    let felirat = crate::nezo_felirat::masolasi_felirat();
    // a program listájában a fájl marad: csak akkor számít, ha a rendszer vágólapja nem olvasható
    vagolap.kepet_vagolapra(utak.clone(), move |vagolap| {
        let kep = pixelek.and_then(|(szel, mag, rgb)| {
            let pixelek =
                slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(&rgb, szel, mag);
            latott_kep(&pixelek, forgatas, &felirat)
        });
        let png = kep.and_then(|kep| kep_png(kep).ok());
        if let Some(png) = png {
            vagolap.kep_ir(&png)
        } else {
            crate::naplo("a kép vágólapra másolása nem sikerült, a fájl megy");
            vagolap.fajlok_ir(&utak, false)
        }
    });
}

fn video_e(ut: &Path) -> bool {
    pr_scan::fajltipusok::media_fajta(ut) == Some(pr_scan::fajltipusok::Fajta::Video)
}

pub(super) fn szoveg_vagolap_olvasva(
    app: &AppWindow,
    ut: &Path,
    szoveg: Option<String>,
    masolas: bool,
) {
    let felulet = app.global::<AthelyezesAllapot>();
    if elso_kep(app).as_deref() != Some(ut) {
        return;
    }
    jelzot_beallit(app, Some(ut), szoveg.is_some());
    if masolas {
        if let Some(szoveg) = szoveg {
            felulet.set_szoveg_vagolap(szoveg.into());
            felulet.set_szoveg_vagolap_van(true);
        }
    }
}

/// A menü szövegtételeinek jelzője a megnevezett képé; a nyitott menü azonnal követi.
fn jelzot_beallit(app: &AppWindow, ut: Option<&Path>, van: bool) {
    let felulet = app.global::<AthelyezesAllapot>();
    let ut = ut.map(|ut| ut.to_string_lossy().into_owned());
    felulet.set_kijelolt_szoveg_ut(ut.unwrap_or_default().into());
    if felulet.get_kijelolt_szoveg_van() != van {
        felulet.set_kijelolt_szoveg_van(van);
        if app.global::<crate::MenuAllapot>().get_nyitott() >= 0 {
            crate::menusor_felulet::frissits(app);
        }
    }
}

/// A menü nyitásakor és beillesztés után (#988): a jelző a mostani célképé, akkor is, ha a
/// réteg azóta keletkezett vagy tűnt el, vagy a néző lapozott.
pub(super) fn szovegjelzo_frissitese(app: &AppWindow, felulet_ki: &Sender<FeluletiEsemeny>) {
    let ut = elso_kep(app);
    let elozo = app.global::<AthelyezesAllapot>().get_kijelolt_szoveg_ut();
    if !ut
        .as_ref()
        .is_some_and(|ut| ut.to_string_lossy() == elozo.as_str())
    {
        jelzot_beallit(app, None, false);
    }
    if let Some(ut) = ut {
        szovegreteg_elerheto(&ut, felulet_ki.clone());
    }
}

/// A beillesztés vége: a képről átvett réteg lesz a szövegvágólap, hiba a hibasávon.
/// A kiírt képek sora és a nézett kép azonnal frissül, részleges hibánál is.
pub(super) fn szoveg_vagolap_irva(
    kezelo: &Kezelo,
    app: &AppWindow,
    irt: &[PathBuf],
    eredmeny: Result<Option<String>, String>,
) {
    if !irt.is_empty() {
        effektus::sorok_frissitese(&kezelo.allapot, &kezelo.felulet_ki, irt);
    }
    match eredmeny {
        Ok(Some(szoveg)) => {
            let felulet = app.global::<AthelyezesAllapot>();
            felulet.set_szoveg_vagolap(szoveg.into());
            felulet.set_szoveg_vagolap_van(true);
            felulet.set_kijelolt_szoveg_van(true);
        }
        Ok(None) => {}
        Err(hiba) => app
            .global::<crate::HibasavAllapot>()
            .set_szoveg(format!("A szövegréteget nem sikerült beilleszteni: {hiba}").into()),
    }
}

fn szovegreteg_elerheto(ut: &Path, kuldo: Sender<FeluletiEsemeny>) {
    let ut = ut.to_path_buf();
    std::thread::spawn(move || {
        let szoveg = fajlnev(&ut).and_then(|nev| {
            pr_ini::iras::szovegreteg_olvas(&ut.with_file_name(".picasa.ini"), nev)
                .ok()
                .flatten()
        });
        let _ = kuldo.send(FeluletiEsemeny::SzovegVagolapOlvasva(ut, szoveg, false));
    });
}

fn celutak(app: &AppWindow) -> Vec<PathBuf> {
    let felulet = app.global::<AthelyezesAllapot>();
    if app.get_nezo_nyitva() {
        let filmszalag = app.get_nezo_filmszalag();
        return (0..filmszalag.row_count())
            .filter_map(|index| filmszalag.row_data(index))
            .find(|cella| cella.aktualis)
            .map(|cella| cella.ut)
            .filter(|ut| !ut.is_empty())
            .map(|ut| vec![PathBuf::from(ut.as_str())])
            .unwrap_or_default();
    }
    let utak = felulet.get_kijelolt_utak();
    (0..utak.row_count())
        .filter_map(|index| utak.row_data(index))
        .map(|ut| PathBuf::from(ut.as_str()))
        .collect()
}

/// A célutak első eleme, ha kép: videón nincs szövegréteg.
fn elso_kep(app: &AppWindow) -> Option<PathBuf> {
    celutak(app).into_iter().next().filter(|ut| !video_e(ut))
}

fn szovegreteg_masolasa(kezelo: &Kezelo, app: &AppWindow) {
    let Some(ut) = elso_kep(app) else {
        return;
    };
    szovegreteg_olvasasa(ut, kezelo.felulet_ki.clone());
}

fn szovegreteg_olvasasa(ut: PathBuf, kuldo: Sender<FeluletiEsemeny>) {
    std::thread::spawn(move || {
        let szoveg = fajlnev(&ut).and_then(|nev| {
            pr_ini::iras::szovegreteg_olvas(&ut.with_file_name(".picasa.ini"), nev)
                .ok()
                .flatten()
        });
        let _ = kuldo.send(FeluletiEsemeny::SzovegVagolapOlvasva(ut, szoveg, true));
    });
}

fn szovegreteg_beillesztese(kezelo: &mut Kezelo, app: &AppWindow) {
    let felulet = app.global::<AthelyezesAllapot>();
    let mut utak = celutak(app);
    utak.retain(|ut| !video_e(ut));
    if utak.is_empty() {
        return;
    }
    let puffer = felulet
        .get_szoveg_vagolap_van()
        .then(|| felulet.get_szoveg_vagolap().to_string());
    let kuldo = kezelo.felulet_ki.clone();
    let gyorstar = kezelo.gyorstar.clone();
    // a kilépés megvárja, különben a köteg félbemaradna
    kezelo.athelyezes.irok.sorban(move || {
        let (irt, eredmeny) = effektus::naplozva(gyorstar.as_deref(), |irva| {
            szovegreteg_beirasa(&utak, puffer, irva)
        });
        let _ = kuldo.send(FeluletiEsemeny::SzovegVagolapIrva(irt, eredmeny));
    });
}

/// A `Paste Text` lemezoldala (PicasaPy `pasteTextLayer`): a szövegvágólap rétege megy a
/// képekre; vágólap nélkül az első kép saját rétege a többire. Az eredmény a képről átvett
/// réteg, amely innentől a vágólap tartalma. Réteg nélkül semmi nem íródik. Mappánként egy írás.
fn szovegreteg_beirasa(
    utak: &[PathBuf],
    puffer: Option<String>,
    irva: &dyn Fn(&[PathBuf]),
) -> std::io::Result<Option<String>> {
    let atvett = match (&puffer, utak.first()) {
        (None, Some(elso)) => pr_ini::iras::szovegreteg_olvas(
            &elso.with_file_name(".picasa.ini"),
            fajlnev(elso).ok_or_else(|| Error::other("hibás képfájlnév"))?,
        )?,
        _ => None,
    };
    let Some(szoveg) = puffer.as_ref().or(atvett.as_ref()) else {
        return Ok(None);
    };
    let backuphash = crate::szerkeszto::aktualis_backuphash()?;
    for (mappa, kepek) in effektus::csoportok(utak)? {
        let nevek: Vec<&str> = kepek.iter().filter_map(|ut| fajlnev(ut)).collect();
        let ini = mappa.join(".picasa.ini");
        let _sajat = crate::sajat_iras::SajatIras::kezd(&ini);
        pr_ini::iras::szovegreteg_ir(&ini, &nevek, szoveg, &backuphash)
            .map_err(|hiba| Error::new(hiba.kind(), format!("{}: {hiba}", mappa.display())))?;
        irva(&kepek);
    }
    Ok(atvett)
}

fn fajlnev(ut: &Path) -> Option<&str> {
    ut.file_name()?.to_str()
}

/// A nézőben látott kép teljes méretben: a beégetett felirattal és a forgatással (#683, #815).
/// A felirat a felület szálán él, ezért innen hívható.
fn latott_kep(
    pixelek: &slint::SharedPixelBuffer<slint::Rgb8Pixel>,
    forgatas: i32,
    felirat: &crate::nezo_felirat::MasolasiFelirat,
) -> Option<image::RgbImage> {
    let nyers = image::RgbImage::from_raw(
        pixelek.width(),
        pixelek.height(),
        pixelek.as_bytes().to_vec(),
    )?;
    let feliratos = crate::nezo_felirat::raeget_masolashoz(nyers, felirat);
    let allo = forgat_es_tukroz(
        Pixelek::from(feliratos),
        forgatas.rem_euclid(4).unsigned_abs(),
        0,
    );
    image::RgbImage::from_raw(allo.szel, allo.mag, allo.rgb)
}

fn kep_png(kep: image::RgbImage) -> Result<Vec<u8>, String> {
    let mut puffer = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(kep)
        .write_to(&mut puffer, image::ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?;
    Ok(puffer.into_inner())
}

#[cfg(test)]
mod tesztek {
    use slint::{ComponentHandle, ModelRc, VecModel};

    use super::*;

    #[test]
    fn a_nezo_kep_png_kimenete_megorzia_a_pontszineket() -> Result<(), String> {
        let pixelek = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(
            &[255, 0, 0, 0, 0, 255],
            2,
            1,
        );
        let felirat = crate::nezo_felirat::masolasi_felirat();
        let kep = latott_kep(&pixelek, 0, &felirat).ok_or("nincs kép")?;
        let png = kep_png(kep)?;
        let dekodolt = image::load_from_memory(&png)
            .map_err(|hiba| hiba.to_string())?
            .to_rgb8();
        assert_eq!(dekodolt.dimensions(), (2, 1));
        assert_eq!(dekodolt.get_pixel(0, 0).0, [255, 0, 0]);
        assert_eq!(dekodolt.get_pixel(1, 0).0, [0, 0, 255]);
        Ok(())
    }

    #[test]
    fn a_kijelolt_reteg_ellenorzese_nem_irja_felul_a_szoveg_vagolapot() -> Result<(), String> {
        let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        let ut = PathBuf::from("kijelolt.jpg");
        let felulet = app.global::<AthelyezesAllapot>();
        felulet.set_kijelolt_utak(ModelRc::new(VecModel::from(vec![ut
            .to_string_lossy()
            .into_owned()
            .into()])));
        felulet.set_szoveg_vagolap("előzőleg másolt szöveg".into());

        szoveg_vagolap_olvasva(&app, &ut, Some("a képen levő szöveg".to_owned()), false);

        assert_eq!(
            felulet.get_szoveg_vagolap().as_str(),
            "előzőleg másolt szöveg",
            "a kijelölés ellenőrzése csak az elérhetőséget frissítheti"
        );
        assert!(felulet.get_kijelolt_szoveg_van());
        szoveg_vagolap_olvasva(&app, &ut, Some("újonnan másolt réteg".to_owned()), true);
        assert_eq!(
            felulet.get_szoveg_vagolap().as_str(),
            "újonnan másolt réteg"
        );
        assert!(felulet.get_szoveg_vagolap_van());
        Ok(())
    }
}
