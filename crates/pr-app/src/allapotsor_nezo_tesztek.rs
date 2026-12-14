//! A néző állapotsora és lapozása valódi ablak-eseményekkel.

use super::*;
use crate::munkasok::Foto;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use std::path::PathBuf;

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
    billentyu(&proba, Key::LeftArrow);
    assert_eq!(sav(&proba), mert_nezo("keptar_0_meta")?);

    billentyu(&proba, Key::Escape);
    assert!(!proba.app.get_nezo_nyitva());
    proba.kezelo.utem(&proba.app);
    assert_eq!(sav(&proba), mert_egy("felulet_0_meta")?);
    Ok(())
}

#[test]
fn a_torolt_sor_helyen_a_nezo_a_picasapy_kovetkezo_kepet_mutatja() -> Result<(), String> {
    let mut proba = proba()?;
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 4));
    assert_eq!(sav(&proba), mert_nezo("keptar_4")?);

    let mut mappak = proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
    mappak[0].fotok.remove(4);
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
fn beszuras_utan_a_nezo_szamszeru_sora_marad_es_a_sav_azt_mutatja() -> Result<(), String> {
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
    proba
        .kezelo
        .valtozasok_erkeztek(&proba.app, pr_scan::Valtozasok::default(), mappak);

    assert_eq!(
        proba.kezelo.allapot.borrow().fotok[2].ut,
        PathBuf::from("album/1.jpg")
    );
    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(2));
    assert_eq!(sav(&proba), mert_nezo("sorszam_elotet_utan")?);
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

#[test]
fn a_torolt_utolso_kep_nezoindexe_a_lista_vegen_kivul_ures_sort_ad() -> Result<(), String> {
    let mut proba = proba()?;
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 7));

    let mut mappak = proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
    mappak[1].fotok.pop();
    proba
        .kezelo
        .valtozasok_erkeztek(&proba.app, pr_scan::Valtozasok::default(), mappak);

    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(7));
    assert_eq!(sav(&proba), mert_nezo("torolt_utolso")?);
    Ok(())
}

#[test]
fn a_nezo_bezarasa_megtartja_a_tobbszoros_kijelolest() -> Result<(), String> {
    let mut proba = proba()?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(2, &[Key::Control])?;
    assert_eq!(proba.kezelo.kijeloles.kijelolt(), &[0, 2]);

    assert!(proba.kezelo.nyiss_nezot(&proba.app, 4));
    billentyu(&proba, Key::Escape);
    proba.kezelo.utem(&proba.app);

    assert_eq!(proba.kezelo.kijeloles.kijelolt(), &[0, 2]);
    Ok(())
}
