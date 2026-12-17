//! A Finomhangolás fül felülethűség-mérése a PicasaPy valódi képéhez (#551): alaphelyzet és húzott
//! állapot, ugyanazzal a fotóval és ugyanazokkal a csúszkaállásokkal. A hiányzó referenciakép hiba.

use std::io::Write;

use super::*;
use crate::kepernyokep::kepek_osszevetese;

/// A mért területek (név, x, y, szélesség, magasság) az ablakban. Mind valódi tartalmat fed: a
/// fülsávot, a feliratot a csúszkájával, az ikonos gombokat, a színkorongot és a gombsort.
const TERULETEK: [(&str, u32, u32, u32, u32); 12] = [
    ("fulsav", 3, 85, 276, 25),
    ("deritofeny", 30, 120, 191, 48),
    ("kiemelesek", 30, 174, 191, 48),
    ("arnyekok", 30, 228, 191, 48),
    ("homerseklet", 30, 282, 191, 48),
    ("feny-palca", 227, 213, 24, 24),
    ("alapszin-felirat", 30, 336, 191, 15),
    ("szinkorong", 100, 358, 22, 22),
    ("pipetta", 128, 357, 24, 24),
    ("szin-palca", 245, 357, 24, 24),
    ("visszavonas-sor", 7, 391, 269, 26),
    ("csuszka-sor", 30, 141, 191, 27),
];

fn referencia(nev: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(&format!("picasapy-finomhangolas/{nev}"))?;
    Ok(image::open(ut).map_err(|h| h.to_string())?.into_rgb8())
}

/// A területek összevetése; a `FELULETHUSEG:` sorok a kimenetre mennek, az 5% fölöttiek a
/// visszaadott hibák.
fn osszevet(allapot: &str, pr: &RgbImage, py: &RgbImage) -> Result<Vec<String>, String> {
    let mut kimenet = std::io::stdout();
    let mut hibak = Vec::new();
    for (nev, x, y, szel, mag) in TERULETEK {
        let pr_resz = image::imageops::crop_imm(pr, x, y, szel, mag).to_image();
        let py_resz = image::imageops::crop_imm(py, x, y, szel, mag).to_image();
        let e = kepek_osszevetese(&pr_resz, &py_resz, 64)?;
        let sor = format!(
            "FELULETHUSEG: {allapot}-{nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
            e.eltero_pixel, e.osszes_pixel
        );
        kimenet
            .write_all(sor.as_bytes())
            .map_err(|h| h.to_string())?;
        if e.eltero_arany() >= 0.05 {
            hibak.push(format!(
                "{allapot}-{nev}: {}/{} ({:.2}%)",
                e.eltero_pixel,
                e.osszes_pixel,
                e.eltero_arany() * 100.0
            ));
        }
    }
    Ok(hibak)
}

/// Az egér a képterület közepére áll, hogy a gombok súgója ne kerüljön a képre.
fn egeret_felrevisz(p: &mut Proba) {
    p.app.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(900.0, 560.0),
    });
    p.kezelo.utem(&p.app);
}

#[test]
fn finomhangolas_a_fulpanel_felulethusege_egyezik_a_picasapyvel() -> Result<(), String> {
    let py_alap = referencia("picasapy-finomhangolas-alap.png")?;
    let py_huzott = referencia("picasapy-finomhangolas-huzott.png")?;
    let (alap, foto) = jpg_album("551-felulethuseg")?;
    let album = alap.0.join("album");
    let huzott_lanc = picasapy_lanc("huzott")?;
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        hangolasra(&mut p)?;
        egeret_felrevisz(&mut p);
        let kep = p.rajzol();
        let mut hibak = osszevet("alap", &kep, &py_alap)?;

        // a húzott állapot: négy valódi húzás, majd a pipetta a kép közepén
        huzott_allapot(&mut p);
        p.kattint(PIPETTA_GOMB.0, PIPETTA_GOMB.1);
        let _ = p.rajzol();
        let (x, y) = kep_pont(0.5, 0.5);
        p.kattint(x, y);
        p.varj("a húzott állapot lánca", |p| lanc(p) == huzott_lanc)?;
        egeret_felrevisz(&mut p);
        let kep = p.rajzol();
        hibak.extend(osszevet("huzott", &kep, &py_huzott)?);
        if hibak.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "a felülethűség 5% fölött van: {}",
                hibak.join(", ")
            ))
        }
    })
}
