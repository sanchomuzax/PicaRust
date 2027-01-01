//! Az albummenük és a törlés ablaka a PicasaPy képei mellett (#971).
//!
//! A referenciákat a `tests/album_menu_kep_picasapy_971.py` készíti a
//! `referencia/picasapy-album-menu-971/` mappába (1000x680, magyar felület, Open Sans).

use std::io::Write;
use std::path::{Path, PathBuf};

use image::{imageops, Rgb, RgbImage};
use slint::Rgb8Pixel;

use super::*;
use crate::kepernyokep::{picasapy_referencia_fajl, png_osszevetese, KepElteres};
use crate::MenuTetel;

const KUSZOB: u8 = 64;
const HATAR_SZAZALEK: usize = 5;
const SZELES: u32 = 1000;
const MAGAS: u32 = 680;
const MASZK: Rgb<u8> = Rgb([255, 0, 255]);
/// Ami mögött a PicaRustban még nincs funkció, ezért szándékosan szürke, a PicasaPy-ban viszont
/// fekete: ezek a sorok a menük méréséből kimaradnak (`megnyitas_ezzel_kep_meres` mintája).
const SZANDEKOSAN_SZURKE: [&str; 1] = ["Feltöltés a Google Fotókba..."];

/// A kirajzolt sor: panel, felirat, bal, felső és magasság.
type Helyek = Rc<RefCell<Vec<(i32, String, f32, f32, f32)>>>;

fn kiir(sor: &str) -> Result<(), String> {
    writeln!(std::io::stdout().lock(), "{sor}").map_err(|hiba| hiba.to_string())
}

fn minta(fajl: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(&format!("picasapy-album-menu-971/{fajl}"))?;
    Ok(image::open(&ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", ut.display()))?
        .into_rgb8())
}

/// Valódi, színes bélyegkép a kiadásképhez: ég, domb és nap.
fn belyeg(sorszam: usize) -> pr_thumbs::belyegkep::Pixelek {
    let (szel, mag) = (160u32, 120u32);
    let egek = [[92, 156, 216], [236, 170, 108], [118, 182, 210]];
    let dombok = [[72, 128, 66], [128, 92, 62], [60, 110, 120]];
    let (eg, domb) = (egek[sorszam % 3], dombok[sorszam % 3]);
    let mut rgb = Vec::new();
    for y in 0..mag {
        for x in 0..szel {
            let (dx, dy) = (x as i32 - 118, y as i32 - 30);
            let hegy = 62 + (x as i32 - 60 - 20 * sorszam as i32).abs() / 3;
            let szin = if dx * dx + dy * dy < 196 {
                [252, 226, 120]
            } else if y as i32 > hegy {
                domb
            } else {
                eg
            };
            rgb.extend_from_slice(&szin);
        }
    }
    pr_thumbs::belyegkep::Pixelek { szel, mag, rgb }
}

fn mintalista() -> AlbumLista {
    let fotok = (0..3)
        .map(|i| AlbumFotoAdat {
            ut: PathBuf::from(format!("/teszt/keptar/egy/kep-{i}.jpg")),
            modositva_ns: u128::MAX,
            felvetel_mp: None,
            kezi_datum_mp: None,
            csillagos: false,
            album_tokenek: vec!["tok".to_owned()],
            albumorder: None,
        })
        .collect();
    let mappa = AlbumMappaAdat {
        albumok: vec![AlbumDefinicio::uj("tok", Some("próbaalbum"))],
        fotok,
    };
    albumlista::osszeallit(&[mappa], u128::MAX)
}

struct Meres {
    proba: Proba,
    helyek: Helyek,
    munka: PathBuf,
}

impl Meres {
    fn uj() -> Result<Self, String> {
        let mut proba = Proba::kepekkel("album-971-kep", 3)?;
        let helyek = Helyek::default();
        let jegyzet = Rc::clone(&helyek);
        let sorok = Rc::clone(&proba.sorok);
        proba.app.global::<MenuAllapot>().on_megjelent(
            move |panel, _, felirat: SharedString, _, x, y, _, magassag| {
                let felirat = String::from(felirat);
                sorok
                    .borrow_mut()
                    .push((felirat.clone(), x + 12.0, y + magassag / 2.0));
                jegyzet.borrow_mut().push((panel, felirat, x, y, magassag));
            },
        );
        let fotok = proba.kezelo.allapot.borrow().fotok.clone();
        for (id, foto) in fotok.into_iter().enumerate() {
            proba
                .kezelo
                .eredmeny_ki
                .send(Eredmeny::Belyegkep {
                    id,
                    foto,
                    kep: Some(belyeg(id)),
                    szerkesztett: false,
                })
                .map_err(|hiba| hiba.to_string())?;
        }
        proba
            .kezelo
            .egy_eredmeny(&proba.app, Eredmeny::AlbumAdat(mintalista(), None));
        proba.kezelo.utem(&proba.app);
        proba.rajzol();
        let munka = proba._gyorstar.0.join("meres");
        std::fs::create_dir_all(&munka).map_err(|h| h.to_string())?;
        Ok(Self {
            proba,
            helyek,
            munka,
        })
    }

    fn kep(&mut self) -> Result<RgbImage, String> {
        for _ in 0..3 {
            self.proba.rajzol();
            self.proba.kezelo.utem(&self.proba.app);
            // a próba képtára nincs a lemezen: a nem elérhető mappa sávja a menüre lógna (#1091)
            let sav = self.proba.app.global::<crate::HibasavAllapot>();
            sav.set_szoveg(SharedString::default());
        }
        self.proba.rajzol();
        let puffer: Vec<Rgb8Pixel> = rajz(&self.proba.ablak);
        let nyers = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        RgbImage::from_raw(SZELES, MAGAS, nyers)
            .ok_or_else(|| "a próbaablak nem 1000x680".to_owned())
    }

    fn mutat(&self, x: f32, y: f32) {
        self.proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(x, y),
            });
    }

    /// A panel bal felső sarka: az első sora egy képponttal beljebb van.
    fn sarok(&self, panel: i32) -> Result<(u32, u32), String> {
        let helyek = self.helyek.borrow();
        let (x, y) = helyek
            .iter()
            .filter(|sor| sor.0 == panel)
            .map(|sor| (sor.2, sor.3))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .ok_or_else(|| format!("a {panel}. panelnek nincs kirajzolt sora"))?;
        Ok((x.floor() as u32 - 1, y.floor() as u32 - 1))
    }

    /// A megnevezett feliratú sorok sávjai a kivágáson belül. A sor csak akkor marad ki, ha
    /// a mi menünkben tényleg szürke: aktív soron az eltérés hiba volna.
    fn maszk_savok(&self, panel: i32, felso: u32) -> Result<Vec<(u32, u32)>, String> {
        let i = usize::try_from(panel).map_err(|h| h.to_string())?;
        let tetelek = self
            .proba
            .app
            .global::<MenuAllapot>()
            .get_panelek()
            .row_data(i)
            .ok_or("nincs menüpanel")?
            .tetelek;
        let mut savok = Vec::new();
        for (_, felirat, _, y, magassag) in self.helyek.borrow().iter().filter(|s| s.0 == panel) {
            if !SZANDEKOSAN_SZURKE.contains(&felirat.as_str()) {
                continue;
            }
            if !tetelek
                .iter()
                .any(|t| t.felirat == felirat.as_str() && t.tiltott)
            {
                return Err(format!("{felirat} nem szürke, nem maszkolható"));
            }
            let kezdet = (y.round() as u32).saturating_sub(felso);
            let veg = ((y + magassag).round() as u32).saturating_sub(felso);
            savok.push((kezdet, veg));
        }
        savok.sort_unstable();
        savok.dedup();
        Ok(savok)
    }

    /// A megadott sarokból a minta méretű kivágást veti össze a maszkolt sávok nélkül, és
    /// kiírja a mérés sorát.
    fn osszevet(
        &self,
        kep: &RgbImage,
        (x, y): (u32, u32),
        fajl: &str,
        nev: &str,
        savok: &[(u32, u32)],
    ) -> Result<KepElteres, String> {
        let mut py = minta(fajl)?;
        let (szel, mag) = py.dimensions();
        let mut rust = imageops::crop_imm(kep, x, y, szel, mag).to_image();
        let maszkolt = maszkol(&mut rust, &mut py, savok);
        let mut e = ket_kep_elterese(&rust, &py, &self.munka, nev)?;
        e.osszes_pixel = e.osszes_pixel.saturating_sub(maszkolt);
        let utotag = if maszkolt > 0 {
            format!(" maszkolt_pixel={maszkolt}")
        } else {
            String::new()
        };
        kiir(&format!(
            "FELULETHUSEG: {nev} terulet={x},{y},{szel}x{mag} kuszob={KUSZOB} eltero={}/{}{utotag}",
            e.eltero_pixel, e.osszes_pixel
        ))?;
        Ok(e)
    }

    /// A menü mérése, majd ellenpróba felirat nélküli sorokkal: a mérésnek látnia kell.
    fn menu_merese(&mut self, panel: i32, fajl: &str, nev: &str) -> Result<KepElteres, String> {
        let kep = self.kep()?;
        let sarok = self.sarok(panel)?;
        let savok = self.maszk_savok(panel, sarok.1)?;
        let mert = self.osszevet(&kep, sarok, fajl, nev, &savok)?;

        let i = usize::try_from(panel).map_err(|h| h.to_string())?;
        let tetelek = self
            .proba
            .app
            .global::<MenuAllapot>()
            .get_panelek()
            .row_data(i)
            .ok_or("nincs menüpanel")?
            .tetelek;
        let eredeti: Vec<MenuTetel> = tetelek.iter().collect();
        for (sor, tetel) in eredeti.iter().enumerate() {
            let felirat = SharedString::default();
            tetelek.set_row_data(
                sor,
                MenuTetel {
                    felirat,
                    ..tetel.clone()
                },
            );
        }
        let ures = self.kep()?;
        for (sor, tetel) in eredeti.into_iter().enumerate() {
            tetelek.set_row_data(sor, tetel);
        }
        let mut py = minta(fajl)?;
        let (szel, mag) = py.dimensions();
        let mut rust = imageops::crop_imm(&ures, sarok.0, sarok.1, szel, mag).to_image();
        let maszkolt = maszkol(&mut rust, &mut py, &savok);
        let mut rontott = ket_kep_elterese(&rust, &py, &self.munka, "ellenproba")?;
        rontott.osszes_pixel = rontott.osszes_pixel.saturating_sub(maszkolt);
        kiir(&format!(
            "ELLENPROBA (hiányzó felirat): {nev} kuszob={KUSZOB} eltero={}/{}",
            rontott.eltero_pixel, rontott.osszes_pixel
        ))?;
        assert!(
            rontott.eltero_pixel > mert.eltero_pixel + 100,
            "{nev}: a mérés a hiányzó feliratot sem látja"
        );
        Ok(mert)
    }

    /// Jobb kattintás az albumsoron, a mutató a menün kívül marad.
    fn albummenu(&mut self, token: &str) -> Result<i32, String> {
        self.proba.billentyu(Key::Escape.into());
        self.proba.feldolgoz();
        self.helyek.borrow_mut().clear();
        self.proba
            .jobb_kattint(albumsor_kozepe(&self.proba, token)?);
        self.mutat(900.0, 400.0);
        Ok(self.proba.app.global::<HelyiMenuAllapot>().get_panel())
    }

    /// A Rendezés almenü megnyitása; az első sora kijelölt, mint a mintán.
    fn rendezes_almenu(&mut self) -> Result<i32, String> {
        let szulo = self.proba.sor("Album rendezésének alapja...")?;
        self.proba.kattint(szulo, PointerEventButton::Left);
        self.proba.rajzol();
        let panel = self.proba.app.global::<MenuAllapot>().get_al1();
        let datum = self.proba.sor("Dátum")?;
        self.mutat(datum.0, datum.1);
        Ok(panel)
    }
}

/// A sávok mindkét képen egyszínűek lesznek; a kimaradt képpontok számát adja vissza.
fn maszkol(rust: &mut RgbImage, py: &mut RgbImage, savok: &[(u32, u32)]) -> usize {
    let (szel, mag) = py.dimensions();
    let mut maszkolt = 0usize;
    for &(kezdet, veg) in savok {
        for sor in kezdet..veg.min(mag) {
            for oszlop in 0..szel {
                rust.put_pixel(oszlop, sor, MASZK);
                py.put_pixel(oszlop, sor, MASZK);
            }
            maszkolt += szel as usize;
        }
    }
    maszkolt
}

fn ket_kep_elterese(
    rust: &RgbImage,
    py: &RgbImage,
    munka: &Path,
    nev: &str,
) -> Result<KepElteres, String> {
    let rust_ut = munka.join(format!("{nev}-rust.png"));
    let py_ut = munka.join(format!("{nev}-py.png"));
    rust.save(&rust_ut).map_err(|h| h.to_string())?;
    py.save(&py_ut).map_err(|h| h.to_string())?;
    png_osszevetese(&rust_ut, &py_ut, KUSZOB)
}

#[test]
fn az_album_es_a_friss_menu_a_rendezes_almenuvel_a_picasapy_kepeihez_igazodik() -> Result<(), String>
{
    let mut m = Meres::uj()?;
    let mut mertek = Vec::new();
    for (token, menu, menu_nev, almenu, almenu_nev) in [
        (
            "tok",
            "album-menu.png",
            "album-menu",
            "album-rendezes.png",
            "album-rendezes",
        ),
        (
            "]updated",
            "friss-menu.png",
            "friss-menu",
            "friss-rendezes.png",
            "friss-rendezes",
        ),
    ] {
        let panel = m.albummenu(token)?;
        mertek.push((menu_nev, m.menu_merese(panel, menu, menu_nev)?));
        let alpanel = m.rendezes_almenu()?;
        mertek.push((almenu_nev, m.menu_merese(alpanel, almenu, almenu_nev)?));
    }
    for (nev, e) in mertek {
        assert!(
            e.eltero_pixel * 100 <= e.osszes_pixel * HATAR_SZAZALEK,
            "{nev}: {}/{} eltérő képpont",
            e.eltero_pixel,
            e.osszes_pixel
        );
    }
    Ok(())
}

#[test]
fn a_torles_ablaka_a_picasapy_kepehez_igazodik() -> Result<(), String> {
    let mut m = Meres::uj()?;
    m.albummenu("tok")?;
    let torles = m.proba.sor("Album törlése")?;
    m.proba.kattint(torles, PointerEventButton::Left);
    m.proba.feldolgoz();
    let kep = m.kep()?;
    // a PicasaPy ablakának helye ugyanezen az 1000x680-as ablakon (`geometria.txt`)
    let e = m.osszevet(&kep, (334, 290), "album-torles.png", "album-torles", &[])?;
    assert!(
        e.eltero_pixel * 100 <= e.osszes_pixel * HATAR_SZAZALEK,
        "album-torles: {}/{} eltérő képpont",
        e.eltero_pixel,
        e.osszes_pixel
    );
    Ok(())
}
