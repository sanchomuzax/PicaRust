//! A borítókérés (#352) és az album-nézet (#362) találkozása: a mappa borítója album-nézetben
//! is a teljes képtár első képéből jön.

use std::path::Path;
use std::sync::Arc;

use pr_scan::Valtozasok;
use pr_thumbs::belyegkep::Pixelek;
use slint::Model;

use super::{
    albumtagok, betoltendo_mappak, betoltes_vegeig, egy_album, foto_adat, kitalalt_proba,
    lista_sorrendu_datummal, mappa, Proba,
};
use crate::munkasok::{Eredmeny, Foto};

fn rovid(ut: &Path) -> String {
    let mappa = ut.parent().and_then(Path::file_name).unwrap_or_default();
    let nev = ut.file_name().unwrap_or_default();
    format!("{}/{}", mappa.to_string_lossy(), nev.to_string_lossy())
}

/// A háttérsorban álló megjelenítő kérések, vagyis a borítókérések, név szerint rendezve; a
/// sort kiüríti. A sürgős sor a rács látható celláié.
fn kert_boritok(p: &Proba) -> Vec<String> {
    let munkak = Arc::clone(p.kezelo.allapot.borrow().munkak());
    while munkak.kivesz_surgos().is_some() {}
    let mut kertek: Vec<String> =
        std::iter::from_fn(|| (munkak.hossz() > 0).then(|| munkak.kivesz()))
            .filter(|munka| munka.mutat)
            .map(|munka| rovid(&munka.foto.ut))
            .collect();
    kertek.sort();
    kertek
}

/// Fanézetben az oldalsáv borítói látszanak.
fn fanezetre(p: &mut Proba) {
    p.app.invoke_nezet_menu_valasztva("menuViewTreeView".into());
    p.kezelo.utem(&p.app);
}

fn albumot_valaszt(p: &mut Proba) -> Result<(), String> {
    let (x, y) = p.album_pont("alb-x")?;
    p.kattint(x, y);
    assert_eq!(p.app.get_aktiv_album().as_str(), "alb-x");
    Ok(())
}

fn kuld(p: &mut Proba, uzenet: Eredmeny) -> Result<(), String> {
    p.kezelo
        .eredmeny_kuldo()
        .send(uzenet)
        .map_err(|h| h.to_string())?;
    p.kezelo.utem(&p.app);
    Ok(())
}

/// Két mappa fanézetben, nyitott albummal, amelyben egyik mappa első képe sincs benne.
fn ket_mappa_albummal(nev: &str) -> Result<Proba, String> {
    let mappak = vec![mappa("ma", 3), mappa("mb", 2)];
    let lista = egy_album(vec![
        foto_adat(&mappak[0].fotok[1], &["alb-x"], None),
        foto_adat(&mappak[1].fotok[1], &["alb-x"], None),
    ]);
    let mut p = kitalalt_proba(nev, 680, mappak, lista)?;
    betoltes_vegeig(&mut p, |_| {})?;
    fanezetre(&mut p);
    assert_eq!(kert_boritok(&p), ["ma/p000.png", "mb/p000.png"]);
    albumot_valaszt(&mut p)?;
    Ok(p)
}

#[test]
fn album_nezetben_betoltott_mappak_is_a_sajat_elso_kepuket_kerik() -> Result<(), String> {
    let mappak = betoltendo_mappak();
    let lista = egy_album(albumtagok(&mappak));
    let mut p = kitalalt_proba("borito-betoltes", 680, mappak, lista)?;
    albumot_valaszt(&mut p)?;
    assert!(!p.kezelo.kesz_az_indulas(), "a betöltés még tart");
    fanezetre(&mut p);
    betoltes_vegeig(&mut p, |_| {})?;

    let vart: Vec<String> = (0..41).map(|m| format!("m{m:02}/p000.png")).collect();
    assert_eq!(kert_boritok(&p), vart);
    Ok(())
}

#[test]
fn album_nezetben_az_elo_valtozas_a_mappak_sajat_elso_kepet_keri() -> Result<(), String> {
    let mut p = ket_mappa_albummal("borito-valtozas")?;
    kert_boritok(&p);

    // az `ma` változatlan, az `mb` első képe módosult, az `mc` új mappa
    let uj = vec![mappa("ma", 3), mappa("mb", 2), mappa("mc", 1)];
    let mut mappak = lista_sorrendu_datummal(uj);
    mappak[1].fotok[0].meret = 2;
    let valtozasok = Valtozasok {
        uj_mappak: vec![mappak[2].ut.clone()],
        uj_kepek: vec![mappak[2].fotok[0].ut.clone()],
        modosult_kepek: vec![mappak[1].fotok[0].ut.clone()],
        ..Valtozasok::default()
    };
    kuld(&mut p, Eredmeny::Valtozasok { valtozasok, mappak })?;

    assert_eq!(kert_boritok(&p), ["mb/p000.png", "mc/p000.png"]);
    Ok(())
}

fn belyegkep(foto: &Foto) -> Eredmeny {
    Eredmeny::Belyegkep {
        id: 0,
        foto: foto.clone(),
        kep: Some(Pixelek {
            szel: 2,
            mag: 2,
            rgb: vec![90; 12],
        }),
        szerkesztett: false,
    }
}

fn van_borito(p: &Proba, nev: &str) -> bool {
    let lista = p.kezelo.oldalsav_lista();
    (0..lista.row_count())
        .filter_map(|i| lista.row_data(i))
        .any(|sor| sor.nev == nev && sor.van_borito)
}

#[test]
fn album_nezetben_az_erkezo_belyegkep_csak_a_mappa_elso_kepebol_lesz_borito() -> Result<(), String>
{
    let mut p = ket_mappa_albummal("borito-erkezes")?;
    let ma = lista_sorrendu_datummal(vec![mappa("ma", 3)]).remove(0);

    // az album szakaszának első képe nem a mappa első képe
    kuld(&mut p, belyegkep(&ma.fotok[1]))?;
    assert!(!van_borito(&p, "ma"), "az album képe lett a mappa borítója");

    // a mappa első képe nincs az albumban, mégis ebből lesz a borító
    kuld(&mut p, belyegkep(&ma.fotok[0]))?;
    assert!(van_borito(&p, "ma"), "a mappa első képéből nem lett borító");
    Ok(())
}

#[test]
fn a_serult_elso_kep_utan_a_masodik_lesz_a_mappaborito_1115() -> Result<(), String> {
    let mut p = ket_mappa_albummal("borito-visszaeses-1115")?;
    let ma = lista_sorrendu_datummal(vec![mappa("ma", 3)]).remove(0);

    kuld(
        &mut p,
        Eredmeny::Belyegkep {
            id: 0,
            foto: ma.fotok[0].clone(),
            kep: None,
            szerkesztett: false,
        },
    )?;
    assert!(
        kert_boritok(&p).contains(&"ma/p001.png".to_owned()),
        "sérült első kép után a második jelöltet kérje a program"
    );

    kuld(&mut p, belyegkep(&ma.fotok[1]))?;
    assert!(van_borito(&p, "ma"), "a második képből nem lett borító");
    Ok(())
}

const BORITO_PIROS: [u8; 3] = [220, 20, 20];
const BORITO_KEK: [u8; 3] = [20, 20, 220];
const BORITO_ZOLD: [u8; 3] = [20, 220, 20];

/// 8x6-os (4:3) bélyegkép: a bal fele az egyik, a jobb fele a másik szín.
fn ket_szinu(foto: &Foto, bal: [u8; 3], jobb: [u8; 3]) -> Eredmeny {
    let rgb = (0..6)
        .flat_map(|_| (0..8).flat_map(move |x| if x < 4 { bal } else { jobb }))
        .collect();
    Eredmeny::Belyegkep {
        id: 0,
        foto: foto.clone(),
        kep: Some(Pixelek {
            szel: 8,
            mag: 6,
            rgb,
        }),
        szerkesztett: false,
    }
}

/// A mappasor 22 képpontos sávjában a megadott színű képpontok a sor bal felső sarkától.
fn borito_pontok(p: &Proba, nev: &str, szin: [u8; 3]) -> Result<Vec<(usize, usize)>, String> {
    let (_, kozep) = p.mappa_pont(nev)?;
    let felso = kozep as usize - 11;
    let puffer = crate::felulet::mappalista_felulet_tesztek::rajz(&p.ablak);
    Ok((0..22)
        .flat_map(|y| (0..200).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let kp = puffer[(felso + y) * 1000 + x];
            [kp.r, kp.g, kp.b]
                .iter()
                .zip(szin)
                .all(|(&c, vart)| c.abs_diff(vart) <= 40)
        })
        .collect())
}

/// A pontok befoglaló téglalapja: (bal, felső, szélesség, magasság).
fn befoglalo(pontok: &[(usize, usize)]) -> Option<(usize, usize, usize, usize)> {
    let bal = pontok.iter().map(|p| p.0).min()?;
    let jobb = pontok.iter().map(|p| p.0).max()?;
    let felso = pontok.iter().map(|p| p.1).min()?;
    let also = pontok.iter().map(|p| p.1).max()?;
    Some((bal, felso, jobb - bal + 1, also - felso + 1))
}

#[test]
fn a_mappaborito_negykepes_es_egykepes_ikonja_azonos_uresen_nincs_1115() -> Result<(), String> {
    let raw = vec![mappa("egy", 1), mappa("negy", 4), mappa("ures", 0)];
    let mappak = lista_sorrendu_datummal(raw.clone());
    let mut p = kitalalt_proba("borito-egy-es-ures-1115", 680, raw, egy_album(vec![]))?;
    betoltes_vegeig(&mut p, |_| {})?;
    fanezetre(&mut p);

    let kertek = kert_boritok(&p);
    assert_eq!(kertek, ["egy/p000.png", "negy/p000.png"]);

    // Kép nélkül átlátszó helyőrző marad (nincs borító); egy és négy képes mappa azonos módon kap borítót.
    kuld(
        &mut p,
        ket_szinu(&mappak[0].fotok[0], BORITO_PIROS, BORITO_KEK),
    )?;
    kuld(
        &mut p,
        ket_szinu(&mappak[1].fotok[0], BORITO_PIROS, BORITO_KEK),
    )?;
    // a többi kép bélyegképe nem kerülhet az ikonra: a PicasaPy egyetlen képet mutat
    for foto in &mappak[1].fotok[1..] {
        kuld(&mut p, ket_szinu(foto, BORITO_ZOLD, BORITO_ZOLD))?;
    }
    assert!(van_borito(&p, "egy"));
    assert!(van_borito(&p, "negy"));
    assert!(!van_borito(&p, "ures"));

    // A kirajzolt ikon: azonos hely, méret és képpontok, a 4:3-as kép aránytartón 20x15.
    for szin in [BORITO_PIROS, BORITO_KEK] {
        let egy = borito_pontok(&p, "egy", szin)?;
        assert!(!egy.is_empty(), "a borító nem rajzolódott ki: {szin:?}");
        assert_eq!(
            egy,
            borito_pontok(&p, "negy", szin)?,
            "eltérő ikon: {szin:?}"
        );
    }
    let mut kepe = borito_pontok(&p, "negy", BORITO_PIROS)?;
    let piros = befoglalo(&kepe).ok_or("nincs piros képpont")?;
    let kek = borito_pontok(&p, "negy", BORITO_KEK)?;
    let kek_doboz = befoglalo(&kek).ok_or("nincs kék képpont")?;
    assert!(
        piros.0 < kek_doboz.0,
        "a kép elfordult: {piros:?}, {kek_doboz:?}"
    );
    kepe.extend(kek);
    let (_, _, szel, mag) = befoglalo(&kepe).ok_or("nincs ikon")?;
    assert!(
        (18..=20).contains(&szel) && (14..=15).contains(&mag),
        "a borító mérete eltér (kupac vagy torzítás): {szel}x{mag}"
    );
    assert!(
        borito_pontok(&p, "negy", BORITO_ZOLD)?.is_empty(),
        "a mappa további képe is az ikonra került"
    );

    // Másodszorra a már meglévő borítót nem kéri újra.
    fanezetre(&mut p);
    assert!(
        kert_boritok(&p).is_empty(),
        "ugyanazt a borítót ne kérje újra"
    );
    Ok(())
}

#[test]
fn csak_serult_kepeknel_vagy_negy_hiba_utan_nincs_borito_1115() -> Result<(), String> {
    let raw = vec![mappa("ma", 5)];
    let ma = lista_sorrendu_datummal(raw.clone()).remove(0);
    let mut p = kitalalt_proba("borito-mind-serult-1115", 680, raw, egy_album(vec![]))?;
    betoltes_vegeig(&mut p, |_| {})?;
    fanezetre(&mut p);
    let _ = kert_boritok(&p);

    // Az első 4 jelölt mind sérült -> végigsétál 0..=3-ig, az 5. képet már nem kéri (korlát=4).
    for (i, foto) in ma.fotok.iter().take(4).enumerate() {
        kuld(
            &mut p,
            Eredmeny::Belyegkep {
                id: 0,
                foto: foto.clone(),
                kep: None,
                szerkesztett: false,
            },
        )?;
        assert!(!van_borito(&p, "ma"));
        let kovetkezo = kert_boritok(&p);
        if i < 3 {
            assert_eq!(kovetkezo, [format!("ma/p{:03}.png", i + 1)]);
        } else {
            assert!(
                kovetkezo.is_empty(),
                "négy sikertelen jelölt után ne kérje az ötödik képet: {kovetkezo:?}"
            );
        }
    }
    Ok(())
}

/// PicasaPy `folder_cover_provider.py`: az első négy kép közül a videó kimarad (nem pótolja az
/// ötödik), ezért a csak videós mappának nincs borítója; album-nézetben is így van (#1115).
#[test]
fn a_video_nem_mappaborito_a_csak_videos_mappanak_nincs_1115() -> Result<(), String> {
    let mut raw = vec![mappa("film", 5), mappa("vegyes", 2)];
    for foto in raw[0].fotok.iter_mut().take(4) {
        foto.ut.set_extension("mp4");
    }
    raw[1].fotok[0].ut.set_extension("mp4");
    let mappak = lista_sorrendu_datummal(raw.clone());
    let (video, kep) = (mappak[1].fotok[0].clone(), mappak[1].fotok[1].clone());

    for album_nezet in [false, true] {
        let (raw, video, kep) = (raw.clone(), video.clone(), kep.clone());
        // a Slint platform szálanként egyszer állítható fel
        std::thread::spawn(move || video_borito_proba(album_nezet, raw, &video, &kep))
            .join()
            .map_err(|_| format!("szálhiba (album-nézet: {album_nezet})"))??;
    }
    Ok(())
}

fn video_borito_proba(
    album_nezet: bool,
    raw: Vec<crate::munkasok::Mappa>,
    video: &Foto,
    kep: &Foto,
) -> Result<(), String> {
    let tagok = egy_album(vec![foto_adat(kep, &["alb-x"], None)]);
    let nev = format!("borito-video-{album_nezet}-1115");
    let mut p = kitalalt_proba(&nev, 680, raw, tagok)?;
    if album_nezet {
        albumot_valaszt(&mut p)?;
        fanezetre(&mut p);
        betoltes_vegeig(&mut p, |_| {})?;
    } else {
        betoltes_vegeig(&mut p, |_| {})?;
        fanezetre(&mut p);
    }
    assert_eq!(
        kert_boritok(&p),
        ["vegyes/p001.png"],
        "videót nem kér borítónak (album-nézet: {album_nezet})"
    );
    kuld(&mut p, belyegkep(video))?;
    assert!(
        !van_borito(&p, "vegyes"),
        "a videó képkockája borító lett (album-nézet: {album_nezet})"
    );
    kuld(&mut p, belyegkep(kep))?;
    assert!(van_borito(&p, "vegyes"));
    assert!(!van_borito(&p, "film"));
    Ok(())
}
