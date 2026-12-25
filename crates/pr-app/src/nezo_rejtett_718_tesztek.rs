//! A #718 próbái: rejtett vagy kiszűrt nézett kép, elveszett felengedés, gombrajzok.
//!
//! A rejtetté váló nézett képet a futó PicasaPy-ban mértük: a nagy kép a régi marad, a
//! bélyegképsor és a nyilak a nézett kép sorszámára lépő képre támaszkodnak.

use std::path::PathBuf;

use super::kep_tesztek::{egeret_felenged, egeret_lenyom, egeret_mozgat};
use super::*;

type Sor = (i32, String, f32, f32, f32, f32);

/// A nagy kép egy belső darabja: ha a nézett kép cserélődik, ez is megváltozik.
fn nagy_kep_resz(pad: &mut FelsosavProba) -> RgbImage {
    let kep = pad.proba.rajzol();
    image::imageops::crop_imm(&kep, 420, 220, 300, 200).to_image()
}

/// A PicasaPy #627 nézőreferencia fotótartalma, kezelősáv nélkül.
fn foto_tartalom(kep: &RgbImage) -> Result<(RgbImage, (u32, u32, u32, u32)), String> {
    let (x, y, szel, magas) = (294_u32, 89_u32, 692_u32, 456_u32);
    let hatter = *kep.get_pixel(x, y + magas / 2);
    let mut oszlopok = (x..x + szel)
        .filter(|&px| (y..y + magas - 40).any(|py| *kep.get_pixel(px, py) != hatter));
    let elso = oszlopok
        .next()
        .ok_or("a képernyőképen nincs fotótartalom")?;
    let utolso = oszlopok.next_back().unwrap_or(elso);
    let festett = image::imageops::crop_imm(kep, elso, y, utolso - elso + 1, magas).to_image();
    let (festett_szel, festett_magas) = festett.dimensions();
    let x = elso + 4;
    let y = y + 4;
    let szel = festett_szel.saturating_sub(8);
    let magas = festett_magas.saturating_sub(44);
    Ok((
        image::imageops::crop_imm(&festett, 4, 4, szel, magas).to_image(),
        (x, y, szel, magas),
    ))
}

fn nagy_kep_elterese(
    pad: &mut FelsosavProba,
) -> Result<(crate::kepernyokep::KepElteres, (u32, u32, u32, u32)), String> {
    let ut = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-nezo-627/picasapy-nezo-627.png",
    )?;
    let picasapy = image::open(ut)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let picasarust = pad.proba.rajzol();
    let (picasapy_foto, terulet) = foto_tartalom(&picasapy)?;
    let (picasarust_foto, _) = foto_tartalom(&picasarust)?;
    Ok((
        crate::kepernyokep::kepek_osszevetese(&picasarust_foto, &picasapy_foto, 64)?,
        terulet,
    ))
}

/// A rejtett kép jelölése úgy, hogy a Rejtett képek pont be van kapcsolva.
fn rejtve_es_latszik(pad: &mut FelsosavProba, idk: &[usize]) {
    let utak: HashSet<PathBuf> = idk.iter().map(|&id| pad.fotok[id].ut.clone()).collect();
    {
        let mut allapot = pad.proba.kezelo.allapot.borrow_mut();
        allapot.rejtett_adatok_beallit(utak.clone(), utak);
        allapot.rejtettek_latszanak(true);
    }
    pad.proba
        .app
        .global::<crate::felulet_generalt::RejtettJelszoAllapot>()
        .set_rejtettek_latszanak(true);
    pad.proba.kezelo.modell.ujraepit();
    crate::felulet::nezo_felulet::filmszalag_frissites(&pad.proba.app, &pad.proba.kezelo.allapot);
}

/// A Nézet menü kattintható helyei; a címek csak egyszer jelentenek, ezért a jegyzék közös.
struct Menu(Rc<RefCell<Vec<Sor>>>);

impl Menu {
    fn bekot(pad: &FelsosavProba) -> Self {
        let sorok: Rc<RefCell<Vec<Sor>>> = Rc::default();
        let cel = Rc::clone(&sorok);
        let menu = pad.proba.app.global::<crate::MenuAllapot>();
        menu.on_megjelent(move |panel, _sor, felirat, _bill, x, y, szel, magas| {
            let felirat = felirat.to_string().replace('&', "");
            cel.borrow_mut().push((panel, felirat, x, y, szel, magas));
        });
        menu.set_jelentsen(true);
        Self(sorok)
    }

    fn keres(&self, cim: bool, nev: &str) -> Option<Sor> {
        let sorok = self.0.borrow();
        sorok
            .iter()
            .rev()
            .find(|sor| (sor.0 < 0) == cim && sor.1 == nev)
            .cloned()
    }

    /// A Nézet menü Rejtett képek pontja valódi egérkattintásokkal.
    fn rejtett_kepek(&self, pad: &mut FelsosavProba) -> Result<(), String> {
        pad.proba.varj("a Nézet menü címe", |_| {
            self.keres(true, "Nézet").is_some()
        })?;
        let cim = self.keres(true, "Nézet").ok_or("nincs Nézet cím")?;
        pad.proba.kattint(cim.2 + cim.4 / 2.0, cim.3 + cim.5 / 2.0);
        pad.proba.varj("a Rejtett képek menüpont", |_| {
            self.keres(false, "Rejtett képek").is_some()
        })?;
        let pont = self
            .keres(false, "Rejtett képek")
            .ok_or("nincs Rejtett képek pont")?;
        pad.proba.kattint(pont.2 + 12.0, pont.3 + pont.5 / 2.0);
        pad.proba.kezelo.utem(&pad.proba.app);
        Ok(())
    }
}

/// A két mappa az első kép sorszámai: az azonosítók 0..elso az első, a többi a második mappa.
fn ket_mappara(pad: &FelsosavProba, elso: usize) {
    let mut allapot = pad.proba.kezelo.allapot.borrow_mut();
    let mut masodik = allapot.mappak[0].clone();
    let db = allapot.mappak[0].tartomany.db;
    allapot.mappak[0].tartomany.db = elso;
    masodik.tartomany.elso = elso;
    masodik.tartomany.db = db - elso;
    allapot.mappak.push(masodik);
}

fn varj_szerkesztot(pad: &mut FelsosavProba) -> Result<(), String> {
    pad.proba.varj("a nézett kép szerkesztője", |proba| {
        proba.app.get_szerkeszto_allapot().szerkesztheto
    })
}

#[test]
fn a_menubol_elrejtett_nezett_kep_nagy_kepe_marad_a_sav_a_sorszamot_tartja() -> Result<(), String> {
    for magassag in [675_u32, 680, 685] {
        nagy_vermu_proba(move || {
        let mut pad = FelsosavProba::uj_mintafoto("718-menu-kozepen", Some(2))?;
        pad.proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        let _ = pad.proba.rajzol();
        rejtve_es_latszik(&mut pad, &[1]);
        let menu = Menu::bekot(&pad);
        pad.kovetkezo(1)?;
        varj_szerkesztot(&mut pad)?;
        let cim = pad.proba.app.get_nezo_cim();
        let sorszam = pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam();
        let nagy = nagy_kep_resz(&mut pad);
        if magassag == 680 {
            let (rontas, _) = nagy_kep_elterese(&mut pad)?;
            assert!(
                !rontas.egyezik(0.05),
                "a másik fotóval végzett képmérésnek pirosnak kell lennie"
            );
        }

        menu.rejtett_kepek(&mut pad)?;
        pad.proba.varj("a rejtett kép eltűnik a sávról", |proba| {
            let cellak = proba.app.get_nezo_filmszalag();
            (0..cellak.row_count()).all(|i| cellak.row_data(i).is_some_and(|c| c.id != 1))
        })?;

        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            Some(1),
            "a megnyitott kép ne cserélődjön le",
        );
        assert_eq!(pad.proba.app.get_nezo_cim(), cim);
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam(),
            sorszam,
            "a nagy kép ne töltődjön újra",
        );
        assert_eq!(nagy_kep_resz(&mut pad), nagy, "a nagy kép tartalma marad");
        // látható: 0, 2, 3, 4; a nézett kép 1. sorszámán a 2-es kép áll
        assert_eq!(pad.cella_idk(), vec![-1, -1, 0, 2, 3, 4, -1]);
        let kozep = pad
            .proba
            .app
            .get_nezo_filmszalag()
            .row_data(3)
            .ok_or("hiányzik a középső cella")?;
        assert!(kozep.aktualis && kozep.id == 2, "a kék keret a 2-es képen");

        // A diavetítés a sorszámra lépő képtől indul, és kilépve a nagy kép marad.
        pad.proba.kattint(451.0, 52.0);
        pad.proba.varj("a diavetítés megnyílik", |proba| {
            proba.app.global::<crate::DiavetitesAllapot>().get_nyitva()
        })?;
        assert_eq!(
            pad.proba
                .app
                .global::<crate::DiavetitesAllapot>()
                .get_aktualis_index(),
            1,
            "a második látható dia a sorszámra lépő kép",
        );
        pad.proba
            .app
            .global::<crate::DiavetitesAllapot>()
            .invoke_kilepes();
        pad.proba.varj("a diavetítés bezárul", |proba| {
            !proba.app.global::<crate::DiavetitesAllapot>().get_nyitva()
        })?;
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(1));

        // Visszakapcsolva a sáv közepén álló kép marad kiválasztva, a nagy kép is arra vált.
        menu.rejtett_kepek(&mut pad)?;
        pad.proba.varj("a rejtett kép visszatér a sávba", |proba| {
            proba
                .app
                .get_nezo_filmszalag()
                .row_data(3)
                .is_some_and(|c| c.id == 2)
        })?;
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(2));
        assert_ne!(nagy_kep_resz(&mut pad), nagy);
        if magassag == 680 {
            let (elteres, (x, y, szel, magas)) = nagy_kep_elterese(&mut pad)?;
            let sor = format!(
                "FELULETHUSEG: nezo-visszakapcsolas-minta terulet={x},{y},{szel}x{magas} kuszob=64 eltero={}/{}\n",
                elteres.eltero_pixel, elteres.osszes_pixel,
            );
            std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes())
                .map_err(|hiba| hiba.to_string())?;
            assert!(
                elteres.egyezik(0.05),
                "a visszakapcsolt nagy kép eltér a PicasaPytól: {sor}"
            );
        }

        // Újra elrejtve az előző nyíl a sorszámra lépő kép elé lép.
        menu.rejtett_kepek(&mut pad)?;
        pad.proba.kattint(513.0, 52.0);
        pad.proba.varj("az előző nyíl a 0. képre lép", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(0)
        })?;
        assert_ne!(nagy_kep_resz(&mut pad), nagy, "lapozáskor már vált a kép");
        Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn a_szurovaltas_a_filmszalag_azonositojat_orzi() -> Result<(), String> {
    for magassag in [675_u32, 680, 685] {
        nagy_vermu_proba(move || {
        let mut pad = FelsosavProba::uj("718-horgony-azonosito")?;
        pad.proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        let _ = pad.proba.rajzol();
        rejtve_es_latszik(&mut pad, &[2]);
        let menu = Menu::bekot(&pad);
        pad.kovetkezo(1)?;
        pad.kovetkezo(2)?;
        menu.rejtett_kepek(&mut pad)?;
        pad.proba.varj("a 3-as kép lesz a rejtett hely horgonya", |proba| {
            proba
                .app
                .get_nezo_filmszalag()
                .row_data(3)
                .is_some_and(|c| c.id == 3)
        })?;

        let rejtettek: HashSet<PathBuf> = [0, 2].into_iter().map(|id| pad.fotok[id].ut.clone()).collect();
        pad.proba.kezelo.allapot.borrow_mut().rejtett_adatok_beallit(
            rejtettek.clone(),
            rejtettek,
        );
        pad.proba.kezelo.modell.ujraepit();
        crate::felulet::nezo_felulet::filmszalag_frissites(
            &pad.proba.app,
            &pad.proba.kezelo.allapot,
        );
        pad.proba.varj("a korábbi fotó eltűnik a szűrőből", |proba| {
            proba.app.get_nezo_filmszalag().row_data(3).is_some_and(|c| c.id == 3)
        })?;
        assert_eq!(pad.cella_idk(), vec![-1, -1, 1, 3, 4, -1, -1]);
        menu.rejtett_kepek(&mut pad)?;
        pad.proba.varj("a sávhorgony marad a visszakapcsolt nézet", |proba| {
            proba.app.get_nezo_filmszalag().row_data(3).is_some_and(|c| c.id == 3)
                && proba.kezelo.allapot.borrow().nezett == Some(3)
        })?;
        Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn kulso_torles_utan_uj_latszo_kep_nem_nyilik_meg_magatatol() -> Result<(), String> {
    for magassag in [675_u32, 680, 685] {
        nagy_vermu_proba(move || {
        let mut pad = FelsosavProba::uj("718-torles-uj-kep")?;
        pad.proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        let _ = pad.proba.rajzol();
        rejtve_es_latszik(&mut pad, &[0, 1, 2, 4]);
        pad.kovetkezo(1)?;
        pad.kovetkezo(2)?;
        pad.kovetkezo(3)?;
        let menu = Menu::bekot(&pad);
        menu.rejtett_kepek(&mut pad)?;

        let torolt = pad.fotok[3].ut.clone();
        std::fs::remove_file(&torolt).map_err(|hiba| hiba.to_string())?;
        let mut mappak = pad.proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
        mappak[0].fotok.retain(|foto| foto.ut != torolt);
        pad.proba.kezelo.valtozasok_erkeztek(
            &pad.proba.app,
            pr_scan::Valtozasok {
                megszunt_kepek: vec![torolt],
                ..Default::default()
            },
            mappak,
        );
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, None);

        let album = pad.fotok[0]
            .ut
            .parent()
            .ok_or("a próbaképnek nincs mappája")?;
        let uj_ut = album.join("kep-9.jpg");
        foto_iras(
            &uj_ut,
            &RgbImage::from_pixel(12, 8, Rgb([120, 80, 160])),
            ImageFormat::Jpeg,
        )?;
        let uj_foto = Foto {
            meret: std::fs::metadata(&uj_ut)
                .map_err(|hiba| hiba.to_string())?
                .len(),
            ut: uj_ut.clone(),
            mtime_ns: 0,
        };
        let mut mappak = pad.proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
        mappak[0].fotok.push(uj_foto);
        pad.proba.kezelo.valtozasok_erkeztek(
            &pad.proba.app,
            pr_scan::Valtozasok {
                uj_kepek: vec![uj_ut],
                ..Default::default()
            },
            mappak,
        );
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            None,
            "a néző ne ugorjon magától az új kép végére",
        );
        Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn az_elotte_is_elrejtett_kepek_utan_a_sav_a_regi_latszo_sorszamot_tartja() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-menu-elotte-is")?;
        rejtve_es_latszik(&mut pad, &[0, 2]);
        let menu = Menu::bekot(&pad);
        pad.kovetkezo(1)?;
        pad.kovetkezo(2)?;
        menu.rejtett_kepek(&mut pad)?;
        pad.proba.varj("a rejtettek eltűnnek", |proba| {
            proba
                .app
                .get_nezo_filmszalag()
                .row_data(3)
                .is_some_and(|c| c.id == 4)
        })?;
        // látható: 1, 3, 4; a régi 2. látszó sorszámon a 4-es áll (nem a 3-as)
        assert_eq!(pad.cella_idk(), vec![-1, 1, 3, 4, -1, -1, -1]);
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(2));
        // a horgonyra kattintva a nagy kép nem vált
        pad.proba.kattint(640.0, 52.0);
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(2));
        // az előző nyíl a horgony elé lép
        pad.proba.kattint(513.0, 52.0);
        pad.proba.varj("az előző nyíl a 3. képre lép", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(3)
        })
    })
}

#[test]
fn rejtett_nezett_kepbol_kilepve_a_helyere_lepo_kep_lesz_kijelolve() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-menu-kilepes")?;
        rejtve_es_latszik(&mut pad, &[1]);
        let menu = Menu::bekot(&pad);
        pad.kovetkezo(1)?;
        varj_szerkesztot(&mut pad)?;
        menu.rejtett_kepek(&mut pad)?;
        pad.proba
            .varj("a 2-es kép a rejtett helyére lép", |proba| {
                let cella = proba.app.get_nezo_filmszalag().row_data(3);
                cella.is_some_and(|c| c.id == 2)
            })?;
        pad.proba.app.invoke_vissza();
        pad.proba.kezelo.utem(&pad.proba.app);
        assert!(!pad.proba.app.get_nezo_nyitva());
        assert_eq!(pad.proba.kezelo.kijeloles.kijelolt(), &[2]);
        Ok(())
    })
}

#[test]
fn a_mappa_vegen_elrejtett_kepnel_a_sav_a_kovetkezo_mappara_all() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-menu-mappa-vege")?;
        ket_mappara(&pad, 3);
        rejtve_es_latszik(&mut pad, &[2]);
        let menu = Menu::bekot(&pad);
        pad.kovetkezo(1)?;
        pad.kovetkezo(2)?;
        varj_szerkesztot(&mut pad)?;
        let nagy = nagy_kep_resz(&mut pad);
        menu.rejtett_kepek(&mut pad)?;
        pad.proba.varj("a sáv a második mappára áll", |proba| {
            proba
                .app
                .get_nezo_filmszalag()
                .row_data(3)
                .is_some_and(|c| c.id == 3)
        })?;
        assert_eq!(pad.cella_idk(), vec![-1, -1, -1, 3, 4, -1, -1]);
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(2));
        assert_eq!(nagy_kep_resz(&mut pad), nagy);
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezo_szomszed(-1), None);
        // a következő nyíl a horgony utánira lép
        pad.proba.kattint(767.0, 52.0);
        pad.proba.varj("a következő nyíl a 4. képre lép", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(4)
        })
    })
}

#[test]
fn az_utolso_elrejtett_kepnel_a_sav_ures_a_nagy_kep_marad() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-menu-utolso")?;
        rejtve_es_latszik(&mut pad, &[4]);
        let menu = Menu::bekot(&pad);
        for id in 1..=4 {
            pad.kovetkezo(id)?;
        }
        varj_szerkesztot(&mut pad)?;
        let nagy = nagy_kep_resz(&mut pad);
        menu.rejtett_kepek(&mut pad)?;
        pad.proba.varj("a sáv kiürül", |proba| {
            let cellak = proba.app.get_nezo_filmszalag();
            (0..cellak.row_count()).all(|i| cellak.row_data(i).is_some_and(|c| c.id < 0))
        })?;
        for x in [513.0, 767.0] {
            pad.proba.kattint(x, 52.0);
        }
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(4));
        assert_eq!(nagy_kep_resz(&mut pad), nagy);
        Ok(())
    })
}

#[test]
fn a_keresessel_kiszurt_atnevezett_kepnel_a_nezo_nem_valt_hatteresemenyre() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-atnevezes-keresesben")?;
        // a keresés találatai a mostani nevek
        let talalatok: HashSet<PathBuf> = pad.fotok.iter().map(|f| f.ut.clone()).collect();
        let szurj = |pad: &FelsosavProba| {
            let kezelo = &pad.proba.kezelo;
            kezelo.allapot.borrow_mut().szurd(Some(talalatok.clone()));
            kezelo.modell.ujraepit();
            crate::felulet::nezo_felulet::filmszalag_frissites(&pad.proba.app, &kezelo.allapot);
        };
        szurj(&pad);
        pad.kovetkezo(1)?;
        varj_szerkesztot(&mut pad)?;

        // átnevezés a nézőben, F2-vel és a párbeszéd OK gombjával
        let regi_ut = pad.fotok[1].ut.clone();
        let uj_ut = regi_ut.with_file_name("zz.jpg");
        pad.proba.billentyu(Key::F2);
        pad.proba.varj("az átnevező párbeszéd", |proba| {
            proba.app.global::<crate::AthelyezesAllapot>().get_lap()
                == crate::AthelyezesLap::Atnevezes
        })?;
        for karakter in ["z", "z"] {
            let text = slint::SharedString::from(karakter);
            let ablak = pad.proba.app.window();
            ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            ablak.dispatch_event(WindowEvent::KeyReleased { text });
        }
        // az OK csak a beért új névvel engedélyezett; előbb kattintva a lenyomás elveszne
        pad.proba.varj("az új név a mezőben", |proba| {
            let parbeszed = proba.app.global::<crate::AthelyezesAllapot>();
            parbeszed.get_atnevezes_nev() == "zz" && parbeszed.get_atnevezes_engedelyezett()
        })?;
        pad.proba.kattint(524.0, 427.0);
        pad.proba.varj("az átnevezett fájl", |_| {
            uj_ut.exists() && !regi_ut.exists()
        })?;

        // a háttérből jön a könyvtárváltozás; az új név a mappa végére rendeződik
        let mut mappak = pad.proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
        let mut foto = mappak[0].fotok.remove(1);
        foto.ut = uj_ut.clone();
        mappak[0].fotok.push(foto);
        pad.proba.kezelo.valtozasok_erkeztek(
            &pad.proba.app,
            pr_scan::Valtozasok {
                megszunt_kepek: vec![regi_ut.clone()],
                uj_kepek: vec![uj_ut.clone()],
                ..Default::default()
            },
            mappak,
        );
        let nezett_ut = |proba: &Proba| {
            let allapot = proba.kezelo.allapot.borrow();
            allapot
                .nezett
                .and_then(|id| allapot.fotok.get(id).map(|f| f.ut.clone()))
        };
        pad.proba.varj("a néző az átnevezett képen", |proba| {
            nezett_ut(proba).as_deref() == Some(uj_ut.as_path())
        })?;
        let sorszam = pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam();

        // a keresés újrafuttatása előtt bélyegkép érkezik egy szomszéd képhez
        pad.proba
            .kezelo
            .eredmeny_kuldo()
            .send(belyegkep_eredmeny(&pad, 0))
            .map_err(|hiba| hiba.to_string())?;
        pad.idofuttatas(std::time::Duration::from_millis(100));
        assert_eq!(nezett_ut(&pad.proba), Some(uj_ut.clone()));

        // a keresés újrafut: az átnevezett kép már nem találat
        szurj(&pad);
        pad.idofuttatas(std::time::Duration::from_millis(100));
        assert_eq!(
            nezett_ut(&pad.proba),
            Some(uj_ut),
            "a néző az átnevezett képen marad",
        );
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam(),
            sorszam,
            "a nagy kép ne töltődjön újra",
        );
        assert!(
            pad.cella_idk()[3] >= 0,
            "a sáv a sorszámra lépő képen áll, nem üres",
        );
        Ok(())
    })
}

/// A felengedés elvész: a lenyomott bal mellett jobb gombbal kattintva a Slint elengedi a
/// megfogást, és a mutató lecsúszva a gombról nem küld se felengedést, se megszakítást.
#[test]
fn elveszett_felengedesnel_a_nyomva_tartott_nyil_megall() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-elveszett-felengedes")?;
        let album = pad._alap.0.join("keptar/2024-nyar");
        let tovabbi = (5..20)
            .map(|id| {
                foto_iras(
                    &album.join(format!("ismetles-{id}.jpg")),
                    &RgbImage::from_pixel(12, 8, Rgb([80, 120, 160])),
                    ImageFormat::Jpeg,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        pad.proba.kezelo.allapot.borrow_mut().hozzaad(
            Mappa {
                ut: album,
                nev: "2024-nyar".to_owned(),
                fotok: tovabbi,
            },
            20,
        );
        crate::felulet::nezo_felulet::filmszalag_frissites(
            &pad.proba.app,
            &pad.proba.kezelo.allapot,
        );
        let pont = slint::LogicalPosition::new(767.0, 52.0);
        egeret_lenyom(&pad.proba, 767.0, 52.0);
        let lenyomaskor = pad.proba.kezelo.allapot.borrow().nezett;
        let ablak = pad.proba.app.window();
        for esemeny in [
            slint::platform::WindowEvent::PointerPressed {
                position: pont,
                button: slint::platform::PointerEventButton::Right,
            },
            slint::platform::WindowEvent::PointerReleased {
                position: pont,
                button: slint::platform::PointerEventButton::Right,
            },
        ] {
            ablak.dispatch_event(esemeny);
        }
        egeret_mozgat(&pad.proba, 10.0, 300.0);
        pad.idofuttatas(std::time::Duration::from_millis(900));
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            lenyomaskor,
            "elengedett gombnál az ismétlés álljon le",
        );
        egeret_felenged(&pad.proba, 10.0, 300.0);
        Ok(())
    })
}

/// A referenciakép és a felület azonos helyén vágott rész eltérése a küszöbön.
fn gomb_merese(
    kep: &RgbImage,
    nev: &str,
    (x, y, szel, magas): (u32, u32, u32, u32),
    rontott: &RgbImage,
    rontas_kuszob: u8,
    hibak: &mut Vec<String>,
) -> Result<(), String> {
    let ut = crate::kepernyokep::picasapy_referencia_fajl(&format!(
        "picasapy-nezo-felsosav-718/picasapy-nezo-{nev}.png"
    ))?;
    let py = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
    let pr = image::imageops::crop_imm(kep, x, y, szel, magas).to_image();
    let elteres = kepek_osszevetese(&pr, &py, 64)?;
    let rontas = kepek_osszevetese(rontott, &py, rontas_kuszob)?;
    let finom = kepek_osszevetese(&pr, &py, rontas_kuszob)?;
    let sorok = format!(
        "FELULETHUSEG: nezo-felsosav-{nev} terulet={x},{y},{szel}x{magas} kuszob=64 eltero={}/{}\n\
         FELULETHUSEG-ELLENPROBA: nezo-felsosav-{nev} kuszob={rontas_kuszob} eltero={} rontott={}\n",
        elteres.eltero_pixel, elteres.osszes_pixel, finom.eltero_pixel, rontas.eltero_pixel
    );
    std::io::stdout()
        .write_all(sorok.as_bytes())
        .map_err(|h| h.to_string())?;
    if elteres.eltero_arany() >= 0.05 {
        hibak.push(format!(
            "{nev}: {}/{}",
            elteres.eltero_pixel, elteres.osszes_pixel
        ));
    }
    // Az ellenpróba: az állapot nélküli (rontott) rajz messzebb van a mintától, mint a mienk.
    if rontas.eltero_pixel < finom.eltero_pixel + rontas.osszes_pixel / 20 {
        hibak.push(format!(
            "{nev}: a rontott kép nem elég piros: {} az {} mellett",
            rontas.eltero_pixel, finom.eltero_pixel
        ));
    }
    Ok(())
}

#[test]
fn a_lejatszas_es_a_letiltott_ab_aa_rajza_a_picasapy_kepehez_egyezik() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-gomb-rajzok")?;
        pad.proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, 680));
        const LEJATSZAS: (u32, u32, u32, u32) = (410, 37, 83, 29);
        const AB: (u32, u32, u32, u32) = (831, 41, 38, 22);
        const AA: (u32, u32, u32, u32) = (869, 41, 38, 22);
        let vagd = |kep: &RgbImage, (x, y, sz, m): (u32, u32, u32, u32)| {
            image::imageops::crop_imm(kep, x, y, sz, m).to_image()
        };
        let mut hibak = Vec::new();

        egeret_mozgat(&pad.proba, 10.0, 300.0);
        let nyugalom = pad.proba.rajzol();
        gomb_merese(
            &nyugalom,
            "lejatszas-nyugalom",
            LEJATSZAS,
            &RgbImage::new(LEJATSZAS.2, LEJATSZAS.3),
            64,
            &mut hibak,
        )?;

        egeret_mozgat(&pad.proba, 451.0, 52.0);
        let kep = pad.proba.rajzol();
        gomb_merese(
            &kep,
            "lejatszas-ramutatas",
            LEJATSZAS,
            &vagd(&nyugalom, LEJATSZAS),
            16,
            &mut hibak,
        )?;

        egeret_lenyom(&pad.proba, 451.0, 52.0);
        let kep = pad.proba.rajzol();
        gomb_merese(
            &kep,
            "lejatszas-lenyomas",
            LEJATSZAS,
            &vagd(&nyugalom, LEJATSZAS),
            16,
            &mut hibak,
        )?;
        egeret_mozgat(&pad.proba, 10.0, 300.0);
        egeret_felenged(&pad.proba, 10.0, 300.0);

        for (nev, hely, x) in [("nezet-ab", AB, 850.0), ("nezet-aa", AA, 888.0)] {
            gomb_merese(
                &nyugalom,
                &format!("{nev}-letiltva"),
                hely,
                &RgbImage::new(hely.2, hely.3),
                64,
                &mut hibak,
            )?;
            egeret_mozgat(&pad.proba, x, 52.0);
            let kep = pad.proba.rajzol();
            gomb_merese(
                &kep,
                &format!("{nev}-letiltva-ramutatas"),
                hely,
                &vagd(&nyugalom, hely),
                8,
                &mut hibak,
            )?;
            egeret_mozgat(&pad.proba, 10.0, 300.0);
        }
        if hibak.is_empty() {
            Ok(())
        } else {
            Err(format!("a gombok eltérnek: {}", hibak.join(", ")))
        }
    })
}
