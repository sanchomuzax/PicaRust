//! A képernyőkép-mód és a PNG-összevető tesztjei.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use image::{ImageFormat, Rgb, RgbImage};

use super::*;

static TESZT_SORSZAM: AtomicUsize = AtomicUsize::new(0);

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let sorszam = TESZT_SORSZAM.fetch_add(1, Ordering::Relaxed);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!(
                "picarust-kk-{nev}-{}-{sorszam}",
                std::process::id()
            ));
        if gyoker.exists() {
            std::fs::remove_dir_all(&gyoker).map_err(|h| h.to_string())?;
        }
        std::fs::create_dir_all(&gyoker).map_err(|h| h.to_string())?;
        Ok(Self(gyoker))
    }
}

impl std::ops::Deref for TesztMappa {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn teszt_kepet_ir(ut: &Path, szel: u32, mag: u32, szin: Rgb<u8>) -> Result<(), String> {
    if let Some(szulo) = ut.parent() {
        std::fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
    }
    RgbImage::from_pixel(szel, mag, szin)
        .save_with_format(ut, ImageFormat::Png)
        .map_err(|h| h.to_string())
}

fn keszit_kulon_szalon(cel: KepernyokepCel) -> Result<(), String> {
    std::thread::spawn(move || keszit(&cel))
        .join()
        .map_err(|_| "a képernyőkép-készítő tesztszál pánikolt".to_string())?
}

fn futtat_kulon_szalon(beallitas: Beallitas, cel: KepernyokepBeallitas) -> Result<(), String> {
    std::thread::spawn(move || futtat(&beallitas, &cel))
        .join()
        .map_err(|_| "a képernyőkép-futtató tesztszál pánikolt".to_string())?
}

fn tartomanyban_van_hatter_es_rajz(
    kep: &RgbImage,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    hatter: Rgb<u8>,
) -> bool {
    let mut van_hatter = false;
    let mut van_mas = false;
    for y in y0..y1 {
        for x in x0..x1 {
            if *kep.get_pixel(x, y) == hatter {
                van_hatter = true;
            } else {
                van_mas = true;
            }
            if van_hatter && van_mas {
                return true;
            }
        }
    }
    false
}

#[test]
fn a_kepernyokep_nem_ures_a_mappalista_es_a_racs_terulete_rajzolt() -> Result<(), String> {
    let alap = TesztMappa::uj("foablak")?;
    let keptar = alap.join("keptar");
    let gyorstar = alap.join("gyorstar");
    let kimenet = alap.join("ki").join("ablak.png");
    teszt_kepet_ir(
        &keptar.join("album-1/elso.png"),
        200,
        150,
        Rgb([220, 40, 40]),
    )?;
    teszt_kepet_ir(
        &keptar.join("album-2/masodik.png"),
        200,
        150,
        Rgb([30, 120, 220]),
    )?;
    crate::athelyezes::tesztek::datumozas_utvonal_szerint(&keptar)?;

    keszit_kulon_szalon(KepernyokepCel {
        gyoker: keptar,
        gyorstar,
        kimenet: kimenet.clone(),
        szelesseg: 1280,
        magassag: 800,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: "none".to_string(),
    })?;

    assert!(kimenet.is_file(), "a kimeneti PNG nem jött létre");
    let kep = image::open(&kimenet)
        .map_err(|h| format!("a kimeneti PNG nem nyitható meg: {h}"))?
        .into_rgb8();
    assert_eq!(kep.dimensions(), (1280, 800));

    // A 240 px-es mappalista az eszköztár alatt kezdődik, és a 105 px-es tálca fölött ér véget.
    assert!(
        tartomanyban_van_hatter_es_rajz(&kep, 0, 64, 240, 800 - 105, Rgb([243, 243, 243])),
        "a mappalista területe üres vagy rajzolatlan maradt"
    );

    // A 105 px-es fejléc a fehér kártyán rajzolódik ki.
    assert!(
        tartomanyban_van_hatter_es_rajz(&kep, 272, 90, 1274, 195, Rgb([255, 255, 255])),
        "a rács fejléc-területe üres vagy rajzolatlan maradt"
    );

    // A bélyegkép helyét a 722 px-es névleges rácsszélességből és a cella geometriájából számítjuk.
    let racs_szel = 1280.0 - 278.0;
    let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0) as u32;
    let kep_bal = 272 + (cella_szel - 144) / 2;
    let kep_felso = 90 + crate::elrendezes::FEJLEC_MAGASSAG as u32 + 9 + 18;
    let van_piros_belyegkep = (kep_felso + 3..kep_felso + 108 - 3).any(|y| {
        (kep_bal + 3..kep_bal + 144 - 3).any(|x| {
            let Rgb([r, g, b]) = *kep.get_pixel(x, y);
            r > 180 && g < 80 && b < 80
        })
    });
    assert!(
        van_piros_belyegkep,
        "a rács első cellájában nem jelent meg a generált kép bélyegképe"
    );

    // A tálca tetején a 14 px-es állapotsor a PicasaPy kékjét (#568fb7) használja.
    assert!(
        tartomanyban_van_hatter_es_rajz(&kep, 0, 800 - 105, 1280, 800 - 91, Rgb([86, 143, 183])),
        "az állapotsor üres vagy rajzolatlan maradt"
    );
    Ok(())
}

#[test]
fn a_kepernyokep_allapottal_aktiv_mappaval_es_nezovel_is_mukodik() -> Result<(), String> {
    let alap = TesztMappa::uj("allapot")?;
    let keptar = alap.join("keptar");
    let gyorstar = alap.join("gyorstar");
    let kimenet_mappa = alap.join("kivalasztott.png");
    let kimenet_nezo = alap.join("nezo.png");
    // Álló kép, hogy a 1000x680-as nézőben kétoldalt látszódjon a #202020 háttérsáv.
    teszt_kepet_ir(&keptar.join("elso/a.png"), 120, 180, Rgb([20, 180, 70]))?;

    keszit_kulon_szalon(KepernyokepCel {
        gyoker: keptar.clone(),
        gyorstar: gyorstar.clone(),
        kimenet: kimenet_mappa.clone(),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: Some(0),
        allapot: Some("Teszt allapotsor".to_string()),
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: "none".to_string(),
    })?;
    let mappas = image::open(&kimenet_mappa)
        .map_err(|h| h.to_string())?
        .into_rgb8();
    assert_eq!(mappas.dimensions(), (1000, 680));
    // A mappasor az eszköztár, az Albumok szakasz (benne az üres albumlista 40 képpontos
    // súgósorával, #967), a Projektek és a Mappák fejléc alatt kezdődik.
    assert_eq!(*mappas.get_pixel(5, 224), Rgb([37, 100, 139]));

    keszit_kulon_szalon(KepernyokepCel {
        gyoker: keptar,
        gyorstar,
        kimenet: kimenet_nezo.clone(),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: Some(0),
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: "none".to_string(),
    })?;
    let nezos = image::open(&kimenet_nezo)
        .map_err(|h| h.to_string())?
        .into_rgb8();
    // A szerkesztőpanel bal felső része a #e2e2e2 hátteret rajzolja.
    assert_eq!(*nezos.get_pixel(5, 50), Rgb([226, 226, 226]));
    let Rgb([r, g, b]) = *nezos.get_pixel(500, 340);
    assert!(
        g > 150 && r < 60 && b < 100,
        "a néző közepén nem a megnyitott kép látszik: ({r}, {g}, {b})"
    );
    Ok(())
}

#[test]
fn a_kepernyokep_parancssori_feliratmodja_felulirja_a_taroltat() -> Result<(), String> {
    let alap = TesztMappa::uj("felirat-mod-kapcsolo")?;
    let keptar = alap.join("keptar");
    let gyorstar = alap.join("gyorstar");
    let none_kimenet = alap.join("none.png");
    let filename_kimenet = alap.join("filename.png");
    for index in 0..5 {
        let szin = if index == 4 {
            Rgb([20, 180, 70])
        } else {
            Rgb([220, 40, 40])
        };
        teszt_kepet_ir(&keptar.join(format!("album/{index}.png")), 120, 120, szin)?;
    }
    std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    std::fs::write(
        gyorstar.join(crate::beallitas_tar::BEALLITAS_FAJL),
        "view/thumbCaption=tags\n",
    )
    .map_err(|h| h.to_string())?;

    let masodik_sor_kezdete = |kimenet: &Path, mod_ertek: &str| -> Result<u32, String> {
        let beallitas = Beallitas::ertelmez(
            [
                "--kepernyokep",
                kimenet.to_str().ok_or("érvénytelen kimeneti útvonal")?,
                "--meret",
                "1000x800",
                "--kepek",
                keptar.to_str().ok_or("érvénytelen képtárútvonal")?,
                "--gyorstar",
                gyorstar.to_str().ok_or("érvénytelen gyorsítótárútvonal")?,
                "--felirat-mod",
                mod_ertek,
            ]
            .into_iter()
            .map(str::to_string),
        )?;
        let cel = beallitas
            .kepernyokep
            .clone()
            .ok_or("hiányzik a képernyőkép-beállítás")?;
        futtat_kulon_szalon(beallitas, cel)?;
        let kep = image::open(kimenet).map_err(|h| h.to_string())?.into_rgb8();
        (0..kep.height())
            .find(|&y| (0..kep.width()).any(|x| *kep.get_pixel(x, y) == Rgb([20, 180, 70])))
            .ok_or_else(|| "a második sor zöld tesztképe nem látszik".to_string())
    };

    let none_sor = masodik_sor_kezdete(&none_kimenet, "none")?;
    let filename_sor = masodik_sor_kezdete(&filename_kimenet, "filename")?;
    assert!(
        filename_sor > none_sor,
        "a kapcsoló módja a tárolt tags érték maradt"
    );
    Ok(())
}

#[test]
fn ures_keptarral_a_foablak_es_az_ures_uzenet_is_kirajzolodik() -> Result<(), String> {
    let alap = TesztMappa::uj("ures")?;
    let keptar = alap.join("ures-keptar");
    std::fs::create_dir_all(&keptar).map_err(|h| h.to_string())?;
    let kimenet = alap.join("ures.png");

    keszit_kulon_szalon(KepernyokepCel {
        gyoker: keptar,
        gyorstar: alap.join("gyorstar"),
        kimenet: kimenet.clone(),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: "none".to_string(),
    })?;

    let kep = image::open(&kimenet)
        .map_err(|h| h.to_string())?
        .into_rgb8();
    assert_eq!(kep.dimensions(), (1000, 680));
    assert!(
        tartomanyban_van_hatter_es_rajz(&kep, 250, 200, 980, 500, Rgb([255, 255, 255])),
        "üres képtárnál a rács közepén az üres üzenet nem jelent meg"
    );
    Ok(())
}

#[test]
fn a_kepernyokep_hibat_ad_ervenytelen_kijelolt_indexre() -> Result<(), String> {
    let alap = TesztMappa::uj("hibas-kijelolt")?;
    let keptar = alap.join("ures-keptar");
    std::fs::create_dir_all(&keptar).map_err(|hiba| hiba.to_string())?;

    let eredmeny = keszit_kulon_szalon(KepernyokepCel {
        gyoker: keptar,
        gyorstar: alap.join("gyorstar"),
        kimenet: alap.join("hibas.png"),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: Some(0),
        cella_meret: 144,
        felirat_mod: "none".to_string(),
    });

    let hiba = match eredmeny {
        Err(hiba) => hiba,
        Ok(()) => return Err("az üres képtárban nincs 0. kijelölt kép".to_string()),
    };
    assert!(
        hiba.contains("--kijelolt"),
        "nem a kapcsolót nevezi meg: {hiba}"
    );
    Ok(())
}

#[test]
fn futtat_parancssori_beallitassal_pngt_ir() -> Result<(), String> {
    let alap = TesztMappa::uj("cli")?;
    let keptar = alap.join("keptar");
    let gyorstar = alap.join("gyorstar");
    let kimenet = alap.join("cli.png");
    teszt_kepet_ir(&keptar.join("mappa/kep.png"), 120, 120, Rgb([40, 80, 210]))?;

    let b = Beallitas::ertelmez(
        [
            "--kepernyokep",
            kimenet.to_str().ok_or("érvénytelen útvonal")?,
            "--meret",
            "800x600",
            "--kepek",
            keptar.to_str().ok_or("érvénytelen útvonal")?,
            "--gyorstar",
            gyorstar.to_str().ok_or("érvénytelen útvonal")?,
        ]
        .into_iter()
        .map(str::to_string),
    )?;
    let cel = b
        .kepernyokep
        .clone()
        .ok_or_else(|| "hiányzik a kepernyokep beállítás".to_string())?;
    futtat_kulon_szalon(b, cel)?;

    let kep = image::open(&kimenet)
        .map_err(|h| h.to_string())?
        .into_rgb8();
    assert_eq!(kep.dimensions(), (800, 600));
    Ok(())
}

#[test]
fn az_osszeveto_azonos_kepre_nulla_eltolt_kepre_nem_nulla_elterest_ad() -> Result<(), String> {
    let alap = TesztMappa::uj("osszevet")?;
    let ut_a = alap.join("a.png");
    let ut_b = alap.join("b.png");

    let mut kep_a = RgbImage::from_pixel(32, 32, Rgb([255, 255, 255]));
    let mut kep_b = RgbImage::from_pixel(32, 32, Rgb([255, 255, 255]));
    for y in 4..12 {
        for x in 4..12 {
            kep_a.put_pixel(x, y, Rgb([10, 20, 200]));
            kep_b.put_pixel(x + 2, y, Rgb([10, 20, 200]));
        }
    }
    kep_a
        .save_with_format(&ut_a, ImageFormat::Png)
        .map_err(|h| h.to_string())?;
    kep_b
        .save_with_format(&ut_b, ImageFormat::Png)
        .map_err(|h| h.to_string())?;

    let azonos = png_osszevetese(&ut_a, &ut_a, 0)?;
    assert_eq!(azonos.eltero_pixel, 0);
    assert_eq!(azonos.max_csatorna_kulonbseg, 0);
    assert_eq!(azonos.eltero_arany(), 0.0);
    assert!(azonos.egyezik(0.0));

    let eltolt = png_osszevetese(&ut_a, &ut_b, 0)?;
    assert!(
        eltolt.eltero_pixel > 0,
        "az eltolt képen kell eltérés legyen"
    );
    assert!(eltolt.eltero_arany() > 0.0);
    assert!(!eltolt.egyezik(0.0));
    Ok(())
}

#[test]
fn az_osszeveto_kuszobok_es_meretelteres_kezelese() -> Result<(), String> {
    let elso = RgbImage::from_pixel(10, 10, Rgb([100, 100, 100]));
    let mut masodik = RgbImage::from_pixel(10, 10, Rgb([100, 100, 100]));
    // 10 képpontból 100-ból (10%) 3 egységgel tér el.
    for x in 0..10 {
        masodik.put_pixel(x, 0, Rgb([103, 100, 100]));
    }

    let szigoru = kepek_osszevetese(&elso, &masodik, 2)?;
    assert_eq!(szigoru.eltero_pixel, 10);
    assert_eq!(szigoru.max_csatorna_kulonbseg, 3);
    assert!(szigoru.egyezik(0.10));
    assert!(!szigoru.egyezik(0.09));

    let engedo = kepek_osszevetese(&elso, &masodik, 3)?;
    assert_eq!(engedo.eltero_pixel, 0);
    assert_eq!(engedo.max_csatorna_kulonbseg, 3);
    assert!(engedo.egyezik(0.0));

    let mas_meret = RgbImage::from_pixel(12, 10, Rgb([100, 100, 100]));
    assert!(kepek_osszevetese(&elso, &mas_meret, 0).is_err());
    Ok(())
}

/// A képpont a várt szín közelében van (a bélyegkép JPEG-gyorstáron át érkezik).
fn kozel(kep: &RgbImage, x: u32, y: u32, szin: Rgb<u8>) -> bool {
    let kapott = kep.get_pixel(x, y).0;
    kapott.iter().zip(szin.0).all(|(&a, b)| a.abs_diff(b) <= 12)
}

/// A fa első sorának teteje: a 29 képpontos menüsor, a 35 képpontos eszköztár, az Albumok szakasz
/// (fejléc, az üres albumlista 40 képpontos súgósora (#967), és a friss mintán a "Legutóbb
/// frissítve" meg a "Csillagozott képek" sor), a Projektek (#738) és a Mappák fejléce (#362).
const FA_TETEJE: u32 = 29 + 35 + 4 * 22 + 22 + 40;

/// Van-e az oldalsáv `sor`-adik sorában, az `x0` oszloptól, a háttértől eltérő képpont.
fn sorban_van_rajz(kep: &RgbImage, sor: u32, x0: u32) -> bool {
    let teto = FA_TETEJE + 22 * sor;
    (teto..teto + 22).any(|y| (x0..220).any(|x| *kep.get_pixel(x, y) != Rgb([243, 243, 243])))
}

#[test]
fn a_teljes_fa_kepernyokep_megjeleniti_a_fat_es_a_boritokat() -> Result<(), String> {
    const MAPPAIKON: Rgb<u8> = Rgb([157, 192, 224]);
    const TEL: Rgb<u8> = Rgb([70, 110, 160]);
    const ALMA: Rgb<u8> = Rgb([170, 60, 50]);
    const ZETA: Rgb<u8> = Rgb([190, 150, 40]);
    let alap = TesztMappa::uj("teljes-fa")?;
    // Relatív képtárútvonal: így a fa mélysége, és vele a borító helye, nem függ attól, hol a
    // munkafa. A teszt munkakönyvtára a csomag mappája.
    let nev = alap.file_name().ok_or("nincs próbamappanév")?;
    let keptar = Path::new("../../.tmp").join(nev).join("kepek");
    let gyorstar = alap.join("gyorstar");
    let kimenet = alap.join("picarust-fa.png");
    // A `zeta` a rácsban már nem látszik: borítót csak az előre kért borítómunkából kaphat.
    for (mappa, darab, szin) in [
        ("2022 tel", 2, TEL),
        ("alma", 1, ALMA),
        ("nyaralas/balaton", 3, Rgb([60, 140, 90])),
        ("nyaralas/hegyek", 2, Rgb([120, 90, 150])),
        ("zeta", 1, ZETA),
    ] {
        for i in 0..darab {
            let ut = keptar.join(mappa).join(format!("kep-{i}.png"));
            teszt_kepet_ir(&ut, 160, 120, szin)?;
        }
    }
    crate::beallitas_tar::kiir(
        &gyorstar,
        &[
            (
                crate::mappalista_nezet::KULCS_FA_NEZET,
                crate::mappalista_nezet::TaroltErtek::Logikai(true),
            ),
            (
                crate::mappalista_nezet::KULCS_RENDEZES,
                crate::mappalista_nezet::TaroltErtek::Szoveg("name".to_owned()),
            ),
        ],
    )?;

    keszit_kulon_szalon(KepernyokepCel {
        gyoker: keptar,
        gyorstar,
        kimenet: kimenet.clone(),
        szelesseg: 1000,
        // a gép legfeljebb öt rendszermappájával együtt is a képtálca fölött érjen véget a fa
        magassag: 720,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: "none".to_string(),
    })?;
    let kep = image::open(&kimenet)
        .map_err(|h| h.to_string())?
        .into_rgb8();

    // A sorok (mélység, borítószín) a gyökér alatt: a gép rendszermappái, a képtárig vezető
    // öt szint (`..`, `..`, `.tmp`, a próbamappa, `kepek`), majd a négy mappa.
    let rendszer = crate::beallitas_tar::fa_rendszermappak().len();
    let sorok: Vec<(u32, Option<Rgb<u8>>)> = std::iter::repeat_n((1, None), rendszer)
        .chain((1..=5).map(|melyseg| (melyseg, None)))
        .chain([Some(TEL), Some(ALMA), None, Some(ZETA)].map(|borito| (6, borito)))
        .collect();

    assert!(
        sorban_van_rajz(&kep, 0, 0),
        "a gyökérsor nem rajzolódott ki"
    );
    for (sor, &(melyseg, borito)) in (1..).zip(&sorok) {
        let teto = FA_TETEJE + 22 * sor;
        // a fanyíl utáni ikonhely bal széle az `oldalsav.slint` elrendezése szerint
        let ikon = 22 + 17 * melyseg;
        let (x, y, szin) = match borito {
            Some(szin) => (ikon + 10, teto + 11, szin),
            None => (ikon + 6, teto + 12, MAPPAIKON),
        };
        assert!(
            kozel(&kep, x, y, szin),
            "{sor}. sor: az ikon helyén {:?} van {szin:?} helyett",
            kep.get_pixel(x, y)
        );
        assert!(
            sorban_van_rajz(&kep, sor, ikon + 21),
            "{sor}. sor: a mappanév nem rajzolódott ki"
        );
    }
    // a fa után csak az „Egyebek” fejléce áll, a PicasaPy-ban is mindig látszik (#904)
    let utan = u32::try_from(sorok.len() + 1).map_err(|h| h.to_string())?;
    assert!(
        sorban_van_rajz(&kep, utan, 0),
        "hiányzik az Egyebek fejléce"
    );
    assert!(
        !sorban_van_rajz(&kep, utan + 1, 0),
        "a fa a vártnál több sort rajzolt"
    );
    Ok(())
}

#[test]
fn a_keresoszoval_a_racsban_csak_a_talalat_kepe_latszik() -> Result<(), String> {
    let alap = TesztMappa::uj("kereses")?;
    let keptar = alap.join("keptar");
    let kimenet = alap.join("kereses.png");
    teszt_kepet_ir(&keptar.join("album/alma.png"), 200, 150, Rgb([220, 40, 40]))?;
    teszt_kepet_ir(
        &keptar.join("album/korte.png"),
        200,
        150,
        Rgb([20, 180, 70]),
    )?;

    keszit_kulon_szalon(KepernyokepCel {
        gyoker: keptar,
        gyorstar: alap.join("gyorstar"),
        kimenet: kimenet.clone(),
        szelesseg: 1280,
        magassag: 800,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: Some("korte".to_string()),
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: "none".to_string(),
    })?;

    let kep = image::open(&kimenet)
        .map_err(|h| h.to_string())?
        .into_rgb8();
    let van_szin = |szin: fn(u8, u8) -> bool| {
        kep.enumerate_pixels()
            .any(|(x, y, p)| x >= 272 && y >= 195 && szin(p.0[0], p.0[1]))
    };
    assert!(
        van_szin(|r, g| g > 150 && r < 60),
        "a találat bélyegképe nem látszik a rácsban"
    );
    assert!(
        !van_szin(|r, g| r > 180 && g < 80),
        "a nem találat bélyegképe is látszik a rácsban"
    );
    Ok(())
}
