//! A mentett felirat az exportált képen (#814). Az export a közös `szoveg_rajz` rajzolóval beégeti a
//! bekapcsolt feliratot a lánc és a vágás után, a tükrözés és a forgatás előtt, ahogy a PicasaPy
//! szerkesztője és a diavetítés mutatja. A mérce a PicasaPy `apply_text_overlay` rajzolója
//! (`referencia/picasapy-export-felirat/`, `tests/export_felirat_picasapy.py`).

use super::*;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use image::imageops;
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

/// A mércefájl Windowson CRLF sorvéggel jön a tárból: a próbák LF-fel számolnak.
fn merce_ini() -> Result<String, String> {
    fs::read_to_string(merce_fajl("ini.txt")?)
        .map(|ini| ini.replace("\r\n", "\n"))
        .map_err(|e| e.to_string())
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
fn a_forgatott_aszimmetrikusan_vagott_export_felirata_a_szerkesztoevel_egyezik_814(
) -> Result<(), String> {
    let tar = Tar::uj("forgatott-aszim-vagas")?;
    let forras = merce_fajl("forras.jpg")?;
    let ini = picasapy_helyere(&merce_ini()?);
    let vagott = ini
        .split("[vagott.jpg]\n")
        .nth(1)
        .ok_or("hiányzik a vágott referencia szakasza")?
        .split("\n[")
        .next()
        .ok_or("üres a vágott referencia szakasza")?;
    let forgatott_ini = format!("[forgatott-vagott.jpg]\nrotate=rotate(1)\n{vagott}\n");
    let feliratos = exportal_keszletet(
        &tar.0.join("feliratos"),
        &forgatott_ini,
        &forras,
        &[("forgatott-vagott.jpg", None)],
    )?;
    let csupasz_ini = felirat_nelkul(&forgatott_ini);
    let csupasz = exportal_keszletet(
        &tar.0.join("csupasz"),
        &csupasz_ini,
        &forras,
        &[("forgatott-vagott.jpg", None)],
    )?;

    let kimenet = rgb(&feliratos[0])?;
    let nelkule = rgb(&csupasz[0])?;
    let merce = imageops::rotate90(&rgb(&merce_fajl("ref-vagott.png")?)?);
    assert_eq!(kimenet.dimensions(), (384, 512));
    assert_eq!(kimenet.dimensions(), merce.dimensions());
    let d = egyesit(kulonbseg(&kimenet, &nelkule), kulonbseg(&merce, &nelkule))
        .ok_or("a forgatott vágás feliratának nincs mérhető területe")?;
    let e = elteres(&kimenet, &merce, d)?;
    felulethuseg_sor("forgatott-aszim-vagas", d, &e)?;
    assert!(
        e.eltero_arany() <= 0.05,
        "forgatás és aszimmetrikus vágás együtt eltér a szerkesztőtől: {e:?} ({d:?})"
    );

    // Ellenpróba: a szöveg 10%-kal eltolva már át kell lépje az elfogadási küszöböt.
    let hibas_ini = forgatott_ini.replace("0.237106,0.300000", "0.337106,0.300000");
    let hibas = exportal_keszletet(
        &tar.0.join("hibas-hely"),
        &hibas_ini,
        &forras,
        &[("forgatott-vagott.jpg", None)],
    )?;
    let e_hibas = elteres(&rgb(&hibas[0])?, &merce, d)?;
    let ellenproba = format!(
        "ELLENPROBA: export-felirat-forgatott-aszim-vagas-rossz-hely kuszob=5% eltero={}/{} ({:.2}%)\n",
        e_hibas.eltero_pixel,
        e_hibas.osszes_pixel,
        e_hibas.eltero_arany() * 100.0
    );
    std::io::stdout()
        .write_all(ellenproba.as_bytes())
        .map_err(|h| h.to_string())?;
    assert!(
        e_hibas.eltero_arany() > 0.05,
        "az 5%-os küszöb nem fogta meg a hibás felirathelyet: {e_hibas:?}"
    );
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
        let ellenproba = format!(
            "ELLENPROBA: export-felirat-{torzs}-leptetetlen-korvonal kuszob=5% eltero={}/{} ({:.2}%)\n",
            v.eltero_pixel,
            v.osszes_pixel,
            v.eltero_arany() * 100.0
        );
        std::io::stdout()
            .write_all(ellenproba.as_bytes())
            .map_err(|h| h.to_string())?;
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

#[test]
fn tobb_felirat_egy_kepen_es_felig_atlatszo_korvonal_az_exportban_814_maradek() -> Result<(), String>
{
    use pr_render::lanc::szoveg::sorosit;

    let tar = Tar::uj("tobb-felirat")?;
    let forras = merce_fajl("forras.jpg")?;

    let mut felso = SzovegBlokk::uj("Felső felirat".to_owned(), 0.08, 0.12);
    felso.meret = 42.0 / 360.0;
    felso.kitolto_argb = 0xffff_dc28;
    felso.korvonal_argb = 0xff00_0000;
    felso.korvonal_vastagsag = 1.0;

    let mut also = SzovegBlokk::uj("IIII".to_owned(), 0.12, 0.65);
    also.meret = 120.0 / 360.0;
    also.kitolto_argb = 0xffff_ffff;
    also.korvonal_argb = 0xffff_0000;
    also.korvonal_vastagsag = 1.0;
    also.atlatszosag = 0.5;

    let ini_ketto = format!(
        "[kep.jpg]\ntext={}\ntextactive=1\n",
        sorosit(&[felso.clone(), also.clone()])
    );
    let ini_csak_felso = format!("[kep.jpg]\ntext={}\ntextactive=1\n", sorosit(&[felso]));
    let ini_csak_also = format!("[kep.jpg]\ntext={}\ntextactive=1\n", sorosit(&[also]));
    let ini_ures = "[kep.jpg]\n".to_owned();

    let ki_ketto = exportal_keszletet(
        &tar.0.join("ketto"),
        &ini_ketto,
        &forras,
        &[("kep.jpg", None)],
    )?;
    let ki_felso = exportal_keszletet(
        &tar.0.join("felso"),
        &ini_csak_felso,
        &forras,
        &[("kep.jpg", None)],
    )?;
    let ki_also = exportal_keszletet(
        &tar.0.join("also"),
        &ini_csak_also,
        &forras,
        &[("kep.jpg", None)],
    )?;
    let ki_ures = exportal_keszletet(
        &tar.0.join("ures"),
        &ini_ures,
        &forras,
        &[("kep.jpg", None)],
    )?;

    let (ketto, csak_felso, csak_also, ures) = (
        rgb(&ki_ketto[0])?,
        rgb(&ki_felso[0])?,
        rgb(&ki_also[0])?,
        rgb(&ki_ures[0])?,
    );
    let felso_doboz =
        kulonbseg(&csak_felso, &ures).ok_or("nincs felső felirat a külön próbaképen")?;
    let also_doboz = kulonbseg(&csak_also, &ures).ok_or("nincs alsó felirat a külön próbaképen")?;
    assert!(felso_doboz.3 < also_doboz.1, "a két felirat átfedi egymást");

    // mindkét felirat ott van az exporton: egyik összehasonlításnál a másik sávja azonos marad
    let f_e = elteres(&ketto, &csak_felso, felso_doboz)?;
    assert!(
        f_e.eltero_arany() <= 0.01,
        "a felső felirat sérült: {f_e:?}"
    );
    let a_e = elteres(&ketto, &csak_also, also_doboz)?;
    assert!(
        a_e.eltero_arany() <= 0.01,
        "az alsó felirat sérült: {a_e:?}"
    );

    let f_ures = elteres(&ketto, &ures, felso_doboz)?;
    assert!(f_ures.eltero_arany() > 0.10, "hiányzik a felső felirat");
    let a_ures = elteres(&ketto, &ures, also_doboz)?;
    assert!(a_ures.eltero_arany() > 0.10, "hiányzik az alsó felirat");

    // félig átlátszó, piros körvonalas fehér szöveg a közös égetőn: a fehér belsején nem üt át a piros
    let fekete = RgbImage::from_pixel(400, 200, image::Rgb([0, 0, 0]));
    let mut felem = SzovegBlokk::uj("III".to_owned(), 0.1, 0.1);
    felem.meret = 0.6;
    felem.atlatszosag = 0.5;
    felem.korvonal_argb = 0xffff_0000;
    felem.korvonal_vastagsag = 1.0;
    let felem_rgb = felirat_raegetese(fekete, &[felem], 400);
    let atuto = felem_rgb
        .pixels()
        .filter(|p| p.0[0] > 145 && p.0[1] > 95 && p.0[2] > 95)
        .count();
    assert_eq!(
        atuto, 0,
        "a piros körvonal átüt a félig átlátszó kitöltésen"
    );
    Ok(())
}

#[test]
fn tukrozott_kepen_a_felirat_a_keppel_egyutt_tukrozodik_az_exportban_814_maradek(
) -> Result<(), String> {
    let tar = Tar::uj("tukrozott")?;
    let ini = merce_ini()?;
    let sima_text = ini
        .lines()
        .find(|s| s.starts_with("text="))
        .ok_or("nincs sima text=")?;
    let forras = merce_fajl("forras.jpg")?;
    let merce = rgb(&merce_fajl("ref-sima.png")?)?;
    let forras_kep = rgb(&forras)?;
    let d_sima = kulonbseg(&merce, &forras_kep).ok_or("nincs referencia-különbség")?;

    let egyedi_ini = format!(
        "[vizszintes.jpg]\nflipped=flipped(1)\n{sima_text}\ntextactive=1\n\
         [fuggoleges.jpg]\nflipped=flipped(2)\n{sima_text}\ntextactive=1\n\
         [mindketto.jpg]\nflipped=flipped(1)\nrotate=rotate(1)\n{sima_text}\ntextactive=1\n"
    );
    let csupasz = "[vizszintes.jpg]\nflipped=flipped(1)\n\
                   [fuggoleges.jpg]\nflipped=flipped(2)\n\
                   [mindketto.jpg]\nflipped=flipped(1)\nrotate=rotate(1)\n";
    let esetek = [
        ("vizszintes.jpg", None),
        ("fuggoleges.jpg", None),
        ("mindketto.jpg", None),
    ];
    let feliratos = exportal_keszletet(&tar.0.join("feliratos"), &egyedi_ini, &forras, &esetek)?;
    let nelkule = exportal_keszletet(&tar.0.join("csupasz"), csupasz, &forras, &esetek)?;

    for ((&(nev, _), ut), iker) in esetek.iter().zip(&feliratos).zip(&nelkule) {
        let (kimenet, iker_kep) = (rgb(ut)?, rgb(iker)?);
        let hely =
            kulonbseg(&kimenet, &iker_kep).ok_or_else(|| format!("{nev}: hiányzik a felirat"))?;
        let vissza = match nev {
            "vizszintes.jpg" => {
                assert!(
                    hely.0 >= 200,
                    "vízszintes tükrözés után bal oldalon maradt: {hely:?}"
                );
                imageops::flip_horizontal(&kimenet)
            }
            "fuggoleges.jpg" => {
                assert!(
                    hely.1 >= 240,
                    "függőleges tükrözés után felül maradt: {hely:?}"
                );
                imageops::flip_vertical(&kimenet)
            }
            _ => {
                assert_eq!(kimenet.dimensions(), (480, 640));
                imageops::flip_horizontal(&imageops::rotate270(&kimenet))
            }
        };
        let torzs = nev.trim_end_matches(".jpg");
        let e = elteres(&vissza, &merce, d_sima)?;
        felulethuseg_sor(&format!("tukrozott-{torzs}"), d_sima, &e)?;
        assert!(
            e.eltero_arany() <= 0.05,
            "{nev}: eltér a PicasaPy-tól: {e:?}"
        );
    }
    Ok(())
}

#[test]
fn vizjel_es_felirat_egyutt_kerul_az_exportalt_kepre_814_maradek() -> Result<(), String> {
    let tar = Tar::uj("vizjel-felirat")?;
    let ini = merce_ini()?;
    let forras = merce_fajl("forras.jpg")?;
    let merce = rgb(&merce_fajl("ref-sima.png")?)?;
    let sima_text = ini
        .lines()
        .find(|s| s.starts_with("text="))
        .ok_or("nincs sima text=")?;
    let ini_feliratos = format!(
        "[sima.jpg]\n{sima_text}\ntextactive=1\n\
         [forgatott.jpg]\nrotate=rotate(1)\n{sima_text}\ntextactive=1\n"
    );
    let ini_csupasz = "[sima.jpg]\n[forgatott.jpg]\nrotate=rotate(1)\n";

    let export_egy =
        |mappa: &str, ini_sz: &str, vizjel: Option<&str>| -> Result<(PathBuf, PathBuf), String> {
            let fm = tar.0.join(mappa);
            fs::create_dir_all(&fm).map_err(|e| e.to_string())?;
            fs::write(fm.join(".picasa.ini"), ini_sz).map_err(|e| e.to_string())?;
            let sima = fm.join("sima.jpg");
            let forg = fm.join("forgatott.jpg");
            fs::copy(&forras, &sima).map_err(|e| e.to_string())?;
            fs::copy(&forras, &forg).map_err(|e| e.to_string())?;
            let b = Beallitasok {
                vizjel: vizjel.map(str::to_owned),
                ..Default::default()
            };
            let cel = tar.0.join(format!("cel-{mappa}"));
            let j = exportal(
                &[
                    Elem {
                        forras: sima,
                        taken_at_override: None,
                    },
                    Elem {
                        forras: forg,
                        taken_at_override: None,
                    },
                ],
                &cel,
                &b,
            );
            assert!(j.hibas.is_empty() && j.kesz.len() == 2, "{:?}", j.okok);
            Ok((cel.join("sima.jpg"), cel.join("forgatott.jpg")))
        };

    let (mindketto_s, mindketto_f) = export_egy("mindketto", &ini_feliratos, Some("PicaRust"))?;
    let (csak_felirat_s, csak_felirat_f) = export_egy("felirat", &ini_feliratos, None)?;
    let (csak_vizjel_s, csak_vizjel_f) = export_egy("vizjel", ini_csupasz, Some("PicaRust"))?;
    let (ures_s, ures_f) = export_egy("ures", ini_csupasz, None)?;

    let (k_m, k_f, k_v, k_u) = (
        rgb(&mindketto_s)?,
        rgb(&csak_felirat_s)?,
        rgb(&csak_vizjel_s)?,
        rgb(&ures_s)?,
    );
    let felirat_doboz = kulonbseg(&k_f, &k_u).ok_or("nincs felirat")?;
    let vizjel_doboz = kulonbseg(&k_v, &k_u).ok_or("nincs vízjel")?;
    assert!(
        felirat_doboz.3 < vizjel_doboz.1,
        "átfed a felirat és a vízjel"
    );

    // a felirat sávjában egyezik a csak-feliratos exporttal és a PicasaPy-referenciával
    let e_f = elteres(&k_m, &k_f, felirat_doboz)?;
    assert!(
        e_f.eltero_arany() <= 0.01,
        "a vízjel megváltoztatta a feliratot: {e_f:?}"
    );
    let e_ref = elteres(&k_m, &merce, felirat_doboz)?;
    felulethuseg_sor("vizjellel-sima", felirat_doboz, &e_ref)?;
    assert!(
        e_ref.eltero_arany() <= 0.05,
        "eltér a referenciától: {e_ref:?}"
    );

    // a vízjel sávjában egyezik a csak-vízjeles exporttal és különbözik a vízjel nélkülitől
    let e_v = elteres(&k_m, &k_v, vizjel_doboz)?;
    assert!(
        e_v.eltero_arany() <= 0.01,
        "a felirat megváltoztatta a vízjelet: {e_v:?}"
    );
    let e_v_nelkul = elteres(&k_m, &k_f, vizjel_doboz)?;
    assert!(e_v_nelkul.eltero_arany() > 0.05, "a vízjel hiányzik");

    // Forgatott képen a felirat a PicasaPy szerkesztői képpel egyezik; a vízjel helye változatlan.
    let (kf_m, kf_v, kf_f, kf_u) = (
        rgb(&mindketto_f)?,
        rgb(&csak_vizjel_f)?,
        rgb(&csak_felirat_f)?,
        rgb(&ures_f)?,
    );
    assert_eq!(kf_m.dimensions(), (480, 640));
    let forg_vizjel_doboz = (320, 580, 479, 639);
    let e_fv = elteres(&kf_m, &kf_v, forg_vizjel_doboz)?;
    assert!(
        e_fv.eltero_arany() <= 0.01,
        "forgatott kép vízjele eltér: {e_fv:?}"
    );
    let forg_felirat_doboz =
        kulonbseg(&kf_f, &kf_u).ok_or("hiányzik a felirat a forgatott, vízjel nélküli képről")?;
    let forg_ref = imageops::rotate90(&rgb(&merce_fajl("ref-sima.png")?)?);
    let d_forg = egyesit(Some(forg_felirat_doboz), kulonbseg(&forg_ref, &kf_u))
        .ok_or("nincs mérhető feliratterület a forgatott képen")?;
    let e_forg = elteres(&kf_m, &forg_ref, d_forg)?;
    felulethuseg_sor("vizjellel-forgatott", d_forg, &e_forg)?;
    assert!(
        e_forg.eltero_arany() <= 0.05,
        "a forgatott vízjeles export felirathelye eltér a szerkesztőtől: {e_forg:?}"
    );
    let e_forg_iker = elteres(&kf_m, &kf_f, d_forg)?;
    assert!(
        e_forg_iker.eltero_arany() <= 0.01,
        "a vízjel megváltoztatta a forgatott feliratot: {e_forg_iker:?}"
    );
    assert!(
        forg_felirat_doboz.3 < forg_vizjel_doboz.1,
        "a felirat nem különül el a vízjel felett: {forg_felirat_doboz:?}"
    );
    Ok(())
}
