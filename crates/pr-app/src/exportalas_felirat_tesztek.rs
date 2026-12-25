//! A mentett felirat az exportált képen (#814). Az export a közös `szoveg_rajz` rajzolóval beégeti a
//! bekapcsolt feliratot a lánc és a vágás után, a tükrözés és a forgatás előtt, ahogy a PicasaPy
//! szerkesztője és a diavetítés mutatja. A mérce a PicasaPy `apply_text_overlay` rajzolója
//! (`referencia/picasapy-export-felirat/`, `tests/export_felirat_picasapy.py`).

use super::*;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use pr_render::lanc::szoveg::{SzovegBlokk, SzovegErtek};
use std::fs;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A 640x480-as forrásból exportált esetek: (fájlnév, méretkorlát).
const ESETEK: [(&str, Option<u32>); 6] = [
    ("sima.jpg", None),
    ("kikapcsolt.jpg", None),
    ("nincs-szoveg.jpg", None),
    ("forgatott.jpg", None),
    ("vagott.jpg", None),
    ("atmeretezett.jpg", Some(320)),
];
/// Ezeknek nincs bekapcsolt feliratuk: bájthű másolatként mennek ki.
const MASOLATOK: [&str; 2] = ["kikapcsolt.jpg", "nincs-szoveg.jpg"];
/// A 4200x3000-es, kétszínű forrásból exportált esetek (a mérce-előállító ugyanezt a hátteret rajzolja).
const NAGY_ESETEK: [(&str, Option<u32>); 2] = [("nagy.png", None), ("nagy-vagott.png", None)];
/// A forrás EXIF-gyártója: az újrakódolt kimenetben is meg kell lennie.
const EXIF_GYARTO: &[u8] = b"PicaRustProba";

struct Tar(PathBuf);

impl Tar {
    fn uj(nev: &str) -> Result<Self, String> {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let gyoker =
            std::env::temp_dir().join(format!("pr-exp-felirat-{nev}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&gyoker);
        fs::create_dir_all(&gyoker).map_err(|e| e.to_string())?;
        Ok(Self(gyoker))
    }
}

impl Drop for Tar {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn merce_fajl(nev: &str) -> Result<PathBuf, String> {
    picasapy_referencia_fajl(&format!("picasapy-export-felirat/{nev}"))
}

fn merce_ini() -> Result<String, String> {
    fs::read_to_string(merce_fajl("ini.txt")?).map_err(|e| e.to_string())
}

/// Az ini a `text=` és `textactive=` sorok nélkül: a felirat nélküli iker mappa tartalma.
fn felirat_nelkul(ini: &str) -> String {
    ini.lines()
        .filter(|s| !s.starts_with("text=") && !s.starts_with("textactive="))
        .map(|s| format!("{s}\n"))
        .collect()
}

/// A forráskép minden eset nevén, a megadott ini-vel, majd az export.
fn exportal_keszletet(
    mappa: &Path,
    ini: &str,
    forras: &Path,
    esetek: &[(&str, Option<u32>)],
) -> Result<Vec<PathBuf>, String> {
    let forrasmappa = mappa.join("forras");
    fs::create_dir_all(&forrasmappa).map_err(|e| e.to_string())?;
    fs::write(forrasmappa.join(".picasa.ini"), ini).map_err(|e| e.to_string())?;
    esetek
        .iter()
        .map(|&(nev, max_meret)| {
            let cel_forras = forrasmappa.join(nev);
            fs::copy(forras, &cel_forras).map_err(|e| e.to_string())?;
            let elem = Elem {
                forras: cel_forras,
                taken_at_override: None,
            };
            let b = Beallitasok {
                max_meret,
                ..Default::default()
            };
            let mut j = exportal(&[elem], &mappa.join(format!("cel-{nev}")), &b);
            match (j.hibas.is_empty(), j.kesz.pop()) {
                (true, Some(ut)) => Ok(ut),
                _ => Err(format!("az export hibás: {nev}: {:?}", j.okok)),
            }
        })
        .collect()
}

fn rgb(ut: &Path) -> Result<RgbImage, String> {
    image::open(ut)
        .map(|k| k.into_rgb8())
        .map_err(|e| format!("{}: {e}", ut.display()))
}

fn blokkok(ini: &str, nev: &str) -> Result<Vec<SzovegBlokk>, String> {
    let dokumentum = IniDocument::parse(ini.as_bytes()).map_err(|e| e.to_string())?;
    let szakasz = dokumentum.section(nev).ok_or("nincs szakasz")?;
    match szakasz.get("text").map(SzovegErtek::ertelmez) {
        Some(SzovegErtek::Blokkok(b)) => Ok(b),
        masik => Err(format!("a mérce felirata nem olvasható: {masik:?}")),
    }
}

/// A `vagott.jpg` felirata középre igazított: a PicasaPy a tárolt pontot a sor közepének veszi,
/// mi (#843) az eredeti Picasát követve a doboz bal felső sarkának. A mércével való
/// összevetéshez a pont a sor fél szélességével (269,2 képpont az 512 széles vágott képen)
/// balra kerül: 0,5 - 269,2 / 2 / 512 = 0,237106.
fn picasapy_helyere(ini: &str) -> String {
    ini.replace("0.500000,0.300000,0.133333", "0.237106,0.300000,0.133333")
}

/// Az a téglalap, ahol a kettő bármely csatornában 32-nél többel eltér: (x0, y0, x1, y1).
fn kulonbseg(a: &RgbImage, b: &RgbImage) -> Option<(u32, u32, u32, u32)> {
    a.enumerate_pixels()
        .zip(b.pixels())
        .filter(|((_, _, p), q)| p.0.iter().zip(q.0).any(|(x, y)| x.abs_diff(y) > 32))
        .fold(None, |d, ((x, y, _), _)| egyesit(d, Some((x, y, x, y))))
}

fn egyesit(
    a: Option<(u32, u32, u32, u32)>,
    b: Option<(u32, u32, u32, u32)>,
) -> Option<(u32, u32, u32, u32)> {
    match (a, b) {
        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))),
        (a, b) => a.or(b),
    }
}

/// A felirat tartalmát fedő téglalapon mért eltérés 64-es küszöbön.
fn elteres(
    a: &RgbImage,
    b: &RgbImage,
    (x0, y0, x1, y1): (u32, u32, u32, u32),
) -> Result<crate::kepernyokep::KepElteres, String> {
    let resz = |k: &RgbImage| imageops::crop_imm(k, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image();
    kepek_osszevetese(&resz(a), &resz(b), 64)
}

fn felulethuseg_sor(
    nev: &str,
    (x0, y0, x1, y1): (u32, u32, u32, u32),
    e: &crate::kepernyokep::KepElteres,
) -> Result<(), String> {
    // közvetlenül a kimenetre, hogy a tesztkeret zöld futásnál se nyelje el
    let sor = format!(
        "FELULETHUSEG: export-felirat-{nev} terulet={x0},{y0},{}x{} kuszob=64 eltero={}/{}\n",
        x1 - x0 + 1,
        y1 - y0 + 1,
        e.eltero_pixel,
        e.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|h| h.to_string())
}

#[test]
fn a_mentett_felirat_rakerul_az_exportalt_kepre_a_picasapy_rajzoloja_szerint_814(
) -> Result<(), String> {
    let tar = Tar::uj("kepen")?;
    let ini = picasapy_helyere(&merce_ini()?);
    let forras = merce_fajl("forras.jpg")?;
    let feliratos = exportal_keszletet(&tar.0.join("feliratos"), &ini, &forras, &ESETEK)?;
    let csupasz = felirat_nelkul(&ini);
    let csupasz = exportal_keszletet(&tar.0.join("csupasz"), &csupasz, &forras, &ESETEK)?;

    for ((&(nev, _), ut), iker) in ESETEK.iter().zip(&feliratos).zip(&csupasz) {
        let (kimenet, nelkule) = (rgb(ut)?, rgb(iker)?);
        if MASOLATOK.contains(&nev) {
            assert_eq!(
                kimenet, nelkule,
                "{nev}: kikapcsolt vagy hiányzó felirat mellett változott a kép"
            );
            continue;
        }
        let torzs = nev.trim_end_matches(".jpg");
        let merce = rgb(&merce_fajl(&format!("ref-{torzs}.png"))?)?;
        assert_eq!(
            kimenet.dimensions(),
            merce.dimensions(),
            "{nev}: a méret eltér"
        );
        let felirat_helye = kulonbseg(&kimenet, &nelkule)
            .ok_or_else(|| format!("{nev}: a felirat nincs az exportált képen"))?;
        let d = egyesit(Some(felirat_helye), kulonbseg(&merce, &nelkule)).ok_or("nincs terület")?;
        let e = elteres(&kimenet, &merce, d)?;
        felulethuseg_sor(torzs, d, &e)?;
        assert!(
            e.eltero_arany() <= 0.05,
            "{nev}: eltér a PicasaPy-tól: {e:?} ({d:?})"
        );
        // ellenpróba: felirat nélkül ugyanez a mérés elbukik
        let nelkuli = elteres(&nelkule, &merce, d)?;
        assert!(
            nelkuli.eltero_arany() > 0.05,
            "{nev}: az összevetés vak a feliratra: {nelkuli:?}"
        );
    }
    Ok(())
}

#[test]
fn a_feliratos_jpeg_ujrakodolva_megy_ki_a_felirat_nelkuli_bajthu_masolat_marad_814(
) -> Result<(), String> {
    let tar = Tar::uj("masolat")?;
    let ini = merce_ini()?;
    let forras = merce_fajl("forras.jpg")?;
    let kimenetek = exportal_keszletet(&tar.0, &ini, &forras, &ESETEK)?;
    let forras = fs::read(forras).map_err(|e| e.to_string())?;
    for (&(nev, _), ut) in ESETEK.iter().zip(&kimenetek) {
        let bajtok = fs::read(ut).map_err(|e| e.to_string())?;
        assert_eq!(
            bajtok == forras,
            MASOLATOK.contains(&nev),
            "{nev}: a másolás és az újrakódolás nem a felirat szerint dől el"
        );
        // a metaadat az újrakódolt kimenetbe is átkerül (#787)
        assert!(
            bajtok.windows(EXIF_GYARTO.len()).any(|r| r == EXIF_GYARTO),
            "{nev}: az EXIF elveszett"
        );
    }
    Ok(())
}

#[test]
fn a_nagy_kepen_a_korvonal_a_szerkesztoben_latottal_aranyos_814() -> Result<(), String> {
    let tar = Tar::uj("nagy")?;
    let ini = merce_ini()?;
    let forras = tar.0.join("nagy-forras.png");
    RgbImage::from_fn(4200, 3000, |x, _| {
        image::Rgb(if x < 2100 {
            [40, 80, 90]
        } else {
            [90, 60, 110]
        })
    })
    .save(&forras)
    .map_err(|e| e.to_string())?;
    let feliratos = exportal_keszletet(&tar.0.join("feliratos"), &ini, &forras, &NAGY_ESETEK)?;
    let csupasz = felirat_nelkul(&ini);
    let csupasz = exportal_keszletet(&tar.0.join("csupasz"), &csupasz, &forras, &NAGY_ESETEK)?;

    for ((&(nev, _), ut), iker) in NAGY_ESETEK.iter().zip(&feliratos).zip(&csupasz) {
        let torzs = nev.trim_end_matches(".png");
        let merce = rgb(&merce_fajl(&format!("ref-{torzs}.png"))?)?;
        // a mérce a szerkesztő 2560-as előnézete: az exportot ugyanekkorára kicsinyítjük
        let (szel, mag) = merce.dimensions();
        let kicsi = |k: &RgbImage| terulet_atmeretez(k, szel, mag);
        let teljes_nelkule = rgb(iker)?;
        let (kimenet, nelkule) = (kicsi(&rgb(ut)?), kicsi(&teljes_nelkule));
        let felirat_helye = kulonbseg(&kimenet, &nelkule)
            .ok_or_else(|| format!("{nev}: a felirat nincs az exportált képen"))?;
        let d = egyesit(Some(felirat_helye), kulonbseg(&merce, &nelkule)).ok_or("nincs terület")?;
        let e = elteres(&kimenet, &merce, d)?;
        felulethuseg_sor(torzs, d, &e)?;
        assert!(
            e.eltero_arany() <= 0.05,
            "{nev}: eltér a PicasaPy-tól: {e:?} ({d:?})"
        );
        // ellenpróba: nem arányosított (8 képpontos) körvonallal a mérés elbukik
        let vekony =
            pr_render::szoveg_rajz::felirat_rajzolas(&teljes_nelkule, &blokkok(&ini, nev)?);
        let v = elteres(&kicsi(&vekony), &merce, d)?;
        assert!(
            v.eltero_arany() > 0.05,
            "{nev}: az összevetés vak a körvonal vastagságára: {v:?}"
        );
        let nelkuli = elteres(&nelkule, &merce, d)?;
        assert!(
            nelkuli.eltero_arany() > 0.05,
            "{nev}: az összevetés vak a feliratra: {nelkuli:?}"
        );
    }
    Ok(())
}
