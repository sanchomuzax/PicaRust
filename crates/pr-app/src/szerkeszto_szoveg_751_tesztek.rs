//! A #751 Szöveg panel javításainak TDD felületi és egységpróbái:
//! körvonal és csúszka, csak körvonal, több mentett blokk kattintása,
//! elhelyezés előtti gépelés tiltása, 320 px sáv, feliratátvétel rákérdezése,
//! színkerék és MRU, aláhúzás hossza, hosszú/többsoros szöveg, rendszerbetűk,
//! fájlfigyelő újratöltése, lapozás alatti mentés, forgatás, stílusazonosság
//! Alkalmaz után, valamint kikapcsolt felirat (`textactive=0`).

use super::*;
use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};
use slint::Model as _;

pub(super) fn gepel(p: &mut Proba, szoveg: &str) {
    for karakter in szoveg.chars() {
        let jel = slint::SharedString::from(karakter.to_string());
        p.app
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: jel.clone() });
        p.app
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text: jel });
    }
    p.kezelo.utem(&p.app);
}

pub(super) fn panelt_nyit(p: &mut Proba) -> Result<(), String> {
    p.app.global::<crate::SzovegCsempe>().set_elerheto(true);
    p.kattint(140.0, 263.0);
    p.varj("szöveg panel", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "text"
    })
}

pub(super) fn nagy_kepet_nyit(p: &mut Proba) -> Result<(), String> {
    let _ = p.rajzol();
    let cella = crate::elrendezes::cella_kiosztott_szelesseg(722.0, 144.0);
    p.dupla_kattint(272.0 + cella / 2.0, 306.0);
    p.varj("nagy kép", |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
    })
}

pub(super) fn nem_hatter_db(kep: &RgbImage, x: u32, y: u32, sz: u32, m: u32) -> usize {
    let veg_x = (x + sz).min(kep.width());
    let veg_y = (y + m).min(kep.height());
    (y..veg_y)
        .flat_map(|yy| (x..veg_x).map(move |xx| (xx, yy)))
        .filter(|&(xx, yy)| {
            let px = kep.get_pixel(xx, yy).0;
            px[0].abs_diff(40) > 25 || px[1].abs_diff(80) > 25 || px[2].abs_diff(120) > 25
        })
        .count()
}

#[test]
fn tdd751_korvonal_csuszka_es_ures_belso_csak_korvonalnal() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("751-korvonal")?;
    let album = alap.0.join("album");
    let minta = RgbImage::from_pixel(720, 500, Rgb([40, 80, 120]));
    let foto = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        // A körvonal vastagság csúszkája y = 29 + 91 + 285 + 7 = 412.
        p.kattint(250.0, 412.0);
        let vastagsag = p
            .app
            .global::<crate::SzovegAllapot>()
            .get_korvonal_vastagsag();
        assert!(
            vastagsag > 0.8,
            "a körvonalvastagság csúszkának működnie kell: {vastagsag}"
        );
        // Nagy méret (96): méret-legördülő x=104, y=231, majd utolsó elem (96).
        p.kattint(104.0, 231.0);
        p.kattint(104.0, 231.0 + 16.0 * 21.0 - 5.0);
        // Csak körvonal jelölő: y = 29 + 91 + 225 + 14 = 359.
        p.kattint(10.0 + 9.0, 359.0);
        assert!(p.app.global::<crate::SzovegAllapot>().get_csak_korvonal());
        // Piros körvonal szín: jobb paletta 3. elem (index 2) x=10+133+2*19+8=189, y=29+91+182+8=310.
        p.kattint(189.0, 310.0);
        // Elhelyezés és egy telt négyzet begépelése: ennek a közepe csak akkor
        // háttérszínű, ha a kitöltés tényleg elmarad.
        p.kattint(460.0, 220.0);
        gepel(&mut p, "■");
        let kep = p.rajzol();
        let piros_db = (200..360)
            .flat_map(|yy| (440..580).map(move |xx| (xx, yy)))
            .filter(|&(xx, yy)| {
                let px = kep.get_pixel(xx, yy).0;
                px[0] > 180 && px[1] < 90 && px[2] < 90
            })
            .count();
        assert!(piros_db > 50, "a körvonalnak látszania kell: {piros_db}");
        // A négyzet közepe maradjon háttérszínű (ne tömör jel).
        let mut talalt_belso_hatter = false;
        let mut min_x = u32::MAX;
        let mut max_x = 0;
        let mut min_y = u32::MAX;
        let mut max_y = 0;
        for yy in 200..360 {
            for xx in 440..580 {
                let px = kep.get_pixel(xx, yy).0;
                if px[0] > 180 && px[1] < 90 && px[2] < 90 {
                    min_x = min_x.min(xx);
                    max_x = max_x.max(xx);
                    min_y = min_y.min(yy);
                    max_y = max_y.max(yy);
                }
            }
        }
        if max_x > min_x + 12 && max_y > min_y + 12 {
            let kx = (min_x + max_x) / 2;
            let ky = (min_y + max_y) / 2;
            let belso = kep.get_pixel(kx, ky).0;
            talalt_belso_hatter = belso[0].abs_diff(40) < 25
                && belso[1].abs_diff(80) < 25
                && belso[2].abs_diff(120) < 25;
        }
        assert!(
            talalt_belso_hatter,
            "a csak körvonal nem adhat tömör betűt ({min_x}..{max_x}, {min_y}..{max_y})"
        );
        // Ellenpróba: a jelölő levétele után ugyanott a fehér kitöltés látszik.
        p.kattint(10.0 + 9.0, 359.0);
        assert!(!p.app.global::<crate::SzovegAllapot>().get_csak_korvonal());
        let kozep = p
            .rajzol()
            .get_pixel((min_x + max_x) / 2, (min_y + max_y) / 2)
            .0;
        assert!(
            kozep[..3].iter().all(|c| *c > 230),
            "kitöltéssel a négyzet közepe fehér: {kozep:?}"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd751_mentett_blokkok_kattintassal_kijelolhetok_es_javithatok() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("751-kijeloles")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let minta = RgbImage::from_pixel(720, 500, Rgb([40, 80, 120]));
    let foto = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;
    let mut b0 = SzovegBlokk::uj("Elso".to_owned(), 0.2, 0.2);
    b0.meret = 24.0 / 360.0;
    let mut b1 = SzovegBlokk::uj("Masodik".to_owned(), 0.4, 0.6);
    b1.meret = 24.0 / 360.0;
    std::fs::write(
        &ini,
        format!("[kep.png]\ntext={}\ntextactive=1\n", sorosit(&[b0, b1])),
    )
    .map_err(|h| h.to_string())?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "Elso"
        );
        // Kattintás a második blokkra (festett kép kb. (316,89,648x456) -> x≈585, y≈372).
        p.kattint(595.0, 372.0);
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "Masodik"
        );
        gepel(&mut p, "2");
        let szerkesztett = p
            .app
            .global::<crate::SzovegAllapot>()
            .get_tartalom()
            .to_string();
        assert!(
            szerkesztett.contains("Masodik") && szerkesztett.contains('2'),
            "szerkesztett tartalom: {szerkesztett}"
        );
        p.kattint(88.0, 486.0);
        p.varj("kijelölt második blokk mentése", |_p| {
            std::fs::read_to_string(&ini)
                .map(|s| s.contains("text=2;") && s.contains("Elso") && s.contains(&szerkesztett))
                .unwrap_or(false)
        })?;
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd751_gepeles_elhelyezes_elott_tiltott_sav_kattinthato_es_felirat_rakerdez(
) -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("751-hely-felirat")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let minta = RgbImage::from_pixel(720, 500, Rgb([40, 80, 120]));
    let foto = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;
    std::fs::write(&ini, "[kep.png]\ncaption=Alairas\n").map_err(|h| h.to_string())?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        // Elhelyezés előtt a mező nem fogadhat gépelést.
        gepel(&mut p, "Tiltott");
        {
            let globalis = p.app.global::<crate::SzovegAllapot>();
            assert!(!globalis.get_van_hely());
            assert_eq!(globalis.get_tartalom().as_str(), "");
        }
        // Kattintás a régi 320 px-es beviteli mező sávjában (festett x=0.3..0.8, y=0.6 -> ~560, 365).
        p.kattint(560.0, 365.0);
        assert!(p.app.global::<crate::SzovegAllapot>().get_van_hely());
        gepel(&mut p, "Piszkozat");
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "Piszkozat"
        );
        // Nem üres piszkozatnál a Felirat átvétele rákérdez, nem írja felül azonnal.
        p.kattint(140.0, 170.0);
        assert!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_felirat_kerdes_nyitva(),
            "rákérdezésnek kell megjelennie"
        );
        // Az Enter és a szóköz nem írhatja felül véletlenül a beírt szöveget.
        for jel in [
            slint::SharedString::from(slint::platform::Key::Return),
            slint::SharedString::from(" "),
        ] {
            gepel(&mut p, &jel);
            assert!(p
                .app
                .global::<crate::SzovegAllapot>()
                .get_felirat_kerdes_nyitva());
        }
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "Piszkozat"
        );
        // "Igen" gomb megerősíti az átvételt.
        p.kattint(518.0, 383.0);
        assert!(!p
            .app
            .global::<crate::SzovegAllapot>()
            .get_felirat_kerdes_nyitva());
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "Alairas"
        );
        // "Ne kérdezze meg újra" megjelölése után legközelebb azonnal átvesz.
        p.kattint(600.0, 400.0);
        gepel(&mut p, "Uj");
        p.kattint(140.0, 170.0);
        assert!(p
            .app
            .global::<crate::SzovegAllapot>()
            .get_felirat_kerdes_nyitva());
        p.kattint(353.0, 343.0);
        p.kattint(518.0, 383.0);
        p.kattint(600.0, 400.0);
        gepel(&mut p, "Masodik");
        p.kattint(140.0, 170.0);
        assert!(!p
            .app
            .global::<crate::SzovegAllapot>()
            .get_felirat_kerdes_nyitva());
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "Alairas"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd751_szinkerek_mru_hosszu_tobbsoros_es_alahuzas() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("751-szinek-hossz")?;
    let album = alap.0.join("album");
    let minta = RgbImage::from_pixel(720, 500, Rgb([40, 80, 120]));
    let foto = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        // Színkerék kattintása (a kitöltés színmezői: x=10, y=302; a kerék ehhez képest +75..+87, +3..+15).
        p.kattint(91.0, 311.0);
        // A spektrumválasztó 30 mintájának első darabja vagy a spektrumterület kattintása.
        // Színválasztó felugrik a panel fölé: kattintás a spektrumra (x=10+22+40=72, y=337+71+30=438).
        p.kattint(72.0, 438.0);
        let hex0 = p
            .app
            .global::<crate::EffektAllapot>()
            .get_param_recent_hexek()
            .row_data(0)
            .map(|s| s.to_string())
            .unwrap_or_default();
        // A kattintott pont a spektrum (42, 86) mintája; ennek a színe kerül a
        // legutóbbiak elejére és a felirat kitöltésébe.
        let vart = crate::effekt_szinpaletta::szin_at(42, 86);
        assert_eq!(hex0, vart, "a legutóbbi szín a kattintott szín");
        let kitolto = p.app.global::<crate::SzovegAllapot>().get_kitolto();
        assert_eq!(
            format!(
                "#{:02x}{:02x}{:02x}",
                kitolto.red(),
                kitolto.green(),
                kitolto.blue()
            ),
            vart.to_lowercase(),
            "a piszkozat színe a kattintott szín"
        );

        // Bezárás külső kattintással, majd elhelyezés a fotón.
        p.kattint(330.0, 150.0);
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_szinvalaszto_nyitva(),
            0
        );
        // Hosszú és többsoros szöveg nem vágódik le.
        p.kattint(330.0, 150.0);
        gepel(
            &mut p,
            "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW\nMasodikSor",
        );
        let kep = p.rajzol();
        // A 320 px-es régi határ után (x > 330 + 320 = 650) is legyenek pixelek.
        let jobb_oldal = nem_hatter_db(&kep, 660, 145, 220, 40);
        assert!(
            jobb_oldal > 10,
            "a hosszú szöveg ne vágódjon le 320 px-nél: {jobb_oldal}"
        );
        // A második sor is látszódjon.
        let masodik_sor = nem_hatter_db(&kep, 330, 172, 200, 30);
        assert!(
            masodik_sor > 10,
            "a többsoros szöveg második sora látszódjon: {masodik_sor}"
        );
        // Az aláhúzás a képen is látszik, a mért szöveghossz szélességében: az
        // aláhúzott és a sima kép eltérő képpontjai egy teli sort adnak.
        let kirajzol = |szoveg: &str, alahuzott: bool| {
            p.app.global::<crate::SzovegAllapot>().invoke_szoveg_render(
                szoveg.into(),
                "Liberation Sans".into(),
                24.0,
                false,
                false,
                alahuzott,
                0,
                slint::Color::from_rgb_u8(255, 255, 255),
                slint::Color::from_rgb_u8(0, 0, 0),
                0.0,
                false,
                1.0,
                0.0,
                0,
                -1,
                -1,
            )
        };
        let vonal = |szoveg: &str| {
            let sima = kirajzol(szoveg, false);
            let alahuzott = kirajzol(szoveg, true);
            let (Some(a), Some(b)) = (
                sima.kep.to_rgba8_premultiplied(),
                alahuzott.kep.to_rgba8_premultiplied(),
            ) else {
                return (0, alahuzott.doboz_szel);
            };
            let szel = a.width() as usize;
            let leghosszabb = a
                .as_slice()
                .chunks(szel)
                .zip(b.as_slice().chunks(szel))
                .map(|(x, y)| {
                    x.iter()
                        .zip(y)
                        .filter(|(x, y)| x.a < 100 && y.a > 100)
                        .count()
                })
                .max()
                .unwrap_or(0);
            (leghosszabb, alahuzott.doboz_szel)
        };
        for szoveg in ["iiii", "WWWW"] {
            let (hossz, doboz) = vonal(szoveg);
            assert!(
                hossz as f32 >= doboz * 0.9 && hossz as f32 <= doboz + 2.0,
                "{szoveg}: az aláhúzás {hossz} képpont, a szöveg {doboz}"
            );
        }
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd751_fajlfigyelo_ujratoltes_es_lapozas_utani_mentes() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("751-figyelo-mentes")?;
    let album = alap.0.join("album");
    let minta0 = RgbImage::from_pixel(720, 500, Rgb([40, 80, 120]));
    let minta1 = RgbImage::from_pixel(720, 500, Rgb([60, 90, 60]));
    let foto0 = foto_iras(&album.join("kep-0.png"), &minta0, ImageFormat::Png)?;
    let foto1 = foto_iras(&album.join("kep-1.png"), &minta1, ImageFormat::Png)?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto0.clone(), foto1.clone()])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        p.kattint(450.0, 260.0);
        gepel(&mut p, "Megmarad");

        // Fájlfigyelő módosítottként hozza vissza az aktuális képet.
        let mut mod_foto0 = foto0.clone();
        mod_foto0.mtime_ns += 1;
        let mappa = crate::munkasok::Mappa {
            ut: album.clone(),
            nev: "album".to_owned(),
            fotok: vec![mod_foto0, foto1.clone()],
        };
        let valtozasok = pr_scan::Valtozasok {
            modosult_kepek: vec![foto0.ut.clone()],
            ..pr_scan::Valtozasok::default()
        };
        p.kezelo.egy_eredmeny(
            &p.app,
            Eredmeny::Valtozasok {
                valtozasok,
                mappak: vec![mappa],
            },
        );
        p.varj("újratöltés befejezve", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        assert_eq!(
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "text",
            "fájlfigyelő újratöltése ne zárja be a nyitott panelt"
        );
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "Megmarad",
            "fájlfigyelő újratöltése ne dobja el a piszkozatot"
        );

        // Lapozás után befejeződő mentés nem szivároghat át a másik képre.
        let (feloldas_ki, feloldas_be) = mpsc::channel();
        let (elert_ki, elert_be) = mpsc::channel();
        p.kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("nincs szerkesztőmunkás")?
            .teszt_mentes_kaput_beallit(feloldas_be, elert_ki);
        p.kattint(88.0, 486.0);
        elert_be
            .recv_timeout(Duration::from_secs(5))
            .map_err(|h| format!("a mentés kapu nem ért el: {h}"))?;
        p.app.invoke_nezo_lapozas(1);
        p.kezelo.utem(&p.app);
        p.varj("második kép", |p| {
            p.kezelo.allapot.borrow().nezett == Some(1)
                && p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        let _ = feloldas_ki.send(());
        p.varj("függő mentés lezárva", |p| {
            !p.app.global::<crate::SzovegAllapot>().get_fuggoben()
        })?;
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_blokkok()
                .row_count(),
            0,
            "előző kép mentett felirata nem jelenhet meg az új képen"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

/// Az `a` azon képpontjai, amelyeknek a `b` 3x3-as környezetében nincs 40-en belüli párjuk.
fn parja_nincs(a: &RgbImage, b: &RgbImage) -> usize {
    let kozel = |p: &Rgb<u8>, q: &Rgb<u8>| p.0.iter().zip(&q.0).all(|(c, d)| c.abs_diff(*d) <= 40);
    a.enumerate_pixels()
        .filter(|&(x, y, p)| {
            !(y.saturating_sub(1)..=(y + 1).min(b.height() - 1)).any(|by| {
                (x.saturating_sub(1)..=(x + 1).min(b.width() - 1))
                    .any(|bx| kozel(p, b.get_pixel(bx, by)))
            })
        })
        .count()
}

/// A festék összege: a bal felső, háttérszínű képponttól vett eltérések.
fn festek(kep: &RgbImage) -> u64 {
    let hatter = kep.get_pixel(0, 0).0;
    kep.pixels()
        .flat_map(|p| p.0.iter().zip(&hatter))
        .map(|(c, h)| u64::from(c.abs_diff(*h)))
        .sum()
}

#[test]
fn tdd751_forgatott_mentett_stilusazonossag_es_textactive_nulla() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("751-forg-rejtett")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let minta = RgbImage::from_pixel(720, 500, Rgb([40, 80, 120]));
    let foto0 = foto_iras(&album.join("kep-0.png"), &minta, ImageFormat::Png)?;
    let foto1 = foto_iras(&album.join("kep-1.png"), &minta, ImageFormat::Png)?;
    let mut forgatott = SzovegBlokk::uj("Forgat".to_owned(), 0.4, 0.25);
    forgatott.meret = 36.0 / 360.0;
    forgatott.forgatas = std::f64::consts::FRAC_PI_2;
    let mut rejtett = SzovegBlokk::uj("Rejtett".to_owned(), 0.12, 0.12);
    rejtett.meret = 36.0 / 360.0;
    std::fs::write(
        &ini,
        format!(
            "[kep-0.png]\ntext={}\ntextactive=1\n[kep-1.png]\ntext={}\ntextactive=0\n",
            sorosit(&[forgatott]),
            sorosit(&[rejtett]),
        ),
    )
    .map_err(|h| h.to_string())?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto0, foto1])?;
        nagy_kepet_nyit(&mut p)?;
        let kep0 = p.rajzol();
        // 90 fokban elforgatott szöveg függőlegesen lefelé nyúlik, vízszintesen keskeny.
        let lent = nem_hatter_db(&kep0, 540, 260, 120, 120);
        assert!(lent > 20, "a mentett forgatott szöveg látsszon: {lent}");

        // Második kép textactive=0: a PicasaPy az első blokkot a piszkozatba tölti,
        // a többi mentett blokkot nem listázza (szovegkep_picasapy.py --eset textactive0).
        p.app.invoke_nezo_lapozas(1);
        p.kezelo.utem(&p.app);
        p.varj("második kép", |p| {
            p.kezelo.allapot.borrow().nezett == Some(1)
                && p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        panelt_nyit(&mut p)?;
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_blokkok()
                .row_count(),
            0
        );
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "Rejtett"
        );

        // A PicasaPy az átlátszóságot csak előnézetben használja; Alkalmaz után
        // a mentett felirat azonnal tömör, félkövér és dőlt marad.
        // Az üres képrész kattintása új helyet kezd, a piszkozat tartalmát
        // megtartja, az eredeti rejtett blokk pedig megmarad.
        p.kattint(450.0, 250.0);
        gepel(&mut p, "Stilus");
        // Félkövér (191, 231), Dőlt (214, 231), Átlátszóság csúszka félállás (140, 457).
        p.kattint(191.0, 231.0);
        p.kattint(214.0, 231.0);
        // a festék mércéje a még tömör piszkozat: Alkalmaz után is tömör lesz (#815)
        let tomor = p.rajzol();
        p.kattint(140.0, 457.0);
        {
            let globalis = p.app.global::<crate::SzovegAllapot>();
            assert!(globalis.get_felkover(), "a félkövér bekapcsolt");
            assert!(globalis.get_dolt(), "a dőlt bekapcsolt");
            let atlatszosag = globalis.get_atlatszosag();
            assert!(
                (atlatszosag - 0.5).abs() < 0.05,
                "az átlátszóság fél: {atlatszosag}"
            );
        }
        let gepeles_kozben = p.rajzol();
        assert!(
            nem_hatter_db(&gepeles_kozben, 445, 245, 85, 40) > 10,
            "a begépelt félkövér/dőlt/átlátszó szövegnek látszania kell"
        );
        p.kattint(88.0, 486.0);
        p.varj("alkalmazás után", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
                && !p.app.global::<crate::SzovegAllapot>().get_fuggoben()
        })?;
        let alkalmaz_utan = p.rajzol();
        // A mentett feliratot a közös rajzoló festi (#815), a piszkozatot a szerkesztőé: a
        // betűélek simítása egy képpontnyit eltérhet. A stílust ezért a 3x3-as környezetben
        // párt nem találó képpontok (dőlés, hely) és a festék összege (félkövér,
        // átlátszóság) őrzik.
        let resz = |kep: &RgbImage| image::imageops::crop_imm(kep, 445, 245, 85, 40).to_image();
        let (elotte, utana) = (resz(&gepeles_kozben), resz(&alkalmaz_utan));
        let nagy_kulonbseg = parja_nincs(&elotte, &utana) + parja_nincs(&utana, &elotte);
        assert!(
            nagy_kulonbseg > 20,
            "Alkalmaz után a PicasaPy szerint a felirat tömör: {nagy_kulonbseg} eltérő pixel"
        );
        let alkalmazott = p.app.global::<crate::SzovegAllapot>().get_blokkok();
        assert_eq!(alkalmazott.row_count(), 2);
        assert_eq!(
            alkalmazott
                .row_data(0)
                .map(|blokk| blokk.tartalom.to_string()),
            Some("Rejtett".to_owned()),
            "a rejtett blokk megmarad új elhelyezés indításakor"
        );
        assert_eq!(
            alkalmazott
                .row_data(1)
                .map(|blokk| blokk.tartalom.to_string()),
            Some("RejtettStilus".to_owned()),
            "az új helyre a piszkozat szövege kerül"
        );
        assert_eq!(
            alkalmazott.row_data(1).map(|blokk| blokk.atlatszosag),
            Some(1.0),
            "a mentett blokk előnézeti átlátszóság nélkül él tovább"
        );
        let (festek_elotte, festek_utana) = (festek(&resz(&tomor)), festek(&utana));
        assert!(
            festek_elotte.abs_diff(festek_utana) * 10 <= festek_elotte,
            "Alkalmaz után ugyanannyi festék legyen: {festek_elotte} és {festek_utana}"
        );
        assert_eq!(
            alkalmazott
                .row_data(1)
                .map(|blokk| (blokk.felkover, blokk.dolt)),
            Some((true, true)),
            "a félkövér és a dőlt stílus is mentődik"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}
