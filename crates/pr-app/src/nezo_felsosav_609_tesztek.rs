//! A képnéző felső navigációs sávjának PicasaPy-mérése (#609).

use super::*;
use slint::Model;
const ABLAKOK: [(u32, u32); 3] = [(800, 295), (1000, 410), (1280, 550)];
const MAGASSAGOK: [u32; 3] = [675, 680, 685];

fn referencia(szel: u32) -> Result<RgbImage, String> {
    let ut = crate::kepernyokep::picasapy_referencia_fajl(&format!(
        "picasapy-nezo-felsosav-609/picasapy-{szel}.png"
    ))?;
    image::open(ut)
        .map_err(|hiba| hiba.to_string())
        .map(|kep| kep.into_rgb8())
}

fn felsosav_proba(alap: crate::kepernyokep::racs_tesztek::TesztMappa) -> Result<(), String> {
    let keptar = alap.0.join("keptar");
    let gyorstar = alap.0.join("gyorstar");
    crate::kepernyokep::racs_tesztek::keptar_ir(&keptar, &gyorstar)?;
    let album = keptar.join("2024-nyar");
    let fotok: Vec<Foto> = (0..5)
        .map(|sorszam| {
            let ut = album.join(format!("kep-{sorszam}.jpg"));
            let meret = std::fs::metadata(&ut)
                .map_err(|hiba| format!("{}: {hiba}", ut.display()))?
                .len();
            Ok(Foto {
                ut,
                meret,
                mtime_ns: 0,
            })
        })
        .collect::<Result<_, String>>()?;

    let mut proba = Proba::uj(&album, &fotok)?;
    munkasok::indit_belyegkep_szalak(
        1,
        &proba.kezelo.munkak,
        proba.kezelo.eredmeny_kuldo(),
        &gyorstar,
    );
    let _ = proba.rajzol();
    let racs_szel = 1000.0 - 278.0;
    let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0);
    proba.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
    if !proba.app.get_nezo_nyitva() {
        return Err("a rács dupla kattintása nem nyitotta meg a képnézőt".to_owned());
    }
    proba.varj("az első kép betöltése", |proba| {
        proba.kezelo.allapot.borrow().nezett == Some(0)
            && proba.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    proba.varj("a filmszalag szomszédos bélyegképei", |proba| {
        let cellak = proba.app.get_nezo_filmszalag();
        cellak.row_count() == 7
            && (0..cellak.row_count()).all(|i| {
                cellak
                    .row_data(i)
                    .is_some_and(|cella| cella.id < 0 || cella.van)
            })
    })?;

    let mut hibak = Vec::new();
    let mut kimenet = std::io::stdout();
    for (szel, x) in ABLAKOK {
        let py = referencia(szel)?;
        for magassag in MAGASSAGOK {
            proba.ablak.set_size(PhysicalSize::new(szel, magassag));
            let pr = proba.rajzol();
            let pr_sav = image::imageops::crop_imm(&pr, x, 36, 497, 31).to_image();
            let py_sav = image::imageops::crop_imm(&py, x, 36, 497, 31).to_image();
            let elteres = kepek_osszevetese(&pr_sav, &py_sav, 64)?;
            let sor = format!(
                "FELULETHUSEG: nezo-felsosav-{szel}-{magassag} terulet={x},36,497x31 kuszob=64 eltero={}/{}\n",
                elteres.eltero_pixel, elteres.osszes_pixel
            );
            kimenet
                .write_all(sor.as_bytes())
                .map_err(|hiba| hiba.to_string())?;
            if elteres.eltero_arany() >= 0.05 {
                hibak.push(format!(
                    "{szel}x{magassag}: {}/{} ({:.2}%)",
                    elteres.eltero_pixel,
                    elteres.osszes_pixel,
                    elteres.eltero_arany() * 100.0
                ));
            }
        }
    }
    if hibak.is_empty() {
        proba.ablak.set_size(PhysicalSize::new(1000, 680));
        let _ = proba.rajzol();
        proba.kattint(513.0, 52.0);
        if proba.kezelo.allapot.borrow().nezett != Some(0) {
            return Err("a letiltott előző nyíl elmozdította az első képet".to_owned());
        }
        proba.kattint(767.0, 52.0);
        proba.varj("a következő nyíl lapozása", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(1)
        })?;
        proba.kattint(609.0, 52.0);
        proba.varj("a bélyegképről megnyitott kép", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(0)
        })?;
        proba.kattint(767.0, 52.0);
        proba.varj("a Lejátszás előtt kiválasztott kép", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(1)
        })?;
        for id in 2..=4 {
            proba.kattint(767.0, 52.0);
            proba.varj("a következő kép megnyitása", |proba| {
                proba.kezelo.allapot.borrow().nezett == Some(id)
            })?;
        }
        proba.kattint(767.0, 52.0);
        if proba.kezelo.allapot.borrow().nezett != Some(4) {
            return Err("a letiltott következő nyíl elmozdította az utolsó képet".to_owned());
        }
        proba.kattint(451.0, 52.0);
        proba.varj("a diavetítés a nézett képtől indul", |proba| {
            let dia = proba.app.global::<crate::DiavetitesAllapot>();
            dia.get_nyitva() && dia.get_aktualis_index() == 4
        })?;
        proba
            .app
            .global::<crate::DiavetitesAllapot>()
            .invoke_kilepes();
        Ok(())
    } else {
        Err(format!(
            "a felsősáv eltérése meghaladja az 5%-ot: {}",
            hibak.join(", ")
        ))
    }
}

#[test]
fn tdd609_a_nezo_felsosavja_a_picasapy_kepehez_egyezik() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("609-felsosav")?;
    std::thread::spawn(move || felsosav_proba(alap))
        .join()
        .map_err(|_| "a képnéző felsősáv próbája pánikolt".to_owned())?
}
