//! A diavetítés feliratának hátralévő pontjai (#724): a betöltés alatt látszó kép, vágott és
//! forgatott kép, régi betűnév és Open Sans. A mérce a PicasaPy rajzolója
//! (`referencia/picasapy-dia-felirat-724/`, `tests/dia_felirat_724_picasapy.py`).

use std::io::Write;
use std::path::Path;

use image::{imageops, RgbImage};
use pr_ini::IniDocument;
use pr_render::lanc::szoveg::{SzovegBlokk, SzovegErtek};
use pr_render::szoveg_rajz::felirat_rajzolas;

use super::*;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl, KepElteres};
use crate::szoveg_betuk::proba_csalad;

const KESZLET: &str = "picasapy-dia-felirat-724";

/// Téglalap: (x0, y0, x1, y1), a széleket is beleértve.
type Ter = (u32, u32, u32, u32);

/// Ideiglenes mappa, a teszt végén (bukáskor is) törlődik.
struct Tar(PathBuf);

impl Tar {
    fn uj(nev: &str) -> Result<Self, String> {
        let ut = std::env::temp_dir().join(format!("picarust-724m-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ut);
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for Tar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn merce(nev: &str) -> Result<PathBuf, String> {
    picasapy_referencia_fajl(&format!("{KESZLET}/{nev}"))
}

fn merce_ini() -> Result<String, String> {
    std::fs::read_to_string(merce("ini.txt")?).map_err(|h| h.to_string())
}

fn rgb(ut: &Path) -> Result<RgbImage, String> {
    image::open(ut)
        .map(|k| k.into_rgb8())
        .map_err(|h| format!("{}: {h}", ut.display()))
}

/// Az ini a `text=` és `textactive=` sorok nélkül.
fn felirat_nelkul(ini: &str) -> String {
    ini.lines()
        .filter(|s| !s.starts_with("text=") && !s.starts_with("textactive="))
        .map(|s| format!("{s}\n"))
        .collect()
}

fn blokkok(ini: &str, nev: &str) -> Result<Vec<SzovegBlokk>, String> {
    let dokumentum = IniDocument::parse(ini.as_bytes()).map_err(|h| h.to_string())?;
    let szakasz = dokumentum.section(nev).ok_or("nincs szakasz")?;
    match szakasz.get("text").map(SzovegErtek::ertelmez) {
        Some(SzovegErtek::Blokkok(b)) => Ok(b),
        masik => Err(format!("a mérce felirata nem olvasható: {masik:?}")),
    }
}

/// A forráskép a megadott néven és ini-vel a mappában, majd a dia képe a háttérszál útján.
fn dia_kepe(mappa: &Path, nev: &str, forras: &Path, ini: &str) -> Result<RgbImage, String> {
    std::fs::create_dir_all(mappa).map_err(|h| h.to_string())?;
    std::fs::write(mappa.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
    let ut = mappa.join(nev);
    std::fs::copy(forras, &ut).map_err(|h| h.to_string())?;
    let (ki, be) = mpsc::channel();
    crate::munkasok::diavetites_kep(ut, 1, ki);
    match be.recv_timeout(Duration::from_secs(60)) {
        Ok(Eredmeny::DiavetitesKep { kep: Some(kep), .. }) => {
            RgbImage::from_raw(kep.szel, kep.mag, kep.rgb).ok_or_else(|| "hibás méret".to_owned())
        }
        _ => Err(format!("nem jött meg a dia képe: {nev}")),
    }
}

/// Az a téglalap, ahol a kettő bármely csatornában 32-nél többel eltér.
fn kulonbseg(a: &RgbImage, b: &RgbImage) -> Result<Ter, String> {
    a.enumerate_pixels()
        .zip(b.pixels())
        .filter(|((_, _, p), q)| p.0.iter().zip(q.0).any(|(x, y)| x.abs_diff(y) > 32))
        .fold(None, |d: Option<Ter>, ((x, y, _), _)| {
            let (x0, y0, x1, y1) = d.unwrap_or((x, y, x, y));
            Some((x0.min(x), y0.min(y), x1.max(x), y1.max(y)))
        })
        .ok_or_else(|| "a két kép azonos".to_owned())
}

/// A felirat tartalmát fedő téglalapon mért eltérés 64-es küszöbön.
fn elteres(a: &RgbImage, b: &RgbImage, (x0, y0, x1, y1): Ter) -> Result<KepElteres, String> {
    let resz = |k: &RgbImage| imageops::crop_imm(k, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image();
    kepek_osszevetese(&resz(a), &resz(b), 64)
}

/// A dia a mércéhez mérve, a felirat mindkét képen elfoglalt területén; `FELULETHUSEG:` sorral.
/// A felirat nélküli dia ugyanezen a mérésen elbukik. Visszaadja a területet.
fn merve(nev: &str, dia: &RgbImage, csupasz: &RgbImage, cel: &RgbImage) -> Result<Ter, String> {
    if dia.dimensions() != cel.dimensions() {
        return Err(format!(
            "{nev}: a méret eltér: {:?} != {:?}",
            dia.dimensions(),
            cel.dimensions()
        ));
    }
    let (a, b) = (kulonbseg(dia, csupasz)?, kulonbseg(cel, csupasz)?);
    let d = (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3));
    let e = elteres(dia, cel, d)?;
    // közvetlenül a kimenetre, hogy a tesztkeret zöld futásnál se nyelje el
    let sor = format!(
        "FELULETHUSEG: diavetites-felirat-{nev} terulet={},{},{}x{} kuszob=64 eltero={}/{}\n",
        d.0,
        d.1,
        d.2 - d.0 + 1,
        d.3 - d.1 + 1,
        e.eltero_pixel,
        e.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|h| h.to_string())?;
    assert!(
        e.eltero_arany() <= 0.05,
        "{nev}: eltér a PicasaPy-tól: {e:?} ({d:?})"
    );
    let nelkuli = elteres(csupasz, cel, d)?;
    assert!(
        nelkuli.eltero_arany() > 0.05,
        "{nev}: az összevetés vak a feliratra: {nelkuli:?}"
    );
    Ok(d)
}

/// A mérés érzékeny a hibás rajzra: a `hibas` kép ugyanezen a területen elbukik.
fn elbukik(mit: &str, hibas: &RgbImage, cel: &RgbImage, d: Ter) -> Result<(), String> {
    let e = elteres(hibas, cel, d)?;
    assert!(
        e.eltero_arany() > 0.05,
        "az összevetés nem veszi észre: {mit}: {e:?}"
    );
    Ok(())
}

/// Amíg a dia saját képe készül, a rács (talán még a szerkesztés előtti) bélyegképe nem
/// látszik: a PicasaPy diavetítése sem mutat helyette semmit.
#[test]
fn a_dia_a_sajat_kepeig_ures_a_racs_belyege_nem_latszik_724() -> Result<(), String> {
    // a pad rácsában 8x4-es bélyegképek vannak
    let pad = DiaPad::uj(3)?;
    let meret = |pad: &DiaPad| {
        let m = pad.dia().get_kep().size();
        (m.width, m.height)
    };
    pad.gyors_billentyu("Ctrl+4")?;
    assert!(pad.dia().get_nyitva());
    assert_eq!(meret(&pad), (0, 0), "az induláskor a rács bélyege látszik");
    pad.gyors_billentyu("9")?;
    pad.gyors_billentyu("Right")?;
    assert_eq!(meret(&pad), (0, 0), "lépés után a rács bélyege látszik");
    pad.dia().invoke_forgatas(1);
    assert_eq!(meret(&pad), (0, 0), "forgatás után a rács bélyege látszik");

    // a forgatás írásának válasza (nincs ilyen mappa: a nézeti forgatás marad)
    while pad.kezelo.borrow().forgatas_irasa_folyamatban() {
        let eredmeny = pad
            .be
            .recv_timeout(Duration::from_secs(20))
            .map_err(|h| h.to_string())?;
        if let Eredmeny::DiavetitesIras(valasz) = eredmeny {
            pad.kezelo
                .borrow_mut()
                .iras_megjott(&pad.proba.app, &valasz);
        }
    }

    // a megérkezett saját kép viszont látszik, az első vetítés sorszáma 1
    let kep = || Pixelek {
        szel: 16,
        mag: 8,
        rgb: vec![90; 16 * 8 * 3],
    };
    let ut = PathBuf::from("keptar/nyar/kep-1.png");
    let erkezik = |kep: Pixelek| {
        pad.kezelo
            .borrow_mut()
            .kep_erkezett(&pad.proba.app, &ut, 1, Some(kep));
    };
    erkezik(kep());
    assert_eq!(meret(&pad), (0, 0), "a forgatás előtt kért kép látszik");
    // az elavult válasz után a vetítő újra kérte: ez már látszik
    erkezik(kep());
    assert_eq!(meret(&pad), (8, 16), "a saját, elforgatott kép nem látszik");
    Ok(())
}

/// Egyszerre vágott és forgatott képen a felirat a PicasaPy helyén áll: a vágás után, a forgatás
/// előtt kerül a képre.
#[test]
fn a_vagott_es_forgatott_dian_a_felirat_a_picasapy_helyen_all_724() -> Result<(), String> {
    let nev = "vagott-forgatott.png";
    let tar = Tar::uj("vagott")?;
    let (ini, forras) = (merce_ini()?, merce("forras.png")?);
    let dia = dia_kepe(&tar.0.join("feliratos"), nev, &forras, &ini)?;
    let csupasz = dia_kepe(&tar.0.join("csupasz"), nev, &forras, &felirat_nelkul(&ini))?;
    let cel = rgb(&merce(&format!("ref-{nev}"))?)?;
    let d = merve("vagott-forgatott", &dia, &csupasz, &cel)?;

    let b = blokkok(&ini, nev)?;
    let forgatas_utan = felirat_rajzolas(&csupasz, &b);
    elbukik("a forgatás utáni rajz", &forgatas_utan, &cel, d)?;
    // a vágás előtti rajz: a teljes képre írva, majd a mércével azonos téglalapra vágva és forgatva
    let teljes = felirat_rajzolas(&rgb(&forras)?, &b);
    let vagas_elott =
        imageops::rotate90(&imageops::crop_imm(&teljes, 160, 96, 448, 336).to_image());
    elbukik("a vágás előtti rajz", &vagas_elott, &cel, d)
}

/// Az Open Sans felirat a dián a PicasaPy Open Sans rajza; a kitöltés alfabájtja nem számít.
#[test]
fn az_open_sans_felirat_a_dian_a_picasapy_rajza_724() -> Result<(), String> {
    let nev = "open-sans.png";
    let tar = Tar::uj("opensans")?;
    let (ini, forras) = (merce_ini()?, merce("forras.png")?);
    let dia = dia_kepe(&tar.0.join("feliratos"), nev, &forras, &ini)?;
    let csupasz = dia_kepe(&tar.0.join("csupasz"), nev, &forras, &felirat_nelkul(&ini))?;
    let cel = rgb(&merce(&format!("ref-{nev}"))?)?;
    let d = merve("open-sans", &dia, &csupasz, &cel)?;

    let mut b = blokkok(&ini, nev)?;
    for blokk in &mut b {
        assert_eq!(blokk.kitolto_argb >> 24, 0, "a minta alfabájtja nulla");
        blokk.betutipus = "Arial".to_owned();
    }
    elbukik(
        "a Liberation Sans az Open Sans helyett",
        &felirat_rajzolas(&csupasz, &b),
        &cel,
        d,
    )
}

/// A két választható betűn kívüli, tárolt betűnév a vetítésben is a saját betűjével látszik (a
/// PicasaPy is a tárolt nevet kéri); a nem telepített név a beépítettel rajzolódik.
#[test]
fn a_regi_nevu_betu_a_vetitesben_a_tarolt_betu_724() -> Result<(), String> {
    const BETU: &str = "Regi Proba 724";
    proba_csalad(
        BETU,
        Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/fonts/OpenSans-Bold.ttf"),
    )?;
    let tar = Tar::uj("regi")?;
    let forras = merce("forras.png")?;
    let dia = |mappa: &str, betu: &str| {
        let mut blokk = SzovegBlokk::uj("Árvíztűrő WAV".to_owned(), 0.1, 0.3);
        blokk.betutipus = betu.to_owned();
        blokk.meret = 48.0 / 360.0;
        let ini = format!(
            "[a.png]\ntext={}\ntextactive=1\n",
            pr_render::lanc::szoveg::sorosit(&[blokk])
        );
        dia_kepe(&tar.0.join(mappa), "a.png", &forras, &ini)
    };
    // a tárolt név kis- és nagybetűje nem számít
    let sajat = dia("sajat", "regi proba 724")?;
    let arial = dia("arial", "Arial")?;
    let ismeretlen = dia("ismeretlen", "Nincs Ilyen 724")?;
    assert!(sajat != arial, "a tárolt betű helyett a beépített látszik");
    assert!(
        ismeretlen == arial,
        "az ismeretlen név nem a beépített betű"
    );
    Ok(())
}
