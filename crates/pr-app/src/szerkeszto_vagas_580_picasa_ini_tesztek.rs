//! A régi Picasa.ini-ből számított vágójavaslat valódi felületi próbája.

use super::*;

fn proba_picasa_ini_elott() -> Result<
    (
        VagasProba,
        crate::kepernyokep::racs_tesztek::TesztMappa,
        Vec<Foto>,
    ),
    String,
> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("580-picasa-ini-fallback-only")
        .map_err(|hiba| hiba.to_string())?;
    let album = alap.0.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let ut = album.join("kep-0.png");
    RgbImage::from_fn(320, 240, |x, y| {
        Rgb([((x * 3) % 255) as u8, ((y * 5) % 255) as u8, 70])
    })
    .save(&ut)
    .map_err(|hiba| hiba.to_string())?;
    std::fs::write(
        album.join("Picasa.ini"),
        "[kep-0.png]\nfaces=rect64(2000200060008000)\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    let meret = std::fs::metadata(&ut)
        .map_err(|hiba| hiba.to_string())?
        .len();
    let fotok = vec![Foto {
        ut,
        meret,
        mtime_ns: 1,
    }];
    let mut p = VagasProba::uj_iroval(&album, &fotok, 888, 636, None)?;
    p.kezelo.nyiss_nezot(&p.app, 0);
    p.varj("az első kép betöltődött", |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    Ok((p, alap, fotok))
}

#[test]
fn tdd580_picasa_ini_tartalek_arcai_a_valodi_vagas_javaslatba_kerulnek() -> Result<(), String> {
    let (mut p, alap, fotok) = proba_picasa_ini_elott()?;
    let album = alap.0.join("album");
    let rejtett_ini = album.join(".picasa.ini");
    let regi_ini = album.join("Picasa.ini");
    assert!(regi_ini.is_file(), "a próbában csak a Picasa.ini van jelen");
    assert!(
        !rejtett_ini.exists(),
        "induláskor ne jöjjön létre .picasa.ini"
    );

    vagas_megnyit(&mut p)?;
    assert!(
        !rejtett_ini.exists(),
        "a Vágás megnyitása se hozzon létre .picasa.ini fájlt"
    );
    let faces = crate::szerkeszto_vagas::ini_arcok_olvasasa(&regi_ini, "kep-0.png");
    assert!(!faces.is_empty(), "a Picasa.ini arca beolvasható");
    let foto = &fotok[0];
    let kep = image::open(&foto.ut)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let arc_nelkul = crate::vagas_javaslat::vagas_javaslatok(&kep, &[], 0.0);
    let arccal = crate::vagas_javaslat::vagas_javaslatok(&kep, &faces, 0.0);
    assert!(
        (arccal[0].keret.bal - arc_nelkul[0].keret.bal).abs() > 0.01,
        "a próbaarcnak ténylegesen módosítania kell az első javaslatot"
    );
    let elso = p
        .app
        .global::<VagasAllapot>()
        .get_javaslatok()
        .row_data(0)
        .ok_or("nincs első javaslat")?;
    let vart = arccal[0].keret;
    assert!(
        (elso.bal - vart.bal as f32).abs() < 0.002
            && (elso.felso - vart.felso as f32).abs() < 0.002
            && (elso.szelesseg - (vart.jobb - vart.bal) as f32).abs() < 0.002
            && (elso.magassag - (vart.also - vart.felso) as f32).abs() < 0.002,
        "az első felületi javaslat egyezzen a Picasa.ini arcával számolttal: {elso:?}, várt: {vart:?}"
    );
    assert!(
        (elso.bal - arc_nelkul[0].keret.bal as f32).abs() > 0.01,
        "az első felületi javaslat térjen el az arc nélküli eredménytől"
    );
    assert!(
        !rejtett_ini.exists(),
        "a tartaléknevet használó olvasás ne hozzon létre .picasa.ini fájlt"
    );
    Ok(())
}
