//! A #630 második átvételi körének próbái: a felület szála nem néz a lemezre, a feloldás nem
//! állítja le a futó keresést, a sorban álló művelet nem éli túl a bezárást, a művelet hibája
//! nem vész el, az eltűnt fájl hiba, és a hosszú fájlnév középen rövidül.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model};

use super::belso_tesztek::MunkaMappa;
use super::hatter::letezo_csoportok;
use super::nev::{nev_kozepen_roviditve, NEV_HELY};
use super::{kijeloles_felirata, CsoportAllapot, DuplikatumKezelo, HatterUzenet, MuveletKerelem};
use crate::duplikatum::{HasonloCsoport, PontosCsoport};
use crate::feladat::Sorban;
use crate::felulet_generalt::DuplikatumAllapot;
use crate::kijeloles::Kijeloles;
use crate::racsmodell::Allapot;
use crate::ures_allapot::tesztek::probaablak;
use crate::AppWindow;

fn pontos_csoport(utak: Vec<PathBuf>) -> CsoportAllapot {
    CsoportAllapot {
        tavolsag: None,
        kivalasztott: 0,
        utak,
    }
}

fn kereses_kesz(generacio: u64, csoportok: Vec<Vec<PathBuf>>) -> HatterUzenet {
    HatterUzenet::KeresesKesz {
        generacio,
        pontos: csoportok
            .into_iter()
            .map(|utak| PontosCsoport {
                tartalom_hash: "proba".to_owned(),
                utak,
            })
            .collect(),
        hasonlo: Vec::new(),
        megszakitva: false,
        hiba: None,
    }
}

fn muveletre_var(kezelo: &mut DuplikatumKezelo, app: &AppWindow) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(5);
    while kezelo.muvelet_folyamatban {
        kezelo.utem(app);
        if Instant::now() >= hatarido {
            return Err("a háttérművelet nem fejeződött be".to_owned());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    kezelo.utem(app);
    Ok(())
}

/// A megjelenített csoportok képeinek feliratai, csoportonként.
fn kiirt_nevek(app: &AppWindow) -> Vec<Vec<String>> {
    app.global::<DuplikatumAllapot>()
        .get_csoportok()
        .iter()
        .map(|csoport| {
            csoport
                .kepek
                .iter()
                .map(|kep| kep.nev.to_string())
                .collect()
        })
        .collect()
}

fn ir(ut: &Path, tartalom: &[u8]) -> Result<(), String> {
    fs::write(ut, tartalom).map_err(|h| h.to_string())
}

/// A 2. lelet: a kész eredményt a felület úgy mutatja, ahogy kapta. A próba útvonalai nem
/// léteznek, így ha a felület szála a lemezt kérdezné, a csoport eltűnne.
#[test]
fn a_felulet_a_kesz_eredmenyt_lemezolvasas_nelkul_mutatja() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let utak = vec![
        PathBuf::from("nincs-ilyen-mappa/a.jpg"),
        PathBuf::from("nincs-ilyen-mappa/b.jpg"),
    ];
    kezelo
        .hatter_ki
        .send(kereses_kesz(kezelo.generacio, vec![utak]))
        .map_err(|h| h.to_string())?;
    kezelo.utem(&app);
    assert_eq!(
        kiirt_nevek(&app),
        vec![vec!["a.jpg".to_owned(), "b.jpg".to_owned()]],
        "a felület szála megszűrte a háttérszál kész eredményét"
    );
    Ok(())
}

/// A 2. lelet másik fele: a keresés közben eltűnt fájlt a háttérszál veszi ki.
#[test]
fn a_hatterszal_csak_a_meglevo_fajlokat_adja_at() -> Result<(), String> {
    let munka = MunkaMappa::uj("letezo-szures")?;
    let [a, b, c] = ["a.jpg", "b.jpg", "c.jpg"].map(|nev| munka.0.join(nev));
    let eltunt = munka.0.join("eltunt.jpg");
    for ut in [&a, &b, &c] {
        ir(ut, b"kep")?;
    }
    let (pontos, hasonlo) = letezo_csoportok(
        vec![
            PontosCsoport {
                tartalom_hash: "harom".to_owned(),
                utak: vec![a.clone(), eltunt.clone(), b.clone()],
            },
            PontosCsoport {
                tartalom_hash: "egy-marad".to_owned(),
                utak: vec![c.clone(), eltunt.clone()],
            },
        ],
        vec![
            HasonloCsoport {
                utak: vec![eltunt.clone(), a.clone(), c.clone()],
                max_tavolsag: 3,
            },
            HasonloCsoport {
                utak: vec![eltunt, b.clone()],
                max_tavolsag: 2,
            },
        ],
    );
    assert_eq!(
        pontos,
        vec![PontosCsoport {
            tartalom_hash: "harom".to_owned(),
            utak: vec![a.clone(), b],
        }]
    );
    assert_eq!(
        hasonlo,
        vec![HasonloCsoport {
            utak: vec![a, c],
            max_tavolsag: 3,
        }]
    );
    Ok(())
}

/// A 3. lelet: a PicasaPy `moveGroup` és `deleteGroup` nem nyúl a futó kereséshez. A keresés
/// eredménye megérkezik, de a közben feloldott kép nem jön vissza vele.
#[test]
fn a_feloldas_nem_allitja_le_a_futo_keresest() -> Result<(), String> {
    let munka = MunkaMappa::uj("feloldas-kereses-alatt")?;
    let megtartott = munka.0.join("megtartott.jpg");
    let mozgo = munka.0.join("mozgo.jpg");
    let [masik_a, masik_b] = ["masik-a.jpg", "masik-b.jpg"].map(|nev| munka.0.join(nev));
    for ut in [&megtartott, &mozgo, &masik_a, &masik_b] {
        ir(ut, b"kep")?;
    }

    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let g = app.global::<DuplikatumAllapot>();
    kezelo.csoportok = vec![pontos_csoport(vec![megtartott.clone(), mozgo.clone()])];
    // új keresés fut, a régi csoport gombjai közben élnek
    let stop = Arc::new(AtomicBool::new(false));
    kezelo.megszakit = Some(Arc::clone(&stop));
    kezelo.keres_folyamatban = true;
    g.set_keres_folyamatban(true);
    g.set_haladas_szoveg("Képek elemzése… 3 / 6".into());
    let kereses_generacio = kezelo.generacio;

    kezelo.duplikatumok_mappaba(&app, 0, None);
    muveletre_var(&mut kezelo, &app)?;
    assert!(
        munka.0.join("Duplikátumok").join("mozgo.jpg").is_file(),
        "a próba művelete nem helyezte át a képet"
    );
    assert!(
        !stop.load(Ordering::SeqCst),
        "a feloldás megszakította a futó keresést"
    );
    assert!(kezelo.keres_folyamatban, "a keresés jelzője leállt");
    assert!(g.get_keres_folyamatban(), "a folyamatsáv eltűnt");
    assert_eq!(g.get_haladas_szoveg().as_str(), "Képek elemzése… 3 / 6");

    // a keresés még a feloldás előtti állapotot látta
    kezelo
        .hatter_ki
        .send(kereses_kesz(
            kereses_generacio,
            vec![vec![megtartott, mozgo], vec![masik_a, masik_b]],
        ))
        .map_err(|h| h.to_string())?;
    kezelo.utem(&app);
    assert!(!g.get_keres_folyamatban(), "a kész keresés nem zárult le");
    assert_eq!(
        kiirt_nevek(&app),
        vec![vec!["masik-a.jpg".to_owned(), "masik-b.jpg".to_owned()]],
        "a keresés eredménye elveszett, vagy visszahozta a feloldott képet"
    );
    Ok(())
}

/// Egy futó művelet mögé sorba állít egy másodikat, amely a `mozgo` képet helyezné át.
fn sorban_allo_muvelet(
    munka: &MunkaMappa,
    app: &AppWindow,
) -> Result<(DuplikatumKezelo, PathBuf), String> {
    let marad = munka.0.join("marad.jpg");
    let mozgo = munka.0.join("mozgo.jpg");
    ir(&marad, b"marad")?;
    ir(&mozgo, b"mozog")?;
    let mut kezelo = DuplikatumKezelo::uj(app);
    kezelo.csoportok = vec![pontos_csoport(vec![marad, mozgo.clone()])];
    kezelo.muvelet_folyamatban = true;
    kezelo.duplikatumok_mappaba(app, 0, None);
    assert_eq!(kezelo.varakozo_muveletek.len(), 1, "a kérés nem állt sorba");
    Ok((kezelo, mozgo))
}

/// Az első, még futó művelet befejeződik; a sorból ekkor indulna a következő.
fn az_elso_muvelet_vegez(kezelo: &mut DuplikatumKezelo, app: &AppWindow) -> Result<(), String> {
    kezelo
        .hatter_ki
        .send(HatterUzenet::MuveletKesz {
            feloldott: HashSet::new(),
            hibak: Vec::new(),
            frissek: Vec::new(),
        })
        .map_err(|h| h.to_string())?;
    kezelo.utem(app);
    Ok(())
}

/// A 4. lelet: a bezárt párbeszéd sorban álló kérése nem hajtódik végre később.
#[test]
fn a_bezaras_eldobja_a_sorban_allo_muveletet() -> Result<(), String> {
    let munka = MunkaMappa::uj("sor-bezaras")?;
    let (_ablak, app) = probaablak()?;
    let (mut kezelo, mozgo) = sorban_allo_muvelet(&munka, &app)?;

    kezelo.bezaras(&app);
    az_elso_muvelet_vegez(&mut kezelo, &app)?;
    let elindult = kezelo.muvelet_folyamatban;
    muveletre_var(&mut kezelo, &app)?;
    assert!(!elindult, "a bezárás után elindult a sorban álló művelet");
    assert!(
        mozgo.is_file(),
        "a bezárt párbeszéd kérése áthelyezte a képet"
    );
    Ok(())
}

/// A 4. lelet: az újranyitás utáni automatikus keresést sem érheti el a régi sor.
#[test]
fn az_ujranyitas_eldobja_a_sorban_allo_muveletet() -> Result<(), String> {
    let munka = MunkaMappa::uj("sor-nyitas")?;
    let (_ablak, app) = probaablak()?;
    let (mut kezelo, mozgo) = sorban_allo_muvelet(&munka, &app)?;
    let allapot = Allapot::uj(4, Arc::new(Sorban::uj()));

    kezelo.nyitas(&app, &allapot, &Kijeloles::uj());
    az_elso_muvelet_vegez(&mut kezelo, &app)?;
    let elindult = kezelo.muvelet_folyamatban;
    muveletre_var(&mut kezelo, &app)?;
    assert!(!elindult, "az újranyitás után elindult a régi sor művelete");
    assert!(mozgo.is_file(), "a régi sor kérése áthelyezte a képet");
    Ok(())
}

/// Az 5. lelet: a PicasaPy `operationFailed` jelzése új keresés alatt is kiíródik.
#[test]
fn a_muvelet_hibaja_uj_kereses_alatt_is_megjelenik() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
    let g = app.global::<DuplikatumAllapot>();
    // fut egy művelet, közben a felhasználó új keresést indít
    kezelo.muvelet_folyamatban = true;
    g.set_hatokor_index(2);
    kezelo.kereses_inditasa(&app, &allapot, &Kijeloles::uj(), None);
    assert!(g.get_hiba_szoveg().is_empty());

    kezelo
        .hatter_ki
        .send(HatterUzenet::MuveletKesz {
            feloldott: HashSet::new(),
            hibak: vec!["A célfájl már létezik: kep.jpg".to_owned()],
            frissek: Vec::new(),
        })
        .map_err(|h| h.to_string())?;
    kezelo.utem(&app);
    kezelo.megse();
    assert_eq!(
        g.get_hiba_szoveg().as_str(),
        "A célfájl már létezik: kep.jpg",
        "a művelet hibája elveszett az új keresés alatt"
    );
    Ok(())
}

/// A 6. lelet: a PicasaPy `move_photo` és a kukába törlés az eltűnt fájlra hibát ad
/// ("A fájl nem létezik: ..."), és a kép a listában marad.
fn eltunt_fajl_proba(nev: &str, kukaba: bool) -> Result<(), String> {
    let munka = MunkaMappa::uj(nev)?;
    let megtartott = munka.0.join("megtartott.jpg");
    let eltunt = munka.0.join("eltunt.jpg");
    ir(&megtartott, b"marad")?;

    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.teszt_kuka_beallit(Some(munka.0.join("Kuka")));
    kezelo.csoportok = vec![pontos_csoport(vec![megtartott, eltunt.clone()])];
    kezelo.slint_csoportok_frissit(&app);

    if kukaba {
        kezelo.lomtarba(&app, 0, None);
    } else {
        kezelo.duplikatumok_mappaba(&app, 0, None);
    }
    muveletre_var(&mut kezelo, &app)?;

    assert_eq!(
        kiirt_nevek(&app),
        vec![vec!["megtartott.jpg".to_owned(), "eltunt.jpg".to_owned()]],
        "az eltűnt fájl sora hiba nélkül kikerült a listából"
    );
    assert_eq!(
        app.global::<DuplikatumAllapot>().get_hiba_szoveg().as_str(),
        format!("A fájl nem létezik: {}", eltunt.display())
    );
    Ok(())
}

#[test]
fn az_eltunt_fajl_athelyezese_hiba_es_a_kep_a_listaban_marad() -> Result<(), String> {
    eltunt_fajl_proba("eltunt-athelyezes", false)
}

#[test]
fn az_eltunt_fajl_torlese_hiba_es_a_kep_a_listaban_marad() -> Result<(), String> {
    eltunt_fajl_proba("eltunt-torles", true)
}

/// Minden jel hat képpont széles, a három pont is: a számolás fejben követhető.
fn hat_keppontos(szoveg: &str) -> f32 {
    szoveg.chars().count() as f32 * 6.0
}

/// A 8. lelet: a Qt `ElideMiddle` szabálya, a név két végéről ugyanannyi jel marad.
#[test]
fn a_hosszu_nev_kozepen_rovidul_a_ket_vege_marad() {
    // 12 jel pontosan kitölti a 72 képpontot: nem rövidül
    assert_eq!(
        nev_kozepen_roviditve("abcdefghijkl", NEV_HELY, hat_keppontos),
        "abcdefghijkl"
    );
    assert_eq!(
        nev_kozepen_roviditve("a1.jpg", NEV_HELY, hat_keppontos),
        "a1.jpg"
    );
    // a három pont mellett 66 képpont marad: öt-öt jel (60) fér, hat-hat (72) nem
    assert_eq!(
        nev_kozepen_roviditve("IMG_20240102 (1).jpg", NEV_HELY, hat_keppontos),
        "IMG_2…).jpg"
    );
    assert_eq!(
        nev_kozepen_roviditve("árvíztűrő tükörfúrógép.jpeg", NEV_HELY, hat_keppontos),
        "árvíz….jpeg"
    );
}

#[test]
fn a_szabad_helyet_pontosan_kitolto_par_mar_nem_fer_be() {
    // a Qt feltétele szigorú: 5,5 képpontos jelekből hat-hat éppen 66 képpont, ez már sok
    let felszeles = |szoveg: &str| {
        szoveg
            .chars()
            .map(|jel| if jel == '…' { 6.0 } else { 5.5 })
            .sum::<f32>()
    };
    assert_eq!(
        nev_kozepen_roviditve("abcdefghijklmn", NEV_HELY, felszeles),
        "abcde…jklmn"
    );
    // ha a három pont sem fér el, egyedül az marad
    assert_eq!(nev_kozepen_roviditve("abcdefgh", 4.0, hat_keppontos), "…");
}

/// A párbeszédben a PicasaPy offscreen képén mért alak jelenik meg (Open Sans, 10 képpont):
/// `crates/pr-app/referencia/picasapy-dedup/picasapy-dedup-hosszunev.png`.
#[test]
fn a_parbeszed_a_hosszu_fajlnevet_a_picasapy_szerint_roviditi() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.csoportok = vec![pontos_csoport(
        [
            "IMG_20240102_123456 (1).jpg",
            "IMG_20240102_123456 (2).jpg",
            "nyaralas_balaton_2024_vegleges_masolat.jpeg",
            "a1.jpg",
        ]
        .map(|nev| Path::new("Mappa").join(nev))
        .to_vec(),
    )];
    kezelo.slint_csoportok_frissit(&app);
    assert_eq!(
        kiirt_nevek(&app),
        vec![vec![
            "IMG_20…1).jpg".to_owned(),
            "IMG_20…2).jpg".to_owned(),
            "nyaral…t.jpeg".to_owned(),
            "a1.jpg".to_owned(),
        ]]
    );
    // a teljes útvonal változatlan: a művelet azzal dolgozik
    let csoport = app
        .global::<DuplikatumAllapot>()
        .get_csoportok()
        .row_data(0)
        .ok_or("nincs csoport")?;
    assert!(csoport
        .kepek
        .iter()
        .any(|kep| kep.ut.ends_with("IMG_20240102_123456 (1).jpg")));
    Ok(())
}

/// A művelet alatt a csoport még látszik: a dupla kattintás nem indít második, hibát adó műveletet.
#[test]
fn a_dupla_kattintas_egy_muvelet_es_nem_ad_hamis_hibat_630() -> Result<(), String> {
    let munka = MunkaMappa::uj("dupla-kattintas")?;
    let marad = munka.0.join("marad.jpg");
    let mozgo = munka.0.join("mozgo.jpg");
    ir(&marad, b"kep")?;
    ir(&mozgo, b"kep")?;
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.csoportok = vec![pontos_csoport(vec![marad.clone(), mozgo.clone()])];
    kezelo.duplikatumok_mappaba(&app, 0, None);
    kezelo.duplikatumok_mappaba(&app, 0, None);
    assert!(
        kezelo.varakozo_muveletek.is_empty(),
        "a második kattintás is sorba állt"
    );
    muveletre_var(&mut kezelo, &app)?;
    assert!(marad.is_file() && !mozgo.exists(), "az áthelyezés elmaradt");
    assert_eq!(app.global::<DuplikatumAllapot>().get_hiba_szoveg(), "");
    Ok(())
}

/// A művelet alatt másik csoportban választott megtartandó kép a művelet végén is az marad, a
/// kért csoport választása pedig nem állítható át a futó kérés alatt.
#[test]
fn a_megtartando_valasztas_tuleli_a_masik_csoport_muveletet_630() -> Result<(), String> {
    let munka = MunkaMappa::uj("valasztas")?;
    let ut = |nev: &str| munka.0.join(nev);
    for nev in ["a1.jpg", "a2.jpg", "b1.jpg", "b2.jpg", "b3.jpg"] {
        ir(&ut(nev), b"kep")?;
    }
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.csoportok = vec![
        pontos_csoport(vec![ut("a1.jpg"), ut("a2.jpg")]),
        pontos_csoport(vec![ut("b1.jpg"), ut("b2.jpg"), ut("b3.jpg")]),
    ];
    kezelo.duplikatumok_mappaba(&app, 0, None);
    kezelo.megtartando(&app, 0, 1);
    assert_eq!(
        kezelo.csoportok[0].kivalasztott, 0,
        "a futó kérés csoportjában átugrott a választás"
    );
    kezelo.megtartando(&app, 1, 2);
    muveletre_var(&mut kezelo, &app)?;

    assert_eq!(kezelo.csoportok.len(), 1);
    assert_eq!(
        kezelo.csoportok[0].kivalasztott, 2,
        "a választás visszaugrott az első képre"
    );
    kezelo.duplikatumok_mappaba(&app, 0, None);
    muveletre_var(&mut kezelo, &app)?;
    assert!(ut("b3.jpg").is_file(), "a megtartani kívánt kép került el");
    assert!(!ut("b1.jpg").exists() && !ut("b2.jpg").exists());
    Ok(())
}

/// Az összeomló háttérszál után a jelzők visszaállnak, és hibaüzenet látszik.
#[test]
fn az_osszeomlo_hatterszal_utan_a_kereso_ujra_hasznalhato_630() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let g = app.global::<DuplikatumAllapot>();
    kezelo.keres_folyamatban = true;
    g.set_keres_folyamatban(true);
    super::hatter::vedett_kereses(kezelo.generacio, &kezelo.hatter_ki, || {
        std::panic::resume_unwind(Box::new("tesztpanik"))
    });
    kezelo.utem(&app);
    assert!(!kezelo.keres_folyamatban && !g.get_keres_folyamatban());
    assert_eq!(g.get_hiba_szoveg(), "A keresés váratlanul leállt.");

    kezelo.muvelet_folyamatban = true;
    super::hatter::vedett_muvelet(&kezelo.hatter_ki, || {
        std::panic::resume_unwind(Box::new("tesztpanik"))
    });
    kezelo.utem(&app);
    assert!(!kezelo.muvelet_folyamatban, "a művelet jelzője beragadt");
    assert!(g.get_hiba_szoveg().contains("A művelet váratlanul leállt."));
    Ok(())
}

/// Ugyanaz a fájl két mappanéven: a feloldás nem viheti el az egyetlen példányt.
#[cfg(unix)]
fn mappalinkes_feloldas(kukaba: bool) -> Result<(), String> {
    let munka = MunkaMappa::uj(&format!("mappalink-{kukaba}"))?;
    let mappa = munka.0.join("kepek");
    let link = munka.0.join("masik-nev");
    fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    std::os::unix::fs::symlink(&mappa, &link).map_err(|h| h.to_string())?;
    let kep = mappa.join("egyetlen.jpg");
    let masolat = mappa.join("masolat.jpg");
    fs::write(&kep, b"az egyetlen peldany").map_err(|h| h.to_string())?;
    fs::write(&masolat, b"az egyetlen peldany").map_err(|h| h.to_string())?;

    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.teszt_kuka_beallit(Some(munka.0.join("Kuka")));
    kezelo.csoportok = vec![pontos_csoport(vec![
        kep.clone(),
        link.join("egyetlen.jpg"),
        masolat.clone(),
    ])];
    if kukaba {
        kezelo.lomtarba(&app, 0, None);
    } else {
        kezelo.duplikatumok_mappaba(&app, 0, None);
    }
    muveletre_var(&mut kezelo, &app)?;

    assert!(kep.is_file(), "az egyetlen példány eltűnt");
    assert!(!masolat.exists(), "a valódi másolat a helyén maradt");
    assert!(
        app.global::<DuplikatumAllapot>()
            .get_hiba_szoveg()
            .contains("maga a megtartandó fájl"),
        "a kihagyott útról nem jelent meg üzenet"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_mappalinken_at_latott_megtartando_fajl_nem_kerul_a_kukaba_630() -> Result<(), String> {
    mappalinkes_feloldas(true)
}

#[cfg(unix)]
#[test]
fn a_mappalinken_at_latott_megtartando_fajl_nem_kerul_at_mas_mappaba_630() -> Result<(), String> {
    mappalinkes_feloldas(false)
}

#[test]
fn a_csoport_belyegkep_nelkul_is_latszik_majd_a_belyegkep_beepul() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.generacio = 3;
    let utak = vec![PathBuf::from("egyik.jpg"), PathBuf::from("masik.jpg")];
    // mindkét üzenet már a sorban áll: egy ütem csak a találatot dolgozza fel
    kezelo
        .hatter_ki
        .send(kereses_kesz(3, vec![utak.clone()]))
        .map_err(|h| h.to_string())?;
    kezelo
        .hatter_ki
        .send(HatterUzenet::Belyegek {
            generacio: 3,
            belyegek: HashMap::from([(
                utak[0].clone(),
                pr_thumbs::belyegkep::Pixelek {
                    szel: 2,
                    mag: 1,
                    rgb: vec![255, 0, 0, 0, 255, 0],
                },
            )]),
        })
        .map_err(|h| h.to_string())?;
    let elso_kep = |app: &AppWindow| {
        let csoportok = app.global::<DuplikatumAllapot>().get_csoportok();
        csoportok.row_data(0).and_then(|c| c.kepek.row_data(0))
    };
    kezelo.utem(&app);
    let kep = elso_kep(&app).ok_or("nincs kép a csoportban")?;
    assert_eq!(
        kep.belyegkep.size().width,
        0,
        "a köztes állapot nem látszott"
    );
    kezelo.utem(&app);
    let kep = elso_kep(&app).ok_or("nincs kép a csoportban")?;
    assert_eq!(kep.belyegkep.size().width, 2, "a bélyegkép nem épült be");
    Ok(())
}

#[test]
fn a_sorban_allo_atfedo_keres_nem_ad_hamis_hibat() -> Result<(), String> {
    let munka = MunkaMappa::uj("atfedo-keres")?;
    let (marad, masik) = (munka.0.join("marad.jpg"), munka.0.join("masik.jpg"));
    ir(&marad, b"kep")?;
    ir(&masik, b"kep")?;
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.muvelet_folyamatban = true;
    kezelo.varakozo_muveletek.push_back(MuveletKerelem {
        megtartando: marad,
        torlendok: vec![PathBuf::from("kozos.jpg"), masik.clone()],
        kukaba: false,
        gyorstar: None,
    });
    kezelo
        .hatter_ki
        .send(HatterUzenet::MuveletKesz {
            feloldott: HashSet::from([PathBuf::from("kozos.jpg")]),
            hibak: Vec::new(),
            frissek: Vec::new(),
        })
        .map_err(|h| h.to_string())?;
    kezelo.utem(&app);
    muveletre_var(&mut kezelo, &app)?;
    assert!(!masik.exists(), "a másik törlendő nem került át");
    assert!(
        app.global::<DuplikatumAllapot>()
            .get_hiba_szoveg()
            .is_empty(),
        "hamis hiba"
    );
    Ok(())
}

#[test]
fn a_felig_sikerult_athelyezes_is_frissit() -> Result<(), String> {
    // a kép átkerül, de a szakasz átvétele ini-hiba miatt bukik: a frissítés nem maradhat el
    let munka = MunkaMappa::uj("felig-athelyezes")?;
    let (marad, mozgo) = (munka.0.join("marad.jpg"), munka.0.join("mozgo.jpg"));
    ir(&marad, b"kep")?;
    ir(&mozgo, b"kep")?;
    ir(&munka.0.join(".picasa.ini"), b"[mozgo.jpg]\nstar=yes\n")?;
    let cel_mappa = munka.0.join("Duplikátumok");
    fs::create_dir_all(cel_mappa.join(".picasa.ini.bak")).map_err(|h| h.to_string())?;
    ir(&cel_mappa.join(".picasa.ini"), b"")?;
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.csoportok = vec![pontos_csoport(vec![marad, mozgo.clone()])];
    kezelo.duplikatumok_mappaba(&app, 0, None);
    muveletre_var(&mut kezelo, &app)?;
    assert!(cel_mappa.join("mozgo.jpg").is_file(), "a kép nem került át");
    assert!(
        !app.global::<DuplikatumAllapot>()
            .get_hiba_szoveg()
            .is_empty(),
        "nincs ini-hiba"
    );
    assert!(kezelo.csoportok.is_empty(), "a csoport a listában maradt");
    let friss: Vec<_> = kezelo.frissek.iter().map(|(ut, _)| ut.clone()).collect();
    assert!(
        friss.contains(&munka.0) && friss.contains(&cel_mappa),
        "a forrás- és célmappa nem frissül: {friss:?}"
    );
    Ok(())
}

#[test]
fn a_kijeloles_felirata_a_darabszamot_koveti() {
    assert_eq!(kijeloles_felirata(0), "Kijelölt képek (nincs)");
    assert_eq!(kijeloles_felirata(1), "Kijelölt képek (nincs)");
    assert_eq!(kijeloles_felirata(2), "Kijelölt képek (2)");
    assert_eq!(kijeloles_felirata(3), "Kijelölt képek (3)");
}

#[test]
fn a_megtartando_kattintas_a_gorgetett_sort_nem_ugratja_vissza() -> Result<(), String> {
    use slint::platform::{PointerEventButton, WindowEvent};
    use slint::{LogicalPosition, Rgb8Pixel};
    let (ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let utak = (0..12)
        .map(|i| PathBuf::from(format!("kep{i}.jpg")))
        .collect();
    kezelo.csoportok = vec![pontos_csoport(utak)];
    kezelo.slint_csoportok_frissit(&app);
    let g = app.global::<DuplikatumAllapot>();
    g.set_hatokor_index(1);
    g.set_nyitva(true);
    let rajz = |ablak: &slint::platform::software_renderer::MinimalSoftwareWindow| {
        slint::platform::update_timers_and_animations();
        let mut puffer = vec![Rgb8Pixel::default(); 1000 * 680];
        ablak.request_redraw();
        ablak.draw_if_needed(|r| {
            r.render(&mut puffer, 1000);
        });
        puffer
    };
    let esemenyt = |x: f32, fajta: u8| {
        let position = LogicalPosition::new(x, 250.0);
        let button = PointerEventButton::Left;
        app.window().dispatch_event(match fajta {
            0 => WindowEvent::PointerPressed { position, button },
            1 => WindowEvent::PointerMoved { position },
            _ => WindowEvent::PointerReleased { position, button },
        });
        slint::platform::update_timers_and_animations();
    };
    rajz(&ablak);
    esemenyt(700.0, 0);
    for x in [650.0, 600.0, 550.0, 500.0, 450.0, 400.0] {
        esemenyt(x, 1);
    }
    esemenyt(400.0, 2);
    let gorgetett = rajz(&ablak);
    esemenyt(230.0, 0);
    esemenyt(230.0, 2);
    let Some(super::DuplikatumEsemeny::Megtartando(ci, ki)) = kezelo.kovetkezo_esemeny() else {
        return Err("a kattintás nem választott megtartandó képet".to_owned());
    };
    assert!(ki > 0, "a sor nem mozdult el, a {ki}. kép jött");
    kezelo.megtartando(&app, ci, ki);
    assert_eq!(kezelo.csoportok[0].kivalasztott, ki as usize);
    let kattintott = rajz(&ablak);
    let eltero = (220..300)
        .flat_map(|y| (330..790).map(move |x| y * 1000 + x))
        .filter(|&i| gorgetett[i] != kattintott[i])
        .count();
    assert_eq!(eltero, 0, "a sor elmozdult a kattintásra");
    Ok(())
}
