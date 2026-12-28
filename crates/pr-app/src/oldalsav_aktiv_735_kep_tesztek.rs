//! A #735 valódi indulása (háttérszálas beolvasás, valódi bélyegképek) a rácsmérés
//! mintaképtárán; az oldalsáv mappasorai a PicasaPy indulási és gyökéreltávolítás utáni képéhez
//! mérve.

use crate::elrendezes;
use crate::felulet::mappalista_felulet_tesztek::rajz;
use crate::felulet::Kezelo;
use crate::kepernyokep::racs_tesztek::{keptar_ir, TesztMappa};
use crate::mappalista_nezet::TaroltErtek;
use crate::ures_allapot::tesztek::probaablak;
use crate::AppWindow;
use image::RgbImage;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use std::io::Write as _;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

// a hasáb két mappasora (2024-nyar, 2025-tel) a PicaRust és a PicasaPy képén; a PicaRust-oldalon
// az üres albumlista 40 képpontos súgósora alatt (#967)
const PICARUST_Y: u32 = 195;
const PICASAPY_Y: u32 = 217;
const SZELESSEG: u32 = 230;
// ugyanez a két sor a 2024-nyar gyökér eltávolítása után (2023-osz, 2025-tel)
const PICARUST_UTANA_Y: u32 = 192;
const PICASAPY_UTANA_Y: u32 = 214;
const PICASAPY_ELTAVOLITAS: &str = "oldalsav-gyoker-eltavolitas-picasapy.png";
const MAGASSAG: u32 = 44;
// a rács képei a mappafejléc alatt: x, y, szélesség, magasság (mindkét képen ugyanott)
const RACS: (u32, u32, u32, u32) = (276, 225, 700, 310);
const KUSZOB: u8 = 64;

struct Indulas {
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
    kezelo: Kezelo,
    keptar: PathBuf,
    // utoljára: a mappa a próba végén törlődik
    munka: TesztMappa,
}

impl Indulas {
    fn uj(nev: &str, mentett: Option<&str>) -> Result<Self, String> {
        Self::uj_masolattal(nev, mentett, None)
    }

    /// A `masolat` (forrás, cél) képe a beolvasás előtt kerül a mintaképtárba.
    fn uj_masolattal(
        nev: &str,
        mentett: Option<&str>,
        masolat: Option<(&str, &str)>,
    ) -> Result<Self, String> {
        let munka = TesztMappa::uj(nev)?;
        let (keptar, gyorstar) = (munka.0.join("keptar"), munka.0.join("gyorstar"));
        keptar_ir(&keptar, &gyorstar)?;
        if let Some((forras, cel)) = masolat {
            let cel = keptar.join(cel);
            let mappa = cel.parent().ok_or("nincs szülőmappa")?;
            std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
            let forras = keptar.join(forras);
            std::fs::copy(&forras, &cel).map_err(|hiba| hiba.to_string())?;
            // a dátumot csak a windowsos másolás őrzi meg; friss dátummal a „Legutóbb frissítve”
            // album is megjelenne, és lejjebb tolná a mappasorokat
            let datum = std::fs::metadata(&forras)
                .and_then(|adat| adat.modified())
                .map_err(|hiba| hiba.to_string())?;
            std::fs::OpenOptions::new()
                .write(true)
                .open(&cel)
                .and_then(|fajl| fajl.set_modified(datum))
                .map_err(|hiba| hiba.to_string())?;
        }
        if let Some(mappa) = mentett {
            let ut = super::utvonal_kodol(&keptar.join(mappa).to_string_lossy());
            let parok = [(
                crate::beallitas_tar::KULCS_UTOLSO_MAPPA,
                TaroltErtek::Szoveg(ut),
            )];
            crate::beallitas_tar::kiir(&gyorstar, &parok)?;
        }
        let (ablak, app) = probaablak()?;
        crate::menusor_felulet::bekot(&app);
        let mut kezelo = Kezelo::teszt_uj_indulo_nelkul(&app, keptar.clone(), gyorstar.clone());
        kezelo.olvasd_be(&gyorstar, std::slice::from_ref(&keptar), true);
        crate::munkasok::indit_belyegkep_szalak(2, &kezelo.munkak, &kezelo.eredmeny_ki, &gyorstar);
        let mut indulas = Self {
            ablak,
            app,
            kezelo,
            keptar,
            munka,
        };
        indulas.megvar()?;
        Ok(indulas)
    }

    fn megvar(&mut self) -> Result<(), String> {
        let hatarido = Instant::now() + Duration::from_secs(60);
        let mut nyugodt = 0;
        while nyugodt < 25 {
            self.kezelo.utem(&self.app);
            slint::platform::update_timers_and_animations();
            let _ = rajz(&self.ablak);
            let kesz =
                self.kezelo.kesz_az_indulas() && !self.kezelo.allapot.borrow().belyegkepre_var();
            nyugodt = if kesz { nyugodt + 1 } else { 0 };
            if Instant::now() > hatarido {
                return Err("az indulás nem fejeződött be".to_owned());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    }

    fn aktiv(&self) -> Option<PathBuf> {
        let ok = self.kezelo.oldalsav_kezelo.borrow();
        ok.modell.aktiv_ut().map(PathBuf::from)
    }

    fn kep(&self) -> Result<RgbImage, String> {
        let meret = self.ablak.size();
        let pontok = rajz(&self.ablak);
        let nyers = pontok.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        RgbImage::from_raw(meret.width, meret.height, nyers).ok_or_else(|| "rossz méret".to_owned())
    }
}

fn picasapy_indulaskor() -> Result<RgbImage, String> {
    let ut = crate::kepernyokep::picasapy_referencia_fajl("picasapy-racs/picasapy-none.png")?;
    Ok(image::open(ut)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8())
}

fn vag(kep: &RgbImage, (x, y, szel, mag): (u32, u32, u32, u32)) -> RgbImage {
    image::imageops::crop_imm(kep, x, y, szel, mag).to_image()
}

/// A rács képterületének nyers eltérése a PicasaPy indulási képétől.
fn racs_elteres(kep: &RgbImage) -> Result<(usize, usize), String> {
    let elteres = crate::kepernyokep::kepek_osszevetese(
        &vag(kep, RACS),
        &vag(&picasapy_indulaskor()?, RACS),
        KUSZOB,
    )?;
    Ok((elteres.eltero_pixel, elteres.osszes_pixel))
}

fn meresi_sor(fajta: &str, nev: &str, terulet: &str, (eltero, osszes): (usize, usize)) {
    let sor =
        format!("{fajta}: {nev} terulet={terulet} kuszob={KUSZOB} eltero={eltero}/{osszes}\n");
    // a kapu a próba kimenetéből olvassa; írási hiba esetén a sor hiányzik, és a kapu jelzi
    let _ = std::io::stdout().write_all(sor.as_bytes());
}

#[test]
fn az_indulas_utani_racs_es_mappasorok_a_picasapyhez_merhetok_735() -> Result<(), String> {
    let indulas = Indulas::uj("indulas-735", None)?;
    assert_eq!(indulas.aktiv(), Some(indulas.keptar.join("2024-nyar")));
    let rust = indulas.kep()?;
    let racs = racs_elteres(&rust)?;
    let (x, y, szel, mag) = RACS;
    meresi_sor(
        "FELULETHUSEG",
        "indulas-racs",
        &format!("{x},{y},{szel}x{mag}"),
        racs,
    );

    let sorok = (0, PICARUST_Y, SZELESSEG, MAGASSAG);
    let rust_sorok = vag(&rust, sorok);
    let picasapy_sorok = vag(
        &picasapy_indulaskor()?,
        (0, PICASAPY_Y, SZELESSEG, MAGASSAG),
    );
    let nyers = crate::kepernyokep::kepek_osszevetese(&rust_sorok, &picasapy_sorok, KUSZOB)?;
    let terulet = format!("0,{PICARUST_Y},{SZELESSEG}x{MAGASSAG}");
    let nyers = (nyers.eltero_pixel, nyers.osszes_pixel);
    meresi_sor("FELULETHUSEG-NYERS", "indulas-mappasorok", &terulet, nyers);
    // a hasáb szövege 1 képponttal máshová raszterizálódik (#419), ezért ±1 képpontos az összevetés
    let (egyik, masik) = (
        indulas.munka.0.join("rust.png"),
        indulas.munka.0.join("py.png"),
    );
    rust_sorok.save(&egyik).map_err(|hiba| hiba.to_string())?;
    picasapy_sorok
        .save(&masik)
        .map_err(|hiba| hiba.to_string())?;
    let sor_elteres =
        crate::kepernyokep::oldalsav_olvasatlan_tesztek::elteres_ketiranyu(&egyik, &masik)?;
    meresi_sor("FELULETHUSEG", "indulas-mappasorok", &terulet, sor_elteres);
    for (nev, (eltero, osszes)) in [("rács", racs), ("mappasorok", sor_elteres)] {
        assert!(eltero * 100 <= osszes * 5, "{nev}: {eltero}/{osszes}");
    }
    Ok(())
}

#[test]
fn a_mentett_mappa_valodi_indulaskor_visszaall_735() -> Result<(), String> {
    let indulas = Indulas::uj("visszaall-735", Some("2025-tel"))?;
    let tel = indulas.keptar.join("2025-tel");
    assert_eq!(indulas.aktiv(), Some(tel.clone()));
    let vart = {
        let a = indulas.kezelo.allapot.borrow();
        let mappa = a
            .mappa_index_ut(&tel.to_string_lossy())
            .ok_or("nincs a rácsban")?;
        let sor = elrendezes::mappa_sora(&a.sorok, mappa).ok_or("nincs fejléc")?;
        let fejlec = -elrendezes::sor_teteje(&a.sorok, sor, a.sor_magassag());
        fejlec.max(indulas.app.get_racs_magassag() - a.teljes_magassag())
    };
    assert!(vart < 0.0, "a próbaképtár görgethető");
    assert_eq!(indulas.app.get_gorgetes(), vart);
    // ellenpróba: a rács mérése észreveszi, ha nem az első mappánál áll
    let (eltero, osszes) = racs_elteres(&indulas.kep()?)?;
    let (x, y, szel, mag) = RACS;
    let terulet = format!("{x},{y},{szel}x{mag}");
    meresi_sor(
        "FELULETHUSEG-ELLENPROBA",
        "indulas-masik-mappa",
        &terulet,
        (eltero, osszes),
    );
    assert!(eltero * 100 > osszes * 5, "{eltero}/{osszes}");
    Ok(())
}

/// Figyelt gyökér eltávolítása: a PicasaPy a mentett mappát állítja vissza, nem a névsor elsőjét.
#[test]
fn gyoker_eltavolitasa_utan_a_mappasorok_a_picasapyhez_merhetok_735() -> Result<(), String> {
    use crate::mappakezelo_felulet::Valtozas;
    let masolat = Some(("2025-tel/tel-1.jpg", "2023-osz/osz.jpg"));
    let mut indulas = Indulas::uj_masolattal("gyoker-735", Some("2025-tel"), masolat)?;
    let [osz, nyar, tel] = ["2023-osz", "2024-nyar", "2025-tel"]
        .map(|nev| indulas.keptar.join(nev).to_string_lossy().into_owned());
    let harom = vec![osz.clone(), nyar.clone(), tel.clone()];
    indulas.kezelo.mappakezelo_valtozas(
        &indulas.app,
        Valtozas::Beallitasok(harom.clone(), Vec::new(), harom),
    );
    // a rácsbeli fókusz a 2024-nyar mappán, a mentett a 2025-tel (PicasaPy `focusFolder`)
    indulas
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .kijelol(&indulas.app, &nyar);
    assert_eq!(indulas.aktiv(), Some(PathBuf::from(&nyar)));

    let ketto = vec![osz, tel.clone()];
    indulas.kezelo.mappakezelo_valtozas(
        &indulas.app,
        Valtozas::Beallitasok(ketto.clone(), vec![nyar], ketto),
    );
    crate::munkasok::picasa::kizaras_szalak::bevar()?;
    indulas.megvar()?;
    assert_eq!(indulas.aktiv(), Some(PathBuf::from(tel)));

    let ut = crate::kepernyokep::picasapy_referencia_fajl(PICASAPY_ELTAVOLITAS)?;
    let picasapy = image::open(ut)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let (egyik, masik) = (
        indulas.munka.0.join("rust.png"),
        indulas.munka.0.join("py.png"),
    );
    vag(&indulas.kep()?, (0, PICARUST_UTANA_Y, SZELESSEG, MAGASSAG))
        .save(&egyik)
        .map_err(|hiba| hiba.to_string())?;
    vag(&picasapy, (0, PICASAPY_UTANA_Y, SZELESSEG, MAGASSAG))
        .save(&masik)
        .map_err(|hiba| hiba.to_string())?;
    let (eltero, osszes) =
        crate::kepernyokep::oldalsav_olvasatlan_tesztek::elteres_ketiranyu(&egyik, &masik)?;
    let terulet = format!("0,{PICARUST_UTANA_Y},{SZELESSEG}x{MAGASSAG}");
    meresi_sor(
        "FELULETHUSEG",
        "gyoker-eltavolitas-mappasorok",
        &terulet,
        (eltero, osszes),
    );
    assert!(eltero * 100 <= osszes * 5, "{eltero}/{osszes}");
    Ok(())
}
