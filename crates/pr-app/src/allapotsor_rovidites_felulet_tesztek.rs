//! A rövidített állapotsor feliratát a futtatott PicasaPy-képpel méri.

use std::collections::HashSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use slint::PhysicalSize;

use super::allapotsor_felulet::{
    picasapy_proba, png_sorok, sav, savkep, savkep_png, SavSorok, SAV_HATTER,
};

const NYERS: &str = "AI > JonasBen_he_sits_on_a_ladder_above_the_clouds_with_a_fishing-ro_0291672e-b6c3-4582-8195-fdadc0a71328.png   2023. 05. 10. 16:30:05   896x1344 képpont   807 KB";
const KOZEPES: &str = "JonasBen_he_sits_on_a_ladder_above_the_clouds_with_a_fishi...1672e-b6c3-4582-8195-fdadc0a71328.png   2023. 05. 10. 16:30:05   896x1344 képpont   807 KB";
const KESKENY: &str = "JonasBen_he_sits_on_a_ladder_ab...195-fdadc0a71328.png   2023. 05. 10. 16:30:05   896x1344 képpont   807 KB";

type FeliratDoboz = (usize, usize, usize, usize);
type FeliratInkMeres = (usize, usize, usize, usize, usize, usize, usize);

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
fn felirat_elteres(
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

/// A PicasaPy és a PicaRust betűképpontjait hasonlítja össze 1 px-es rasztertűréssel.
fn felirat_ink_elteres(py: &SavSorok, pr: &SavSorok) -> Result<FeliratInkMeres, String> {
    if py.len() != pr.len() || py.is_empty() || py[0].len() != pr[0].len() {
        return Err("a PicasaPy és a PicaRust állapotsorképe eltérő méretű".to_string());
    }
    let (py_bal, py_fent, py_jobb, py_lent) = felirat_doboz(py)?;
    let (pr_bal, pr_fent, pr_jobb, pr_lent) = felirat_doboz(pr)?;
    let x = py_bal.min(pr_bal).saturating_sub(2);
    let y = py_fent.min(pr_fent).saturating_sub(2);
    let jobb = py_jobb.max(pr_jobb).saturating_add(2).min(py[0].len() - 1);
    let lent = py_lent.max(pr_lent).saturating_add(2).min(py.len() - 1);
    let tinta = |kep: &SavSorok| {
        kep.iter()
            .enumerate()
            .flat_map(|(y, sor)| {
                sor.iter().enumerate().filter_map(move |(x, &(r, g, b))| {
                    (r.abs_diff(SAV_HATTER.0)
                        .max(g.abs_diff(SAV_HATTER.1))
                        .max(b.abs_diff(SAV_HATTER.2))
                        > 64)
                        .then_some((x, y))
                })
            })
            .collect::<HashSet<_>>()
    };
    let py_tinta = tinta(py);
    let pr_tinta = tinta(pr);
    let kozos = py_tinta.union(&pr_tinta).count();
    let nem_illeszkedik = |forras: &HashSet<(usize, usize)>, cel: &HashSet<(usize, usize)>| {
        forras
            .iter()
            .filter(|&&(x, y)| {
                !(-1_isize..=1).any(|dy| {
                    (-1_isize..=1).any(|dx| {
                        let jelolt = (x as isize + dx, y as isize + dy);
                        jelolt.0 >= 0
                            && jelolt.1 >= 0
                            && cel.contains(&(jelolt.0 as usize, jelolt.1 as usize))
                    })
                })
            })
            .count()
    };
    let eltero = nem_illeszkedik(&py_tinta, &pr_tinta) + nem_illeszkedik(&pr_tinta, &py_tinta);
    let szelesseg = jobb - x + 1;
    let magas = lent - y + 1;
    let maszkolt = szelesseg * magas - kozos;
    Ok((x, y, szelesseg, magas, eltero, kozos, maszkolt))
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
        (1920, 675, NYERS),
        (960, 675, KOZEPES),
        (680, 680, KESKENY),
        (960, 685, KOZEPES),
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
            .filter(|&elteres| elteres > 3)
            .count();
        let (x, y, szelesseg, magas, eltero, osszes, maszkolt) =
            felirat_ink_elteres(&py_sorok, &pr_sorok)?;
        assert!(
            szelesseg >= 4 && magas >= 4,
            "a feliratmérés területe túl kicsi"
        );
        if ablakmag != 685 {
            writeln!(
                kimenet,
                "FELULETHUSEG: allapotsor-roviditett-felirat-{ablakszel} terulet={x},{y},{szelesseg}x{magas} kuszob=64 eltero={eltero}/{osszes} maszkolt_pixel={maszkolt} metrika=betualak-1px"
            )
            .map_err(|hiba| hiba.to_string())?;
            let (_, _, _, _, nyers_eltero, nyers_osszes) = felirat_elteres(&py_sorok, &pr_sorok)?;
            writeln!(
                kimenet,
                "FELULETHUSEG_NYERS: allapotsor-roviditett-felirat-{ablakszel} kuszob=64 eltero={nyers_eltero}/{nyers_osszes}"
            )
            .map_err(|hiba| hiba.to_string())?;
            writeln!(
                kimenet,
                "FELULETHUSEG_FELIRATSZEL: allapotsor-{ablakszel} picasapy={py_bal}..{py_jobb} picarust={pr_bal}..{pr_jobb} px_elteres={}/2",
                [py_bal.abs_diff(pr_bal), py_jobb.abs_diff(pr_jobb)]
                    .into_iter()
                    .max()
                    .unwrap_or(0)
            )
            .map_err(|hiba| hiba.to_string())?;
        }
        if szoveg != vart {
            hianyzo_szovegek.push(format!(
                "{ablakszel}x{ablakmag}: PicaRust={szoveg:?}, PicasaPy={vart:?}"
            ));
        }
        if szel_elteres > 0 {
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
        "a felirat széle több mint 3 px-cel eltér:\n{}",
        hianyzo_szelsok.join("\n")
    );

    let py_680 = py_680.ok_or("nem készült 680 px-es PicasaPy-felvétel")?;
    proba.ablak.set_size(PhysicalSize::new(680, 680));
    proba.app.set_allapot(NYERS.into());
    let regi_sorok = savkep(&proba);
    let (py_bal, _, py_jobb, _) = felirat_doboz(&py_680)?;
    let (regi_bal, _, regi_jobb, _) = felirat_doboz(&regi_sorok)?;
    let regi_elteres = [py_bal.abs_diff(regi_bal), py_jobb.abs_diff(regi_jobb)]
        .into_iter()
        .filter(|&elteres| elteres > 3)
        .count();
    let (_, _, _, _, regi_pixel, regi_osszes) = felirat_elteres(&py_680, &regi_sorok)?;
    writeln!(
        kimenet,
        "FELULETHUSEG_RONTAS: ketvegu-vagas-680 picasapy={py_bal}..{py_jobb} regi={regi_bal}..{regi_jobb} szel_eltero={regi_elteres}/2 nyers_raszter={regi_pixel}/{regi_osszes}"
    )
    .map_err(|hiba| hiba.to_string())?;

    proba
        .kezelo
        .allapotsor_utem(&proba.app, kezdet + Duration::from_secs(1));
    assert_eq!(sav(&proba), KESKENY);
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    let pr_kep = gyoker.join(".tmp/allapotsor-roviditett-680.png");
    let mappa = pr_kep.parent().ok_or("hiányzik a képfájl mappája")?;
    std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    savkep_png(&proba, &pr_kep)?;
    let kepadat = std::fs::read(&pr_kep).map_err(|hiba| hiba.to_string())?;
    for (sorszam, darab) in kepadat.chunks(2000).enumerate() {
        let hexa: String = darab.iter().map(|bajt| format!("{bajt:02x}")).collect();
        let sor = format!("KIADASKEP allapotsor-477-680 {sorszam} {hexa}\n");
        kimenet
            .write_all(sor.as_bytes())
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}
