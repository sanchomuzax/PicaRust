//! A rövidített állapotsor feliratát a futtatott PicasaPy-képpel méri.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use slint::PhysicalSize;

use super::allapotsor_felulet::{picasapy_proba, png_sorok, sav, savkep, savkep_png, SavSorok, SAV_HATTER};

const NYERS: &str = "AI > JonasBen_he_sits_on_a_ladder_above_the_clouds_with_a_fishing-ro_0291672e-b6c3-4582-8195-fdadc0a71328.png   2023. 05. 10. 16:30:05   896x1344 képpont   807 KB";
const KOZEPES: &str = "JonasBen_he_sits_on_a_ladder_above_the_clouds_with_a_fishi...1672e-b6c3-4582-8195-fdadc0a71328.png   2023. 05. 10. 16:30:05   896x1344 képpont   807 KB";

type FeliratDoboz = (usize, usize, usize, usize);

fn felirat_doboz(kep: &SavSorok) -> Result<FeliratDoboz, String> {
    let mut tinta = Vec::new();
    for (y, sor) in kep.iter().enumerate() {
        for (x, &(r, g, b)) in sor.iter().enumerate() {
            if r.abs_diff(SAV_HATTER.0)
                .max(g.abs_diff(SAV_HATTER.1))
                .max(b.abs_diff(SAV_HATTER.2))
                > 64
            {
                tinta.push((x, y));
            }
        }
    }
    let bal = tinta
        .iter()
        .map(|&(x, _)| x)
        .min()
        .ok_or("nincs felirat a sávban")?;
    let jobb = tinta.iter().map(|&(x, _)| x).max().unwrap_or(bal);
    let fent = tinta.iter().map(|&(_, y)| y).min().unwrap_or(0);
    let lent = tinta.iter().map(|&(_, y)| y).max().unwrap_or(fent);
    Ok((bal, fent, jobb, lent))
}

/// A feliratot és az attól legfeljebb két képpontra levő rasztert hasonlítja össze.
fn felirat_elteres(py: &SavSorok, pr: &SavSorok) -> Result<(usize, usize, usize, usize, usize, usize), String> {
    if py.len() != pr.len() || py.is_empty() || py[0].len() != pr[0].len() {
        return Err("a PicasaPy és a PicaRust állapotsorképe eltérő méretű".to_string());
    }
    let (py_bal, py_fent, py_jobb, py_lent) = felirat_doboz(py)?;
    let (pr_bal, pr_fent, pr_jobb, pr_lent) = felirat_doboz(pr)?;
    let szelesseg = py[0].len();
    let magas = py.len();
    let bal = py_bal.min(pr_bal).saturating_sub(2);
    let fent = py_fent.min(pr_fent).saturating_sub(2);
    let jobb = py_jobb.max(pr_jobb).saturating_add(2).min(szelesseg - 1);
    let lent = py_lent.max(pr_lent).saturating_add(2).min(magas - 1);
    let mut eltero = 0;
    let mut osszes = 0;
    for y in fent..=lent {
        for x in bal..=jobb {
            let a = py[y][x];
            let b = pr[y][x];
            let kulonbseg = a.0
                .abs_diff(b.0)
                .max(a.1.abs_diff(b.1))
                .max(a.2.abs_diff(b.2));
            eltero += usize::from(kulonbseg > 64);
            osszes += 1;
        }
    }
    Ok((bal, fent, jobb - bal + 1, lent - fent + 1, eltero, osszes))
}

fn picasapy_sor() -> Result<PathBuf, String> {
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    Ok(gyoker.join(".meres/picasapy-infosav/picasapy-960.png"))
}

#[test]
fn a_roviditett_feliratot_a_picasapy_960_px_es_kepen_merjuk() -> Result<(), String> {
    let mut proba = picasapy_proba()?;
    let kezdet = Instant::now();
    proba.kezelo.allapotsor_utem(&proba.app, kezdet);
    proba.ablak.set_size(PhysicalSize::new(960, 680));
    proba.kezelo.allapotsor_utem(&proba.app, kezdet + Duration::from_millis(100));
    let pr_sorok = savkep(&proba);
    assert_eq!(sav(&proba), KOZEPES);

    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    let py_sorok = png_sorok(&picasapy_sor()?)?;
    let (py_bal, _, py_jobb, _) = felirat_doboz(&py_sorok)?;
    let (pr_bal, _, pr_jobb, _) = felirat_doboz(&pr_sorok)?;
    let szel_elteres = [py_bal.abs_diff(pr_bal), py_jobb.abs_diff(pr_jobb)]
        .into_iter()
        .filter(|&elteres| elteres > 3)
        .count();
    let (x, y, szelesseg, magas, eltero, osszes) = felirat_elteres(&py_sorok, &pr_sorok)?;
    assert!(szelesseg >= 4 && magas >= 4, "a feliratmérés területe túl kicsi");
    // A Qt és a Slint Open Sans raszterei eltérnek; ezért a felirat két szélső oszlopa a mérce,
    // a ±3 px tűrés a rajzolók közti eltérést fedi. A nyers pixeleltérést külön kiírjuk.
    let mut kimenet = std::io::stdout();
    writeln!(
        kimenet,
        "FELULETHUSEG: allapotsor-roviditett-felirat-960 terulet={x},{y},{szelesseg}x{magas} kuszob=64 eltero={szel_elteres}/2 maszkolt_pixel={osszes} metrika=felirat-szelsok"
    )
    .map_err(|hiba| hiba.to_string())?;
    writeln!(
        kimenet,
        "FELULETHUSEG_RASZTER: allapotsor-roviditett-felirat-960 kuszob=64 eltero={eltero}/{osszes}"
    )
    .map_err(|hiba| hiba.to_string())?;
    writeln!(
        kimenet,
        "FELULETHUSEG_FELIRATSZEL: picasapy={py_bal}..{py_jobb} picarust={pr_bal}..{pr_jobb} px_elteres={}/2",
        [py_bal.abs_diff(pr_bal), py_jobb.abs_diff(pr_jobb)]
            .into_iter()
            .max()
            .unwrap_or(0)
    )
    .map_err(|hiba| hiba.to_string())?;
    assert_eq!(szel_elteres, 0, "a felirat széle több mint 3 px-cel eltér");

    proba.app.set_allapot(NYERS.into());
    let regi_sorok = savkep(&proba);
    let (regi_bal, _, regi_jobb, _) = felirat_doboz(&regi_sorok)?;
    let regi_elteres = [py_bal.abs_diff(regi_bal), py_jobb.abs_diff(regi_jobb)]
        .into_iter()
        .filter(|&elteres| elteres > 3)
        .count();
    let (_, _, _, _, regi_pixel, regi_osszes) = felirat_elteres(&py_sorok, &regi_sorok)?;
    writeln!(
        kimenet,
        "FELULETHUSEG_RONTAS: ketvegu-vagas picasapy={py_bal}..{py_jobb} regi={regi_bal}..{regi_jobb} szel_eltero={regi_elteres}/2 pixel_eltero={regi_pixel}/{regi_osszes}"
    )
    .map_err(|hiba| hiba.to_string())?;
    assert_eq!(regi_elteres, 2, "a régi kétvégű vágás nem bukott a feliratmérésen");
    assert!(regi_pixel * 20 >= regi_osszes, "a rontás-próba képpontmérése nem bukott");

    proba.app.set_allapot(KOZEPES.into());
    savkep(&proba);
    let pr_kep = gyoker.join(".tmp/allapotsor-roviditett-960.png");
    let mappa = pr_kep.parent().ok_or("hiányzik a képfájl mappája")?;
    std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    savkep_png(&proba, &pr_kep)?;
    let kepadat = std::fs::read(&pr_kep).map_err(|hiba| hiba.to_string())?;
    for (sorszam, darab) in kepadat.chunks(2000).enumerate() {
        let hexa: String = darab.iter().map(|bajt| format!("{bajt:02x}")).collect();
        let sor = format!("KIADASKEP allapotsor-477 {sorszam} {hexa}\n");
        kimenet
            .write_all(sor.as_bytes())
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}
