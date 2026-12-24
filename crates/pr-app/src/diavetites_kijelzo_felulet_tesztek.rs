//! A dia kirajzolt képe a valódi vetítőn (#638): a próbák a kirajzolt ablakot nézik.
//!
//! A képek úgy érkeznek, ahogy a háttérszálról szoktak (`kep_erkezett`), a váltás a
//! vetítő saját visszahívásain megy. A PicasaPy-referenciát a
//! `crates/pr-app/tests/diavetites_kep_picasapy.py --foto` készíti (`referencia/README.md`).

use image::imageops::{crop_imm, rotate270, rotate90};
use image::{Rgb, RgbImage};
use slint::Image;

use super::*;
use crate::diavetites_kijelzo::{self, kezdopont};
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl, KepElteres};
use crate::nezo_kijelzo::tesztek::{elteres_arany, finom_minta, kirajzol};
use crate::nezo_kijelzo::{elkeszit, fizikai_doboz};

/// A vetítő háttere; a próbaképeken és a fotón ez a szín nem fordul elő.
const FEKETE: Rgb<u8> = Rgb([0, 0, 0]);
const ABLAK: (u32, u32) = (SZELES as u32, MAGAS as u32);

/// A próbapad három diájának útja (`DiaPad::uj`).
fn dia_utja(sorszam: usize) -> PathBuf {
    PathBuf::from("keptar/nyar").join(format!("kep-{sorszam}.png"))
}

/// A dia teljes felbontású képe megérkezik, ahogy a háttérszálról szokott.
fn kepet_ad(pad: &DiaPad, sorszam: usize, kep: &RgbImage) {
    let (ut, kep) = (dia_utja(sorszam), Pixelek::from(kep.clone()));
    let mut kezelo = pad.kezelo.borrow_mut();
    // Friss próbapadon az első indítás generációja egy.
    kezelo.kep_erkezett(&pad.proba.app, &ut, 1, Some(kep));
}

/// Vetítő a megadott diákkal, az első dián; a képek már az indulás előtt megvannak.
fn vetito(kepek: &[RgbImage]) -> Result<DiaPad, String> {
    let pad = DiaPad::uj(3)?;
    pad.gyors_billentyu("Ctrl+4")?;
    assert!(pad.dia().get_nyitva(), "a vetítés nem indult el");
    for (sorszam, kep) in kepek.iter().enumerate() {
        kepet_ad(&pad, sorszam, kep);
    }
    Ok(pad)
}

/// A kirajzolt ablakon a fekete háttértől eltérő rész: a helye és a képe.
fn festett(pad: &DiaPad) -> Result<((u32, u32), RgbImage), String> {
    let kep = kirajzol(&pad.proba.ablak);
    let szines = |x: u32, y: u32| *kep.get_pixel(x, y) != FEKETE;
    let oszlopok: Vec<u32> = (0..kep.width())
        .filter(|&x| (0..kep.height()).any(|y| szines(x, y)))
        .collect();
    let sorok: Vec<u32> = (0..kep.height())
        .filter(|&y| (0..kep.width()).any(|x| szines(x, y)))
        .collect();
    let (Some(&bal), Some(&jobb)) = (oszlopok.first(), oszlopok.last()) else {
        return Err("a vetítőn nincs kép".to_string());
    };
    let (Some(&fent), Some(&lent)) = (sorok.first(), sorok.last()) else {
        return Err("a vetítőn nincs kép".to_string());
    };
    let kivagas = crop_imm(&kep, bal, fent, jobb - bal + 1, lent - fent + 1).to_image();
    Ok(((bal, fent), kivagas))
}

/// Az ablak fizikai mérete és méretaránya.
fn ablakot_allit(pad: &DiaPad, arany: f32, szel: u32, mag: u32) {
    let ablak = &pad.proba.ablak;
    ablak.dispatch_event(WindowEvent::ScaleFactorChanged {
        scale_factor: arany,
    });
    ablak.set_size(PhysicalSize::new(szel, mag));
}

/// A vetítőn képpontra a várt simított kép áll, a PicasaPy szerinti helyen.
fn ezt_mutatja(pad: &DiaPad, forras: &RgbImage, doboz: (u32, u32)) -> Result<(), String> {
    let (hely, kep) = festett(pad)?;
    let vart = elkeszit(forras, doboz);
    let szazalek = elteres_arany(&kep, &vart) * 100.0;
    let (forras, kapott, vart) = (forras.dimensions(), kep.dimensions(), vart.dimensions());
    if szazalek != 0.0 {
        return Err(format!(
            "{forras:?} a {doboz:?} dobozban: {kapott:?}, a várt {vart:?}, {szazalek:.2}% eltér"
        ));
    }
    let vart_hely = kezdopont(forras, doboz);
    if hely != vart_hely {
        return Err(format!(
            "{forras:?} a {doboz:?} dobozban: a kép helye {hely:?}, a várt {vart_hely:?}"
        ));
    }
    Ok(())
}

#[test]
fn a_dia_a_kepernyo_fizikai_mereteben_kepponthuen_rajzolodik() -> Result<(), String> {
    // fekvő nagy, fekvő kicsi (nagyítva) és álló kép
    let forrasok = [
        finom_minta(2560, 1700),
        finom_minta(300, 200),
        finom_minta(1700, 2560),
    ];
    let pad = vetito(&forrasok[..1])?;
    // a logikai ablak mindhárom aránynál 1000x680
    for (arany, szel, mag) in [
        (1.0_f32, 1000_u32, 680_u32),
        (1.25, 1250, 850),
        (2.0, 2000, 1360),
    ] {
        ablakot_allit(&pad, arany, szel, mag);
        let doboz = fizikai_doboz(SZELES as f32, MAGAS as f32, arany);
        assert_eq!(doboz, (szel, mag));
        for forras in &forrasok {
            diavetites_kijelzo::bekot(&pad.dia());
            kepet_ad(&pad, 0, forras);
            ezt_mutatja(&pad, forras, doboz).map_err(|h| format!("{arany}-es arány, {h}"))?;
            // kontroll: a kész kép nélkül a rajzoló maga méretez, és az eredmény eltér
            pad.dia().on_kijelzo_keszit(|_, _, _, _| Image::default());
            kepet_ad(&pad, 0, forras);
            let (_, nyers) = festett(&pad)?;
            assert!(
                elteres_arany(&nyers, &elkeszit(forras, doboz)) > 0.2,
                "{arany}-es arány: a kontroll nem különbözik, a próba nem mér"
            );
        }
    }
    Ok(())
}

#[test]
fn ablakmeret_es_meretarany_valtasakor_ujra_elkeszul_a_dia() -> Result<(), String> {
    let forras = finom_minta(1700, 2560);
    let pad = vetito(std::slice::from_ref(&forras))?;
    // a kép cseréje nélkül: előbb csak az ablakméret, aztán csak a méretarány változik
    // (a logikai méret 1200x800 marad)
    for (arany, szel, mag) in [
        (1.0_f32, 1000_u32, 680_u32),
        (1.0, 1200, 800),
        (1.25, 1500, 1000),
    ] {
        ablakot_allit(&pad, arany, szel, mag);
        ezt_mutatja(&pad, &forras, (szel, mag)).map_err(|h| format!("{arany}-es arány, {h}"))?;
    }
    Ok(())
}

/// Időzítők és eseménykör futtatása nélkül: a váltás utáni első rajzolás a friss képet adja.
#[test]
fn kepvaltas_utan_mar_az_elso_kepkocka_az_uj_simitott_kep() -> Result<(), String> {
    let kepek = [
        finom_minta(1600, 1000),
        finom_minta(900, 1400),
        finom_minta(1280, 960),
    ];
    let pad = vetito(&kepek)?;
    ezt_mutatja(&pad, &kepek[0], ABLAK).map_err(|h| format!("indulás: {h}"))?;

    // Kivágás átmenettel a léptetés után azonnal az új dia áll
    pad.dia().invoke_atmenet_valasztva(0);
    pad.dia().invoke_kovetkezo();
    assert_eq!(pad.dia().get_aktualis_index(), 1);
    ezt_mutatja(&pad, &kepek[1], ABLAK).map_err(|h| format!("léptetés: {h}"))?;
    pad.dia().invoke_elozo();
    ezt_mutatja(&pad, &kepek[0], ABLAK).map_err(|h| format!("visszalépés: {h}"))?;

    // Szétoszlás: az átúsztatás első képkockáján még a kimenő dia áll, az is simítva
    pad.dia().invoke_atmenet_valasztva(2);
    pad.dia().invoke_kovetkezo();
    assert!(pad.dia().get_atmenet_fut());
    ezt_mutatja(&pad, &kepek[0], ABLAK).map_err(|h| format!("a kimenő dia: {h}"))?;
    crate::diavetites_atmenet::ora::leptet(1.1);
    pad.dia().invoke_atmenet_utem();
    assert!(!pad.dia().get_atmenet_fut());
    ezt_mutatja(&pad, &kepek[1], ABLAK).map_err(|h| format!("az átúsztatás vége: {h}"))?;

    // forgatás után az elforgatott kép áll, az első képkockán az is simítva (csak a helyes irány)
    pad.dia().invoke_forgatas(1);
    ezt_mutatja(&pad, &rotate90(&kepek[1]), ABLAK).map_err(|h| format!("forgatás: {h}"))?;
    assert!(
        ezt_mutatja(&pad, &rotate270(&kepek[1]), ABLAK).is_err(),
        "a fordított (270 fokos) forgatás is átment"
    );
    Ok(())
}

#[test]
fn egy_atusztatas_alatt_kepenkent_egyszer_keszul_el_a_simitott_kep() -> Result<(), String> {
    // a három dia szélessége eltér: a számláló a forrás szélessége szerint gyűjt
    let kepek = [
        finom_minta(640, 400),
        finom_minta(600, 400),
        finom_minta(560, 400),
    ];
    let pad = vetito(&kepek)?;
    let keszult: Rc<RefCell<HashMap<u32, usize>>> = Rc::default();
    let szamlalo = Rc::clone(&keszult);
    pad.dia().on_kijelzo_keszit(move |kep, szel, mag, arany| {
        let szelesseg = kep.size().width;
        if szelesseg > 0 {
            *szamlalo.borrow_mut().entry(szelesseg).or_default() += 1;
        }
        diavetites_kijelzo::kijelzo_kep(&kep, fizikai_doboz(szel, mag, arany)).unwrap_or_default()
    });
    let darab = || -> Vec<usize> {
        kepek
            .iter()
            .map(|kep| keszult.borrow().get(&kep.width()).copied().unwrap_or(0))
            .collect()
    };
    // a számláló bekötése után az első dia újra megérkezik, és egyszer készül el
    kepet_ad(&pad, 0, &kepek[0]);
    ezt_mutatja(&pad, &kepek[0], ABLAK)?;
    assert_eq!(darab(), [1, 0, 0], "indulás");

    // a csillag, a felirat és a diaidő váltása ugyanazt a diát hagyja: nem készül újra
    pad.dia().invoke_csillag_kapcsol();
    pad.dia().invoke_ido_valtozott(8);
    pad.dia().invoke_felirat_mod_leptet();
    pad.dia().invoke_felirat_mod_leptet();
    assert_eq!(pad.dia().get_felirat_mod(), "none");
    ezt_mutatja(&pad, &kepek[0], ABLAK)?;
    assert_eq!(darab(), [1, 0, 0], "változatlan diánál újra elkészült");

    // Szétoszlás (1000 ms), tíz képkockával: a kimenő és a bejövő dia egyszer-egyszer
    pad.dia().invoke_kovetkezo();
    for kocka in 0..10 {
        assert!(pad.dia().get_atmenet_fut(), "{kocka}. képkocka");
        let _ = kirajzol(&pad.proba.ablak);
        crate::diavetites_atmenet::ora::leptet(0.11);
        pad.dia().invoke_atmenet_utem();
    }
    assert!(!pad.dia().get_atmenet_fut());
    assert_eq!(darab(), [2, 1, 0], "az átúsztatás alatt");
    ezt_mutatja(&pad, &kepek[1], ABLAK)?;
    assert_eq!(darab(), [2, 1, 0], "az átúsztatás után");
    Ok(())
}

/// A fotó a PicasaPy-képen (`geometria.txt`: 906,67 képpont széles): a 46. oszloptól
/// 907 oszlop. Az alsó 80 sor kimarad, ott a PicasaPy szüneteltetett kezelősávja áll.
const TERULET: (u32, u32, u32, u32) = (46, 0, 907, 600);

fn referencia(fajl: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(&format!("picasapy-diavetites-638/{fajl}"))?;
    Ok(image::open(ut).map_err(|h| h.to_string())?.into_rgb8())
}

fn szam(elteres: &KepElteres) -> String {
    format!("{}/{}", elteres.eltero_pixel, elteres.osszes_pixel)
}

/// Egy mérési sor a kimenetre: a simított kép és a simítás nélküli kontroll eltérése.
fn meresi_sor(nev: &str, kuszob: u8, uj: &KepElteres, nyers: &KepElteres) -> String {
    let (x, y, szel, mag) = TERULET;
    let (uj, nyers) = (szam(uj), szam(nyers));
    let hely = format!("terulet={x},{y},{szel}x{mag} kuszob={kuszob}");
    format!("FELULETHUSEG: {nev} {hely} eltero={uj} (simitas nelkul {nyers})\n")
}

/// A vetített fotó a PicasaPy vetítőjével összevetve: ugyanaz a valódi fotó ugyanabban
/// az 1000x680-as ablakban, azonos képpontokon.
#[test]
fn a_vetitett_foto_simitva_a_picasapy_helyen_all() -> Result<(), String> {
    let (x, y, szel, mag) = TERULET;
    let kivag = |kep: &RgbImage| crop_imm(kep, x, y, szel, mag).to_image();
    let minta = referencia("minta.jpg")?;
    let picasapy = kivag(&referencia("picasapy-diavetites-foto.png")?);
    let pad = vetito(std::slice::from_ref(&minta))?;
    let uj = kivag(&kirajzol(&pad.proba.ablak));
    // kontroll: a kész kép nélkül a Slint simítás nélkül méretez
    pad.dia().on_kijelzo_keszit(|_, _, _, _| Image::default());
    kepet_ad(&pad, 0, &minta);
    let nyers = kivag(&kirajzol(&pad.proba.ablak));

    let elteres = kepek_osszevetese(&uj, &picasapy, 64)?;
    let kontroll = kepek_osszevetese(&nyers, &picasapy, 64)?;
    let szigoru = kepek_osszevetese(&uj, &picasapy, 8)?;
    let szigoru_kontroll = kepek_osszevetese(&nyers, &picasapy, 8)?;
    let sor = meresi_sor("diavetites-foto", 64, &elteres, &kontroll);
    let szigoru_sor = meresi_sor("diavetites-foto-szigoru", 8, &szigoru, &szigoru_kontroll);
    let sorok = format!("{sor}{szigoru_sor}");
    std::io::Write::write_all(&mut std::io::stdout(), sorok.as_bytes())
        .map_err(|h| h.to_string())?;
    // mérve 2026-12-22 (Colab): simítva 5/544200, simítás nélkül 15266/544200 (a nyers kép
    // egy oszloppal odébb is áll); a 8-as küszöbön 21264 (3,9%) és 130366 (24%)
    let egyezik = elteres.egyezik(0.001);
    assert!(egyezik, "a vetített fotó eltér a PicasaPytól: {sorok}");
    assert!(
        kontroll.eltero_pixel >= 2 * elteres.eltero_pixel.max(100),
        "a kontroll nem különbözik, a mérés nem érzékeny: {sorok}"
    );
    assert!(
        szigoru.eltero_pixel < szigoru_kontroll.eltero_pixel,
        "a simított kép nincs közelebb a PicasaPyhoz: {sorok}"
    );
    Ok(())
}

/// A kezelősáv feletti teljes nézetterület: nagyításkor és kenburns alatt ide is fotó kerül.
const TELJES_TERULET: (u32, u32, u32, u32) = (0, 0, 1000, 600);

fn meresi_sor_terulet(
    nev: &str,
    terulet: (u32, u32, u32, u32),
    kuszob: u8,
    uj: &KepElteres,
    nyers: &KepElteres,
) -> String {
    let (x, y, szel, mag) = terulet;
    let (uj, nyers) = (szam(uj), szam(nyers));
    let hely = format!("terulet={x},{y},{szel}x{mag} kuszob={kuszob}");
    format!("FELULETHUSEG: {nev} {hely} eltero={uj} (simitas nelkul {nyers})\n")
}

fn referencia_666(fajl: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(&format!("picasapy-diavetites-666/{fajl}"))?;
    Ok(image::open(ut).map_err(|h| h.to_string())?.into_rgb8())
}

/// A lista végi nagyítás a PicasaPy-jal összevetve: simítva, a valódi képarány alapján nagyít (#666).
#[test]
fn a_lista_vegi_nagyitas_simitva_a_picasapyval_egyezik() -> Result<(), String> {
    let (x, y, szel, mag) = TELJES_TERULET;
    let kivag = |kep: &RgbImage| crop_imm(kep, x, y, szel, mag).to_image();
    let minta = referencia("minta.jpg")?;
    let picasapy = kivag(&referencia_666("picasapy-diavetites-nagyitas.png")?);
    let pad = vetito(&[minta.clone(), minta.clone(), minta.clone()])?;
    pad.dia().invoke_atmenet_valasztva(0);
    pad.dia().invoke_kovetkezo();
    pad.dia().invoke_kovetkezo();
    assert!(pad.dia().get_lista_vegen(), "nem ért a lista végére");
    pad.dia().set_nagyitas_ertek(0.75);
    let uj = kivag(&kirajzol(&pad.proba.ablak));

    pad.dia().on_kijelzo_keszit(|_, _, _, _| Image::default());
    pad.dia()
        .on_kijelzo_nagyitva(|_, _, _, _, _| Image::default());
    kepet_ad(&pad, 2, &minta);
    let nyers = kivag(&kirajzol(&pad.proba.ablak));

    let elteres = kepek_osszevetese(&uj, &picasapy, 64)?;
    let kontroll = kepek_osszevetese(&nyers, &picasapy, 64)?;
    let szigoru = kepek_osszevetese(&uj, &picasapy, 8)?;
    let szigoru_kontroll = kepek_osszevetese(&nyers, &picasapy, 8)?;
    let sor = meresi_sor_terulet(
        "diavetites-nagyitas",
        TELJES_TERULET,
        64,
        &elteres,
        &kontroll,
    );
    let szigoru_sor = meresi_sor_terulet(
        "diavetites-nagyitas-szigoru",
        TELJES_TERULET,
        8,
        &szigoru,
        &szigoru_kontroll,
    );
    let sorok = format!("{sor}{szigoru_sor}");
    std::io::Write::write_all(&mut std::io::stdout(), sorok.as_bytes())
        .map_err(|h| h.to_string())?;
    assert!(
        elteres.egyezik(0.01),
        "a nagyított dia eltér a PicasaPytól: {sorok}"
    );
    assert!(
        szigoru.eltero_pixel < szigoru_kontroll.eltero_pixel,
        "a simított nagyítás nincs közelebb a PicasaPyhoz: {sorok}"
    );
    Ok(())
}

/// A kenburns átmenet skálázott képkockája a PicasaPy-jal összevetve (#666).
#[test]
fn a_kenburns_kepkocka_simitva_a_picasapyval_egyezik() -> Result<(), String> {
    let (x, y, szel, mag) = TELJES_TERULET;
    let kivag = |kep: &RgbImage| crop_imm(kep, x, y, szel, mag).to_image();
    let minta = referencia("minta.jpg")?;
    let picasapy = kivag(&referencia_666("picasapy-diavetites-kenburns.png")?);
    let pad = vetito(&[minta.clone(), minta.clone()])?;
    pad.dia().invoke_atmenet_valasztva(1);
    pad.dia().invoke_kovetkezo();
    assert!(pad.dia().get_atmenet_fut());
    crate::diavetites_atmenet::ora::leptet(2.999);
    pad.dia().invoke_atmenet_utem();
    assert!(pad.dia().get_atmenet_fut());
    let uj = kivag(&kirajzol(&pad.proba.ablak));

    pad.dia().on_kijelzo_keszit(|_, _, _, _| Image::default());
    pad.dia()
        .on_kijelzo_nagyitva(|_, _, _, _, _| Image::default());
    kepet_ad(&pad, 1, &minta);
    let nyers = kivag(&kirajzol(&pad.proba.ablak));

    let elteres = kepek_osszevetese(&uj, &picasapy, 64)?;
    let kontroll = kepek_osszevetese(&nyers, &picasapy, 64)?;
    let szigoru = kepek_osszevetese(&uj, &picasapy, 8)?;
    let szigoru_kontroll = kepek_osszevetese(&nyers, &picasapy, 8)?;
    let sor = meresi_sor_terulet(
        "diavetites-kenburns",
        TELJES_TERULET,
        64,
        &elteres,
        &kontroll,
    );
    let szigoru_sor = meresi_sor_terulet(
        "diavetites-kenburns-szigoru",
        TELJES_TERULET,
        8,
        &szigoru,
        &szigoru_kontroll,
    );
    let sorok = format!("{sor}{szigoru_sor}");
    std::io::Write::write_all(&mut std::io::stdout(), sorok.as_bytes())
        .map_err(|h| h.to_string())?;
    assert!(
        elteres.egyezik(0.01),
        "a kenburns képkocka eltér a PicasaPytól: {sorok}"
    );
    assert!(
        szigoru.eltero_pixel < szigoru_kontroll.eltero_pixel,
        "a simított kenburns nincs közelebb a PicasaPyhoz: {sorok}"
    );
    Ok(())
}

/// A circleout, rect és kenburns átmenetek animált képkockáin is simítva rajzol (#666).
#[test]
fn a_skalazo_atmenetek_kozben_is_simitva_rajzolodik_a_dia() -> Result<(), String> {
    let fekete = RgbImage::from_pixel(100, 100, FEKETE);
    let minta = finom_minta(2560, 1700);
    let pad = vetito(&[fekete, minta.clone()])?;
    for (nev, atmenet_idx, eltelt, skala) in [
        ("circleout", 4_i32, 0.25_f64, 0.59_f32),
        ("rect", 6_i32, 0.25_f64, 0.86_f32),
    ] {
        pad.dia().invoke_atmenet_valasztva(atmenet_idx);
        pad.dia().invoke_kovetkezo();
        assert!(pad.dia().get_atmenet_fut(), "{nev}: nem indult");
        crate::diavetites_atmenet::ora::leptet(eltelt);
        pad.dia().invoke_atmenet_utem();
        let (_, kapott) = festett(&pad)?;
        let doboz = (
            (f32::from(SZELES as u16) * skala).round() as u32,
            (f32::from(MAGAS as u16) * skala).round() as u32,
        );
        let kesz = elkeszit(&minta, doboz);
        assert_eq!(
            kapott.dimensions(),
            kesz.dimensions(),
            "{nev}: méreteltérés"
        );
        // A fekete kimenő kép felett kep_opacitas = 0.5 -> minden csatorna kb. a fele.
        let vart = RgbImage::from_fn(kesz.width(), kesz.height(), |x, y| {
            let p = kesz.get_pixel(x, y).0;
            Rgb([p[0] / 2, p[1] / 2, p[2] / 2])
        });
        let elteres = kepek_osszevetese(&kapott, &vart, 4)?;
        assert!(
            elteres.egyezik(0.01),
            "{nev}: a skálázott képkocka nem simított ({}/{})",
            elteres.eltero_pixel,
            elteres.osszes_pixel
        );
        // Befejezzük az átmenetet, és Kivágással visszaugrunk az első (fekete) diára.
        crate::diavetites_atmenet::ora::leptet(1.0);
        pad.dia().invoke_atmenet_utem();
        pad.dia().invoke_atmenet_valasztva(0);
        pad.dia().invoke_elozo();
    }

    // Kenburns félidőben: 1.06x-os nagyítás, kep_opacitas = 1.0, simítva az egész ablakon.
    pad.dia().invoke_atmenet_valasztva(1);
    pad.dia().invoke_kovetkezo();
    crate::diavetites_atmenet::ora::leptet(1.5);
    pad.dia().invoke_atmenet_utem();
    assert!(pad.dia().get_atmenet_fut(), "kenburns: nem fut");
    let kapott = kirajzol(&pad.proba.ablak);
    let vart_rgba = crate::diavetites_kijelzo::nagyitott_vaszonra(&minta, ABLAK, 1.06);
    let vart = RgbImage::from_fn(ABLAK.0, ABLAK.1, |x, y| {
        let p = vart_rgba.get_pixel(x, y).0;
        Rgb([p[0], p[1], p[2]])
    });
    assert!(
        elteres_arany(&kapott, &vart) == 0.0,
        "kenburns: nem pontosan a simított kép látszik"
    );
    pad.dia().on_kijelzo_keszit(|_, _, _, _| Image::default());
    pad.dia()
        .on_kijelzo_nagyitva(|_, _, _, _, _| Image::default());
    kepet_ad(&pad, 1, &minta);
    let nyers = kirajzol(&pad.proba.ablak);
    assert!(
        elteres_arany(&nyers, &vart) > 0.2,
        "kenburns kontroll nem különbözik"
    );
    Ok(())
}
