//! A Mappa áthelyezése a futó programban (#937): a program állapota, a háttérszálak és a közben
//! érkező kérések. A próbakörnyezet a `tesztek` modulé.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use slint::ComponentHandle;

use super::tesztek::{kep, Kornyezet};
use super::Szakasz;
use crate::albumok_olvasas::AlbumForras;
use crate::belyeg_szerkesztes::{gyorstar_ut, Szerkesztesek};
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::munkasok::{Foto, KeresoKeres};
use crate::{AthelyezesAllapot, HibasavAllapot};
use pr_index::Index;
use pr_thumbs::belyegkep;

type Eredmeny = Result<(), Box<dyn std::error::Error>>;

const FOGLALT: &str = "Egy másik fájlművelet még tart. Próbáld újra, ha befejeződött.";
const BEOLVASAS: &str = "A képtár beolvasása még tart. Próbáld újra, ha befejeződött.";

/// Csillag, felirat, szerkesztés és albumtagság egy képen.
const SZERKESZTETT_INI: &str = "[Picasa]\r\n[.album:alb937]\r\nname=Kirándulás\r\n\
     token=alb937\r\n[a.jpg]\r\nstar=yes\r\ncaption=Kép\r\nfilters=bw=1;\r\nalbums=alb937\r\n";

/// Az áthelyezés lezárult, a program az új útvonalat mutatja.
fn lezarult(k: &Kornyezet, uj_kep: &Path) -> bool {
    matches!(k.p.kezelo.athelyezes.szakasz, Szakasz::Nyugalom)
        && k.fotok().iter().any(|ut| ut == uj_kep)
}

fn id(k: &Kornyezet, ut: &Path) -> Result<usize, Box<dyn std::error::Error>> {
    let hely = k.fotok().iter().position(|foto| foto == ut);
    hely.ok_or_else(|| format!("nincs {} a képek között", ut.display()).into())
}

fn helyi_athelyezes(k: &mut Kornyezet, forras: &Path) -> Eredmeny {
    k.jobb_kattintas_a_soron(forras)?;
    k.nyitott_tetel("folderMenuMoveFolder")
}

#[cfg(unix)]
#[test]
fn a_jelkepes_linken_valasztott_cel_feloldott_uton_jelenik_meg() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Cél mappa");
    // a képtáron kívüli link a képtár egyik mappájára mutat
    let link = k.gyoker.parent().ok_or("nincs szülő")?.join("rövidítés");
    std::os::unix::fs::symlink(&cel, &link)?;
    k.valaszt(&link)?;

    helyi_athelyezes(&mut k, &forras)?;
    let uj = cel.join("Nyári képek");
    k.var("az áthelyezett sor a valódi úton", |k| {
        k.sor(&uj).is_ok()
    })?;

    let fotok = k.fotok();
    assert!(fotok.contains(&uj.join("a.jpg")), "{fotok:?}");
    assert!(!fotok.iter().any(|ut| ut.starts_with(&link)), "{fotok:?}");
    Ok(())
}

/// A program állapota egy szerkesztett, albumban lévő, csillagos, kijelölt képpel; a mappafigyelő
/// és a kereső fut.
fn szerkesztett_kornyezet() -> Result<Kornyezet, Box<dyn std::error::Error>> {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    fs::write(forras.join(".picasa.ini"), SZERKESZTETT_INI)?;
    let mappak = pr_scan::fa_beolvas_kizarasokkal(&k.gyoker, &[]);
    let mut albumok = AlbumForras::uj_gyokerrel(&k.gyorstar, &k.gyoker);
    let (_, lista, csillagok) = albumok.olvas(&mappak);
    k.p.kezelo.csillagok_beallit(csillagok);
    k.p.kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .albumok
        .alkalmaz(&k.p.app, lista);
    let kuldo = k.p.kezelo.eredmeny_kuldo().clone();
    k.p.kezelo.figyelo_olvasas = crate::felulet::oldalsav_felulet::indit_mappafigyelot(
        k.gyoker.clone(),
        Some(k.gyorstar.clone()),
        Some(k.gyorstar.clone()),
        Default::default(),
        mappak.clone(),
        kuldo,
        Some(albumok),
    );
    k.p.kezelo.inditsd_a_keresot(&k.p.app, &k.gyorstar);
    k.p.kezelo.kereses.borrow_mut().mappak_valtoztak(mappak);
    let kep = forras.join("a.jpg");
    k.var("a felirat az indexből", |k| {
        let allapot = k.p.kezelo.allapot.borrow();
        allapot.felirat_adatok().contains_key(kep.as_os_str())
    })?;
    Ok(k)
}

#[test]
fn athelyezes_utan_a_csillag_a_felirat_a_szerkesztes_az_album_es_a_kijeloles_megmarad() -> Eredmeny
{
    let mut k = szerkesztett_kornyezet()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Cél mappa");
    let uj = cel.join("Nyári képek").join("a.jpg");
    let regi = forras.join("a.jpg");
    let regi_id = id(&k, &regi)?;
    let adat = fs::metadata(&regi)?;
    let foto = Foto {
        ut: regi.clone(),
        meret: adat.len(),
        mtime_ns: pr_scan::modositasi_ido_ns(&adat),
    };
    // a bélyegkép-szál eredménye: a kép szerkesztett
    k.p.kezelo
        .allapot
        .borrow_mut()
        .szerkesztett_erkezett(regi_id, &foto, true);
    k.p.kezelo.kijeloles.kattintas(regi_id, false, false, None);
    k.p.kezelo.kijeloles_frissites(&k.p.app);
    // a láncos (szerkesztett) bélyegkép a régi útvonal kulcsán
    let szerkesztes = Szerkesztesek::uj().olvas(&regi);
    let uj_foto = Foto {
        ut: uj.clone(),
        ..foto.clone()
    };
    let regi_kulcs = gyorstar_ut(&foto, &k.gyorstar, &szerkesztes);
    let uj_kulcs = gyorstar_ut(&uj_foto, &k.gyorstar, &szerkesztes);
    let sima = belyegkep::gyorstar_ut(&k.gyorstar, &regi, foto.meret, foto.mtime_ns);
    assert_ne!(regi_kulcs, sima, "a lánc a kulcs része");
    fs::create_dir_all(regi_kulcs.parent().ok_or("nincs szülő")?)?;
    fs::write(&regi_kulcs, b"lancos")?;
    k.valaszt(&cel)?;

    helyi_athelyezes(&mut k, &forras)?;
    k.var("az áthelyezés vége", |k| lezarult(k, &uj))?;
    k.var("az album az új úton", |k| {
        let oldalsav = k.p.kezelo.oldalsav_kezelo.borrow();
        oldalsav.albumok.albumlista.tagok("alb937", true) == [uj.clone()]
    })?;

    let uj_id = id(&k, &uj)?;
    let mut allapot = k.p.kezelo.allapot.borrow_mut();
    assert!(allapot.csillag_e(&uj), "a csillag megmarad");
    let felirat = allapot
        .felirat_adatok()
        .get(uj.as_os_str())
        .and_then(|adat| adat.felirat.clone());
    assert_eq!(felirat.as_deref(), Some("Kép"), "a felirat megmarad");
    let cella = allapot.cella(uj_id);
    assert!(cella.szerkesztett, "a szerkesztés megmarad");
    assert!(cella.kijelolt, "a kijelölés megmarad");
    assert_eq!(fs::read(&uj_kulcs)?, b"lancos");
    assert!(!regi_kulcs.exists());
    Ok(())
}

#[test]
fn athelyezes_utan_a_kulso_ini_valtozas_frissiti_a_belyegkepet() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Cél mappa");
    let uj = cel.join("Nyári képek").join("a.jpg");
    crate::munkasok::indit_belyegkep_szalak(
        1,
        &k.p.kezelo.munkak,
        k.p.kezelo.eredmeny_kuldo(),
        &k.gyorstar,
    );
    // a cella kérése a megjelenített képek közé veszi a képet
    let regi_id = id(&k, &forras.join("a.jpg"))?;
    k.var("a megjelenített bélyegkép", |k| {
        k.p.kezelo.allapot.borrow_mut().cella(regi_id).van
    })?;
    k.valaszt(&cel)?;
    helyi_athelyezes(&mut k, &forras)?;
    k.var("az áthelyezés vége", |k| lezarult(k, &uj))?;
    let uj_id = id(&k, &uj)?;
    assert!(!k.p.kezelo.allapot.borrow_mut().cella(uj_id).szerkesztett);

    // egy másik program szerkeszti a képet az új helyén
    fs::write(
        uj.with_file_name(".picasa.ini"),
        "[a.jpg]\r\nfilters=bw=1;\r\n",
    )?;

    k.var("a frissített sarokjel", |k| {
        k.p.kezelo.allapot.borrow_mut().cella(uj_id).szerkesztett
    })
}

/// A felbukkanó hibasáv szövege; a következő próbához törli.
fn hibasav(k: &mut Kornyezet) -> String {
    k.p.kezelo.utem(&k.p.app);
    let sav = k.p.app.global::<HibasavAllapot>();
    let szoveg = sav.get_szoveg().to_string();
    sav.set_szoveg(Default::default());
    szoveg
}

#[test]
fn a_futo_athelyezes_alatt_kert_muvelet_uzenetet_kap_nem_vesz_el_szotlanul() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    // a második kérés egy másik, saját képet tartalmazó mappára megy
    let masik = k.mappa("Cél mappa");
    let _torles = crate::lemezen_megkeres_felulet::bekot_inditoval(
        &k.p.app,
        &k.p.kezelo.allapot,
        crate::lemezen_megkeres::Platform::futo(),
        Arc::new(crate::lemezen_megkeres_felulet::ValodiIndito),
        k.p.kezelo.felulet_ki.clone(),
        Some(k.gyoker.join("lomtar-proba")),
        (None, None),
    );
    let (nyitva_ki, nyitva) = mpsc::channel();
    let (valasz_ki, valasz) = mpsc::channel::<()>();
    let valasz = Mutex::new(valasz);
    // a nyitva maradó mappaválasztó: a válasz a próba végén jön
    k.p.kezelo.athelyezes.mappa_valaszto = Some(Arc::new(move |_: &str, _: &str| {
        nyitva_ki.send(()).map_err(|hiba| hiba.to_string())?;
        let valasz: &Mutex<Receiver<()>> = &valasz;
        let _ = valasz.lock().map_err(|_| "mérgezett zár")?.recv();
        Ok(None)
    }));
    k.bal_kattintas_a_soron(&forras)?;
    k.menusor_athelyezes()?;
    k.p.kezelo.utem(&k.p.app);
    nyitva.recv_timeout(Duration::from_secs(5))?;
    assert_eq!(hibasav(&mut k), "", "az első kérés elindult");

    helyi_athelyezes(&mut k, &masik)?;
    assert_eq!(hibasav(&mut k), FOGLALT, "mappa áthelyezése");
    let allapot = k.p.app.global::<AthelyezesAllapot>();
    allapot.invoke_atnevezes_kert();
    assert_eq!(hibasav(&mut k), FOGLALT, "átnevezés");
    k.p.app.global::<AthelyezesAllapot>().invoke_export_kert();
    assert_eq!(hibasav(&mut k), FOGLALT, "exportálás");
    k.p.app
        .global::<AthelyezesAllapot>()
        .invoke_uj_mappa_kert(false);
    assert_eq!(hibasav(&mut k), FOGLALT, "áthelyezés új mappába");
    k.p.app.global::<AthelyezesAllapot>().invoke_torles_kert();
    assert_eq!(hibasav(&mut k), FOGLALT, "törlés");
    k.p.kezelo
        .felulet_ki
        .send(FeluletiEsemeny::AthelyezesKerelem(0, masik.clone()))?;
    assert_eq!(hibasav(&mut k), FOGLALT, "húzás");

    valasz_ki.send(())?;
    k.var("a választó vége", |k| {
        matches!(k.p.kezelo.athelyezes.szakasz, Szakasz::Nyugalom)
    })?;
    assert!(!k.p.app.global::<AthelyezesAllapot>().get_mappa_mozog());
    assert!(forras.join("a.jpg").is_file());
    assert!(masik.join("z.jpg").is_file());
    Ok(())
}

#[test]
fn az_indulas_alatt_kert_athelyezes_uzenetet_kap() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    k.p.kezelo.indulo.kesz = false;

    k.p.app
        .global::<AthelyezesAllapot>()
        .invoke_mappa_athelyezes_kert(forras.to_string_lossy().as_ref().into());

    assert_eq!(hibasav(&mut k), BEOLVASAS);
    assert!(k.hivasok().is_empty(), "a választó sem nyílt ki");
    Ok(())
}

#[test]
fn a_mappafigyelo_az_athelyezes_zarja_alatt_nem_lep() -> Eredmeny {
    for figyelt in [false, true] {
        let alap = TesztMappa::uj("figyelo-zar")?;
        let gyoker = alap.0.join("képek");
        kep(&gyoker.join("a").join("a.jpg"))?;
        let gyorstar = alap.0.join("gyorstar");
        fs::create_dir_all(&gyorstar)?;
        let mappak = pr_scan::fa_beolvas(&gyoker);
        let (ki, be) = mpsc::channel();
        let jelzo = if figyelt {
            crate::munkasok::figyelt_gyokerek::indit_mappafigyelot_figyelt_gyokerekkel(
                gyoker.clone(),
                gyorstar,
                Default::default(),
                mappak,
                ki,
                None,
            )
        } else {
            crate::munkasok::indit_mappafigyelo(
                gyoker.clone(),
                Default::default(),
                mappak,
                ki,
                None,
            )
        };
        let zar = jelzo.athelyezes_zar();
        kep(&gyoker.join("a").join("uj.jpg"))?;

        // a figyelő ütemének két és félszeresén át nem küld semmit
        assert!(
            be.recv_timeout(Duration::from_millis(2500)).is_err(),
            "a figyelő a zár alatt lépett (figyelt gyökerek: {figyelt})"
        );
        drop(zar);
        be.recv_timeout(Duration::from_secs(10))?;
    }
    Ok(())
}

#[test]
fn a_keresoszal_a_korabban_kuldott_allapot_utan_irja_at_az_indexet() -> Eredmeny {
    let alap = TesztMappa::uj("kereso-athelyezes")?;
    let keptar = alap.0.join("képek");
    let regi = keptar.join("régi");
    let uj: PathBuf = keptar.join("új");
    kep(&regi.join("a.jpg"))?;
    let masik = keptar.join("másik");
    kep(&masik.join("b.jpg"))?;
    let index_ut = alap.0.join("index.db");
    let mappak = pr_scan::fa_beolvas(&keptar);
    let mut index = Index::megnyit(&index_ut)?;
    index.frissit(&mappak)?;
    index.olvasatlanra_allit(&regi)?;
    drop(index);
    let (ki, _be) = mpsc::channel();
    let kereso = crate::munkasok::indit_kereso(index_ut.clone(), ki);
    let (nyugta, nyugta_be) = mpsc::channel();

    // amíg az index sora zárt, az első állapot feldolgozása vár, a többi egy kötegbe gyűlik
    let zar = crate::index_sor::sorra_var(&index_ut);
    kereso.send(KeresoKeres::Mappak(mappak.clone()))?;
    std::thread::sleep(Duration::from_millis(200));
    kereso.send(KeresoKeres::Mappak(mappak))?;
    kereso.send(KeresoKeres::Athelyezes {
        regi: regi.clone(),
        uj: uj.clone(),
        nyugta: nyugta.clone(),
    })?;
    drop(zar);
    nyugta_be.recv_timeout(Duration::from_secs(10))?;

    // egy másik mappában mentett felirat frissítése sem hozhatja vissza a régi utakat (#1024)
    kereso.send(KeresoKeres::KepSzovege(masik.join("b.jpg")))?;
    let nincs = keptar.join("nincs");
    kereso.send(KeresoKeres::Athelyezes {
        regi: nincs.clone(),
        uj: nincs,
        nyugta,
    })?;
    nyugta_be.recv_timeout(Duration::from_secs(10))?;

    let index = Index::megnyit(&index_ut)?;
    assert!(
        index.kepek(&regi)?.is_empty(),
        "a régi utak nem jöhetnek vissza"
    );
    assert_eq!(index.kepek(&uj)?.len(), 1);
    assert_eq!(index.kepek(&masik)?.len(), 1);
    assert!(index.olvasatlan_mappak()?.contains(&uj));
    Ok(())
}
