//! A képrács mappafejlécének (leírás szerkesztése, háttér-olvasás/írás, gombok) próbái (#414).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use image::{ImageFormat, Rgb, RgbImage};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model, PhysicalSize, Rgb8Pixel, SharedString};

use super::racs_tesztek::Proba;
use super::*;
use crate::munkasok;

const RACS_BAL: f32 = 272.0;
const RACS_TETEJE: f32 = 90.0;
const ABLAK_SZEL: usize = 1000;

static TESZT_AZ: AtomicU64 = AtomicU64::new(0);

struct IdeiglenesMappa(PathBuf);

impl IdeiglenesMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let az = TESZT_AZ.fetch_add(1, Ordering::Relaxed);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!("picarust-fejlec-{nev}-{}-{az}", std::process::id()));
        if gyoker.exists() {
            fs::remove_dir_all(&gyoker).map_err(|h| h.to_string())?;
        }
        fs::create_dir_all(&gyoker).map_err(|h| h.to_string())?;
        Ok(Self(gyoker))
    }

    fn kep(&self, mappa: &str, nev: &str) -> Result<PathBuf, String> {
        let dir = self.0.join(mappa);
        fs::create_dir_all(&dir).map_err(|h| h.to_string())?;
        let ut = dir.join(nev);
        RgbImage::from_pixel(4, 4, Rgb([60, 120, 180]))
            .save_with_format(&ut, ImageFormat::Png)
            .map_err(|h| h.to_string())?;
        Ok(ut)
    }
}

impl Drop for IdeiglenesMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn rajz_puffer(
    ablak: &slint::platform::software_renderer::MinimalSoftwareWindow,
    magas: usize,
) -> Vec<Rgb8Pixel> {
    rajz_puffer_merettel(ablak, ABLAK_SZEL, magas)
}

fn rajz_puffer_merettel(
    ablak: &slint::platform::software_renderer::MinimalSoftwareWindow,
    szeles: usize,
    magas: usize,
) -> Vec<Rgb8Pixel> {
    let mut puffer = vec![Rgb8Pixel::default(); szeles * magas];
    slint::platform::update_timers_and_animations();
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szeles);
    });
    puffer
}

fn hibasav_teglalap(
    puffer: &[Rgb8Pixel],
    szeles: usize,
    magas: usize,
) -> Option<(usize, usize, usize, usize)> {
    let kozep_x = szeles / 2;
    let felso = (0..magas).find(|&y| puffer[y * szeles + kozep_x] == HIBASAV_SZIN)?;
    let also = (0..magas)
        .rev()
        .find(|&y| puffer[y * szeles + kozep_x] == HIBASAV_SZIN)?;
    let kozep_y = (felso + also) / 2;
    let bal = (0..szeles).find(|&x| puffer[kozep_y * szeles + x] == HIBASAV_SZIN)?;
    let jobb = (0..szeles)
        .rev()
        .find(|&x| puffer[kozep_y * szeles + x] == HIBASAV_SZIN)?;
    Some((bal, felso, jobb - bal + 1, also - felso + 1))
}

fn picasapy_hibasav_merete(
    mappa: &Path,
    szeles: usize,
) -> Result<(usize, usize, usize, usize), String> {
    let meres = crate::kepernyokep::picasapy_referencia_fajl(
        mappa,
        "picasapy-hibasav",
        "geometria.txt",
        "szinindex_sav_picasapy.py --hibasav",
    )?;
    let tartalom = fs::read_to_string(&meres).map_err(|h| h.to_string())?;
    let sor = tartalom
        .lines()
        .find(|sor| sor.starts_with(&format!("{szeles} ")))
        .ok_or_else(|| format!("hiányzó PicasaPy-mérés: {szeles} px"))?;
    let mut mezo = sor.split_whitespace();
    let _szelesseg = mezo.next();
    let mut ertek = [0usize; 4];
    for (index, nev) in ["x=", "y=", "w=", "h="].iter().enumerate() {
        let token = mezo.next().ok_or("hiányos hibasáv-mérés")?;
        ertek[index] = token
            .strip_prefix(nev)
            .ok_or("hibás hibasáv-mérés")?
            .parse()
            .map_err(|h: std::num::ParseIntError| h.to_string())?;
    }
    Ok((ertek[0], ertek[1], ertek[2], ertek[3]))
}

fn perem_maszk(kep: &RgbImage) -> RgbImage {
    let (szeles, magas) = kep.dimensions();
    let mut maszk = RgbImage::from_pixel(szeles, magas, Rgb([255, 0, 255]));
    for y in 0..magas {
        for x in 0..szeles {
            if y < 6 || y + 6 >= magas || x < 6 || x + 6 >= szeles {
                maszk.put_pixel(x, y, *kep.get_pixel(x, y));
            }
        }
    }
    maszk
}

fn gepel(proba: &mut Proba, szoveg: &str) {
    let ablak = proba.app.window();
    for ch in szoveg.chars() {
        let s = SharedString::from(ch.to_string());
        ablak.dispatch_event(WindowEvent::KeyPressed { text: s.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: s });
    }
    proba.kezelo.utem(&proba.app);
}

fn billentyu(proba: &mut Proba, key: Key) {
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: key.into() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: key.into() });
    proba.kezelo.utem(&proba.app);
}

fn ctrl_a(proba: &mut Proba) {
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: SharedString::from("a"),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: SharedString::from("a"),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
    proba.kezelo.utem(&proba.app);
}

fn varj_feltetelre(
    proba: &mut Proba,
    mire: &str,
    mut feltetel: impl FnMut(&Proba) -> bool,
) -> Result<(), String> {
    let veg = Instant::now() + Duration::from_secs(4);
    while Instant::now() < veg {
        proba.kezelo.utem(&proba.app);
        let _ = rajz_puffer(&proba.ablak, proba.ablak.size().height as usize);
        if feltetel(proba) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(format!("időtúllépés: {mire}"))
}

fn valos_konyvtar_proba(gyoker: &Path, magassag: u32) -> Result<Proba, String> {
    let mut proba = Proba::uj(magassag)?;
    let (eredmeny_ki, be) = mpsc::channel();
    let (arc_ki, _arc_be) = mpsc::channel();
    let gyorstar = gyoker.join(".gyorstar");
    fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    let mut kezelo = Kezelo::uj_kepernyokephez(
        &proba.app,
        gyoker.to_path_buf(),
        Arc::clone(&proba.kezelo.munkak),
        eredmeny_ki.clone(),
        be,
        arc_ki,
        "none",
    );
    munkasok::indit_indulo_beolvasas_nezetre(
        gyoker.to_path_buf(),
        gyorstar.clone(),
        gyorstar.join("arcok.tsv"),
        eredmeny_ki.clone(),
    );
    kezelo.varj_indulora(&proba.app, Duration::from_secs(5))?;
    visszahivasok(
        &proba.app,
        &kezelo.allapot,
        &kezelo.oldalsav_kezelo,
        &eredmeny_ki,
        &kezelo.felulet_ki,
    );
    proba.kezelo = kezelo;
    proba.kezelo.utem(&proba.app);
    let _ = rajz_puffer(&proba.ablak, magassag as usize);
    Ok(proba)
}

#[test]
fn hatterbol_betolti_a_picasa_ini_leirasat_es_uresnel_a_helyorzot_mutatja() -> Result<(), String> {
    let tmp = IdeiglenesMappa::uj("betoltes")?;
    tmp.kep("01-elso", "a.png")?;
    tmp.kep("02-masodik", "b.png")?;
    tmp.kep("03-regi", "c.png")?;
    fs::write(
        tmp.0.join("01-elso/.picasa.ini"),
        "[Picasa]\ndescription=Balatoni nyár\n",
    )
    .map_err(|h| h.to_string())?;
    // A PicasaPy a mappafejléc leírását a `load_or_empty`-vel olvassa, ami a hiányzó `.picasa.ini`
    // helyett a régi `Picasa.ini`-t tölti be (mérve), ezért ez a viselkedés kell.
    fs::write(
        tmp.0.join("03-regi/Picasa.ini"),
        "[Picasa]\ndescription=Régi leírás\n",
    )
    .map_err(|h| h.to_string())?;

    let proba = valos_konyvtar_proba(&tmp.0, 680)?;
    let fejlec0 = proba
        .kezelo
        .modell
        .row_data(0)
        .ok_or("hiányzik a 0. fejléc")?;
    let fejlec1 = proba
        .kezelo
        .modell
        .row_data(2)
        .ok_or("hiányzik a 2. fejléc")?;
    let fejlec2 = proba
        .kezelo
        .modell
        .row_data(4)
        .ok_or("hiányzik a 4. fejléc")?;
    assert_eq!(fejlec0.leiras.as_str(), "Balatoni nyár");
    assert_eq!(fejlec1.leiras.as_str(), "");
    assert_eq!(fejlec2.leiras.as_str(), "Régi leírás");
    Ok(())
}

#[test]
fn leiras_kattintassal_gepelessel_es_enterrel_elmentodik_esc_elveti() -> Result<(), String> {
    let tmp = IdeiglenesMappa::uj("szerkesztes")?;
    tmp.kep("01-album", "a.png")?;
    let ini_ut = tmp.0.join("01-album/.picasa.ini");
    fs::write(&ini_ut, "[a.png]\nstar=yes\n").map_err(|h| h.to_string())?;

    let mut proba = valos_konyvtar_proba(&tmp.0, 680)?;
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        proba.kezelo.atmeretezes(&proba.app);
        proba.kezelo.utem(&proba.app);
        let _ = rajz_puffer(&proba.ablak, magassag as usize);

        let gorgetes = proba.app.get_gorgetes();
        let leiras_x = RACS_BAL + 60.0;
        let leiras_y = RACS_TETEJE + 122.0 + gorgetes;

        let elotte = rajz_puffer(&proba.ablak, magassag as usize);
        proba.kattint(leiras_x, leiras_y, &[]);
        let fokuszban = rajz_puffer(&proba.ablak, magassag as usize);
        assert_ne!(elotte, fokuszban, "fókuszban a helyőrzőnek el kell tűnnie");

        // Szövegmező fókuszában a Ctrl+A nem jelöli ki a képrács fotóit.
        ctrl_a(&mut proba);
        assert!(
            proba.kijelolt().is_empty(),
            "szövegmező fókuszában a Ctrl+A ne jelölje ki a képeket"
        );

        gepel(&mut proba, "Elvetett szöveg");
        billentyu(&mut proba, Key::Escape);
        let sor = proba.kezelo.modell.row_data(0).ok_or("hiányzik a fejléc")?;
        assert_eq!(sor.leiras.as_str(), "");
        let nyers_esc = fs::read_to_string(&ini_ut).map_err(|h| h.to_string())?;
        assert!(!nyers_esc.contains("description="));

        // Esc után a könyvtári Ctrl+A ismét működik, majd Esc-kel törölve kattintás + Enter ment.
        ctrl_a(&mut proba);
        assert_eq!(proba.kijelolt(), vec![0]);
        billentyu(&mut proba, Key::Escape);
        assert!(proba.kijelolt().is_empty());

        proba.kattint(leiras_x, leiras_y, &[]);
        let szoveg = format!("Mentett {magassag}");
        gepel(&mut proba, &format!("  {szoveg}  "));
        billentyu(&mut proba, Key::Return);

        varj_feltetelre(&mut proba, "leírás mentése", |p| {
            p.kezelo
                .modell
                .row_data(0)
                .is_some_and(|s| s.leiras.as_str() == szoveg)
        })?;
        let nyers = fs::read_to_string(&ini_ut).map_err(|h| h.to_string())?;
        assert!(nyers.contains("[a.png]"));
        assert!(nyers.contains("star=yes"));
        assert!(nyers.contains(&format!("description={szoveg}")));

        // Következő magasság-körhöz visszaürítjük a leírást a felületről.
        proba.kattint(leiras_x, leiras_y, &[]);
        ctrl_a(&mut proba);
        billentyu(&mut proba, Key::Backspace);
        billentyu(&mut proba, Key::Return);
        varj_feltetelre(&mut proba, "leírás visszaürítése", |p| {
            p.kezelo
                .modell
                .row_data(0)
                .is_some_and(|s| s.leiras.is_empty())
        })?;
    }
    Ok(())
}

#[test]
fn uresre_torolt_leiras_eltavolitja_a_kulcsot_es_hiba_visszaallit() -> Result<(), String> {
    let tmp = IdeiglenesMappa::uj("torles-hiba")?;
    tmp.kep("01-album", "a.png")?;
    let ini_ut = tmp.0.join("01-album/.picasa.ini");
    fs::write(&ini_ut, "[Picasa]\ndescription=Régi\n").map_err(|h| h.to_string())?;

    let mut proba = valos_konyvtar_proba(&tmp.0, 680)?;
    assert_eq!(
        proba
            .kezelo
            .modell
            .row_data(0)
            .ok_or("nincs fejléc")?
            .leiras
            .as_str(),
        "Régi"
    );

    let leiras_x = RACS_BAL + 60.0;
    let leiras_y = RACS_TETEJE + 122.0;
    proba.kattint(leiras_x, leiras_y, &[]);
    ctrl_a(&mut proba);
    billentyu(&mut proba, Key::Backspace);
    billentyu(&mut proba, Key::Return);

    varj_feltetelre(&mut proba, "üres leírás törlése", |p| {
        p.kezelo
            .modell
            .row_data(0)
            .is_some_and(|s| s.leiras.is_empty())
    })?;
    let tartalom = fs::read_to_string(&ini_ut).map_err(|h| h.to_string())?;
    assert!(!tartalom.contains("description="));

    // Ha a mappa időközben megszűnt (írási hiba), a mezőbe gépelt szöveg nem maradhat ott, mintha
    // mentődött volna: a felület a korábbi (üres) leírást, vagyis a helyőrzőt mutatja újra.
    fs::remove_dir_all(tmp.0.join("01-album")).map_err(|h| h.to_string())?;
    let magassag = proba.ablak.size().height as usize;
    let mappafejlec_y_elotte = proba.app.get_mappafejlec_y();
    let mentes_elotti_kep = leiras_csik(&rajz_puffer(&proba.ablak, magassag));
    let hibasav_elotte = rajz_puffer(&proba.ablak, magassag)[HIBASAV_PIXEL_Y * ABLAK_SZEL + 500];
    assert_ne!(hibasav_elotte, HIBASAV_SZIN, "hibasáv a hiba előtt");
    proba.kattint(leiras_x, leiras_y, &[]);
    gepel(&mut proba, "Sikertelen");
    billentyu(&mut proba, Key::Return);
    varj_feltetelre(&mut proba, "sikertelen mentés visszaállítása", |p| {
        !p.kezelo.leiras_iro.var_e()
    })?;
    assert_eq!(
        proba
            .kezelo
            .modell
            .row_data(0)
            .ok_or("nincs fejléc")?
            .leiras
            .as_str(),
        ""
    );
    let utani_puffer = rajz_puffer(&proba.ablak, magassag);
    assert!(
        mentes_elotti_kep == leiras_csik(&utani_puffer),
        "a sikertelen mentés után a leírásmezőnek a korábbi állapotot kell mutatnia"
    );
    for proba_magassag in [675, 680, 685] {
        proba
            .ablak
            .set_size(PhysicalSize::new(1000, proba_magassag));
        proba.kezelo.atmeretezes(&proba.app);
        let puffer = rajz_puffer(&proba.ablak, proba_magassag as usize);
        assert_eq!(
            puffer[HIBASAV_PIXEL_Y * ABLAK_SZEL + 500],
            HIBASAV_SZIN,
            "a hibasáv y=74 pontja {proba_magassag} px ablakmagasságnál"
        );
        assert_eq!(
            proba.app.get_mappafejlec_y(),
            mappafejlec_y_elotte,
            "a mappafejléc y helye nem változik {proba_magassag} px magasságnál"
        );
    }
    proba
        .ablak
        .set_size(PhysicalSize::new(1000, magassag as u32));
    proba.kezelo.atmeretezes(&proba.app);
    let utani_puffer = rajz_puffer(&proba.ablak, magassag);

    // A PicasaPy a hibát a felületi hibasávban is jelzi (`jelentsdAzIrasiHibat`): piros sáv az
    // ablak tetején középen, benne a hiba szövege és egy Bezárás gomb.
    let hiba = proba.app.global::<crate::HibasavAllapot>().get_szoveg();
    assert!(
        hiba.contains(".picasa.ini") && hiba.contains("01-album"),
        "a hibasáv szövege nem a mentési hiba: {hiba:?}"
    );
    assert_eq!(
        utani_puffer[HIBASAV_PIXEL_Y * ABLAK_SZEL + 500],
        HIBASAV_SZIN,
        "a hibasáv nem látszik a rajzolt képen"
    );
    assert_eq!(
        proba.app.get_mappafejlec_y(),
        mappafejlec_y_elotte,
        "a mappafejléc nem mozdul"
    );

    // A Bezárás gomb ténylegesen mért helyének közepére kattintunk.
    let (_, sav_teteje, _sav_szel, sav_magas) =
        hibasav_teglalap(&utani_puffer, ABLAK_SZEL, magassag).ok_or("nincs piros hibasáv")?;
    let gomb_x = (0..ABLAK_SZEL)
        .rev()
        .find(|&x| utani_puffer[((sav_teteje + sav_magas / 2) * ABLAK_SZEL) + x] == HIBASAV_SZIN)
        .ok_or("nincs piros képpont a hibasáv középső sorában")?;
    proba.kattint(
        (gomb_x - 36) as f32,
        (sav_teteje + sav_magas / 2) as f32,
        &[],
    );
    assert!(proba
        .app
        .global::<crate::HibasavAllapot>()
        .get_szoveg()
        .is_empty());
    assert_ne!(
        rajz_puffer(&proba.ablak, magassag)[HIBASAV_PIXEL_Y * ABLAK_SZEL + 500],
        HIBASAV_SZIN,
        "a Bezárás után a hibasáv még látszik"
    );
    Ok(())
}

/// A hibasáv háttere (`#c0392b`, PicasaPy `MainErrorBanner.qml`) és egy olyan sor a sáv felső
/// belső margóján belül, amely nem metszi a szöveget.
const HIBASAV_SZIN: Rgb8Pixel = Rgb8Pixel::new(192, 57, 43);
const HIBASAV_PIXEL_Y: usize = 74;

#[test]
fn a_hibasav_a_picasapy_meretevel_es_helyen_jelenik_meg_1000_es_1280_szelessegnel(
) -> Result<(), String> {
    const UZENET: &str =
        "A .picasa.ini fájl írása nem sikerült: engedély megtagadva a 01-album mappában.";

    let tmp = IdeiglenesMappa::uj("hibasav-meret")?;
    let proba = Proba::uj(680)?;
    proba
        .app
        .global::<crate::HibasavAllapot>()
        .set_szoveg(UZENET.into());
    let meres_ut = crate::kepernyokep::picasapy_referencia_mappa(
        "picasapy-hibasav",
        "szinindex_sav_picasapy.py --hibasav",
        None,
    )?;
    for szeles in [1000usize, 1280] {
        crate::kepernyokep::picasapy_referencia_fajl(
            &meres_ut,
            "picasapy-hibasav",
            &format!("picasapy-{szeles}.png"),
            "szinindex_sav_picasapy.py --hibasav",
        )?;
    }
    crate::kepernyokep::picasapy_referencia_fajl(
        &meres_ut,
        "picasapy-hibasav",
        "geometria.txt",
        "szinindex_sav_picasapy.py --hibasav",
    )?;

    for szeles in [1000usize, 1280] {
        for magas in [675usize, 680, 685] {
            proba
                .ablak
                .set_size(PhysicalSize::new(szeles as u32, magas as u32));
            let puffer = rajz_puffer_merettel(&proba.ablak, szeles, magas);
            let rust =
                hibasav_teglalap(&puffer, szeles, magas).ok_or("a piros hibasáv nem látszik")?;
            let (x, y, doboz_szel, doboz_magas) = rust;
            let vart_y = proba.app.global::<crate::MenuAllapot>().get_magassag() as usize + 35 + 8;
            assert_eq!(y, vart_y, "a hibasáv teljes ablakhoz mért y helye");
            assert!(
                (x + doboz_szel / 2).abs_diff(szeles / 2) <= 1,
                "a hibasáv nincs középen: {rust:?}, ablak={szeles}"
            );
            let meretsor = format!(
                "HIBASAV_MERES: {szeles}x{magas} x={x} y={y} w={doboz_szel} h={doboz_magas}\n"
            );
            std::io::stdout()
                .write_all(meretsor.as_bytes())
                .map_err(|h| h.to_string())?;

            let (py_x, py_y, py_szel, py_magas) = picasapy_hibasav_merete(&meres_ut, szeles)?;
                for (nev, kapott, vart) in [
                    ("x", x, py_x),
                    ("y", y, py_y),
                    ("szélesség", doboz_szel, py_szel),
                    ("magasság", doboz_magas, py_magas),
                ] {
                    assert!(
                        kapott.abs_diff(vart) <= 3,
                        "hibasáv {nev}: PicaRust={kapott}, PicasaPy={vart}, ablak={szeles}"
                    );
                }

                let py_ut = crate::kepernyokep::picasapy_referencia_fajl(
                    &meres_ut,
                    "picasapy-hibasav",
                    &format!("picasapy-{szeles}.png"),
                    "szinindex_sav_picasapy.py --hibasav",
                )?;
                {
                    let py_teljes = image::open(py_ut).map_err(|h| h.to_string())?.to_rgb8();
                    let py = image::imageops::crop_imm(
                        &py_teljes,
                        py_x as u32,
                        py_y as u32,
                        py_szel as u32,
                        py_magas as u32,
                    )
                    .to_image();
                    let rust_teljes = RgbImage::from_fn(szeles as u32, magas as u32, |x, y| {
                        let pont = puffer[y as usize * szeles + x as usize];
                        Rgb([pont.r, pont.g, pont.b])
                    });
                    let rust = image::imageops::crop_imm(
                        &rust_teljes,
                        py_x as u32,
                        py_y as u32,
                        py_szel as u32,
                        py_magas as u32,
                    )
                    .to_image();
                    let py_maszk = perem_maszk(&py);
                    let rust_maszk = perem_maszk(&rust);
                    let py_maszk_ut = tmp.0.join(format!("picasapy-{szeles}-perem.png"));
                    let rust_maszk_ut = tmp.0.join(format!("picarust-{szeles}-perem.png"));
                    py_maszk.save(&py_maszk_ut).map_err(|h| h.to_string())?;
                    rust_maszk.save(&rust_maszk_ut).map_err(|h| h.to_string())?;
                    let elteres =
                        crate::kepernyokep::png_osszevetese(&rust_maszk_ut, &py_maszk_ut, 64)?;
                    let sor = format!(
                        "FELULETHUSEG: hibasav-hiba-{szeles}x{magas} kuszob=64 eltero={}/{}\n",
                        elteres.eltero_pixel, elteres.osszes_pixel
                    );
                    std::io::stdout()
                        .write_all(sor.as_bytes())
                        .map_err(|h| h.to_string())?;
                    assert!(elteres.eltero_arany() < 0.05, "{sor}");
                }
            }
        }
    }
    Ok(())
}

/// A leírássor (a fejléc leírásmezője) képpontjai az ablak puffereből.
fn leiras_csik(puffer: &[Rgb8Pixel]) -> Vec<Rgb8Pixel> {
    let bal = RACS_BAL as usize + 28;
    (RACS_TETEJE as usize + 113..RACS_TETEJE as usize + 131)
        .flat_map(|sor| puffer[sor * ABLAK_SZEL + bal..sor * ABLAK_SZEL + bal + 600].to_vec())
        .collect()
}

/// A fejléc gombjainak mért helye a fejléc bal felső sarkához képest (`racsfejlec.slint`):
/// név, x, y, szélesség, magasság (kijelölés nélküli szélességekkel).
const FEJLEC_GOMBOK: [(&str, f32, f32, f32, f32); 7] = [
    ("play", 28.0, 80.0, 26.0, 22.0),
    ("csillag", 60.0, 80.0, 31.0, 22.0),
    ("mentes", 97.0, 80.0, 61.0, 22.0),
    ("kollazs", 164.0, 77.0, 29.0, 27.0),
    ("film", 199.0, 77.0, 29.0, 27.0),
    ("feltoltes", 234.0, 80.0, 68.0, 22.0),
    ("online", 302.0, 80.0, 24.0, 22.0),
];

fn fejlec_teteje(proba: &Proba, fejlec_sor: usize) -> f32 {
    let a = proba.kezelo.allapot.borrow();
    crate::elrendezes::sor_teteje(&a.sorok, fejlec_sor, a.sor_magassag())
}

/// Egy gomb rajzolt képe: a bal keret legsötétebb csatornája (a gomb szélén, függőleges
/// közepén) és a belseje legsötétebb csatornája. A tiltott gomb 25%-os átlátszósággal halvány.
fn gomb_merese(
    puffer: &[Rgb8Pixel],
    fejlec_teteje: f32,
    gomb: (&str, f32, f32, f32, f32),
) -> (u8, u8) {
    let (_, x, y, szel, mag) = gomb;
    let x0 = (RACS_BAL + x) as usize;
    let y0 = (RACS_TETEJE + fejlec_teteje + y) as usize;
    let sotet = |px: &Rgb8Pixel| px.r.min(px.g).min(px.b);
    let kozep_y = y0 + mag as usize / 2;
    let keret = (x0..x0 + 2)
        .map(|oszlop| sotet(&puffer[kozep_y * ABLAK_SZEL + oszlop]))
        .min()
        .unwrap_or(255);
    let belso = (y0 + 3..y0 + mag as usize - 3)
        .flat_map(|sor| (x0 + 3..x0 + szel as usize - 3).map(move |oszlop| (sor, oszlop)))
        .map(|(sor, oszlop)| sotet(&puffer[sor * ABLAK_SZEL + oszlop]))
        .min()
        .unwrap_or(255);
    (keret, belso)
}

fn csillag_nyomas(proba: &mut Proba, fejlec_sor: usize) {
    let y = RACS_TETEJE + fejlec_teteje(proba, fejlec_sor) + 80.0 + 11.0 + proba.app.get_gorgetes();
    proba.kattint(RACS_BAL + 60.0 + 15.0, y, &[]);
}

fn kijelolt_utak(proba: &Proba) -> Vec<PathBuf> {
    let a = proba.kezelo.allapot.borrow();
    proba
        .kijelolt()
        .into_iter()
        .filter_map(|id| a.fotok.get(id).map(|f| f.ut.clone()))
        .collect()
}

#[test]
fn csillag_nelkuli_mappa_gombja_halvany_es_a_nem_mukodo_gombok_semmit_sem_csinalnak(
) -> Result<(), String> {
    let tmp = IdeiglenesMappa::uj("csillag-nelkul")?;
    tmp.kep("01-ures", "a0.png")?;
    tmp.kep("02-csillagos", "b0.png")?;
    fs::write(
        tmp.0.join("02-csillagos/.picasa.ini"),
        "[b0.png]\nstar=yes\n",
    )
    .map_err(|h| h.to_string())?;

    let mut proba = valos_konyvtar_proba(&tmp.0, 680)?;
    billentyu(&mut proba, Key::Escape);
    let sor0 = proba.kezelo.modell.row_data(0).ok_or("nincs 0. fejléc")?;
    assert_eq!(sor0.csillagos_db, 0);

    // A csillag nélküli mappa ☆ gombja tiltottként rajzolódik: halvány keret és halvány csillag.
    let puffer = rajz_puffer(&proba.ablak, 680);
    let (keret, belso) = gomb_merese(&puffer, 0.0, FEJLEC_GOMBOK[1]);
    assert!(
        keret >= 225 && belso >= 150,
        "a csillag nélküli mappa ☆ gombja nem halvány: keret={keret}, belső={belso}"
    );

    let elso_gomb_y = RACS_TETEJE + 80.0 + 11.0;
    for dx in [41.0, 75.0, 127.0, 178.0, 213.0, 268.0, 314.0] {
        proba.kattint(RACS_BAL + dx, elso_gomb_y, &[]);
        assert!(
            proba.kijelolt().is_empty(),
            "a(z) {dx}. oszlopú gomb kijelölt"
        );
    }

    // A PicasaPy a gomb lenyomásakor a kijelölési csoport (nincs kijelölés: a mostani mappa, az
    // pedig az első) csillagosait jelöli ki. Ez a csoport nem csillagos, ezért a másik mappa
    // csillagos fejlécén is üres marad a kijelölés.
    csillag_nyomas(&mut proba, 2);
    assert!(
        kijelolt_utak(&proba).is_empty(),
        "a megnyomott fejléc mappája nem számít: {:?}",
        kijelolt_utak(&proba)
    );
    assert_eq!(proba.app.get_kijelolt_db(), 0);
    Ok(())
}

/// PicasaPy-mérés (2024-nyar és 2025-tel mappa, mindkettőben csillagos kép; a `selectStarred()`
/// paraméter nélkül hívódik, a csoportot a kijelölés vagy a mostani mappa adja):
/// - nincs kijelölés, mostani mappa az 1.: a 2. fejléc ☆ gombja az 1. mappa csillagosait jelöli ki;
/// - kijelölés a 2. mappában: az 1. fejléc ☆ gombja a 2. mappa csillagosait jelöli ki;
/// - mostani mappa a 2., nincs kijelölés: az 1. fejléc ☆ gombja a 2. mappa csillagosait jelöli ki.
#[test]
fn a_csillag_gomb_a_kijelolesi_csoport_csillagosait_jeloli_ki_nem_a_megnyomott_fejlecet(
) -> Result<(), String> {
    let tmp = IdeiglenesMappa::uj("csillag-csoport")?;
    let a0 = tmp.kep("01-elso", "a0.png")?;
    tmp.kep("01-elso", "a1.png")?;
    let a2 = tmp.kep("01-elso", "a2.png")?;
    tmp.kep("02-masodik", "b0.png")?;
    let b1 = tmp.kep("02-masodik", "b1.png")?;
    fs::write(
        tmp.0.join("01-elso/.picasa.ini"),
        "[a0.png]\nstar=yes\n[a2.png]\nstar=yes\n",
    )
    .map_err(|h| h.to_string())?;
    fs::write(tmp.0.join("02-masodik/.picasa.ini"), "[b1.png]\nstar=yes\n")
        .map_err(|h| h.to_string())?;

    let mut proba = valos_konyvtar_proba(&tmp.0, 680)?;
    billentyu(&mut proba, Key::Escape);
    assert_eq!(
        proba
            .kezelo
            .modell
            .row_data(0)
            .ok_or("nincs 0. fejléc")?
            .csillagos_db,
        2
    );
    assert_eq!(
        proba
            .kezelo
            .modell
            .row_data(2)
            .ok_or("nincs 2. fejléc")?
            .csillagos_db,
        1
    );

    // 1) nincs kijelölés: a 2. fejléc gombja is az első (mostani) mappa csillagosait jelöli ki
    csillag_nyomas(&mut proba, 2);
    assert_eq!(kijelolt_utak(&proba), vec![a0.clone(), a2.clone()]);
    assert_eq!(proba.app.get_kijelolt_db(), 2);

    // Kijelöléskor a gombsor felirata kiszélesedik (☆ (2), Mentés (2), Feltöltés (2)).
    let kijelolt_kep = rajz_puffer(&proba.ablak, 680);
    let gombsor_y = (RACS_TETEJE + 88.0 + proba.app.get_gorgetes()) as usize;
    let nem_feher_db = (RACS_BAL as usize + 60..RACS_BAL as usize + 380)
        .filter(|&x| kijelolt_kep[gombsor_y * ABLAK_SZEL + x] != Rgb8Pixel::new(255, 255, 255))
        .count();
    assert!(nem_feher_db > 100);

    // 2) kijelölés a 2. mappa b0 képén: az 1. fejléc gombja a 2. mappa csillagosait jelöli ki
    proba
        .kezelo
        .felulet_ki
        .send(FeluletiEsemeny::KepKattintas(3, false, false))
        .map_err(|h| h.to_string())?;
    proba.kezelo.utem(&proba.app);
    assert_eq!(proba.kijelolt(), vec![3]);
    csillag_nyomas(&mut proba, 0);
    assert_eq!(kijelolt_utak(&proba), vec![b1.clone()]);

    // 3) a kijelölés törlése után a mostani mappa még a 2.: az 1. fejléc gombja ugyanazt adja
    billentyu(&mut proba, Key::Escape);
    assert!(proba.kijelolt().is_empty());
    csillag_nyomas(&mut proba, 0);
    assert_eq!(kijelolt_utak(&proba), vec![b1]);
    Ok(())
}

#[test]
fn minden_nem_mukodo_fejlecgomb_halvany_a_mukodo_csillag_gomb_pedig_sotet() -> Result<(), String> {
    let tmp = IdeiglenesMappa::uj("gomb-halvany")?;
    tmp.kep("01-csillagos", "a0.png")?;
    tmp.kep("02-ures", "b0.png")?;
    fs::write(
        tmp.0.join("01-csillagos/.picasa.ini"),
        "[a0.png]\nstar=yes\n",
    )
    .map_err(|h| h.to_string())?;

    let mut proba = valos_konyvtar_proba(&tmp.0, 680)?;
    billentyu(&mut proba, Key::Escape);
    let puffer = rajz_puffer(&proba.ablak, 680);
    let masodik_teteje = fejlec_teteje(&proba, 2);
    for (fejlec, csillagos) in [(0.0, true), (masodik_teteje, false)] {
        for gomb in FEJLEC_GOMBOK {
            let (keret, belso) = gomb_merese(&puffer, fejlec, gomb);
            if csillagos && gomb.0 == "csillag" {
                // a működő gomb: teljes erősségű keret (#bbbbbb) és sötét csillag (#1c1b19)
                assert!(
                    keret <= 200 && belso <= 120,
                    "a működő ☆ gomb halvány: keret={keret}, belső={belso}"
                );
            } else {
                // a tiltott gomb 25%-os átlátszóságú: halvány keret, halvány szöveg vagy ikon
                assert!(
                    keret >= 225 && belso >= 150,
                    "a(z) {} gomb nem halvány (fejléc y={fejlec}): keret={keret}, belső={belso}",
                    gomb.0
                );
            }
        }
    }
    Ok(())
}
