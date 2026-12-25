//! A felirat egérkezelésének hátralévő pontjai (#725): kurzor és kijelölés
//! elforgatva, átfedő és teljesen azonos feliratok, képen kívüli sarok
//! húzása, üres szöveg forgatása, igazított felirat forgatása, a tapadás
//! átmeneti szögei és a mentett `text=` sor alakja. Minden egérművelet valódi
//! Slint pointeresemény.

use super::super::szoveg_751::gepel;
use super::super::szoveg_751_eger::{doboz, huzas, utem};
use super::*;
use std::f32::consts::FRAC_PI_2;

/// Két önálló kattintás közti szünet, hogy ne legyen dupla kattintás.
fn szunet() {
    std::thread::sleep(std::time::Duration::from_millis(550));
}

/// A dobozbeli `(u, v)` pont helye a képernyőn, a `sarok` körül elfordítva.
fn forgatott_pont(sarok: (f32, f32), szog: f32, (u, v): (f32, f32)) -> (f32, f32) {
    let (s, c) = szog.sin_cos();
    (sarok.0 + u * c - v * s, sarok.1 + u * s + v * c)
}

/// A mentett pont helye a képernyőn.
fn sarok(ter: Teglalap, x: f32, y: f32) -> (f32, f32) {
    (ter.bal + x * ter.szel, ter.felso + y * ter.mag)
}

fn kulso_ini_ujratoltes(
    p: &mut Proba,
    album: &Path,
    fotok: &[Foto],
    blokkok: &[SzovegBlokk],
) -> Result<(), String> {
    std::fs::write(
        album.join(".picasa.ini"),
        format!("[kep-0.png]\ntext={}\ntextactive=1\n", sorosit(blokkok)),
    )
    .map_err(|h| h.to_string())?;
    let mut mod_foto = fotok[0].clone();
    mod_foto.mtime_ns = mod_foto.mtime_ns.wrapping_add(1);
    p.kezelo.egy_eredmeny(
        &p.app,
        Eredmeny::Valtozasok {
            valtozasok: pr_scan::Valtozasok {
                modosult_kepek: vec![fotok[0].ut.clone()],
                ..pr_scan::Valtozasok::default()
            },
            mappak: vec![Mappa {
                ut: album.to_path_buf(),
                nev: "album".to_owned(),
                fotok: vec![mod_foto, fotok[1].clone()],
            }],
        },
    );
    p.varj("a fájlfigyelő újratöltése", |p| {
        p.app
            .global::<crate::SzovegAllapot>()
            .get_blokkok()
            .row_count()
            == blokkok.len().saturating_sub(1)
    })
}

/// A fotó képtéglalapja a megadott ablakmagasságú felületen.
fn ablakmagassagot_allit(p: &mut Proba, magassag: u32) -> Result<Teglalap, String> {
    p.ablak.set_size(slint::PhysicalSize::new(1000, magassag));
    p.varj("az új ablakmagasság kirajzolódott", |p| {
        p.rajzol().height() == magassag
    })?;
    befoglalo(&p.rajzol(), |x, _, c| x > 280 && c == HATTER)
}

#[test]
fn tdd725r_elforgatott_feliratban_kurzor_huzott_es_dupla_kattintasos_kijeloles(
) -> Result<(), String> {
    let felirat = blokk("ABCDEFGHIJ", 0.3, 0.3, 30.0);
    let m = minta("725r-kurzor", std::slice::from_ref(&felirat))?;
    let (album, fotok) = (m.album.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, ter) = nyit(&album, &fotok)?;
        utem(&mut p);
        let (w, h) = doboz(&p, &felirat, ter.mag);
        let sz = |p: &Proba, resz: &str| doboz(p, &blokk(resz, 0.0, 0.0, 30.0), ter.mag).0;
        let kozep = (
            ter.bal + 0.3 * ter.szel + w / 2.0,
            ter.felso + 0.3 * ter.mag + h / 2.0,
        );
        forgat(&mut p, kozep, 0.0, 45.0);
        let (_, _, x, y, szog) = allapot(&p);
        kozel(szog, std::f32::consts::FRAC_PI_4, 1e-4, "45 fok");
        let hely = |u: f32| forgatott_pont(sarok(ter, x, y), szog, (u, h / 2.0));

        let pont = hely(sz(&p, "ABCDE"));
        p.kattint(pont.0, pont.1);
        utem(&mut p);
        gepel(&mut p, "X");
        assert_eq!(allapot(&p).0, "ABCDEXFGHIJ", "a kurzor a kattintott helyen");

        utem(&mut p);
        szunet();
        let (tol, ig) = (hely(sz(&p, "AB")), hely(sz(&p, "ABCDEX")));
        huzas(&mut p, tol, ig);
        gepel(&mut p, "Y");
        assert_eq!(allapot(&p).0, "ABYFGHIJ", "a húzás kijelöl");

        utem(&mut p);
        szunet();
        let pont = hely(sz(&p, "ABY"));
        p.dupla_kattint(pont.0, pont.1);
        utem(&mut p);
        gepel(&mut p, "Z");
        let (tartalom, _, x2, y2, szog2) = allapot(&p);
        assert_eq!(tartalom, "Z", "a dupla kattintás a szót jelöli ki");
        assert_eq!((x2, y2, szog2), (x, y, szog), "a felirat nem mozdult");
        Ok(())
    })
}

#[test]
fn tdd725r_atfedesnel_a_kesobb_felvett_kapja_a_kattintast() -> Result<(), String> {
    const A: &str = "AAAAAAAAAA";
    const B: &str = "BBBBBBBBBB";
    // a második doboz teteje az első aljára esik (a sor a kép magasságának 0,136-a)
    let elso = blokk(A, 0.3, 0.3, 36.0);
    let masik = blokk(B, 0.32, 0.436, 36.0);
    let m = minta("725r-atfedes", &[elso.clone(), masik.clone()])?;
    let (album, fotok) = (m.album.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, ter) = nyit(&album, &fotok)?;
        utem(&mut p);
        let (_, h) = doboz(&p, &elso, ter.mag);
        let a_alj = ter.felso + 0.3 * ter.mag + h;
        let b_teto = ter.felso + 0.436 * ter.mag;
        assert!(
            b_teto > a_alj - 3.0 && b_teto <= a_alj + 1.0,
            "a mintakép feliratai nem érnek össze: {a_alj} / {b_teto}"
        );
        let x = ter.bal + 0.32 * ter.szel + 40.0;

        // a kijelölt A keretsávján a később felvett B betűi
        p.kattint(x, a_alj + 3.0);
        utem(&mut p);
        assert_eq!(allapot(&p).0, B, "a kijelölt keretsávja nem takarja el");
        // B kijelölve: a ráhagyása az A betűi fölött is B
        szunet();
        p.kattint(x, b_teto - 3.0);
        utem(&mut p);
        assert_eq!(allapot(&p).0, B, "a később felvett van felül");
        // A kijelölve: a saját szövegmezejében ő marad, mint a PicasaPy-ban
        szunet();
        p.kattint(x, ter.felso + 0.3 * ter.mag + h / 2.0);
        utem(&mut p);
        assert_eq!(allapot(&p).0, A);
        szunet();
        p.kattint(x, b_teto - 3.0);
        utem(&mut p);
        assert_eq!(allapot(&p).0, A, "a szövegmezőben kurzor, nem váltás");
        Ok(())
    })?;

    // Elforgatva (90 fok) a doboz a sarkától balra áll: a második az első mellett.
    let mut elso = blokk(A, 0.5, 0.2, 36.0);
    elso.forgatas = std::f64::consts::FRAC_PI_2;
    let mut masik = blokk(B, 0.5944, 0.2, 36.0);
    masik.forgatas = std::f64::consts::FRAC_PI_2;
    let m = minta("725r-atfedes-forgatva", &[elso.clone(), masik.clone()])?;
    let (album, fotok) = (m.album.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, ter) = nyit(&album, &fotok)?;
        utem(&mut p);
        let (_, h) = doboz(&p, &masik, ter.mag);
        let b_bal = ter.bal + 0.5944 * ter.szel - h;
        let y = ter.felso + 0.2 * ter.mag + 60.0;
        p.kattint(b_bal + h / 2.0, y);
        utem(&mut p);
        assert_eq!(allapot(&p).0, B);
        szunet();
        p.kattint(b_bal - 3.0, y);
        utem(&mut p);
        assert_eq!(allapot(&p).0, B, "elforgatva is a később felvett van felül");
        Ok(())
    })
}

#[test]
fn tdd725r_kepen_kivuli_sarokkal_kezdett_huzas_vissza_tud_terni() -> Result<(), String> {
    // álló felirat: a keret sávja húz
    let felirat = blokk("Kilogo felirat", -0.05, -0.04, 36.0);
    let m = minta("725r-kint", std::slice::from_ref(&felirat))?;
    let (album, fotok) = (m.album.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, ter) = nyit(&album, &fotok)?;
        utem(&mut p);
        let (_, h) = doboz(&p, &felirat, ter.mag);
        let start = (ter.bal + 40.0, ter.felso - 0.04 * ter.mag + h + 3.0);
        let be = (start.0 + 100.0, start.1 + 80.0);
        huzas_gombbal(&mut p, &[start, be], PointerEventButton::Left);
        let (_, _, x, y, _) = allapot(&p);
        assert!(x > 0.0 && y > 0.0, "a húzás bevitte a sarkot: {x},{y}");
        huzas_gombbal(
            &mut p,
            &[(be.0, be.1), (start.0, start.1)],
            PointerEventButton::Left,
        );
        // új húzás: a tartomány a mostani helyből indul, a képen belülre szorít
        let (_, _, x, y, _) = allapot(&p);
        assert_eq!((x, y), (0.0, 0.0), "belülről nem húzható ki");
        Ok(())
    })?;

    let m = minta(
        "725r-kint-egyben",
        &[blokk("Kilogo felirat", -0.05, -0.04, 36.0)],
    )?;
    let (album, fotok) = (m.album.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, ter) = nyit(&album, &fotok)?;
        utem(&mut p);
        let (_, h) = doboz(&p, &blokk("Kilogo felirat", 0.0, 0.0, 36.0), ter.mag);
        let start = (ter.bal + 40.0, ter.felso - 0.04 * ter.mag + h + 3.0);
        let be = (start.0 + 100.0, start.1 + 80.0);
        huzas_gombbal(&mut p, &[start, be, start], PointerEventButton::Left);
        let (_, _, x, y, _) = allapot(&p);
        kozel(x, -0.05, 0.003, "álló, vissza x");
        kozel(y, -0.04, 0.003, "álló, vissza y");
        Ok(())
    })?;

    // elforgatott felirat: a nézőt fedő egérterület húz
    let mut felirat = blokk("Kilogo felirat", 1.05, 0.2, 30.0);
    felirat.forgatas = std::f64::consts::FRAC_PI_2;
    let m = minta("725r-kint-forgatva", std::slice::from_ref(&felirat))?;
    let (album, fotok) = (m.album.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, ter) = nyit(&album, &fotok)?;
        utem(&mut p);
        let (w, h) = doboz(&p, &felirat, ter.mag);
        let start = (
            ter.bal + 1.05 * ter.szel - h - 3.0,
            ter.felso + 0.2 * ter.mag + w / 2.0,
        );
        let be = (start.0 - 100.0, start.1);
        huzas_gombbal(&mut p, &[start, be, start], PointerEventButton::Left);
        let (_, _, x, y, _) = allapot(&p);
        kozel(x, 1.05, 0.003, "forgatott, vissza x");
        kozel(y, 0.2, 0.003, "forgatott, vissza y");
        Ok(())
    })
}

#[test]
fn tdd725r_ket_azonos_felirat_kozul_a_dolgozott_modosul() -> Result<(), String> {
    let iker = blokk("Iker felirat", 0.3, 0.3, 36.0);
    let m = minta("725r-ikrek", &[iker.clone(), iker.clone()])?;
    let (album, ini, fotok) = (m.album.clone(), m.ini.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, ter) = nyit(&album, &fotok)?;
        utem(&mut p);
        let (w, h) = doboz(&p, &iker, ter.mag);
        let sarok = (ter.bal + 0.3 * ter.szel, ter.felso + 0.3 * ter.mag);
        let kozep = (sarok.0 + w / 2.0, sarok.1 + h / 2.0);

        // A kijelölt elsőt a fogantyú forgatja: a keretsávja fölött a később
        // felvett iker van.
        forgat(&mut p, kozep, 0.0, 90.0);
        let (_, _, x1, y1, szog1) = allapot(&p);
        kozel(szog1, FRAC_PI_2, 1e-4, "az első elfordult");

        // a második az eredeti helyén maradt, állva
        szunet();
        let eleje = (sarok.0 + 30.0, sarok.1 + h / 2.0);
        p.kattint(eleje.0, eleje.1);
        utem(&mut p);
        let (_, _, x, y, szog) = allapot(&p);
        kozel(x, 0.3, 1e-5, "a második x");
        kozel(y, 0.3, 1e-5, "a második y");
        assert_eq!(szog, 0.0, "a második nem kapja meg az első forgatását");
        let sav = (eleje.0, sarok.1 + h + 3.0);
        huzas(&mut p, sav, (sav.0 - 40.0, sav.1 + 160.0));
        let (_, _, x2, y2, _) = allapot(&p);
        assert!(y2 > y + 0.1, "a második elmozdult: {x2},{y2}");

        // vissza az elsőre, az elforgatott doboz felső végén: a módosítása megvan
        szunet();
        p.kattint(kozep.0, kozep.1 - 60.0);
        utem(&mut p);
        let (_, _, x, y, szog) = allapot(&p);
        kozel(x, x1, 1e-5, "az első visszaváltva x");
        kozel(y, y1, 1e-5, "az első visszaváltva y");
        kozel(szog, szog1, 1e-5, "az első visszaváltva szög");

        alkalmaz(&mut p)?;
        let mentett = ini_blokkok(&ini)?;
        assert_eq!(mentett.len(), 2);
        kozel(mentett[0].x as f32, x1, 1e-5, "ini első x");
        kozel(mentett[0].y as f32, y1, 1e-5, "ini első y");
        kozel(mentett[0].forgatas as f32, szog1, 1e-5, "ini első szög");
        kozel(mentett[1].x as f32, x2, 1e-5, "ini második x");
        kozel(mentett[1].y as f32, y2, 1e-5, "ini második y");
        assert_eq!(mentett[1].forgatas, 0.0, "ini második szög");
        Ok(())
    })
}

#[test]
fn tdd725r_uresre_torolt_szovegnel_a_fogantyu_forgat() -> Result<(), String> {
    let felirat = blokk("Torlendo", 0.4, 0.3, 36.0);
    let m = minta("725r-ures", std::slice::from_ref(&felirat))?;
    let (album, fotok) = (m.album.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, ter) = nyit(&album, &fotok)?;
        utem(&mut p);
        let (_, h) = doboz(&p, &felirat, ter.mag);
        for _ in 0..8 {
            p.billentyu(Key::Backspace);
        }
        utem(&mut p);
        let (tartalom, _, x0, y0, _) = allapot(&p);
        assert_eq!(tartalom, "");
        let kozep = (
            ter.bal + x0 * ter.szel + 2.0,
            ter.felso + y0 * ter.mag + h / 2.0,
        );
        forgat(&mut p, kozep, 0.0, 90.0);
        let (_, _, x, y, szog) = allapot(&p);
        kozel(szog, FRAC_PI_2, 1e-4, "a fogantyú üres szövegnél is forgat");
        // a doboz a közepe körül fordult: a sarka a közép fölé és jobbra került
        kozel(x * ter.szel, x0 * ter.szel + h / 2.0 + 2.0, 3.0, "x");
        kozel(y * ter.mag, y0 * ter.mag + h / 2.0 - 2.0, 3.0, "y");
        gepel(&mut p, "AB");
        let (tartalom, _, _, _, szog) = allapot(&p);
        assert_eq!(tartalom, "AB");
        kozel(szog, FRAC_PI_2, 1e-4, "gépelés után a szög marad");
        Ok(())
    })
}

#[test]
fn tdd725r_ures_felirat_tizenhat_pixeles_dobozara_kattintva_kijelolt_marad() -> Result<(), String> {
    let felirat = blokk("Torlendo", 0.4, 0.3, 36.0);
    let m = minta("725r-ures-kijeloles", std::slice::from_ref(&felirat))?;
    let (album, fotok) = (m.album.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, _) = nyit(&album, &fotok)?;
        utem(&mut p);
        let ter = befoglalo(&p.rajzol(), |x, _, c| x > 280 && c == HATTER)?;
        let (w, h) = doboz(&p, &felirat, ter.mag);
        let bal_felso = (ter.bal + 0.4 * ter.szel, ter.felso + 0.3 * ter.mag);
        let kozep = (bal_felso.0 + w / 2.0, bal_felso.1 + h / 2.0);
        forgat(&mut p, kozep, 0.0, 90.0);
        for _ in 0..8 {
            p.billentyu(Key::Backspace);
        }
        utem(&mut p);
        let elotte = allapot(&p);
        kozel(
            elotte.4.to_degrees(),
            90.0,
            0.01,
            "az üres felirat elforgatva marad",
        );

        for magassag in [675, 680, 685] {
            let ter = ablakmagassagot_allit(&mut p, magassag)?;
            let (_, h) = doboz(&p, &felirat, ter.mag);
            let elotte = allapot(&p);
            // A 4 px-es üres doboz 6 px-es ráhagyása összesen 16 px hitmező. A pont a látható
            // forgatott mező szélén van, de a doboz szűk, 4 px-es részén kívül.
            let kattintas =
                forgatott_pont(sarok(ter, elotte.2, elotte.3), elotte.4, (7.0, h / 2.0));
            p.kattint(kattintas.0, kattintas.1);
            let utana = allapot(&p);
            kozel(utana.2, elotte.2, 1e-5, "az üres felirat x helye");
            kozel(utana.3, elotte.3, 1e-5, "az üres felirat y helye");
            kozel(utana.4, elotte.4, 1e-5, "az üres felirat szöge");
            assert!(utana.1, "az üres felirat kijelölt marad {magassag}px-nél");
        }

        // Az új, még üres hely nem fogható meg: az 5 képponttal arrébb kattintás áthelyezi.
        let ter = ablakmagassagot_allit(&mut p, 680)?;
        let (x, y) = sarok(ter, 0.75, 0.75);
        p.kattint(x, y);
        utem(&mut p);
        let elso = allapot(&p);
        assert!(elso.0.is_empty() && !elso.1, "új, üres hely: {elso:?}");
        kozel(elso.2, 0.75, 0.01, "az új hely x");
        p.kattint(x + 5.0, y);
        utem(&mut p);
        kozel(
            (allapot(&p).2 - elso.2) * ter.szel,
            5.0,
            1.0,
            "az áthelyezett új hely",
        );
        Ok(())
    })
}

#[test]
fn tdd725r_kozepre_es_jobbra_igazitott_felirat_forgatasa_es_a_mentett_sor() -> Result<(), String> {
    for (igazitas, elrendezes) in [(1, 256), (2, 512)] {
        let mut felirat = blokk("Ab\nhosszabb sor", 0.3, 0.3, 36.0);
        felirat.stilus_beallitasa(false, false, false, igazitas, false);
        let m = minta("725r-igazitott", std::slice::from_ref(&felirat))?;
        let (album, ini, fotok) = (m.album.clone(), m.ini.clone(), m.fotok.clone());
        futtat(move || {
            let (mut p, ter) = nyit(&album, &fotok)?;
            utem(&mut p);
            let (w, h) = doboz(&p, &felirat, ter.mag);
            let kozep = (
                ter.bal + 0.3 * ter.szel + w / 2.0,
                ter.felso + 0.3 * ter.mag + h / 2.0,
            );
            forgat(&mut p, kozep, 0.0, 90.0);
            alkalmaz(&mut p)?;

            let tartalom = std::fs::read_to_string(&ini).map_err(|h| h.to_string())?;
            let sor = tartalom
                .lines()
                .find(|sor| sor.starts_with("text="))
                .ok_or("nincs text= sor")?;
            // a sortörés jele (`&#010;`) pontosvesszős: a betűtípus utáni mező
            let geometria: Vec<&str> = sor
                .split_once(";Open Sans;")
                .and_then(|(_, utana)| utana.split(';').next())
                .ok_or("nincs geometria")?
                .split(',')
                .collect();
            let (x, y) = (geometria[0], geometria[1]);
            for ertek in [x, y] {
                let tizedes = ertek.split_once('.').map_or(0, |(_, t)| t.len());
                assert_eq!(tizedes, 6, "hat tizedes: {ertek}");
            }
            assert_eq!(
                sor,
                format!(
                    "text=1;142;15;Ab&#010;hosszabb sor;Open Sans;{x},{y},0.100000,1.570796;\
                     v1,4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,400,\
                     {elrendezes},49152;;"
                )
            );
            // a doboz közepe helyben maradt, igazítástól függetlenül
            let szam = |s: &str| s.parse::<f32>().map_err(|h| h.to_string());
            kozel(
                szam(x)? * ter.szel,
                0.3 * ter.szel + (w + h) / 2.0,
                2.0,
                "x",
            );
            kozel(szam(y)? * ter.mag, 0.3 * ter.mag + (h - w) / 2.0, 2.0, "y");
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn tdd725r_a_tapadas_atmeneti_szogei_egerrel() -> Result<(), String> {
    let m = minta("725r-tapadas", &[blokk("Tapadas", 0.4, 0.3, 36.0)])?;
    let (album, fotok) = (m.album.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, _) = nyit(&album, &fotok)?;
        let kozep = kek_keret(&p.rajzol())?.kozep();
        // messzire húzva a középpont képpontos hibája elenyész
        let tavol = |fok: f32| forgatott_pont(kozep, fok.to_radians(), (200.0, 0.0));
        // A PicasaPy `snap_text_rotation_degrees` értékei.
        for (honnan, nyers, vart) in [(0.0, 20.0, 16.451_613), (16.451_613, 25.0, 28.548_387)] {
            let utvonal = [fogantyu(kozep, honnan), tavol(nyers)];
            huzas_gombbal(&mut p, &utvonal, PointerEventButton::Left);
            kozel(
                allapot(&p).4.to_degrees(),
                vart,
                0.8,
                "tapadás az átmenetben",
            );
        }
        Ok(())
    })
}

#[test]
fn tdd725r_ures_szoveg_a_picasapy_kepehez_merve() -> Result<(), String> {
    let mappa = crate::kepernyokep::racs_tesztek::TesztMappa::uj("725r-meres")?;
    let album = mappa.0.join("album");
    let ki = mappa.0.clone();
    let kep = RgbImage::from_pixel(320, 240, Rgb([70, 110, 160]));
    let foto = foto_iras(&album.join("kep-0.png"), &kep, ImageFormat::Png)?;
    let felirat = blokk("Forgatás", 0.5, 0.35, 48.0);
    std::fs::write(
        album.join(".picasa.ini"),
        format!("[kep-0.png]\ntext={}\ntextactive=1\n", sorosit(&[felirat])),
    )
    .map_err(|h| h.to_string())?;
    futtat(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        utem(&mut p);
        // a kivágás a beírt szöveg keretének közepéhez igazodik, mint a mércén
        let keret = kek_keret(&p.rajzol())?;
        let kozep = (
            (2 * keret.bal as u32 + keret.szel as u32 - 1) / 2,
            (2 * keret.felso as u32 + keret.mag as u32 - 1) / 2,
        );
        for _ in 0..8 {
            p.billentyu(Key::Backspace);
        }
        utem(&mut p);
        let kep = p.rajzol();
        let mernivalo = ("picasapy-szoveg-forgatas/ures-0.png", 340, 180);
        let egesz = (-170, -90, 340, 180);
        let egesz = merj(&kep, kozep, mernivalo, egesz, &ki, "szoveg-ures-0fok")?;
        assert!(egesz, "az üres felirat környéke 5% fölött tér el");
        // A kivágás a PicasaPy üres feliratán látható fogantyút és rövid szárát fedi.
        let gomb = (-50, -10, 20, 20);
        let jo = merj(&kep, kozep, mernivalo, gomb, &ki, "szoveg-ures-fogantyu")?;

        // Rontás-kontroll: ugyanez a felület úgy, mintha a fogantyú hiányozna.
        let mut fogantyu_nelkul = kep.clone();
        let (dx, dy, szel, mag) = gomb;
        let (x, y) = (kozep.0 as i32 + dx, kozep.1 as i32 + dy);
        let hatter = *kep.get_pixel((kozep.0 as i32 - 20) as u32, kozep.1);
        for yy in y..y + mag as i32 {
            for xx in x..x + szel as i32 {
                fogantyu_nelkul.put_pixel(xx as u32, yy as u32, hatter);
            }
        }
        let hiba = ki.join("szoveg-ures-fogantyu-nelkul.png");
        image::imageops::crop_imm(&fogantyu_nelkul, x as u32, y as u32, szel, mag)
            .to_image()
            .save(&hiba)
            .map_err(|h| h.to_string())?;
        let picasapy = image::open(crate::kepernyokep::picasapy_referencia_fajl(mernivalo.0)?)
            .map_err(|h| h.to_string())?
            .to_rgb8();
        let ref_x = (mernivalo.1 as i32 / 2 + dx) as u32;
        let ref_y = (mernivalo.2 as i32 / 2 + dy) as u32;
        let ref_crop = ki.join("szoveg-ures-fogantyu-nelkul-picasapy.png");
        image::imageops::crop_imm(&picasapy, ref_x, ref_y, szel, mag)
            .to_image()
            .save(&ref_crop)
            .map_err(|h| h.to_string())?;
        let ellenproba = crate::kepernyokep::png_osszevetese(&hiba, &ref_crop, 64)?;
        let sor = format!(
            "ELLENPROBA: szoveg-ures-fogantyu-nelkul terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
            ellenproba.eltero_pixel, ellenproba.osszes_pixel
        );
        std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes())
            .map_err(|h| h.to_string())?;
        assert!(jo, "a fogantyú képe 5% fölött tér el");
        assert!(
            ellenproba.eltero_pixel * 20 > ellenproba.osszes_pixel,
            "a fogantyú hiányát a szűk kivágásnak el kell kapnia: {}/{}",
            ellenproba.eltero_pixel,
            ellenproba.osszes_pixel
        );
        Ok(())
    })
}

#[test]
fn tdd725r_allo_keretsav_jobb_gombbal_nem_mozgat() -> Result<(), String> {
    let m = minta(
        "725r-keretsav-jobb",
        &[blokk("Allo felirat", 0.4, 0.3, 36.0)],
    )?;
    let (album, fotok) = (m.album.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, _) = nyit(&album, &fotok)?;
        utem(&mut p);
        let keret = kek_keret(&p.rajzol())?;
        let sav = (keret.bal + 20.0, keret.felso + 2.0);
        let elotte = allapot(&p);
        huzas_gombbal(
            &mut p,
            &[sav, (sav.0 + 60.0, sav.1 + 40.0)],
            PointerEventButton::Right,
        );
        assert_eq!(allapot(&p), elotte, "a jobb gomb nem mozgat a keretsávról");
        huzas_gombbal(
            &mut p,
            &[sav, (sav.0 + 60.0, sav.1 + 40.0)],
            PointerEventButton::Left,
        );
        assert!(
            allapot(&p).2 > elotte.2 + 0.05,
            "a bal gomb mozgat a keretsávról"
        );
        Ok(())
    })
}

#[test]
fn tdd725r_keretsavrol_harom_pixel_alatti_mozdulas_kijeloli_a_feliratot() -> Result<(), String> {
    let elso = blokk("Elso", 0.3, 0.3, 36.0);
    let m = minta("725r-keretsav-kattintas", std::slice::from_ref(&elso))?;
    let (album, fotok) = (m.album.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, _) = nyit(&album, &fotok)?;
        utem(&mut p);
        assert_eq!(allapot(&p).0, "Elso");
        let ter = befoglalo(&p.rajzol(), |x, _, c| x > 280 && c == HATTER)?;
        let (_, h) = doboz(&p, &elso, ter.mag);
        // A keretsávról 2 képpontot az üres képre csúszó kattintás nem kezd új feliratot.
        let elotte = allapot(&p);
        let savon = (
            ter.bal + 0.3 * ter.szel - 5.0,
            ter.felso + 0.3 * ter.mag + h / 2.0,
        );
        let kivul = (savon.0 - 2.0, savon.1);
        huzas_gombbal(&mut p, &[savon, kivul], PointerEventButton::Left);
        utem(&mut p);
        assert_eq!(allapot(&p), elotte, "a keretsávról kicsúszó kattintás");
        let masik = blokk("Masik", 0.3, 0.3 + f64::from((h + 12.0) / ter.mag), 36.0);
        kulso_ini_ujratoltes(&mut p, &album, &fotok, &[elso.clone(), masik])?;
        for magassag in [675, 680, 685] {
            let ter = ablakmagassagot_allit(&mut p, magassag)?;
            let (w, h) = doboz(&p, &elso, ter.mag);
            if allapot(&p).0 != "Elso" {
                p.kattint(
                    ter.bal + 0.3 * ter.szel + w / 2.0,
                    ter.felso + 0.3 * ter.mag + h / 2.0,
                );
                utem(&mut p);
                assert_eq!(allapot(&p).0, "Elso", "az első felirat ismét kijelölhető");
            }
            let kezdo = (
                ter.bal + 0.3 * ter.szel + w / 2.0,
                ter.felso + 0.3 * ter.mag + h + 5.0,
            );
            let vege = (kezdo.0, kezdo.1 + 2.0);
            huzas_gombbal(&mut p, &[kezdo, vege], PointerEventButton::Left);
            assert_eq!(
                allapot(&p).0,
                "Masik",
                "elengedéskor az aktuális találat jelölődik {magassag}px-nél"
            );
            assert!(allapot(&p).1, "az egérkurzor alatti felirat kijelölt marad");
        }
        Ok(())
    })
}

#[test]
fn tdd725r_fajlfigyelos_ujraolvasas_utan_az_ikerfeliratok_kulon_maradnak() -> Result<(), String> {
    let iker = blokk("Iker", 0.3, 0.3, 36.0);
    let m = minta("725r-iker-figyelo", &[iker.clone(), iker.clone()])?;
    let (album, ini, fotok) = (m.album.clone(), m.ini.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, ter) = nyit(&album, &fotok)?;
        utem(&mut p);
        let (w, h) = doboz(&p, &iker, ter.mag);
        let bal_felso = (ter.bal + 0.3 * ter.szel, ter.felso + 0.3 * ter.mag);
        let kozep = (bal_felso.0 + w / 2.0, bal_felso.1 + h / 2.0);
        forgat(&mut p, kozep, 0.0, 90.0);
        let (elso_x, elso_y, elso_szog) = (allapot(&p).2, allapot(&p).3, allapot(&p).4);

        // Az eltérő ablakmagasság mellett is a doboz tényleges geometriájából vesszük a pontot.
        let ter = ablakmagassagot_allit(&mut p, 675)?;
        let (w, h) = doboz(&p, &iker, ter.mag);
        let bal_felso = (ter.bal + 0.3 * ter.szel, ter.felso + 0.3 * ter.mag);
        // A második példány az eredeti helyén maradt; a forgatott első szövegmezőjén kívül jelöljük ki.
        let elerheto = (bal_felso.0 + w - 4.0, bal_felso.1 + h / 2.0);
        p.kattint(elerheto.0, elerheto.1);
        utem(&mut p);
        assert_eq!(allapot(&p).0, "Iker");
        assert_eq!(
            allapot(&p).4,
            0.0,
            "a második példány szöge eredetileg nulla"
        );
        let start = (bal_felso.0 + 14.0, bal_felso.1 - 4.0);
        huzas_gombbal(
            &mut p,
            &[start, (start.0 + 50.0, start.1 + 20.0)],
            PointerEventButton::Left,
        );
        let (masodik_x, masodik_y) = (allapot(&p).2, allapot(&p).3);
        assert!(
            masodik_x > 0.3 && masodik_y > 0.3,
            "a második felirat elmozdult"
        );
        // Az első iker visszajelölése félreteszi a második mozgatását: az újraolvasáskor a
        // kijelölt első és a félretett második külön útvonalon keresi meg a saját blokkját.
        let ter = ablakmagassagot_allit(&mut p, 685)?;
        let (w, h) = doboz(&p, &iker, ter.mag);
        let elso_kozep = forgatott_pont(sarok(ter, elso_x, elso_y), elso_szog, (w / 2.0, h / 2.0));
        p.kattint(elso_kozep.0, elso_kozep.1);
        utem(&mut p);
        kozel(allapot(&p).4, elso_szog, 1e-4, "visszajelölt első iker");

        // Külső ini-szerkesztés: egy új, eltérő blokk kerül az ikerpár elé.
        let uj = blokk("X", 0.8, 0.75, 30.0);
        kulso_ini_ujratoltes(&mut p, &album, &fotok, &[uj, iker.clone(), iker.clone()])?;
        assert_eq!(allapot(&p).0, "Iker", "a kijelölt első példány megmarad");
        alkalmaz(&mut p)?;

        let mentett = ini_blokkok(&ini)?;
        assert_eq!(mentett.len(), 3);
        assert_eq!(mentett[0].tartalom, "X");
        assert_eq!(mentett[1].tartalom, "Iker");
        assert_eq!(mentett[2].tartalom, "Iker");
        kozel(mentett[1].x as f32, elso_x, 1e-5, "az első iker x");
        kozel(mentett[1].y as f32, elso_y, 1e-5, "az első iker y");
        kozel(
            mentett[1].forgatas as f32,
            elso_szog,
            1e-5,
            "az első iker szöge",
        );
        kozel(mentett[2].x as f32, masodik_x, 1e-5, "a második iker x");
        kozel(mentett[2].y as f32, masodik_y, 1e-5, "a második iker y");
        Ok(())
    })
}
