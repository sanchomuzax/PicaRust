//! A forgatógomb tiltását és az arány billentését valódi felületi eseményekkel ellenőrzi.

use super::*;

#[test]
fn tdd580_forgatas_kijeloles_nelkul_tiltott_kijelolessel_billent() -> Result<(), String> {
    let (mut p, _alap, _, _) = proba("580-rotate-empty", 1, false)?;
    vagas_megnyit(&mut p)?;
    for (sorszam, (mag, valtozat)) in [(631, "minusz5"), (636, "alap"), (641, "plusz5")]
        .into_iter()
        .enumerate()
    {
        ablakmagassag_allit(&mut p, mag)?;
        arany_valaszt(&mut p, 11)?;
        assert!(!p.app.global::<VagasAllapot>().get_sel_van());
        meres(
            &mut p,
            &format!("crop-forgatas-gomb-tiltva-{valtozat}"),
            "picasapy-szerkeszto-vagas-alap.png",
            39,
            327,
            98,
            29,
        )?;

        p.kattint(88.0, 341.0);
        let vagas = p.app.global::<VagasAllapot>();
        assert!(
            !vagas.get_arany_forgatva(),
            "kijelölés nélkül a Forgatás maradjon tiltva kötött aránynál ({valtozat})"
        );
        kijelol(&mut p)?;
        let vagas = p.app.global::<VagasAllapot>();
        let arany =
            f64::from(vagas.get_sel_szel()) * 320.0 / (f64::from(vagas.get_sel_mag()) * 240.0);
        assert!(
            !vagas.get_arany_forgatva(),
            "a kijelölés nélküli kattintás után az új kijelölés maradjon fekvő ({valtozat})"
        );
        assert!(
            (arany - 16.0 / 9.0).abs() < 0.04,
            "a Forgatás nélküli új kijelölés fekvő 16:9 legyen: {arany}"
        );

        p.kattint(88.0, 341.0);
        let vagas = p.app.global::<VagasAllapot>();
        let forgatott_arany =
            f64::from(vagas.get_sel_szel()) * 320.0 / (f64::from(vagas.get_sel_mag()) * 240.0);
        assert!(
            vagas.get_arany_forgatva(),
            "kijelölés mellett a Forgatás billentse meg a kiválasztott arányt ({valtozat})"
        );
        assert!(
            (forgatott_arany - 9.0 / 16.0).abs() < 0.04,
            "kijelölt terület Forgatása után álló 9:16 legyen: {forgatott_arany}"
        );
        if sorszam < 2 {
            p.kattint(88.0, 341.0);
            assert!(
                !p.app.global::<VagasAllapot>().get_arany_forgatva(),
                "a második forgatás állítsa vissza a fekvő képarányt ({valtozat})"
            );
            p.kattint(140.0, 377.0);
            p.varj(
                "az új ablakmagasság próbája előtt törlődjön a kijelölés",
                |p| !p.app.global::<VagasAllapot>().get_sel_van(),
            )?;
        }
    }
    Ok(())
}
