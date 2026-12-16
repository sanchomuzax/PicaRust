//! Az Időrend #380-as viselkedései valódi egér- és billentyűeseményekkel: a húzás függő
//! kijelölése, az albumkártyák és a PicasaPy-val összevetett dátumsáv.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use slint::{ComponentHandle, Model};

use super::{
    albumlista, lejatszas_gomb, mappa_utja, ora, savon, Pad, Pixelek, MAGAS, MAPPAK, SZELES,
};
use crate::idorend_kartyak::tesztek::{mert, mert_kartyak, Mintakeptar};
use crate::DiavetitesAllapot;

/// A PicasaPy `pendingSliderIndex` viselkedése (`test_idorend_6902.py`): húzás közben a fejléc
/// a fogantyú kártyáját mutatja, a kártyák és a háttér a felengedésig nem mozdulnak.
#[test]
fn huzas_kozben_csak_a_fejlec_es_a_huvelyk_mozog() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    pad.kepek_megjonnek()?;
    pad.var();
    let szin_elotte = pad.fokusz_szine()?;

    pad.lenyom(savon(0.0));
    pad.mozgat(savon(1.2));
    pad.var();
    assert_eq!(pad.felulet().get_nev(), "ejszaka");
    assert_eq!(pad.felulet().get_datum(), "");
    assert_eq!(pad.felulet().get_huvelyk(), 232.0);
    assert_eq!(pad.kijelolt(), 0, "a kártyasor húzás közben elmozdult");
    assert_eq!(pad.fokusz_szine()?, szin_elotte, "a jelenet megváltozott");

    // a fogantyú az egeret követi, nem a kártya pontját
    pad.mozgat(savon(0.9));
    assert!((pad.felulet().get_huvelyk() - 207.0).abs() <= 1.0);

    // elengedés után indul a körhinta; a fejléc addig is a célt mutatja
    pad.felenged(savon(1.2));
    assert_eq!(pad.kijelolt(), 0);
    assert_eq!(pad.felulet().get_nev(), "ejszaka");
    pad.beall();
    pad.var();
    assert_eq!(pad.kijelolt(), 4);
    assert_eq!(pad.felulet().get_nev(), "ejszaka");
    assert_ne!(pad.fokusz_szine()?, szin_elotte);
    Ok(())
}

/// A PicasaPy `step()` eldobja a függő kijelölést: a felengedés utána nem ugrik.
#[test]
fn huzas_kozben_a_nyil_eldobja_a_fuggo_kijelolest() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    pad.lenyom(savon(0.0));
    pad.mozgat(savon(1.2));
    pad.proba.billentyuzik("Right")?;
    assert_eq!(pad.felulet().get_nev(), "kert", "a függő név megmaradt");
    pad.felenged(savon(1.2));
    pad.beall();
    assert_eq!(pad.kijelolt(), 1);
    assert_eq!(pad.felulet().get_nev(), "tel");
    Ok(())
}

/// A PicasaPy `closeTimeline` a `currentIndex` kártyájára lép, nem a függőre.
#[test]
fn huzas_kozben_az_esc_a_regi_kartyara_visz() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    pad.lenyom(savon(0.0));
    pad.mozgat(savon(1.2));
    pad.proba.billentyuzik("Esc")?;
    assert!(!pad.nyitva());
    assert_eq!(
        pad.forras.borrow().mutatott,
        [mappa_utja("kert").to_string_lossy().into_owned()]
    );
    Ok(())
}

/// A mintaképtár a valódi beolvasási úton, rögzített nyitási idővel.
fn mintapad(nev: &str) -> Result<(Pad, Mintakeptar), String> {
    let minta = Mintakeptar::uj(nev)?;
    let pad = Pad::mappakkal(&[])?;
    {
        let mut forras = pad.forras.borrow_mut();
        forras.sorok.clone_from(&minta.sorok);
        forras.albumok.clone_from(&minta.albumok);
        forras.most = Mintakeptar::nyitas()?;
    }
    Ok((pad, minta))
}

/// Ctrl+5 után a nyilakkal végiglépett fejlécek, a sáv pontjai, két vége és a húzás célpontjai
/// a PicasaPy futtatott kimenetét adják (`idorend_kartyak_meres.tsv`).
#[test]
fn ctrl_5_utan_a_kartyak_es_a_datumsav_a_picasapyet_adjak() -> Result<(), String> {
    let (pad, _minta) = mintapad("felulet")?;
    pad.proba.billentyuzik("Ctrl+5")?;
    assert!(pad.nyitva(), "a Ctrl+5 nem nyitotta meg");

    let vegek = mert("savvegek");
    let vegek = vegek.first().ok_or("savvegek")?;
    assert_eq!(pad.felulet().get_elso_datum(), vegek[0]);
    assert_eq!(pad.felulet().get_utolso_datum(), vegek[1]);

    let mertek = mert_kartyak()?;
    for (index, kartya) in mertek.iter().enumerate() {
        assert_eq!(
            pad.kijelolt(),
            i32::try_from(index).map_err(|h| h.to_string())?
        );
        assert_eq!(pad.felulet().get_nev(), kartya.nev);
        assert_eq!(pad.felulet().get_datum(), kartya.felirat);
        pad.lep("Right")?;
    }
    assert_eq!(pad.felulet().get_nev(), mertek[mertek.len() - 1].nev);

    let kapott: Vec<(f32, f32)> = pad
        .felulet()
        .get_pontok()
        .iter()
        .map(|pont| (pont.x, pont.y))
        .collect();
    let vart: Vec<(f32, f32)> = mert("pont")
        .iter()
        .map(|mezok| Ok((mezok[0].parse()?, mezok[1].parse()?)))
        .collect::<Result<_, std::num::ParseFloatError>>()
        .map_err(|h| h.to_string())?;
    assert_eq!(kapott, vart);

    for mezok in mert("huzas") {
        let arany: f32 = mezok[0].parse().map_err(|_| "arány")?;
        let cel: usize = mezok[1].parse().map_err(|_| "index")?;
        // a sáv két szélén belülre nyom, onnan húz a mért arányra
        pad.lenyom(savon(0.5));
        pad.mozgat(savon(arany));
        assert_eq!(pad.felulet().get_nev(), mertek[cel].nev, "arány: {arany}");
        pad.felenged(savon(arany));
        assert_eq!(pad.felulet().get_nev(), mertek[cel].nev, "arány: {arany}");
        pad.beall();
        assert_eq!(
            usize::try_from(pad.kijelolt()).ok(),
            Some(cel),
            "arány: {arany}"
        );
    }
    Ok(())
}

/// Albumkártyáról az Esc az albumot kéri, az első képével; a „Legutóbb frissítve” kártya a
/// PicasaPy szerint nem váltja át a főnézetet.
#[test]
fn albumkartyarol_az_albumot_keri_a_frissrol_nem_valt() -> Result<(), String> {
    let (pad, minta) = mintapad("kilepes")?;
    let kert = Rc::new(RefCell::new(Vec::new()));
    let jegyzet = Rc::clone(&kert);
    pad.felulet().on_album_mutatas(move |token, kep| {
        jegyzet
            .borrow_mut()
            .push((token.to_string(), kep.to_string()));
    });
    pad.proba.billentyuzik("Ctrl+5")?;
    assert_eq!(pad.felulet().get_nev(), "Nyári album");
    pad.proba.billentyuzik("Esc")?;
    let elso = minta.gyoker.join("a_nyaralas").join("n1.jpg");
    assert_eq!(
        *kert.borrow(),
        [("nyar".to_string(), elso.to_string_lossy().into_owned())]
    );
    assert!(pad.forras.borrow().mutatott.is_empty());

    kert.borrow_mut().clear();
    pad.proba.billentyuzik("Ctrl+5")?;
    for _ in 0..6 {
        pad.lep("Right")?;
    }
    assert_eq!(pad.felulet().get_nev(), "Legutóbb frissítve");
    pad.proba.billentyuzik("Esc")?;
    assert!(!pad.nyitva());
    assert!(kert.borrow().is_empty());
    assert!(pad.forras.borrow().mutatott.is_empty());
    assert!(pad.kattintott.borrow().is_empty());
    Ok(())
}

/// A „Legutóbb frissítve” kártya vetítése a PicasaPy `startTimelineSlideshow` szerint az albumra
/// vált (`selectTimelineCollection`: minden albumra `showAlbum`), a kilépő Esc kivételével.
#[test]
fn a_friss_kartya_vetitese_az_albumra_vezeto_nezetet_kerik() -> Result<(), String> {
    let (pad, _minta) = mintapad("kilepes")?;
    let kert = Rc::new(RefCell::new(Vec::new()));
    let jegyzet = Rc::clone(&kert);
    pad.felulet().on_album_mutatas(move |token, kep| {
        jegyzet
            .borrow_mut()
            .push((token.to_string(), kep.to_string()));
    });
    pad.proba.billentyuzik("Ctrl+5")?;
    for _ in 0..6 {
        pad.lep("Right")?;
    }
    assert_eq!(pad.felulet().get_nev(), "Legutóbb frissítve");
    pad.proba.billentyuzik("Space")?;
    let kert = kert.borrow();
    assert_eq!(kert.len(), 1, "a vetítés nem kérte az album nézetét");
    assert_eq!(kert[0].0, "]updated");
    Ok(())
}

/// A PicasaPy a rejtett képet a mappakártya kötegében sem mutatja (képernyőkép-összevetés).
#[test]
fn a_mappakartya_kotege_kihagyja_a_rejtett_kepet() -> Result<(), String> {
    let pad = Pad::uj()?;
    // a köteg tetején a mappa utolsó képe van, ezért azt rejtjük el
    let rejtett = mappa_utja("kert").join("2.jpg");
    pad.forras.borrow_mut().albumok =
        albumlista::osszeallit(&[], 0).rejtettekkel(HashSet::from([rejtett.clone()]));
    pad.nyitva_varva()?;
    {
        let mut allapot = pad.allapot.borrow_mut();
        let fotok = allapot.fotok.clone();
        for (id, foto) in fotok.iter().enumerate() {
            let (_, _, szin) = MAPPAK.get(id / 2).ok_or("nincs színe a képnek")?;
            // a rejtett kép saját színt kap, hogy látsszon, ha mégis a köteg tetejére kerül
            let szin = if foto.ut == rejtett {
                [90, 40, 10]
            } else {
                *szin
            };
            let pixelek = Pixelek {
                szel: 16,
                mag: 16,
                rgb: szin.repeat(16 * 16),
            };
            allapot.kep_erkezett(id, foto, Some(pixelek));
        }
    }
    pad.var();
    assert_eq!(pad.fokusz_szine()?, [30, 200, 30], "kert látható képe");
    Ok(())
}

#[test]
fn a_szokoz_es_a_lejatszas_gomb_diavetitest_indit() -> Result<(), String> {
    let pad = Pad::mappakkal_es_keppel(&MAPPAK, 6)?;
    assert!(!pad.proba.app.window().is_fullscreen());
    pad.nyitva_varva()?;

    // A Ctrl+szóköz elnyelődik, és a lapozás utána is működik.
    pad.proba.billentyuzik("Ctrl+Space")?;
    assert!(pad.nyitva());
    assert!(!pad.proba.app.global::<DiavetitesAllapot>().get_nyitva());
    pad.lep("Right")?;
    assert_eq!(pad.kijelolt(), 1);
    pad.lep("Left")?;
    assert_eq!(pad.kijelolt(), 0);

    // A lejátszás gombra kattintva főnézetre vált, kijelölést töröl, majd minden látható képpel
    // (nem csak 4-gyel) és címkártyával szünetelve indítja a diavetítést.
    pad.kattint(lejatszas_gomb());
    assert!(!pad.nyitva());
    assert!(pad.felulet().get_zarodik());
    assert_eq!(
        pad.forras.borrow().mutatott,
        vec![mappa_utja("kert").to_string_lossy().into_owned()]
    );
    assert_eq!(pad.kattintott.borrow().len(), 1);
    assert_eq!(pad.kijeloles_torlesek.get(), 1);
    assert!(pad.proba.app.window().is_fullscreen());

    {
        let dia = pad.proba.app.global::<DiavetitesAllapot>();
        assert!(dia.get_nyitva());
        assert!(!dia.get_lejatszik());
        assert!(dia.get_idorendbol());
        assert_eq!(dia.get_aktualis_index(), 0);
        assert_eq!(dia.get_darab(), 6, "minden látható kép kell, nem csak 4");
        assert_eq!(dia.get_gyujtemeny_nev(), "kert");
    }

    // Az 1 s-os záró áttűnés lefutása után a záródás törlődik.
    pad.felulet().invoke_zaras_vege();
    assert!(!pad.felulet().get_zarodik());

    // Az első szóköz felúsztatja a címkártyát a 0. kép átugrása nélkül.
    pad.proba.billentyuzik("Space")?;
    {
        let dia = pad.proba.app.global::<DiavetitesAllapot>();
        assert!(dia.get_lejatszik());
        assert!(dia.get_cimkartya_feluszas());
        assert_eq!(dia.get_aktualis_index(), 0);
    }

    // Kilépéskor visszaáll az ablak, a kijelölést nem írja át, az Időrend nem nyílik újra.
    pad.proba.billentyuzik("Esc")?;
    assert!(!pad.proba.app.global::<DiavetitesAllapot>().get_nyitva());
    assert!(!pad.nyitva());
    assert!(!pad.proba.app.window().is_fullscreen());
    assert_eq!(pad.kattintott.borrow().len(), 1);

    // Szóköz Ctrl nélkül, eleve teljes képernyőből indulva.
    pad.proba.app.window().set_fullscreen(true);
    pad.nyitva_varva()?;
    pad.proba.billentyuzik("Space")?;
    assert!(pad.proba.app.global::<DiavetitesAllapot>().get_nyitva());
    pad.proba.billentyuzik("Esc")?;
    assert!(!pad.nyitva());
    // a PicasaPy kilépéskor a teljes képernyős előzményből is ablakosat ad
    assert!(!pad.proba.app.window().is_fullscreen());
    Ok(())
}

#[test]
fn mozgas_kozben_inditva_a_regi_kartyat_vetiti() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    assert_eq!(pad.kijelolt(), 0);

    // Körhinta mozgása közben még a régi kijelölt kártyáról ("kert") vetít.
    pad.proba.billentyuzik("Right")?;
    ora::leptet(0.5);
    let _ = pad.var();
    assert_eq!(pad.kijelolt(), 0);
    pad.proba.billentyuzik("Space")?;
    {
        let dia = pad.proba.app.global::<DiavetitesAllapot>();
        assert!(dia.get_nyitva());
        assert_eq!(dia.get_gyujtemeny_nev(), "kert");
    }
    pad.proba.billentyuzik("Esc")?;

    // Dátumsáv-húzás közben is még az eredeti kijelölt kártyáról vetít.
    pad.nyitva_varva()?;
    pad.lenyom(savon(0.0));
    pad.mozgat(savon(0.95));
    assert_eq!(pad.felulet().get_nev(), "ejszaka");
    pad.proba.billentyuzik("Space")?;
    {
        let dia = pad.proba.app.global::<DiavetitesAllapot>();
        assert!(dia.get_nyitva());
        assert_eq!(dia.get_gyujtemeny_nev(), "kert");
    }
    Ok(())
}

#[test]
fn ures_kartyanal_a_szokoz_es_a_lejatszas_nem_indit() -> Result<(), String> {
    let pad = Pad::uj()?;
    // A "kert" kártya a modellben látszik, de a rácsforrásban már 0 látható képe maradt.
    let kert_ut = mappa_utja("kert").to_string_lossy().into_owned();
    let kert_idx = pad.allapot.borrow().mappa_index_ut(&kert_ut);
    if let Some(idx) = kert_idx {
        pad.allapot.borrow_mut().mappak[idx].tartomany.db = 0;
    }
    pad.nyitva_varva()?;
    pad.proba.billentyuzik("Space")?;
    assert!(pad.nyitva());
    assert!(!pad.proba.app.global::<DiavetitesAllapot>().get_nyitva());
    pad.kattint(lejatszas_gomb());
    assert!(pad.nyitva());
    assert!(!pad.proba.app.global::<DiavetitesAllapot>().get_nyitva());
    Ok(())
}

#[test]
fn a_lejatszas_gomb_kulonbozo_ablakmagassagoknal_is_talal() -> Result<(), String> {
    for magassag in [MAGAS as u32 - 5, MAGAS as u32, MAGAS as u32 + 5] {
        std::thread::spawn(move || -> Result<(), String> {
            let pad = Pad::uj()?;
            pad.proba
                .ablak
                .set_size(slint::PhysicalSize::new(SZELES as u32, magassag));
            pad.nyitva_varva()?;
            let egyseg_kor = magassag as f32 / 480.0;
            pad.kattint((SZELES as f32 / 2.0, 420.0 * egyseg_kor));
            assert!(pad.proba.app.global::<DiavetitesAllapot>().get_nyitva());
            pad.proba.billentyuzik("Esc")?;
            assert!(!pad.proba.app.global::<DiavetitesAllapot>().get_nyitva());
            Ok(())
        })
        .join()
        .map_err(|_| format!("tesztszál pánikolt {magassag} magasságnál"))??;
    }
    Ok(())
}

#[test]
fn a_rejtett_mappa_kepe_bekapcsolva_latszik_az_idorendben_es_a_kotegben() -> Result<(), String> {
    use crate::albumok_olvasas::AlbumForras;
    use crate::felulet::oldalsav_felulet::OldalsavKezelo;
    use crate::mappalista_nezet::{RendszerMappak, TaroltBeallitas};

    let alap = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("pr-539-idorend-{}", std::process::id()));
    if alap.exists() {
        std::fs::remove_dir_all(&alap).map_err(|h| h.to_string())?;
    }
    let gyoker = alap.join("keptar");
    let gyorstar = alap.join("gyorstar");
    let nyilt = gyoker.join("01-nyilt");
    let titkos = gyoker.join("02-titkos");
    std::fs::create_dir_all(&nyilt).map_err(|h| h.to_string())?;
    std::fs::create_dir_all(&titkos).map_err(|h| h.to_string())?;
    std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;

    let nyilt_a = nyilt.join("a.jpg");
    let nyilt_rejtett = nyilt.join("rejtett_kep.jpg");
    let titkos_r = titkos.join("r.jpg");
    for fajl in [&nyilt_a, &nyilt_rejtett, &titkos_r] {
        std::fs::write(fajl, b"kep").map_err(|h| h.to_string())?;
    }
    std::fs::write(
        nyilt.join(".picasa.ini"),
        "[.album:kozos]\nname=Közös\ntoken=kozos\n\
         [a.jpg]\nalbums=kozos\n\
         [rejtett_kep.jpg]\nhidden=yes\nalbums=kozos\n",
    )
    .map_err(|h| h.to_string())?;
    std::fs::write(
        titkos.join(".picasa.ini"),
        "[Picasa]\nP2category=Hidden Folders\n[r.jpg]\nalbums=kozos\n",
    )
    .map_err(|h| h.to_string())?;

    let mut mappak = pr_scan::fa_beolvas(&gyoker);
    mappak.sort_by(|a, b| a.ut.cmp(&b.ut));
    let (sorok, lista, _) = AlbumForras::uj(&gyorstar).olvas(&mappak);

    let proba = super::super::probapad::Proba::uj()?;
    let munkak = std::sync::Arc::new(crate::feladat::Sorban::uj());
    let allapot = Rc::new(RefCell::new(crate::racsmodell::Allapot::uj(
        4,
        std::sync::Arc::clone(&munkak),
    )));
    for m in &mappak {
        let db = m.fotok.len();
        allapot.borrow_mut().hozzaad(m.clone(), db);
    }
    {
        let mut a = allapot.borrow_mut();
        a.rejtett_adatok_beallit(lista.rejtettek().clone(), lista.sajat_rejtettek().clone());
        let fotok = a.fotok.clone();
        for (id, foto) in fotok.iter().enumerate() {
            let szin = if foto.ut == titkos_r {
                [30, 200, 30]
            } else if foto.ut == nyilt_rejtett {
                [220, 30, 30]
            } else {
                [20, 40, 220]
            };
            a.kep_erkezett(
                id,
                foto,
                Some(Pixelek {
                    szel: 16,
                    mag: 16,
                    rgb: szin.repeat(16 * 16),
                }),
            );
        }
    }

    let mappalista = Rc::new(slint::VecModel::default());
    let mut ok = OldalsavKezelo::uj(
        &TaroltBeallitas::default(),
        mappalista,
        RendszerMappak::default(),
        Vec::new(),
        None,
    );
    ok.alkalmaz_nezet_adat(&proba.app, sorok);
    ok.albumok.alkalmaz(&proba.app, lista.clone());
    ok.rejtett_adatok_beallit(
        &proba.app,
        lista.rejtett_mappak().clone(),
        lista.rejtettek().clone(),
    );
    let oldalsav = Rc::new(RefCell::new(ok));
    crate::idorend_felulet::bekot(&proba.app, &allapot, &oldalsav);
    let (ki, _be) = std::sync::mpsc::channel();
    let _dia = crate::diavetites_felulet::bekot(&proba.app, &allapot, Some(&oldalsav), &ki);
    let felulet = || proba.app.global::<crate::IdorendAllapot>();
    let dia = || proba.app.global::<DiavetitesAllapot>();

    // Kikapcsolva: a rejtett mappa kártyája nincs az Időrendben, és az albumban sincs benne.
    proba.billentyuzik("Ctrl+5")?;
    assert!(felulet().get_nyitva());
    let mut nevek_ki = Vec::new();
    for _ in 0..5 {
        let nev = felulet().get_nev().to_string();
        if !nevek_ki.contains(&nev) {
            nevek_ki.push(nev);
        }
        proba.billentyuzik("Right")?;
        ora::leptet(5.0);
        felulet().invoke_utem();
    }
    assert!(
        !nevek_ki.iter().any(|n| n == "02-titkos"),
        "kikapcsolva a rejtett mappa megjelent az Időrendben: {nevek_ki:?}"
    );
    proba.billentyuzik("Ctrl+5")?;
    assert!(!felulet().get_nyitva());

    // Bekapcsolva: megjelenik a rejtett mappa kártyája a kötegével és a diavetítésével,
    // az egyenként rejtett kép viszont továbbra sem látszik.
    allapot.borrow_mut().rejtettek_latszanak(true);
    oldalsav
        .borrow_mut()
        .rejtettek_latszanak(&proba.app, true);

    proba.billentyuzik("Ctrl+5")?;
    assert!(felulet().get_nyitva());
    let mut talalt_titkos = false;
    for _ in 0..8 {
        if felulet().get_nev().as_str() == "02-titkos" {
            talalt_titkos = true;
            break;
        }
        proba.billentyuzik("Right")?;
        ora::leptet(5.0);
        felulet().invoke_utem();
    }
    assert!(
        talalt_titkos,
        "bekapcsolva nem jelent meg a rejtett mappa az Időrendben"
    );
    std::thread::sleep(std::time::Duration::from_millis(120));
    let rajz = proba.rajz();
    let pont = rajz[super::FOKUSZ.1 * SZELES + super::FOKUSZ.0];
    assert_eq!(
        [pont.r, pont.g, pont.b],
        [30, 200, 30],
        "a rejtett mappa kártyájának kötege üres maradt"
    );

    proba.billentyuzik("Space")?;
    assert!(
        dia().get_nyitva(),
        "a rejtett mappa kártyájáról nem indult diavetítés"
    );
    assert_eq!(dia().get_darab(), 1);
    proba.billentyuzik("Esc")?;

    // Az albumkártyán: a.jpg + r.jpg = 2 kép (rejtett_kep.jpg nincs benne).
    proba.billentyuzik("Ctrl+5")?;
    let mut talalt_album = false;
    for _ in 0..8 {
        if felulet().get_nev().as_str() == "Közös" {
            talalt_album = true;
            break;
        }
        proba.billentyuzik("Right")?;
        ora::leptet(5.0);
        felulet().invoke_utem();
    }
    assert!(talalt_album);
    proba.billentyuzik("Space")?;
    assert!(dia().get_nyitva());
    assert_eq!(
        dia().get_darab(),
        2,
        "az albumkártya diavetítésében csak a látható és a rejtett mappa képe lehet"
    );
    proba.billentyuzik("Esc")?;

    let _ = std::fs::remove_dir_all(&alap);
    Ok(())
}
