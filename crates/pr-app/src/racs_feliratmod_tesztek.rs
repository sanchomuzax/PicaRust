use std::io::Write;

use super::*;

#[test]
fn a_racs_kepernyokep_mind_az_ot_feliratmodban_elkeszul() -> Result<(), String> {
    let alap = TesztMappa::uj("ot-mod")?;
    let keptar = alap.0.join("keptar");
    let gyorstar = alap.0.join("gyorstar");
    keptar_ir(&keptar, &gyorstar)?;

    let mut teljesek = Vec::new();
    let mut racsok = Vec::new();
    let mut menualattak = Vec::new();
    for mod_nev in MODOK {
        let teljes = alap.0.join(format!("pr-{mod_nev}.png"));
        let racs = alap.0.join(format!("pr-{mod_nev}-racs.png"));
        let menualatt = alap.0.join(format!("pr-{mod_nev}-menualatt.png"));
        kepernyokep_moddal(&keptar, &gyorstar, &teljes, mod_nev)?;
        kivag_es_ment(&teljes, &racs, RACS_X, RACS_Y, RACS_SZEL, RACS_MAG)?;
        kivag_es_ment(
            &teljes,
            &menualatt,
            0,
            MENUSOR_MAGAS,
            SZELESSEG,
            MAGASSAG - MENUSOR_MAGAS,
        )?;
        teljesek.push((mod_nev, teljes));
        racsok.push((mod_nev, racs));
        menualattak.push((mod_nev, menualatt));
    }

    let none_racs = &racsok[0].1;
    let filename_racs = &racsok[1].1;
    for &(mod_nev, ref racs) in &racsok[1..] {
        let kulonbseg = png_osszevetese(none_racs, racs, 0)?;
        assert!(
            kulonbseg.eltero_pixel > 0,
            "a {mod_nev} mod kepernyokepe nem tert el a none modtol a racs teruleten"
        );
    }
    for &(mod_nev, ref racs) in &racsok[2..] {
        let kulonbseg = png_osszevetese(filename_racs, racs, 0)?;
        assert!(
            kulonbseg.eltero_pixel > 0,
            "a filename módnak el kell térnie a(z) {mod_nev} módtól, mert fájlnevet rajzol"
        );
    }

    let py_mappa = picasapy_referenciak("PICARUST_PICASAPY_RACS_DIR", "picasapy-racs")?;
    let mut kimenet = std::io::stdout();
    for (idx, mod_nev) in MODOK.iter().enumerate() {
        let fajl = format!("picasapy-{mod_nev}.png");
        let py_teljes = crate::kepernyokep::referencia_mappabol(
            &py_mappa,
            "picasapy-racs",
            &fajl,
            "racs_kep_picasapy.py",
        )?;
        let py_elso_sor = alap.0.join(format!("py-{mod_nev}-elso-belyegsor.png"));
        let pr_elso_sor = alap.0.join(format!("pr-{mod_nev}-elso-belyegsor.png"));
        kivag_es_ment(
            &py_teljes,
            &py_elso_sor,
            ELSO_BELYEGSOR.0,
            ELSO_BELYEGSOR.1,
            ELSO_BELYEGSOR.2,
            ELSO_BELYEGSOR.3,
        )?;
        kivag_es_ment(
            &teljesek[idx].1,
            &pr_elso_sor,
            ELSO_BELYEGSOR.0,
            ELSO_BELYEGSOR.1,
            ELSO_BELYEGSOR.2,
            ELSO_BELYEGSOR.3,
        )?;
        let kepsor_elteres = png_osszevetese(&pr_elso_sor, &py_elso_sor, 64)?;
        assert!(
            kepsor_elteres.egyezik(0.05),
            "a {mod_nev} módban a szöveg nélküli képsor több mint 5%-ban eltér: {}/{}",
            kepsor_elteres.eltero_pixel,
            kepsor_elteres.osszes_pixel
        );
        writeln!(
            kimenet,
            "FELULETHUSEG: {mod_nev}-racs-elso-kepek terulet={},{},{}x{} kuszob=64 eltero={}/{}",
            ELSO_BELYEGSOR.0,
            ELSO_BELYEGSOR.1,
            ELSO_BELYEGSOR.2,
            ELSO_BELYEGSOR.3,
            kepsor_elteres.eltero_pixel,
            kepsor_elteres.osszes_pixel
        )
        .map_err(|hiba| hiba.to_string())?;
        let py_racs = alap.0.join(format!("py-{mod_nev}-racs.png"));
        let py_racs_t = alap.0.join(format!("py-{mod_nev}-racsteljes.png"));
        let py_menu = alap.0.join(format!("py-{mod_nev}-menualatt.png"));
        let py_belso = alap.0.join(format!("py-{mod_nev}-racsbelso.png"));
        let pr_racs_t = alap.0.join(format!("pr-{mod_nev}-racsteljes.png"));
        let pr_belso = alap.0.join(format!("pr-{mod_nev}-racsbelso.png"));
        kivag_es_ment(&py_teljes, &py_racs, RACS_X, RACS_Y, RACS_SZEL, RACS_MAG)?;
        kivag_es_ment(
            &py_teljes,
            &py_racs_t,
            RACS_X,
            RACS_Y,
            RACS_SZEL,
            RACS_TELJES_MAG,
        )?;
        kivag_es_ment(
            &teljesek[idx].1,
            &pr_racs_t,
            RACS_X,
            RACS_Y,
            RACS_SZEL,
            RACS_TELJES_MAG,
        )?;
        kivag_es_ment(
            &py_teljes,
            &py_menu,
            0,
            MENUSOR_MAGAS,
            SZELESSEG,
            MAGASSAG - MENUSOR_MAGAS,
        )?;
        kivag_es_ment(
            &py_teljes,
            &py_belso,
            PY_RACS_X,
            PY_RACS_Y,
            PY_RACS_SZEL,
            PY_RACS_MAG,
        )?;
        // A képrács belseje mindkét képen a PicasaPy (272,90) pontján kezdődik.
        kivag_es_ment(
            &teljesek[idx].1,
            &pr_belso,
            PY_RACS_X,
            PY_RACS_Y,
            PY_RACS_SZEL,
            PY_RACS_MAG,
        )?;
        for kuszob in KUSZOBOK {
            let racs_e = png_osszevetese(&racsok[idx].1, &py_racs, kuszob)?;
            let teljes_e = png_osszevetese(&pr_racs_t, &py_racs_t, kuszob)?;
            let menu_e = png_osszevetese(&menualattak[idx].1, &py_menu, kuszob)?;
            let belso_e = png_osszevetese(&pr_belso, &py_belso, kuszob)?;
            for (terulet, e) in [
                ("racs", &racs_e),
                ("racsteljes", &teljes_e),
                ("menualatt", &menu_e),
                ("racsbelso", &belso_e),
            ] {
                assert!(e.osszes_pixel > 0, "ures osszevetes: {mod_nev} {terulet}");
                // a felülethűségi kapu sorformája (FELULETHUSEG)
                writeln!(
                    kimenet,
                    "FELULETHUSEG: {mod_nev}-{terulet} kuszob={kuszob} eltero={}/{}",
                    e.eltero_pixel, e.osszes_pixel
                )
                .map_err(|hiba| hiba.to_string())?;
            }
        }
    }
    let py_none = crate::kepernyokep::referencia_mappabol(
        &py_mappa,
        "picasapy-racs",
        "picasapy-none.png",
        "racs_kep_picasapy.py",
    )?;
    for magassag in [675, 685] {
        let rust_teljes = alap.0.join(format!("pr-none-{magassag}.png"));
        kepernyokep_moddal_magassaggal(&keptar, &gyorstar, &rust_teljes, "none", magassag)?;
        let rust_sor = alap
            .0
            .join(format!("pr-none-{magassag}-elso-belyegsor.png"));
        let py_sor = alap
            .0
            .join(format!("py-none-{magassag}-elso-belyegsor.png"));
        kivag_es_ment(
            &rust_teljes,
            &rust_sor,
            ELSO_BELYEGSOR.0,
            ELSO_BELYEGSOR.1,
            ELSO_BELYEGSOR.2,
            ELSO_BELYEGSOR.3,
        )?;
        kivag_es_ment(
            &py_none,
            &py_sor,
            ELSO_BELYEGSOR.0,
            ELSO_BELYEGSOR.1,
            ELSO_BELYEGSOR.2,
            ELSO_BELYEGSOR.3,
        )?;
        let elteres = png_osszevetese(&rust_sor, &py_sor, 64)?;
        assert!(
            elteres.egyezik(0.05),
            "a {magassag} px-es ablakmagasságnál a szöveg nélküli képsor több mint 5%-ban eltér: {}/{}",
            elteres.eltero_pixel,
            elteres.osszes_pixel
        );
        writeln!(
            kimenet,
            "FELULETHUSEG: racs-elso-kepek-{magassag} terulet={},{},{}x{} kuszob=64 eltero={}/{}",
            ELSO_BELYEGSOR.0,
            ELSO_BELYEGSOR.1,
            ELSO_BELYEGSOR.2,
            ELSO_BELYEGSOR.3,
            elteres.eltero_pixel,
            elteres.osszes_pixel
        )
        .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}
