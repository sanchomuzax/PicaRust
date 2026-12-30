//! A #760 maradékának próbái: mentés a rácsban nem látható mappába, a zöld sáv, a kicsúszás
//! és a haladásjelző. A várt viselkedés a futó PicasaPy mérése
//! (`tests/mentes_760_maradek_picasapy.py`, `referencia/picasapy-mentes-760-maradek/`).

use super::*;
use crate::felulet_generalt::ProjektAllapot;
use crate::mentes_masolat::{
    bekot_mentovel, bekot_valasztoval, masolat_mentese, MentesHiba, MentesOrzo, Mento, Valaszto,
};
use std::collections::HashMap;
use std::sync::{mpsc, Arc, Mutex};

/// A haladásjelző PicasaPy-ban mért helye és mérete az 1000x680-as ablakban.
const PANEL: (u32, u32, u32, u32) = (726, 349, 250, 51);
const PANEL_KERET: [u8; 3] = [0xcd, 0xcd, 0xcd];
const PANEL_HATTER: [u8; 3] = [0xf8, 0xf8, 0xf8];
const PANEL_SAVHATTER: [u8; 3] = [0xdd, 0xdd, 0xdd];

/// A panel feliratának sötét képpontjai: a darabszám és a befoglaló (bal, fent, jobb, lent).
fn felirat_tintaja(panel: &RgbImage) -> (usize, [u32; 4]) {
    let sotet: Vec<(u32, u32)> = panel
        .enumerate_pixels()
        .filter(|(_, y, p)| (4..31).contains(y) && p.0.iter().all(|c| *c < 128))
        .map(|(x, y, _)| (x, y))
        .collect();
    let szele = |f: fn(&(u32, u32)) -> u32| {
        let ertekek = sotet.iter().map(f);
        (
            ertekek.clone().min().unwrap_or(0),
            ertekek.max().unwrap_or(0),
        )
    };
    let ((bal, jobb), (fent, lent)) = (szele(|p| p.0), szele(|p| p.1));
    (sotet.len(), [bal, fent, jobb, lent])
}

/// Hamis fájlválasztó: mindig a `cel` utat adja.
fn hamis_valaszto(cel: PathBuf) -> Valaszto {
    Arc::new(move |_: &Path| Ok(Some(cel.clone())))
}

/// Lassított mentés: a háttérszál a jelzésig vár, utána a valódi mentés fut.
fn lassu_mento() -> (Mento, mpsc::Sender<()>) {
    let (engedely_ki, engedely_be) = mpsc::channel::<()>();
    let engedely_be = Mutex::new(engedely_be);
    let mento: Mento = Arc::new(move |forras: &Path, cel: Option<&Path>| {
        if let Ok(be) = engedely_be.lock() {
            let _ = be.recv_timeout(Duration::from_secs(60));
        }
        masolat_mentese(forras, cel)
    });
    (mento, engedely_ki)
}

/// A képtár fájljai holnapi dátumúak, így a mentéssel keletkező mappa a rácsban mögéjük kerül:
/// a rács a mappalista dátum szerinti rendezését követi (#1112).
fn keptar_a_legujabb(pad: &Pad) -> Result<(), String> {
    let holnap = std::time::SystemTime::now() + Duration::from_secs(86_400);
    for nev in ["a.jpg", "b.jpg", "c.jpg"] {
        let fajl = jo(std::fs::File::options()
            .write(true)
            .open(pad.mappa.join(nev)))?;
        jo(fajl.set_modified(holnap))?;
    }
    Ok(())
}

fn szovegkent(ut: &Path) -> Result<String, String> {
    ut.to_str()
        .map(str::to_owned)
        .ok_or_else(|| "az út nem szöveg".to_string())
}

impl Pad {
    fn hamis_valasztoval(&self, cel: PathBuf) -> MentesOrzo {
        bekot_valasztoval(
            &self.proba.app,
            &self.proba.kezelo.allapot,
            hamis_valaszto(cel),
        )
    }

    /// Látszik-e a haladásjelző: a kerete, a háttere és az üres sávja a mért helyen.
    fn haladas_latszik(&self) -> bool {
        let kep = self.kep();
        let (x, y, ..) = PANEL;
        kep.get_pixel(x + 125, y).0 == PANEL_KERET
            && kep.get_pixel(x + 214, y + 12).0 == PANEL_HATTER
            && kep.get_pixel(x + 125, y + 37).0 == PANEL_SAVHATTER
    }

    /// A rács görgetése, amelynél a megadott mappa fejléce látszik legfelül.
    fn fejlec_gorgetese(&self, ut: &str) -> Option<f32> {
        let a = self.proba.kezelo.allapot.borrow();
        let mappa = a.mappa_index_ut(ut)?;
        let sor = crate::elrendezes::mappa_sora(&a.sorok, mappa)?;
        Some(crate::elrendezes::gorgetes_sorhoz(
            &a.sorok,
            sor,
            self.proba.app.get_racs_magassag(),
            a.sor_magassag(),
        ))
    }

    fn pontra_kattint(&mut self, x: u32, y: u32) {
        let _ = self.kep();
        self.proba.kattint(x as f32 + 0.5, y as f32 + 0.5, &[]);
        self.utem();
        let _ = self.kep();
    }
}

/// Az értesítő cellájának eltérése a PicasaPy képétől. A Qt és a Slint élsimítása közti
/// betűszél-képpont a menüsor próbáiban bevett maszkkal marad ki; a szöveg meglétét a tömör
/// betűképpontok száma külön védi.
fn ertesito_kepe(
    sajat: &image::RgbImage,
    minta: &image::RgbImage,
    nev: &str,
) -> Result<(), String> {
    use crate::menusor_felulet::tesztek::sajat::elsimitott_betuszel;
    use std::io::Write as _;
    const HATTER: [u8; 3] = [226, 226, 226];
    const CIM_FESTEK: [u8; 3] = [0x1c, 0x1b, 0x19];
    const TIPP_FESTEK: [u8; 3] = [0x1a, 0x0d, 0xab];
    let pont = |p: &image::Rgb<u8>| slint::Rgb8Pixel::new(p.0[0], p.0[1], p.0[2]);
    let mut maszkolt_kep = sajat.clone();
    let mut maszkolt = 0usize;
    let mut tomor = [[0usize; 2]; 2];
    for (x, y) in (21..222).flat_map(|x| (3..43).map(move |y| (x, y))) {
        let sor = usize::from(y >= 23);
        let festek = [CIM_FESTEK, TIPP_FESTEK][sor];
        let (a, b) = (*sajat.get_pixel(x, y), *minta.get_pixel(x, y));
        for (hely, szin) in [a, b].iter().enumerate() {
            let kozel = szin.0.iter().zip(festek).all(|(c, f)| c.abs_diff(f) <= 40);
            tomor[sor][hely] += usize::from(kozel);
        }
        let elter = a.0.iter().zip(b.0).any(|(c, d)| c.abs_diff(d) > 64);
        if elter && elsimitott_betuszel(pont(&a), pont(&b), HATTER, festek) {
            maszkolt_kep.put_pixel(x, y, b);
            maszkolt += 1;
        }
    }
    let nyers = crate::kepernyokep::kepek_osszevetese(sajat, minta, 64)?;
    let elteres = crate::kepernyokep::kepek_osszevetese(&maszkolt_kep, minta, 64)?;
    std::io::stdout()
        .write_all(
            format!(
                "FELULETHUSEG: kepernyofelvetel-ertesito-{nev} terulet=0,0,247x45 kuszob=64 eltero={}/{} maszkolt_pixel={maszkolt} maszk_nelkul={} tomor={tomor:?}\n",
                elteres.eltero_pixel, elteres.osszes_pixel, nyers.eltero_pixel
            )
            .as_bytes(),
        )
        .map_err(|hiba| hiba.to_string())?;
    let szoveg_jo = tomor
        .iter()
        .all(|[mienk, py]| mienk * 2 >= *py && *mienk <= py * 2);
    if elteres.eltero_arany() > 0.05 || nyers.eltero_arany() > 0.08 || !szoveg_jo {
        return Err(format!(
            "a képernyőfelvétel értesítője eltér ({nev}): {}/{}, maszk nélkül {}, tömör {tomor:?}",
            elteres.eltero_pixel, elteres.osszes_pixel, nyers.eltero_pixel
        ));
    }
    Ok(())
}

#[test]
fn kepernyofelvetel_kulso_gyoker_projektkent_latszik_es_kattintassal_megnyilik_1017(
) -> Result<(), String> {
    let mut pad = pad("kepernyofelvetel-1017", ROVID_ALBUM, &[])?;
    let adatok = pad
        .mappa
        .parent()
        .ok_or("nincs próbaadatmappa")?
        .join(format!(
            "picarust-1017-feluleti-mentes-{}",
            std::process::id()
        ));
    drop(std::fs::remove_dir_all(&adatok));
    let gyorstar = adatok.join("gyorstar");
    let celmappa = adatok.join("Képek").join("Picasa").join("Screen Captures");
    jo(std::fs::create_dir_all(&gyorstar))?;
    jo(std::fs::create_dir_all(&celmappa))?;
    let kizart = celmappa.to_string_lossy().into_owned();
    let scanlista = pr_scan::scanlist::write_scan_list(&[], std::slice::from_ref(&kizart), &[]);
    let figyelt = pr_scan::watched::write_watched_folders(&[adatok
        .join("másik mappa")
        .to_string_lossy()
        .into_owned()]);
    let arc_kizaras = pr_scan::exclude::write_exclude_folders(&[adatok
        .join("arcok")
        .to_string_lossy()
        .into_owned()]);
    jo(std::fs::write(gyorstar.join("scanlist.txt"), &scanlista))?;
    jo(std::fs::write(
        gyorstar.join("watchedfolders.txt"),
        &figyelt,
    ))?;
    jo(std::fs::write(
        gyorstar.join("frexcludefolders.txt"),
        &arc_kizaras,
    ))?;
    let kep = celmappa.join("Fullscreen capture.jpg");
    jo(mintakep(7).save(&kep))?;
    pr_ini::folder_category::set_folder_category(
        &celmappa,
        pr_ini::folder_category::PROJECTS_CATEGORY,
    )
    .map_err(|hiba| hiba.to_string())?;
    crate::munkasok::figyelt_gyokerek::kepernyofelvetel_gyoker_felvetele(&gyorstar, &celmappa)?;
    for (nev, vart) in [
        ("scanlist.txt", &scanlista),
        ("watchedfolders.txt", &figyelt),
        ("frexcludefolders.txt", &arc_kizaras),
    ] {
        assert_eq!(
            jo(std::fs::read(gyorstar.join(nev)))?,
            *vart,
            "a mentés átírta: {nev}"
        );
    }
    // A tesztfelületnek is meg kell lennie az induló index-adatának, hogy a későbbi
    // MappaLeirasok eredmény a valós indítási sorrendben frissítse a gyűjteményt.
    pad.proba
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .alkalmaz_nezet_adat(&pad.proba.app, Vec::new());
    pad.proba.kezelo.gyoker = pad.mappa.clone();
    pad.proba.kezelo.gyorstar = Some(gyorstar.clone());
    let masik_leirasa = HashMap::from([(pad.mappa.clone(), "Nyaralás".to_owned())]);
    pad.proba
        .kezelo
        .allapot
        .borrow_mut()
        .leirasok_beallit(masik_leirasa.clone());
    pad.proba
        .kezelo
        .felulet_ki
        .send(
            crate::felulet::racs_felulet::FeluletiEsemeny::MappaUjraolvasas(
                celmappa.clone(),
                crate::felulet::racs_felulet::Ujraolvasas::Kepernyofelvetel,
            ),
        )
        .map_err(|hiba| hiba.to_string())?;
    let cel = szovegkent(&celmappa)?;
    pad.var("a képernyőfelvétel Projektek sora", |pad| {
        let projektek = pad
            .proba
            .app
            .global::<ProjektAllapot>()
            .get_projekt_mappak();
        (0..projektek.row_count()).any(|sor| {
            projektek
                .row_data(sor)
                .is_some_and(|elem| elem.ut.as_str() == cel)
        }) && pad
            .proba
            .kezelo
            .allapot
            .borrow()
            .mappa_index_ut(&cel)
            .is_some()
    })?;
    assert_eq!(
        pad.proba.kezelo.allapot.borrow().leirasok(),
        &masik_leirasa,
        "a felvétel a többi mappa leírását is lecserélte"
    );
    for (nev, vart) in [
        ("scanlist.txt", &scanlista),
        ("watchedfolders.txt", &figyelt),
        ("frexcludefolders.txt", &arc_kizaras),
    ] {
        assert_eq!(
            jo(std::fs::read(gyorstar.join(nev)))?,
            *vart,
            "az indexelés átírta: {nev}"
        );
    }

    pad.allo_oraval();
    let referencia_en = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-kepernyofelvetel-1017/ertesito.png",
    )?;
    let referencia_en = jo(image::open(referencia_en))?.into_rgb8();
    let referencia_hu = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-kepernyofelvetel-1017/ertesito-hu.png",
    )?;
    let referencia_hu = jo(image::open(referencia_hu))?.into_rgb8();
    let gyoker_szoveg = szovegkent(&pad.mappa)?;
    let gyoker_index = pad
        .proba
        .kezelo
        .allapot
        .borrow()
        .mappa_index_ut(&gyoker_szoveg)
        .ok_or("a képtár főmappája hiányzik a próbából")?;
    for magassag in [675, 680, 685] {
        pad.proba
            .kezelo
            .valassz_mappat(&pad.proba.app, gyoker_index);
        pad.utem();
        pad.proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        let mut kattintas = None;
        for (nyelv, szoveg, utasitas, referencia) in [
            ("en", "Screenshot saved", "click to view", &referencia_en),
            (
                "hu",
                "A képernyőfelvétel mentése sikerült",
                "a megtekintéshez kattintson ide",
                &referencia_hu,
            ),
        ] {
            pad.proba
                .app
                .global::<HibasavAllapot>()
                .set_mentesi_cellak(slint::ModelRc::new(slint::VecModel::from(vec![
                    crate::MentesiCella {
                        azonosito: 17,
                        szoveg: szoveg.into(),
                        utasitas: utasitas.into(),
                        mappa: cel.clone().into(),
                    },
                ])));
            let cel_y = magassag - 144 + 22;
            assert!(
                pad.leptet_amig(|pad| pad.bal_szel(cel_y) == Some(0))
                    .is_some(),
                "az értesítő nem ért be {nyelv} nyelven, {magassag} px-es ablaknál"
            );
            let teljes = pad.kep();
            let (x, y) = (teljes.width() - 247, teljes.height() - 144);
            let sajat = image::imageops::crop_imm(&teljes, x, y, 247, 45).to_image();
            ertesito_kepe(&sajat, referencia, &format!("{nyelv}-{magassag}"))?;
            // ellenpróba: a tipp szövege nélküli cella nem mehet át
            let mut tipp_nelkul = sajat.clone();
            for (x, y) in (21..222).flat_map(|x| (25..42).map(move |y| (x, y))) {
                tipp_nelkul.put_pixel(x, y, image::Rgb([226, 226, 226]));
            }
            assert!(
                ertesito_kepe(&tipp_nelkul, referencia, "ellenproba").is_err(),
                "a hiányzó tipp átment a képpróbán"
            );
            kattintas = Some((x as f32 + 123.5, y as f32 + 22.5));
        }
        let (x, y) = kattintas.ok_or("az értesítő kattintási pontja hiányzik")?;
        pad.proba.kattint(x, y, &[]);
        pad.utem();
        assert_eq!(
            pad.aktiv_mappa(),
            Some(cel.clone()),
            "a kattintás nem nyitotta meg a mappát"
        );
    }
    drop(std::fs::remove_dir_all(adatok));
    Ok(())
}

#[test]
fn mentes_maskent_a_racson_kivulre_a_kattintas_a_kert_mappat_teszi_aktivva() -> Result<(), String> {
    let mut pad = pad("kivul", HOSSZU_ALBUM, &[])?;
    let kivul = pad.mappa.join("kivul");
    jo(std::fs::create_dir_all(&kivul))?;
    let _orzo = pad.hamis_valasztoval(kivul.join("a-001.jpg"));
    pad.allo_oraval();
    pad.menubol_ment("menuFileSaveAs", pad.elso, "kivul/a-001.jpg")?;
    pad.ido(700);
    let gorgetes = pad.proba.app.get_gorgetes();
    assert!(
        !pad.proba.kezelo.kijeloles.kijelolt().is_empty(),
        "nincs kijelölt kép a kattintás előtt"
    );

    pad.ertesitore_kattint();

    let kivul = szovegkent(&kivul)?;
    assert_eq!(pad.aktiv_mappa(), Some(kivul.clone()), "az aktív mappa");
    assert_eq!(pad.proba.app.get_gorgetes(), gorgetes, "a rács elgörgetett");
    assert!(
        pad.proba.kezelo.kijeloles.kijelolt().is_empty(),
        "a kijelölés megmaradt: {:?}",
        pad.proba.kezelo.kijeloles.kijelolt()
    );
    assert!(
        pad.proba
            .kezelo
            .allapot
            .borrow()
            .mappa_index_ut(&kivul)
            .is_none(),
        "a figyelt körön kívüli mappa a rácsba került"
    );
    Ok(())
}

#[test]
fn mentes_maskent_uj_almappaba_a_racs_a_megjeleno_mappara_gorget() -> Result<(), String> {
    let mut pad = pad("almappa", HOSSZU_ALBUM, &[])?;
    let uj = pad.mappa.join("uj-almappa");
    jo(std::fs::create_dir_all(&uj))?;
    let _orzo = pad.hamis_valasztoval(uj.join("a-001.jpg"));
    pad.menubol_ment("menuFileSaveAs", pad.elso, "uj-almappa/a-001.jpg")?;
    keptar_a_legujabb(&pad)?;
    let uj = szovegkent(&uj)?;

    pad.ertesitore_kattint();
    assert_eq!(pad.aktiv_mappa(), Some(uj.clone()), "a kattintás után");
    // a figyelő csak a kattintás után veszi észre az új mappát
    assert!(pad.fejlec_gorgetese(&uj).is_none(), "a mappa már a rácsban");
    pad.proba.app.set_gorgetes(0.0);
    let elozo = Mappa {
        ut: pad.mappa.clone(),
        nev: "keptar".to_string(),
        fotok: pad.proba.kezelo.allapot.borrow().fotok[pad.elso..].to_vec(),
    };
    pad.proba.kezelo.gyoker = pad.mappa.clone();
    pad.proba.kezelo.figyelot_indito_mappak = Some(vec![elozo]);

    pad.var("a rács az új mappa fejlécén", |pad| {
        pad.fejlec_gorgetese(&uj)
            .is_some_and(|cel| cel != 0.0 && pad.proba.app.get_gorgetes() == cel)
    })?;
    assert_eq!(pad.aktiv_mappa(), Some(uj), "az aktív mappa");
    Ok(())
}

#[test]
fn a_racs_masik_mappajara_lepve_a_regi_kijeloles_megszunik() -> Result<(), String> {
    let mut pad = pad("masikmappa", ROVID_ALBUM, &[])?;
    let (_, masik_ut) = pad.masik_mappa()?;
    let _orzo = pad.hamis_valasztoval(Path::new(&masik_ut).join("a-001.jpg"));
    pad.allo_oraval();
    pad.menubol_ment("menuFileSaveAs", pad.elso, "masik/a-001.jpg")?;
    pad.ido(700);
    assert_eq!(pad.proba.kezelo.kijeloles.kijelolt(), [pad.elso]);

    pad.ertesitore_kattint();

    assert_eq!(pad.aktiv_mappa(), Some(masik_ut), "az aktív mappa");
    assert!(
        pad.proba.kezelo.kijeloles.kijelolt().is_empty(),
        "a másik mappa képe kijelölve maradt: {:?}",
        pad.proba.kezelo.kijeloles.kijelolt()
    );
    Ok(())
}

#[test]
fn a_vart_mappa_megjelenese_nem_rantja_el_a_kozben_gorgetett_racsot() -> Result<(), String> {
    let mut pad = pad("gorgetve", HOSSZU_ALBUM, &[])?;
    let uj = pad.mappa.join("uj-almappa");
    jo(std::fs::create_dir_all(&uj))?;
    let _orzo = pad.hamis_valasztoval(uj.join("a-001.jpg"));
    pad.menubol_ment("menuFileSaveAs", pad.elso, "uj-almappa/a-001.jpg")?;
    keptar_a_legujabb(&pad)?;
    let uj = szovegkent(&uj)?;
    pad.ertesitore_kattint();
    assert!(pad.fejlec_gorgetese(&uj).is_none(), "a mappa már a rácsban");

    // A lista tetejére görget: a lemezen nem létező `album` a figyelőtől eltűnik, és a
    // rövidebb rács alja máshol már magától is elmozdítaná a görgetést.
    assert!(
        pad.proba.app.get_gorgetes() < 0.0,
        "a rács már a tetején áll"
    );
    for _ in 0..60 {
        if pad.gorgo(500, 200) == 0.0 {
            break;
        }
    }
    assert_eq!(
        pad.proba.app.get_gorgetes(),
        0.0,
        "a görgő nem ért a tetejére"
    );
    let elozo = Mappa {
        ut: pad.mappa.clone(),
        nev: "keptar".to_string(),
        fotok: pad.proba.kezelo.allapot.borrow().fotok[pad.elso..].to_vec(),
    };
    pad.proba.kezelo.gyoker = pad.mappa.clone();
    pad.proba.kezelo.figyelot_indito_mappak = Some(vec![elozo]);
    pad.var("az új mappa a rácsban", |pad| {
        pad.fejlec_gorgetese(&uj).is_some()
    })?;
    for _ in 0..5 {
        pad.utem();
    }
    let cel = pad.fejlec_gorgetese(&uj).ok_or("nincs új mappa")?;
    assert!(cel < 0.0, "az új mappára ugrás innen nem látszana");
    assert_eq!(pad.proba.app.get_gorgetes(), 0.0, "a rács elugrott");
    Ok(())
}

#[test]
fn a_zold_savra_kattintva_az_alatta_levo_kep_nem_lesz_kijelolve() -> Result<(), String> {
    let mut pad = pad("zoldsav", HOSSZU_ALBUM, &[])?;
    pad.allo_oraval();
    // Olyan görgetés, amelynél a zöld sáv egy pontja alatt bélyegkép van. A cella alsó fele
    // már a rács alatti sávra esik, ezért a pont a felső részén van.
    let (x, y) = (CELLA_X + 6, CELLA_Y + 9);
    let mut talalat = None;
    for lepes in 0..40u8 {
        let gorgetes = f32::from(lepes) * -20.0;
        pad.proba.app.set_gorgetes(gorgetes);
        pad.utem();
        // álló óránál két egymás utáni kattintás duplakattintás volna
        pad.lep(1000);
        pad.pontra_kattint(x, y);
        if let [kep] = pad.proba.kezelo.kijeloles.kijelolt() {
            if *kep < pad.elso {
                talalat = Some((gorgetes, *kep));
                break;
            }
        }
    }
    let (gorgetes, alatta) = talalat.ok_or("a zöld sáv alá nem került bélyegkép")?;

    pad.masolatot_ment(pad.elso, "a-001.jpg")?;
    pad.ido(700);
    pad.proba.app.set_gorgetes(gorgetes);
    pad.utem();
    assert_eq!(pad.zold_sav(0), ZOLD, "az értesítő nem látszik");
    let elotte = pad.proba.kezelo.kijeloles.kijelolt().to_vec();
    pad.pontra_kattint(x, y);
    assert_eq!(
        pad.proba.kezelo.kijeloles.kijelolt(),
        elotte.as_slice(),
        "a zöld sávon át a kattintás a rácsba ért"
    );

    // a próba nem üres: az értesítő nélkül ugyanez a pont az alatta lévő képet jelöli ki
    pad.cellara_kattint(236, 9);
    pad.ido(800);
    assert_eq!(pad.cellak(), 0);
    pad.proba.app.set_gorgetes(gorgetes);
    pad.utem();
    pad.pontra_kattint(x, y);
    assert_eq!(pad.proba.kezelo.kijeloles.kijelolt(), [alatta]);
    Ok(())
}

#[test]
fn a_kicsuszas_menet_kozben_a_cella_reszben_kint_van_es_300_ms_mulva_tunik_el() -> Result<(), String>
{
    let mut pad = pad("kicsuszas", ROVID_ALBUM, &[])?;
    pad.allo_oraval();
    pad.masolatot_ment(pad.elso, "a-001.jpg")?;
    pad.ido(700);
    let y = CELLA_Y + 22;
    assert_eq!(pad.bal_szel(y), Some(0), "a cella nincs a helyén");

    pad.cellara_kattint(236, 9);
    pad.lep(40);
    pad.utem();
    let elso = pad.bal_szel(y).ok_or("40 ms után a cella nem látszik")?;
    pad.lep(40);
    pad.utem();
    let masodik = pad.bal_szel(y).ok_or("80 ms után a cella nem látszik")?;
    assert!(
        (20..247).contains(&elso) && masodik > elso,
        "a kicsúszás nem menet közben látszik: {elso}, {masodik}"
    );
    pad.lep(180);
    pad.utem();
    assert_eq!(pad.cellak(), 1, "260 ms-nál már eltűnt a cella");
    pad.lep(80);
    pad.utem();
    assert_eq!(pad.cellak(), 0, "340 ms-nál még megvan a cella");
    Ok(())
}

#[test]
fn a_mentes_alatt_a_picasapy_haladasjelzoje_latszik() -> Result<(), String> {
    let mut pad = pad("haladas", HOSSZU_ALBUM, &[])?;
    let (mento, engedely) = lassu_mento();
    let _orzo = bekot_mentovel(
        &pad.proba.app,
        &pad.proba.kezelo.allapot,
        Arc::new(|_: &Path| Err("választó nyílt".into())),
        mento,
    );
    pad.proba.kep_kattintas(pad.elso, &[])?;
    pad.utem();
    let (x, y, szel, mag) = PANEL;
    let kivagas = |kep: &RgbImage| image::imageops::crop_imm(kep, x, y, szel, mag).to_image();
    let elotte = kivagas(&pad.kep());
    assert!(!pad.haladas_latszik(), "mentés nélkül is látszik");

    pad.menubol("menuFileSaveCopy")?;
    pad.utem();
    let sajat = kivagas(&pad.kep());
    let referencia = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-mentes-760-maradek/haladas_panel.png",
    )?;
    let referencia = jo(image::open(&referencia))?.into_rgb8();
    let elteres = crate::kepernyokep::kepek_osszevetese(&sajat, &referencia, 64)?;
    std::io::Write::write_all(
        &mut std::io::stdout(),
        format!(
            "FELULETHUSEG: mentes-haladas terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
            elteres.eltero_pixel, elteres.osszes_pixel
        )
        .as_bytes(),
    )
    .map_err(|h| h.to_string())?;
    assert!(pad.haladas_latszik(), "mentés közben nem látszik");
    // a teljes panelhez mért arány a felirat hiányát nem venné észre
    let ((sajat_db, sajat_hely), (vart_db, vart_hely)) =
        (felirat_tintaja(&sajat), felirat_tintaja(&referencia));
    assert!(
        sajat_db * 4 >= vart_db * 3 && sajat_db * 3 <= vart_db * 4,
        "a felirat tintája: {sajat_db}, a PicasaPy-ban {vart_db}"
    );
    assert!(
        sajat_hely
            .iter()
            .zip(vart_hely)
            .all(|(sajat, vart)| sajat.abs_diff(vart) <= 2),
        "a felirat helye: {sajat_hely:?}, a PicasaPy-ban {vart_hely:?}"
    );
    assert!(
        elteres.eltero_arany() <= 0.05,
        "a panel eltér a PicasaPy képétől: {}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );

    jo(engedely.send(()))?;
    let cel = pad.mappa.join("a-001.jpg");
    pad.var("a kész fájl", |_| cel.is_file())?;
    pad.var("a panel eltűnik", |pad| !pad.haladas_latszik())?;
    assert_eq!(kivagas(&pad.kep()), elotte, "a panel helyén maradt valami");
    Ok(())
}

#[test]
fn mentes_maskent_a_haladasjelzo_csak_a_valasztas_utan_latszik() -> Result<(), String> {
    let mut pad = pad("haladasvalaszt", ROVID_ALBUM, &[])?;
    let (mento, engedely) = lassu_mento();
    let (valaszt, valasztas) = mpsc::channel::<PathBuf>();
    let valasztas = Mutex::new(valasztas);
    let valaszto: Valaszto = Arc::new(move |_: &Path| {
        let be = valasztas.lock().map_err(|h| h.to_string())?;
        be.recv_timeout(Duration::from_secs(60))
            .map(Some)
            .map_err(|h| h.to_string())
    });
    let _orzo = bekot_mentovel(&pad.proba.app, &pad.proba.kezelo.allapot, valaszto, mento);
    pad.proba.kep_kattintas(pad.elso, &[])?;
    pad.utem();
    pad.menubol("menuFileSaveAs")?;
    for _ in 0..10 {
        std::thread::sleep(Duration::from_millis(40));
        pad.utem();
    }
    assert!(!pad.haladas_latszik(), "a választó mellett is látszik");

    let cel = pad.mappa.join("a-001.jpg");
    jo(valaszt.send(cel.clone()))?;
    pad.var("a panel a választás után", Pad::haladas_latszik)?;
    jo(engedely.send(()))?;
    pad.var("a kész fájl", |_| cel.is_file())?;
    pad.var("a panel eltűnik", |pad| !pad.haladas_latszik())
}

/// Hibával végződő mentés után sem maradhat kint a haladásjelző.
#[test]
fn a_mentes_hibajanal_is_eltunik_a_haladasjelzo() -> Result<(), String> {
    let mut pad = pad("haladashiba", ROVID_ALBUM, &[])?;
    let (engedely, var) = mpsc::channel::<()>();
    let var = Mutex::new(var);
    let mento: Mento = Arc::new(move |_: &Path, _: Option<&Path>| {
        if let Ok(be) = var.lock() {
            let _ = be.recv_timeout(Duration::from_secs(60));
        }
        Err(MentesHiba::Lemez)
    });
    let _orzo = bekot_mentovel(
        &pad.proba.app,
        &pad.proba.kezelo.allapot,
        Arc::new(|_: &Path| Err("választó nyílt".into())),
        mento,
    );
    pad.proba.kep_kattintas(pad.elso, &[])?;
    pad.utem();
    pad.menubol("menuFileSaveCopy")?;
    pad.utem();
    assert!(pad.haladas_latszik(), "mentés közben nem látszik");
    jo(engedely.send(()))?;
    // a hibaablak a panel fölött áll, ezért itt az állapot dönt, nem a kép
    pad.var("a panel a hiba után eltűnik", |pad| {
        let hibasav = pad.proba.app.global::<HibasavAllapot>();
        !hibasav.get_mentes_haladas()
    })
}
