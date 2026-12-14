//! A fő- és almenük megjelenése a PicasaPy futásidejű méréséhez (#460).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use slint::{PhysicalSize, Rgb8Pixel};

use super::probapad::{Proba, Rajzolt, MAGAS, SZELES};

/// A PicasaPy futó menüjében mért helyek (ablakkoordináta, `mapToScene`; a 3. szint első sora).
const PY_KERESES_SOR_X: f32 = 751.53;
const PY_KERESES_SOR_SZEL: f32 = 200.0;
const PY_KERESES_NYITO_X: f32 = 511.0;
const PY_KERESES_NYITO_SZEL: f32 = 240.0 + 47.0 / 64.0;
/// A PicasaPy-mérés és a Slint ablakkoordinátája közt legfeljebb 3 px kerekítési eltérés fér el.
const NYITO_SZEL_TURES: f32 = 3.0;
/// A Qt a beágyazott menüket 3 px-rel ráfedi a nyitó sor szélére.
const ALMENU_X_TURES: f32 = 3.0;
const KIJELOLT_HATTER: Rgb8Pixel = Rgb8Pixel::new(0x83, 0xa7, 0xbd);
const MENU_HATTER: Rgb8Pixel = Rgb8Pixel::new(0xff, 0xff, 0xff);
const PY_KERESES_FELIRATOK: [&str; 7] = [
    "Piros",
    "Narancssárga",
    "Sárga",
    "Zöld",
    "Kék",
    "Lila",
    "Fekete-fehér",
];

fn varj_panelre(proba: &Proba, panel: i32) -> Result<Vec<Rajzolt>, String> {
    let hatarido = Instant::now() + Duration::from_secs(3);
    loop {
        proba.rajz();
        let sorok = proba.panel_sorai(panel);
        if !sorok.is_empty() {
            return Ok(sorok);
        }
        if Instant::now() >= hatarido {
            return Err(format!("a(z) {panel} panel nem rajzolódott ki időben"));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A Keresés almenü kinyitva a PicasaPy útján (Eszközök, Kísérleti, Keresés), valódi
/// egérrel; a mutató a menükön kívül áll.
struct Almenuk {
    panel: i32,
    /// A 3. szint (Keresés) sorai.
    sorok: Vec<Rajzolt>,
    /// A 2. szint (Kísérleti) sorai.
    kiserleti_sorok: Vec<Rajzolt>,
    puffer: Vec<Rgb8Pixel>,
    /// A Kísérleti sor az Eszközök panelen.
    kiserleti: Rajzolt,
    /// A Keresés sor a Kísérleti panelen.
    kereses: Rajzolt,
}

fn keresesi_almenu(proba: &Proba) -> Result<Almenuk, String> {
    let eszkozok = proba.menut_nyit(6)?;
    let kiserleti = proba.keresd(&eszkozok, "menuToolsExperimental")?;
    proba.rajzoltak.borrow_mut().clear();
    proba.sorra_kattint(&kiserleti);
    let kiserleti_panel = proba.tetel(kiserleti.panel, kiserleti.sor)?.almenu;
    let kiserleti_sorok = varj_panelre(proba, kiserleti_panel)?;

    let kereses = proba.keresd(&kiserleti_sorok, "search-for")?;
    proba.rajzoltak.borrow_mut().clear();
    proba.sorra_kattint(&kereses);
    let panel = proba.tetel(kereses.panel, kereses.sor)?.almenu;
    let sorok = varj_panelre(proba, panel)?;
    // A mutató a szülősoron maradna. Elvisszük a menüktől, hogy csak a nyitott almenü
    // kijelölt sora adhasson kék kitöltést.
    proba.mutat((SZELES - 10) as f32, 660.0);
    let puffer = proba.rajz();
    Ok(Almenuk {
        panel,
        sorok,
        kiserleti_sorok,
        puffer,
        kiserleti,
        kereses,
    })
}

fn pixel(puffer: &[Rgb8Pixel], x: f32, y: f32) -> Option<Rgb8Pixel> {
    let oszlop = x.floor() as usize;
    let sor = y.floor() as usize;
    puffer
        .get(sor.checked_mul(SZELES)?.checked_add(oszlop)?)
        .copied()
}

fn elteres(a: f32, b: f32) -> f32 {
    (a - b).abs()
}

fn kepfajl(puffer: &[Rgb8Pixel], ut: &Path) -> Result<(), String> {
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let kep = image::RgbImage::from_raw(SZELES as u32, MAGAS as u32, nyers)
        .ok_or("a menüpróba képmérete nem 1000x680")?;
    kep.save(ut)
        .map_err(|hiba| format!("{} mentése sikertelen: {hiba}", ut.display()))
}

fn menureszt_ment(
    forras: &Path,
    cel: &Path,
    x: u32,
    y: u32,
    szelesseg: u32,
    magassag: u32,
) -> Result<(), String> {
    let kep = image::open(forras)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", forras.display()))?
        .into_rgb8();
    if x + szelesseg > kep.width() || y + magassag > kep.height() {
        return Err(format!("a kivágás kilóg a képből: {}", forras.display()));
    }
    image::imageops::crop_imm(&kep, x, y, szelesseg, magassag)
        .to_image()
        .save(cel)
        .map_err(|hiba| format!("{} mentése sikertelen: {hiba}", cel.display()))
}

fn menu_kepmeres(
    nev: &str,
    referencia: &str,
    puffer: &[Rgb8Pixel],
    x: u32,
    y: u32,
    szelesseg: u32,
    magassag: u32,
) -> Result<crate::kepernyokep::KepElteres, String> {
    let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let munka = gyoker.join(".tmp/menusor-460");
    std::fs::create_dir_all(&munka).map_err(|hiba| hiba.to_string())?;
    let pr_teljes = munka.join(format!("{nev}-picarust.png"));
    let pr_kivagat = munka.join(format!("{nev}-picarust-resz.png"));
    let py_kivagat = munka.join(format!("{nev}-picasapy-resz.png"));
    let py_mappa = crate::kepernyokep::picasapy_referencia_mappa(
        "picasapy-menu460",
        "menusor_460_kep_picasapy.py",
        None,
    )?;
    let py_teljes = crate::kepernyokep::picasapy_referencia_fajl(
        &py_mappa,
        "picasapy-menu460",
        referencia,
        "menusor_460_kep_picasapy.py",
    )?;
    kepfajl(puffer, &pr_teljes)?;
    menureszt_ment(&pr_teljes, &pr_kivagat, x, y, szelesseg, magassag)?;
    menureszt_ment(&py_teljes, &py_kivagat, x, y, szelesseg, magassag)?;
    let elteres = crate::kepernyokep::png_osszevetese(&pr_kivagat, &py_kivagat, 64)?;
    let sor = format!(
        "FELULETHUSEG: {nev} kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    Ok(elteres)
}

#[test]
fn a_kereses_almenu_elso_sora_kijelolt_es_a_picasapy_helyen_all() -> Result<(), String> {
    let proba = Proba::uj_magassag(MAGAS as u32)?;
    for magassag in [675, 680, 685] {
        proba
            .ablak
            .set_size(PhysicalSize::new(SZELES as u32, magassag));
        let Almenuk {
            panel,
            sorok,
            puffer,
            kiserleti: kiserleti_sor,
            kereses: kereses_sor,
            ..
        } = keresesi_almenu(&proba)?;
        let elso = sorok.first().ok_or("üres a Keresés almenü")?;
        println!("MENUGEO: kiserleti={kiserleti_sor:?} kereses={kereses_sor:?} elso={elso:?}");
        assert_eq!(sorok.len(), PY_KERESES_FELIRATOK.len());
        for (sor, felirat) in sorok.iter().zip(PY_KERESES_FELIRATOK) {
            assert_eq!(sor.felirat, felirat, "a Keresés almenü felirata");
            assert_eq!(sor.magassag, 29.0, "a Keresés almenü sormagassága");
        }
        assert_eq!(elso.sor, 0, "az almenü első sora nem az első mért sor");
        assert_eq!(
            elso.felirat, "Piros",
            "a Keresés almenü első sora eltér a PicasaPy-tól"
        );
        let nyitas_utan = pixel(&puffer, elso.x + 3.0, elso.y + elso.magassag / 2.0)
            .ok_or("a Keresés első sora kívül esik a rajzpufferen")?;
        // Mérve a PicasaPy-ban valódi egérkattintással (Kísérleti, majd Keresés): az almenü
        // currentIndex-e 0, az első sor kiemelt, a többi nem, és ez az egér elvitele után is marad.
        assert_eq!(
            nyitas_utan, KIJELOLT_HATTER,
            "a PicasaPy-ban a nyitó sorra kattintva az almenü első sora kiemelt; panel={panel}, sor={elso:?}"
        );
        let masodik = sorok
            .get(1)
            .ok_or("a Keresés almenünek nincs második sora")?;
        assert_eq!(
            pixel(&puffer, masodik.x + 3.0, masodik.y + masodik.magassag / 2.0),
            Some(MENU_HATTER),
            "nyitáskor csak az első sor kiemelt"
        );
        let ra_mutatas = egeret_sorra(&proba, masodik);
        assert_eq!(
            pixel(
                &ra_mutatas,
                masodik.x + 3.0,
                masodik.y + masodik.magassag / 2.0
            ),
            Some(KIJELOLT_HATTER),
            "a valódi rámutatás jelölje ki a PicasaPy szerint a sort"
        );
        proba.mutat((SZELES - 10) as f32, 660.0);
        proba.rajz();
        assert!(
            elteres(kereses_sor.x, PY_KERESES_NYITO_X) <= 3.0,
            "a Keresés nyitósora x={} px, a PicasaPy-képen mért {} px",
            kereses_sor.x,
            PY_KERESES_NYITO_X
        );
        assert!(
            elteres(kereses_sor.szelesseg, PY_KERESES_NYITO_SZEL) <= NYITO_SZEL_TURES,
            "a Keresés nyitó sora {} px széles, a PicasaPy-futásban mért {} px",
            kereses_sor.szelesseg,
            PY_KERESES_NYITO_SZEL
        );
        assert!(
            elteres(elso.szelesseg, PY_KERESES_SOR_SZEL) <= 3.0,
            "a Keresés sor szélessége {} px, a PicasaPy-mérés {} px",
            elso.szelesseg,
            PY_KERESES_SOR_SZEL
        );
        assert!(
            elteres(elso.x, PY_KERESES_SOR_X) <= ALMENU_X_TURES,
            "a Keresés almenü első sora x={} px, a PicasaPy-mérés {} px",
            elso.x,
            PY_KERESES_SOR_X
        );
    }

    let forras = include_str!("../ui/menusor.slint");
    assert!(
        forras.contains("width: root.tetel.kapcsolhato ? 24px : 6px;"),
        "nem kapcsolható menüpont felirata a mért 6 px-es behúzással kezdődjön"
    );
    assert!(
        forras.contains("width: root.tetel.almenu >= 0 ? 16px : 0px;"),
        "csak az almenüt nyitó sor tartson fenn helyet a nyílnak"
    );
    Ok(())
}

#[test]
fn a_kereses_almenu_kepe_ot_szazalek_alatt_egyezik_a_picasapyval() -> Result<(), String> {
    let proba = Proba::uj_magassag(MAGAS as u32)?;
    let almenuk = keresesi_almenu(&proba)?;
    let elteres = menu_kepmeres(
        "kereses-almenu",
        "picasapy-kereses-almenu.png",
        &almenuk.puffer,
        751,
        447,
        202,
        205,
    )?;
    assert!(
        elteres.eltero_pixel * 100 <= elteres.osszes_pixel * 5,
        "a Keresés almenü eltérése meghaladja az 5%-ot: {}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    Ok(())
}

#[test]
fn a_fajl_fomenu_kepe_ot_szazalek_alatt_egyezik_a_picasapyval() -> Result<(), String> {
    let proba = Proba::uj_magassag(MAGAS as u32)?;
    let sorok = proba.menut_nyit(0)?;
    let elso = sorok.first().ok_or("üres a Fájl főmenü")?;
    println!("MENUGEO: fajl-elso={elso:?}");
    let puffer = proba.rajz();
    let elteres = menu_kepmeres(
        "fajl-fomenu",
        "picasapy-fajl-fomenu.png",
        &puffer,
        0,
        29,
        296,
        577,
    )?;
    assert!(
        elteres.eltero_pixel * 100 <= elteres.osszes_pixel * 5,
        "a Fájl főmenü eltérése meghaladja az 5%-ot: {}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    Ok(())
}

/// A panel határvonalának színe (a PicasaPy képén is ez: 167,167,167).
const HATAR_SZIN: Rgb8Pixel = Rgb8Pixel::new(0xa7, 0xa7, 0xa7);
/// A PicasaPy futásában mért legkisebb panelszélesség (`Menu.width`, nem üres menü).
const PY_PANEL_ALSO_SZEL: f32 = 202.0;
/// A PicasaPy Fájl főmenüjének képén (`picasapy-fajl-fomenu.png`) a gyorsbillentyű
/// legszélső festett oszlopa és a panel jobb határoszlopa közti különbség (295 - 287).
const PY_GYORSBILL_HATARTOL: i32 = 8;

/// A sor szélén túl, a sor közepén a határvonal oszlopa az adott irányban.
fn hatar_oszlop(puffer: &[Rgb8Pixel], sor: &Rajzolt, jobbra: bool) -> Option<usize> {
    let kozep = sor.y + sor.magassag / 2.0;
    let alap = if jobbra { sor.x + sor.szelesseg } else { sor.x };
    let kezdet = (alap.floor() as i64 - 2).max(0) as usize;
    (kezdet..kezdet + 5).find(|oszlop| pixel(puffer, *oszlop as f32, kozep) == Some(HATAR_SZIN))
}

/// A sor szövegének legszélső festett oszlopa a határvonaltól befelé (a PicasaPy
/// képén ugyanígy mérve: a szövegmagasság sávjában a 200 alatti csatorna).
fn jobb_tinta(puffer: &[Rgb8Pixel], sor: &Rajzolt, hatar: usize) -> Option<usize> {
    let (fent, lent) = (sor.y as usize + 6, sor.y as usize + 23);
    (sor.x as usize..hatar).rev().find(|oszlop| {
        (fent..=lent).any(|y| {
            pixel(puffer, *oszlop as f32, y as f32).is_some_and(|p| p.r.min(p.g).min(p.b) < 200)
        })
    })
}

/// A kijelölt (kék kitöltésű) sorok sorszámai, a pipahely szöveg nélküli sávjában mérve.
fn kiemelt_sorok(puffer: &[Rgb8Pixel], sorok: &[Rajzolt]) -> Vec<i32> {
    sorok
        .iter()
        .filter(|sor| {
            pixel(puffer, sor.x + 3.0, sor.y + sor.magassag / 2.0) == Some(KIJELOLT_HATTER)
        })
        .map(|sor| sor.sor)
        .collect()
}

/// Egér a sor fölé, és két rajz: a változásfigyelők is lefutnak, mint folyamatos rajzolásnál.
fn egeret_sorra(proba: &Proba, sor: &Rajzolt) -> Vec<Rgb8Pixel> {
    proba.mutat(sor.x + 40.0, sor.y + sor.magassag / 2.0);
    proba.rajz();
    proba.rajz()
}

#[test]
fn az_almenuben_egyszerre_csak_egy_sor_kiemelt_es_az_eger_viszi_a_kijelolest() -> Result<(), String>
{
    let proba = Proba::uj_magassag(MAGAS as u32)?;
    let almenuk = keresesi_almenu(&proba)?;
    let (sorok, kiserleti_sorok) = (&almenuk.sorok, &almenuk.kiserleti_sorok);
    // nyitáskor a 3. szint első sora kiemelt, a 2. szinten csak a nyitó sor (Keresés)
    assert_eq!(
        kiemelt_sorok(&almenuk.puffer, sorok),
        [0],
        "nyitáskor az első sor kiemelt"
    );
    assert_eq!(
        kiemelt_sorok(&almenuk.puffer, kiserleti_sorok),
        [almenuk.kereses.sor],
        "a 2. szinten a nyitó sor kiemelt, az első nem"
    );
    // az egér a 3. sorra ér: a kiemelés átkerül oda, az első sor nem marad kiemelt
    let puffer = egeret_sorra(&proba, &sorok[3]);
    assert_eq!(
        kiemelt_sorok(&puffer, sorok),
        [3],
        "az egér alatti sor a kiemelt, csak egy"
    );
    assert_eq!(
        kiemelt_sorok(&puffer, kiserleti_sorok),
        [almenuk.kereses.sor]
    );
    // másik sorra ér: ismét csak egy
    let puffer = egeret_sorra(&proba, &sorok[5]);
    assert_eq!(kiemelt_sorok(&puffer, sorok), [5]);
    // a panelről kimenve az utolsó sor kiemelt marad (a PicasaPy-ban mérve: a Qt `currentIndex`)
    proba.mutat((SZELES - 10) as f32, sorok[5].y + 14.0);
    proba.rajz();
    let puffer = proba.rajz();
    assert_eq!(
        kiemelt_sorok(&puffer, sorok),
        [5],
        "a panelről kimenve a kijelölés marad"
    );
    Ok(())
}

#[test]
fn a_gyorsbillentyu_jobb_szele_a_picasapy_tavolsagra_all_a_panel_szelet_ol() -> Result<(), String> {
    let proba = Proba::uj_magassag(MAGAS as u32)?;
    let sorok = proba.menut_nyit(0)?;
    let puffer = proba.rajz();
    let gyorsbillentyus: Vec<&Rajzolt> = sorok
        .iter()
        .filter(|sor| matches!(sor.billentyu.as_str(), "Ctrl+N" | "Ctrl+O" | "Ctrl+M"))
        .collect();
    assert_eq!(
        gyorsbillentyus.len(),
        3,
        "a Fájl menü Ctrl+N, Ctrl+O, Ctrl+M sora: {sorok:?}"
    );
    for sor in gyorsbillentyus {
        let hatar = hatar_oszlop(&puffer, sor, true).ok_or("nincs jobb határoszlop")?;
        let tinta = jobb_tinta(&puffer, sor, hatar).ok_or("nincs festett oszlop")?;
        let tavolsag = hatar as i32 - tinta as i32;
        assert!(
            (tavolsag - PY_GYORSBILL_HATARTOL).abs() <= 1,
            "a(z) {} gyorsbillentyű festett széle {tavolsag} px-re van a panel határától, a PicasaPy-ban {PY_GYORSBILL_HATARTOL}",
            sor.billentyu
        );
    }
    Ok(())
}

#[test]
fn a_panel_szelessege_nem_all_a_picasapy_alsokorlat_alatt() -> Result<(), String> {
    let proba = Proba::uj_magassag(MAGAS as u32)?;
    let almenuk = keresesi_almenu(&proba)?;
    // a PANEL szélessége a két határoszlop közt, nem a soré: a rövid Keresés-panel a PicasaPy-ban
    // 202 px (200 px-es sor + 1-1 px keret)
    let elso = almenuk.sorok.first().ok_or("üres a Keresés almenü")?;
    let bal = hatar_oszlop(&almenuk.puffer, elso, false).ok_or("nincs bal határoszlop")?;
    let jobb = hatar_oszlop(&almenuk.puffer, elso, true).ok_or("nincs jobb határoszlop")?;
    let szelesseg = (jobb - bal + 1) as f32;
    assert!(
        elteres(szelesseg, PY_PANEL_ALSO_SZEL) <= 1.0,
        "a rövid panel {szelesseg} px széles, a PicasaPy-ban {PY_PANEL_ALSO_SZEL}"
    );
    Ok(())
}
