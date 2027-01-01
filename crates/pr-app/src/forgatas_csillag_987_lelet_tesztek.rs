//! A #987 független leletének próbái: hozzáadó csillagozás, videón a nézőmenü, vetítés, csillagra
//! szűrt nézet, csoport szerinti kijelölés és a rácsban látszó változás.
use super::*;
use crate::felulet::csoportos_szerkesztes_felulet::jelek::{
    csillagoz_olvasoval, Csillagozas, IniOlvaso,
};
use crate::felulet_generalt::KeresoAllapot;
use crate::{DiavetitesAllapot, FigyelmeztetoAllapot, KepalairasAllapot, SzovegAllapot};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

const KOZEP: (f32, f32) = (500.0, 340.0);

#[test]
fn a_hozzaado_csillagozas_sosem_vesz_le_csillagot() -> Eredmeny {
    const CSILLAGOS: &str = "[a.jpg]\r\nstar=yes\r\n";
    let tar = Tar::uj("987-hozzaad")?;
    let mappa = tar.mappa("mappa")?;
    let ini_ut = mappa.join(".picasa.ini");
    // az előszűrés olvasása hibázik
    let hibas = |_: &Path| -> std::io::Result<pr_ini::IniDocument> {
        Err(std::io::Error::other("átmeneti hiba"))
    };
    // az előszűrés még nem látja a csillagot, mire az írás jön, egy másik program felrakta
    let kozben = |ut: &Path| {
        let elotte = pr_ini::iras::betolt_vagy_ures(ut);
        fs::write(ut, CSILLAGOS).and(elotte)
    };
    let esetek: [(&str, &str, IniOlvaso<'_>); 2] =
        [("hiba", CSILLAGOS, &hibas), ("közben", "", &kozben)];
    for (eset, kezdet, olvaso) in esetek {
        fs::write(&ini_ut, kezdet).map_err(|hiba| hiba.to_string())?;
        csillagoz_olvasoval(
            &[mappa.join("a.jpg")],
            Csillagozas::Hozzaad,
            (&AtomicBool::new(false), &|_, _, _, _| {}),
            olvaso,
        );
        let kapott = fs::read_to_string(&ini_ut).map_err(|hiba| hiba.to_string())?;
        assert_eq!(kapott, CSILLAGOS, "{eset}");
    }
    Ok(())
}

#[test]
fn a_nezomenu_forgatasa_videon_nema_a_billentyue_uzen() -> Eredmeny {
    let mut k = kornyezet("987-video-nezo", &["video_tukrozes"])?;
    k.nezoben_kep("video_tukrozes", "v.mp4")?;
    assert!(k.proba.app.get_nezo_aktualis_video());
    for azonosito in ["viewerMenuRotateRight", "viewerMenuRotateLeft"] {
        helyi_valaszt(&mut k.proba, KOZEP, azonosito)?;
        utemek(&mut k.proba, 5);
        assert_eq!(uzenet(&k.proba), "", "{azonosito}");
    }
    for azonosito in ["menuBatchRotateRight", "menuBatchRotateLeft"] {
        k.proba.menupont_kattintas("menuPicture", azonosito)?;
        utemek(&mut k.proba, 5);
        assert_eq!(uzenet(&k.proba), "", "{azonosito}");
    }
    k.varj_mintara("video_tukrozes")?;
    nyom(&mut k.proba, "ctrl+r");
    let elvart = minta_uzenet("video_es_kep", "ctrl+r")?;
    uzenetre_var(&mut k.proba, &elvart)
}

#[test]
fn vetites_alatt_a_tukrozo_billentyuk_elnek_a_forgato_hallgat() -> Eredmeny {
    let mut k = kornyezet("987-vetites", &["tukrozes_vizszintes"])?;
    let mappa = k.mappa("tukrozes_vizszintes");
    k.proba.kep_kattintas(0, &[])?;
    kijelol(&mut k.proba, &mappa, AB)?;
    k.proba.app.global::<DiavetitesAllapot>().invoke_indits();
    utemek(&mut k.proba, 3);
    assert!(k.proba.app.global::<DiavetitesAllapot>().get_nyitva());
    nyom(&mut k.proba, "ctrl+shift+h");
    k.varj_mintara("tukrozes_vizszintes")?;
    // a forgató billentyű nem fut: az utána jövő tükrözés mutatja, hogy közben nem íródott más
    nyom(&mut k.proba, "ctrl+r");
    nyom(&mut k.proba, "ctrl+shift+v");
    let elvart = "[a.jpg]\r\nflipped=flipped(3)\r\n[b.jpg]\r\nflipped=flipped(3)\r\n";
    varj_inire(&mut k.proba, &mappa, Some(elvart))?;

    // kijelölés nélkül a tükrözés üzen, a forgatás hallgat
    kijelol(&mut k.proba, &mappa, &[])?;
    nyom(&mut k.proba, "ctrl+r");
    assert_eq!(uzenet(&k.proba), "");
    nyom(&mut k.proba, "ctrl+shift+h");
    let elvart = minta_uzenet("nincs_kijeloles", "ctrl+shift+h")?;
    assert_eq!(uzenet(&k.proba), elvart);
    Ok(())
}

/// A rácsban látszó (szűréssel nem rejtett) képek.
fn latszok(proba: &Proba) -> Vec<PathBuf> {
    let allapot = proba.kezelo.allapot.borrow();
    allapot
        .fotok
        .iter()
        .enumerate()
        .filter(|(id, _)| allapot.foto_helye(*id).is_some())
        .map(|(_, foto)| foto.ut.clone())
        .collect()
}

#[test]
fn a_csillag_levetele_utan_a_csillagra_szurt_nezet_azonnal_elejti_a_kepet() -> Eredmeny {
    const KETTO: &str = "[a.jpg]\r\nstar=yes\r\n[b.jpg]\r\nstar=yes\r\n";
    let mut k = kornyezet_felkeszitve("987-szurt", &["csillag_menu"], |lib| {
        let mappa = lib.join("csillag_menu");
        fs::copy(mappa.join("a.jpg"), mappa.join("c.jpg")).map_err(|hiba| hiba.to_string())?;
        ir(&mappa.join(".picasa.ini"), KETTO.as_bytes())
    })?;
    let mappa = k.mappa("csillag_menu");
    let [a, b, c] = ["a.jpg", "b.jpg", "c.jpg"].map(|nev| mappa.join(nev));
    var(&mut k.proba, "a figyelő elindul", |p| {
        p.kezelo.figyelot_indito_mappak.is_none()
    })?;
    // a figyelő nem léphet: a nézet csak az írás utáni frissítéstől változhat
    let jelzo = Arc::clone(&k.proba.kezelo.figyelo_olvasas);
    let _zar = jelzo.athelyezes_zar();
    var(&mut k.proba, "a csillagok beolvasása", |p| {
        let allapot = p.kezelo.allapot.borrow();
        allapot.csillag_e(&a) && allapot.csillag_e(&b)
    })?;

    // a próbakörnyezet nem indít keresőt és nem épít indexet: mint induláskor, itt kell
    let gyorstar = k.gyorstar.clone();
    k.proba.kezelo.inditsd_a_keresot(&k.proba.app, &gyorstar);
    let mappak = pr_scan::fa_beolvas_kizarasokkal(&k.lib, &[]);
    k.proba.kezelo.kereses.borrow_mut().mappak_valtoztak(mappak);

    // csillagkeresés
    k.proba.app.global::<KeresoAllapot>().invoke_gomb_nyomva(0);
    var(&mut k.proba, "a csillagos találatok", |p| {
        latszok(p) == [a.clone(), b.clone()]
    })?;
    kijelol(&mut k.proba, &mappa, &["b.jpg"])?;
    nyom(&mut k.proba, "f4");
    var(&mut k.proba, "a csillagkeresésből kiesik", |p| {
        latszok(p) == [a.clone()]
    })?;
    k.proba.app.global::<KeresoAllapot>().invoke_gomb_nyomva(0);
    var(&mut k.proba, "a teljes rács", |p| {
        latszok(p) == [a.clone(), b.clone(), c.clone()]
    })?;

    // a Csillagozott képek album
    k.proba.app.invoke_album_valasztva("]star".into());
    var(&mut k.proba, "az album a maradék képpel", |p| {
        latszok(p) == [a.clone()]
    })?;
    kijelol(&mut k.proba, &mappa, A)?;
    nyom(&mut k.proba, "f4");
    var(&mut k.proba, "az albumból kiesik", |p| {
        latszok(p).is_empty()
    })?;
    let elvart = "[a.jpg]\r\n[b.jpg]\r\n";
    varj_inire(&mut k.proba, &mappa, Some(elvart))
}

#[test]
fn a_csillagozottak_kijelolese_csak_a_sajat_csoportban_jelol() -> Eredmeny {
    let esetek = ["csillag_menu", "csillag_menu_mar_csillagos"];
    let mut k = kornyezet("987-ket-mappa", &esetek)?;
    let mappak = esetek.map(|eset| k.mappa(eset));
    var(&mut k.proba, "a csillagok beolvasása", |p| {
        let allapot = p.kezelo.allapot.borrow();
        mappak.iter().all(|m| allapot.csillag_e(&m.join("b.jpg")))
    })?;
    for mappa in &mappak {
        kijelol(&mut k.proba, mappa, A)?;
        let elvart = idk(&k.proba, mappa, &["b.jpg"])?;
        k.proba.menupont_kattintas("menuEdit", "select-starred")?;
        var(&mut k.proba, "a csoport csillagosai", |p| {
            p.kijelolt() == elvart
        })?;
        // a kijelölés nem szűri a nézetet
        assert!(!k.proba.kezelo.allapot.borrow().racs_szurt());
    }
    Ok(())
}

/// A bélyegkép két felének színe: eredeti állásban (piros, kék), illetve tükrözve.
fn allas(proba: &Proba, id: usize) -> Option<(bool, bool)> {
    let kep = proba.kezelo.allapot.borrow_mut().cella(id).kep.to_rgb8()?;
    let (szeles, magas) = (kep.width() as usize, kep.height() as usize);
    let pixel = |x: usize| kep.as_slice()[magas / 2 * szeles + x];
    let piros = |p: slint::Rgb8Pixel| p.r > 180 && p.b < 80;
    let kek = |p: slint::Rgb8Pixel| p.b > 180 && p.r < 80;
    let (bal, jobb) = (pixel(szeles / 4), pixel(3 * szeles / 4));
    Some((piros(bal) && kek(jobb), kek(bal) && piros(jobb)))
}

#[test]
fn a_tukrozott_belyegkep_es_a_levett_csillag_rogton_latszik() -> Eredmeny {
    let mut k = kornyezet_felkeszitve("987-belyeg", &["tukrozes_vizszintes"], |lib| {
        let kep = RgbImage::from_fn(320, 240, |x, _| {
            image::Rgb(if x < 160 {
                [230, 20, 20]
            } else {
                [20, 20, 230]
            })
        });
        kep.save(lib.join("tukrozes_vizszintes").join("a.jpg"))
            .map_err(|hiba| hiba.to_string())
    })?;
    belyegkepekkel(&k.proba, &k.gyorstar);
    let mappa = k.mappa("tukrozes_vizszintes");
    let id = idk(&k.proba, &mappa, A)?[0];
    var(&mut k.proba, "az eredeti bélyegkép", |p| {
        allas(p, id) == Some((true, false))
    })?;
    kijelol(&mut k.proba, &mappa, A)?;
    nyom(&mut k.proba, "ctrl+shift+h");
    var(&mut k.proba, "a tükrözött bélyegkép", |p| {
        allas(p, id) == Some((false, true))
    })?;

    // a csillag levétele a cellán és a fejléc gombján is látszik
    let tiltott = fejlec_csillaggombja(&k.proba)?;
    nyom(&mut k.proba, "f4");
    var(&mut k.proba, "a csillag a cellán", |p| cella(p, id).2)?;
    nyom(&mut k.proba, "f4");
    var(&mut k.proba, "a levett csillag a cellán", |p| {
        !cella(p, id).2
    })?;
    assert_eq!(fejlec_csillaggombja(&k.proba)?, tiltott);

    // a tükrözés az új indítás bélyegképén is látszik; az új ablak külön szálat kér
    let (lib, gyorstar, kep) = (k.lib.clone(), k.gyorstar.clone(), mappa.join("a.jpg"));
    std::thread::spawn(move || -> Eredmeny {
        let (mut proba, _orzo) = indit_proba(&gyorstar, &lib)?;
        belyegkepekkel(&proba, &gyorstar);
        let id = proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .position(|foto| foto.ut == kep)
            .ok_or("az új indítás nem látja a képet")?;
        var(
            &mut proba,
            "tükrözött bélyegkép újraindítás után",
            |p| allas(p, id) == Some((false, true)),
        )
    })
    .join()
    .map_err(|_| "az újraindítás próbája elszállt".to_string())?
}

fn minta_hibasav(eset: &str, lepes: &str) -> Result<String, String> {
    let fajl = picasapy_referencia_fajl("picasapy-forgatas-csillag/uzenetek.txt")?;
    let szoveg = fs::read_to_string(fajl).map_err(|hiba| hiba.to_string())?;
    let elotag = format!("hibasav_szoveg|{eset}|{lepes}|");
    szoveg
        .lines()
        .find_map(|sor| sor.strip_prefix(&elotag))
        .map(str::to_owned)
        .ok_or_else(|| format!("nincs ilyen hibasáv-minta: {elotag}"))
}

fn hibasav_normalizalasa(szoveg: &str, mappa: &Path) -> String {
    let mappa = mappa.to_string_lossy().replace('\\', "/");
    szoveg.replace('\\', "/").replace(&mappa, "<MAPPA>")
}

/// Lefuttatja a lépést, megvárja az írás végét, és visszaadja a hibasáv szövegét.
fn hibasav_utana(
    k: &mut Kornyezet,
    lepes: impl FnOnce(&mut Kornyezet) -> Eredmeny,
) -> Result<String, String> {
    use crate::felulet::csoportos_szerkesztes_felulet::teszt_kesz_sorszam;
    k.proba.app.global::<HibasavAllapot>().set_szoveg("".into());
    let kesz_elotte = teszt_kesz_sorszam();
    lepes(k)?;
    var(&mut k.proba, "az írási hiba feldolgozása", |_| {
        teszt_kesz_sorszam() > kesz_elotte
    })?;
    let hibasav = k.proba.app.global::<HibasavAllapot>();
    Ok(hibasav.get_szoveg().to_string())
}

/// A hibasávról a PicasaPy hívott útja dönt: az egyképes jelez, a kötegelt néma.
#[test]
fn a_hibasavrol_az_egykepes_vagy_kotegelt_ut_dont() -> Eredmeny {
    let mut k = kornyezet("987-hiba-ut", &["video_es_kep"])?;
    let mappa = k.mappa("video_es_kep");
    let ini = mappa.join(".picasa.ini");
    if ini.exists() {
        fs::remove_file(&ini).map_err(|hiba| hiba.to_string())?;
    }
    fs::create_dir(&ini).map_err(|hiba| hiba.to_string())?;

    // egyetlen videó F4-e egyképes, a videó és a kép együtt kötegelt
    for (kepek, jelez) in [(&["v.mp4"][..], true), (&["a.jpg", "v.mp4"], false)] {
        kijelol(&mut k.proba, &mappa, kepek)?;
        let szoveg = hibasav_utana(&mut k, |k| {
            nyom(&mut k.proba, "f4");
            Ok(())
        })?;
        assert_eq!(!szoveg.is_empty(), jelez, "f4 {kepek:?}: {szoveg:?}");
    }

    // a nézőben a menük forgatása egyképes, a billentyűé és a hozzáadó csillagozás kötegelt
    k.nezoben_kep("video_es_kep", "a.jpg")?;
    // az olvashatatlan ini miatt a megnyitás a mentési hiba ablakát hozza (#931)
    var(&mut k.proba, "a mentési hiba ablaka", |proba| {
        proba.app.global::<FigyelmeztetoAllapot>().get_ablak() == 2
    })?;
    k.proba.billentyu(Key::Escape);
    utemek(&mut k.proba, 1);
    let ablak = k.proba.app.global::<FigyelmeztetoAllapot>().get_ablak();
    assert_eq!(ablak, 0, "az Escape bezárja az ablakot");
    for (azonosito, jelez) in [
        ("viewerMenuRotateRight", true),
        ("viewerMenuRotateLeft", true),
        ("viewerMenuAddToStarredPhotos", false),
    ] {
        let szoveg = hibasav_utana(&mut k, |k| helyi_valaszt(&mut k.proba, KOZEP, azonosito))?;
        assert_eq!(!szoveg.is_empty(), jelez, "{azonosito}: {szoveg:?}");
    }
    let szoveg = hibasav_utana(&mut k, |k| {
        k.proba
            .menupont_kattintas("menuPicture", "menuBatchRotateRight")
    })?;
    assert!(!szoveg.is_empty(), "a Kép menü forgatása a nézőben");
    let szoveg = hibasav_utana(&mut k, |k| {
        nyom(&mut k.proba, "ctrl+r");
        Ok(())
    })?;
    assert_eq!(szoveg, "", "ctrl+r a nézőben");
    Ok(())
}

/// A rács billentyűi írási hibánál: csak egy kép F4-es csillagozása mutat hibasávot.
#[test]
fn irasi_hibanal_a_hibasav_a_picasapy_szerint_latszik() -> Eredmeny {
    let mut k = kornyezet("987-hiba", &["forgatas_jobbra"])?;
    let mappa = k.mappa("forgatas_jobbra");
    // az ini helyén mappa áll: az írás rendszergazdaként sem sikerülhet
    fs::create_dir(mappa.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    for (lepes, kepek, hibasav_latszik) in [
        ("ctrl+r", A, false),
        ("ctrl+shift+h", A, false),
        ("f4", AB, false),
        ("f4", A, true),
    ] {
        k.proba.app.global::<HibasavAllapot>().set_szoveg("".into());
        kijelol(&mut k.proba, &mappa, kepek)?;
        let kesz_elotte = crate::felulet::csoportos_szerkesztes_felulet::teszt_kesz_sorszam();
        nyom(&mut k.proba, lepes);
        var(&mut k.proba, "az írási hiba feldolgozása", |_| {
            crate::felulet::csoportos_szerkesztes_felulet::teszt_kesz_sorszam() > kesz_elotte
        })?;
        let szoveg = k
            .proba
            .app
            .global::<HibasavAllapot>()
            .get_szoveg()
            .to_string();
        assert_eq!(
            !szoveg.is_empty(),
            hibasav_latszik,
            "{lepes}, {} kijelölt kép: {szoveg:?}",
            kepek.len()
        );
        if hibasav_latszik {
            let minta = minta_hibasav("1_kep_ini_mappa", "f4")?;
            let kapott = hibasav_normalizalasa(&szoveg, &mappa);
            if cfg!(windows) {
                // Windowson a rendszer szövege más, a hibás fájl útja ugyanaz
                assert!(kapott.ends_with(": '<MAPPA>/.picasa.ini'"), "{kapott}");
            } else {
                assert_eq!(kapott, minta);
            }
        }
    }
    Ok(())
}

/// Nyitott szerkesztőeszköz mellett is hat a forgatás, a tükrözés és a csillag billentyűje, és az
/// eszköz nyitva marad (`referencia/picasapy-forgatas-csillag/eszkoz.txt`). Egy szálon a felület
/// csak egyszer indulhat, ezért minden eszköz saját szálat kap.
#[test]
fn nyitott_eszkoz_mellett_is_hat_a_forgatas_a_tukrozes_es_a_csillag() -> Eredmeny {
    let fajl = picasapy_referencia_fajl("picasapy-forgatas-csillag/eszkoz.txt")?;
    let minta = fs::read_to_string(fajl).map_err(|hiba| hiba.to_string())?;
    for (eszkoz, esemeny) in [
        ("crop", None),
        ("tilt", Some("tilt-enter")),
        ("redeye", Some("redeye-enter")),
        ("retouch", Some("retouch")),
        ("text", Some("text")),
    ] {
        let elotag = format!("eszkoz|{eszkoz}|");
        let sorok: Vec<String> = minta
            .lines()
            .filter_map(|sor| sor.strip_prefix(&elotag).map(str::to_owned))
            .collect();
        assert_eq!(sorok.len(), 5, "{eszkoz}: hiányos a referencia");
        std::thread::spawn(move || eszkoz_mellett(eszkoz, esemeny, &sorok))
            .join()
            .map_err(|_| format!("{eszkoz}: a próba elszállt"))??;
    }
    Ok(())
}

fn eszkoz_mellett(eszkoz: &str, esemeny: Option<&str>, sorok: &[String]) -> Eredmeny {
    let mut k = kornyezet(&format!("987-eszkoz-{eszkoz}"), &["forgatas_jobbra"])?;
    let mappa = k.mappa("forgatas_jobbra");
    k.nezoben_kep("forgatas_jobbra", "a.jpg")?;
    var(&mut k.proba, "a nézett kép betöltése", |p| {
        p.app.get_nezo_kep().size().width > 0
    })?;
    match esemeny {
        // a Vágás gombja valódi kattintással: a billentyűzet a gombnyomás után is a nézőé
        None => k.proba.kattint(59.0, 152.0, &[]),
        Some(esemeny) => k.proba.app.invoke_szerkeszto_esemeny(esemeny.into(), 0.0),
    }
    utemek(&mut k.proba, 3);
    let aktiv = |k: &Kornyezet| k.proba.app.get_szerkeszto_allapot().aktiv_eszkoz;
    assert_eq!(aktiv(&k), eszkoz);
    for sor in sorok {
        let mut mezok = sor.splitn(3, '|');
        let (Some(billentyu), Some(_), Some(vart)) = (mezok.next(), mezok.next(), mezok.next())
        else {
            return Err(format!("hibás referenciasor: {sor}"));
        };
        let vart = vart.replace("\\r", "\r").replace("\\n", "\n");
        nyom(&mut k.proba, billentyu);
        varj_inire(&mut k.proba, &mappa, Some(&vart))?;
        assert_eq!(aktiv(&k), eszkoz, "{billentyu}");
    }
    Ok(())
}

/// Szövegmezőben gépelés közben a forgatás, a tükrözés és a csillag billentyűje hallgat, mint a
/// PicasaPy-ban (`_szovegmezoneVanFokusz`): a képaláírás és a felirat mezője is ilyen.
#[test]
fn szovegmezoben_a_forgato_es_tukrozo_billentyuk_hallgatnak() -> Eredmeny {
    for mezo in ["kepalairas", "felirat"] {
        std::thread::spawn(move || szovegmezoben(mezo))
            .join()
            .map_err(|_| format!("{mezo}: a próba elszállt"))??;
    }
    Ok(())
}

fn szovegmezoben(mezo: &str) -> Eredmeny {
    let mut k = kornyezet(&format!("987-mezo-{mezo}"), &["forgatas_jobbra"])?;
    let mappa = k.mappa("forgatas_jobbra");
    k.nezoben_kep("forgatas_jobbra", "a.jpg")?;
    var(&mut k.proba, "a nézett kép betöltése", |p| {
        p.app.get_nezo_kep().size().width > 0
    })?;
    if mezo == "kepalairas" {
        k.proba.kattint(500.0, 564.0, &[]);
    } else {
        k.proba.app.invoke_szerkeszto_esemeny("text".into(), 0.0);
        utemek(&mut k.proba, 3);
        k.proba.kattint(560.0, 300.0, &[]);
    }
    utemek(&mut k.proba, 3);
    nyom(&mut k.proba, "x");
    let tartalom = if mezo == "kepalairas" {
        k.proba.app.global::<KepalairasAllapot>().get_szoveg()
    } else {
        k.proba.app.global::<SzovegAllapot>().get_tartalom()
    };
    assert!(
        tartalom.contains('x'),
        "{mezo}: a mező nem kapta meg a gépelést"
    );
    for lepes in [
        "ctrl+r",
        "ctrl+shift+r",
        "ctrl+shift+h",
        "ctrl+shift+v",
        "f4",
    ] {
        nyom(&mut k.proba, lepes);
    }
    // az írás háttérszálon fut, az ütem magában nem vár rá
    let veg = std::time::Instant::now() + std::time::Duration::from_millis(800);
    while std::time::Instant::now() < veg {
        std::thread::sleep(std::time::Duration::from_millis(20));
        utemek(&mut k.proba, 1);
    }
    assert_eq!(ini(&mappa), None, "{mezo}");
    Ok(())
}

/// Egy billentyűparancs két mappa kijelölt képeire is hat (mappánként egy írás).
#[test]
fn egy_parancs_ket_mappa_kepeire_ir() -> Eredmeny {
    let mut k = kornyezet("987-ket-mappa", &["forgatas_jobbra", "forgatas_balra"])?;
    let mappak = [k.mappa("forgatas_jobbra"), k.mappa("forgatas_balra")];
    for (sorszam, mappa) in mappak.iter().enumerate() {
        let id = idk(&k.proba, mappa, A)?[0];
        k.proba
            .kezelo
            .kijeloles
            .kattintas(id, sorszam > 0, false, None);
    }
    k.proba.kezelo.kijeloles_frissites(&k.proba.app);
    utemek(&mut k.proba, 2);
    nyom(&mut k.proba, "ctrl+r");
    for mappa in &mappak {
        varj_inire(
            &mut k.proba,
            mappa,
            Some("[a.jpg]\r\nrotate=rotate(1)\r\nbackuphash=X\r\n"),
        )?;
    }
    Ok(())
}

/// Sérült képfájlra is ugyanazt írja, mint a PicasaPy (`serult.txt`), hibasáv és üzenet nélkül.
#[test]
fn a_serult_kep_is_forgathato_tukrozheto_es_csillagozhato() -> Eredmeny {
    let fajl = picasapy_referencia_fajl("picasapy-forgatas-csillag/serult.txt")?;
    let minta = fs::read_to_string(fajl).map_err(|hiba| hiba.to_string())?;
    let vart = minta
        .lines()
        .find_map(|sor| sor.strip_prefix("ini|serult_nezo|"))
        .ok_or("nincs sérült képes sor a referenciában")?
        .replace("\\r", "\r")
        .replace("\\n", "\n");
    let mut k = kornyezet_felkeszitve("987-serult", &["forgatas_jobbra"], |lib| {
        ir(&lib.join("forgatas_jobbra").join("s.jpg"), b"ez nem kep")
    })?;
    let mappa = k.mappa("forgatas_jobbra");
    kijelol(&mut k.proba, &mappa, &["s.jpg"])?;
    for lepes in ["ctrl+r", "ctrl+shift+h", "f4"] {
        nyom(&mut k.proba, lepes);
    }
    varj_inire(&mut k.proba, &mappa, Some(&vart))?;
    assert_eq!(uzenet(&k.proba), "");
    assert_eq!(
        k.proba.app.global::<HibasavAllapot>().get_szoveg().as_str(),
        ""
    );
    Ok(())
}

/// A gyorsnézőben a billentyűk a valódi egérrel kattintott forgatógombokkal felváltva is a
/// lemez állapotára építenek, és a látható Csillag gomb azonnal átszíneződik (három magasságon).
#[test]
fn a_gyorsnezoben_a_billentyuk_es_a_gombok_egyutt_is_jok() -> Eredmeny {
    for magassag in [675_u32, 680, 685] {
        std::thread::spawn(move || gyorsnezo_egergombbal(magassag))
            .join()
            .map_err(|_| format!("a gyorsnéző próba elszállt ({magassag}px)"))??;
    }
    Ok(())
}

fn gyorsnezo_egergombbal(magassag: u32) -> Eredmeny {
    let mut k = kornyezet(&format!("987-gyorsnezo-{magassag}"), &["forgatas_jobbra"])?;
    k.proba
        .ablak
        .set_size(slint::PhysicalSize::new(1000, magassag));
    utemek(&mut k.proba, 2);
    let _gyorsnezo = crate::gyorsnezo_932::bekot(
        &k.proba.app,
        &k.proba.kezelo.allapot,
        &k.proba.kezelo.modell,
    );
    let mappa = k.mappa("forgatas_jobbra");
    k.proba.app.global::<GyorsNezoAllapot>().set_aktiv(true);
    k.nezoben_kep("forgatas_jobbra", "a.jpg")?;
    let meret = k.proba.ablak.size();
    let bal = (meret.width as f32 - 1024.0) / 2.0;
    let alap = meret.height as f32 - 800.0;
    let forgatas_utan = |k: &mut Kornyezet, negyedes: i32| {
        let vart = format!("[a.jpg]\r\nrotate=rotate({negyedes})\r\nbackuphash=X\r\n");
        varj_inire(&mut k.proba, &mappa, Some(&vart))?;
        var(&mut k.proba, "a nagy kép forgatása", |p| {
            p.app.get_nezo_forgatas() == negyedes
        })
    };
    nyom(&mut k.proba, "ctrl+r");
    forgatas_utan(&mut k, 1)?;
    k.proba.kattint(bal + 668.0 + 14.0, alap + 744.0 + 9.5, &[]);
    forgatas_utan(&mut k, 2)?;
    nyom(&mut k.proba, "ctrl+r");
    forgatas_utan(&mut k, 3)?;
    k.proba.kattint(bal + 639.0 + 14.0, alap + 744.0 + 9.5, &[]);
    forgatas_utan(&mut k, 2)?;

    let gomb = |k: &Kornyezet| -> Result<RgbImage, String> {
        let x = (bal + 702.0).round() as u32;
        let y = (alap + 744.0).round() as u32;
        Ok(crop_imm(&ablakkep(&k.proba)?, x, y, 28, 19).to_image())
    };
    let ures = gomb(&k)?;
    k.proba.kattint(bal + 702.0 + 14.0, alap + 744.0 + 9.5, &[]);
    var(&mut k.proba, "a csillag a gombon", |p| {
        p.app.global::<GyorsNezoAllapot>().get_csillagos()
    })?;
    varj_inire(
        &mut k.proba,
        &mappa,
        Some("[a.jpg]\r\nrotate=rotate(2)\r\nbackuphash=X\r\nstar=yes\r\n"),
    )?;
    assert_ne!(gomb(&k)?, ures, "a Csillag gomb rajza ({magassag}px)");
    Ok(())
}

/// Diavetítés közben a Csillag és a Forgatás gombok valódi kattintása háttérszálon ír a
/// `.picasa.ini`-be, hiba esetén pedig hibasávval visszaáll.
#[test]
fn diavetites_alatt_a_csillag_es_a_forgatas_lemezre_irodik() -> Eredmeny {
    let mut k = kornyezet("987-dia-iras", &["forgatas_jobbra"])?;
    let mappa = k.mappa("forgatas_jobbra");
    type HelyTerkep = std::rc::Rc<std::cell::RefCell<HashMap<String, [f32; 4]>>>;
    let helyek: HelyTerkep = Default::default();
    let h = std::rc::Rc::clone(&helyek);
    k.proba
        .app
        .global::<DiavetitesAllapot>()
        .on_megjelent(move |nev, _, x, y, szel, mag| {
            h.borrow_mut().insert(nev.into(), [x, y, szel, mag]);
        });
    k.proba
        .app
        .global::<DiavetitesAllapot>()
        .set_jelentsen(true);
    kijelol(&mut k.proba, &mappa, A)?;
    k.proba.app.global::<DiavetitesAllapot>().invoke_indits();
    var(&mut k.proba, "diavetítés nyitva", |p| {
        p.app.global::<DiavetitesAllapot>().get_nyitva()
    })?;
    nyom(&mut k.proba, " ");
    let _ = ablakkep(&k.proba)?;
    utemek(&mut k.proba, 2);
    let gomb = |nev: &str| -> Result<(f32, f32), String> {
        let [x, y, w, m] = *helyek
            .borrow()
            .get(nev)
            .ok_or_else(|| format!("hiányzó vezérlő: {nev}"))?;
        Ok((x + w / 2.0, y + m / 2.0))
    };
    let (jx, jy) = gomb("slideshowRotateRightButton")?;
    let (bx, by) = gomb("slideshowRotateLeftButton")?;
    let (cx, cy) = gomb("slideshowStarButton")?;

    k.proba.kattint(jx, jy, &[]);
    varj_inire(
        &mut k.proba,
        &mappa,
        Some("[a.jpg]\r\nrotate=rotate(1)\r\nbackuphash=X\r\n"),
    )?;
    k.proba.kattint(cx, cy, &[]);
    var(&mut k.proba, "dia csillag be", |p| {
        p.app.global::<DiavetitesAllapot>().get_csillagos()
    })?;
    varj_inire(
        &mut k.proba,
        &mappa,
        Some("[a.jpg]\r\nrotate=rotate(1)\r\nbackuphash=X\r\nstar=yes\r\n"),
    )?;
    k.proba.kattint(bx, by, &[]);
    varj_inire(
        &mut k.proba,
        &mappa,
        Some("[a.jpg]\r\nrotate=rotate(0)\r\nbackuphash=X\r\nstar=yes\r\n"),
    )?;
    k.proba.kattint(cx, cy, &[]);
    varj_inire(
        &mut k.proba,
        &mappa,
        Some("[a.jpg]\r\nrotate=rotate(0)\r\nbackuphash=X\r\n"),
    )?;
    var(&mut k.proba, "dia csillag ki", |p| {
        !p.app.global::<DiavetitesAllapot>().get_csillagos()
    })?;
    k.proba.app.global::<DiavetitesAllapot>().invoke_kilepes();
    utemek(&mut k.proba, 3);
    assert!(!k.proba.app.global::<DiavetitesAllapot>().get_nyitva());

    // írási hiba: ha a `.picasa.ini` helyén mappa áll, a hiba a hibasávra kerül és visszaáll
    fs::remove_file(mappa.join(".picasa.ini")).map_err(|e| e.to_string())?;
    fs::create_dir(mappa.join(".picasa.ini")).map_err(|e| e.to_string())?;
    k.proba.app.global::<DiavetitesAllapot>().invoke_indits();
    var(&mut k.proba, "diavetítés másodszor", |p| {
        p.app.global::<DiavetitesAllapot>().get_nyitva()
    })?;
    nyom(&mut k.proba, " ");
    let _ = ablakkep(&k.proba)?;
    // a mappafigyelő késve érkező régi beolvasása lassú gépen a kiinduló csillagot is átállítja,
    // ezért a kattintás előtt megvárjuk, hogy két másodpercig ne változzon
    let csillagos = |p: &Proba| p.app.global::<DiavetitesAllapot>().get_csillagos();
    let allas = std::cell::Cell::new((csillagos(&k.proba), Instant::now()));
    var(&mut k.proba, "a csillag megnyugszik", |p| {
        if allas.get().0 != csillagos(p) {
            allas.set((csillagos(p), Instant::now()));
        }
        allas.get().1.elapsed() >= Duration::from_secs(2)
    })?;
    let elotte = allas.get().0;
    let (cx, cy) = gomb("slideshowStarButton")?;
    // csak a kattintás utáni hiba számít, egy korábbi üzenet nem
    k.proba.app.global::<HibasavAllapot>().set_szoveg("".into());
    k.proba.kattint(cx, cy, &[]);
    var(&mut k.proba, "diavetítés írási hiba", |p| {
        p.app
            .global::<HibasavAllapot>()
            .get_szoveg()
            .contains(".picasa.ini")
    })?;
    assert_eq!(
        csillagos(&k.proba),
        elotte,
        "a hiba visszaállítja a csillagot, sáv: {:?}",
        k.proba.app.global::<HibasavAllapot>().get_szoveg()
    );
    let _ = fs::remove_dir(mappa.join(".picasa.ini"));
    Ok(())
}

/// Írásvédett mappánál a forgatás, a tükrözés és a kétképes F4 néma marad, az egyképes F4
/// és a nézőbeli helyi menüs forgatás viszont a PicasaPy `[Errno 13]` üzenetét hozza.
#[cfg(unix)]
#[test]
fn irasvedett_mappanal_az_uzenet_a_picasapy_szerint_jon() -> Eredmeny {
    use std::os::unix::fs::PermissionsExt;
    struct JogOr(PathBuf);
    impl Drop for JogOr {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
    }
    let mut k = kornyezet("987-irasvedett", &["forgatas_jobbra"])?;
    let mappa = k.mappa("forgatas_jobbra");
    fs::set_permissions(&mappa, fs::Permissions::from_mode(0o555)).map_err(|e| e.to_string())?;
    let _or = JogOr(mappa.clone());
    if fs::File::create(mappa.join(".proba")).is_ok() {
        let _ = fs::remove_file(mappa.join(".proba"));
        return Ok(());
    }

    kijelol(&mut k.proba, &mappa, AB)?;
    for lepes in ["ctrl+r", "ctrl+shift+h", "f4"] {
        nyom(&mut k.proba, lepes);
    }
    let veg = std::time::Instant::now() + std::time::Duration::from_millis(500);
    while std::time::Instant::now() < veg {
        std::thread::sleep(std::time::Duration::from_millis(20));
        utemek(&mut k.proba, 1);
    }
    assert_eq!(k.proba.app.global::<HibasavAllapot>().get_szoveg(), "");

    kijelol(&mut k.proba, &mappa, A)?;
    nyom(&mut k.proba, "f4");
    var(&mut k.proba, "F4 írási hiba egy képre", |p| {
        p.app
            .global::<HibasavAllapot>()
            .get_szoveg()
            .starts_with("[Errno 13]")
    })?;
    k.proba
        .app
        .global::<HibasavAllapot>()
        .set_szoveg(SharedString::default());
    k.nezoben_kep("forgatas_jobbra", "a.jpg")?;
    helyi_valaszt(&mut k.proba, KOZEP, "viewerMenuRotateRight")?;
    var(&mut k.proba, "nézőmenü írási hiba", |p| {
        p.app
            .global::<HibasavAllapot>()
            .get_szoveg()
            .starts_with("[Errno 13]")
    })?;
    Ok(())
}
