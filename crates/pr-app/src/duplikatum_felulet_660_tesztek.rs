//! A #660 mappa-hatókör próbái: gyökér- és évsornál az utoljára megnyitott mappa marad aktív,
//! elrejtéskor és eltávolításkor ürül, átnevezéskor az új útra áll.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use slint::{Model, ModelRc, VecModel};

use super::*;
use crate::mappakezelo_felulet::Valtozas;
use crate::munkasok::Eredmeny;

#[test]
fn a_mappa_hatokor_gyoker_es_ev_sorrol_is_a_legutobbi_mappat_keresi_675() -> Result<(), String> {
    a_mappa_hatokor_gyoker_es_ev_sorrol_is_a_legutobbi_mappat_keresi(675)
}

#[test]
fn a_mappa_hatokor_gyoker_es_ev_sorrol_is_a_legutobbi_mappat_keresi_680() -> Result<(), String> {
    a_mappa_hatokor_gyoker_es_ev_sorrol_is_a_legutobbi_mappat_keresi(680)
}

#[test]
fn a_mappa_hatokor_gyoker_es_ev_sorrol_is_a_legutobbi_mappat_keresi_685() -> Result<(), String> {
    a_mappa_hatokor_gyoker_es_ev_sorrol_is_a_legutobbi_mappat_keresi(685)
}

fn a_mappa_hatokor_gyoker_es_ev_sorrol_is_a_legutobbi_mappat_keresi(
    magassag: u32,
) -> Result<(), String> {
    let alap = TesztKonyvtar::uj(&format!("legutobbi-{magassag}"))?;
    let (mut proba, lib, _gyorstar) = betolt(magassag, &alap, None, |lib| {
        let mappa = lib.join("B");
        masol_minta("a1.jpg", &mappa.join("b1.jpg"))?;
        masol_minta("a1.jpg", &mappa.join("b2.jpg"))
    })?;
    let b = lib.join("B");
    let b_index = proba
        .kezelo
        .allapot
        .borrow()
        .mappa_index_ut(&b.to_string_lossy())
        .ok_or("hiányzik a B mappa")?;
    proba.kezelo.valassz_mappat(&proba.app, b_index);
    proba.kezelo.utem(&proba.app);

    for sorfajta in ["root", "year"] {
        proba
            .app
            .set_mappak(ModelRc::new(VecModel::from(vec![crate::MappaElem {
                fajta: sorfajta.into(),
                nev: "Próba sor".into(),
                ..crate::MappaElem::default()
            }])));
        proba.app.set_aktiv_mappa(0);
        proba
            .app
            .global::<DuplikatumAllapot>()
            .invoke_nyitas_kerve();
        proba.kezelo.utem(&proba.app);
        varj_feltetelre(&mut proba, |p| {
            let g = p.app.global::<DuplikatumAllapot>();
            !g.get_keres_folyamatban()
                && (g.get_csoportok().row_count() > 0 || !g.get_hiba_szoveg().is_empty())
        })?;

        let g = proba.app.global::<DuplikatumAllapot>();
        assert_eq!(
            g.get_csoportok().row_count(),
            1,
            "a {sorfajta} sor az aktív mappa útvonalát felülírta: {}",
            g.get_hiba_szoveg()
        );
        let csoport = g.get_csoportok().row_data(0).ok_or("hiányzó csoport")?;
        assert!(
            csoport
                .kepek
                .iter()
                .all(|kep| Path::new(kep.ut.as_str()).starts_with(&b)),
            "nem a legutóbbi B mappát vizsgálta {sorfajta} sornál"
        );
        kattints_a_bezarasra(&mut proba);
        assert!(
            !proba.app.global::<DuplikatumAllapot>().get_nyitva(),
            "a próba párbeszéd nem zárult be"
        );
    }
    Ok(())
}

const VALASSZ_MAPPAT: &str = "Válassz mappát, amelyben duplikátumokat keresünk.";

/// A képtár, benne a megadott mappák mindegyikében két bájtra azonos képpel.
struct Kornyezet {
    proba: Proba,
    lib: PathBuf,
    gyorstar: PathBuf,
    // utoljára: a mappa a program megszűnése után törlődik
    _alap: TesztKonyvtar,
}

fn kornyezet(nev: &str, mappak: &[&str]) -> Result<Kornyezet, String> {
    let alap = TesztKonyvtar::uj(nev)?;
    let (proba, lib, gyorstar) = betolt(680, &alap, None, |lib| {
        for mappa in mappak {
            masol_minta("a1.jpg", &lib.join(mappa).join("k1.jpg"))?;
            masol_minta("a1.jpg", &lib.join(mappa).join("k2.jpg"))?;
        }
        Ok(())
    })?;
    Ok(Kornyezet {
        proba,
        lib,
        gyorstar,
        _alap: alap,
    })
}

fn valassz(proba: &mut Proba, mappa: &Path) -> Result<(), String> {
    let index = proba
        .kezelo
        .allapot
        .borrow()
        .mappa_index_ut(&mappa.to_string_lossy())
        .ok_or_else(|| format!("hiányzik a mappa: {}", mappa.display()))?;
    proba.kezelo.valassz_mappat(&proba.app, index);
    proba.kezelo.utem(&proba.app);
    Ok(())
}

/// Megnyitja a párbeszédet, megvárja a keresést, majd bezárja. A találatok mappáit és a hibát adja.
fn keres_es_bezar(proba: &mut Proba) -> Result<(Vec<PathBuf>, String), String> {
    proba
        .app
        .global::<DuplikatumAllapot>()
        .invoke_nyitas_kerve();
    proba.kezelo.utem(&proba.app);
    varj_feltetelre(proba, |p| {
        let g = p.app.global::<DuplikatumAllapot>();
        g.get_nyitva() && !g.get_keres_folyamatban()
    })?;
    let g = proba.app.global::<DuplikatumAllapot>();
    let mut mappak: Vec<PathBuf> = g
        .get_csoportok()
        .iter()
        .flat_map(|csoport| csoport.kepek.iter().collect::<Vec<_>>())
        .filter_map(|kep| Path::new(kep.ut.as_str()).parent().map(Path::to_path_buf))
        .collect();
    mappak.dedup();
    let hiba = g.get_hiba_szoveg().to_string();
    g.invoke_bezaras_kerve();
    proba.kezelo.utem(&proba.app);
    Ok((mappak, hiba))
}

fn nincs_aktiv_mappa(proba: &mut Proba, mikor: &str) -> Result<(), String> {
    let (mappak, hiba) = keres_es_bezar(proba)?;
    assert_eq!(hiba, VALASSZ_MAPPAT, "{mikor}: a keresés elindult");
    assert!(mappak.is_empty(), "{mikor}: maradt találat: {mappak:?}");
    Ok(())
}

fn ures_eredmeny(proba: &mut Proba, mikor: &str) -> Result<(), String> {
    let (mappak, hiba) = keres_es_bezar(proba)?;
    assert!(hiba.is_empty(), "{mikor}: váratlan hiba: {hiba}");
    assert!(mappak.is_empty(), "{mikor}: maradt találat: {mappak:?}");
    Ok(())
}

fn csak_itt_keres(proba: &mut Proba, mappa: &Path, mikor: &str) -> Result<(), String> {
    let (mappak, hiba) = keres_es_bezar(proba)?;
    assert_eq!(mappak, vec![mappa.to_path_buf()], "{mikor}: {hiba}");
    Ok(())
}

/// A lemez mai állapota a mappafigyelő útján: a program a különbséget kapja, az indexet a saját
/// keresőszála írja. A próba nem ír az indexbe, mert egy késve induló korábbi írás felülírná.
fn lemez_valtozott(k: &mut Kornyezet, regi: &[pr_scan::Mappa]) -> Result<(), String> {
    let uj = pr_scan::fa_beolvas(&k.lib);
    let utak = |mappak: &[pr_scan::Mappa]| -> BTreeSet<PathBuf> {
        let fotok = mappak.iter().flat_map(|mappa| &mappa.fotok);
        fotok.map(|foto| foto.ut.clone()).collect()
    };
    let vart = utak(&uj);
    let valtozasok = pr_scan::kulonbseg(regi, &uj);
    k.proba.kezelo.egy_eredmeny(
        &k.proba.app,
        Eredmeny::Valtozasok {
            valtozasok,
            mappak: uj,
        },
    );
    let index = Index::megnyit(&k.gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
    let hatarido = Instant::now() + Duration::from_secs(30);
    loop {
        let kepek = index.osszes_kep(true).map_err(|h| h.to_string())?;
        if kepek.into_iter().map(|kep| kep.ut).collect::<BTreeSet<_>>() == vart {
            return Ok(());
        }
        if Instant::now() > hatarido {
            return Err("a keresőszál nem írta be a változást az indexbe".into());
        }
        k.proba.kezelo.utem(&k.proba.app);
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn rejtett_mappak_erkeztek(proba: &mut Proba, mappak: &[&Path]) {
    let adatok = crate::albumok_olvasas::RejtettAdatok {
        mappak: mappak.iter().map(|ut| ut.to_path_buf()).collect(),
        ..Default::default()
    };
    proba
        .kezelo
        .egy_eredmeny(&proba.app, Eredmeny::RejtettMappak(Ok(adatok)));
}

/// PicasaPy `toggleFolderHidden`: az elrejtett aktív mappa elenged, ha a rejtettek nem látszanak.
#[test]
fn az_elrejtett_aktiv_mappan_nem_indul_kereses_660() -> Result<(), String> {
    let mut k = kornyezet("rejtes", &["B"])?;
    let b = k.lib.join("B");
    valassz(&mut k.proba, &b)?;
    let oldalsav = std::rc::Rc::clone(&k.proba.kezelo.oldalsav_kezelo);

    oldalsav
        .borrow_mut()
        .rejtettek_latszanak(&k.proba.app, true);
    rejtett_mappak_erkeztek(&mut k.proba, &[&b]);
    csak_itt_keres(&mut k.proba, &b, "látszó rejtett mappa")?;

    rejtett_mappak_erkeztek(&mut k.proba, &[]);
    oldalsav
        .borrow_mut()
        .rejtettek_latszanak(&k.proba.app, false);
    rejtett_mappak_erkeztek(&mut k.proba, &[&b]);
    nincs_aktiv_mappa(&mut k.proba, "elrejtés")
}

/// PicasaPy: a nem figyelt gyökérként kizárt aktív mappa a `currentFolder` marad (#735), a
/// lemezről eltűnt mappa elenged.
#[test]
fn a_kizart_aktiv_mappa_marad_735_a_lemezrol_torolt_kiurul_660() -> Result<(), String> {
    // az E mappa végig megmarad: a teljesen kiürülő képtár helyett a program a korábbit tartja meg
    let mut k = kornyezet("eltavolitas", &["B", "C", "D", "E"])?;
    let [b, c, d] = ["B", "C", "D"].map(|nev| k.lib.join(nev));
    let figyelt = vec![k.lib.to_string_lossy().into_owned()];
    let kizaras = |k: &mut Kornyezet, mappak: &[&Path]| -> Result<(), String> {
        let kizart = mappak
            .iter()
            .map(|ut| ut.to_string_lossy().into_owned())
            .collect();
        k.proba.kezelo.mappakezelo_valtozas(
            &k.proba.app,
            Valtozas::Beallitasok(figyelt.clone(), kizart, figyelt.clone()),
        );
        crate::munkasok::picasa::kizaras_szalak::bevar()?;
        k.proba.kezelo.utem(&k.proba.app);
        Ok(())
    };

    valassz(&mut k.proba, &b)?;
    kizaras(&mut k, &[&c])?;
    csak_itt_keres(&mut k.proba, &b, "más mappa eltávolítása")?;
    kizaras(&mut k, &[&c, &b])?;
    // PicasaPy `removeFolder` nem figyelt gyökérnél (mérve, #735): a `currentFolder` marad
    let aktiv = k
        .proba
        .kezelo
        .oldalsav_kezelo
        .borrow()
        .modell
        .aktiv_ut()
        .map(PathBuf::from);
    assert_eq!(aktiv, Some(b.clone()), "kizárás után");
    // a kizárt mappa képeit a keresés nem veszi elő, és üres eredményt ad hiba nélkül (#735)
    ures_eredmeny(&mut k.proba, "kizárás után")?;

    valassz(&mut k.proba, &d)?;
    let regi = pr_scan::fa_beolvas(&k.lib);
    fs::remove_dir_all(&d).map_err(|h| h.to_string())?;
    lemez_valtozott(&mut k, &regi)?;
    nincs_aktiv_mappa(&mut k.proba, "törlés a lemezről")
}

/// Mappa átnevezése. Windowson a háttérszál még nyitva tarthat egy képet a mappában, ilyenkor a
/// rendszer elutasítja a kérést; a próba rövid ideig újra próbálja.
fn mappat_atnevez(regi: &Path, uj: &Path) -> Result<(), String> {
    for _ in 0..200 {
        match fs::rename(regi, uj) {
            Err(hiba) if hiba.kind() == std::io::ErrorKind::PermissionDenied => {
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            eredmeny => return eredmeny.map_err(|h| h.to_string()),
        }
    }
    fs::rename(regi, uj).map_err(|h| h.to_string())
}

/// PicasaPy `renameFolder`: az aktív mappa (vagy egy őse) átnevezése után az új úton keres.
#[test]
fn az_atnevezett_aktiv_mappa_az_uj_uton_keresheto_660() -> Result<(), String> {
    let mut k = kornyezet("atnevezes", &["A/B"])?;
    let a = k.lib.join("A");
    valassz(&mut k.proba, &a.join("B"))?;

    let regi = pr_scan::fa_beolvas(&k.lib);
    mappat_atnevez(&a.join("B"), &a.join("C"))?;
    lemez_valtozott(&mut k, &regi)?;
    csak_itt_keres(&mut k.proba, &a.join("C"), "a mappa átnevezése")?;

    let regi = pr_scan::fa_beolvas(&k.lib);
    let a2 = k.lib.join("A2");
    mappat_atnevez(&a, &a2)?;
    lemez_valtozott(&mut k, &regi)?;
    csak_itt_keres(&mut k.proba, &a2.join("C"), "az ős átnevezése")
}

/// A feloldás a megmaradt képet a másik mappában hagyja; a kiürült, meglevő mappa kijelölt marad.
#[test]
fn a_feloldassal_kiurult_aktiv_mappa_kijelolt_marad_735() -> Result<(), String> {
    let alap = TesztKonyvtar::uj("feloldas-735")?;
    let kuka = alap.mappa("Kuka")?;
    let (mut proba, lib, _gyorstar) = betolt(680, &alap, Some(kuka), |lib| {
        masol_minta("a1.jpg", &lib.join("A").join("egyik.jpg"))?;
        masol_minta("a1.jpg", &lib.join("B").join("masik.jpg"))
    })?;
    let b = lib.join("B");
    valassz(&mut proba, &b)?;
    valodi_eszközok_duplikatum_menu(&mut proba)?;
    keresd_a_teljes_konyvtarat(&mut proba, 1)?;
    let (lx, ly) = lista_hely(&proba);
    proba.kattint(lx + 294.0 + 74.0, ly + 125.0 + 14.5, &[]);
    varj_feltetelre(&mut proba, |p| p.kezelo.allapot.borrow().fotok.len() == 1)?;
    for _ in 0..4 {
        proba.kezelo.utem(&proba.app);
    }
    assert!(b.is_dir() && !b.join("masik.jpg").exists());
    let ok = proba.kezelo.oldalsav_kezelo.borrow();
    assert_eq!(ok.modell.aktiv_ut(), Some(b.to_string_lossy().as_ref()));
    Ok(())
}

/// A fa ágának becsukása a sort elrejti, a mappát nem engedi el.
#[test]
fn a_fa_aganak_becsukasa_utan_a_mappa_megmarad_660() -> Result<(), String> {
    let mut k = kornyezet("becsukas", &["A", "A/B"])?;
    let a = k.lib.join("A");
    let b = a.join("B");
    let oldalsav = std::rc::Rc::clone(&k.proba.kezelo.oldalsav_kezelo);
    let app = k.proba.app.clone_strong();
    let sor = |ut: &Path| -> Option<usize> {
        let lista = k.proba.kezelo.oldalsav_lista();
        (0..lista.row_count()).find(|&i| {
            lista
                .row_data(i)
                .is_some_and(|sor| Path::new(sor.ut.as_str()) == ut)
        })
    };
    let ag_kapcsol = |index: usize| {
        let mut oldalsav = oldalsav.borrow_mut();
        oldalsav.modell.ag_kapcsol(index);
        oldalsav.szinkronizal(&app);
    };

    {
        let mut oldalsav = oldalsav.borrow_mut();
        oldalsav
            .modell
            .valaszt_menu("menuViewTreeView")
            .ok_or("a fanézet nem választható")?;
        oldalsav.szinkronizal(&app);
    }
    ag_kapcsol(sor(&a).ok_or("nincs A sor")?);
    let b_sor = sor(&b).ok_or("nincs B sor")?;
    app.invoke_mappa_valasztva(i32::try_from(b_sor).map_err(|h| h.to_string())?);
    ag_kapcsol(sor(&a).ok_or("nincs A sor")?);
    assert_eq!(sor(&b), None, "az ág nem csukódott be");
    k.proba.kezelo.utem(&app);
    csak_itt_keres(&mut k.proba, &b, "becsukott ág")
}
