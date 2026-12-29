//! A #362 második körének tesztjei: élő frissítés, albumválasztás szakaszos betöltés közben,
//! görgethető albumlista és a rácsban kétszer szereplő mappa.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use image::Rgb;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize};

use super::{teszt_kepet_ir, Proba, TesztMappa, OLDALSAV_TETEJE, SOR_MAGASSAG};
use crate::albumlista::{self, AlbumDefinicio, AlbumFotoAdat, AlbumLista, AlbumMappaAdat};
use crate::felulet::mappalista_felulet_tesztek::rajz;
use crate::felulet::Kezelo;
use crate::munkasok::{Eredmeny, Foto, InduloAdat, Mappa};
use crate::ures_allapot::tesztek::probaablak;
use crate::AlbumElem;

#[path = "albumok_borito_tesztek.rs"]
mod borito;

/// Jóval a minták fájlideje utáni időpont: a kitalált listában nincs "Legutóbb frissítve" sor.
const TAVOLI_JOVO_NS: u128 = 10_000_000_000_000_000_000_000;
/// Nem létező gyökér: a mappafigyelő az ilyen mappákat megtartja, tehát nem ír a próbába.
const KITALALT_GYOKER: &str = "kitalalt-keptar-362";

fn mappa(nev: &str, db: usize) -> Mappa {
    let ut = PathBuf::from(KITALALT_GYOKER).join(nev);
    let fotok = (0..db)
        .map(|k| Foto {
            ut: ut.join(format!("p{k:03}.png")),
            meret: 1,
            mtime_ns: 1,
        })
        .collect();
    Mappa {
        ut,
        nev: nev.to_owned(),
        fotok,
    }
}

/// 41 mappa, az elsőben 600 kép: a betöltés több ütem, és a nagy mappa darabokban érkezik.
fn betoltendo_mappak() -> Vec<Mappa> {
    (0..41)
        .map(|m| mappa(&format!("m{m:02}"), if m == 0 { 600 } else { 2 }))
        .collect()
}

fn foto_adat(foto: &Foto, tokenek: &[&str], sorrend: Option<&str>) -> AlbumFotoAdat {
    AlbumFotoAdat {
        ut: foto.ut.clone(),
        modositva_ns: 0,
        felvetel_mp: None,
        kezi_datum_mp: None,
        csillagos: false,
        album_tokenek: tokenek.iter().map(|t| (*t).to_owned()).collect(),
        albumorder: sorrend.map(str::to_owned),
    }
}

fn kitalalt_albumok(definiciok: &[(String, String)], fotok: Vec<AlbumFotoAdat>) -> AlbumLista {
    let albumok = definiciok
        .iter()
        .map(|(token, nev)| AlbumDefinicio::uj(token, Some(nev)))
        .collect();
    albumlista::osszeallit(&[AlbumMappaAdat { albumok, fotok }], TAVOLI_JOVO_NS)
}

fn egy_album(fotok: Vec<AlbumFotoAdat>) -> AlbumLista {
    kitalalt_albumok(&[("alb-x".to_owned(), "X".to_owned())], fotok)
}

fn album_uzenet(lista: AlbumLista) -> Eredmeny {
    Eredmeny::AlbumAdat(lista, None)
}

/// A kitalált mappák dátuma a lista sorrendjében csökken: a PicasaPy dátum szerinti rendezése
/// is ebben a sorrendben mutatja őket, egyforma dátumnál viszont útvonal szerint visszafelé (#1112).
fn lista_sorrendu_datummal(mappak: Vec<Mappa>) -> Vec<Mappa> {
    const NAP_NS: i128 = 86_400 * 1_000_000_000;
    // a lista hosszától független, hogy egy bővebb lista régi mappái változatlanok maradjanak
    let napok = (1..=100_i128).rev();
    mappak
        .into_iter()
        .zip(napok)
        .map(|(mappa, nap)| Mappa {
            fotok: mappa
                .fotok
                .into_iter()
                .map(|foto| Foto {
                    mtime_ns: nap * NAP_NS,
                    ..foto
                })
                .collect(),
            ..mappa
        })
        .collect()
}

/// Lemez nélküli próba: a háttér üzeneteit a teszt küldi, és csak egy ütem fut le.
fn kitalalt_proba(
    nev: &str,
    magassag: u32,
    mappak: Vec<Mappa>,
    albumok: AlbumLista,
) -> Result<Proba, String> {
    let mappak = lista_sorrendu_datummal(mappak);
    let alap = TesztMappa::uj(nev)?;
    let gyorstar = alap.join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, magassag));
    let mut kezelo = Kezelo::teszt_uj(
        &app,
        PathBuf::from(KITALALT_GYOKER),
        gyorstar,
        Default::default(),
        Vec::new(),
    );
    let rendezesi_sorok = crate::oldalsav::rendezesi_sorok_mappakbol(&mappak);
    let ki = kezelo.eredmeny_kuldo().clone();
    for uzenet in [
        Eredmeny::NezetAdat { rendezesi_sorok },
        album_uzenet(albumok),
        Eredmeny::Indulo(Ok(InduloAdat {
            mappak,
            arc_kesz_kulcsok: HashSet::new(),
        })),
    ] {
        ki.send(uzenet).map_err(|h| h.to_string())?;
    }
    kezelo.utem(&app);
    rajz(&ablak);
    Ok(Proba {
        ablak,
        app,
        kezelo,
        _alap: alap,
    })
}

fn betoltes_vegeig(p: &mut Proba, minden_utem_utan: impl Fn(&Proba)) -> Result<(), String> {
    for _ in 0..100 {
        if p.kezelo.kesz_az_indulas() {
            return Ok(());
        }
        p.kezelo.utem(&p.app);
        minden_utem_utan(p);
    }
    Err("a szakaszos betöltés nem ért véget".to_string())
}

/// Az első mappasor (az évszám- és gyökérsorok utáni) közepe.
fn elso_mappa_pont(p: &Proba) -> Result<(f32, f32), String> {
    let lista = p.kezelo.oldalsav_lista();
    let nev = (0..lista.row_count())
        .filter_map(|i| lista.row_data(i))
        .find(|m| m.fajta != "year" && m.fajta != "root")
        .ok_or("nincs mappasor az oldalsávban")?
        .nev;
    p.mappa_pont(&nev)
}

fn utak(mappak: &[Mappa]) -> Vec<String> {
    mappak
        .iter()
        .flat_map(|m| {
            m.fotok
                .iter()
                .filter_map(|f| Some(format!("{}/{}", m.nev, f.ut.file_name()?.to_str()?)))
        })
        .collect()
}

fn teljes_konyvtar_ellenorzese(p: &Proba, vart: &[String]) {
    assert_eq!(p.app.get_aktiv_album().as_str(), "");
    assert_eq!(p.racs_fotoutak(), vart);
    let allapot = p.kezelo.allapot.borrow();
    assert_eq!(allapot.mappak.len(), 41, "minden mappa egyszer szerepel");
    assert_eq!(allapot.fejlec_db(0), 600, "a nagy mappa fejlécszáma");
    assert_eq!(allapot.fejlec_db(40), 2);
}

fn albumtagok(mappak: &[Mappa]) -> Vec<AlbumFotoAdat> {
    [
        &mappak[0].fotok[3],
        &mappak[0].fotok[500],
        &mappak[40].fotok[1],
    ]
    .into_iter()
    .map(|foto| foto_adat(foto, &["alb-x"], None))
    .collect()
}

fn nezo_billentyu(p: &mut Proba, billentyu: Key) {
    let ablak = p.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: billentyu.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: billentyu.into(),
    });
    p.kezelo.utem(&p.app);
}

fn nezo_szomszedot_ellenoriz(p: &mut Proba, index: usize, billentyu: Key, vart: usize) {
    assert!(p.kezelo.nyiss_nezot(&p.app, index));
    let (modell_cel, tartomanyok) = {
        let allapot = p.kezelo.allapot.borrow();
        let irany = if billentyu == Key::LeftArrow { -1 } else { 1 };
        let cel = allapot.nezo_szomszed(irany);
        let tartomanyok = allapot
            .mappak
            .iter()
            .map(|mappa| (mappa.tartomany.elso, mappa.tartomany.db))
            .collect::<Vec<_>>();
        (cel, tartomanyok)
    };
    nezo_billentyu(p, billentyu);
    assert_eq!(
        p.kezelo.allapot.borrow().nezett,
        Some(vart),
        "kezdő kép: {index}, billentyű: {billentyu:?}, modell cél: {modell_cel:?}, mappatartományok: {tartomanyok:?}"
    );
    p.app.invoke_vissza();
}

#[test]
fn a_nezo_nyilai_konyvtarban_es_valodi_albumnezetben_a_mappahataron_megallnak() -> Result<(), String>
{
    let mappak = vec![mappa("elso", 3), mappa("masodik", 2)];
    let tagok = [
        (&mappak[0].fotok[0], "1.0"),
        (&mappak[0].fotok[1], "2.0"),
        (&mappak[1].fotok[0], "3.0"),
        (&mappak[1].fotok[1], "4.0"),
    ]
    .into_iter()
    .map(|(foto, hely)| foto_adat(foto, &["alb-x"], Some(&format!("alb-x:{hely}"))))
    .collect();
    let mut p = kitalalt_proba("nezo-mappahatar", 680, mappak, egy_album(tagok))?;
    betoltes_vegeig(&mut p, |_| {})?;

    for (index, billentyu, vart) in [
        (0, Key::LeftArrow, 0),
        (2, Key::RightArrow, 2),
        (3, Key::LeftArrow, 3),
        (4, Key::RightArrow, 4),
        (0, Key::RightArrow, 1),
        (4, Key::LeftArrow, 3),
    ] {
        nezo_szomszedot_ellenoriz(&mut p, index, billentyu, vart);
    }

    let (x, y) = p.album_pont("alb-x")?;
    p.kattint(x, y);
    assert_eq!(p.app.get_aktiv_album().as_str(), "alb-x");
    assert_eq!(
        p.racs_fotoutak(),
        [
            "elso/p000.png",
            "elso/p001.png",
            "masodik/p000.png",
            "masodik/p001.png"
        ]
    );
    for (index, billentyu, vart) in [
        (0, Key::LeftArrow, 0),
        (1, Key::RightArrow, 1),
        (2, Key::LeftArrow, 2),
        (3, Key::RightArrow, 3),
        (0, Key::RightArrow, 1),
        (3, Key::LeftArrow, 2),
    ] {
        nezo_szomszedot_ellenoriz(&mut p, index, billentyu, vart);
    }
    Ok(())
}

#[test]
fn betoltes_kozben_valasztott_album_racsara_nem_fuzodik_a_kesobbi_mappa() -> Result<(), String> {
    let mappak = betoltendo_mappak();
    let teljes = utak(&mappak);
    let lista = egy_album(albumtagok(&mappak));
    let mut p = kitalalt_proba("betoltes-album", 680, mappak, lista)?;
    assert!(!p.kezelo.kesz_az_indulas(), "a betöltés még tart");

    let (x, y) = p.album_pont("alb-x")?;
    p.kattint(x, y);
    assert!(!p.kezelo.kesz_az_indulas(), "a betöltés még tart");
    assert_eq!(p.racs_fotoutak(), ["m00/p003.png", "m00/p500.png"]);

    let tagok = ["m00/p003.png", "m00/p500.png", "m40/p001.png"];
    betoltes_vegeig(&mut p, |p| {
        let racs = p.racs_fotoutak();
        assert!(
            racs.iter().all(|ut| tagok.contains(&ut.as_str())),
            "az album-rácsra idegen kép került: {} kép",
            racs.len()
        );
    })?;
    assert_eq!(p.racs_fotoutak(), tagok);

    let (x, y) = elso_mappa_pont(&p)?;
    p.kattint(x, y);
    teljes_konyvtar_ellenorzese(&p, &teljes);
    Ok(())
}

#[test]
fn betoltes_kozbeni_visszalepes_utan_egy_mappa_sem_vesz_el() -> Result<(), String> {
    let mappak = betoltendo_mappak();
    let teljes = utak(&mappak);
    let lista = egy_album(albumtagok(&mappak));
    let mut p = kitalalt_proba("betoltes-vissza", 680, mappak, lista)?;

    let (x, y) = p.album_pont("alb-x")?;
    p.kattint(x, y);
    let (x, y) = elso_mappa_pont(&p)?;
    p.kattint(x, y);
    assert!(!p.kezelo.kesz_az_indulas(), "a betöltés még tart");

    betoltes_vegeig(&mut p, |_| {})?;
    teljes_konyvtar_ellenorzese(&p, &teljes);
    Ok(())
}

fn album<'a>(elemek: &'a [AlbumElem], token: &str) -> Option<&'a AlbumElem> {
    elemek.iter().find(|e| e.token == token)
}

fn album_db(p: &Proba, token: &str) -> Option<i32> {
    album(&p.album_elemek(), token).map(|e| e.db)
}

/// A háttérüzeneteket addig dolgozza fel, amíg a feltétel teljesül.
fn pumpal(p: &mut Proba, mit: &str, kesz: impl Fn(&Proba) -> bool) -> Result<(), String> {
    let veg = Instant::now() + Duration::from_secs(20);
    loop {
        p.kezelo.utem(&p.app);
        if kesz(p) {
            return Ok(());
        }
        if Instant::now() >= veg {
            let albumok: Vec<String> = p
                .album_elemek()
                .iter()
                .map(|e| format!("{} {} {}", e.token, e.nev, e.db))
                .collect();
            return Err(format!(
                "nem következett be: {mit}; albumok: {albumok:?}; rács: {:?}",
                p.racs_fotoutak()
            ));
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn ini_cserel(mappa: &Path, mit: &str, mire: &str) -> Result<(), String> {
    let ut = mappa.join(".picasa.ini");
    let regi = std::fs::read_to_string(&ut).map_err(|h| h.to_string())?;
    if !regi.contains(mit) {
        return Err(format!("a próba ini-jéből hiányzik: {mit}"));
    }
    std::fs::write(&ut, regi.replacen(mit, mire, 1)).map_err(|h| h.to_string())
}

#[test]
fn az_albumlista_koveti_a_kepek_es_az_ini_valtozasait() -> Result<(), String> {
    let mut p = Proba::uj("elo-lista", 680)?;
    let alfa = p._alap.join("keptar").join("01-Alfa");
    assert_eq!(album_db(&p, "]updated"), Some(1));

    teszt_kepet_ir(&alfa.join("a4.png"), 60, 40, Rgb([1, 2, 3]))?;
    pumpal(&mut p, "az új kép a Legutóbb frissítve sorban", |p| {
        album_db(p, "]updated") == Some(2)
    })?;

    ini_cserel(&alfa, "[a2.png]\n", "[a2.png]\nstar=yes\n")?;
    pumpal(&mut p, "a csak ini-ben történt csillagozás", |p| {
        album_db(p, "]star") == Some(3)
    })?;

    ini_cserel(&alfa, "albums=alb-alfa\n", "albums=alb-alfa,alb-nyar\n")?;
    pumpal(&mut p, "az új albumtag", |p| {
        album_db(p, "alb-nyar") == Some(3)
    })?;

    ini_cserel(
        &alfa,
        "name=Alfa album\n",
        "name=Átnevezett\n[.album:alb-uj]\nname=Vadonatúj\ntoken=alb-uj\n",
    )?;
    pumpal(&mut p, "az átnevezés és az új albumdefiníció", |p| {
        let elemek = p.album_elemek();
        album(&elemek, "alb-alfa").is_some_and(|e| e.nev == "Átnevezett")
            && album(&elemek, "alb-uj").is_some_and(|e| e.nev == "Vadonatúj")
    })?;

    std::fs::remove_file(alfa.join("a2.png")).map_err(|h| h.to_string())?;
    pumpal(&mut p, "a törölt kép kiesése", |p| {
        album_db(p, "alb-alfa") == Some(0)
    })
}

#[test]
fn album_nezetben_az_elo_valtozas_a_racsot_es_a_nezot_is_frissiti() -> Result<(), String> {
    let mut p = Proba::uj("elo-nezet", 680)?;
    let keptar = p._alap.join("keptar");
    let alfa = keptar.join("01-Alfa");
    p.kezelo.utem(&p.app);
    let (x, y) = p.album_pont("alb-nyar")?;
    p.kattint(x, y);
    assert_eq!(p.racs_fotoutak(), ["02-Beta/b1.png", "01-Alfa/a1.png"]);

    ini_cserel(&alfa, "albums=alb-alfa\n", "albums=alb-alfa,alb-nyar\n")?;
    pumpal(&mut p, "az új tag az album rácsában", |p| {
        p.racs_fotoutak() == ["02-Beta/b1.png", "01-Alfa/a1.png", "01-Alfa/a2.png"]
    })?;

    assert!(p.kezelo.nyiss_nezot(&p.app, 1), "a néző megnyílik");
    assert!(p.app.get_nezo_cim().ends_with("a1.png"));
    std::fs::remove_file(alfa.join("a1.png")).map_err(|h| h.to_string())?;
    // a1 volt az egyetlen friss kép, ezért a friss albumlistával a sora is eltűnik
    pumpal(&mut p, "a törölt tag eltűnése", |p| {
        p.racs_fotoutak() == ["02-Beta/b1.png", "01-Alfa/a2.png"]
            && album_db(p, "]updated").is_none()
    })?;
    assert!(
        p.app.get_nezo_cim().ends_with("a2.png"),
        "a néző a sorban következő képet mutatja, nem a töröltet: {}",
        p.app.get_nezo_cim()
    );
    // a nyitott néző eltakarja az oldalsávot
    p.app.invoke_vissza();

    // az albumon kívüli új kép is kap bélyegképmunkát, és visszalépéskor megvan
    p.kezelo.teszt_hattermunkak_utjai();
    let uj = keptar.join("02-Beta").join("b2.png");
    teszt_kepet_ir(&uj, 60, 40, Rgb([4, 5, 6]))?;
    pumpal(&mut p, "az új kép a Legutóbb frissítve sorban", |p| {
        album_db(p, "]updated") == Some(1)
    })?;
    assert!(
        p.kezelo.teszt_hattermunkak_utjai().contains(&uj),
        "az albumon kívüli új képhez nem készült munka"
    );
    assert_eq!(p.racs_fotoutak(), ["02-Beta/b1.png", "01-Alfa/a2.png"]);

    let (x, y) = p.mappa_pont("02-Beta")?;
    p.kattint(x, y);
    assert_eq!(p.app.get_aktiv_album().as_str(), "");
    assert_eq!(
        p.racs_fotoutak(),
        [
            "01-Alfa/a2.png",
            "01-Alfa/a3.png",
            "02-Beta/b1.png",
            "02-Beta/b2.png",
            "03-Rejtett/r1.png"
        ]
    );
    Ok(())
}

fn gorget(p: &Proba, y: f32, delta_y: f32) {
    rajz(&p.ablak);
    p.app.window().dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(80.0, y),
        delta_x: 0.0,
        delta_y,
    });
    slint::platform::update_timers_and_animations();
}

#[test]
fn sok_albumnal_a_mappalista_lathato_marad_es_az_albumok_gorgethetok() -> Result<(), String> {
    for magassag in [675_u16, 680, 685] {
        std::thread::spawn(move || -> Result<(), String> {
            let definiciok: Vec<(String, String)> = (0..40)
                .map(|i| (format!("alb-{i:02}"), format!("Album {i:02}")))
                .collect();
            let lista = kitalalt_albumok(&definiciok, Vec::new());
            let mappak: Vec<Mappa> = (0..8).map(|m| mappa(&format!("m{m:02}"), 1)).collect();
            let mut p = kitalalt_proba(
                &format!("gorgetes-{magassag}"),
                u32::from(magassag),
                mappak,
                lista,
            )?;
            betoltes_vegeig(&mut p, |_| {})?;
            rajz(&p.ablak);

            let lista_magassag = p.app.get_oldalsav_magassag();
            assert!(
                lista_magassag >= 6.0 * SOR_MAGASSAG,
                "a Mappák lista csak {lista_magassag} px magas"
            );
            let fejlec = p.app.get_mappafejlec_y();
            assert!(fejlec + SOR_MAGASSAG + lista_magassag <= f32::from(magassag));

            let elso_sor = OLDALSAV_TETEJE + SOR_MAGASSAG * 1.5;
            p.kattint(80.0, elso_sor);
            assert_eq!(p.app.get_aktiv_album().as_str(), "]star");

            for _ in 0..40 {
                gorget(&p, elso_sor + SOR_MAGASSAG, -120.0);
            }
            // az utolsó albumsor és a Mappák fejléce között a Projektek fejléce áll
            p.kattint(80.0, fejlec - SOR_MAGASSAG * 1.5);
            assert_eq!(p.app.get_aktiv_album().as_str(), "alb-39");
            assert_eq!(p.app.get_mappafejlec_y(), fejlec, "a fejléc nem mozdul");
            Ok(())
        })
        .join()
        .map_err(|_| format!("a {magassag} px-es tesztszál pánikolt"))??;
    }
    Ok(())
}

#[test]
fn a_ketszer_szereplo_mappanal_az_osszes_kijelolese_a_kurzor_szakaszara_szol() -> Result<(), String>
{
    let mappak = vec![mappa("ma", 2), mappa("mb", 1)];
    let lista = egy_album(vec![
        foto_adat(&mappak[0].fotok[0], &["alb-x"], Some("alb-x:1.0")),
        foto_adat(&mappak[1].fotok[0], &["alb-x"], Some("alb-x:2.0")),
        foto_adat(&mappak[0].fotok[1], &["alb-x"], Some("alb-x:3.0")),
    ]);
    let mut p = kitalalt_proba("ketszer", 680, mappak, lista)?;
    betoltes_vegeig(&mut p, |_| {})?;
    let (x, y) = p.album_pont("alb-x")?;
    p.kattint(x, y);
    // a PicasaPy az egymást követő azonos mappájú képeket csoportosítja
    assert_eq!(
        p.racs_fotoutak(),
        ["ma/p000.png", "mb/p000.png", "ma/p001.png"]
    );
    assert_eq!(p.kezelo.mappak_szama(), 3);

    p.app.invoke_kep_kattintas(2, false, false);
    p.kezelo.utem(&p.app);
    p.app.invoke_minden_kijeloles();
    p.kezelo.utem(&p.app);
    assert_eq!(p.kezelo.teszt_kijelolt(), [2]);
    Ok(())
}
