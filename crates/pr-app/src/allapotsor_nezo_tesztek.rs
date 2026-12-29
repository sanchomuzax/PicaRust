//! A néző állapotsora és lapozása valódi ablak-eseményekkel.

use super::*;
use crate::munkasok::Foto;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use std::path::PathBuf;

/// Az "album" az újabb mappa, így a rács frissítés után is a mért sorrendben áll (előbb az
/// album, utána a második mappa): azonos dátumnál a PicasaPy útvonal szerint csökkenően rendez.
fn ujabb_album(mappak: &mut [crate::munkasok::Mappa]) {
    for foto in &mut mappak[0].fotok {
        foto.mtime_ns = 3_600_000_000_000;
    }
}

fn egerrel_megnyit(proba: &mut Proba, id: usize) -> Result<(), String> {
    let (sor, oszlop, sor_magassag, sorok) = {
        let allapot = proba.kezelo.allapot.borrow();
        let sor = crate::elrendezes::foto_sora(&allapot.sorok, id)
            .ok_or_else(|| format!("a(z) {id}. képnek nincs rácssora"))?;
        let Some(crate::elrendezes::SorTipus::Kepek { elso, .. }) = allapot.sorok.get(sor) else {
            return Err(format!("a(z) {id}. kép sora nem képsor"));
        };
        (
            sor,
            id - elso,
            allapot.sor_magassag(),
            allapot.sorok.clone(),
        )
    };
    let gorgetes = crate::elrendezes::gorgetes_sorhoz(
        &sorok,
        sor,
        proba.app.get_racs_magassag(),
        sor_magassag,
    );
    proba.app.set_gorgetes(gorgetes);
    let meret = proba.app.get_cella_meret();
    let cella_szel =
        crate::elrendezes::cella_kiosztott_szelesseg(proba.app.get_racs_szelesseg(), meret);
    let hely = LogicalPosition::new(
        super::super::RACS_BAL + oszlop as f32 * cella_szel + cella_szel / 2.0,
        super::super::RACS_TETEJE
            + crate::elrendezes::sor_teteje(&sorok, sor, sor_magassag)
            + 9.0
            + meret / 2.0
            + gorgetes,
    );
    let ablak = proba.app.window();
    ablak.request_redraw();
    let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * proba.ablak.size().height as usize];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
    for _ in 0..2 {
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position: hely,
            button: PointerEventButton::Left,
        });
        ablak.dispatch_event(WindowEvent::PointerReleased {
            position: hely,
            button: PointerEventButton::Left,
        });
    }
    Ok(())
}

fn billentyu(proba: &Proba, billentyu: Key) {
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: billentyu.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: billentyu.into(),
    });
}

fn adatok_metaadatokkal() -> Result<AllapotAdatok, String> {
    let mut adatok = indexadatok()?;
    let adat = adatok
        .get_mut(std::ffi::OsStr::new("album/0.jpg"))
        .ok_or("hiányzik az első kép indexadata")?;
    adat.szelesseg = Some(320);
    adat.magassag = Some(240);
    adat.kulcsszavak = Some("csalad, nyar".to_owned());
    Ok(adatok)
}

#[test]
fn egerrel_megnyitott_nezoben_a_sav_azonnal_a_mert_kepadatokat_es_a_lapozast_mutatja(
) -> Result<(), String> {
    let mut proba = proba()?;
    proba
        .kezelo
        .allapot_adatok_erkeztek(&proba.app, Some(adatok_metaadatokkal()?), 0);

    egerrel_megnyit(&mut proba, 0)?;
    assert!(proba.app.get_nezo_nyitva());
    assert_eq!(sav(&proba), mert_nezo("keptar_0_meta")?);

    billentyu(&proba, Key::RightArrow);
    assert_eq!(sav(&proba), mert_nezo("keptar_1")?);

    billentyu(&proba, Key::Escape);
    assert!(!proba.app.get_nezo_nyitva());
    assert_eq!(sav(&proba), mert_egy("felulet_1")?);
    proba.kezelo.feluleti_esemenyek(&proba.app);
    assert_eq!(proba.kezelo.kijeloles.kijelolt(), &[1]);
    Ok(())
}

#[test]
fn az_esemenykori_frissites_megtartja_a_nezo_allapotsor_elsobbseget() -> Result<(), String> {
    let mut proba = proba()?;
    proba.app.set_kollazs_keszul(true);
    proba.app.set_nezo_rovid_allapot(true);

    egerrel_megnyit(&mut proba, 0)?;
    assert_eq!(sav(&proba), "Várakozás a kollázs elkészítésére…");

    proba.app.set_kollazs_keszul(false);
    billentyu(&proba, Key::RightArrow);
    assert_eq!(sav(&proba), mert_egy("felulet_1")?);

    proba
        .kezelo
        .szinindex_allapotsor_teszthez(&proba.app, Instant::now());
    assert_eq!(sav(&proba), "Háttérmunka folyamatban");

    billentyu(&proba, Key::RightArrow);
    assert_eq!(sav(&proba), "Háttérmunka folyamatban");

    billentyu(&proba, Key::Escape);
    egerrel_megnyit(&mut proba, 0)?;
    assert_eq!(sav(&proba), "Háttérmunka folyamatban");
    Ok(())
}

#[test]
fn lapozas_utan_az_azonnali_atmeretezes_az_uj_szoveget_rovideiti() -> Result<(), String> {
    let mut proba = proba()?;
    egerrel_megnyit(&mut proba, 0)?;
    billentyu(&proba, Key::RightArrow);
    assert_eq!(sav(&proba), mert_nezo("keptar_1")?);

    proba.ablak.set_size(slint::PhysicalSize::new(420, 680));
    proba.kezelo.sav.ujrarovidit(&proba.app);
    assert!(sav(&proba).contains("1.jpg"), "az új kép neve maradjon meg");
    assert!(
        !sav(&proba).contains("0.jpg"),
        "a korábbi kép ne térjen vissza"
    );
    Ok(())
}

#[test]
fn a_nezo_esemenye_felulirja_az_elavult_hattermunka_feliratot() -> Result<(), String> {
    let mut proba = proba()?;
    proba.kezelo.arc_szamlalo.osszes.store(5, Ordering::SeqCst);
    ket_utem(&mut proba, Instant::now());
    assert_eq!(sav(&proba), "Arcok keresése");

    egerrel_megnyit(&mut proba, 0)?;
    assert_eq!(sav(&proba), mert_nezo("keptar_0")?);
    Ok(())
}

#[test]
fn a_racsban_futo_arckereses_felirata_a_nezo_azonnali_bezarasa_utan_is_latszik(
) -> Result<(), String> {
    let mut proba = proba()?;
    proba.kezelo.arc_szamlalo.osszes.store(5, Ordering::SeqCst);
    ket_utem(&mut proba, Instant::now());
    assert_eq!(sav(&proba), "Arcok keresése");

    egerrel_megnyit(&mut proba, 0)?;
    assert_eq!(sav(&proba), mert_nezo("keptar_0")?);

    // az időzítő közben nem üt: a rácsbeli feliratot az azonnali frissítésnek kell őriznie
    billentyu(&proba, Key::Escape);
    assert!(!proba.app.get_nezo_nyitva());
    assert_eq!(sav(&proba), "Arcok keresése");
    Ok(())
}

#[test]
fn menu_es_modosito_mellett_a_nyilak_nem_lapozzak_a_nezot() -> Result<(), String> {
    let mut proba = proba()?;
    egerrel_megnyit(&mut proba, 0)?;
    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(0));

    proba.app.global::<MenuAllapot>().set_nyitott(0);
    billentyu(&proba, Key::RightArrow);
    assert_eq!(
        proba.kezelo.allapot.borrow().nezett,
        Some(0),
        "nyitott menünél"
    );
    proba.app.global::<MenuAllapot>().set_nyitott(-1);

    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::RightArrow.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::RightArrow.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
    assert_eq!(
        proba.kezelo.allapot.borrow().nezett,
        Some(0),
        "Ctrl mellett"
    );

    billentyu(&proba, Key::RightArrow);
    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(1));
    proba.app.set_nezet_menu_nyitva(true);
    billentyu(&proba, Key::LeftArrow);
    assert_eq!(
        proba.kezelo.allapot.borrow().nezett,
        Some(1),
        "nyitott nézetmenünél balra"
    );
    billentyu(&proba, Key::RightArrow);
    assert_eq!(
        proba.kezelo.allapot.borrow().nezett,
        Some(1),
        "nyitott nézetmenünél jobbra"
    );
    proba.app.set_nezet_menu_nyitva(false);
    Ok(())
}

#[test]
fn a_torolt_sor_helyen_a_nezo_a_picasapy_kovetkezo_kepet_mutatja() -> Result<(), String> {
    let mut proba = proba()?;
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 4));
    assert_eq!(sav(&proba), mert_nezo("keptar_4")?);

    let mut mappak = proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
    mappak[0].fotok.remove(4);
    ujabb_album(&mut mappak);
    proba
        .kezelo
        .valtozasok_erkeztek(&proba.app, pr_scan::Valtozasok::default(), mappak);
    assert_eq!(proba.kezelo.allapot.borrow().fotok.len(), 7);
    assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 7);
    assert_eq!(
        proba.kezelo.allapot.borrow().fotok[4].ut,
        PathBuf::from("album/5.jpg")
    );
    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(4));
    assert_eq!(sav(&proba), mert_nezo("torles_utani_keptar_4")?);

    billentyu(&proba, Key::Escape);
    assert!(!proba.app.get_nezo_nyitva());
    proba
        .kezelo
        .allapotsor_utem(&proba.app, Instant::now() + Duration::from_secs(1));
    assert_eq!(sav(&proba), mert("felulet_keptar_4_torolve")?);
    Ok(())
}

#[test]
fn beszuras_utan_a_nezo_azonosito_szerint_a_foton_marad() -> Result<(), String> {
    let mut proba = proba()?;
    egerrel_megnyit(&mut proba, 2)?;
    assert_eq!(sav(&proba), mert_nezo("keptar_2")?);

    let mut mappak = proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
    mappak[0].fotok.insert(
        0,
        Foto {
            ut: PathBuf::from("album/00.jpg"),
            meret: 1,
            mtime_ns: 0,
        },
    );
    ujabb_album(&mut mappak);
    proba
        .kezelo
        .valtozasok_erkeztek(&proba.app, pr_scan::Valtozasok::default(), mappak);

    assert_eq!(
        proba.kezelo.allapot.borrow().fotok[3].ut,
        PathBuf::from("album/2.jpg")
    );
    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(3));
    assert_eq!(sav(&proba), mert_nezo("sorszam_elotet_utan_horgony")?);
    Ok(())
}

#[test]
fn szurt_nezoben_a_picasapy_szerinti_lathato_szamlalo_jelenik_meg() -> Result<(), String> {
    let mut proba = proba()?;
    let szurt = ["album/1.jpg", "album/3.jpg", "masodik/0.jpg"]
        .into_iter()
        .map(PathBuf::from)
        .collect();
    proba.kezelo.allapot.borrow_mut().szurd(Some(szurt));

    for (id, eset) in [(1, "szurt_0"), (3, "szurt_1"), (6, "szurt_2")] {
        assert!(proba.kezelo.nyiss_nezot(&proba.app, id));
        assert_eq!(sav(&proba), mert_nezo(eset)?, "eset: {eset}");
        billentyu(&proba, Key::Escape);
        proba.kezelo.utem(&proba.app);
    }
    Ok(())
}

/// Elrejtett nézett képnél a nagy kép marad, a sáv viszont a PicasaPy `viewerInfo(currentIndex)`
/// szerint a sorszámára lépő képé, nem üres (#718).
#[test]
fn elrejtett_nezett_kepnel_a_sav_a_helyere_lepo_kepe() -> Result<(), String> {
    let mut proba = proba()?;
    egerrel_megnyit(&mut proba, 0)?;
    assert_eq!(sav(&proba), mert_nezo("keptar_0")?);

    let rejtett: std::collections::HashSet<_> = [PathBuf::from("album/0.jpg")].into();
    proba
        .kezelo
        .allapot
        .borrow_mut()
        .rejtett_adatok_beallit(rejtett.clone(), rejtett);
    proba
        .kezelo
        .allapotsor_utem(&proba.app, Instant::now() + Duration::from_secs(1));

    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(0));
    let vart = mert_nezo("keptar_1")?.replace("(8 / 2)", "(7 / 1)");
    assert_eq!(sav(&proba), vart);

    proba.app.set_nezo_rovid_allapot(true);
    proba
        .kezelo
        .allapotsor_utem(&proba.app, Instant::now() + Duration::from_secs(2));
    assert_eq!(sav(&proba), mert_egy("felulet_1")?, "rövid alak");
    Ok(())
}

#[test]
fn a_torolt_utolso_kep_nezoindexe_a_lista_vegen_kivul_ures_sort_ad() -> Result<(), String> {
    let mut proba = proba()?;
    egerrel_megnyit(&mut proba, 7)?;

    let mut mappak = proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
    mappak[1].fotok.pop();
    proba
        .kezelo
        .valtozasok_erkeztek(&proba.app, pr_scan::Valtozasok::default(), mappak);

    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(7));
    assert_eq!(sav(&proba), mert_nezo("torolt_utolso")?);
    billentyu(&proba, Key::LeftArrow);
    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(7));
    assert_eq!(sav(&proba), mert_nezo("torolt_utolso")?);
    Ok(())
}

#[test]
fn a_torolt_utolso_kep_utan_a_nezo_bezarasa_a_racs_osszesiteset_irja() -> Result<(), String> {
    let mut proba = proba()?;
    egerrel_megnyit(&mut proba, 7)?;

    let mut mappak = proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
    mappak[1].fotok.pop();
    proba
        .kezelo
        .valtozasok_erkeztek(&proba.app, pr_scan::Valtozasok::default(), mappak);
    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(7));

    // időzítőütem nélkül: a hiányzó kép helyett se maradjon üres a sáv
    billentyu(&proba, Key::Escape);
    assert!(!proba.app.get_nezo_nyitva());
    let azonnali = sav(&proba);
    assert_ne!(azonnali, "", "a rács összesítése kell, nem üres szöveg");
    proba
        .kezelo
        .allapotsor_utem(&proba.app, Instant::now() + Duration::from_secs(1));
    assert_eq!(sav(&proba), azonnali, "az időzítő is ezt írja");
    Ok(())
}

#[test]
fn lapozas_utan_a_nezo_bezarasa_a_lapozott_kepet_jeloli_ki() -> Result<(), String> {
    let mut proba = proba()?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(2, &[Key::Control])?;
    assert_eq!(proba.kezelo.kijeloles.kijelolt(), &[0, 2]);

    egerrel_megnyit(&mut proba, 3)?;
    billentyu(&proba, Key::RightArrow);
    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(4));
    billentyu(&proba, Key::Escape);
    proba.kezelo.feluleti_esemenyek(&proba.app);

    // a megnyitó dupla kattintás a 3. képet jelölte, csak a bezárás állíthatja a 4.-et
    assert_eq!(proba.kezelo.kijeloles.kijelolt(), &[4]);
    assert_eq!(sav(&proba), mert_egy("felulet_4")?);
    Ok(())
}

#[test]
fn a_nezo_bezarasa_kijeloli_a_jelenleg_nezett_kepet() -> Result<(), String> {
    let mut proba = proba()?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(2, &[Key::Control])?;
    assert_eq!(proba.kezelo.kijeloles.kijelolt(), &[0, 2]);

    egerrel_megnyit(&mut proba, 4)?;
    billentyu(&proba, Key::Escape);
    proba.kezelo.feluleti_esemenyek(&proba.app);

    assert_eq!(proba.kezelo.kijeloles.kijelolt(), &[4]);
    assert_eq!(sav(&proba), mert_egy("felulet_4")?);
    Ok(())
}

/// Amíg a szerkesztő előnézete számolódik, az állapotsor a PicasaPy munkanevét írja ki
/// (`busy_activity.py`: `picasapy-editpreview`, magyarul "Szerkesztési előnézet készítése"), a
/// PicasaPy 300 ezredmásodperces küszöbével; a kész kép után a néző sora áll vissza (#658).
#[test]
fn a_szerkesztesi_elonezet_szamolasa_alatt_az_allapotsor_jelzi_a_munkat_658() -> Result<(), String>
{
    use pr_render::reszeredmeny::Reszeredmenyek;
    use std::sync::{mpsc, Arc};

    let mut proba = proba()?;
    let (eredmeny_ki, _eredmenyek) = mpsc::channel();
    let munkas = crate::szerkeszto_munkas::SzerkesztoMunkas::indit_tarakkal(
        eredmeny_ki,
        Arc::new(Reszeredmenyek::uj(1 << 20)),
        Arc::new(Reszeredmenyek::uj(1 << 20)),
    );
    proba.kezelo.szerkeszto_munkas = Some(munkas.clone());
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 0));
    let most = Instant::now();
    utem_ekkor(&mut proba, most);
    let nezo_sora = sav(&proba);
    assert_eq!(nezo_sora, mert_nezo("keptar_0")?);

    let (feloldas_ki, feloldas_be) = mpsc::channel();
    let (elert_ki, elert_be) = mpsc::channel();
    munkas.teszt_render_kaput_beallit(feloldas_be, elert_ki);
    let kep = crate::szerkeszto::Elonezet::from(Arc::new(image::RgbImage::new(8, 8)));
    munkas.render(0, 1, kep, "Invert=1;".to_owned(), None);
    elert_be
        .recv_timeout(VARAKOZAS)
        .map_err(|hiba| format!("a render nem ért a kapuhoz: {hiba}"))?;
    utem_ekkor(&mut proba, most + Duration::from_millis(100));
    utem_ekkor(&mut proba, most + Duration::from_millis(399));
    assert_eq!(
        sav(&proba),
        nezo_sora,
        "a küszöbnél rövidebb számolás nem villan fel"
    );
    utem_ekkor(&mut proba, most + Duration::from_millis(400));
    assert_eq!(sav(&proba), "Szerkesztési előnézet készítése");

    let _ = feloldas_ki.send(());
    let hatarido = Instant::now() + VARAKOZAS;
    while munkas.render_fut() {
        if Instant::now() > hatarido {
            return Err("a számolás nem fejeződött be".to_owned());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    utem_ekkor(&mut proba, most + Duration::from_secs(2));
    assert_eq!(sav(&proba), nezo_sora, "a kész kép után a felirat eltűnik");
    Ok(())
}
