use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use slint::platform::Key;
use slint::{ComponentHandle, Model};

use super::{
    allapot_nullazasa, beillesztes, lanc_masolata, lanc_olvasasa, vagas_tukre, van_masolat,
    van_visszavonas, visszavonas,
};
use crate::athelyezes::tesztek::{ir, Tar};
use crate::felulet::felulet_indulo::InduloAllapot;
use crate::felulet::racs_tesztek::Proba;
use crate::felulet_generalt::EffektusVagolapAllapot;
use crate::racsmodell::Allapot;
use crate::MenuAllapot;

// A futtatott PicasaPy bájtjai: `tests/effektus_vagolap_943_picasapy.py ini`.
include!("../tests/data/effektus_vagolap_943_mintak.rs");

#[path = "effektus_vagolap_kep_tesztek.rs"]
mod kep;

type Eredmeny = Result<(), String>;

/// Egy 640x480-as, rajzolt táj: ég, nap és domb, képenként más színvilággal,
/// hogy a szépia, a fekete-fehér és a vágás a képen is látsszon.
fn minta_jpg(sorszam: u32) -> Result<Vec<u8>, String> {
    const SZINEK: [([u8; 3], [u8; 3]); 5] = [
        ([70, 130, 200], [60, 140, 70]),
        ([230, 120, 60], [110, 60, 130]),
        ([60, 170, 170], [180, 140, 50]),
        ([200, 80, 100], [40, 90, 120]),
        ([120, 100, 200], [150, 90, 40]),
    ];
    let (eg, fold) = SZINEK[sorszam as usize % SZINEK.len()];
    let kep = image::RgbImage::from_fn(640, 480, |x, y| {
        let nap = (x as i32 - 180).pow(2) + (y as i32 - 130).pow(2) < 55 * 55;
        let domb = 250 + ((x + sorszam * 70) % 240).abs_diff(120);
        if y > domb {
            image::Rgb(fold.map(|c| c.saturating_sub((y / 12) as u8)))
        } else if nap {
            image::Rgb([250, 220, 60])
        } else {
            image::Rgb(eg.map(|c| c.saturating_add((y / 6) as u8)))
        }
    });
    let mut puffer = Cursor::new(Vec::new());
    kep.write_to(&mut puffer, image::ImageFormat::Jpeg)
        .map_err(|hiba| hiba.to_string())?;
    Ok(puffer.into_inner())
}

/// A rács `index`. cellájának bélyegképe.
fn belyeg(proba: &Proba, index: usize) -> Option<slint::Image> {
    proba
        .kezelo
        .modell
        .row_data(1 + index / 4)
        .and_then(|sor| sor.cellak.row_data(index % 4))
        .map(|cella| cella.kep)
        .filter(|kep| kep.size().width > 0)
}

/// Igaz, ha a kép megvan, és minden képpontja szürke.
fn minden_szurke(kep: &slint::Image) -> bool {
    kep.to_rgba8().is_some_and(|puffer| {
        !puffer.as_slice().is_empty() && puffer.as_slice().iter().all(|p| p.r == p.g && p.g == p.b)
    })
}

fn utemek(proba: &mut Proba, db: usize) {
    for _ in 0..db {
        slint::platform::update_timers_and_animations();
        proba.kezelo.utem(&proba.app);
    }
}

fn var(proba: &mut Proba, mit: &str, mut feltetel: impl FnMut(&Proba) -> bool) -> Eredmeny {
    let veg = Instant::now() + Duration::from_secs(20);
    while !feltetel(proba) {
        if Instant::now() > veg {
            return Err(format!("időtúllépés: {mit}"));
        }
        std::thread::sleep(Duration::from_millis(20));
        utemek(proba, 1);
    }
    Ok(())
}

fn felulettel(nev: &str) -> Result<(Proba, Tar, PathBuf, super::Orzo), String> {
    allapot_nullazasa();
    let tar = Tar::uj(nev)?;
    let lib = tar.mappa("keptar")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let mappa = lib.join("mappa");
    for (sorszam, fajl) in ["a.jpg", "b.jpg", "c.jpg", "d.jpg", "e.jpg"]
        .iter()
        .enumerate()
    {
        ir(&mappa.join(fajl), &minta_jpg(sorszam as u32)?)?;
    }
    ir(
        &mappa.join(".picasa.ini"),
        b"[a.jpg]\nfilters=bw=1;crop64=1,000000008000ffff;\ncrop=rect64(000000008000ffff)\n\
          [b.jpg]\nfilters=sepia=1;\n",
    )?;
    let mut proba = Proba::uj(680)?;
    let munkak = Arc::clone(&proba.kezelo.munkak);
    *proba.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
    proba.kezelo.modell.ujraepit();
    proba.kezelo.indulo = InduloAllapot::default();
    proba
        .kezelo
        .olvasd_be(&gyorstar, std::slice::from_ref(&lib), true);
    proba
        .kezelo
        .varj_indulora(&proba.app, Duration::from_secs(20))?;
    let orzo = super::bekot(&proba.app, &proba.kezelo);
    utemek(&mut proba, 4);
    Ok((proba, tar, mappa, orzo))
}

fn ini(mappa: &Path) -> String {
    fs::read_to_string(mappa.join(".picasa.ini")).unwrap_or_default()
}

fn db(tartalom: &str, minta: &str) -> usize {
    tartalom.matches(minta).count()
}

#[test]
fn masolas_beillesztes_es_visszavonas_a_menubol() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("effektus-menubol")?;
    proba.kezelo.allapot.borrow_mut().kijeloles_frissit(&[2, 0]);
    let utak = proba
        .kezelo
        .allapot
        .borrow()
        .kijelolt_utak_valasztas_szerint();
    assert!(
        utak[0].ends_with("c.jpg") && utak[1].ends_with("a.jpg"),
        "{utak:?}"
    );
    assert!(!van_masolat() && !van_visszavonas());
    proba.kep_kattintas(0, &[])?;
    assert!(!crate::menusor_felulet::elerheto(
        &proba.app,
        "menuEditPasteEffects"
    ));
    assert!(!crate::menusor_felulet::elerheto(
        &proba.app,
        "menuEditUndoPasteAllEffects"
    ));
    let elotte = ini(&mappa);
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    var(&mut proba, "másolás", |_| van_masolat())?;
    assert_eq!(ini(&mappa), elotte, "a másolás lemezre írt");
    proba.kep_kattintas(1, &[])?;
    proba.kep_kattintas(2, &[Key::Control])?;
    proba.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    var(&mut proba, "beillesztés", |_| van_visszavonas())?;
    let tartalom = ini(&mappa);
    assert_eq!(
        db(&tartalom, "filters=bw=1;crop64=1,000000008000ffff;"),
        3,
        "{tartalom}"
    );
    assert_eq!(
        db(&tartalom, "crop=rect64(000000008000ffff)"),
        3,
        "{tartalom}"
    );
    assert!(!tartalom.contains("sepia"), "a régi lánc megmaradt");
    proba.menupont_kattintas("menuEdit", "menuEditUndoPasteAllEffects")?;
    let mappa2 = mappa.clone();
    var(&mut proba, "visszavonás", |_| {
        !van_visszavonas() && ini(&mappa2).contains("filters=sepia=1;")
    })?;
    let tartalom = ini(&mappa);
    assert!(tartalom.contains("[b.jpg]") && tartalom.contains("filters=sepia=1;"));
    assert_eq!(
        db(&tartalom, "filters=bw=1;crop64=1,000000008000ffff;"),
        1,
        "{tartalom}"
    );
    assert_eq!(db(&tartalom, "crop=rect64"), 1);
    Ok(())
}

#[test]
fn tobb_kepnel_tajekoztato_ablak_nyilik_es_a_masolat_marad() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("effektus-tobb-kep")?;
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    var(&mut proba, "másolás", |_| van_masolat())?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    utemek(&mut proba, 2);
    assert!(
        proba.app.global::<EffektusVagolapAllapot>().get_nyitva(),
        "nem nyílt meg a tájékoztató ablak"
    );
    assert!(van_masolat(), "a korábbi másolat elveszett");
    proba.billentyu(Key::Escape);
    assert!(!proba.app.global::<EffektusVagolapAllapot>().get_nyitva());
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    utemek(&mut proba, 2);
    assert!(proba.app.global::<EffektusVagolapAllapot>().get_nyitva());
    proba.menut_rajzol();
    proba.kattint(654.0, 377.0, &[]);
    assert!(!proba.app.global::<EffektusVagolapAllapot>().get_nyitva());
    proba.kep_kattintas(2, &[])?;
    proba.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    var(&mut proba, "beillesztés", |_| van_visszavonas())?;
    let tartalom = ini(&mappa);
    assert_eq!(
        db(&tartalom, "filters=bw=1;crop64=1,000000008000ffff;"),
        2,
        "{tartalom}"
    );
    assert!(
        tartalom.contains("filters=sepia=1;"),
        "a második kép változott"
    );
    Ok(())
}

#[test]
fn ures_lanc_beillesztese_torli_a_kulcsokat() -> Eredmeny {
    let tar = Tar::uj("effektus-ures")?;
    let mappa = tar.mappa("mappa")?;
    ir(
        &mappa.join(".picasa.ini"),
        b"[a.jpg]\nfilters=bw;\ncrop=rect64(000000008000ffff)\nstar=yes\n",
    )?;
    let utak = vec![mappa.join("a.jpg")];
    let korabbi = beillesztes(&utak, "", &|_| ()).map_err(|hiba| hiba.to_string())?;
    let tartalom = ini(&mappa);
    assert!(!tartalom.contains("filters="), "maradt lánc: {tartalom}");
    assert!(
        !tartalom.contains("crop="),
        "maradt tükör kulcs: {tartalom}"
    );
    assert!(tartalom.contains("star=yes"), "más kulcs is törlődött");
    visszavonas(&korabbi, &|_| ()).map_err(|hiba| hiba.to_string())?;
    let tartalom = ini(&mappa);
    assert!(tartalom.contains("filters=bw;"));
    assert!(tartalom.contains("crop=rect64(000000008000ffff)"));
    ir(&mappa.join(".picasa.ini"), b"[a.jpg]\nfilters=\nstar=yes\n")?;
    let korabbi = beillesztes(&utak, "bw=1;", &|_| ()).map_err(|hiba| hiba.to_string())?;
    visszavonas(&korabbi, &|_| ()).map_err(|hiba| hiba.to_string())?;
    assert!(
        ini(&mappa).contains("filters=\n"),
        "az üres sor elveszett: {}",
        ini(&mappa)
    );
    Ok(())
}

#[test]
fn a_lanc_alakja_es_a_vagas_tukre() -> Eredmeny {
    assert_eq!(lanc_masolata(None)?, "");
    assert_eq!(lanc_masolata(Some("bw=1"))?, "bw=1;");
    assert_eq!(lanc_masolata(Some("bw=1;;sepia=1"))?, "bw=1;sepia=1;");
    assert_eq!(lanc_masolata(Some("bw="))?, "bw=;");
    assert_eq!(
        lanc_masolata(Some("nincsilyen=1;bw=1;"))?,
        "nincsilyen=1;bw=1;"
    );
    assert_eq!(
        lanc_masolata(Some("colorfix=1,ff8040,0.500000;"))?,
        "colorfix=1,0.500000,ff8040;"
    );
    assert_eq!(
        lanc_masolata(Some("colorfix=1,ff8040;"))?,
        "colorfix=1,0.000000,ff8040;"
    );
    assert_eq!(
        lanc_masolata(Some("colorfix=1,0.500000,ff8040;"))?,
        "colorfix=1,0.500000,ff8040;"
    );
    assert!(lanc_masolata(Some("bw")).is_err());
    assert!(lanc_masolata(Some("=1;")).is_err());
    assert_eq!(vagas_tukre("bw=1;"), None);
    assert_eq!(
        vagas_tukre("crop64=1,000000008000ffff;crop64=1,40004000c000c000;").as_deref(),
        Some("rect64(40004000c000c000)"),
        "az utolsó vágás tükör kulcsa"
    );
    assert_eq!(vagas_tukre("crop64=1,zzzz;"), None);
    assert_eq!(
        vagas_tukre("crop64=1,8000ffffffff;").as_deref(),
        Some("rect64(00008000ffffffff)")
    );
    assert_eq!(
        vagas_tukre("crop64=1,40004000C000C000;").as_deref(),
        Some("rect64(40004000c000c000)")
    );
    assert_eq!(
        vagas_tukre("crop64=1,40004000c000c000;crop64=1;").as_deref(),
        Some("rect64(40004000c000c000)")
    );
    // a PicasaPy `EditSession.crop()` szabálya: hátulról az első, legalább két
    // paraméteres `crop64` dönt, hibás értéke esetén nincs tükör kulcs
    assert_eq!(
        vagas_tukre("crop64=1,40004000c000c000;crop64=1,zzzz;"),
        None
    );
    assert_eq!(vagas_tukre("crop64=1,40004000c000c000;crop64=1,;"), None);
    assert_eq!(
        vagas_tukre("crop64=1,40004000c000c000;crop64=;").as_deref(),
        Some("rect64(40004000c000c000)")
    );
    assert_eq!(
        vagas_tukre("crop64=1,rect64(8000ffffffff);").as_deref(),
        Some("rect64(00008000ffffffff)")
    );
    assert_eq!(
        lanc_masolata(Some("retouch=1,0.5,0.5;redeye=1;"))?,
        "retouch=1,0.5,0.5;redeye=1;"
    );
    Ok(())
}

#[test]
fn ket_mappas_beillesztes_sorrendje_es_hibaja() -> Eredmeny {
    let tar = Tar::uj("effektus-ket-mappa")?;
    let kesobbi = tar.mappa("z-mappa")?;
    let korabbi = tar.mappa("a-mappa")?;
    ir(&kesobbi.join(".picasa.ini"), b"[a.jpg]\nfilters=sepia=1;\n")?;
    ir(&korabbi.join(".picasa.ini"), b"[b.jpg]\nfilters=sepia=1;\n")?;
    let utak = vec![kesobbi.join("a.jpg"), korabbi.join("b.jpg")];
    let korabbi_allapot = beillesztes(&utak, "bw=1;", &|_| ()).map_err(|hiba| hiba.to_string())?;
    assert_eq!(ini(&kesobbi), "[a.jpg]\nfilters=bw=1;\n");
    assert_eq!(ini(&korabbi), "[b.jpg]\nfilters=bw=1;\n");
    assert_eq!(korabbi_allapot[0].0, utak[0]);
    assert_eq!(korabbi_allapot[1].0, utak[1]);
    visszavonas(&korabbi_allapot, &|_| ()).map_err(|hiba| hiba.to_string())?;
    assert!(ini(&kesobbi).contains("filters=sepia=1;"));
    assert!(ini(&korabbi).contains("filters=sepia=1;"));
    Ok(())
}

fn bajtra_egyezik(ut: &Path, vart: &[u8], mit: &str) -> Eredmeny {
    let kapott = fs::read(ut).map_err(|hiba| format!("{mit}: {hiba}"))?;
    if kapott == vart {
        return Ok(());
    }
    Err(format!(
        "{mit}: eltér a PicasaPy kimenetétől\nvárt:   {:?}\nkapott: {:?}",
        String::from_utf8_lossy(vart),
        String::from_utf8_lossy(&kapott)
    ))
}

#[test]
fn a_beillesztes_es_a_visszavonas_bajtra_a_picasapy_kimenete() -> Eredmeny {
    let mut hibak = Vec::new();
    for eset in PICASAPY_ESETEK {
        let tar = Tar::uj(&format!("effektus-bajt-{}", eset.nev))?;
        let mappa = tar.mappa("mappa")?;
        let ini_ut = mappa.join(".picasa.ini");
        ir(&ini_ut, eset.elotte)?;
        let lanc = lanc_olvasasa(&mappa.join("forras.jpg"))
            .map_err(|hiba| format!("{}: {hiba:?}", eset.nev))?;
        let celok = [mappa.join("cel-1.jpg"), mappa.join("cel-2.jpg")];
        let korabbi = beillesztes(&celok, &lanc, &|_| ()).map_err(|hiba| hiba.to_string())?;
        let mit = format!("{} beillesztés", eset.nev);
        hibak.extend(bajtra_egyezik(&ini_ut, eset.beillesztve, &mit).err());
        visszavonas(&korabbi, &|_| ()).map_err(|hiba| hiba.to_string())?;
        let mit = format!("{} visszavonás", eset.nev);
        hibak.extend(bajtra_egyezik(&ini_ut, eset.visszavonva, &mit).err());
    }
    assert!(hibak.is_empty(), "{}", hibak.join("\n"));
    Ok(())
}

/// Mivel nem írható a mappa: írásvédett mappa, vagy (a rendszergazdát is
/// megállítva) mappa a `pr-ini` `.picasa.ini.bak` mentésének helyén.
#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Akadaly {
    Irasvedett,
    MentesHelyen,
}

/// Egy kétmappás beillesztés a PicasaPy mért kimenetéhez; a kimenet igaz, ha a
/// hiba tényleg bekövetkezett (rendszergazdaként az írásvédettség nem fog).
#[cfg(unix)]
fn ket_mappas_eset(eset: &PicasaPyKetmappas, akadaly: Akadaly) -> Result<bool, String> {
    use std::os::unix::fs::PermissionsExt;
    let tar = Tar::uj(&format!("effektus-{akadaly:?}-{}", eset.vedett))?;
    for (nev, tartalom) in KETMAPPAS_ELOTTE {
        ir(&tar.mappa(nev)?.join(".picasa.ini"), tartalom)?;
    }
    let lanc = lanc_olvasasa(&tar.gyoker.join("ket-forras").join("forras.jpg"))
        .map_err(|hiba| format!("{hiba:?}"))?;
    let utak = [
        tar.gyoker.join("ket-a").join("cel-1.jpg"),
        tar.gyoker.join("ket-b").join("cel-2.jpg"),
    ];
    let vedett = tar.gyoker.join(eset.vedett);
    let jog = |mod_: u32| fs::set_permissions(&vedett, fs::Permissions::from_mode(mod_));
    if akadaly == Akadaly::Irasvedett {
        jog(0o555).map_err(|hiba| hiba.to_string())?;
    } else {
        fs::create_dir(vedett.join(".picasa.ini.bak")).map_err(|hiba| hiba.to_string())?;
    }
    let irt = std::cell::RefCell::new(Vec::new());
    let eredmeny = beillesztes(&utak, &lanc, &|kepek| {
        irt.borrow_mut().extend_from_slice(kepek);
    });
    jog(0o755).map_err(|hiba| hiba.to_string())?;
    if eredmeny.is_ok() {
        assert!(ini(&tar.gyoker.join("ket-a")).contains("filters=bw=1;"));
        assert!(ini(&tar.gyoker.join("ket-b")).contains("filters=bw=1;"));
        return Ok(false);
    }
    // a hiba előtt kiírt mappa képe ismert, így a felületen azonnal frissülhet
    let kiirt = if eset.vedett == "ket-b" { 1 } else { 0 };
    assert_eq!(irt.into_inner(), utak[..kiirt]);
    for (mappa, vart) in [("ket-a", eset.ket_a), ("ket-b", eset.ket_b)] {
        let mit = format!("{akadaly:?}, védett {}: {mappa}", eset.vedett);
        bajtra_egyezik(&tar.gyoker.join(mappa).join(".picasa.ini"), vart, &mit)?;
    }
    Ok(true)
}

/// Két mappa, az egyik nem írható: a PicasaPy a kijelölés sorrendjében ír, az
/// első hibánál megáll, a hibás mappa fájlja bájtra érintetlen marad.
#[cfg(unix)]
#[test]
fn ket_mappas_beillesztes_nem_irhato_mappaval_a_picasapy_szerint() -> Eredmeny {
    use std::io::Write;
    for eset in PICASAPY_KETMAPPAS {
        let irasvedett = ket_mappas_eset(eset, Akadaly::Irasvedett)?;
        assert!(
            ket_mappas_eset(eset, Akadaly::MentesHelyen)?,
            "a mentés helyén álló mappa mellett is sikerült az írás"
        );
        let sor = format!(
            "KETMAPPAS: védett={} irasvedett-hiba={irasvedett}\n",
            eset.vedett
        );
        std::io::stdout()
            .write_all(sor.as_bytes())
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

#[test]
fn nezo_celkep_nelkul_a_menu_szurke_es_a_nezo_frissul() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("effektus-nezo")?;
    proba.app.set_nezo_nyitva(true);
    assert!(
        !crate::menusor_felulet::elerheto(&proba.app, "menuEditCopyEffects"),
        "célkép nélkül is él a másolás"
    );
    proba.app.set_nezo_nyitva(false);
    proba.kep_kattintas(0, &[])?;
    assert!(crate::menusor_felulet::elerheto(
        &proba.app,
        "menuEditCopyEffects"
    ));
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    var(&mut proba, "másolás", |_| van_masolat())?;
    proba.app.set_nezo_nyitva(true);
    assert!(
        !crate::menusor_felulet::elerheto(&proba.app, "menuEditPasteEffects"),
        "célkép nélkül is él a beillesztés"
    );
    proba.app.set_nezo_nyitva(false);
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 1));
    var(&mut proba, "nézőkép", |proba| {
        proba.app.get_nezo_kep().size().width > 0
    })?;
    // a célkép szépia lánca színes képet ad: a beillesztés előtt nem szürke
    let elotte = proba.app.get_nezo_kep();
    assert!(!minden_szurke(&elotte), "a szépia kép szürkén rajzolódott");
    proba.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    let mut urult = false;
    var(&mut proba, "beillesztés", |proba| {
        if proba.app.get_nezo_kep().size().width == 0 {
            urult = true;
        }
        van_visszavonas() && proba.app.get_nezo_kep().size().width > 0
    })?;
    assert!(urult, "a nyitott néző képe nem töltődött újra");
    // a beillesztett lánc fekete-fehér és a bal félre vág: a néző ezt rajzolja
    var(&mut proba, "fekete-fehér nézőkép", |proba| {
        minden_szurke(&proba.app.get_nezo_kep())
    })?;
    let utana = proba.app.get_nezo_kep().size();
    let elotte = elotte.size();
    assert!(
        utana.width * elotte.height < utana.height * elotte.width * 3 / 4,
        "a vágás nem látszik a nézőben: {elotte:?} -> {utana:?}"
    );
    assert!(ini(&mappa).contains("[b.jpg]"));
    assert_eq!(
        db(&ini(&mappa), "filters=bw=1;crop64=1,000000008000ffff;"),
        2
    );
    Ok(())
}

#[test]
fn irasi_hiba_a_hibasavon_jelenik_meg() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("effektus-hibasav")?;
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    var(&mut proba, "másolás", |_| van_masolat())?;
    fs::remove_file(mappa.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    fs::create_dir(mappa.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    proba.kep_kattintas(1, &[])?;
    proba.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    var(&mut proba, "hibasáv", |proba| {
        !proba
            .app
            .global::<crate::HibasavAllapot>()
            .get_szoveg()
            .is_empty()
    })?;
    assert!(
        !van_visszavonas(),
        "hibás beillesztés után is él a visszavonás"
    );
    let szoveg = proba
        .app
        .global::<crate::HibasavAllapot>()
        .get_szoveg()
        .to_string();
    assert!(
        szoveg.contains(&mappa.join(".picasa.ini").display().to_string()),
        "a hiba nem nevezi meg az útvonalat: {szoveg}"
    );
    Ok(())
}

/// A menüpont kérése ütem nélkül, hogy több kérés egymás után sorba állhasson.
fn kerve(proba: &Proba, azonosito: &str) {
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_effektus_kerve(azonosito.into());
}

#[test]
fn futo_beillesztes_kozben_kert_visszavonas_a_kattintas_allapotara_hat() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("effektus-sor-visszavonas")?;
    // másolás és azonnali beillesztés: a sorban előtte álló másolás lánca
    // íródik ki, nem a kattintáskor még üres vágólap
    proba.kep_kattintas(1, &[])?;
    kerve(&proba, "menuEditCopyEffects");
    proba.kezelo.allapot.borrow_mut().kijeloles_frissit(&[2]);
    kerve(&proba, "menuEditPasteEffects");
    let mappa2 = mappa.clone();
    var(&mut proba, "másolás utáni beillesztés", |_| {
        db(&ini(&mappa2), "filters=sepia=1;") == 2
    })?;
    // átfedő célkép: beillesztés, ugyanoda még egyszer, közben visszavonás.
    // A visszavonás a legutóbbi beillesztést vonja vissza, az első marad,
    // a korabbi üres lesz
    proba.kep_kattintas(0, &[])?;
    kerve(&proba, "menuEditCopyEffects");
    proba.kezelo.allapot.borrow_mut().kijeloles_frissit(&[1]);
    kerve(&proba, "menuEditPasteEffects");
    kerve(&proba, "menuEditPasteEffects");
    kerve(&proba, "menuEditUndoPasteAllEffects");
    var(&mut proba, "sorban futó visszavonás", |_| {
        !van_visszavonas() && db(&ini(&mappa2), "filters=bw=1;crop64=1,000000008000ffff;") == 2
    })?;
    assert_eq!(db(&ini(&mappa), "filters=sepia=1;"), 1, "{}", ini(&mappa));
    Ok(())
}

#[test]
fn kilepeskor_a_sorban_allo_keresek_is_lefutnak() -> Eredmeny {
    let (mut proba, _tar, mappa, orzo) = felulettel("effektus-kilepes")?;
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    var(&mut proba, "másolás", |_| van_masolat())?;
    proba.kezelo.allapot.borrow_mut().kijeloles_frissit(&[1]);
    let menu = proba.app.global::<MenuAllapot>();
    menu.invoke_effektus_kerve("menuEditPasteEffects".into());
    menu.invoke_effektus_kerve("menuEditUndoPasteAllEffects".into());
    drop(orzo);
    let tartalom = ini(&mappa);
    assert!(tartalom.contains("filters=sepia=1;"), "{tartalom}");
    assert_eq!(
        db(&tartalom, "filters=bw=1;crop64=1,000000008000ffff;"),
        1,
        "{tartalom}"
    );
    assert!(!van_visszavonas());
    Ok(())
}

#[test]
fn inditasi_hiba_utan_a_kovetkezo_keres_indul() -> Eredmeny {
    allapot_nullazasa();
    let varakozo: super::VarakozoSor = std::rc::Rc::new(std::cell::RefCell::new(
        [super::Keres::Visszavonas, super::Keres::Visszavonas]
            .into_iter()
            .collect(),
    ));
    let mut probalkozasok = 0;
    let hibak = super::kovetkezo_inditasa(&varakozo, &None, |_munka| {
        probalkozasok += 1;
        if probalkozasok == 1 {
            Err("a szál nem indult".to_string())
        } else {
            Ok(())
        }
    });
    assert_eq!(probalkozasok, 2, "a második kérés nem indult el");
    assert_eq!(hibak.len(), 1);
    assert!(varakozo.borrow().is_empty());
    Ok(())
}

#[test]
fn irasi_hiba_megnevezi_a_hibas_mappat() -> Eredmeny {
    let tar = Tar::uj("effektus-hibas-mappa")?;
    let jo = tar.mappa("jo-mappa")?;
    let hibas = tar.mappa("hibas-mappa")?;
    ir(&jo.join(".picasa.ini"), b"[a.jpg]\nfilters=sepia=1;\n")?;
    fs::create_dir(hibas.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    let utak = vec![jo.join("a.jpg"), hibas.join("b.jpg")];
    let hiba = beillesztes(&utak, "bw=1;", &|_| ())
        .err()
        .ok_or("a hibás mappába is sikerült az írás")?
        .to_string();
    assert!(
        hiba.contains(&hibas.join(".picasa.ini").display().to_string()),
        "a hiba nem a hibás mappát nevezi meg: {hiba}"
    );
    assert!(
        !hiba.contains(&jo.join(".picasa.ini").display().to_string()),
        "a hiba a jó mappát is megnevezi: {hiba}"
    );
    assert!(
        ini(&jo).contains("filters=bw=1;"),
        "a jó mappa nem íródott ki"
    );
    // a visszavonás hibaága is megnevezi az útvonalat
    let korabbi = beillesztes(&utak[..1], "sepia=1;", &|_| ()).map_err(|hiba| hiba.to_string())?;
    fs::remove_file(jo.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    fs::create_dir(jo.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    let hiba = visszavonas(&korabbi, &|_| ())
        .err()
        .ok_or("a hibás mappába is sikerült a visszavonás")?
        .to_string();
    assert!(
        hiba.contains(&jo.join(".picasa.ini").display().to_string()),
        "a visszavonás hibája nem nevezi meg az útvonalat: {hiba}"
    );
    Ok(())
}

#[test]
fn szurkites_videonal_es_kijeloles_nelkul() -> Eredmeny {
    let (mut proba, _tar, _mappa, _orzo) = felulettel("effektus-szurkites")?;
    for azonosito in ["menuEditCopyEffects", "menuEditPasteEffects"] {
        assert!(
            !crate::menusor_felulet::elerheto(&proba.app, azonosito),
            "kijelölés nélkül is él: {azonosito}"
        );
    }
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    var(&mut proba, "másolás", |_| van_masolat())?;
    assert!(crate::menusor_felulet::elerheto(
        &proba.app,
        "menuEditPasteEffects"
    ));
    // csak videó kijelölve, majd vegyes kijelölés: a PicasaPy feltétele
    // bármely kijelölés, videóra szűrés nélkül, ezért mindkettőnél él
    proba.app.set_van_kijeloles(true);
    proba.app.set_van_foto_kijeloles(false);
    for azonosito in ["menuEditCopyEffects", "menuEditPasteEffects"] {
        assert!(
            crate::menusor_felulet::elerheto(&proba.app, azonosito),
            "videó kijelölésnél szürke: {azonosito}"
        );
    }
    proba.app.set_van_foto_kijeloles(true);
    for azonosito in ["menuEditCopyEffects", "menuEditPasteEffects"] {
        assert!(
            crate::menusor_felulet::elerheto(&proba.app, azonosito),
            "vegyes kijelölésnél szürke: {azonosito}"
        );
    }
    proba.kezelo.allapot.borrow_mut().kijeloles_frissit(&[]);
    proba.app.set_van_kijeloles(false);
    proba.app.set_van_foto_kijeloles(false);
    for azonosito in ["menuEditCopyEffects", "menuEditPasteEffects"] {
        assert!(
            !crate::menusor_felulet::elerheto(&proba.app, azonosito),
            "kijelölés törlése után is él: {azonosito}"
        );
    }
    // nézőben a nézett sor dönt, videónál is él mindkét tétel
    proba.kep_kattintas(1, &[])?;
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 1));
    var(&mut proba, "nézőkép", |proba| {
        proba.app.get_nezo_kep().size().width > 0
    })?;
    proba.app.set_nezo_aktualis_video(true);
    for azonosito in ["menuEditCopyEffects", "menuEditPasteEffects"] {
        assert!(
            crate::menusor_felulet::elerheto(&proba.app, azonosito),
            "nézőben videónál szürke: {azonosito}"
        );
    }
    Ok(())
}

#[test]
fn racs_frissul_ini_figyelo_nelkul_es_a_beillesztes_sorrendje() -> Eredmeny {
    let (mut proba, tar, mappa, _orzo) = felulettel("effektus-racs-frissul")?;
    crate::munkasok::indit_belyegkep_szalak(
        1,
        &proba.kezelo.munkak,
        proba.kezelo.eredmeny_kuldo(),
        &tar.gyoker.join("gyorstar"),
    );
    var(&mut proba, "bélyegképek", |p| {
        (0..5).all(|i| belyeg(p, i).is_some())
    })?;
    assert!((3..5).all(|i| belyeg(&proba, i).is_some_and(|kep| !minden_szurke(&kep))));
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    var(&mut proba, "másolás", |_| van_masolat())?;
    // kattintási sorrend: előbb az ötödik, utána a negyedik kép
    proba.kep_kattintas(4, &[])?;
    proba.kep_kattintas(3, &[Key::Control])?;
    proba.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    var(&mut proba, "beillesztés", |_| van_visszavonas())?;
    let tartalom = ini(&mappa);
    let otodik = tartalom.find("[e.jpg]").ok_or("nincs ötödik szakasz")?;
    let negyedik = tartalom.find("[d.jpg]").ok_or("nincs negyedik szakasz")?;
    assert!(
        otodik < negyedik,
        "a beillesztés nem a kattintási sorrendben írt: {tartalom}"
    );
    // a saját írást az ini-figyelő nem külső változás jele, a rács
    // bélyegképei mégis azonnal az új lánccal rajzolódnak
    var(&mut proba, "fekete-fehér bélyegképek", |p| {
        (3..5).all(|i| belyeg(p, i).is_some_and(|kep| minden_szurke(&kep)))
    })?;
    Ok(())
}
