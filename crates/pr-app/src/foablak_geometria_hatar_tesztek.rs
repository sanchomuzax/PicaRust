use super::tesztek::{ablak, alkalmazott_kijelzokkel, kijelzo, mappa, HamisAblak};
use super::*;
use crate::beallitas_tar::BEALLITAS_FAJL;

#[test]
fn kijelzohataron_es_atnyulo_ablaknal_nincs_ugras() {
    let ketto = vec![
        kijelzo((0, 0), (1920, 1080), 1.0),
        kijelzo((1920, 0), (1920, 1080), 1.0),
    ];
    assert_eq!(
        cel_kijelzo((1920, 0), &ketto).map(|k| k.hely),
        Some((1920, 0))
    );
    let mentett = |x, szel| ertelmez(Some(x), Some("100"), Some(szel), Some("800"), Some("false"));
    assert_eq!(
        alkalmazott_kijelzokkel(mentett("1920", "1200"), ketto.clone()),
        ["meretez 1200x800", "helyez 1920,100"]
    );
    assert_eq!(
        cel_kijelzo((1913, 100), &ketto).map(|k| k.hely),
        Some((1920, 0))
    );
    assert_eq!(
        alkalmazott_kijelzokkel(mentett("1913", "1200"), ketto.clone()),
        ["meretez 1200x800", "helyez 1913,100"]
    );
    assert_eq!(
        alkalmazott_kijelzokkel(mentett("1000", "2500"), ketto.clone()),
        ["meretez 2500x800", "helyez 1000,100"]
    );
    assert_eq!(
        alkalmazott_kijelzokkel(mentett("1900", "1200"), ketto),
        ["meretez 1200x800", "helyez 1900,100"]
    );
    let res = vec![
        kijelzo((0, 0), (1920, 1080), 1.0),
        kijelzo((0, 1400), (1920, 1080), 1.0),
    ];
    assert_eq!(
        alkalmazott_kijelzokkel(
            ertelmez(
                Some("100"),
                Some("1200"),
                Some("1200"),
                Some("800"),
                Some("false")
            ),
            res
        ),
        ["meretez 1200x800", "helyez 100,1032"]
    );
    let bal = vec![
        kijelzo((-3840, 0), (3840, 2160), 2.0),
        kijelzo((0, 0), (1920, 1080), 1.0),
    ];
    assert_eq!(cel_kijelzo((0, 0), &bal).map(|k| k.hely), Some((0, 0)));
    assert_eq!(
        alkalmazott_kijelzokkel(
            ertelmez(
                Some("0"),
                Some("0"),
                Some("1100"),
                Some("760"),
                Some("false")
            ),
            bal
        ),
        ["meretez 1100x760", "helyez 0,0"]
    );
}

#[test]
fn a_kesoi_teruletvalasz_csak_kivul_eso_helyet_igazit() {
    let mut egy = kijelzo((0, 0), (1920, 1080), 1.0);
    egy.hasznalhato = Some((0, 0, 1920, 1040));
    let eset = |hely: (i32, i32), mentett: Mentett, nagyra: bool, alkalmazott: (i32, i32)| {
        let ablak = HamisAblak {
            hely: Some(hely),
            kijelzok: vec![egy],
            nagyra_nyitott: nagyra,
            ..ablak()
        };
        kesoi_igazitas(
            &ablak,
            mentett,
            LEGKISEBB_ABLAK,
            &ablak.kijelzok.clone(),
            Some(alkalmazott),
        );
        ablak.hivasok.into_inner()
    };
    let bent = ertelmez(
        Some("100"),
        Some("50"),
        Some("1200"),
        Some("800"),
        Some("false"),
    );
    assert_eq!(
        eset((100, 50), bent, false, (100, 50)),
        Vec::<String>::new()
    );
    let kint = ertelmez(
        Some("100"),
        Some("1020"),
        Some("1200"),
        Some("1060"),
        Some("false"),
    );
    assert_eq!(
        eset((100, 1020), kint, false, (100, 1020)),
        ["meretez 1200x1040", "helyez 100,992"]
    );
    assert_eq!(
        eset((100, 1020), kint, true, (100, 1020)),
        Vec::<String>::new()
    );
    assert_eq!(
        eset((300, 50), kint, false, (100, 1020)),
        Vec::<String>::new()
    );
}

#[test]
fn a_regi_logikai_helykulcs_atalakulva_all_vissza() -> Result<(), String> {
    let gyorstar = mappa("regikulcs")?;
    std::fs::write(
        gyorstar.join(BEALLITAS_FAJL),
        "window/x=600\nwindow/y=300\nwindow/width=1280\nwindow/height=720\nwindow/maximized=false\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    let mentett = olvas(&gyorstar);
    let _ = std::fs::remove_dir_all(&gyorstar);
    assert_eq!(mentett.regi_hely, Some((600, 300)));
    let kijelzok = vec![kijelzo((0, 0), (3840, 2160), 2.0)];
    assert_eq!(
        alkalmazott_kijelzokkel(mentett, kijelzok),
        ["meretez 1280x720", "helyez 1200,600"]
    );
    assert_eq!(helye(mentett, &[]), None);
    Ok(())
}
