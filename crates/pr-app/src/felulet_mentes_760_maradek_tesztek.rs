//! A #760 maradékának próbái: mentés a rácsban nem látható mappába, a zöld sáv, a kicsúszás
//! és a haladásjelző. A várt viselkedés a futó PicasaPy mérése
//! (`tests/mentes_760_maradek_picasapy.py`, `referencia/picasapy-mentes-760-maradek/`).

use super::*;
use crate::mentes_masolat::{
    bekot_mentovel, bekot_valasztoval, masolat_mentese, MentesOrzo, Mento, Valaszto,
};
use std::sync::{mpsc, Arc, Mutex};

/// A haladásjelző PicasaPy-ban mért helye és mérete az 1000x680-as ablakban.
const PANEL: (u32, u32, u32, u32) = (726, 349, 250, 51);
const PANEL_KERET: [u8; 3] = [0xcd, 0xcd, 0xcd];
const PANEL_HATTER: [u8; 3] = [0xf8, 0xf8, 0xf8];
const PANEL_SAVHATTER: [u8; 3] = [0xdd, 0xdd, 0xdd];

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
