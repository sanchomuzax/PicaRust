//! Az Eszközök, Kísérleti almenü engedélyezett másodpéldány-sorának képe a futó PicasaPy-éval
//! (#995), magában és a két szomszéd sorral. A referenciát a
//! `scripts/menusor_masodpeldany_picasapy.py` készíti.

use super::*;

/// A másodpéldány-sor a PicasaPy-képen.
const SOR: Kivagas = Kivagas {
    nev: "masodpeldany-sor",
    x: 511,
    y: 390,
    szelesseg: 242,
    magassag: 29,
    elteres_felso: 2,
    maszk_felso: 750,
};
/// A sor a fölötte (FTP) és az alatta (saját kezelő) lévő sorral.
const SZOMSZEDOKKAL: Kivagas = Kivagas {
    nev: "masodpeldany-szomszedokkal",
    x: 511,
    y: 361,
    szelesseg: 242,
    magassag: 87,
    elteres_felso: 5,
    maszk_felso: 2000,
};

/// A háttér és a festék a PicasaPy-kép adott magasságában: az alsó sor a kék saját tétel.
fn szinek(kiemelt: bool) -> impl Fn(u32, u32) -> ([u8; 3], [u8; 3]) {
    move |_, y| {
        if y >= SOR.y + SOR.magassag {
            (FEHER, KEK)
        } else if kiemelt && y >= SOR.y {
            (KIJELOLES, FEHER)
        } else {
            (FEHER, SZOVEG)
        }
    }
}

/// A sor tömör betűképpontjai a megadott festékszínben. Az élsimítás-maszk a szürke és a
/// hiányzó feliratot is átengedi (a szürke a háttér és a festék keveréke), ezt ez fogja meg.
fn mag(kep: &[Rgb8Pixel], festek: [u8; 3]) -> usize {
    Terulet {
        bal: SOR.x as usize,
        felso: SOR.y as usize,
        jobb: (SOR.x + SOR.szelesseg) as usize,
        also: (SOR.y + SOR.magassag) as usize,
    }
    .darab(kep, festek, MAG_TURES)
}

fn keppontok(kep: &image::RgbImage) -> Vec<Rgb8Pixel> {
    kep.pixels()
        .map(|p| Rgb8Pixel::new(p.0[0], p.0[1], p.0[2]))
        .collect()
}

fn referencia(nev: &str) -> Result<image::RgbImage, String> {
    let ut = crate::kepernyokep::picasapy_referencia_fajl(&format!(
        "picasapy-menusor-masodpeldany/{nev}"
    ))?;
    Ok(image::open(ut)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8())
}

#[test]
fn a_masodpeldany_sor_kepe_egyezik_a_picasapyval() -> Result<(), String> {
    let proba = Proba::uj()?;
    let almenu = referencia("picasapy-almenu.png")?;
    let sorok = kiserleti(&proba)?;
    let sor = proba.keresd(&sorok, "menuToolsDedup")?;
    let tavoli = proba.keresd(&sorok, "menuToolsCompactDatabase")?;
    let magassag = MAGAS as u32;

    // kiemelés nélkül a vizsgált 3 soron: a PicasaPy-képen az időközben engedélyezett
    // Közzététel FTP-n keresztül... (#991) sem kiemelt, ezért az alapértelmezett 0-s kijelölést
    // elvisszük a kivágás alatti sorra, majd az egeret a menün kívülre visszük
    mutass(&proba, &tavoli);
    proba.mutat((SZELES - 100) as f32, 600.0);
    let kep = proba.rajz();
    for kivagas in [&SOR, &SZOMSZEDOKKAL] {
        kivagast_vet_ossze(kivagas, &kep, &almenu, magassag, szinek(false))?;
    }
    for (nev, kep) in [("PicasaPy", &keppontok(&almenu)), ("PicaRust", &kep)] {
        let darab = mag(kep, SZOVEG);
        assert!(
            darab >= MAG_LEGALABB,
            "{nev}: a felirat nem szövegszínű ({darab})"
        );
    }

    let kep = mutass(&proba, &sor);
    assert!(
        mag(&kep, FEHER) >= MAG_LEGALABB,
        "a kiemelt felirat nem fehér"
    );
    let kiemelt = Kivagas {
        nev: "masodpeldany-sor-kiemelt",
        ..SOR
    };
    kivagast_vet_ossze(
        &kiemelt,
        &kep,
        &referencia("picasapy-kiemelt.png")?,
        magassag,
        szinek(true),
    )?;

    // ellenpróba: a letiltott (szürke) sorban nincs szövegszínű betűmag
    let mut tetel = proba.tetel(sor.panel, sor.sor)?;
    tetel.tiltott = true;
    proba
        .app
        .global::<MenuAllapot>()
        .get_panelek()
        .row_data(sor.panel as usize)
        .ok_or("nincs meg a Kísérleti almenü panelje")?
        .tetelek
        .set_row_data(sor.sor as usize, tetel);
    proba.mutat((SZELES - 100) as f32, 600.0);
    let kep = proba.rajz();
    assert_eq!(mag(&kep, SZOVEG), 0, "a szürke sorban szövegszín maradt");
    assert!(
        mag(&kep, SZURKE) >= MAG_LEGALABB,
        "a tiltott sor nem szürke"
    );
    Ok(())
}
