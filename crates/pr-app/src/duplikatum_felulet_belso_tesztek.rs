//! A Duplikátum-kereső háttérszálának belső próbái (#630).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::{ImageFormat, Rgb, RgbImage};
use pr_index::duplikatum_gyorsitar::HashKulcs;
use pr_index::Index;
use pr_thumbs::dhash::compute_dhash;
use slint::{ComponentHandle, Model, SharedString};

use super::hatter::{belyegkepek_keszitese, mappak_ujraolvasasa, KepAdat};
use super::{
    keres_hatterszalon, mappak_csereje, CsoportAllapot, DuplikatumKezelo, HatokorCel, HatterUzenet,
};
use crate::duplikatum::PontosCsoport;
use crate::feladat::Sorban;
use crate::felulet_generalt::DuplikatumAllapot;
use crate::kijeloles::Kijeloles;
use crate::munkasok::INDEX_FAJL;
use crate::racsmodell::Allapot;
use crate::ures_allapot::tesztek::probaablak;

pub(super) struct MunkaMappa(pub(super) PathBuf);

impl MunkaMappa {
    pub(super) fn uj(nev: &str) -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?;
        let ut = gyoker
            .join(".tmp")
            .join(format!("pr-dedup-belso-{nev}-{}", std::process::id()));
        if ut.exists() {
            fs::remove_dir_all(&ut).map_err(|h| h.to_string())?;
        }
        fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for MunkaMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn minta(nev: &str) -> Result<PathBuf, String> {
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    Ok(gyoker
        .join("crates/pr-app/referencia/picasapy-dedup/minta")
        .join(nev))
}

#[test]
fn a_gyorstar_kulcsa_a_fajl_mai_allapota_nem_az_index_regi_adata() -> Result<(), String> {
    let munka = MunkaMappa::uj("regi-kulcs")?;
    let mappa = munka.0.join("Mappa");
    let gyorstar = munka.0.join("gyorstar");
    fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    fs::copy(minta("c1.png")?, mappa.join("x.png")).map_err(|h| h.to_string())?;
    fs::copy(minta("c2_mod.jpg")?, mappa.join("y.jpg")).map_err(|h| h.to_string())?;

    // az index és a gyorstár egy korábbi keresés állapotát őrzi
    let mut index = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
    index
        .frissit(&pr_scan::fa_beolvas(&mappa))
        .map_err(|h| h.to_string())?;
    let mut regi: Vec<(HashKulcs, u64)> = Vec::new();
    for kep in index.osszes_kep(true).map_err(|h| h.to_string())? {
        let ertek = compute_dhash(&kep.ut).ok_or("nem számolható dHash")?;
        regi.push(((kep.ut, kep.mtime_ns, kep.meret), ertek));
    }
    index.dhashek_mentese(&regi).map_err(|h| h.to_string())?;
    drop(index);

    // a fájlt azóta lecserélték, az index még a régi méretet és időt tudja
    fs::copy(minta("b1.jpg")?, mappa.join("y.jpg")).map_err(|h| h.to_string())?;

    let (ki, be) = mpsc::channel();
    keres_hatterszalon(
        1,
        HatokorCel::TeljesKonyvtar(Vec::new()),
        true,
        Some(gyorstar),
        Arc::new(AtomicBool::new(false)),
        ki,
    );
    let (pontos, hasonlo) = loop {
        match be.try_recv().map_err(|h| h.to_string())? {
            HatterUzenet::KeresesKesz {
                pontos, hasonlo, ..
            } => break (pontos, hasonlo),
            _ => continue,
        }
    };
    assert!(pontos.is_empty(), "{pontos:?}");
    assert!(hasonlo.is_empty(), "a régi dHash került elő: {hasonlo:?}");
    Ok(())
}

#[test]
fn a_megse_a_belyegkep_keszites_alatt_is_megszakit() -> Result<(), String> {
    let utak = HashSet::from([minta("a1.jpg")?, minta("b1.jpg")?, minta("c1.png")?]);
    let mut hivas = 0;
    let mut kapott = 0;
    let teljes = belyegkepek_keszitese(
        &utak,
        &HashMap::new(),
        None,
        || {
            hivas += 1;
            hivas > 1
        },
        |adag| kapott += adag.len(),
    );
    assert!(!teljes);
    assert_eq!(hivas, 2, "a megszakítás után is készült bélyegkép");
    assert_eq!(kapott, 1, "a kész bélyegkép nem ment ki adagban");
    let mut kapott = 0;
    let teljes = belyegkepek_keszitese(
        &utak,
        &HashMap::new(),
        None,
        || false,
        |adag| kapott += adag.len(),
    );
    assert!(teljes);
    assert_eq!(kapott, 3);
    Ok(())
}

#[test]
fn a_talalatok_a_belyegkepek_elott_erkeznek_es_azok_utolag_tolodnek() -> Result<(), String> {
    let munka = MunkaMappa::uj("azonnali-talalat")?;
    let mappa = munka.0.join("Mappa");
    fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    let mut kepek = Vec::new();
    for nev in ["egyik.jpg", "masik.jpg"] {
        let ut = mappa.join(nev);
        let meret = fs::copy(minta("a1.jpg")?, &ut).map_err(|h| h.to_string())?;
        kepek.push(KepAdat {
            ut,
            mtime_ns: 1,
            meret,
        });
    }
    let (ki, be) = mpsc::channel();
    let cel = HatokorCel::TeljesKonyvtar(kepek);
    keres_hatterszalon(7, cel, false, None, Arc::new(AtomicBool::new(false)), ki);
    let mut sorrend = String::new();
    let mut belyeg_db = 0;
    for uzenet in be.try_iter() {
        match uzenet {
            HatterUzenet::KeresesKesz { pontos, .. } => {
                assert_eq!(pontos.len(), 1, "nem érkezett pontos csoport");
                sorrend.push('t');
            }
            HatterUzenet::Belyegek { belyegek, .. } => {
                belyeg_db += belyegek.len();
                sorrend.push('b');
            }
            _ => {}
        }
    }
    assert!(sorrend.starts_with('t'), "sorrend: {sorrend}");
    assert_eq!(belyeg_db, 2, "nem töltődött be mindkét bélyegkép");
    Ok(())
}

#[test]
fn feloldas_utan_csak_az_erintett_mappa_olvasodik_ujra() -> Result<(), String> {
    let munka = MunkaMappa::uj("erintett")?;
    let egyik = munka.0.join("egyik");
    let masik = munka.0.join("masik");
    for mappa in [&egyik, &masik, &egyik.join("al")] {
        fs::create_dir_all(mappa).map_err(|h| h.to_string())?;
    }
    for ut in [
        egyik.join("marad.jpg"),
        egyik.join("megy.jpg"),
        masik.join("regi.jpg"),
    ] {
        fs::copy(minta("a1.jpg")?, ut).map_err(|h| h.to_string())?;
    }
    fs::copy(minta("a1.jpg")?, egyik.join("al").join("al.jpg")).map_err(|h| h.to_string())?;
    let regiek = pr_scan::fa_beolvas(&munka.0);

    fs::remove_file(egyik.join("megy.jpg")).map_err(|h| h.to_string())?;
    // a nem érintett mappa változását nem a feloldás veszi észre
    fs::remove_file(masik.join("regi.jpg")).map_err(|h| h.to_string())?;
    let frissek = mappak_ujraolvasasa(&BTreeSet::from([egyik.clone()]), &[]);
    assert_eq!(frissek.len(), 1);
    assert_eq!(frissek[0].1.len(), 1, "az almappa nem olvasandó újra");

    let uj = mappak_csereje(&regiek, &frissek);
    let utak: Vec<PathBuf> = uj
        .iter()
        .flat_map(|m| m.fotok.iter().map(|f| f.ut.clone()))
        .collect();
    assert_eq!(
        utak,
        vec![
            egyik.join("marad.jpg"),
            egyik.join("al").join("al.jpg"),
            masik.join("regi.jpg"),
        ]
    );
    Ok(())
}

/// A megszakított keresés utáni keresés a már elemzett képekről folytatja: a tárolt dHash-t
/// használja. Ezt egy szándékosan a másik kép lenyomatával előre eltett érték mutatja meg.
#[test]
fn a_kovetkezo_kereses_a_tarolt_lenyomatot_hasznalja() -> Result<(), String> {
    let munka = MunkaMappa::uj("folytatas")?;
    let mappa = munka.0.join("Mappa");
    let gyorstar = munka.0.join("gyorstar");
    fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    fs::copy(minta("a1.jpg")?, mappa.join("a.jpg")).map_err(|h| h.to_string())?;
    fs::copy(minta("b1.jpg")?, mappa.join("b.jpg")).map_err(|h| h.to_string())?;

    let mut index = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
    index
        .frissit(&pr_scan::fa_beolvas(&mappa))
        .map_err(|h| h.to_string())?;
    let b_lenyomata = compute_dhash(&mappa.join("b.jpg")).ok_or("nem számolható dHash")?;
    let a = index
        .osszes_kep(true)
        .map_err(|h| h.to_string())?
        .into_iter()
        .find(|kep| kep.ut.ends_with("a.jpg"))
        .ok_or("az index nem ismeri az a.jpg-t")?;
    index
        .dhashek_mentese(&[((a.ut, a.mtime_ns, a.meret), b_lenyomata)])
        .map_err(|h| h.to_string())?;
    drop(index);

    let (ki, be) = mpsc::channel();
    keres_hatterszalon(
        1,
        HatokorCel::TeljesKonyvtar(Vec::new()),
        true,
        Some(gyorstar),
        Arc::new(AtomicBool::new(false)),
        ki,
    );
    let hasonlo = loop {
        match be.try_recv().map_err(|h| h.to_string())? {
            HatterUzenet::KeresesKesz { hasonlo, .. } => break hasonlo,
            _ => continue,
        }
    };
    assert_eq!(hasonlo.len(), 1, "a tárolt lenyomat nem került elő");
    assert_eq!(hasonlo[0].max_tavolsag, 0);
    Ok(())
}

#[test]
fn ha_a_hatterszal_nem_indul_el_a_jelzo_nem_ragad_be_es_uzenet_latszik() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let hiba = std::io::Error::other("elfogyott az erőforrás");
    let g = app.global::<DuplikatumAllapot>();

    kezelo.keres_folyamatban = true;
    g.set_keres_folyamatban(true);
    kezelo.keresoszal_nem_indult(&app, &hiba);
    assert!(!kezelo.keres_folyamatban);
    assert!(!g.get_keres_folyamatban());
    assert!(g.get_hiba_szoveg().contains("elfogyott az erőforrás"));

    kezelo.muvelet_folyamatban = true;
    g.set_hiba_szoveg(SharedString::default());
    kezelo.muveletszal_nem_indult(&app, &hiba);
    assert!(!kezelo.muvelet_folyamatban);
    assert!(g.get_hiba_szoveg().contains("elfogyott az erőforrás"));
    Ok(())
}

#[test]
fn a_csak_rejtett_kepeket_tartalmazo_konyvtar_nem_ad_talalatot() -> Result<(), String> {
    let munka = MunkaMappa::uj("rejtett")?;
    let mappa = munka.0.join("Mappa");
    let gyorstar = munka.0.join("gyorstar");
    fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    let mut tartalek = Vec::new();
    for nev in ["x.jpg", "y.jpg"] {
        let ut = mappa.join(nev);
        let meret = fs::copy(minta("a1.jpg")?, &ut).map_err(|h| h.to_string())?;
        tartalek.push((ut, meret));
    }
    // az index a rejtett képek nélkül üres választ ad, a főablak listája viszont ismeri őket
    drop(Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?);
    let kepek = || -> Vec<KepAdat> {
        tartalek
            .iter()
            .map(|(ut, meret)| KepAdat {
                ut: ut.clone(),
                mtime_ns: 1,
                meret: *meret,
            })
            .collect()
    };
    for cel in [
        HatokorCel::Mappa(mappa.clone(), kepek()),
        HatokorCel::TeljesKonyvtar(kepek()),
    ] {
        let (ki, be) = mpsc::channel();
        keres_hatterszalon(
            1,
            cel,
            false,
            Some(gyorstar.clone()),
            Arc::new(AtomicBool::new(false)),
            ki,
        );
        let kesz = be.try_iter().find_map(|uzenet| match uzenet {
            HatterUzenet::KeresesKesz {
                pontos,
                hasonlo,
                hiba,
                ..
            } => Some((pontos.len(), hasonlo.len(), hiba)),
            _ => None,
        });
        assert_eq!(kesz, Some((0, 0, None)), "rejtett kép került elő");
    }
    Ok(())
}

fn harmas_csoport() -> CsoportAllapot {
    CsoportAllapot {
        tavolsag: Some(4),
        kivalasztott: 0,
        utak: ["a.jpg", "b.jpg", "c.jpg"].map(PathBuf::from).to_vec(),
    }
}

#[test]
fn a_reszben_feloldott_csoport_felirata_a_maradek_darabszamot_mutatja() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.csoportok = vec![harmas_csoport()];
    kezelo.slint_csoportok_frissit(&app);
    let cim = || {
        app.global::<DuplikatumAllapot>()
            .get_csoportok()
            .row_data(0)
            .map(|csoport| csoport.cim.to_string())
    };
    assert_eq!(cim().as_deref(), Some("Hasonló képek (3, távolság: 4)"));

    // a művelet régebbi keresésből indult: a már eltűnt kép akkor sem maradhat a listában
    kezelo.generacio = 7;
    kezelo
        .hatter_ki
        .send(HatterUzenet::MuveletKesz {
            feloldott: HashSet::from([PathBuf::from("b.jpg")]),
            hibak: Vec::new(),
            frissek: Vec::new(),
        })
        .map_err(|h| h.to_string())?;
    kezelo.utem(&app);
    assert_eq!(cim().as_deref(), Some("Hasonló képek (2, távolság: 4)"));
    Ok(())
}

#[test]
fn a_megszakitott_uj_kereses_megtartja_a_korabbi_talalatokat() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
    let kijeloles = Kijeloles::uj();
    kezelo.csoportok = vec![harmas_csoport()];
    kezelo.slint_csoportok_frissit(&app);
    let g = app.global::<DuplikatumAllapot>();

    g.set_hatokor_index(2);
    kezelo.kereses_inditasa(&app, &allapot, &kijeloles, None);
    assert!(g.get_keres_folyamatban(), "nem indult keresés");
    assert_eq!(g.get_csoportok().row_count(), 1, "az indítás kiürítette");

    // a valódi szál eredménye helyett a megszakítás üzenete érkezik
    let (hatter_ki, hatter_be) = mpsc::channel();
    kezelo.hatter_ki = hatter_ki;
    kezelo.hatter_be = hatter_be;
    kezelo
        .hatter_ki
        .send(HatterUzenet::KeresesKesz {
            generacio: kezelo.generacio,
            pontos: Vec::new(),
            hasonlo: Vec::new(),
            megszakitva: true,
            hiba: None,
        })
        .map_err(|h| h.to_string())?;
    kezelo.utem(&app);
    assert!(!g.get_keres_folyamatban());
    assert_eq!(g.get_csoportok().row_count(), 1, "a Mégse kiürítette");
    Ok(())
}

#[test]
fn kivalasztott_mappa_nelkul_a_mappa_hatokor_uzenetet_ad() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
    let g = app.global::<DuplikatumAllapot>();
    app.set_aktiv_mappa(-1);
    g.set_hatokor_index(1);
    kezelo.kereses_inditasa(&app, &allapot, &Kijeloles::uj(), None);
    assert!(!g.get_keres_folyamatban(), "elindult a keresés");
    assert_eq!(
        g.get_hiba_szoveg().as_str(),
        "Válassz mappát, amelyben duplikátumokat keresünk."
    );
    Ok(())
}

#[test]
fn tdd630_a_hianyzo_megtartando_mellett_nem_kerulhet_a_kep_a_kukaba() -> Result<(), String> {
    let munka = MunkaMappa::uj("hianyzo-megtartando")?;
    let kuka = munka.0.join("Kuka");
    let torlendo = munka.0.join("megmarado.jpg");
    fs::write(&torlendo, b"az utolso letezo peldany").map_err(|h| h.to_string())?;

    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.teszt_kuka_beallit(Some(kuka.clone()));
    kezelo.csoportok = vec![CsoportAllapot {
        tavolsag: None,
        kivalasztott: 0,
        utak: vec![munka.0.join("mar-nem-letezik.jpg"), torlendo.clone()],
    }];

    kezelo.lomtarba(&app, 0, None);
    let hatarido = Instant::now() + Duration::from_secs(5);
    while kezelo.muvelet_folyamatban {
        kezelo.utem(&app);
        if Instant::now() >= hatarido {
            return Err("a törlési művelet nem fejeződött be".to_owned());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    kezelo.utem(&app);

    assert!(torlendo.is_file(), "az utolsó létező példány eltűnt");
    assert!(
        !kuka.join("files").join("megmarado.jpg").exists(),
        "az utolsó példány a Kukába került"
    );
    assert!(
        app.global::<DuplikatumAllapot>()
            .get_hiba_szoveg()
            .contains("megtartandó"),
        "a hiányzó megtartandó képről nem jelent meg hiba"
    );
    Ok(())
}

#[test]
fn tdd630_a_regi_kereses_nem_hozza_vissza_a_mar_feloldott_kepet() -> Result<(), String> {
    let munka = MunkaMappa::uj("elavult-talalat")?;
    let megtartott = munka.0.join("megtartott.jpg");
    let feloldott = munka.0.join("feloldott.jpg");
    fs::write(&megtartott, b"marad").map_err(|h| h.to_string())?;
    fs::write(&feloldott, b"feloldott kep").map_err(|h| h.to_string())?;

    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.csoportok = vec![CsoportAllapot {
        tavolsag: None,
        kivalasztott: 0,
        utak: vec![megtartott.clone(), feloldott.clone()],
    }];
    kezelo.keres_folyamatban = true;
    app.global::<DuplikatumAllapot>()
        .set_keres_folyamatban(true);
    let regi_generacio = kezelo.generacio;

    kezelo.duplikatumok_mappaba(&app, 0, None);
    let hatarido = Instant::now() + Duration::from_secs(5);
    while kezelo.muvelet_folyamatban {
        kezelo.utem(&app);
        if Instant::now() >= hatarido {
            return Err("a feloldási művelet nem fejeződött be".to_owned());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    kezelo.utem(&app);
    assert!(
        munka.0.join("Duplikátumok").join("feloldott.jpg").is_file(),
        "a teszt nem oldotta fel a régi keresési képet"
    );

    // Egy új fájl ugyanazon az útvonalon ne tegye a korábbi keresési eredményt érvényessé.
    fs::write(&feloldott, b"masik kep ugyanazon az utvonalon").map_err(|h| h.to_string())?;
    kezelo
        .hatter_ki
        .send(HatterUzenet::KeresesKesz {
            generacio: regi_generacio,
            pontos: vec![PontosCsoport {
                tartalom_hash: "elavult".to_owned(),
                utak: vec![feloldott, megtartott],
            }],
            hasonlo: Vec::new(),
            megszakitva: false,
            hiba: None,
        })
        .map_err(|h| h.to_string())?;

    kezelo.utem(&app);
    assert_eq!(
        app.global::<DuplikatumAllapot>()
            .get_csoportok()
            .row_count(),
        0,
        "az elavult keresés visszahozta a már feloldott képet"
    );
    Ok(())
}

#[test]
fn tdd630_index_megnyitasi_hiba_lathato_es_nem_hasznalja_a_tartaleklistat() -> Result<(), String> {
    let munka = MunkaMappa::uj("hibas-index")?;
    let mappa = munka.0.join("Mappa");
    let gyorstar = munka.0.join("gyorstar");
    fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    fs::write(&gyorstar, b"az index gyoker helyen fajl van").map_err(|h| h.to_string())?;
    let egyik = mappa.join("egyik.jpg");
    let masik = mappa.join("masik.jpg");
    fs::copy(minta("a1.jpg")?, &egyik).map_err(|h| h.to_string())?;
    fs::copy(minta("a1.jpg")?, &masik).map_err(|h| h.to_string())?;
    let tartalek = [egyik, masik]
        .into_iter()
        .map(|ut| {
            let adat = fs::metadata(&ut).map_err(|h| h.to_string())?;
            Ok(KepAdat {
                ut,
                mtime_ns: pr_scan::modositasi_ido_ns(&adat),
                meret: adat.len(),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    let (ki, be) = mpsc::channel();
    keres_hatterszalon(
        1,
        HatokorCel::TeljesKonyvtar(tartalek),
        false,
        Some(gyorstar),
        Arc::new(AtomicBool::new(false)),
        ki,
    );
    let kesz = be
        .try_iter()
        .find_map(|uzenet| match uzenet {
            HatterUzenet::KeresesKesz {
                pontos,
                hasonlo,
                hiba,
                ..
            } => Some((pontos.len(), hasonlo.len(), hiba)),
            _ => None,
        })
        .ok_or("nem érkezett keresési eredmény")?;
    assert_eq!(
        kesz.0 + kesz.1,
        0,
        "az indexhibakor használt a tartaléklista"
    );
    assert!(
        kesz.2.is_some_and(|hiba| !hiba.is_empty()),
        "nem látszik az indexhiba"
    );
    Ok(())
}

#[test]
fn tdd630_a_duplikatum_belyegkep_a_picasa_szerkesztesevel_keszul() -> Result<(), String> {
    let munka = MunkaMappa::uj("szerkesztett-belyeg")?;
    let mappa = munka.0.join("Mappa");
    let gyorstar = munka.0.join("gyorstar");
    fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    let ut = mappa.join("kep.png");
    let kep = RgbImage::from_fn(160, 80, |x, y| match (x < 80, y < 40) {
        (true, true) => Rgb([220, 30, 30]),
        (false, true) => Rgb([30, 220, 30]),
        (true, false) => Rgb([30, 30, 220]),
        (false, false) => Rgb([220, 220, 30]),
    });
    kep.save_with_format(&ut, ImageFormat::Png)
        .map_err(|h| h.to_string())?;
    fs::write(
        mappa.join(".picasa.ini"),
        "[kep.png]\r\nfilters=bw=1;\r\nrotate=rotate(1)\r\n",
    )
    .map_err(|h| h.to_string())?;
    let adat = fs::metadata(&ut).map_err(|h| h.to_string())?;
    let foto = crate::munkasok::Foto {
        ut: ut.clone(),
        mtime_ns: pr_scan::modositasi_ido_ns(&adat),
        meret: adat.len(),
    };
    let szerkesztesek = crate::belyeg_szerkesztes::Szerkesztesek::uj();
    let szerkesztes = szerkesztesek.olvas(&ut);
    let elvart =
        crate::belyeg_szerkesztes::belyegkep_szerkesztve(&foto, &gyorstar, &szerkesztes, |_| {})?;
    let mut kapott = None;
    belyegkepek_keszitese(
        &HashSet::from([ut.clone()]),
        &HashMap::from([(ut.clone(), (foto.mtime_ns, foto.meret))]),
        Some(&gyorstar),
        || false,
        |mut adag| kapott = adag.remove(&ut),
    );
    let kapott = kapott.ok_or("nem készült bélyegkép")?;

    assert_eq!(
        (kapott.szel, kapott.mag),
        (elvart.szel, elvart.mag),
        "a bélyegkép nem követte a forgatott képarányt"
    );
    let (pixelek, maradek) = kapott.rgb.as_chunks::<3>();
    assert!(maradek.is_empty(), "hibás bélyegképadat");
    assert!(
        pixelek
            .iter()
            .all(|px| { px[0].abs_diff(px[1]) <= 3 && px[1].abs_diff(px[2]) <= 3 }),
        "a bélyegkép nem alkalmazta a fekete-fehér szerkesztést"
    );
    Ok(())
}

#[test]
fn tdd630_a_masodik_muveletkeres_a_futo_utan_is_elindul() -> Result<(), String> {
    let munka = MunkaMappa::uj("muvelet-sor")?;
    let elso = munka.0.join("Elso");
    let masodik = munka.0.join("Masodik");
    fs::create_dir_all(&elso).map_err(|h| h.to_string())?;
    fs::create_dir_all(&masodik).map_err(|h| h.to_string())?;
    let marad = masodik.join("marad.jpg");
    let mozog = masodik.join("mozog.jpg");
    fs::write(&marad, b"marad").map_err(|h| h.to_string())?;
    fs::write(&mozog, b"mozog").map_err(|h| h.to_string())?;

    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.csoportok = vec![
        CsoportAllapot {
            tavolsag: None,
            kivalasztott: 0,
            utak: vec![elso.join("a.jpg"), elso.join("b.jpg")],
        },
        CsoportAllapot {
            tavolsag: None,
            kivalasztott: 0,
            utak: vec![marad, mozog.clone()],
        },
    ];
    kezelo.muvelet_folyamatban = true;
    kezelo.duplikatumok_mappaba(&app, 1, None);
    kezelo
        .hatter_ki
        .send(HatterUzenet::MuveletKesz {
            feloldott: HashSet::new(),
            hibak: Vec::new(),
            frissek: Vec::new(),
        })
        .map_err(|h| h.to_string())?;
    kezelo.utem(&app);

    let cel = masodik.join("Duplikátumok").join("mozog.jpg");
    let hatarido = Instant::now() + Duration::from_secs(5);
    while mozog.exists() {
        kezelo.utem(&app);
        if Instant::now() >= hatarido {
            return Err("a várakozó művelet nem indult el".to_owned());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(cel.is_file(), "a második művelet fájlja nem került át");
    Ok(())
}

#[test]
fn tdd630_a_hiba_scopevaltaskor_megmarad_es_uj_keresesnel_torlodik() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
    let g = app.global::<DuplikatumAllapot>();
    g.set_hiba_szoveg("korábbi hiba".into());
    kezelo.hatokor_valtozott(&app, 2);
    assert_eq!(g.get_hiba_szoveg().as_str(), "korábbi hiba");

    kezelo.kereses_inditasa(&app, &allapot, &Kijeloles::uj(), None);
    assert!(
        g.get_hiba_szoveg().is_empty(),
        "az új keresés nem törölte a hibát"
    );
    kezelo.megse();
    Ok(())
}

#[test]
fn tdd630_az_elso_kereses_felirata_kereses() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
    app.global::<DuplikatumAllapot>().set_hatokor_index(2);

    kezelo.kereses_inditasa(&app, &allapot, &Kijeloles::uj(), None);
    assert_eq!(
        app.global::<DuplikatumAllapot>()
            .get_haladas_szoveg()
            .as_str(),
        "Keresés…"
    );
    kezelo.megse();
    Ok(())
}

#[test]
fn tdd630_a_regi_kereses_haladasa_nem_irja_felul_az_ujat() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let g = app.global::<DuplikatumAllapot>();
    kezelo.generacio = 7;
    kezelo.keres_folyamatban = true;
    g.set_keres_folyamatban(true);
    g.set_haladas_szoveg("Keresés…".into());
    kezelo
        .hatter_ki
        .send(HatterUzenet::Haladas {
            generacio: 6,
            fazis: crate::duplikatum::KeresesFazis::Pontos,
            kesz: 7,
            osszes: 20,
        })
        .map_err(|h| h.to_string())?;

    kezelo.utem(&app);
    assert_eq!(g.get_haladas_szoveg().as_str(), "Keresés…");
    Ok(())
}

#[test]
fn tdd630_a_muvelet_inditasa_nem_torli_a_keresesi_hibat() -> Result<(), String> {
    let munka = MunkaMappa::uj("hiba-muvelet")?;
    let megtartott = munka.0.join("megtartott.jpg");
    let mozgo = munka.0.join("mozgo.jpg");
    fs::write(&megtartott, b"marad").map_err(|h| h.to_string())?;
    fs::write(&mozgo, b"mozog").map_err(|h| h.to_string())?;
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.csoportok = vec![CsoportAllapot {
        tavolsag: None,
        kivalasztott: 0,
        utak: vec![megtartott, mozgo],
    }];
    let g = app.global::<DuplikatumAllapot>();
    g.set_hiba_szoveg("korábbi hiba".into());

    kezelo.duplikatumok_mappaba(&app, 0, None);
    assert_eq!(g.get_hiba_szoveg().as_str(), "korábbi hiba");
    let hatarido = Instant::now() + Duration::from_secs(5);
    while kezelo.muvelet_folyamatban {
        kezelo.utem(&app);
        if Instant::now() >= hatarido {
            return Err("a háttérművelet nem fejeződött be".to_owned());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}
