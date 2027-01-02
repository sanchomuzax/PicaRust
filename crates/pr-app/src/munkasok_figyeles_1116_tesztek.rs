//! A képtárfigyelés PicasaPy-esetei (#1116). A PicasaPy eseményt kap vagy célzott újraolvasást
//! kér; a PicaRust másodpercenként a teljes bejárást veti össze az előzővel, ezért ugyanazokat a
//! helyzeteket egy-egy figyelőkör eredményén méri a próba, a program saját író műveletei után.
//!
//! Mérce: `test_watcher.py`, `test_szinkron_ismetles_6476.py`,
//! `test_sync_valtozatlan_kihagyas_6695.py`, `test_masolas_resync_1522.py`,
//! `test_kimenet_resync_1539.py`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

use image::{ImageFormat, Rgb, RgbImage};
use pr_scan::Valtozasok;

use super::{
    albumfrissites_kuldese, konyvtar, mappafigyelo_lepes, ElerhetetlenFigyelo, Eredmeny, Mappa,
};
use crate::albumok_olvasas::AlbumForras;
use crate::athelyezes::{bemenet_beolvas, vegrehajt, Muveletek};
use crate::exportalas::{exportal, Beallitasok, Elem};
use crate::fajlmuveletek::{FajlmuveletFolyamat, InditasMod, MuveletFajta, ParbeszedAllapot};

type Proba = Result<(), String>;

/// Ideiglenes képtár egy futó figyelő állapotával.
struct Keptar {
    mappa: PathBuf,
    gyoker: PathBuf,
    elozo: Vec<Mappa>,
    ismert: HashSet<PathBuf>,
    ki: Sender<Eredmeny>,
    be: Receiver<Eredmeny>,
}

impl Keptar {
    fn uj(gyoker_reszei: &[&str]) -> Result<Self, String> {
        static KOVETKEZO: AtomicUsize = AtomicUsize::new(0);
        let mappa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!(
                "pr-1116-figyeles-{}-{}",
                std::process::id(),
                KOVETKEZO.fetch_add(1, Ordering::SeqCst)
            ));
        if mappa.exists() {
            std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())?;
        }
        let gyoker = gyoker_reszei
            .iter()
            .fold(mappa.clone(), |ut, resz| ut.join(resz));
        std::fs::create_dir_all(&gyoker).map_err(|h| h.to_string())?;
        let (ki, be) = mpsc::channel();
        Ok(Self {
            mappa,
            gyoker,
            elozo: Vec::new(),
            ismert: HashSet::new(),
            ki,
            be,
        })
    }

    /// Az induló beolvasás: innen méri a figyelő a változást.
    fn kezd(&mut self) {
        self.elozo = konyvtar::fa_beolvas(&self.gyoker);
    }

    /// Egy figyelőkör; `None`, ha nem ment változás.
    fn lepes(&mut self) -> Result<Option<Valtozasok>, String> {
        let valtozott =
            mappafigyelo_lepes(&self.gyoker, &mut self.elozo, &mut self.ismert, &self.ki)
                .ok_or("a figyelő leállt")?;
        match (valtozott, self.be.try_recv()) {
            (false, Err(_)) => Ok(None),
            (true, Ok(Eredmeny::Valtozasok { valtozasok, .. })) => Ok(Some(valtozasok)),
            _ => Err("a kör jelzése és az üzenetek nem egyeznek".to_owned()),
        }
    }

    fn csendes(&mut self) -> Proba {
        match self.lepes()? {
            None => Ok(()),
            Some(v) => Err(format!("nem várt változás: {v:?}")),
        }
    }

    fn valtozas(&mut self) -> Result<Valtozasok, String> {
        self.lepes()?.ok_or_else(|| "nem jött változás".to_owned())
    }
}

impl Drop for Keptar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.mappa);
    }
}

fn jpeg(ut: &Path, szelesseg: u32) -> Proba {
    if let Some(szulo) = ut.parent() {
        std::fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
    }
    RgbImage::from_pixel(szelesseg, 6, Rgb([200, 40, 10]))
        .save_with_format(ut, ImageFormat::Jpeg)
        .map_err(|h| h.to_string())
}

fn ir(ut: &Path, bajtok: &[u8]) -> Proba {
    std::fs::write(ut, bajtok).map_err(|h| h.to_string())
}

fn modositas_ideje(ut: &Path) -> Result<std::time::SystemTime, String> {
    std::fs::metadata(ut)
        .and_then(|adat| adat.modified())
        .map_err(|h| h.to_string())
}

fn idot_allit(ut: &Path, ido: std::time::SystemTime) -> Proba {
    std::fs::File::options()
        .write(true)
        .open(ut)
        .and_then(|fajl| fajl.set_modified(ido))
        .map_err(|h| h.to_string())
}

/// 6476 és 6695: változatlan körökben nem megy sem változás, sem új album-, csillag- vagy
/// leírásadat, tehát a rács nem töltődik újra. Az elérhetetlenség mérése nem tölt újra semmit.
#[test]
fn a_valtozatlan_korben_nem_megy_a_racsot_ujratolto_uzenet_6476_6695() -> Proba {
    let mut tar = Keptar::uj(&["kepek"])?;
    let mappa = tar.gyoker.join("nyaralas");
    jpeg(&mappa.join("IMG_0001.jpg"), 8)?;
    jpeg(&mappa.join("IMG_0002.jpg"), 8)?;
    ir(
        &mappa.join(".picasa.ini"),
        b"[IMG_0001.jpg]\r\nstar=yes\r\n",
    )?;
    tar.kezd();
    let mut forras = AlbumForras::uj(&tar.mappa.join("gyorstar"));
    let (_, _, csillagos) = forras.olvas(&tar.elozo);
    assert_eq!(csillagos.len(), 1);
    let mut elerhetetlen = ElerhetetlenFigyelo::uj();

    for _ in 0..10 {
        tar.csendes()?;
        albumfrissites_kuldese(
            Some(&mut forras),
            &mut elerhetetlen,
            &tar.elozo,
            false,
            &tar.ki,
        )
        .ok_or("a fogadó leállt")?;
        while let Ok(uzenet) = tar.be.try_recv() {
            assert!(
                matches!(uzenet, Eredmeny::ElerhetetlenMappak(_)),
                "változatlan körben csak az elérhetőség mérése mehet"
            );
        }
    }
    Ok(())
}

/// 6476: új kép és helyben átírt kép után újra jön eredmény, majd megint csend; a csendes körök
/// után érkező új mappa sem marad ki.
#[test]
fn a_valtozas_utan_egyszer_jon_eredmeny_es_utana_csend_6476() -> Proba {
    let mut tar = Keptar::uj(&["kepek"])?;
    let mappa = tar.gyoker.join("nyaralas");
    let elso = mappa.join("IMG_0001.jpg");
    jpeg(&elso, 8)?;
    tar.kezd();
    tar.csendes()?;

    let uj = mappa.join("IMG_7777.jpg");
    jpeg(&uj, 8)?;
    assert_eq!(tar.valtozas()?.uj_kepek, [uj]);
    tar.csendes()?;

    jpeg(&elso, 64)?;
    assert_eq!(tar.valtozas()?.modosult_kepek, [elso]);
    tar.csendes()?;

    let masik = tar.gyoker.join("masik");
    jpeg(&masik.join("IMG_0100.jpg"), 8)?;
    assert_eq!(tar.valtozas()?.uj_mappak, [masik]);
    Ok(())
}

/// 6695: a helyben átírt fájl a mappa idejét nem változtatja meg, mégis látszik, akár a fájl
/// ideje, akár csak a mérete tér el.
#[test]
fn a_helyben_atirt_fajl_valtozatlan_mappaido_mellett_is_latszik_6695() -> Proba {
    let mut tar = Keptar::uj(&["kepek"])?;
    let mappa = tar.gyoker.join("a");
    let kep = mappa.join("a1.jpg");
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    ir(&kep, b"elso tartalom")?;
    let fajlido = modositas_ideje(&kep)?;
    tar.kezd();
    let mappaido = modositas_ideje(&mappa)?;

    // csak a méret más, a fájl ideje a régi
    ir(&kep, b"hosszabb masodik tartalom")?;
    idot_allit(&kep, fajlido)?;
    assert_eq!(tar.valtozas()?.modosult_kepek, std::slice::from_ref(&kep));

    // csak az idő más, a méret ugyanaz
    ir(&kep, b"hosszabb harmadik tartalom")?;
    idot_allit(&kep, fajlido + std::time::Duration::from_secs(5))?;
    assert_eq!(tar.valtozas()?.modosult_kepek, [kep]);
    assert_eq!(modositas_ideje(&mappa)?, mappaido, "a próba előfeltétele");
    Ok(())
}

/// `test_watcher.py`: az átnevezés törlést és új részfát jelez, a változatlan testvért nem.
#[test]
fn az_atnevezett_mappa_csak_a_ket_megvaltozott_reszfat_jelenti() -> Proba {
    let mut tar = Keptar::uj(&["kepek"])?;
    let eltunt = tar.gyoker.join("Eltunt");
    let marad = tar.gyoker.join("Marad");
    jpeg(&eltunt.join("a.jpg"), 8)?;
    jpeg(&marad.join("b.jpg"), 8)?;
    tar.kezd();

    let atnevezett = tar.gyoker.join("Atnevezett");
    std::fs::rename(&eltunt, &atnevezett).map_err(|h| h.to_string())?;

    let v = tar.valtozas()?;
    assert_eq!(v.megszunt_mappak, std::slice::from_ref(&eltunt));
    assert_eq!(v.uj_mappak, std::slice::from_ref(&atnevezett));
    assert_eq!(v.megszunt_kepek, [eltunt.join("a.jpg")]);
    assert_eq!(v.uj_kepek, [atnevezett.join("a.jpg")]);
    assert!(v.modosult_kepek.is_empty(), "{:?}", v.modosult_kepek);
    tar.csendes()
}

/// `test_watcher.py`: a nem kép, a `.bak`, a rejtett mappa tartalma és a puszta olvasás nem jelez.
#[test]
fn az_erdektelen_es_a_rejtett_mappabeli_fajlok_nem_adnak_jelzest() -> Proba {
    let mut tar = Keptar::uj(&["kepek"])?;
    let mappa = tar.gyoker.join("m");
    let kep = mappa.join("kep.jpg");
    jpeg(&kep, 8)?;
    tar.kezd();

    ir(&mappa.join("jegyzet.txt"), b"x")?;
    ir(&mappa.join(".picasa.ini.bak"), b"x")?;
    jpeg(&mappa.join(".picasaoriginals").join("regi.jpg"), 8)?;
    std::fs::read(&kep).map_err(|h| h.to_string())?;

    tar.csendes()
}

/// `test_watcher.py`: a rejtett komponens csak a gyökér alatt számít, a gyökér útjában nem.
#[test]
fn a_rejtett_konyvtar_alatti_gyoker_is_jelez() -> Proba {
    let mut tar = Keptar::uj(&[".photos", "album"])?;
    jpeg(&tar.gyoker.join("a.jpg"), 8)?;
    tar.kezd();

    let uj = tar.gyoker.join("uj.jpg");
    jpeg(&uj, 8)?;

    assert_eq!(tar.valtozas()?.uj_kepek, [uj]);
    Ok(())
}

/// `test_watcher.py`: a két írás egy kötegben jön, a leállított fogadó után a figyelő megáll.
#[test]
fn ket_mappa_egy_kotegben_jon_es_a_leallt_fogado_utan_a_figyelo_megall() -> Proba {
    let mut tar = Keptar::uj(&["kepek"])?;
    let a = tar.gyoker.join("a");
    let b = tar.gyoker.join("b");
    jpeg(&a.join("0.jpg"), 8)?;
    jpeg(&b.join("0.jpg"), 8)?;
    tar.kezd();

    jpeg(&a.join("1.jpg"), 8)?;
    jpeg(&b.join("2.jpg"), 8)?;
    assert_eq!(tar.valtozas()?.uj_kepek, [a.join("1.jpg"), b.join("2.jpg")]);

    let (_ki, uj_fogado) = mpsc::channel();
    drop(std::mem::replace(&mut tar.be, uj_fogado));
    jpeg(&a.join("3.jpg"), 8)?;
    assert_eq!(
        mappafigyelo_lepes(&tar.gyoker, &mut tar.elozo, &mut tar.ismert, &tar.ki),
        None
    );
    Ok(())
}

/// A program másolása a megerősítés nélküli ágon, ahogy a rácsra ejtés is indítja.
fn masol(forras: &Path, cel: &Path) -> Result<(usize, usize), String> {
    let bemenet = bemenet_beolvas(vec![forras.to_path_buf()], cel).map_err(|h| h.to_string())?;
    let folyamat =
        FajlmuveletFolyamat::indit(InditasMod::Kozvetlen(MuveletFajta::Masolas), bemenet);
    let ParbeszedAllapot::VegrehajtasraKesz(terv) = folyamat.allapot() else {
        return Err(format!(
            "nem végrehajtható állapot: {:?}",
            folyamat.allapot()
        ));
    };
    let eredmeny = vegrehajt(terv, &Muveletek::valodi(), &mut |_, _| {});
    Ok((eredmeny.kesz.len(), eredmeny.hibas.len()))
}

/// 1522: az új, addig üres mappába másolt kép megjelenik.
#[test]
fn az_uj_mappaba_masolt_kep_megjelenik_1522() -> Proba {
    let mut tar = Keptar::uj(&["kepek"])?;
    let forras = tar.gyoker.join("forras").join("IMG_0001.jpg");
    jpeg(&forras, 8)?;
    tar.kezd();
    let uj = tar.gyoker.join("ujmappa");
    std::fs::create_dir_all(&uj).map_err(|h| h.to_string())?;
    tar.csendes()?;

    assert_eq!(masol(&forras, &uj)?, (1, 0));

    let v = tar.valtozas()?;
    assert_eq!(v.uj_mappak, std::slice::from_ref(&uj));
    assert_eq!(v.uj_kepek, [uj.join("IMG_0001.jpg")]);
    Ok(())
}

/// 1522: a sikertelen és a figyelt körön kívülre menő másolás nem kelt jelzést.
#[test]
fn a_sikertelen_es_a_kivulre_meno_masolas_nem_jelez_1522() -> Proba {
    let mut tar = Keptar::uj(&["kepek"])?;
    let forras = tar.gyoker.join("forras").join("IMG_0001.jpg");
    jpeg(&forras, 8)?;
    let cel = tar.gyoker.join("cel");
    jpeg(&cel.join("masik.jpg"), 8)?;
    let kivul = tar.mappa.join("kivul");
    std::fs::create_dir_all(&kivul).map_err(|h| h.to_string())?;
    tar.kezd();

    let hianyzo = tar.gyoker.join("forras").join("NINCS_ILYEN.jpg");
    assert_eq!(masol(&hianyzo, &cel)?, (0, 1));
    tar.csendes()?;

    assert_eq!(masol(&forras, &kivul)?, (1, 0));
    assert!(kivul.join("IMG_0001.jpg").is_file());
    tar.csendes()
}

/// 1539: a Duplikátumok mappába mozgatás a forrást és a frissen létrejött célt is jelzi, a
/// kukázás a forrást; a sikertelen művelet nem jelez.
#[test]
fn a_duplikatumok_es_a_kukazas_a_forrast_es_a_celt_jelzi_1539() -> Proba {
    let mut tar = Keptar::uj(&["kepek"])?;
    let forras = tar.gyoker.join("forras");
    for nev in ["a.jpg", "b.jpg", "c.jpg"] {
        jpeg(&forras.join(nev), 8)?;
    }
    tar.kezd();

    let nincs = forras.join("NINCS_ILYEN.jpg");
    assert!(crate::duplikatum::athelyezes_duplikatumok_mappaba(&nincs).is_err());
    tar.csendes()?;

    let cel = crate::duplikatum::athelyezes_duplikatumok_mappaba(&forras.join("b.jpg"))?;
    let v = tar.valtozas()?;
    assert_eq!(v.uj_mappak, [forras.join("Duplikátumok")]);
    assert_eq!(v.uj_kepek, [cel]);
    assert_eq!(v.megszunt_kepek, [forras.join("b.jpg")]);

    crate::lomtar::kep_kukaba(&forras.join("c.jpg"), Some(&tar.mappa.join("kuka")))?;
    assert_eq!(tar.valtozas()?.megszunt_kepek, [forras.join("c.jpg")]);
    Ok(())
}

/// 1539: a másolat mentése (helyben és új mappába) és az export új mappája megjelenik.
#[test]
fn a_mentett_masolat_es_az_export_uj_mappaja_megjelenik_1539() -> Proba {
    let mut tar = Keptar::uj(&["kepek"])?;
    let forras = tar.gyoker.join("forras");
    let kep = forras.join("a.jpg");
    jpeg(&kep, 8)?;
    let film = forras.join("clip.mp4");
    ir(&film, b"nem valodi film")?;
    tar.kezd();

    let helyben =
        crate::mentes_masolat::masolat_mentese(&kep, None).map_err(|h| h.uzenet().to_owned())?;
    assert_eq!(tar.valtozas()?.uj_kepek, [helyben]);

    let uj = tar.gyoker.join("ujmappa");
    std::fs::create_dir_all(&uj).map_err(|h| h.to_string())?;
    crate::mentes_masolat::masolat_mentese(&kep, Some(&uj.join("masolat.jpg")))
        .map_err(|h| h.uzenet().to_owned())?;
    assert_eq!(tar.valtozas()?.uj_mappak, [uj]);

    let export = tar.gyoker.join("export_ide");
    let elemek = [Elem {
        forras: kep,
        taken_at_override: None,
    }];
    let jelentes = exportal(&elemek, &export, &Beallitasok::default());
    assert!(jelentes.hibas.is_empty(), "{:?}", jelentes.okok);
    assert_eq!(tar.valtozas()?.uj_mappak, [export]);

    let filmek = tar.gyoker.join("film_ide");
    let elemek = [Elem {
        forras: film,
        taken_at_override: None,
    }];
    let teljes = Beallitasok {
        film_teljes: true,
        ..Default::default()
    };
    let jelentes = exportal(&elemek, &filmek, &teljes);
    assert!(jelentes.hibas.is_empty(), "{:?}", jelentes.okok);
    assert_eq!(tar.valtozas()?.uj_kepek, [filmek.join("clip.mp4")]);
    Ok(())
}

/// 1539: a figyelt gyökéren kívülre mentett és exportált fájl nem kerül be.
#[test]
fn a_figyelt_koron_kivuli_mentes_es_export_nem_jelez_1539() -> Proba {
    let mut tar = Keptar::uj(&["kepek"])?;
    let kep = tar.gyoker.join("forras").join("a.jpg");
    jpeg(&kep, 8)?;
    let kivul = tar.mappa.join("kivul");
    std::fs::create_dir_all(&kivul).map_err(|h| h.to_string())?;
    tar.kezd();

    let masolat = kivul.join("masolat.jpg");
    crate::mentes_masolat::masolat_mentese(&kep, Some(&masolat))
        .map_err(|h| h.uzenet().to_owned())?;
    let elemek = [Elem {
        forras: kep,
        taken_at_override: None,
    }];
    let jelentes = exportal(&elemek, &kivul, &Beallitasok::default());
    assert!(jelentes.hibas.is_empty(), "{:?}", jelentes.okok);
    assert!(masolat.is_file());

    tar.csendes()
}

/// 1539: a kollázs és a pillanatkép fájlnevével mentett másolat új fájlként megjelenik a figyelő
/// eredményében. Kollázskészítő és kamerakép-mentő út még nincs, ezért a mentési út a közös másolásé.
#[test]
fn a_kollazs_es_a_pillanatkep_mentese_utan_az_uj_fajl_megjelenik_1539() -> Proba {
    let mut tar = Keptar::uj(&["kepek"])?;
    let forras = tar.gyoker.join("forras");
    let kep = forras.join("a.jpg");
    jpeg(&kep, 8)?;
    jpeg(&forras.join("b.jpg"), 8)?;
    tar.kezd();

    let uj = tar.gyoker.join("ujmappa");
    std::fs::create_dir_all(&uj).map_err(|h| h.to_string())?;
    tar.csendes()?;
    let kollazs = uj.join("kollazs.jpg");
    crate::mentes_masolat::masolat_mentese(&kep, Some(&kollazs))
        .map_err(|h| h.uzenet().to_owned())?;
    let v = tar.valtozas()?;
    assert_eq!(v.uj_mappak, std::slice::from_ref(&uj));
    assert_eq!(v.uj_kepek, [kollazs]);
    tar.csendes()?;

    let pillanatkep = forras.join("snapshot-001.jpg");
    crate::mentes_masolat::masolat_mentese(&kep, Some(&pillanatkep))
        .map_err(|h| h.uzenet().to_owned())?;
    assert_eq!(tar.valtozas()?.uj_kepek, [pillanatkep]);
    tar.csendes()
}

/// 1522: másolás után az új mappa a mappalistában is szerepel, a képével együtt, és a
/// változás a rácsra kerülő új képet is jelenti.
#[test]
fn masolas_utan_az_uj_mappa_a_mappalistaban_es_a_racsban_is_megjelenik_1522() -> Proba {
    let mut tar = Keptar::uj(&["kepek"])?;
    let forras = tar.gyoker.join("forras").join("IMG_0001.jpg");
    jpeg(&forras, 8)?;
    tar.kezd();
    let uj = tar.gyoker.join("ujmappa");
    std::fs::create_dir_all(&uj).map_err(|h| h.to_string())?;
    tar.csendes()?;
    assert!(
        tar.elozo.iter().all(|mappa| mappa.ut != uj),
        "az üres új mappa még nem szerepel a mappalistában"
    );

    assert_eq!(masol(&forras, &uj)?, (1, 0));

    let v = tar.valtozas()?;
    assert_eq!(v.uj_mappak, std::slice::from_ref(&uj));
    assert_eq!(v.uj_kepek, [uj.join("IMG_0001.jpg")]);
    let sor = tar
        .elozo
        .iter()
        .find(|mappa| mappa.ut == uj)
        .ok_or("az új mappa nem került a mappalistába")?;
    assert_eq!(sor.fotok.len(), 1);
    assert_eq!(sor.fotok[0].ut, uj.join("IMG_0001.jpg"));
    tar.csendes()
}
