//! A képtári index csillagja a rács modelljében és a kirajzolt cellán.

use super::feladat::Sorban;
use super::racsmodell::{Allapot, RacsModell};
use super::ures_allapot::tesztek::probaablak;
use super::{AppWindow, Cella, MenuAllapot, Sor};
use image::{ImageFormat, Rgb, RgbImage};
use pr_index::Index;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::{
    ComponentHandle, Image, Model, ModelRc, PhysicalSize, Rgb8Pixel, SharedPixelBuffer, VecModel,
};
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

/// A PicasaPy 1.0.185 teljes ablakának offscreen renderéből mért jelvény (#384): `Main.qml`,
/// 144-es bélyegméret, Open Sans, a csillag jele a `DejaVu Sans` tartalékbetűből jön. A sorok a
/// 12x11 képpontos doboz színei; a doboz bal felső sarka a kép fehér kártyájának jobb alsó
/// sarkától (-16, -19). Négyzetes, fekvő és álló képen képpontra azonos volt.
const PICASAPY_JELVENY: [&str; 11] = [
    "285a95 285a95 285a95 285a95 285a95 2a5c93 7b8662 285a95 285a95 285a95 285a95 ffffff",
    "285a95 285a95 285a95 285a95 285a95 7a8563 ddb926 285a95 285a95 285a95 285a95 ffffff",
    "285a95 285a95 285a95 285a95 285a95 cbb031 f4c418 37628d 285a95 285a95 285a95 ffffff",
    "285a95 285a95 285a95 285a95 285a95 f1c31a f5c518 979352 285a95 285a95 285a95 ffffff",
    "506f7c d9b729 e1bb25 e1bb25 e5bc22 f5c518 f5c518 f0c31b e1bb25 e1bb25 e1bb25 fade7c",
    "285a95 597477 ebc01e f5c518 f5c518 f5c518 f5c518 f5c518 f5c518 f4c518 a89c46 ffffff",
    "285a95 285a95 2e5e91 c9ae34 f5c518 f5c518 f5c518 f5c518 efc21c 637972 285a95 ffffff",
    "285a95 285a95 285a95 6a7d6d f5c518 f5c518 f5c518 f5c518 d7b52b 285a95 285a95 ffffff",
    "285a95 285a95 285a95 c2ab37 f5c518 f4c419 e5bc21 f5c518 f4c418 2e5e91 285a95 ffffff",
    "285a95 285a95 285a95 efc21c e6bd22 4c6e7e 285a95 afa044 f4c518 8a8e5a 285a95 ffffff",
    "285a95 285a95 597477 b9a53d 2a5c93 285a95 285a95 285a95 65796f b3a240 285a95 ffffff",
];
const DOBOZ_SZEL: usize = 12;
/// A csillagos és a csillag nélküli PicasaPy-kép eltérő képpontjainak száma.
const PICASAPY_VALTOZOTT: usize = 64;
const SARGA: [u8; 3] = [0xf5, 0xc5, 0x18];
/// A kék tesztkép bélyegképének színe a PicasaPy renderén.
const KEPSZIN: [u8; 3] = [0x28, 0x5a, 0x95];
const ABLAK_SZEL: usize = 1000;

struct ProbaKonyvtar(PathBuf);

impl ProbaKonyvtar {
    fn uj() -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
        let gyoker = munkafa
            .join(".tmp")
            .join(format!("picarust-csillag-racs-{}", std::process::id()));
        if gyoker.exists() {
            std::fs::remove_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        Ok(Self(gyoker))
    }

    fn kep(&self, nev: &str, szin: [u8; 3]) -> Result<(), String> {
        let kep = RgbImage::from_pixel(2, 2, Rgb(szin));
        kep.save_with_format(self.0.join(nev), ImageFormat::Png)
            .map_err(|hiba| hiba.to_string())
    }
}

impl Drop for ProbaKonyvtar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn rajz(ablak: &MinimalSoftwareWindow, magas: usize) -> Vec<Rgb8Pixel> {
    let mut pixelek = vec![Rgb8Pixel::default(); ABLAK_SZEL * magas];
    slint::platform::update_timers_and_animations();
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut pixelek, ABLAK_SZEL);
    });
    pixelek
}

fn szin(pixelek: &[Rgb8Pixel], x: usize, y: usize) -> [u8; 3] {
    let pixel = pixelek[y * ABLAK_SZEL + x];
    [pixel.r, pixel.g, pixel.b]
}

fn kulonbseg(egyik: [u8; 3], masik: [u8; 3]) -> u8 {
    (0..3)
        .map(|i| egyik[i].abs_diff(masik[i]))
        .max()
        .unwrap_or(0)
}

fn picasapy_pontok() -> Result<Vec<[u8; 3]>, String> {
    PICASAPY_JELVENY
        .iter()
        .flat_map(|sor| sor.split(' '))
        .map(|hexa| {
            let ertek = u32::from_str_radix(hexa, 16).map_err(|hiba| hiba.to_string())?;
            let [_, r, g, b] = ertek.to_be_bytes();
            Ok([r, g, b])
        })
        .collect()
}

fn csillagok(sor: &Sor) -> Vec<bool> {
    (0..sor.cellak.row_count())
        .filter_map(|index| sor.cellak.row_data(index))
        .map(|cella| cella.csillag)
        .collect()
}

/// A modell sorait adja a rácsnak, a cellákban adott méretű, betöltött bélyegképpel.
fn sorokat_ad(app: &AppWindow, fejlec: &Sor, kepsor: &Sor, kep: (u32, u32), csillaggal: bool) {
    let mut puffer = SharedPixelBuffer::<Rgb8Pixel>::new(kep.0, kep.1);
    let [r, g, b] = KEPSZIN;
    puffer.make_mut_slice().fill(Rgb8Pixel { r, g, b });
    let belyeg = Image::from_rgb8(puffer);
    let cellak = (0..kepsor.cellak.row_count())
        .filter_map(|index| kepsor.cellak.row_data(index))
        .map(|cella| Cella {
            kep: belyeg.clone(),
            van: true,
            kep_szel: kep.0 as i32,
            kep_mag: kep.1 as i32,
            csillag: cella.csillag && csillaggal,
            ..cella
        })
        .collect::<Vec<_>>();
    let kepsor = Sor {
        cellak: ModelRc::new(VecModel::from(cellak)),
        ..kepsor.clone()
    };
    app.set_sorok(ModelRc::new(VecModel::from(vec![fejlec.clone(), kepsor])));
}

/// Az eltérő képpontok befoglaló doboza a kártya sarkához mérve: bal, fent, jobb, lent.
fn eltero_doboz(pontok: &[(usize, usize)], sarok: (usize, usize)) -> Option<[isize; 4]> {
    let x = |p: &(usize, usize)| p.0 as isize - sarok.0 as isize;
    let y = |p: &(usize, usize)| p.1 as isize - sarok.1 as isize;
    Some([
        pontok.iter().map(x).min()?,
        pontok.iter().map(y).min()?,
        pontok.iter().map(x).max()?,
        pontok.iter().map(y).max()?,
    ])
}

/// A kirajzolt jelvény összevetése a mérttel; `sarok` a kártya jobb alsó sarka.
fn jelvenyt_ellenoriz(
    csillagos: &[Rgb8Pixel],
    sima: &[Rgb8Pixel],
    sarok: (usize, usize),
    magas: usize,
) -> Result<(), String> {
    // a kártya geometriája: fehér perem, alatta a kép
    assert_eq!(szin(sima, sarok.0 - 3, sarok.1 - 3), [255, 255, 255]);
    assert_eq!(szin(sima, sarok.0 - 8, sarok.1 - 8), KEPSZIN);

    let eltero = (0..magas)
        .flat_map(|y| (0..ABLAK_SZEL).map(move |x| (x, y)))
        .filter(|&(x, y)| szin(csillagos, x, y) != szin(sima, x, y))
        .collect::<Vec<_>>();
    let doboz = eltero_doboz(&eltero, sarok).ok_or_else(|| "nincs jelvény".to_string())?;
    for (mert, vart) in doboz.iter().zip([-16, -19, -5, -9]) {
        assert!(
            mert.abs_diff(vart) <= 1,
            "a jelvény doboza {doboz:?}, a PicasaPy-é [-16, -19, -5, -9]"
        );
    }
    assert!(
        eltero.len().abs_diff(PICASAPY_VALTOZOTT) <= 6,
        "{} képpont változott, a PicasaPy-nál {PICASAPY_VALTOZOTT}",
        eltero.len()
    );

    let parok = picasapy_pontok()?
        .into_iter()
        .enumerate()
        .map(|(i, vart)| {
            let x = sarok.0 - 16 + i % DOBOZ_SZEL;
            let y = sarok.1 - 19 + i / DOBOZ_SZEL;
            (szin(csillagos, x, y), vart)
        })
        .collect::<Vec<_>>();
    let telt = parok.iter().filter(|(_, v)| kulonbseg(*v, SARGA) <= 40);
    let telt_db = telt.clone().count();
    let egyezo_db = telt.filter(|(m, _)| kulonbseg(*m, SARGA) <= 40).count();
    assert!(
        egyezo_db * 10 >= telt_db * 9,
        "a PicasaPy kitöltött {telt_db} képpontjából csak {egyezo_db} sárga nálunk"
    );
    let tavoli = parok.iter().filter(|(m, v)| kulonbseg(*m, *v) > 64).count();
    assert!(tavoli <= 2, "{tavoli} képpont tér el 64-nél jobban");
    Ok(())
}

#[test]
fn az_index_csillagja_a_megfelelo_racsmodell_cellan_latszik() -> Result<(), String> {
    let konyvtar = ProbaKonyvtar::uj()?;
    konyvtar.kep("a-csillagos.png", [40, 90, 150])?;
    konyvtar.kep("b-sima.png", [150, 90, 40])?;
    std::fs::write(
        konyvtar.0.join(".picasa.ini"),
        "[a-csillagos.png]\nstar=yes\n\n[b-sima.png]\n",
    )
    .map_err(|hiba| hiba.to_string())?;

    let mappak = pr_scan::fa_beolvas(&konyvtar.0);
    let mappa = mappak
        .first()
        .cloned()
        .ok_or_else(|| "a generált képtár bejárása üres lett".to_string())?;
    let mut index =
        Index::megnyit(&konyvtar.0.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index.frissit(&mappak).map_err(|hiba| hiba.to_string())?;
    let csillagos = index
        .csillagos_kepek()
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .collect::<HashSet<PathBuf>>();

    let munkak = Arc::new(Sorban::uj());
    let allapot = Rc::new(RefCell::new(Allapot::uj(2, munkak)));
    allapot.borrow_mut().hozzaad(mappa, 2);
    allapot.borrow_mut().csillagok_beallit(csillagos);
    let modell = RacsModell::uj(Rc::clone(&allapot));
    let (Some(fejlec), Some(kepsor)) = (modell.row_data(0), modell.row_data(1)) else {
        return Err("a rács sorai nem épültek fel".to_string());
    };
    assert_eq!(csillagok(&kepsor), [true, false]);

    let (ablak, app) = probaablak()?;
    let cella = app.get_cella_meret().round() as usize;
    assert_eq!(cella, 144, "a mérés 144-es bélyegméretre szól");
    for (szel, mag) in [(144, 144), (144, 72), (72, 144)] {
        let cella_szel =
            crate::elrendezes::cella_kiosztott_szelesseg(app.get_racs_szelesseg(), cella as f32)
                as usize;
        let festett_szel = if szel >= mag {
            cella
        } else {
            cella * szel as usize / mag as usize
        };
        let festett_mag = if mag >= szel {
            cella
        } else {
            cella * mag as usize / szel as usize
        };
        for magas in [675, 680, 685] {
            ablak.set_size(PhysicalSize::new(ABLAK_SZEL as u32, magas));
            sorokat_ad(&app, &fejlec, &kepsor, (szel, mag), false);
            let sima = rajz(&ablak, magas as usize);
            sorokat_ad(&app, &fejlec, &kepsor, (szel, mag), true);
            let pixelek = rajz(&ablak, magas as usize);

            let racs_y =
                (app.global::<MenuAllapot>().get_magassag() + 35.0 + 26.0).round() as usize;
            let fejlec = crate::elrendezes::FEJLEC_MAGASSAG.round() as usize;
            let sarok = (
                272 + (cella_szel + festett_szel + 10) / 2,
                racs_y + fejlec + 14 + (cella + festett_mag) / 2,
            );
            jelvenyt_ellenoriz(&pixelek, &sima, sarok, magas as usize)
                .map_err(|hiba| format!("{szel}x{mag}, {magas}px: {hiba}"))?;
            // a csillag nélküli második cella sarkában nincs sárga
            let masodik = sarok.0 + cella_szel;
            let sargak = (sarok.1 - 24..sarok.1)
                .flat_map(|y| (masodik - 24..masodik).map(move |x| (x, y)))
                .filter(|&(x, y)| kulonbseg(szin(&pixelek, x, y), SARGA) <= 64)
                .count();
            assert_eq!(sargak, 0, "a csillag nélküli cellára is jelvény került");
        }
    }
    Ok(())
}

#[path = "racs_megjelenes_1115_tesztek.rs"]
mod megjelenes_1115;
