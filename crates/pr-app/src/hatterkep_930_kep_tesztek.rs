//! A megerősítő ablak, a „Nem” gomb helye és a siker sávja a futó PicasaPy képéhez mérve
//! (#930). Referencia: `referencia/picasapy-hatterkep-930`, a
//! `tests/hatterkep_930_ablak_picasapy.py` készíti.

use std::io::Write;

use image::{imageops, Rgb, RgbImage};
use pr_thumbs::belyegkep::Pixelek;

use super::tesztek::Kornyezet;
use crate::felulet::racs_tesztek::Proba;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl, KepElteres};
use crate::munkasok::Eredmeny as Uzenet;

type Eredmeny = Result<(), String>;
/// x, y, szélesség, magasság.
type Teglalap = [u32; 4];

const KESZLET: &str = "picasapy-hatterkep-930";
const HATTER: Rgb<u8> = Rgb([0xef, 0xef, 0xef]);

fn hiba(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn referencia(nev: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(&format!("{KESZLET}/{nev}"))?;
    Ok(image::open(&ut)
        .map_err(|h| format!("{} nem olvasható: {h}", ut.display()))?
        .into_rgb8())
}

fn geometria() -> Result<String, String> {
    let ut = picasapy_referencia_fajl(&format!("{KESZLET}/geometria.txt"))?;
    std::fs::read_to_string(ut).map_err(hiba)
}

fn sor_ertekei<'a>(geometria: &'a str, nev: &str) -> Result<Vec<&'a str>, String> {
    geometria
        .lines()
        .map(str::split_whitespace)
        .find_map(|mut szavak| (szavak.next() == Some(nev)).then(|| szavak.collect()))
        .ok_or_else(|| format!("a geometria.txt-ből hiányzik: {nev}"))
}

fn teglalap(geometria: &str, nev: &str) -> Result<Teglalap, String> {
    let szamok: Vec<u32> = sor_ertekei(geometria, nev)?
        .iter()
        .map(|s| s.parse::<u32>().map_err(hiba))
        .collect::<Result<_, _>>()?;
    szamok
        .try_into()
        .map_err(|_| format!("hibás geometriasor: {nev}"))
}

fn kepernyo(proba: &Proba) -> Result<RgbImage, String> {
    slint::platform::update_timers_and_animations();
    proba.ablak.request_redraw();
    let meret = proba.ablak.size();
    let mut puffer = vec![slint::Rgb8Pixel::default(); (meret.width * meret.height) as usize];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, meret.width as usize);
    });
    let nyers = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    RgbImage::from_raw(meret.width, meret.height, nyers)
        .ok_or_else(|| "a rajzpuffer mérete hibás".to_owned())
}

/// Valódi képek a rácsba, hogy a kép ne üres csempéket mutasson.
fn belyegkepek(proba: &mut Proba) -> Eredmeny {
    const MINTAK: [&str; 3] = [
        "picasapy-nezo-627/minta.jpg",
        "picasapy-diavetites-638/minta.jpg",
        "picasapy-effektfulek/minta.jpg",
    ];
    let fotok = proba.kezelo.allapot.borrow().fotok.clone();
    for (id, foto) in fotok.into_iter().enumerate() {
        let minta = picasapy_referencia_fajl(MINTAK[id % MINTAK.len()])?;
        let kep = image::open(minta).map_err(hiba)?.thumbnail(256, 256);
        proba
            .kezelo
            .eredmeny_ki
            .send(Uzenet::Belyegkep {
                id,
                foto,
                kep: Some(Pixelek::from(kep.into_rgb8())),
                szerkesztett: false,
            })
            .map_err(hiba)?;
    }
    proba.kezelo.utem(&proba.app);
    Ok(())
}

fn kiir(sor: &str) -> Eredmeny {
    std::io::stdout().write_all(sor.as_bytes()).map_err(hiba)
}

fn kivag(kep: &RgbImage, [x, y, szeles, magas]: Teglalap) -> RgbImage {
    imageops::crop_imm(kep, x, y, szeles, magas).to_image()
}

fn tul_sok(elteres: &KepElteres) -> bool {
    elteres.eltero_pixel * 100 > elteres.osszes_pixel * 5
}

/// Kiírja a `FELULETHUSEG:` sort; a `minta` a terület helyén álló referenciakivágás.
fn meres(nev: &str, kep: &RgbImage, minta: &RgbImage, terulet: Teglalap) -> Result<bool, String> {
    let elteres = kepek_osszevetese(&kivag(kep, terulet), minta, 64)?;
    let [x, y, szeles, magas] = terulet;
    kiir(&format!(
        "FELULETHUSEG: {nev} terulet={x},{y},{szeles}x{magas} kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    ))?;
    Ok(!tul_sok(&elteres))
}

/// A rontás: a gomb felirata eltűnik, soronként a gomb bal szélének színe kerül a helyére.
fn felirat_nelkul(gomb: &RgbImage) -> RgbImage {
    RgbImage::from_fn(gomb.width(), gomb.height(), |x, y| {
        if (4..gomb.width() - 4).contains(&x) && (3..gomb.height() - 3).contains(&y) {
            *gomb.get_pixel(3, y)
        } else {
            *gomb.get_pixel(x, y)
        }
    })
}

#[test]
fn a_megerosito_ablak_es_a_nem_gombja_a_picasapy_kepevel_egyezik() -> Eredmeny {
    let mut kor = Kornyezet::uj("kep-ablak", |_| Some("gsettings"))?;
    belyegkepek(&mut kor.p)?;
    kor.nyit()?;
    let kep = kepernyo(&kor.p)?;
    let geometria = geometria()?;
    let minta = referencia("megerosites.png")?;
    let lap @ [bal, fent, szeles, magas] = teglalap(&geometria, "ablak")?;
    assert_eq!(minta.dimensions(), (szeles, magas));
    let igen = teglalap(&geometria, "igen")?;
    let nem = teglalap(&geometria, "nem")?;
    let cim = [bal + 4, fent + 6, 96, 20];
    let kerdes = [bal + 5, fent + 34, 322, 38];
    let helyi = |[x, y, sz, m]: Teglalap| kivag(&minta, [x - bal, y - fent, sz, m]);

    let mut hibasak = Vec::new();
    for (nev, terulet) in [
        ("ablak", lap),
        ("cim", cim),
        ("kerdes", kerdes),
        ("igen", igen),
        ("nem", nem),
    ] {
        let nev = format!("hatterkep-megerosito-{nev}");
        if !meres(&nev, &kep, &helyi(terulet), terulet)? {
            hibasak.push(nev);
        }
    }

    // ellenpróba: a 19 képponttal feljebb álló ablakot és a hiányzó feliratot is észreveszi
    let [x, y, sz, m] = nem;
    let ures = |m_terulet: Teglalap| RgbImage::from_pixel(m_terulet[2], m_terulet[3], HATTER);
    for (nev, rontott, minta_resz) in [
        (
            "nem-19px-feljebb",
            kivag(&kep, [x, y + 19, sz, m]),
            helyi(nem),
        ),
        (
            "nem-felirat-nelkul",
            felirat_nelkul(&helyi(nem)),
            helyi(nem),
        ),
        (
            "igen-felirat-nelkul",
            felirat_nelkul(&helyi(igen)),
            helyi(igen),
        ),
        ("cim-nelkul", ures(cim), helyi(cim)),
        ("kerdes-nelkul", ures(kerdes), helyi(kerdes)),
    ] {
        let elteres = kepek_osszevetese(&rontott, &minta_resz, 64)?;
        kiir(&format!(
            "ELLENPROBA: hatterkep-{nev} eltero={}/{}\n",
            elteres.eltero_pixel, elteres.osszes_pixel
        ))?;
        assert!(tul_sok(&elteres), "a képösszevetés nem veszi észre: {nev}");
    }
    assert!(hibasak.is_empty(), "5% fölötti eltérés: {hibasak:?}");
    Ok(())
}

/// A `szin` képpontjainak befoglaló téglalapja.
fn szin_doboza(kep: &RgbImage, szin: Rgb<u8>) -> Option<Teglalap> {
    kep.enumerate_pixels()
        .filter(|(_, _, p)| **p == szin)
        .map(|(x, y, _)| [x, y, x, y])
        .reduce(|a, b| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        })
        .map(|[x0, y0, x1, y1]| [x0, y0, x1 - x0 + 1, y1 - y0 + 1])
}

#[test]
fn a_siker_uzenetsavja_a_picasapy_savjaval_egyezik() -> Eredmeny {
    let mut kor = Kornyezet::uj("kep-sav", |_| Some("gsettings"))?;
    belyegkepek(&mut kor.p)?;
    kor.nyit()?;
    let geometria = geometria()?;
    let [x, y, szeles, magas] = teglalap(&geometria, "igen")?;
    kor.p
        .kattint((x + szeles / 2) as f32, (y + magas / 2) as f32, &[]);
    kor.var_uzenetre()?;
    let kep = kepernyo(&kor.p)?;

    let szin = sor_ertekei(&geometria, "uzenetszin")?;
    let szin = u32::from_str_radix(szin.first().ok_or("üres szín")?.trim_start_matches('#'), 16)
        .map_err(hiba)?;
    let [_, r, g, b] = szin.to_be_bytes();
    let szin = Rgb([r, g, b]);
    let sav = teglalap(&geometria, "uzenetsav")?;
    let minta = referencia("uzenetsav.png")?;
    let doboz = szin_doboza(&kep, szin).ok_or("nincs a PicasaPy sávszínével rajzolt sáv")?;
    kiir(&format!(
        "UZENETSAV_MERES: PicaRust={doboz:?} PicasaPy={sav:?}\n"
    ))?;

    let egyezik = meres("hatterkep-uzenetsav", &kep, &minta, sav)?;
    // Ellenpróba: felirat nélküli sáv nem megy át. A színt a fenti pontos színkeresés őrzi,
    // mert a hibasáv pirosa a küszöbnél (64) nem tér el jobban a borostyántól.
    let mut ures = kivag(&kep, sav);
    for y in 6..35 {
        for x in 5..235 {
            ures.put_pixel(x, y, szin);
        }
    }
    let elteres = kepek_osszevetese(&ures, &minta, 64)?;
    kiir(&format!(
        "ELLENPROBA: hatterkep-uzenet-felirat-nelkul eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    ))?;
    assert!(
        tul_sok(&elteres),
        "a képösszevetés nem veszi észre a hiányzó feliratot"
    );
    for (kapott, vart) in doboz.into_iter().zip(sav) {
        assert!(
            kapott.abs_diff(vart) <= 3,
            "a sáv helye: {doboz:?} != {sav:?}"
        );
    }
    assert!(egyezik, "az üzenetsáv 5% fölött tér el");
    Ok(())
}
