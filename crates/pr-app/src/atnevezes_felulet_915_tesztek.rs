//! A #915 átnevezés utáni kijelölés-, horgony- és dátumminta-próbák.

use super::maradek_702::{keptar, sorszam};
use super::*;
use crate::athelyezes::tesztek::Tar;
use crate::felulet::racs_tesztek::Proba;
use slint::platform::Key;

fn f2_es_elindit(p: &mut Proba, uj_nev: &str) -> Result<(), String> {
    billentyu(p, Key::F2.into());
    lap_var(p, AthelyezesLap::Atnevezes)?;
    for ch in uj_nev.chars() {
        billentyu(p, ch.into());
    }
    p.kattint(524.0, 397.0, &[]);
    Ok(())
}

/// Lezárult-e az átnevezés a kijelölés visszaállításával együtt. A rács frissülése megelőzheti a
/// háttérszál eredményét, ezért a célok üressége egymagában nem elég.
fn kijeloles_rendezve(p: &Proba) -> bool {
    !p.kezelo.atnevezes_fut() && p.kezelo.athelyezes.kijeloles_celok.is_empty()
}

/// A háttér-beérkezést feltartva lefuttatja a felhasználói beavatkozást a rács frissülése előtt.
fn varakozas_alatti_beavatkozas(
    p: &mut Proba,
    regi_ellenorzendo: &Path,
    uj_nev: &str,
    beavatkozas: impl FnOnce(&mut Proba) -> Result<(), String>,
) -> Result<(), String> {
    let (_ki, ures) = std::sync::mpsc::channel();
    let hatter = std::mem::replace(&mut p.kezelo.be, ures);
    let indit = f2_es_elindit(p, uj_nev);
    let kesz = if indit.is_ok() {
        var(p, "az átnevezés vége", |p| {
            !p.kezelo.athelyezes.kijeloles_celok.is_empty()
        })
    } else {
        Ok(())
    };
    let kozbe = if indit.is_ok() && kesz.is_ok() {
        assert!(
            sorszam(p, regi_ellenorzendo).is_some(),
            "a rács már frissült"
        );
        beavatkozas(p)
    } else {
        Ok(())
    };
    p.kezelo.be = hatter;
    indit?;
    kesz?;
    kozbe
}

fn orosz_honapok() -> (Vec<String>, Vec<String>, Vec<String>, Vec<String>) {
    let rovid = [
        "янв", "фев", "мар", "апр", "май", "июн", "июл", "авг", "сен", "окт", "ноя", "дек",
    ]
    .map(str::to_owned)
    .to_vec();
    let hosszu = [
        "январь",
        "февраль",
        "март",
        "апрель",
        "май",
        "июнь",
        "июль",
        "август",
        "сентябрь",
        "октябрь",
        "ноябрь",
        "декабрь",
    ]
    .map(str::to_owned)
    .to_vec();
    let rovid_ragozott = [
        "янв.",
        "февр.",
        "мар.",
        "апр.",
        "мая",
        "июн.",
        "июл.",
        "авг.",
        "сент.",
        "окт.",
        "нояб.",
        "дек.",
    ]
    .map(str::to_owned)
    .to_vec();
    let hosszu_ragozott = [
        "января",
        "февраля",
        "марта",
        "апреля",
        "мая",
        "июня",
        "июля",
        "августа",
        "сентября",
        "октября",
        "ноября",
        "декабря",
    ]
    .map(str::to_owned)
    .to_vec();
    (rovid, hosszu, rovid_ragozott, hosszu_ragozott)
}

#[test]
fn tdd915_ragozott_honapnev_picasapy_szerint() -> Result<(), String> {
    let (honap_rovid, honap_hosszu, honap_rovid_ragozott, honap_hosszu_ragozott) = orosz_honapok();
    let hetnap_rovid = ["вс", "пн", "вт", "ср", "чт", "пт", "сб"]
        .map(str::to_owned)
        .to_vec();
    let beallitas = |datum: &str| {
        datum::windows_beallitas(datum::WindowsMinta {
            datum: datum.to_owned(),
            ido: "H:mm".to_owned(),
            datum_elvalaszto: ".".to_owned(),
            ido_elvalaszto: ".".to_owned(),
            delelott: String::new(),
            delutan: String::new(),
            honap_rovid: honap_rovid.clone(),
            honap_hosszu: honap_hosszu.clone(),
            honap_rovid_ragozott: honap_rovid_ragozott.clone(),
            honap_hosszu_ragozott: honap_hosszu_ragozott.clone(),
            hetnap_rovid: hetnap_rovid.clone(),
            hetnap_hosszu: vec![],
        })
        .ok_or_else(|| "a dátumminta olvashatatlan".to_owned())
    };
    // a d és az MMMM együtt: a PicasaPy ragozott hónapnevet ír
    assert_eq!(
        datum::datum_utotag_beallitassal("2004-08-01T14:30:45", &beallitas("d MMMM yyyy")?),
        "1 августа 2004 14.30.45"
    );
    // d MMM együtt: ragozott rövid hónapnév
    assert_eq!(
        datum::datum_utotag_beallitassal("2004-08-01T14:30:45", &beallitas("d MMM yyyy")?),
        "1 авг. 2004 14.30.45"
    );
    // a nap száma nélkül is ragozott (a futó PicasaPy ru_RU kimenete: „августа 2004”)
    assert_eq!(
        datum::datum_utotag_beallitassal("2004-08-01T14:30:45", &beallitas("MMMM yyyy")?),
        "августа 2004 14.30.45"
    );
    assert_eq!(
        datum::datum_utotag_beallitassal("2004-08-01T14:30:45", &beallitas("ddd, MMMM yyyy")?),
        "вс, августа 2004 14.30.45"
    );
    Ok(())
}

#[test]
fn tdd915_nem_latin_betu_utan_nincs_extra_elvalaszto() -> Result<(), String> {
    assert_eq!(
        datum::windows_minta("H時mm", false, ".", ":").as_deref(),
        Some("H時mmss")
    );
    assert_eq!(
        datum::windows_minta("HH時mm分", false, ".", ":").as_deref(),
        Some("HH時mmss分")
    );
    assert_eq!(
        datum::windows_minta("HH시 mm분", false, ".", ":").as_deref(),
        Some("HH시 mm ss분")
    );
    let beallitas = datum::windows_beallitas(datum::WindowsMinta {
        datum: "yyyy-MM-dd".to_owned(),
        ido: "H時mm".to_owned(),
        datum_elvalaszto: "-".to_owned(),
        ido_elvalaszto: ":".to_owned(),
        delelott: String::new(),
        delutan: String::new(),
        honap_rovid: vec![],
        honap_hosszu: vec![],
        honap_rovid_ragozott: vec![],
        honap_hosszu_ragozott: vec![],
        hetnap_rovid: vec![],
        hetnap_hosszu: vec![],
    })
    .ok_or_else(|| "a nem latin időminta olvashatatlan".to_owned())?;
    assert_eq!(
        datum::datum_utotag_beallitassal("2004-08-01T14:30:45", &beallitas),
        "2004-08-01 14時3045"
    );
    Ok(())
}

#[test]
fn tdd915_windows_napszak_nagybetus() -> Result<(), String> {
    for ido in ["h:mm t", "h:mm tt"] {
        let beallitas = datum::windows_beallitas(datum::WindowsMinta {
            datum: "yyyy-MM-dd".to_owned(),
            ido: ido.to_owned(),
            datum_elvalaszto: "-".to_owned(),
            ido_elvalaszto: ":".to_owned(),
            delelott: "am".to_owned(),
            delutan: "pm".to_owned(),
            honap_rovid: vec![],
            honap_hosszu: vec![],
            honap_rovid_ragozott: vec![],
            honap_hosszu_ragozott: vec![],
            hetnap_rovid: vec![],
            hetnap_hosszu: vec![],
        })
        .ok_or_else(|| format!("az időminta olvashatatlan: {ido}"))?;
        for (idopont, vart) in [
            ("2004-08-01T09:30:45", "2004-08-01 9-30-45 AM"),
            ("2004-08-01T14:30:45", "2004-08-01 2-30-45 PM"),
        ] {
            assert_eq!(
                datum::datum_utotag_beallitassal(idopont, &beallitas),
                vart,
                "{ido}"
            );
        }
    }
    Ok(())
}

#[test]
fn tdd915_bezart_es_ellapozott_nezo_megtartja_a_tobb_elemu_racs_kijeloleset() -> Result<(), String>
{
    let tar = Tar::uj("atnevezes-915-nezo")?;
    let (mut p, forras) = keptar(&tar, &["a.jpg", "b.jpg", "c.jpg"])?;
    // 1a: a rácsban b.jpg volt kijelölve, a nézőben a.jpg -> Esc bezáráskor a.jpg lesz kijelölve,
    // majd a frissülés után az átnevezett zz.jpg marad kijelölve (nem esik ki, a néző nem nyílik újra)
    p.kep_kattintas(sorszam(&p, &forras.join("b.jpg")).ok_or("b.jpg")?, &[])?;
    p.app.invoke_kep_megnyitva(
        i32::try_from(sorszam(&p, &forras.join("a.jpg")).ok_or("a.jpg")?).unwrap_or(0),
    );
    utemek(&mut p, 3);
    let uj = forras.join("zz.jpg");
    varakozas_alatti_beavatkozas(&mut p, &forras.join("a.jpg"), "zz", |p| {
        billentyu(p, Key::Escape.into());
        utemek(p, 1);
        Ok(())
    })?;
    var(&mut p, "az új név a rácsban", |p| {
        sorszam(p, &uj).is_some()
    })?;
    var(&mut p, "a rács kijelölése visszaáll", |p| {
        kijeloles_rendezve(p)
    })?;
    assert!(!p.app.get_nezo_nyitva(), "a bezárt néző újranyílt");
    assert_eq!(
        p.kezelo.allapot.borrow().kijelolt_utak(),
        std::slice::from_ref(&uj)
    );

    // 1b: rácsban [b.jpg, c.jpg] kijelölve, nézőben c.jpg -> jobbra/balra lapozás (b.jpg-re) a frissülés előtt
    p.kep_kattintas(sorszam(&p, &forras.join("b.jpg")).ok_or("b.jpg")?, &[])?;
    p.kep_kattintas(
        sorszam(&p, &forras.join("c.jpg")).ok_or("c.jpg")?,
        &[Key::Control],
    )?;
    p.app.invoke_kep_megnyitva(
        i32::try_from(sorszam(&p, &forras.join("c.jpg")).ok_or("c.jpg")?).unwrap_or(0),
    );
    utemek(&mut p, 3);
    let uj_c = forras.join("aa.jpg");
    varakozas_alatti_beavatkozas(&mut p, &forras.join("c.jpg"), "aa", |p| {
        billentyu(p, Key::LeftArrow.into());
        utemek(p, 1);
        Ok(())
    })?;
    var(&mut p, "aa.jpg a rácsban", |p| sorszam(p, &uj_c).is_some())?;
    var(&mut p, "lapozott visszaállítás vége", |p| {
        kijeloles_rendezve(p)
    })?;
    assert!(p.app.get_nezo_nyitva());
    assert!(
        p.app.get_nezo_cim().ends_with("b.jpg"),
        "a néző elugrott a lapozott képről: {}",
        p.app.get_nezo_cim()
    );
    assert_eq!(
        p.kezelo.allapot.borrow().kijelolt_utak(),
        [uj_c, forras.join("b.jpg")]
    );
    Ok(())
}

#[test]
fn tdd915_varakozas_alatt_megvaltoztatott_kijeloles_megmarad() -> Result<(), String> {
    let tar = Tar::uj("atnevezes-915-valtozott")?;
    let (mut p, forras) = keptar(&tar, &["a.jpg", "b.jpg", "c.jpg"])?;

    // 2a: rácsban a.jpg kijelölve -> átnevezés közben átkattintás c.jpg-re -> c.jpg marad kijelölve
    p.kep_kattintas(sorszam(&p, &forras.join("a.jpg")).ok_or("a.jpg")?, &[])?;
    utemek(&mut p, 2);
    varakozas_alatti_beavatkozas(&mut p, &forras.join("a.jpg"), "zz", |p| {
        let c_id = sorszam(p, &forras.join("c.jpg")).ok_or("c.jpg")?;
        p.kep_kattintas(c_id, &[])?;
        utemek(p, 2);
        Ok(())
    })?;
    var(&mut p, "zz.jpg a rácsban", |p| {
        sorszam(p, &forras.join("zz.jpg")).is_some()
    })?;
    var(&mut p, "a visszaállítás lezárul", |p| {
        kijeloles_rendezve(p)
    })?;
    assert_eq!(
        p.kezelo.allapot.borrow().kijelolt_utak(),
        [forras.join("c.jpg")],
        "a várakozás alatti kattintást felülírta a régi pillanatkép"
    );

    // 2b: b.jpg kijelölve -> átnevezés közben Ctrl+kattintással hozzáveszi c.jpg-t -> mindkettő marad
    p.kep_kattintas(sorszam(&p, &forras.join("b.jpg")).ok_or("b.jpg")?, &[])?;
    utemek(&mut p, 2);
    varakozas_alatti_beavatkozas(&mut p, &forras.join("b.jpg"), "yy", |p| {
        let c_id = sorszam(p, &forras.join("c.jpg")).ok_or("c.jpg")?;
        p.kep_kattintas(c_id, &[Key::Control])?;
        utemek(p, 2);
        Ok(())
    })?;
    var(&mut p, "yy.jpg a rácsban", |p| {
        sorszam(p, &forras.join("yy.jpg")).is_some()
    })?;
    var(&mut p, "a Ctrl+kijelölés visszaáll", |p| {
        kijeloles_rendezve(p)
    })?;
    assert_eq!(
        p.kezelo.allapot.borrow().kijelolt_utak(),
        [forras.join("c.jpg"), forras.join("yy.jpg")]
    );

    // 2c: nézőben c.jpg nyitva -> várakozás alatt bezárja a nézőt és rákattint yy.jpg-re
    p.kep_kattintas(sorszam(&p, &forras.join("c.jpg")).ok_or("c.jpg")?, &[])?;
    p.app.invoke_kep_megnyitva(
        i32::try_from(sorszam(&p, &forras.join("c.jpg")).ok_or("c.jpg")?).unwrap_or(0),
    );
    utemek(&mut p, 3);
    varakozas_alatti_beavatkozas(&mut p, &forras.join("c.jpg"), "xx", |p| {
        billentyu(p, Key::Escape.into());
        let yy_id = sorszam(p, &forras.join("yy.jpg")).ok_or("yy.jpg")?;
        p.kep_kattintas(yy_id, &[])?;
        utemek(p, 2);
        Ok(())
    })?;
    var(&mut p, "xx.jpg a rácsban", |p| {
        sorszam(p, &forras.join("xx.jpg")).is_some()
    })?;
    var(
        &mut p,
        "a néző bezárása utáni kijelölés vége",
        kijeloles_rendezve,
    )?;
    assert!(!p.app.get_nezo_nyitva());
    assert_eq!(
        p.kezelo.allapot.borrow().kijelolt_utak(),
        [forras.join("yy.jpg")]
    );
    Ok(())
}

#[test]
fn tdd915_egymas_regi_nevet_megkapo_kepek_kijelolve_maradnak() -> Result<(), String> {
    let tar = Tar::uj("atnevezes-915-lanc")?;
    let (mut p, forras) = keptar(&tar, &["a.jpg", "x-001.jpg", "y.jpg"])?;
    p.kep_kattintas(
        sorszam(&p, &forras.join("x-001.jpg")).ok_or("x-001.jpg")?,
        &[],
    )?;
    p.kep_kattintas(
        sorszam(&p, &forras.join("y.jpg")).ok_or("y.jpg")?,
        &[Key::Control],
    )?;
    utemek(&mut p, 2);
    // x-001 -> x, majd y -> x-001: a második kép az első régi nevét kapja
    f2_es_elindit(&mut p, "x")?;
    var(&mut p, "x.jpg a rácsban", |p| {
        sorszam(p, &forras.join("x.jpg")).is_some() && sorszam(p, &forras.join("y.jpg")).is_none()
    })?;
    utemek(&mut p, 3);
    assert!(kijeloles_rendezve(&p), "a visszaállítás nem futott le");
    let mut kijelolt = p.kezelo.allapot.borrow().kijelolt_utak();
    kijelolt.sort();
    assert_eq!(kijelolt, [forras.join("x-001.jpg"), forras.join("x.jpg")]);
    Ok(())
}

#[test]
fn tdd915_a_modellcsere_utani_kattintas_elveti_a_pillanatkepet() -> Result<(), String> {
    let tar = Tar::uj("atnevezes-915-elvetes")?;
    let (mut p, forras) = keptar(&tar, &["a.jpg", "b.jpg", "c.jpg"])?;
    p.kep_kattintas(sorszam(&p, &forras.join("a.jpg")).ok_or("a.jpg")?, &[])?;
    utemek(&mut p, 2);
    varakozas_alatti_beavatkozas(&mut p, &forras.join("a.jpg"), "zz", |p| {
        // részleges frissülés: a régi név már eltűnt, az új még nem érkezett meg
        p.kezelo.atnevezes_modellcsere_elott(&[]);
        assert!(p.kezelo.van_atnevezes_pillanatkep());
        p.kep_kattintas(sorszam(p, &forras.join("c.jpg")).ok_or("c.jpg")?, &[])?;
        utemek(p, 2);
        assert!(
            !p.kezelo.van_atnevezes_pillanatkep(),
            "a kattintás nem vetette el a pillanatképet"
        );
        Ok(())
    })?;
    var(&mut p, "zz.jpg a rácsban", |p| {
        sorszam(p, &forras.join("zz.jpg")).is_some()
    })?;
    utemek(&mut p, 3);
    assert_eq!(
        p.kezelo.allapot.borrow().kijelolt_utak(),
        [forras.join("c.jpg")]
    );
    Ok(())
}

#[test]
fn tdd915_kozben_eltunt_kijelolt_kep_nem_akasztja_meg_a_visszaallitast() -> Result<(), String> {
    let tar = Tar::uj("atnevezes-915-eltunt")?;
    let (mut p, forras) = keptar(&tar, &["a.jpg", "b.jpg", "c.jpg"])?;
    p.kep_kattintas(sorszam(&p, &forras.join("a.jpg")).ok_or("a.jpg")?, &[])?;
    p.kep_kattintas(
        sorszam(&p, &forras.join("c.jpg")).ok_or("c.jpg")?,
        &[Key::Control],
    )?;
    p.app.invoke_kep_megnyitva(
        i32::try_from(sorszam(&p, &forras.join("a.jpg")).ok_or("a.jpg")?).unwrap_or(0),
    );
    utemek(&mut p, 3);
    let uj = forras.join("zz.jpg");
    varakozas_alatti_beavatkozas(&mut p, &forras.join("a.jpg"), "zz", |_| {
        std::fs::remove_file(forras.join("c.jpg")).map_err(|h| h.to_string())?;
        Ok(())
    })?;
    var(&mut p, "zz.jpg a rácsban", |p| sorszam(p, &uj).is_some())?;
    // a mappafigyelő a törlést az átnevezés után is jelentheti
    let torolt = forras.join("c.jpg");
    var(&mut p, "c.jpg eltűnt", |p| sorszam(p, &torolt).is_none())?;
    var(
        &mut p,
        "a visszaállítás az eltűnt kép ellenére lefut",
        kijeloles_rendezve,
    )?;
    assert_eq!(
        p.kezelo.allapot.borrow().kijelolt_utak(),
        std::slice::from_ref(&uj)
    );
    assert!(p.app.get_nezo_nyitva());
    assert!(p.app.get_nezo_cim().ends_with("zz.jpg"));
    Ok(())
}

#[test]
fn tdd915_horgony_es_kurzor_az_atnevezett_horgonykepen_marad() -> Result<(), String> {
    let tar = Tar::uj("atnevezes-915-horgony")?;
    let (mut p, forras) = keptar(&tar, &["a.jpg", "b.jpg", "c.jpg", "d.jpg"])?;

    // 4a: Shift-kijelölés a.jpg (horgony) -> b.jpg (kurzor); az új név miatt a rács végére kerülnek
    p.kep_kattintas(sorszam(&p, &forras.join("a.jpg")).ok_or("a.jpg")?, &[])?;
    p.kep_kattintas(
        sorszam(&p, &forras.join("b.jpg")).ok_or("b.jpg")?,
        &[Key::Shift],
    )?;
    utemek(&mut p, 2);
    f2_es_elindit(&mut p, "zz")?;
    var(&mut p, "zz.jpg és zz-001.jpg a rácsban", |p| {
        sorszam(p, &forras.join("zz.jpg")).is_some()
            && sorszam(p, &forras.join("zz-001.jpg")).is_some()
    })?;
    var(&mut p, "a kijelölés visszaáll", |p| {
        kijeloles_rendezve(p)
    })?;
    let zz_id = sorszam(&p, &forras.join("zz.jpg")).ok_or("zz.jpg")?;
    let zz1_id = sorszam(&p, &forras.join("zz-001.jpg")).ok_or("zz-001.jpg")?;
    assert_eq!(p.kezelo.kijeloles.kijelolt(), [zz1_id, zz_id]);
    assert_eq!(
        p.kezelo.kijeloles.horgony(),
        Some(zz_id),
        "a horgony nem maradt az átnevezett horgonyképen"
    );
    assert_eq!(
        p.kezelo.kijeloles.kurzor(),
        Some(zz1_id),
        "a kurzor nem maradt a második átnevezett képen"
    );
    // Shift+kattintás d.jpg-re a zz.jpg horgonyról bővít
    let d_id = sorszam(&p, &forras.join("d.jpg")).ok_or("d.jpg")?;
    p.kep_kattintas(d_id, &[Key::Shift])?;
    utemek(&mut p, 2);
    assert_eq!(p.kezelo.kijeloles.kijelolt(), [d_id, zz1_id, zz_id]);

    // 4b: nézőbeli átnevezésnél a horgony a rácsban levő átnevezett horgonykép új nevére vált
    p.kep_kattintas(sorszam(&p, &forras.join("zz.jpg")).ok_or("zz.jpg")?, &[])?;
    p.kep_kattintas(
        sorszam(&p, &forras.join("d.jpg")).ok_or("d.jpg")?,
        &[Key::Shift],
    )?;
    // horgony = zz.jpg, kurzor = d.jpg
    p.app.invoke_kep_megnyitva(
        i32::try_from(sorszam(&p, &forras.join("zz.jpg")).ok_or("zz.jpg")?).unwrap_or(0),
    );
    utemek(&mut p, 3);
    f2_es_elindit(&mut p, "aa")?;
    var(&mut p, "aa.jpg a rácsban", |p| {
        sorszam(p, &forras.join("aa.jpg")).is_some()
    })?;
    var(&mut p, "nézőbeli horgony visszaáll", |p| {
        kijeloles_rendezve(p)
    })?;
    let aa_id = sorszam(&p, &forras.join("aa.jpg")).ok_or("aa.jpg")?;
    let d_id = sorszam(&p, &forras.join("d.jpg")).ok_or("d.jpg")?;
    assert_eq!(p.kezelo.kijeloles.horgony(), Some(aa_id));
    assert_eq!(p.kezelo.kijeloles.kurzor(), Some(d_id));
    Ok(())
}
