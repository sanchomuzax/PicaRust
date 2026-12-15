//! A rövidített állapotsor feliratát a futtatott PicasaPy-képpel méri.

use std::collections::HashSet;
use std::io::Write as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use slint::PhysicalSize;

use super::allapotsor_felulet::{picasapy_proba, png_sorok, sav, savkep, SavSorok, SAV_HATTER};

const NYERS: &str = "AI > JonasBen_he_sits_on_a_ladder_above_the_clouds_with_a_fishing-ro_0291672e-b6c3-4582-8195-fdadc0a71328.png   2023. 05. 10. 16:30:05   896x1344 képpont   807 KB";
const KOZEPES: &str = "JonasBen_he_sits_on_a_ladder_above_the_clouds_with_a_fishi...1672e-b6c3-4582-8195-fdadc0a71328.png   2023. 05. 10. 16:30:05   896x1344 képpont   807 KB";
const KESKENY: &str = "JonasBen_he_sits_on_a_ladder_ab...195-fdadc0a71328.png   2023. 05. 10. 16:30:05   896x1344 képpont   807 KB";

type FeliratDoboz = (usize, usize, usize, usize);
type FeliratInkMeres = (usize, usize, usize, usize, usize, usize);

pub(super) fn felirat_doboz(kep: &SavSorok) -> Result<FeliratDoboz, String> {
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
pub(super) fn felirat_elteres(
    py: &SavSorok,
    pr: &SavSorok,
) -> Result<(usize, usize, usize, usize, usize, usize), String> {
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
            let kulonbseg =
                a.0.abs_diff(b.0)
                    .max(a.1.abs_diff(b.1))
                    .max(a.2.abs_diff(b.2));
            eltero += usize::from(kulonbseg > 64);
            osszes += 1;
        }
    }
    Ok((bal, fent, jobb - bal + 1, lent - fent + 1, eltero, osszes))
}

/// Képpontonként összeveti a két feliratot a másik kép 3x3-as környezetével.
pub(super) fn felirat_ink_elteres(py: &SavSorok, pr: &SavSorok) -> Result<FeliratInkMeres, String> {
    if py.len() != pr.len() || py.is_empty() || py[0].len() != pr[0].len() {
        return Err("a PicasaPy és a PicaRust állapotsorképe eltérő méretű".to_string());
    }
    let (py_bal, py_fent, py_jobb, py_lent) = felirat_doboz(py)?;
    let (pr_bal, pr_fent, pr_jobb, pr_lent) = felirat_doboz(pr)?;
    let x = py_bal.min(pr_bal).saturating_sub(2);
    let y = py_fent.min(pr_fent).saturating_sub(2);
    let jobb = py_jobb.max(pr_jobb).saturating_add(2).min(py[0].len() - 1);
    let lent = py_lent.max(pr_lent).saturating_add(2).min(py.len() - 1);
    let szelesseg = jobb - x + 1;
    let magas = lent - y + 1;
    let masikban_illeszkedik = |kep: &SavSorok, cel: &SavSorok, px: usize, py: usize| {
        (-1_isize..=1).any(|dy| {
            (-1_isize..=1).any(|dx| {
                let jelolt_x = px as isize + dx;
                let jelolt_y = py as isize + dy;
                if jelolt_x < 0 || jelolt_y < 0 {
                    return false;
                }
                let Some(&masik) = cel
                    .get(jelolt_y as usize)
                    .and_then(|sor| sor.get(jelolt_x as usize))
                else {
                    return false;
                };
                let sajat = kep[py][px];
                sajat
                    .0
                    .abs_diff(masik.0)
                    .max(sajat.1.abs_diff(masik.1))
                    .max(sajat.2.abs_diff(masik.2))
                    <= 64
            })
        })
    };
    let mut eltero = HashSet::new();
    for (kep, cel) in [(py, pr), (pr, py)] {
        for py in y..=lent {
            for px in x..=jobb {
                if !masikban_illeszkedik(kep, cel, px, py) {
                    eltero.insert((px, py));
                }
            }
        }
    }
    Ok((x, y, szelesseg, magas, eltero.len(), szelesseg * magas))
}

#[test]
fn a_680_px_es_kilepesi_szelessegek_a_picasapy_qt_meresevel_egyeznek() -> Result<(), String> {
    const FAROK: &str = "   2023. 05. 10. 16:30:05   896x1344 képpont   807 KB";
    const FEJ: &str = "JonasBen_he_sits_on_a_ladder_ab";
    const FAR: &str = "195-fdadc0a71328.png";
    let minta = [
        ("három pont", "...", 10.265625_f64),
        ("változatlan jobb mezők", FAROK, 298.4375),
        ("fej", FEJ, 196.671875),
        ("far", FAR, 131.703125),
        ("teljes vágott sor", KESKENY, 637.078125),
    ];
    let proba = picasapy_proba()?;
    let mut kimenet = std::io::stdout();
    for (nev, szoveg, qt) in minta {
        proba.app.set_allapot(szoveg.into());
        let _kep = savkep(&proba);
        let rust = f64::from(proba.app.get_allapot_szoveg_szelesseg());
        writeln!(
            kimenet,
            "KARAKTERMERES: 680 elem={nev} Qt={qt:.3}px PicaRust={rust:.3}px elteres={:.3}px",
            (qt - rust).abs()
        )
        .map_err(|hiba| hiba.to_string())?;
        assert!(
            (qt - rust).abs() <= 1.0,
            "a(z) {nev} szélessége több mint 1 px-szel tér el: Qt={qt:.3}, PicaRust={rust:.3}"
        );
    }
    writeln!(
        kimenet,
        "KARAKTERMERES_HELY: 680 Qt_fej=198.778px Qt_far=132.519px Qt_farjelolt=131.703px"
    )
    .map_err(|hiba| hiba.to_string())?;
    Ok(())
}

fn picasapy_sor(szelesseg: u32) -> Result<PathBuf, String> {
    crate::kepernyokep::picasapy_referencia_fajl(&format!(
        "allapotsor-roviditett/picasapy-{szelesseg}.png"
    ))
}

#[test]
fn a_roviditett_feliratot_a_picasapy_kepekkel_960_es_680_px_en_merjuk() -> Result<(), String> {
    let mut proba = picasapy_proba()?;
    let kezdet = Instant::now();
    proba.kezelo.allapotsor_utem(&proba.app, kezdet);
    let mut hianyzo_szovegek = Vec::new();
    let mut hianyzo_szelsok = Vec::new();
    let mut py_680 = None;
    let mut kimenet = std::io::stdout();
    for (lepes, (ablakszel, ablakmag, vart)) in [
        (1920, 670, NYERS),
        (1920, 675, NYERS),
        (1920, 680, NYERS),
        (960, 675, KOZEPES),
        (960, 680, KOZEPES),
        (960, 685, KOZEPES),
        (680, 675, KESKENY),
        (680, 680, KESKENY),
        (680, 685, KESKENY),
    ]
    .into_iter()
    .enumerate()
    {
        proba.ablak.set_size(PhysicalSize::new(ablakszel, ablakmag));
        proba.kezelo.allapotsor_utem(
            &proba.app,
            kezdet + Duration::from_millis((lepes as u64 + 1) * 100),
        );
        let szoveg = sav(&proba);
        let pr_sorok = savkep(&proba);
        let py_sorok = png_sorok(&picasapy_sor(ablakszel)?, ablakszel)?;
        let (py_bal, _, py_jobb, _) = felirat_doboz(&py_sorok)?;
        let (pr_bal, _, pr_jobb, _) = felirat_doboz(&pr_sorok)?;
        let szel_elteres = [py_bal.abs_diff(pr_bal), py_jobb.abs_diff(pr_jobb)]
            .into_iter()
            .max()
            .unwrap_or(0);
        let (x, y, szelesseg, magas, eltero, osszes) = felirat_ink_elteres(&py_sorok, &pr_sorok)?;
        assert!(
            szelesseg >= 4 && magas >= 4,
            "a feliratmérés területe túl kicsi"
        );
        let alapmag = if ablakszel == 1920 { 675 } else { 680 };
        if ablakmag == alapmag {
            writeln!(
                kimenet,
                "FELULETHUSEG: allapotsor-{ablakszel} terulet={x},{y},{szelesseg}x{magas} kuszob=64 eltero={eltero}/{osszes}"
            )
            .map_err(|hiba| hiba.to_string())?;
            assert!(
                eltero as f64 / (osszes as f64) < 0.05,
                "az állapotsor felülethűsége átlépte az 5%-ot: {eltero}/{osszes}"
            );
            let (_, _, _, _, nyers_eltero, nyers_osszes) = felirat_elteres(&py_sorok, &pr_sorok)?;
            writeln!(
                kimenet,
                "FELULETHUSEG-NYERS: allapotsor-{ablakszel} kuszob=64 eltero={nyers_eltero}/{nyers_osszes}"
            )
            .map_err(|hiba| hiba.to_string())?;
            writeln!(
                kimenet,
                "FELULETHUSEG-SZEL: allapotsor-{ablakszel} picasapy={py_bal}..{py_jobb} picarust={pr_bal}..{pr_jobb} elteres_px={}/2 kuszob_px=1",
                [py_bal.abs_diff(pr_bal), py_jobb.abs_diff(pr_jobb)]
                    .into_iter()
                    .max()
                    .unwrap_or(0)
            )
            .map_err(|hiba| hiba.to_string())?;
            assert!(
                [py_bal.abs_diff(pr_bal), py_jobb.abs_diff(pr_jobb)]
                    .into_iter()
                    .all(|elteres| elteres <= 1),
                "az állapotsor tintaszéle több mint 1 px-cel eltér: PicasaPy={py_bal}..{py_jobb}, PicaRust={pr_bal}..{pr_jobb}"
            );
        }
        if szoveg != vart {
            hianyzo_szovegek.push(format!(
                "{ablakszel}x{ablakmag}: PicaRust={szoveg:?}, PicasaPy={vart:?}"
            ));
        }
        if szel_elteres > 1 {
            hianyzo_szelsok.push(format!(
                "{ablakszel}x{ablakmag}: PicasaPy={py_bal}..{py_jobb}, PicaRust={pr_bal}..{pr_jobb}"
            ));
        }
        if ablakszel == 680 {
            py_680 = Some(py_sorok);
        }
    }
    assert!(
        hianyzo_szovegek.is_empty(),
        "a rövidített felirat eltér a futtatott PicasaPy-től:\n{}",
        hianyzo_szovegek.join("\n")
    );
    assert!(
        hianyzo_szelsok.is_empty(),
        "a felirat széle több mint 1 px-cel eltér:\n{}",
        hianyzo_szelsok.join("\n")
    );

    let py_680 = py_680.ok_or("nem készült 680 px-es PicasaPy-felvétel")?;
    proba.ablak.set_size(PhysicalSize::new(680, 680));
    proba.app.set_allapot(NYERS.into());
    let regi_sorok = savkep(&proba);
    let (py_bal, _, py_jobb, _) = felirat_doboz(&py_680)?;
    let (regi_bal, _, regi_jobb, _) = felirat_doboz(&regi_sorok)?;
    let (_, _, _, _, regi_pixel, regi_osszes) = felirat_ink_elteres(&py_680, &regi_sorok)?;
    writeln!(
        kimenet,
        "FELULETHUSEG-RONTAS: ketvegu-vagas-680 picasapy={py_bal}..{py_jobb} regi={regi_bal}..{regi_jobb} px_eltero={regi_pixel}/{regi_osszes}"
    )
    .map_err(|hiba| hiba.to_string())?;
    assert!(
        regi_pixel as f64 / (regi_osszes as f64) >= 0.05,
        "a 680 px-es kétvégű levágás nem lépte át az 5%-os metrikát: {regi_pixel}/{regi_osszes}"
    );
    Ok(())
}
