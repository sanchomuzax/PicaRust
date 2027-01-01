//! A Ctrl+Alt előnézet képe a futó PicasaPy mért képe mellett (#1015).
use super::{ctrl_alt, elenged, kijelol, megjelenik, rajzolt};
use crate::felulet::mappalista_felulet_tesztek::TesztGyorstar;
use crate::felulet::racs_tesztek::Proba;
use std::io::Write;

const KESZLET: &str = "picasapy-racs-elonezet-1015";
const MERO: &str = "racs_elonezet_kep_picasapy_1015.py";

/// A mérő kockamintája (`minta`): egy képpontos elcsúszás is a határ fölé viszi az eltérést.
fn minta(x: u32, y: u32) -> image::Rgb<u8> {
    let (ox, oy) = (x / 29, y / 23);
    let csatorna = |a: u32, b: u32| ((ox * a + oy * b) % 256) as u8;
    image::Rgb([csatorna(37, 91), csatorna(101, 53), csatorna(67, 29)])
}

/// A `geometria.txt` sora: `<név> felugro <x>,<y>,<szélesség>x<magasság>`.
fn hely(geometria: &str, nev: &str) -> Result<[u32; 4], String> {
    let sor = geometria
        .lines()
        .find(|sor| sor.starts_with(&format!("{nev} felugro ")))
        .ok_or_else(|| format!("nincs {nev} sor a geometriában"))?;
    let szamok: Vec<u32> = sor
        .split([' ', ',', 'x'])
        .filter_map(|reszlet| reszlet.parse().ok())
        .collect();
    <[u32; 4]>::try_from(szamok).map_err(|_| format!("hibás geometria: {sor}"))
}

#[test]
fn a_felugro_elonezet_a_picasapy_kepevel_egyezik_1015() -> Result<(), String> {
    let keszlet = crate::kepernyokep::picasapy_referencia_mappa(KESZLET, MERO, None)?;
    let referencia =
        |fajl: &str| crate::kepernyokep::referencia_mappabol(&keszlet, KESZLET, fajl, MERO);
    let geometria =
        std::fs::read_to_string(referencia("geometria.txt")?).map_err(|hiba| hiba.to_string())?;
    let mappa = TesztGyorstar::uj("1015-elonezet-kep")?;
    let mut proba = Proba::uj(680)?;
    let esetek = [(0_usize, "kicsi", 800, 500), (1, "nagy", 1600, 900)];
    for (id, nev, szel, mag) in esetek {
        let ut = mappa.0.join(format!("{nev}.png"));
        image::RgbImage::from_fn(szel, mag, minta)
            .save(&ut)
            .map_err(|hiba| hiba.to_string())?;
        let mut allapot = proba.kezelo.allapot.borrow_mut();
        allapot.fotok[id].meret = std::fs::metadata(&ut).map_or(0, |m| m.len());
        allapot.fotok[id].mtime_ns = 1;
        allapot.fotok[id].ut = ut;
    }
    let mut hibak = Vec::new();
    for (id, nev, ..) in esetek {
        kijelol(&mut proba, id)?;
        ctrl_alt(&proba);
        megjelenik(&mut proba)?;
        let [x, y, szel, mag] = hely(&geometria, nev)?;
        let (puffer, sor) = rajzolt(&proba);
        let bajtok = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        let magassag = (puffer.len() / sor) as u32;
        let ablak = image::RgbImage::from_raw(sor as u32, magassag, bajtok)
            .ok_or("a kirajzolt kép mérete hibás")?;
        let kapott = image::imageops::crop_imm(&ablak, x, y, szel, mag).to_image();
        let vart = image::open(referencia(&format!("1400/picasapy-elonezet-{nev}.png"))?)
            .map_err(|hiba| hiba.to_string())?
            .into_rgb8();
        let e = crate::kepernyokep::kepek_osszevetese(&vart, &kapott, 64)?;
        writeln!(
            std::io::stdout().lock(),
            "FELULETHUSEG: ctrl-alt-elonezet-{nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}",
            e.eltero_pixel,
            e.osszes_pixel
        )
        .map_err(|hiba| hiba.to_string())?;
        // az 1 képpontos elcsúszás 3-5% eltérés, ezért itt szűkebb a határ a szokásosnál
        if !e.egyezik(0.01) {
            hibak.push(format!("{nev}: {:.2}% eltérés", e.eltero_arany() * 100.0));
        }
        elenged(&mut proba);
    }
    if hibak.is_empty() {
        Ok(())
    } else {
        Err(hibak.join("; "))
    }
}
