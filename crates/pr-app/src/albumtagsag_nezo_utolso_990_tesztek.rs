//! A #990 átvételéből maradt próba: album nézetében az album utolsó vagy egyetlen képét
//! kivéve a nézőből a PicasaPy szerint a kivett kép marad látható, a filmszalag kiürül, és
//! a következő parancsnak (előző, csillag) nincs célképe.

use image::{ImageFormat, Rgb, RgbImage};
use slint::platform::Key;
use slint::Model;

use super::*;
use crate::albumlista::{self, AlbumDefinicio, AlbumFotoAdat, AlbumLista, AlbumMappaAdat};
use crate::munkasok::Eredmeny;

fn valodi_jpeg(fajlok: &[PathBuf]) -> Result<(), String> {
    for ut in fajlok {
        RgbImage::from_pixel(16, 12, Rgb([40, 120, 200]))
            .save_with_format(ut, ImageFormat::Jpeg)
            .map_err(|h| h.to_string())?;
    }
    Ok(())
}

fn album_lista(fajlok: &[PathBuf]) -> AlbumLista {
    let fotok = fajlok
        .iter()
        .enumerate()
        .map(|(i, ut)| AlbumFotoAdat {
            ut: ut.clone(),
            modositva_ns: 0,
            felvetel_mp: None,
            kezi_datum_mp: None,
            csillagos: false,
            album_tokenek: vec![TOKEN.to_owned()],
            albumorder: Some(format!("{TOKEN}:{}.0", i + 1)),
        })
        .collect();
    albumlista::osszeallit(
        &[AlbumMappaAdat {
            albumok: vec![AlbumDefinicio::uj(TOKEN, Some("Próba"))],
            fotok,
        }],
        10_000_000_000_000_000_000_000,
    )
}

fn album_megnyitasa(k: &mut Kornyezet, fajlok: &[PathBuf]) -> Result<(), String> {
    k.proba
        .kezelo
        .eredmeny_kuldo()
        .send(Eredmeny::AlbumAdat(album_lista(fajlok), None))
        .map_err(|h| h.to_string())?;
    lep(&mut k.proba);
    k.proba.app.invoke_album_valasztva(TOKEN.into());
    var(&mut k.proba, "az album megnyílik", |proba| {
        proba.app.get_aktiv_album() == TOKEN
            && proba.kezelo.allapot.borrow().fotok.len() == fajlok.len()
    })
}

fn aktiv_filmszalag_db(proba: &Proba) -> usize {
    let sav = proba.app.get_nezo_filmszalag();
    (0..sav.row_count())
        .filter_map(|i| sav.row_data(i))
        .filter(|cella| cella.id >= 0)
        .count()
}

fn kivesz_a_nezobol(k: &mut Kornyezet, id: usize) -> Result<(), String> {
    k.proba.app.invoke_kep_megnyitva(id as i32);
    var(&mut k.proba, "a megnyitott nagy kép betölt", |proba| {
        proba.app.get_nezo_nyitva() && proba.app.get_nezo_kep().to_rgb8().is_some()
    })?;
    jobb(&mut k.proba, NEZO_KOZEP);
    tetelre(&mut k.proba, "viewerMenuDelete")?;
    if k.kerdez() {
        bal(&mut k.proba, KIVETEL_GOMB);
        lep(&mut k.proba);
    }
    Ok(())
}

#[test]
fn az_album_utolso_kepenek_kivetele_a_nezobol_megtartja_a_kepet_1115() -> Result<(), String> {
    let mut k = Kornyezet::uj(None)?;
    let ket_kep = [k.fajlok[0].clone(), k.fajlok[1].clone()];
    valodi_jpeg(&ket_kep)?;
    k.ini_ir(&["a.jpg", "b.jpg"])?;
    album_megnyitasa(&mut k, &ket_kep)?;
    assert_eq!(k.proba.kezelo.allapot.borrow().fotok.len(), 2);

    kivesz_a_nezobol(&mut k, 1)?;
    var(
        &mut k.proba,
        "az utolsó kép kikerül az albumból",
        |proba| proba.kezelo.allapot.borrow().fotok.len() == 1,
    )?;

    assert!(k.proba.app.get_nezo_nyitva(), "a néző nyitva marad");
    assert!(
        k.proba.app.get_nezo_cim().ends_with("b.jpg"),
        "a néző címe a kivett utolsó kép marad: {}",
        k.proba.app.get_nezo_cim()
    );
    assert!(
        k.proba.app.get_nezo_kep().to_rgb8().is_some(),
        "a kivett utolsó kép képe nem ürülhet ki"
    );
    assert_eq!(
        aktiv_filmszalag_db(&k.proba),
        0,
        "a filmszalag kiürül az utolsó sorszám után"
    );
    {
        let allapot = k.proba.kezelo.allapot.borrow();
        assert_eq!(allapot.nezo_celkep_ut(), None, "ne legyen célkép");
        assert_eq!(allapot.nezo_szomszed(-1), None, "ne legyen előző");
        assert_eq!(allapot.nezo_szomszed(1), None, "ne legyen következő");
    }

    // a következő parancsok (Előző, Csillag) nem ugranak át a maradó a.jpg-re
    k.proba.billentyu(Key::LeftArrow);
    lep(&mut k.proba);
    assert_eq!(k.proba.kezelo.allapot.borrow().nezo_celkep_ut(), None);
    assert!(k.proba.app.get_nezo_cim().ends_with("b.jpg"));
    k.proba
        .app
        .global::<crate::felulet_generalt::KeptalcaAllapot>()
        .invoke_csillag_kapcsol();
    lep(&mut k.proba);
    // Egy utána küldött, engedélyezett írás (a megmaradt a.jpg kivétele) ugyanabban az
    // írósorban áll: amikor a lemezen látszik, a tiltott csillag is ott volna már (#1115).
    k.proba.billentyu(Key::Escape);
    lep(&mut k.proba);
    let pont = k.proba.cella_kozepe(0)?;
    jobb(&mut k.proba, pont);
    tetelre(&mut k.proba, "contextMenuRemoveFromAlbum")?;
    if k.kerdez() {
        bal(&mut k.proba, KIVETEL_GOMB);
        lep(&mut k.proba);
    }
    let kep = k.fajlok[0].clone();
    var(
        &mut k.proba,
        "az engedélyezett írás a lemezre ér",
        |_| !ini(&kep).contains("albums="),
    )?;
    let ini = k.ini();
    assert!(
        !szakasz(&ini, "a.jpg").contains("star=yes"),
        "a csillag a maradó a.jpg-re került: {ini}"
    );
    assert!(
        !ini.contains("star=yes"),
        "csillag sehova nem kerülhet: {ini}"
    );
    Ok(())
}

#[test]
fn az_album_egyetlen_kepenek_kivetele_a_nezobol_megtartja_a_kepet_1115() -> Result<(), String> {
    let mut k = Kornyezet::uj(None)?;
    let egy_kep = [k.fajlok[0].clone()];
    valodi_jpeg(&egy_kep)?;
    k.ini_ir(&["a.jpg"])?;
    album_megnyitasa(&mut k, &egy_kep)?;

    kivesz_a_nezobol(&mut k, 0)?;
    var(
        &mut k.proba,
        "az egyetlen kép kikerül az albumból",
        |proba| proba.kezelo.allapot.borrow().fotok.is_empty(),
    )?;

    assert!(k.proba.app.get_nezo_nyitva(), "a néző nyitva marad");
    assert!(
        k.proba.app.get_nezo_cim().ends_with("a.jpg"),
        "a néző címe marad: {}",
        k.proba.app.get_nezo_cim()
    );
    assert!(
        k.proba.app.get_nezo_kep().to_rgb8().is_some(),
        "a kivett kép nem ürülhet ki"
    );
    assert_eq!(aktiv_filmszalag_db(&k.proba), 0);
    assert_eq!(k.proba.kezelo.allapot.borrow().nezo_celkep_ut(), None);

    k.proba.billentyu(Key::Escape);
    lep(&mut k.proba);
    assert!(!k.proba.app.get_nezo_nyitva(), "az Escape zárja a nézőt");
    Ok(())
}
