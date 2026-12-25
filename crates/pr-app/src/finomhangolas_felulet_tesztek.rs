//! A Finomhangolás fül valódi egér- és képpontpróbái (#551). A várt láncok a PicasaPy valódi
//! futásából jönnek (`referencia/picasapy-finomhangolas/lanc.tsv`), nem emlékezetből.

use std::path::Path;

use pr_scan::Valtozasok;

use super::*;
use crate::{EffektAllapot, FinomAllapot};

#[path = "finomhangolas_billentyu_tesztek.rs"]
mod billentyu;
#[path = "finomhangolas_kep_tesztek.rs"]
mod kep;
#[path = "finomhangolas_keso_minta_tesztek.rs"]
mod keso_minta;

/// A fülgombok közepe: a Gyakori javítások és a Finomhangolás.
const FUL_GYAKORI: (f32, f32) = (26.0, 97.0);
const FUL_HANGOLAS: (f32, f32) = (72.0, 97.0);
/// A csúszkák vájatának vízszintes közepe (a doboz y-ja + 13).
const FILL_Y: f32 = 154.0;
const KIEMELES_Y: f32 = 208.0;
const ARNYEK_Y: f32 = 262.0;
const HOMERSEKLET_Y: f32 = 316.0;
/// A két varázspálca, a pipetta és a Visszavonás / Újra gomb közepe.
const FENY_PALCA: (f32, f32) = (239.0, 225.0);
const PIPETTA_GOMB: (f32, f32) = (140.0, 369.0);
const SZIN_PALCA: (f32, f32) = (257.0, 369.0);
const VISSZAVONAS: (f32, f32) = (73.0, 404.0);
const UJRA: (f32, f32) = (210.0, 404.0);
const VISSZA_A_KONYVTARHOZ: (f32, f32) = (67.0, 52.0);

/// A PicasaPy által is használt csúszkaállások (a `HUZOTT` a referenciamérőben).
const HUZOTT: [f32; 4] = [0.5, 0.24, 0.12, 0.4];

fn png_minta() -> RgbImage {
    RgbImage::from_fn(692, 456, |x, y| {
        Rgb([
            ((x * 3 + 40) % 210 + 25) as u8,
            ((y * 2 + 60) % 180 + 30) as u8,
            ((x + y + 90) % 200 + 20) as u8,
        ])
    })
}

type Album = (crate::kepernyokep::racs_tesztek::TesztMappa, Foto);

/// Egy kép 692x456-os mintával: pontosan akkora, mint a margós képterület (#608), így 1:1-ben rajzolódik.
fn png_album(nev: &str) -> Result<Album, String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
    let foto = foto_iras(
        &alap.0.join("album").join("kep.png"),
        &png_minta(),
        ImageFormat::Png,
    )?;
    Ok((alap, foto))
}

/// Egy kép a PicasaPy-referencia mintafotójával (640x480, a pipetta és a pálcák hiteles mintája).
fn jpg_album(nev: &str) -> Result<Album, String> {
    let minta = picasapy_referencia_fajl("picasapy-finomhangolas/minta.jpg")?;
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
    let album = alap.0.join("album");
    std::fs::create_dir_all(&album).map_err(|h| h.to_string())?;
    let ut = album.join("kep.jpg");
    let meret = std::fs::copy(&minta, &ut).map_err(|h| h.to_string())?;
    Ok((
        alap,
        Foto {
            ut,
            meret,
            mtime_ns: 1,
        },
    ))
}

/// A PicasaPy valódi futásának egy lánc-sora (a `lanc.tsv` második oszlopa).
fn picasapy_lanc(kulcs: &str) -> Result<String, String> {
    let ut = picasapy_referencia_fajl("picasapy-finomhangolas/lanc.tsv")?;
    let szoveg = std::fs::read_to_string(ut).map_err(|h| h.to_string())?;
    for sor in szoveg.lines() {
        let mut mezok = sor.split('\t');
        if mezok.next() == Some(kulcs) {
            return Ok(mezok.next().unwrap_or("").to_owned());
        }
    }
    Err(format!("nincs `{kulcs}` sor a PicasaPy lánc-táblájában"))
}

fn lanc(p: &Proba) -> String {
    p.kezelo.szerkeszto.borrow().lanc().to_owned()
}

fn ful(p: &Proba) -> i32 {
    p.app.global::<EffektAllapot>().get_ful()
}

/// A kép megnyitása és a Finomhangolás fülre lépés valódi kattintással.
fn hangolasra(p: &mut Proba) -> Result<(), String> {
    p.kezelo.nyiss_nezot(&p.app, 0);
    p.varj("nagy kép betöltés", |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    p.kattint(FUL_HANGOLAS.0, FUL_HANGOLAS.1);
    assert_eq!(ful(p), 1, "a Finomhangolás fül aktív");
    Ok(())
}

fn csuszka_x(arany: f32) -> f32 {
    // a doboz x=30, a fogantyú közepe 8 + 175 * arány képponttal a doboz szélétől
    38.0 + 175.0 * arany
}

/// Valódi húzás: lenyomás a bal végen, mozgás, felengedés a kért állásnál.
fn huz_csuszkat(p: &mut Proba, y: f32, arany: f32) {
    p.huz(csuszka_x(0.0), y, csuszka_x(arany), y);
}

/// A négy csúszka a PicasaPy `HUZOTT` állására: 0,5 / 0,24 / 0,12 / 0,4.
fn huzott_allapot(p: &mut Proba) {
    huz_csuszkat(p, FILL_Y, 0.5);
    huz_csuszkat(p, KIEMELES_Y, 0.5);
    huz_csuszkat(p, ARNYEK_Y, 0.25);
    huz_csuszkat(p, HOMERSEKLET_Y, 0.7);
}

fn csuszkak(p: &Proba) -> [f32; 4] {
    let allapot = p.app.get_szerkeszto_allapot();
    [
        allapot.finom_fill,
        allapot.finom_highlights,
        allapot.finom_shadows,
        allapot.finom_temperature,
    ]
}

fn csuszkak_egyeznek(p: &Proba, vart: [f32; 4]) -> bool {
    csuszkak(p)
        .iter()
        .zip(vart)
        .all(|(van, kell)| (van - kell).abs() < 1e-4)
}

/// A mentés lezárulta után az ini adott szakaszának lánca.
fn mentve(p: &mut Proba, foto: &Path, szakasz: &str, vart: &str) -> Result<(), String> {
    p.varj("a szerkesztés mentése lezárul", |p| {
        p.kezelo
            .allapot
            .borrow()
            .fuggoben_levo_szerkesztes(foto)
            .is_none()
    })?;
    let ini = foto.with_file_name(".picasa.ini");
    let olvasott = crate::szerkeszto::filters_olvasasa(&ini, szakasz).map_err(|h| h.to_string())?;
    if olvasott == vart {
        Ok(())
    } else {
        Err(format!("az ini lánca `{olvasott}`, várt `{vart}`"))
    }
}

/// A kép háttérben készül, a lassú próbagépen hosszabb a határ.
const KEP_VARAKOZAS: Duration = Duration::from_secs(120);

/// Megvárja, hogy a kirajzolt nagy kép (a címsor alatti része) pixelre egyezzen a `pr_render`
/// kimenetével; a várt képet egyszer számolja ki.
fn var_kepre(p: &mut Proba, lanc: &str) -> Result<(), String> {
    let vart = pr_render::alkalmaz(lanc, &png_minta()).map_err(|h| h.to_string())?;
    let hatarido = Instant::now() + KEP_VARAKOZAS;
    let mut eltero = usize::MAX;
    while Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let kep = p.rajzol();
        eltero = (30..456_u32)
            .map(|y| {
                (0..692_u32)
                    .filter(|&x| kep.get_pixel(294 + x, 89 + y) != vart.get_pixel(x, y))
                    .count()
            })
            .sum();
        if eltero == 0 {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(format!(
        "időtúllépés: a nagy kép nem a(z) `{lanc}` lánc képe ({eltero} eltérő képpont, a lánc most `{}`)",
        self::lanc(p)
    ))
}

/// A mintakép (640x480, `contain` illesztéssel a 692x456-os margós képterületre) egy normált pontjának
/// ablakbeli helye.
fn kep_pont(nx: f32, ny: f32) -> (f32, f32) {
    let skala = (692.0_f32 / 640.0).min(456.0 / 480.0);
    let (rajz_szel, rajz_mag) = (640.0 * skala, 480.0 * skala);
    (
        294.0 + (692.0 - rajz_szel) / 2.0 + nx * rajz_szel,
        89.0 + (456.0 - rajz_mag) / 2.0 + ny * rajz_mag,
    )
}

fn szerkesztes_szal(
    feladat: impl FnOnce() -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    std::thread::spawn(feladat)
        .join()
        .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn finomhangolas_a_negy_csuszka_valodi_huzassal_egy_reteget_es_egy_visszavonasi_lepest_ir(
) -> Result<(), String> {
    let (alap, foto) = png_album("551-csuszkak")?;
    let album = alap.0.join("album");
    let (elso, vegso) = (
        picasapy_lanc("derites-huzas")?,
        picasapy_lanc("tobb-csuszka")?,
    );
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        hangolasra(&mut p)?;
        assert!(csuszkak_egyeznek(&p, [0.0; 4]), "a fül nullán indul");

        // a Derítőfény húzása: új réteg, egy visszavonási lépés, a nagy kép követi
        huz_csuszkat(&mut p, FILL_Y, 0.504_505);
        mentve(&mut p, &foto.ut, "kep.png", &elso)?;
        var_kepre(&mut p, &elso)?;
        assert_eq!(
            p.app.get_szerkeszto_allapot().visszavonas,
            "Visszavonás: Finomhangolás"
        );

        // a további három csúszka és a Derítőfény újabb húzása: ugyanaz a réteg
        huz_csuszkat(&mut p, FILL_Y, 0.5);
        huz_csuszkat(&mut p, KIEMELES_Y, 0.5);
        huz_csuszkat(&mut p, ARNYEK_Y, 0.25);
        huz_csuszkat(&mut p, HOMERSEKLET_Y, 0.7);
        mentve(&mut p, &foto.ut, "kep.png", &vegso)?;
        assert_eq!(lanc(&p), vegso);
        assert!(
            csuszkak_egyeznek(&p, HUZOTT),
            "a csúszkák a húzott állást mutatják"
        );
        var_kepre(&mut p, &vegso)?;

        // az egész látogatás egyetlen lépés: egy Visszavonás mindent visz
        p.kattint(VISSZAVONAS.0, VISSZAVONAS.1);
        mentve(&mut p, &foto.ut, "kep.png", "")?;
        let allapot = p.app.get_szerkeszto_allapot();
        assert_eq!(allapot.visszavonas, "Visszavonás");
        assert_eq!(allapot.ujra, "Újra: Finomhangolás");
        assert!(
            csuszkak_egyeznek(&p, [0.0; 4]),
            "a Visszavonás nullázza a csúszkákat"
        );
        var_kepre(&mut p, "")?;

        p.kattint(UJRA.0, UJRA.1);
        mentve(&mut p, &foto.ut, "kep.png", &vegso)?;
        var_kepre(&mut p, &vegso)?;
        assert!(p.app.get_szerkeszto_allapot().visszavonhato);
        Ok(())
    })
}

#[test]
fn finomhangolas_a_csuszka_a_vajat_tulhuzva_a_tartomany_szelere_all() -> Result<(), String> {
    let (alap, foto) = png_album("551-tartomany")?;
    let album = alap.0.join("album");
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        hangolasra(&mut p)?;
        // a Kiemelések 0..0,48: a jobb végen túlra húzva 0,48; a Színhőmérséklet -1..1
        p.huz(csuszka_x(0.0), KIEMELES_Y, 700.0, KIEMELES_Y);
        p.huz(csuszka_x(0.5), HOMERSEKLET_Y, 1.0, HOMERSEKLET_Y);
        let vart = "finetune2=1,0.000000,0.480000,0.000000,00000000,-1.000000;";
        mentve(&mut p, &foto.ut, "kep.png", vart)?;
        assert!(csuszkak_egyeznek(&p, [0.0, 0.48, 0.0, -1.0]));
        var_kepre(&mut p, vart)
    })
}

#[test]
fn finomhangolas_a_fulvaltas_lezarja_a_latogatast_es_az_uj_huzas_uj_reteg() -> Result<(), String> {
    let (alap, foto) = png_album("551-fulvaltas")?;
    let album = alap.0.join("album");
    let (elso, ket_reteg) = (
        picasapy_lanc("tobb-csuszka")?,
        picasapy_lanc("fulvaltas-utan")?,
    );
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        hangolasra(&mut p)?;
        huzott_allapot(&mut p);
        mentve(&mut p, &foto.ut, "kep.png", &elso)?;

        // fülváltás: a lánc és a kép marad, a másik fülről visszalépve a csúszkák újra nullán
        p.kattint(FUL_GYAKORI.0, FUL_GYAKORI.1);
        assert_eq!(ful(&p), 0);
        assert_eq!(lanc(&p), elso);
        p.kattint(FUL_HANGOLAS.0, FUL_HANGOLAS.1);
        assert_eq!(ful(&p), 1);
        assert!(csuszkak_egyeznek(&p, [0.0; 4]), "új látogatás nullán indul");
        var_kepre(&mut p, &elso)?;

        huz_csuszkat(&mut p, FILL_Y, 0.3);
        mentve(&mut p, &foto.ut, "kep.png", &ket_reteg)?;
        assert_eq!(lanc(&p), ket_reteg);

        // két látogatás két visszavonási lépés
        p.kattint(VISSZAVONAS.0, VISSZAVONAS.1);
        mentve(&mut p, &foto.ut, "kep.png", &elso)?;
        p.kattint(VISSZAVONAS.0, VISSZAVONAS.1);
        mentve(&mut p, &foto.ut, "kep.png", "")?;
        assert!(!p.app.get_szerkeszto_allapot().visszavonhato);
        var_kepre(&mut p, "")
    })
}

#[test]
fn finomhangolas_a_pipetta_a_nagy_kepre_kattintva_a_picasapy_szinet_adja() -> Result<(), String> {
    let (alap, foto) = jpg_album("551-pipetta")?;
    let album = alap.0.join("album");
    let (kozep, masik) = (
        picasapy_lanc("pipetta-kozep-1")?,
        picasapy_lanc("pipetta-masik-1")?,
    );
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        hangolasra(&mut p)?;
        assert!(!p.app.global::<FinomAllapot>().get_pipetta_aktiv());

        // a pipetta gomb bekapcsol, a következő kattintás a nagy képre mintát vesz és kikapcsol
        p.kattint(PIPETTA_GOMB.0, PIPETTA_GOMB.1);
        assert!(p.app.global::<FinomAllapot>().get_pipetta_aktiv());
        let _ = p.rajzol();
        let (x, y) = kep_pont(0.5, 0.5);
        p.kattint(x, y);
        p.varj("a pipetta rétege a láncban", |p| lanc(p) == kozep)?;
        mentve(&mut p, &foto.ut, "kep.jpg", &kozep)?;
        assert!(!p.app.global::<FinomAllapot>().get_pipetta_aktiv());
        let szin = p.app.get_szerkeszto_allapot().finom_semleges;
        assert_eq!([szin.red(), szin.green(), szin.blue()], [0x70, 0x3e, 0x3b]);
        assert_eq!(
            p.app.get_szerkeszto_allapot().visszavonas,
            "Visszavonás: Finomhangolás"
        );

        // egy kattintás a nagy képre pipetta nélkül semmit nem csinál
        p.kattint(x, y);
        assert_eq!(lanc(&p), kozep);

        // Visszavonás, majd másik pont: másik szín, megint egyetlen réteg
        p.kattint(VISSZAVONAS.0, VISSZAVONAS.1);
        mentve(&mut p, &foto.ut, "kep.jpg", "")?;
        p.kattint(PIPETTA_GOMB.0, PIPETTA_GOMB.1);
        let _ = p.rajzol();
        let (x, y) = kep_pont(0.31, 0.77);
        p.kattint(x, y);
        p.varj("a másik pont rétege a láncban", |p| lanc(p) == masik)?;
        mentve(&mut p, &foto.ut, "kep.jpg", &masik)?;

        // a pipetta után a csúszka ugyanabba a rétegbe ír, a színt megtartva
        huz_csuszkat(&mut p, FILL_Y, 0.5);
        let vart = masik.replace("0.000000,0.000000,0.000000", "0.500000,0.000000,0.000000");
        mentve(&mut p, &foto.ut, "kep.jpg", &vart)
    })
}

#[test]
fn finomhangolas_a_pipetta_fulvaltaskor_kikapcsol() -> Result<(), String> {
    let (alap, foto) = jpg_album("551-pipetta-ful")?;
    let album = alap.0.join("album");
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        hangolasra(&mut p)?;
        p.kattint(PIPETTA_GOMB.0, PIPETTA_GOMB.1);
        assert!(p.app.global::<FinomAllapot>().get_pipetta_aktiv());
        p.kattint(FUL_GYAKORI.0, FUL_GYAKORI.1);
        assert!(!p.app.global::<FinomAllapot>().get_pipetta_aktiv());
        // a képre kattintás ekkor sem hagyhat nyomot
        let (x, y) = kep_pont(0.5, 0.5);
        p.kattint(x, y);
        assert_eq!(lanc(&p), "");
        Ok(())
    })
}

#[test]
fn finomhangolas_a_feny_palca_egy_javitast_ir_es_az_ismetles_semmi() -> Result<(), String> {
    let (alap, foto) = jpg_album("551-feny-palca")?;
    let album = alap.0.join("album");
    let (palca, huzassal, tiszta) = (
        picasapy_lanc("feny-palca-1")?,
        picasapy_lanc("feny-palca-es-huzas")?,
        picasapy_lanc("tiszta-feny-palca")?,
    );
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        hangolasra(&mut p)?;
        p.kattint(FENY_PALCA.0, FENY_PALCA.1);
        mentve(&mut p, &foto.ut, "kep.jpg", &palca)?;
        assert_eq!(
            p.app.get_szerkeszto_allapot().visszavonas,
            "Visszavonás: Automatikus kontraszt"
        );

        // az ismételt kattintás nem fűz újabb réteget
        p.kattint(FENY_PALCA.0, FENY_PALCA.1);
        assert_eq!(lanc(&p), palca);

        // a következő csúszkahúzás új réteg a javítás mögött
        huz_csuszkat(&mut p, FILL_Y, 0.5);
        mentve(&mut p, &foto.ut, "kep.jpg", &huzassal)?;

        p.kattint(VISSZAVONAS.0, VISSZAVONAS.1);
        p.kattint(VISSZAVONAS.0, VISSZAVONAS.1);
        mentve(&mut p, &foto.ut, "kep.jpg", &tiszta)?;
        assert_eq!(
            p.app.get_szerkeszto_allapot().ujra,
            "Újra: Automatikus kontraszt"
        );
        Ok(())
    })
}

#[test]
fn finomhangolas_a_szin_palca_a_picasapy_szinet_irja_es_visszavonhato() -> Result<(), String> {
    let (alap, foto) = jpg_album("551-szin-palca")?;
    let album = alap.0.join("album");
    let vart = picasapy_lanc("szin-palca-1")?;
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        hangolasra(&mut p)?;
        p.kattint(SZIN_PALCA.0, SZIN_PALCA.1);
        mentve(&mut p, &foto.ut, "kep.jpg", &vart)?;
        let szin = p.app.get_szerkeszto_allapot().finom_semleges;
        assert_eq!([szin.red(), szin.green(), szin.blue()], [0x75, 0x80, 0x93]);

        p.kattint(VISSZAVONAS.0, VISSZAVONAS.1);
        mentve(&mut p, &foto.ut, "kep.jpg", "")?;
        let szin = p.app.get_szerkeszto_allapot().finom_semleges;
        assert_eq!(
            [szin.red(), szin.green(), szin.blue()],
            [0, 0, 0],
            "színminta nélkül fekete"
        );
        Ok(())
    })
}

#[test]
fn finomhangolas_mentes_es_ujranyitas_ugyanazt_a_lancot_es_kepet_adja() -> Result<(), String> {
    let (alap, foto) = png_album("551-ujranyitas")?;
    let album = alap.0.join("album");
    let vart = picasapy_lanc("tobb-csuszka")?;
    let (album1, foto1, vart1) = (album.clone(), foto.clone(), vart.clone());
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album1, std::slice::from_ref(&foto1))?;
        hangolasra(&mut p)?;
        huzott_allapot(&mut p);
        mentve(&mut p, &foto1.ut, "kep.png", &vart1)?;
        p.kattint(VISSZA_A_KONYVTARHOZ.0, VISSZA_A_KONYVTARHOZ.1);
        assert!(!p.app.get_nezo_nyitva());
        Ok(())
    })?;

    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        p.varj("újranyitás", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        assert_eq!(lanc(&p), vart);
        assert_eq!(
            p.app.get_szerkeszto_allapot().visszavonas,
            "Visszavonás: Finomhangolás"
        );
        var_kepre(&mut p, &vart)?;
        // a fülre lépve a csúszkák újra nullán, a kép viszont a mentett láncot mutatja
        p.kattint(FUL_HANGOLAS.0, FUL_HANGOLAS.1);
        assert!(csuszkak_egyeznek(&p, [0.0; 4]));
        var_kepre(&mut p, &vart)
    })
}

#[test]
fn finomhangolas_torolt_nezett_kep_utan_a_csuszka_nem_a_kovetkezo_fotot_irja() -> Result<(), String>
{
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("551-torolt")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let regi = foto_iras(
        &album.join("a.png"),
        &RgbImage::from_pixel(80, 60, Rgb([120, 80, 60])),
        ImageFormat::Png,
    )?;
    let uj = foto_iras(
        &album.join("b.png"),
        &RgbImage::from_pixel(80, 60, Rgb([60, 100, 140])),
        ImageFormat::Png,
    )?;
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, &[regi.clone(), uj.clone()])?;
        hangolasra(&mut p)?;
        huz_csuszkat(&mut p, FILL_Y, 0.5);
        let a_lanc = "finetune2=1,0.500000,0.000000,0.000000,00000000,0.000000;";
        mentve(&mut p, &regi.ut, "a.png", a_lanc)?;

        std::fs::remove_file(&regi.ut).map_err(|h| h.to_string())?;
        p.kezelo.valtozasok_erkeztek(
            &p.app,
            Valtozasok {
                megszunt_kepek: vec![regi.ut.clone()],
                ..Valtozasok::default()
            },
            vec![Mappa {
                ut: album.clone(),
                nev: "album".to_owned(),
                fotok: vec![uj.clone()],
            }],
        );
        assert_eq!(p.kezelo.allapot.borrow().nezett, Some(0));
        assert!(!p.app.get_szerkeszto_allapot().szerkesztheto);

        // a húzás közben megérkező késői csúszkaesemények a törölt kép értékét hoznák
        for (muvelet, ertek) in [
            ("finom-fill", 0.9),
            ("finom-highlights", 0.4),
            ("finom-veglegesit", 0.0),
        ] {
            p.app.invoke_szerkeszto_esemeny(muvelet.into(), ertek);
        }
        huz_csuszkat(&mut p, FILL_Y, 0.9);

        p.varj("az új kép betöltődik saját, üres lánccal", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto && lanc(p).is_empty()
        })?;
        assert!(
            csuszkak_egyeznek(&p, [0.0; 4]),
            "a régi csúszkaállás nem költözik át"
        );
        assert_eq!(
            crate::szerkeszto::filters_olvasasa(&ini, "b.png").map_err(|h| h.to_string())?,
            ""
        );
        assert!(p
            .kezelo
            .allapot
            .borrow()
            .fuggoben_levo_szerkesztes(&uj.ut)
            .is_none());

        // az új képen a húzás már a saját szakaszába ír, a régié érintetlen marad
        huz_csuszkat(&mut p, KIEMELES_Y, 0.5);
        mentve(
            &mut p,
            &uj.ut,
            "b.png",
            "finetune2=1,0.000000,0.240000,0.000000,00000000,0.000000;",
        )?;
        assert_eq!(
            crate::szerkeszto::filters_olvasasa(&ini, "a.png").map_err(|h| h.to_string())?,
            a_lanc
        );
        Ok(())
    })
}

#[test]
fn finomhangolas_azonos_sorszamnal_is_a_foto_utat_ellenorzi() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("551-foto-ut")?;
    let album = alap.0.join("album");
    let regi = foto_iras(
        &album.join("a.png"),
        &RgbImage::from_pixel(80, 60, Rgb([120, 80, 60])),
        ImageFormat::Png,
    )?;
    let uj = foto_iras(
        &album.join("b.png"),
        &RgbImage::from_pixel(80, 60, Rgb([60, 100, 140])),
        ImageFormat::Png,
    )?;
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&regi))?;
        hangolasra(&mut p)?;
        // ugyanaz a sorszám, másik kép: a csúszka, a pipetta és a pálcák sem írhatnak rá
        p.kezelo.allapot.borrow_mut().fotok[0] = uj.clone();
        huz_csuszkat(&mut p, FILL_Y, 0.5);
        p.kattint(FENY_PALCA.0, FENY_PALCA.1);
        p.kattint(SZIN_PALCA.0, SZIN_PALCA.1);
        for (muvelet, ertek) in [("finom-fill", 0.7), ("finom-veglegesit", 0.0)] {
            p.app.invoke_szerkeszto_esemeny(muvelet.into(), ertek);
        }
        assert_eq!(lanc(&p), "");
        assert!(p
            .kezelo
            .allapot
            .borrow()
            .fuggoben_levo_szerkesztes(&uj.ut)
            .is_none());
        assert!(p
            .kezelo
            .allapot
            .borrow()
            .fuggoben_levo_szerkesztes(&regi.ut)
            .is_none());
        Ok(())
    })
}

#[test]
fn finomhangolas_hibas_kovetkezo_kepnel_letiltva_marad_es_nem_ir() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("551-hibas-kovetkezo")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let regi = foto_iras(
        &album.join("a.png"),
        &RgbImage::from_pixel(80, 60, Rgb([120, 80, 60])),
        ImageFormat::Png,
    )?;
    let mut uj = foto_iras(
        &album.join("b.png"),
        &RgbImage::from_pixel(80, 60, Rgb([60, 100, 140])),
        ImageFormat::Png,
    )?;
    // másik fotó: azonos mérettel és idővel átnevezésnek számítana (#718)
    uj.mtime_ns += 1;
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&regi))?;
        hangolasra(&mut p)?;
        huz_csuszkat(&mut p, FILL_Y, 0.5);
        mentve(
            &mut p,
            &regi.ut,
            "a.png",
            "finetune2=1,0.500000,0.000000,0.000000,00000000,0.000000;",
        )?;

        std::fs::remove_file(&regi.ut).map_err(|h| h.to_string())?;
        std::fs::write(&uj.ut, b"nem dekodolhato kep").map_err(|h| h.to_string())?;
        p.kezelo.valtozasok_erkeztek(
            &p.app,
            Valtozasok {
                megszunt_kepek: vec![regi.ut.clone()],
                uj_kepek: vec![uj.ut.clone()],
                ..Valtozasok::default()
            },
            vec![Mappa {
                ut: album.clone(),
                nev: "album".to_owned(),
                fotok: vec![uj.clone()],
            }],
        );
        let hatarido = Instant::now() + VARAKOZAS;
        loop {
            let maradek = hatarido.saturating_duration_since(Instant::now());
            if maradek.is_zero() {
                return Err("a hibás kép háttéreredménye nem érkezett meg".to_owned());
            }
            let eredmeny = p
                .kezelo
                .be
                .recv_timeout(maradek)
                .map_err(|h| h.to_string())?;
            let uj_kep = matches!(&eredmeny, Eredmeny::Nagy { foto, .. } if foto.ut == uj.ut);
            p.kezelo.egy_eredmeny(&p.app, eredmeny);
            if uj_kep {
                break;
            }
        }
        assert!(!p.app.get_szerkeszto_allapot().szerkesztheto);

        // a letiltott panelen sem csúszka, sem pálca, sem pipetta nem írhat a következő képre
        huz_csuszkat(&mut p, FILL_Y, 0.9);
        p.kattint(FENY_PALCA.0, FENY_PALCA.1);
        p.kattint(SZIN_PALCA.0, SZIN_PALCA.1);
        p.kattint(PIPETTA_GOMB.0, PIPETTA_GOMB.1);
        let (x, y) = kep_pont(0.5, 0.5);
        p.kattint(x, y);
        assert!(p
            .kezelo
            .allapot
            .borrow()
            .fuggoben_levo_szerkesztes(&uj.ut)
            .is_none());
        assert_eq!(
            crate::szerkeszto::filters_olvasasa(&ini, "b.png").map_err(|h| h.to_string())?,
            ""
        );
        Ok(())
    })
}

#[test]
fn finomhangolas_a_keso_pipetta_minta_masik_kepre_vagy_masik_alapra_eldobodik() -> Result<(), String>
{
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("551-keso-minta")?;
    let album = alap.0.join("album");
    let a = foto_iras(
        &album.join("a.png"),
        &RgbImage::from_pixel(80, 60, Rgb([120, 80, 60])),
        ImageFormat::Png,
    )?;
    let b = foto_iras(
        &album.join("b.png"),
        &RgbImage::from_pixel(80, 60, Rgb([60, 100, 140])),
        ImageFormat::Png,
    )?;
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, &[a.clone(), b.clone()])?;
        hangolasra(&mut p)?;
        p.jobb_nyil();
        p.varj("a lapozott kép betöltve", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && p.kezelo.allapot.borrow().nezett == Some(1)
                && p.kezelo.szerkeszto.borrow().foto_ut() == Some(b.ut.as_path())
        })?;

        // a válaszok a szerkesztő mostani generációját viszik: itt a kép és az alap dönt
        let generacio = p.kezelo.szerkeszto.borrow().minta_generacio();
        // az első képre indított mintavétel válasza már a másodikat nézi: eldobódik
        let kes = Eredmeny::SzerkesztoMinta {
            id: 0,
            foto: a.ut.clone(),
            alap: String::new(),
            generacio,
            minta: Some([200, 10, 10]),
            param_index: None,
        };
        p.kezelo.egy_eredmeny(&p.app, kes);
        assert_eq!(lanc(&p), "");
        // ugyanaz a kép, de a lánc időközben más: a minta másik alapról való, ezért eldobódik
        let masik_alap = Eredmeny::SzerkesztoMinta {
            id: 1,
            foto: b.ut.clone(),
            alap: "autolight=1;".to_owned(),
            generacio,
            minta: Some([200, 10, 10]),
            param_index: None,
        };
        p.kezelo.egy_eredmeny(&p.app, masik_alap);
        assert_eq!(lanc(&p), "");
        assert!(p
            .kezelo
            .allapot
            .borrow()
            .fuggoben_levo_szerkesztes(&b.ut)
            .is_none());

        // a jó kép és a jó alap: ez érvényes, tehát a szűrés nem mindent dob el
        let jo = Eredmeny::SzerkesztoMinta {
            id: 1,
            foto: b.ut.clone(),
            alap: String::new(),
            generacio,
            minta: Some([200, 10, 10]),
            param_index: None,
        };
        p.kezelo.egy_eredmeny(&p.app, jo);
        let vart = "finetune2=1,0.000000,0.000000,0.000000,ffc80a0a,0.000000;";
        assert_eq!(lanc(&p), vart);
        mentve(&mut p, &b.ut, "b.png", vart)
    })
}
