//! Kézi sorrend húzással (#970): egérrel a rácson és albumban, próbákkal.
use super::*;
use crate::athelyezes::tesztek::{ir, Tar};
use crate::felulet::mappa_rendezes_felulet::{
    self as rendezes, album_atrendezes_es_iras, atrendezes_es_iras, friss_sorrend, ini_helyek,
    kezi_ertekek, prioritas_szoveg, sajat_helyere_ejtes, IndexeltAdat,
};
use crate::HibasavAllapot;
use slint::platform::Key;
use slint::ComponentHandle;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[path = "athelyezes_kezi_sorrend_kep_tesztek.rs"]
mod kep;

fn sor(mappa: &Path, nev: &str) -> IndexeltAdat {
    IndexeltAdat {
        ut: mappa.join(nev),
        felveteli_datum: None,
        befagyasztott_ido_ns: 0,
        atlagos_szin: None,
        meret: 1,
        mtime_ns: 0,
    }
}
fn nevek<'a>(utak: impl Iterator<Item = &'a PathBuf>) -> Vec<String> {
    utak.filter_map(|ut| ut.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect()
}
fn ujraolvasott(mappa: &Path) -> Vec<String> {
    nevek(pr_scan::mappa_beolvas(mappa).fotok.iter().map(|f| &f.ut))
}
fn racs_nevek(k: &Kepernyo) -> Vec<String> {
    nevek(k.proba.kezelo.allapot.borrow().fotok.iter().map(|f| &f.ut))
}
/// A forrásmappa képei a rácson; a következő kattintás csak az átrendeződés után talál.
fn forras_sorrend(k: &Kepernyo, vart: [&str; 3]) -> bool {
    racs_nevek(k).iter().filter(|nev| *nev != "d.jpg").eq(vart)
}
fn ini_kepek(mappa: &Path, kepek: &str) -> bool {
    fs::read_to_string(mappa.join(".picasa.ini")).is_ok_and(|ini| {
        kepek.split(',').all(|kep| {
            let (nev, ertek) = kep.split_once('=').unwrap_or((kep, ""));
            ini.split('[')
                .any(|sz| sz.starts_with(&format!("{nev}.jpg]")) && sz.contains(ertek))
        })
    })
}
/// Várakozás; elmaradásnál a rács, a kijelölés, a hibasáv és az ini állapotával jelez.
fn varj(k: &mut Kepernyo, mit: &str, feltetel: impl Fn(&Kepernyo) -> bool) -> Eredmeny {
    k.var(mit, feltetel).map_err(|hiba| {
        let ini = |mappa: &Path| fs::read_to_string(mappa.join(".picasa.ini")).unwrap_or_default();
        format!(
            "{hiba}; rács: {:?}, kijelölés: {:?}, album: {:?}, hibasáv: {:?}, forrás: {:?}, cél: {:?}",
            racs_nevek(k),
            k.proba.kezelo.kijeloles.kijelolt(),
            k.proba.app.get_aktiv_album(),
            k.proba.app.global::<HibasavAllapot>().get_szoveg(),
            ini(&k.forras),
            ini(&k.cel),
        )
    })
}
/// Az éles indulás index- és rendező-bekötése: a kézi sorrend írása az indexből dolgozik.
fn rendezoszallal(k: &Kepernyo) -> Result<rendezes::Orzo, String> {
    let index_ut = k.tar.mappa("gyorstar")?.join(crate::munkasok::INDEX_FAJL);
    let mut index = pr_index::Index::megnyit(&index_ut).map_err(|h| h.to_string())?;
    index
        .frissit(&pr_scan::fa_beolvas(&k.tar.mappa("Képtár")?))
        .map_err(|h| h.to_string())?;
    index_nelkul(k)
}
/// A rendező-bekötés frissítetlen indexszel: a képek még nem kerültek bele.
fn index_nelkul(k: &Kepernyo) -> Result<rendezes::Orzo, String> {
    let gyorstar = k.tar.mappa("gyorstar")?;
    let ki = k.proba.kezelo.felulet_ki.clone();
    Ok(rendezes::bekot(ki, gyorstar, None))
}
#[test]
fn a_racson_belul_huzott_kep_kezi_sorrendje_megmarad() -> Eredmeny {
    let mut k = kepernyo("kezi-sorrend")?;
    let _orzo = rendezoszallal(&k)?;
    let forras = k.forras.clone();
    let cel = k.cella(&forras.join("a 1.jpg"))?;
    let pont = k.cella(&forras.join("c.jpg"))?;
    k.kattint(pont, &[]);
    k.huz(pont, cel);
    k.felenged(cel);
    varj(
        &mut k,
        "a kézi sorrend kiíródik és a rács rendeződik",
        |k| {
            forras_sorrend(k, ["c.jpg", "a 1.jpg", "b.jpg"])
                && ini_kepek(&forras, "c=priority=0.0,a 1=priority=1.0,b=priority=2.0")
        },
    )?;
    assert!(forras.join("c.jpg").is_file(), "a fájl nem mozdulhat");
    // a másik mappa képe is a látható részre kerül: a PicasaPy is csak ott fogad ejtést
    k.proba.app.set_gorgetes(-150.0);
    k.rajzol();
    let pont = k.cella(&forras.join("c.jpg"))?;
    let masik = k.cella(&k.cel.clone().join("d.jpg"))?;
    k.kattint(pont, &[]);
    k.huz(pont, masik);
    k.felenged(masik);
    varj(
        &mut k,
        "a másik mappára ejtés a forrás végére tesz",
        |k| {
            forras_sorrend(k, ["a 1.jpg", "b.jpg", "c.jpg"])
                && ini_kepek(&forras, "a 1=priority=1.0,b=priority=2.0,c=priority=3.0")
        },
    )?;
    let elso = k.cella(&forras.join("a 1.jpg"))?;
    let harmadik = k.cella(&forras.join("c.jpg"))?;
    let kozepso = k.cella(&forras.join("b.jpg"))?;
    k.kattint(elso, &[]);
    k.kattint(harmadik, &[Key::Control]);
    k.huz(harmadik, kozepso);
    k.felenged(kozepso);
    varj(&mut k, "a blokk új helye kiíródik", |k| {
        forras_sorrend(k, ["a 1.jpg", "c.jpg", "b.jpg"])
            && ini_kepek(&forras, "a 1=priority=0.0,c=priority=1.0,b=priority=2.0")
    })?;
    k.proba.app.set_gorgetes(-150.0);
    k.rajzol();
    let pont = k.cella(&forras.join("a 1.jpg"))?;
    let masik = k.cella(&k.cel.clone().join("d.jpg"))?;
    let szel = crate::elrendezes::cella_kiosztott_szelesseg(
        k.proba.app.get_racs_szelesseg(),
        k.proba.app.get_cella_meret(),
    );
    let veg = (masik.0 + szel, masik.1);
    k.kattint(pont, &[]);
    k.huz(pont, veg);
    k.felenged(veg);
    varj(
        &mut k,
        "a másik mappa vége a forrás végére tesz",
        |_| ini_kepek(&forras, "c=priority=1.0,b=priority=2.0,a 1=priority=3.0"),
    )?;
    Ok(())
}
/// A még nem indexelt kép is az új helyére kerül a rácson, nem csak a fájlban.
#[test]
fn a_meg_nem_indexelt_kepek_huzasa_is_latszik_a_racson() -> Eredmeny {
    let mut k = kepernyo("kezi-index-nelkul")?;
    let _orzo = index_nelkul(&k)?;
    let forras = k.forras.clone();
    let cel = k.cella(&forras.join("a 1.jpg"))?;
    let pont = k.cella(&forras.join("c.jpg"))?;
    k.kattint(pont, &[]);
    k.huz(pont, cel);
    k.felenged(cel);
    varj(&mut k, "a rács az index nélkül is rendeződik", |k| {
        forras_sorrend(k, ["c.jpg", "a 1.jpg", "b.jpg"])
            && ini_kepek(&forras, "c=priority=0.0,a 1=priority=1.0,b=priority=2.0")
    })
}
/// Húzás közben érkező képtárfrissítés (a figyelő olvasása) nem veszi el a húzott képet.
#[test]
fn a_huzas_kozben_frissulo_keptar_nem_szakitja_meg_a_huzast() -> Eredmeny {
    let mut k = kepernyo("kezi-frissul")?;
    let _orzo = rendezoszallal(&k)?;
    let forras = k.forras.clone();
    let cel = k.cella(&forras.join("a 1.jpg"))?;
    let pont = k.cella(&forras.join("c.jpg"))?;
    k.kattint(pont, &[]);
    k.huz(pont, ((pont.0 + cel.0) / 2.0, pont.1));
    let valtozasok = pr_scan::Valtozasok {
        modosult_kepek: ["a 1.jpg", "b.jpg", "c.jpg"]
            .map(|nev| forras.join(nev))
            .to_vec(),
        ..Default::default()
    };
    let teljes = k.proba.kezelo.teljes_konyvtar();
    let app = k.proba.app.clone_strong();
    k.proba
        .kezelo
        .konyvtarat_cserel(&app, &valtozasok, teljes, None);
    k.rajzol();
    k.mozgat(cel);
    k.utemek(1);
    k.felenged(cel);
    varj(
        &mut k,
        "a frissülés közben húzott kép helye kiíródik",
        |_| ini_kepek(&forras, "c=priority=0.0,a 1=priority=1.0,b=priority=2.0"),
    )
}
#[test]
fn a_huzott_blokk_kezi_sorrendje_megmarad_es_csak_a_mozgatott_irodik() -> Result<(), String> {
    let tar = Tar::uj("kezi-huzas")?;
    let mappa = tar.gyoker.clone();
    let nevek = ["a.jpg", "b.jpg", "c.jpg", "d.jpg"];
    for nev in nevek {
        std::fs::write(mappa.join(nev), b"x").map_err(|h| h.to_string())?;
    }
    let sorok: Vec<_> = nevek.iter().map(|nev| sor(&mappa, nev)).collect();
    let lathato = nevek.map(str::to_owned);
    let rendez = |mozgatott: &[&str], cel: Option<&str>| {
        let mozgatott: Vec<String> = mozgatott.iter().map(|nev| (*nev).to_owned()).collect();
        atrendezes_es_iras(&mappa, &mozgatott, cel, &lathato, &sorok)
    };
    assert!(rendez(&["c.jpg", "d.jpg"], Some("a.jpg"))?);
    assert_eq!(ujraolvasott(&mappa), ["c.jpg", "d.jpg", "a.jpg", "b.jpg"]);
    let elotte = ini_helyek(&mappa);
    assert!(rendez(&["b.jpg"], Some("d.jpg"))?);
    assert_eq!(ujraolvasott(&mappa), ["c.jpg", "b.jpg", "d.jpg", "a.jpg"]);
    let utana = ini_helyek(&mappa);
    for nev in ["a.jpg", "c.jpg", "d.jpg"] {
        let kulcs = (mappa.to_string_lossy().into_owned(), nev.to_owned());
        assert_eq!(
            elotte.get(&kulcs),
            utana.get(&kulcs),
            "{nev} helye változott"
        );
    }
    let ini = std::fs::read_to_string(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
    assert!(!rendez(&["b.jpg"], Some("d.jpg"))?);
    assert!(!rendez(&["b.jpg"], Some("b.jpg"))?);
    assert!(!rendez(&["x.jpg"], None)?);
    assert_eq!(
        std::fs::read_to_string(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?,
        ini
    );
    assert!(rendez(&["c.jpg"], None)?);
    assert_eq!(ujraolvasott(&mappa), ["b.jpg", "d.jpg", "a.jpg", "c.jpg"]);
    Ok(())
}
/// A rejtett kép nem kap helyet, a végén álló blokk végére ejtése viszont ír (PicasaPy).
#[test]
fn a_rejtett_kep_kimarad_es_a_vegere_ejtett_utolso_kep_is_ir() -> Result<(), String> {
    let tar = Tar::uj("kezi-rejtett")?;
    let mappa = tar.gyoker.clone();
    let nevek = ["a.jpg", "b.jpg", "rejtett.jpg", "z.jpg"];
    for nev in nevek {
        std::fs::write(mappa.join(nev), b"x").map_err(|h| h.to_string())?;
    }
    let sorok: Vec<_> = nevek.iter().map(|nev| sor(&mappa, nev)).collect();
    let lathato = ["a.jpg", "b.jpg", "z.jpg"].map(str::to_owned);
    let rendez = |nev: &str, cel, sorok: &[IndexeltAdat]| {
        atrendezes_es_iras(&mappa, &[nev.to_owned()], cel, &lathato, sorok)
    };
    // a látható szomszéd elé ejtve nem változik semmi, a közte álló rejtett képtől sem
    assert!(!rendez("b.jpg", Some("z.jpg"), &sorok)?);
    assert!(rendez("z.jpg", None, &sorok)?);
    assert!(ini_kepek(
        &mappa,
        "a=priority=0.0,b=priority=1.0,z=priority=2.0"
    ));
    let ini = std::fs::read_to_string(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
    assert!(!ini.contains("rejtett"), "{ini}");
    // még üres indexnél a rács sorrendjéből indul, nem marad el némán
    assert!(rendez("z.jpg", Some("a.jpg"), &[])?);
    assert!(ini_kepek(&mappa, "z=priority=-1.0"));
    Ok(())
}
#[test]
fn a_sajat_helyere_ejtes_a_blokkot_es_a_kozvetlen_utodjat_jelenti() {
    assert!(sajat_helyere_ejtes(&[2, 3], Some(3)));
    assert!(sajat_helyere_ejtes(&[2, 3], Some(4)));
    assert!(!sajat_helyere_ejtes(&[2, 3], Some(1)));
    assert!(!sajat_helyere_ejtes(&[2, 4], Some(5)));
    assert!(!sajat_helyere_ejtes(&[2, 3], None));
    assert!(!sajat_helyere_ejtes(&[], Some(0)));
}
/// Az elvétett ejtés (csoportköz, a rács alatti üres rész, a kép saját helye) nem ír.
#[test]
fn az_ures_teruletre_es_a_sajat_helyere_ejtes_nem_ir() -> Eredmeny {
    let mut k = kepernyo("kezi-elvetett")?;
    let _orzo = rendezoszallal(&k)?;
    let (forras, cel) = (k.forras.clone(), k.cel.clone());
    let elotte = fs::read(forras.join(".picasa.ini")).ok();
    let pont = k.cella(&forras.join("a 1.jpg"))?;
    let utod = k.cella(&forras.join("b.jpg"))?;
    let also = k.cella(&cel.join("d.jpg"))?;
    let kepsor = k.proba.app.get_racs_sor_magassag();
    let sor_alja = pont.1 - 9.0 - k.proba.app.get_cella_meret() / 2.0 + kepsor;
    for (mit, veg) in [
        ("közvetlen utód", utod),
        ("csoportköz", (pont.0, sor_alja + 7.0)),
        ("a rács alatt", (also.0, also.1 + kepsor + 20.0)),
    ] {
        k.kattint(pont, &[]);
        k.huz(pont, veg);
        k.felenged(veg);
        for _ in 0..15 {
            std::thread::sleep(Duration::from_millis(20));
            k.utemek(1);
        }
        let utana = fs::read(forras.join(".picasa.ini")).ok();
        assert_eq!(utana, elotte, "{mit}: nem íródhat semmi");
    }
    Ok(())
}
#[test]
fn a_kis_prioritas_a_horgony_es_az_album_huzas() -> Result<(), String> {
    assert_eq!(prioritas_szoveg(0.0000002), "2e-07");
    assert_eq!(prioritas_szoveg(0.000001234567), "1.23457e-06");
    assert_eq!(prioritas_szoveg(1.23456789), "1.23457");
    assert_eq!(prioritas_szoveg(3.0), "3.0");
    assert_eq!(prioritas_szoveg(1234567.0), "1.23457e+06");
    let uj = ["a.jpg", "x.jpg", "b.jpg", "y.jpg"]
        .map(str::to_owned)
        .to_vec();
    let meglevo = HashMap::from([("y.jpg".to_owned(), 20.0)]);
    let mozgatott: HashSet<&str> = ["a.jpg", "b.jpg"].into();
    let ertekek = kezi_ertekek(&uj, &meglevo, &mozgatott);
    assert_eq!(ertekek.get("a.jpg"), Some(&19.0));
    assert_eq!(ertekek.get("b.jpg"), Some(&19.5));
    let meglevo = HashMap::from([("z.jpg".to_owned(), 5.0)]);
    let uj = ["a.jpg", "b.jpg", "x.jpg"].map(str::to_owned).to_vec();
    let mozgatott: HashSet<&str> = ["a.jpg", "b.jpg"].into();
    let ertekek = kezi_ertekek(&uj, &meglevo, &mozgatott);
    assert_eq!(ertekek.get("a.jpg"), Some(&1.0));
    assert_eq!(ertekek.get("b.jpg"), Some(&2.0));
    album_huzas_ellenorzes()
}
fn album_huzas_ellenorzes() -> Result<(), String> {
    let tar = Tar::uj("album-huzas")?;
    let gyoker = tar.gyoker.clone();
    let (e, m) = (gyoker.join("elso"), gyoker.join("masodik"));
    for (mappa, nevek) in [(&e, ["a.jpg", "c.jpg"]), (&m, ["b.jpg", "d.jpg"])] {
        std::fs::create_dir_all(mappa).map_err(|h| h.to_string())?;
        let ini: String = nevek
            .iter()
            .map(|nev| {
                let _ = std::fs::write(mappa.join(nev), b"x");
                format!("[{nev}]\r\nalbums=masik,jegy\r\nalbumorder=masik:9.0,jegy:2.0\r\n")
            })
            .collect();
        ir(&mappa.join(".picasa.ini"), ini.as_bytes())?;
    }
    let jelenlegi = vec![
        e.join("a.jpg"),
        m.join("b.jpg"),
        m.join("d.jpg"),
        e.join("c.jpg"),
    ];
    let regen = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
    for ut in &jelenlegi {
        let fajl = fs::File::options().write(true).open(ut);
        fajl.and_then(|fajl| fajl.set_modified(regen))
            .map_err(|h| h.to_string())?;
    }
    let ideje = |ut: &Path| fs::metadata(ut).and_then(|m| m.modified()).ok();
    let (uj, kimaradt) = album_atrendezes_es_iras(
        "jegy",
        &jelenlegi,
        &[e.join("c.jpg")],
        Some(&e.join("a.jpg")),
    )
    .ok_or("nincs új sorrend")?;
    assert_eq!(
        uj,
        [
            e.join("c.jpg"),
            e.join("a.jpg"),
            m.join("b.jpg"),
            m.join("d.jpg")
        ]
    );
    assert!(kimaradt.is_empty(), "{kimaradt:?}");
    let ini = fs::read_to_string(e.join(".picasa.ini")).map_err(|h| h.to_string())?;
    assert!(ini.contains("albumorder=masik:9.0,jegy:1.0"), "{ini}");
    assert!(ini.contains("albumorder=masik:9.0,jegy:2.0"), "{ini}");
    assert!(ini_kepek(&m, "b=jegy:3.0,d=jegy:4.0"));
    // az a.jpg helye nem változott, ezért a fájl ideje sem (PicasaPy `changed_photo_sections`)
    assert_eq!(ideje(&e.join("a.jpg")), Some(regen));
    assert_ne!(ideje(&e.join("c.jpg")), Some(regen));
    // egy másik húzás régi pillanatképe a lemezen álló sorrendre frissül
    assert_eq!(friss_sorrend("jegy", jelenlegi.clone()), uj);
    assert_eq!(friss_sorrend("nincs", jelenlegi.clone()), jelenlegi);
    // a mentés helyén álló mappa miatt az írás hibázik
    let mentes = m.join(".picasa.ini.bak");
    if mentes.is_file() {
        fs::remove_file(&mentes).map_err(|h| h.to_string())?;
    }
    fs::create_dir(&mentes).map_err(|h| h.to_string())?;
    let (uj, kimaradt) =
        album_atrendezes_es_iras("jegy", &uj, &[e.join("a.jpg")], Some(&e.join("c.jpg")))
            .ok_or("nincs új sorrend")?;
    assert_eq!(uj[0], e.join("a.jpg"));
    assert!(ini_kepek(&e, "a=jegy:1.0,c=jegy:2.0"));
    assert_eq!(kimaradt.len(), 1, "{kimaradt:?}");
    assert!(kimaradt[0].contains("masodik"), "{kimaradt:?}");
    // a kiírhatatlan mappa képe a lemezen álló helyén marad
    let (mutatott, kimaradt) =
        album_atrendezes_es_iras("jegy", &uj, &[m.join("d.jpg")], Some(&e.join("a.jpg")))
            .ok_or("nincs új sorrend")?;
    assert_eq!(kimaradt.len(), 1, "{kimaradt:?}");
    assert!(ini_kepek(&e, "a=jegy:2.0,c=jegy:3.0"));
    assert_eq!(
        nevek(mutatott.iter()),
        ["a.jpg", "c.jpg", "b.jpg", "d.jpg"],
        "a d.jpg áthelyezése nem íródott ki"
    );
    Ok(())
}
#[test]
fn a_mappa_vegere_huzas_sorrendje_ujraolvasva_megmarad() -> Eredmeny {
    let mut k = kepernyo("veg-jeloles")?;
    let _orzo = rendezoszallal(&k)?;
    let forras = k.forras.clone();
    let pont = k.cella(&forras.join("a 1.jpg"))?;
    let utolso = k.cella(&forras.join("c.jpg"))?;
    let app = &k.proba.app;
    let szel = crate::elrendezes::cella_kiosztott_szelesseg(
        app.get_racs_szelesseg(),
        app.get_cella_meret(),
    );
    let veg = (utolso.0 + szel, utolso.1);
    k.kattint(pont, &[]);
    k.huz(pont, veg);
    k.felenged(veg);
    varj(&mut k, "a végére ejtés kiíródik", |_| {
        ini_kepek(&forras, "b=priority=0.0,c=priority=1.0,a 1=priority=2.0")
    })?;
    assert_eq!(ujraolvasott(&forras), ["b.jpg", "c.jpg", "a 1.jpg"]);
    Ok(())
}
#[test]
fn az_irasi_hiba_uzenete_a_hibasavban_all_es_nem_ir() -> Eredmeny {
    let mut k = kepernyo("irasi-hiba")?;
    let _orzo = rendezoszallal(&k)?;
    let forras = k.forras.clone();
    fs::create_dir(forras.join(".picasa.ini.bak")).map_err(|h| h.to_string())?;
    let cel = k.cella(&forras.join("a 1.jpg"))?;
    let pont = k.cella(&forras.join("c.jpg"))?;
    k.kattint(pont, &[]);
    k.huz(pont, cel);
    k.felenged(cel);
    varj(&mut k, "az írási hiba üzenete megjelenik", |k| {
        k.proba
            .app
            .global::<HibasavAllapot>()
            .get_szoveg()
            .contains("A mappa sorrendje nem menthető")
    })?;
    let ini = fs::read_to_string(forras.join(".picasa.ini")).map_err(|h| h.to_string())?;
    assert!(!ini.contains("priority="), "{ini}");
    Ok(())
}
#[test]
fn az_album_huzasa_valodi_egerrel_a_rejtett_tag_helyet_is_megtartja() -> Eredmeny {
    let tar = Tar::uj("album-huzas-eger")?;
    let (lib, gyorstar) = (tar.mappa("Képtár")?, tar.mappa("gyorstar")?);
    let (forras, cel) = (lib.join("Nyári képek"), lib.join("Őszi válogatás"));
    for ut in ["a 1.jpg", "b.jpg", "c.jpg"].map(|nev| forras.join(nev)) {
        ir(&ut, b"kep")?;
    }
    ir(&cel.join("d.jpg"), b"kep")?;
    ir(&forras.join(".picasa.ini"), "[.album:jegy970]\r\nname=Próba\r\ntoken=jegy970\r\n[a 1.jpg]\r\nalbums=jegy970\r\nalbumorder=jegy970:1.0\r\n[b.jpg]\r\nalbums=jegy970\r\nalbumorder=jegy970:2.0\r\n[c.jpg]\r\nhidden=yes\r\nalbums=jegy970\r\nalbumorder=jegy970:3.0\r\n".as_bytes())?;
    ir(
        &cel.join(".picasa.ini"),
        "[d.jpg]\r\nalbums=jegy970\r\nalbumorder=jegy970:4.0\r\n".as_bytes(),
    )?;
    let mut k = kepernyo_tarbol(tar, &gyorstar, lib, forras.clone(), cel.clone())?;
    let _orzo = rendezoszallal(&k)?;
    varj(&mut k, "az album beolvasódik", |k| {
        let oldalsav = k.proba.kezelo.oldalsav_kezelo.borrow();
        oldalsav.albumok.albumlista.tagok("jegy970", true).len() == 4
    })?;
    let oldalsav = Rc::clone(&k.proba.kezelo.oldalsav_kezelo);
    let modell = Rc::clone(&k.proba.kezelo.modell);
    {
        let mut allapot = k.proba.kezelo.allapot.borrow_mut();
        oldalsav.borrow_mut().albumok.album_valasztas(
            &k.proba.app,
            &mut allapot,
            &mut k.proba.kezelo.kijeloles,
            &modell,
            "jegy970",
        );
    }
    k.utemek(3);
    // mindkét csoport képei a látható részen legyenek
    k.proba.app.set_gorgetes(-150.0);
    k.rajzol();
    assert_eq!(racs_nevek(&k), ["a 1.jpg", "b.jpg", "d.jpg"]);
    let pont = k.cella(&cel.join("d.jpg"))?;
    let celpont = k.cella(&forras.join("a 1.jpg"))?;
    k.kattint(pont, &[]);
    k.huz(pont, celpont);
    k.felenged(celpont);
    varj(
        &mut k,
        "az album új sorrendje kiíródik és a rács rendeződik",
        |k| {
            racs_nevek(k) == ["d.jpg", "a 1.jpg", "b.jpg"]
                && ini_kepek(&cel, "d=jegy970:1.0")
                && ini_kepek(&forras, "a 1=jegy970:2.0,b=jegy970:3.0,c=jegy970:4.0")
        },
    )?;
    k.proba.app.set_gorgetes(-150.0);
    k.rajzol();
    let pont = k.cella(&forras.join("b.jpg"))?;
    let celpont = k.cella(&cel.join("d.jpg"))?;
    k.kattint(pont, &[]);
    k.huz(pont, celpont);
    k.felenged(celpont);
    varj(&mut k, "a második húzás az albumban is megmarad", |k| {
        racs_nevek(k) == ["b.jpg", "d.jpg", "a 1.jpg"]
            && ini_kepek(&forras, "b=jegy970:1.0,a 1=jegy970:3.0,c=jegy970:4.0")
            && ini_kepek(&cel, "d=jegy970:2.0")
    })?;
    Ok(())
}
