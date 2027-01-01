use super::beallitasok_874_kornyezet::Kornyezet;
use super::beallitasok_felulet_tesztek::{
    billentyu, kattint, varj_ini_feltetelre, DialogGeometria,
};
use crate::beallitas_tar;
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::felulet_generalt::BeallitasokAllapot;
use crate::mappalista_nezet::TaroltErtek;
use crate::tipusok::{Foto, Mappa};
use pr_scan::fajltipusok::Csoport;
use slint::platform::Key;
use slint::{ComponentHandle, Model};
fn keptar(p: &mut Kornyezet) {
    let ut = p.keptar.join("vegyes");
    let fotok = ["a.jpg", "b.png", "c.gif"]
        .iter()
        .map(|nev| Foto {
            ut: ut.join(nev),
            meret: 1,
            mtime_ns: 1,
        })
        .collect();
    let mappa = Mappa {
        nev: "vegyes".to_owned(),
        fotok,
        ut,
    };
    p.kezelo.allapot.borrow_mut().hozzaad(mappa.clone(), 3);
    p.kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .alkalmaz_mappak(&p.app, &[mappa]);
    p.kezelo.modell.ujraepit();
}
fn mappa_darabok(p: &Kornyezet) -> Vec<i32> {
    p.app
        .get_mappak()
        .iter()
        .filter(|s| s.fajta == "folder")
        .map(|s| s.db)
        .collect()
}
#[test]
fn fajltipusok_ful_egerrel_szuri_a_racsot_es_a_mappalistat_1003() -> Result<(), String> {
    let mut p = Kornyezet::uj("fajltipusok")?;
    keptar(&mut p);
    assert_eq!(p.kezelo.allapot.borrow().lathato_db(), 3);
    assert_eq!(mappa_darabok(&p), [3]);
    let _ = p
        .kezelo
        .felulet_ki
        .send(FeluletiEsemeny::KepKattintas(1, false, false));
    p.porget(std::time::Duration::from_millis(50));
    assert_eq!(p.app.get_kijelolt_db(), 1);
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.ful(150.0));
    p.porget(std::time::Duration::from_millis(50));
    assert_eq!(p.app.global::<BeallitasokAllapot>().get_ful(), 2);
    kattint(&p.ablak, (393.0, 252.0));
    kattint(&p.ablak, (393.0, 230.0));
    p.porget(std::time::Duration::from_millis(50));
    {
        let b = p.app.global::<BeallitasokAllapot>();
        assert!(!b.get_p_ft_png(), "a .PNG jelölő nem kapcsolt ki");
        assert!(!b.get_p_ft_gif(), "a .GIF jelölő nem kapcsolt ki");
    }
    kattint(&p.ablak, (604.0, 362.0));
    p.porget(std::time::Duration::from_millis(50));
    assert!(p.app.global::<BeallitasokAllapot>().get_raw_nyitva());
    assert_eq!(
        p.app
            .global::<BeallitasokAllapot>()
            .get_raw_lista()
            .as_str(),
        ".3fr, .arw, .cr2, .crw, .dcr, .dng, .kdc, .mrw, .nef, .nrw, .orf, \
         .pef, .raf, .raw, .rw2, .sr2, .srf, .x3f",
        "a RAW ablak listája nem a beolvasás listája"
    ); // kívülre kattintva záródik, a mögötte lévő fül nem kapja a kattintást
    kattint(&p.ablak, geo.ful(60.0));
    p.porget(std::time::Duration::from_millis(50));
    {
        let b = p.app.global::<BeallitasokAllapot>();
        assert!(
            !b.get_raw_nyitva(),
            "a RAW ablak kívülre kattintva nem záródott"
        );
        assert_eq!(b.get_ful(), 2, "a fül kattintható volt");
        assert!(
            b.get_nyitva() && b.get_ft_png(),
            "a piszkozat elfogadás nélkül hatott"
        );
    }
    kattint(&p.ablak, (604.0, 362.0));
    p.porget(std::time::Duration::from_millis(50));
    assert!(p.app.global::<BeallitasokAllapot>().get_raw_nyitva());
    // az ablak belső részére kattintva nyitva marad (#1003)
    kattint(&p.ablak, (604.0, 262.0));
    p.porget(std::time::Duration::from_millis(50));
    assert!(
        p.app.global::<BeallitasokAllapot>().get_raw_nyitva(),
        "a belső kattintás zárt"
    );
    billentyu(&p.ablak, Key::Escape);
    p.porget(std::time::Duration::from_millis(50));
    {
        let b = p.app.global::<BeallitasokAllapot>();
        assert!(!b.get_raw_nyitva());
        assert!(b.get_nyitva(), "az Esc a Beállításokat is bezárta");
    }
    // a linken Enter nyitja a RAW ablakot, Esc zárja (#1003)
    billentyu(&p.ablak, Key::Return);
    p.porget(std::time::Duration::from_millis(50));
    assert!(
        p.app.global::<BeallitasokAllapot>().get_raw_nyitva(),
        "Enter nem nyitott"
    );
    billentyu(&p.ablak, Key::Escape);
    p.porget(std::time::Duration::from_millis(50));
    assert!(!p.app.global::<BeallitasokAllapot>().get_raw_nyitva());
    billentyu(&p.ablak, Key::Tab);
    billentyu(&p.ablak, Key::Space);
    p.porget(std::time::Duration::from_millis(50));
    assert!(!p.app.global::<BeallitasokAllapot>().get_p_ft_filmek());
    billentyu(&p.ablak, Key::Space);
    kattint(&p.ablak, (604.0, 362.0));
    p.porget(std::time::Duration::from_millis(50));
    kattint(&p.ablak, (712.0, 306.0));
    p.porget(std::time::Duration::from_millis(50));
    assert!(!p.app.global::<BeallitasokAllapot>().get_raw_nyitva());
    kattint(&p.ablak, geo.megse());
    p.porget(std::time::Duration::from_millis(50));
    assert_eq!(p.kezelo.allapot.borrow().lathato_db(), 3);
    assert_eq!(mappa_darabok(&p), [3]);
    assert_eq!(p.app.get_kijelolt_db(), 1);
    p.nyit();
    kattint(&p.ablak, geo.ful(150.0));
    p.porget(std::time::Duration::from_millis(50));
    kattint(&p.ablak, (393.0, 252.0));
    kattint(&p.ablak, (393.0, 230.0));
    // minden jelölő a saját csoportját kapcsolja ki, felcserélve is bukik (#1003)
    for y in [208.0, 274.0, 296.0, 318.0, 340.0, 362.0, 384.0, 406.0] {
        kattint(&p.ablak, (393.0, y));
        p.porget(std::time::Duration::from_millis(50));
        let b = p.app.global::<BeallitasokAllapot>();
        let sajat = match y as i32 {
            208 => !b.get_p_ft_bmp(),
            274 => !b.get_p_ft_tga(),
            296 => !b.get_p_ft_tiff(),
            318 => !b.get_p_ft_webp(),
            340 => !b.get_p_ft_psd(),
            362 => !b.get_p_ft_raw(),
            384 => !b.get_p_ft_filmek(),
            _ => !b.get_p_ft_quicktime(),
        };
        assert!(sajat, "a jelölő nem a saját csoportját kapcsolta ki: {y}");
    }
    kattint(&p.ablak, geo.ok());
    p.porget(std::time::Duration::from_millis(100));
    {
        let b = p.app.global::<BeallitasokAllapot>();
        assert!(!b.get_ft_png(), "az OK után is bekapcsolt maradt a .PNG");
        assert!(!b.get_ft_gif(), "az OK után is bekapcsolt maradt a .GIF");
        assert!(!b.get_ft_bmp() && !b.get_ft_tga() && !b.get_ft_tiff());
        assert!(!b.get_ft_webp() && !b.get_ft_psd() && !b.get_ft_raw());
        assert!(!b.get_ft_filmek() && !b.get_ft_quicktime());
    }
    assert_eq!(p.kezelo.allapot.borrow().lathato_db(), 1);
    assert_eq!(mappa_darabok(&p), [1]);
    assert_eq!(
        p.app.get_kijelolt_db(),
        0,
        "a kijelölt PNG kijelölve maradt"
    );
    varj_ini_feltetelre(&p.gyorstar, "a fájltípus mentése", |ut| {
        super::beallitas_fajltipusok::KULCSOK
            .iter()
            .all(|kulcs| beallitas_tar::ertek(ut, kulcs).as_deref() == Some("false"))
    })?; // csak a PNG visszakapcsolása: a kulcsok nem cserélődnek fel (#1003)
    p.nyit();
    kattint(&p.ablak, geo.ful(150.0));
    p.porget(std::time::Duration::from_millis(50));
    kattint(&p.ablak, (393.0, 252.0));
    kattint(&p.ablak, geo.ok());
    p.porget(std::time::Duration::from_millis(100));
    let b = p.app.global::<BeallitasokAllapot>();
    assert!(
        b.get_ft_png() && !b.get_ft_gif() && !b.get_ft_bmp(),
        "más kulcs kapcsolt vissza"
    );
    assert_eq!(p.kezelo.allapot.borrow().lathato_db(), 2);
    assert_eq!(mappa_darabok(&p), [2]);
    varj_ini_feltetelre(&p.gyorstar, "a PNG visszakapcsolása", |ut| {
        beallitas_tar::ertek(ut, super::beallitas_fajltipusok::kulcs(Csoport::Png)).as_deref()
            == Some("true")
    })?;
    Ok(())
}
#[test]
fn mentett_kikapcsolas_indulaskor_is_szuri_a_nezeteket_1003() -> Result<(), String> {
    let mut p = Kornyezet::uj("fajltipusok-indulas")?;
    beallitas_tar::kiir(
        &p.gyorstar,
        &[(
            super::beallitas_fajltipusok::kulcs(Csoport::Png),
            TaroltErtek::Logikai(false),
        )],
    )?;
    keptar(&mut p); // az induló alkalmazás útja, a Beállítások megnyitása nélkül (#1003)
    crate::felulet::racs_felulet::alkalmaz_indulo_beallitas(
        &mut p.kezelo,
        &p.app,
        crate::munkasok::InduloBeallitas {
            tarolt: beallitas_tar::beolvas(&p.gyorstar),
            ..Default::default()
        },
    );
    p.porget(std::time::Duration::from_millis(100));
    assert_eq!(p.kezelo.allapot.borrow().lathato_db(), 2);
    assert_eq!(mappa_darabok(&p), [2]);
    Ok(())
}
#[test]
fn kikapcsolt_tipus_az_albumban_idorendben_es_diavetitesben_sem_szamit_1003() -> Result<(), String>
{
    use crate::albumlista::{osszeallit, AlbumFotoAdat, AlbumMappaAdat};
    let mut p = Kornyezet::uj("fajltipusok-album")?;
    keptar(&mut p);
    let keptar_ut = p.keptar.join("vegyes");
    let foto = |nev: &str| AlbumFotoAdat {
        ut: keptar_ut.join(nev),
        modositva_ns: 1,
        felvetel_mp: None,
        kezi_datum_mp: None,
        csillagos: true,
        album_tokenek: Vec::new(),
        albumorder: None,
    };
    let lista = osszeallit(
        &[AlbumMappaAdat {
            albumok: Vec::new(),
            fotok: vec![foto("a.jpg"), foto("b.png"), foto("c.gif")],
        }],
        0,
    );
    p.kezelo.oldalsav_kezelo.borrow_mut().albumok.albumlista = lista;
    assert!(p
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .fajltipusok_beallit(vec![Csoport::Png]));
    // változatlan kapcsoló nem épít újra (#1003)
    assert!(!p
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .fajltipusok_beallit(vec![Csoport::Png]));
    {
        let oldalsav = p.kezelo.oldalsav_kezelo.borrow();
        let lista = &oldalsav.albumok.albumlista;
        // az album darabszáma és tagjai a kikapcsolt kép nélkül (#1003)
        assert_eq!(lista.tagok("]star", false).len(), 2);
        assert_eq!(lista.tagok("]star", true).len(), 3); // írásra teljes (#1003)
        assert_eq!(lista.nezeti_tagok("]star", true).len(), 2); // nézetben szűrt (#1003)
                                                                // az Időrend és a mappa-diavetítés közös kihagyási feltétele (#1003)
        assert!(lista.rejtett_idorendben(&p.keptar.join("vegyes/b.png"), false));
        assert!(!lista.rejtett_idorendben(&p.keptar.join("vegyes/a.jpg"), false));
        // az album-diavetítés képsora a tagok alapján a rejtett szűrésével áll össze (#1003)
        let diak: Vec<_> = lista
            .tagok("]star", false)
            .into_iter()
            .filter(|ut| !lista.rejtett_idorendben(ut, false))
            .collect();
        assert_eq!(
            diak,
            [p.keptar.join("vegyes/a.jpg"), p.keptar.join("vegyes/c.gif")]
        );
    }
    // albumnézet cseréjekor a kijelölés útvonal szerint követ (#1003)
    let utak = |nevek: &[&str]| nevek.iter().map(|n| keptar_ut.join(n)).collect::<Vec<_>>();
    let _ = p
        .kezelo
        .felulet_ki
        .send(FeluletiEsemeny::KepKattintas(2, false, false));
    p.porget(std::time::Duration::from_millis(50));
    assert_eq!((p.app.get_kijelolt_db(), p.app.get_fokuszalt_kep()), (1, 2));
    let _ = p
        .kezelo
        .felulet_ki
        .send(FeluletiEsemeny::FajltipusSzuresValtozott(
            None,
            utak(&["a.jpg", "b.png", "c.gif"]),
            utak(&["a.jpg", "c.gif"]),
        ));
    p.porget(std::time::Duration::from_millis(50));
    assert_eq!(
        (p.app.get_kijelolt_db(), p.app.get_fokuszalt_kep()),
        (1, 1),
        "másik kép"
    );
    // visszakapcsolás után a tagok újra teljesek (#1003)
    assert!(p
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .fajltipusok_beallit(Vec::new()));
    let oldalsav = p.kezelo.oldalsav_kezelo.borrow();
    assert_eq!(oldalsav.albumok.albumlista.tagok("]star", false).len(), 3);
    Ok(())
}
