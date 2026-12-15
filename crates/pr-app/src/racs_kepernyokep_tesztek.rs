//! A kepracs (#346, #359) es az ot belyegfelirat-mod kepernyokepes osszevetese (#389).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use image::ImageFormat;

use super::{futtat, kepek_osszevetese, png_osszevetese, Beallitas, KepernyokepBeallitas};

include!("../tests/data/racs_keptar_mintak.rs");

const SZELESSEG: u32 = 1000;
const MAGASSAG: u32 = 680;
const MENUSOR_MAGAS: u32 = 29;
const RACS_X: u32 = 230;
const RACS_Y: u32 = 51;
const RACS_SZEL: u32 = 770;
const RACS_MAG: u32 = 565;
const RACS_TELJES_MAG: u32 = 605;
const PY_RACS_X: u32 = 272;
const PY_RACS_Y: u32 = 90;
const PY_RACS_SZEL: u32 = 722;
const PY_RACS_MAG: u32 = 459;

/// A mappafejléc-méréshez a leírással és csillaggal ellátott mappa a mintaképtárban.
const FEJLEC_MAPPA: &str = "2024-nyar";
/// A mappafejléc magassága a PicasaPy-rács tetejétől.
const FEJLEC_MAG: u32 = 135;

// az alsó sáv 105 px magas, felső 14 px-es kék csíkja az állapotsor (#419)
const ALSO_SAV_MAG: u32 = 105;
const ALLAPOTSOR_MAG: u32 = 14;
/// A felülethűségi cél: a 64-es csatornaküszöbön eltérő képpontok aránya ez alatt marad.
const FELULETHUSEG_HATAR: f64 = 0.05;
/// A főmenü címeinek száma, és a címek helyének megengedett eltérése képpontban (#419).
const MENUCIMEK_SZAMA: usize = 8;
const CIM_TURES: u32 = 4;

#[cfg(test)]
#[path = "nezetvalto_meres_tesztek.rs"]
mod nezetvalto_meres_tesztek;

const MODOK: [&str; 5] = ["none", "filename", "caption", "tags", "resolution"];
const KUSZOBOK: [u8; 3] = [0, 16, 64];

static TESZT_SORSZAM: AtomicUsize = AtomicUsize::new(0);

#[path = "mappakezelo_kizaras_meres_tesztek.rs"]
mod mappakezelo_kizaras_meres_tesztek;

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let sorszam = TESZT_SORSZAM.fetch_add(1, Ordering::Relaxed);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!(
                "picarust-racs-{nev}-{}-{sorszam}",
                std::process::id()
            ));
        if gyoker.exists() {
            std::fs::remove_dir_all(&gyoker).map_err(|h| h.to_string())?;
        }
        std::fs::create_dir_all(&gyoker).map_err(|h| h.to_string())?;
        Ok(Self(gyoker))
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn hexbol(szoveg: &str) -> Result<Vec<u8>, String> {
    let bajtok = szoveg.as_bytes();
    if !bajtok.len().is_multiple_of(2) {
        return Err("paratlan hosszu hexa adat".to_string());
    }
    let mut ki = Vec::with_capacity(bajtok.len() / 2);
    for par in bajtok.as_chunks::<2>().0 {
        let szam = std::str::from_utf8(par)
            .map_err(|h| h.to_string())
            .and_then(|s| u8::from_str_radix(s, 16).map_err(|h| h.to_string()))?;
        ki.push(szam);
    }
    Ok(ki)
}

fn keptar_ir(keptar: &Path, gyorstar: &Path) -> Result<(), String> {
    use std::io::Write as _;

    for minta in RACS_MINTA_KEPEK {
        let cel = keptar.join(minta.ut);
        if let Some(szulo) = cel.parent() {
            std::fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
        }
        let adat = hexbol(minta.hexa)?;
        let fajl = std::fs::File::create(&cel).map_err(|h| h.to_string())?;
        let mut iro = std::io::BufWriter::new(fajl);
        iro.write_all(&adat).map_err(|h| h.to_string())?;
        let belso = iro.into_inner().map_err(|h| h.to_string())?;
        belso
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(minta.mtime))
            .map_err(|h| h.to_string())?;
    }
    crate::beallitas_tar::kiir(
        gyorstar,
        &[
            (
                crate::mappalista_nezet::KULCS_FA_NEZET,
                crate::mappalista_nezet::TaroltErtek::Logikai(false),
            ),
            (
                crate::mappalista_nezet::KULCS_RENDEZES,
                crate::mappalista_nezet::TaroltErtek::Szoveg("name".to_owned()),
            ),
        ],
    )?;
    Ok(())
}

fn futtat_kulon_szalon(beallitas: Beallitas, cel: KepernyokepBeallitas) -> Result<(), String> {
    std::thread::spawn(move || futtat(&beallitas, &cel))
        .join()
        .map_err(|_| "a kepernyokep-futtato tesztszal panikolt".to_string())?
}

fn kepernyokep_moddal(
    keptar: &Path,
    gyorstar: &Path,
    kimenet: &Path,
    mod_ertek: &str,
) -> Result<(), String> {
    let beallitas = Beallitas::ertelmez(
        [
            "--kepernyokep",
            kimenet.to_str().ok_or("ervenytelen kimeneti utvonal")?,
            "--meret",
            "1000x680",
            "--kepek",
            keptar.to_str().ok_or("ervenytelen keptarutvonal")?,
            "--gyorstar",
            gyorstar.to_str().ok_or("ervenytelen gyorsitotarutvonal")?,
            "--felirat-mod",
            mod_ertek,
        ]
        .into_iter()
        .map(str::to_string),
    )?;
    let cel = beallitas
        .kepernyokep
        .clone()
        .ok_or_else(|| "hianyzik a kepernyokep-beallitas".to_string())?;
    futtat_kulon_szalon(beallitas, cel)
}

fn kepernyokep_allapotsorral(
    keptar: &Path,
    gyorstar: &Path,
    kimenet: &Path,
    szelesseg: u32,
    nezo: Option<usize>,
) -> Result<String, String> {
    let mut kapcsolok = vec![
        "--kepernyokep".to_string(),
        kimenet
            .to_str()
            .ok_or("ervenytelen kimeneti utvonal")?
            .to_string(),
        "--meret".to_string(),
        format!("{szelesseg}x{MAGASSAG}"),
        "--kepek".to_string(),
        keptar
            .to_str()
            .ok_or("ervenytelen keptarutvonal")?
            .to_string(),
        "--gyorstar".to_string(),
        gyorstar
            .to_str()
            .ok_or("ervenytelen gyorsitotarutvonal")?
            .to_string(),
        "--felirat-mod".to_string(),
        "none".to_string(),
    ];
    if let Some(id) = nezo {
        kapcsolok.extend(["--nezo".to_string(), id.to_string()]);
    } else {
        kapcsolok.extend(["--kijelolt".to_string(), "0".to_string()]);
    }
    let beallitas = Beallitas::ertelmez(kapcsolok)?;
    let cel = beallitas
        .kepernyokep
        .clone()
        .ok_or_else(|| "hianyzik a kepernyokep-beallitas".to_string())?;
    futtat_kulon_szalon(beallitas, cel)?;
    super::teszt_allapotszoveg(kimenet).ok_or_else(|| {
        format!(
            "nem olvasható vissza a Rust állapotszövege: {}",
            kimenet.display()
        )
    })
}

fn kivag_es_ment(
    forras: &Path,
    cel: &Path,
    x: u32,
    y: u32,
    szel: u32,
    mag: u32,
) -> Result<(), String> {
    let kep = image::open(forras)
        .map_err(|h| format!("{} nem nyitható meg: {h}", forras.display()))?
        .into_rgb8();
    let kivagas = image::imageops::crop_imm(&kep, x, y, szel, mag).to_image();
    kivagas
        .save_with_format(cel, ImageFormat::Png)
        .map_err(|h| format!("{} mentese sikertelen: {h}", cel.display()))
}

fn allapotsor_index_frissit(keptar: &Path, gyorstar: &Path) -> Result<(), String> {
    let mappak = pr_scan::fa_beolvas(keptar);
    let mut index = pr_index::Index::megnyit(&gyorstar.join(crate::munkasok::INDEX_FAJL))
        .map_err(|hiba| hiba.to_string())?;
    index.frissit(&mappak).map_err(|hiba| hiba.to_string())?;
    Ok(())
}

fn allapotsor_cimkek_irasa(keptar: &Path) -> Result<(), String> {
    for (mappa, tartalom) in [
        (
            "2024-nyar",
            "[kep-0.jpg]\nkeywords=csalad,nyar\n\
             [kep-1.jpg]\nkeywords=nyar\n\
             [kep-2.jpg]\nkeywords=termeszet,fa\n\
             [kep-3.jpg]\nkeywords=kert\n\
             [kep-4.jpg]\nkeywords=tura,2024\n",
        ),
        (
            "2025-tel",
            "[tel-0.jpg]\nkeywords=tel\n\
             [tel-1.jpg]\nkeywords=sport,tel\n",
        ),
    ] {
        std::fs::write(keptar.join(mappa).join(".picasa.ini"), tartalom)
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

#[test]
fn a_racs_kepernyokep_mind_az_ot_feliratmodban_elkeszul() -> Result<(), String> {
    let alap = TesztMappa::uj("ot-mod")?;
    let keptar = alap.0.join("keptar");
    let gyorstar = alap.0.join("gyorstar");
    keptar_ir(&keptar, &gyorstar)?;

    let mut teljesek = Vec::new();
    let mut racsok = Vec::new();
    let mut menualattak = Vec::new();
    for mod_nev in MODOK {
        let teljes = alap.0.join(format!("pr-{mod_nev}.png"));
        let racs = alap.0.join(format!("pr-{mod_nev}-racs.png"));
        let menualatt = alap.0.join(format!("pr-{mod_nev}-menualatt.png"));
        kepernyokep_moddal(&keptar, &gyorstar, &teljes, mod_nev)?;
        kivag_es_ment(&teljes, &racs, RACS_X, RACS_Y, RACS_SZEL, RACS_MAG)?;
        kivag_es_ment(
            &teljes,
            &menualatt,
            0,
            MENUSOR_MAGAS,
            SZELESSEG,
            MAGASSAG - MENUSOR_MAGAS,
        )?;
        teljesek.push((mod_nev, teljes));
        racsok.push((mod_nev, racs));
        menualattak.push((mod_nev, menualatt));
    }

    let none_racs = &racsok[0].1;
    let filename_racs = &racsok[1].1;
    for &(mod_nev, ref racs) in &racsok[1..] {
        let kulonbseg = png_osszevetese(none_racs, racs, 0)?;
        assert!(
            kulonbseg.eltero_pixel > 0,
            "a {mod_nev} mod kepernyokepe nem tert el a none modtol a racs teruleten"
        );
    }
    for &(mod_nev, ref racs) in &racsok[2..] {
        let kulonbseg = png_osszevetese(filename_racs, racs, 0)?;
        assert!(
            kulonbseg.eltero_pixel > 0,
            "a filename módnak el kell térnie a(z) {mod_nev} módtól, mert fájlnevet rajzol"
        );
    }

    let Some(py_mappa) = picasapy_referenciak("PICARUST_PICASAPY_RACS_DIR", "picasapy-racs")?
    else {
        return Ok(());
    };
    let mut kimenet = std::io::stdout();
    for (idx, mod_nev) in MODOK.iter().enumerate() {
        let py_teljes = py_mappa.join(format!("picasapy-{mod_nev}.png"));
        if !py_teljes.is_file() {
            return Err(format!("hianyzik a PicasaPy-kep: {}", py_teljes.display()));
        }
        let py_racs = alap.0.join(format!("py-{mod_nev}-racs.png"));
        let py_racs_t = alap.0.join(format!("py-{mod_nev}-racsteljes.png"));
        let py_menu = alap.0.join(format!("py-{mod_nev}-menualatt.png"));
        let py_belso = alap.0.join(format!("py-{mod_nev}-racsbelso.png"));
        let pr_racs_t = alap.0.join(format!("pr-{mod_nev}-racsteljes.png"));
        let pr_belso = alap.0.join(format!("pr-{mod_nev}-racsbelso.png"));
        kivag_es_ment(&py_teljes, &py_racs, RACS_X, RACS_Y, RACS_SZEL, RACS_MAG)?;
        kivag_es_ment(
            &py_teljes,
            &py_racs_t,
            RACS_X,
            RACS_Y,
            RACS_SZEL,
            RACS_TELJES_MAG,
        )?;
        kivag_es_ment(
            &teljesek[idx].1,
            &pr_racs_t,
            RACS_X,
            RACS_Y,
            RACS_SZEL,
            RACS_TELJES_MAG,
        )?;
        kivag_es_ment(
            &py_teljes,
            &py_menu,
            0,
            MENUSOR_MAGAS,
            SZELESSEG,
            MAGASSAG - MENUSOR_MAGAS,
        )?;
        kivag_es_ment(
            &py_teljes,
            &py_belso,
            PY_RACS_X,
            PY_RACS_Y,
            PY_RACS_SZEL,
            PY_RACS_MAG,
        )?;
        // A képrács belseje mindkét képen a PicasaPy (272,90) pontján kezdődik.
        kivag_es_ment(
            &teljesek[idx].1,
            &pr_belso,
            PY_RACS_X,
            PY_RACS_Y,
            PY_RACS_SZEL,
            PY_RACS_MAG,
        )?;
        for kuszob in KUSZOBOK {
            let racs_e = png_osszevetese(&racsok[idx].1, &py_racs, kuszob)?;
            let teljes_e = png_osszevetese(&pr_racs_t, &py_racs_t, kuszob)?;
            let menu_e = png_osszevetese(&menualattak[idx].1, &py_menu, kuszob)?;
            let belso_e = png_osszevetese(&pr_belso, &py_belso, kuszob)?;
            for (terulet, e) in [
                ("racs", &racs_e),
                ("racsteljes", &teljes_e),
                ("menualatt", &menu_e),
                ("racsbelso", &belso_e),
            ] {
                assert!(e.osszes_pixel > 0, "ures osszevetes: {mod_nev} {terulet}");
                // a felülethűségi kapu sorformája (FELULETHUSEG)
                writeln!(
                    kimenet,
                    "FELULETHUSEG: {mod_nev}-{terulet} kuszob={kuszob} eltero={}/{}",
                    e.eltero_pixel, e.osszes_pixel
                )
                .map_err(|hiba| hiba.to_string())?;
            }
        }
    }
    Ok(())
}

#[test]
fn a_mappafejlec_leirassal_es_csillaggal_egyezik_a_picasapyvel() -> Result<(), String> {
    let alap = TesztMappa::uj("fejlec-leiras-csillag")?;
    let keptar = alap.0.join("keptar");
    let gyorstar = alap.0.join("gyorstar");
    keptar_ir(&keptar, &gyorstar)?;
    std::fs::write(
        keptar.join(FEJLEC_MAPPA).join(".picasa.ini"),
        "[Picasa]\ndescription=Balatoni nyar\n[kep-0.jpg]\nstar=yes\n",
    )
    .map_err(|h| h.to_string())?;

    let pr_teljes = alap.0.join("pr-fejlec.png");
    let pr_racs = alap.0.join("pr-fejlec-racs.png");
    let pr_fejlec = alap.0.join("pr-fejlec-sav.png");
    kepernyokep_moddal(&keptar, &gyorstar, &pr_teljes, "none")?;
    kivag_es_ment(&pr_teljes, &pr_racs, RACS_X, RACS_Y, RACS_SZEL, RACS_MAG)?;
    kivag_es_ment(
        &pr_teljes,
        &pr_fejlec,
        PY_RACS_X,
        PY_RACS_Y,
        PY_RACS_SZEL,
        FEJLEC_MAG,
    )?;

    let Some(py_mappa) = picasapy_referenciak("PICARUST_PICASAPY_FEJLEC_DIR", "picasapy-fejlec")?
    else {
        return Ok(());
    };
    let py_teljes = py_mappa.join("picasapy-fejlec.png");
    if !py_teljes.is_file() {
        return Err(format!("hianyzik a PicasaPy-kep: {}", py_teljes.display()));
    }
    let py_racs = alap.0.join("py-fejlec-racs.png");
    let py_fejlec = alap.0.join("py-fejlec-sav.png");
    kivag_es_ment(&py_teljes, &py_racs, RACS_X, RACS_Y, RACS_SZEL, RACS_MAG)?;
    kivag_es_ment(
        &py_teljes,
        &py_fejlec,
        PY_RACS_X,
        PY_RACS_Y,
        PY_RACS_SZEL,
        FEJLEC_MAG,
    )?;

    let mut kimenet = std::io::stdout();
    for kuszob in KUSZOBOK {
        let racs_e = png_osszevetese(&pr_racs, &py_racs, kuszob)?;
        let fejlec_e = png_osszevetese(&pr_fejlec, &py_fejlec, kuszob)?;
        for (terulet, e) in [
            ("fejlec-racs", &racs_e),
            ("fejlec-leiras-csillag", &fejlec_e),
        ] {
            assert!(e.osszes_pixel > 0, "ures osszevetes: {terulet}");
            // a felülethűségi kapu sorformája (FELULETHUSEG)
            writeln!(
                kimenet,
                "FELULETHUSEG: {terulet} kuszob={kuszob} eltero={}/{}",
                e.eltero_pixel, e.osszes_pixel
            )
            .map_err(|hiba| hiba.to_string())?;
            if kuszob == 64 {
                assert!(
                    e.eltero_arany() <= 0.05,
                    "{terulet} elteres 5% felett: {}/{}",
                    e.eltero_pixel,
                    e.osszes_pixel
                );
            }
        }
    }
    Ok(())
}

/// A leírás és a csillag nem csak a PicasaPy-összevetés zajában tűnhet el: ugyanaz a képtár
/// `.picasa.ini` nélkül a leírássoron és a ☆ gombon is kimutathatóan másképp rajzolódik.
#[test]
fn a_leiras_es_a_csillagozott_gomb_latszik_a_rajzolt_fejlecen() -> Result<(), String> {
    let alap = TesztMappa::uj("fejlec-latszik")?;
    let gyorstar = alap.0.join("gyorstar");
    let ini_nelkul = alap.0.join("keptar-ini-nelkul");
    let ini_val = alap.0.join("keptar-ini-val");
    keptar_ir(&ini_nelkul, &gyorstar)?;
    keptar_ir(&ini_val, &gyorstar)?;
    std::fs::write(
        ini_val.join(FEJLEC_MAPPA).join(".picasa.ini"),
        "[Picasa]\ndescription=Balatoni nyar\n[kep-0.jpg]\nstar=yes\n",
    )
    .map_err(|h| h.to_string())?;

    let teljes_nelkul = alap.0.join("nelkul.png");
    let teljes_val = alap.0.join("val.png");
    kepernyokep_moddal(&ini_nelkul, &gyorstar, &teljes_nelkul, "none")?;
    kepernyokep_moddal(&ini_val, &gyorstar, &teljes_val, "none")?;

    for (terulet, x, y, szel, mag) in [
        ("leirassor", PY_RACS_X + 28, PY_RACS_Y + 113, 600, 18),
        ("csillag-gomb", PY_RACS_X + 60, PY_RACS_Y + 80, 31, 22),
    ] {
        let nelkul = alap.0.join(format!("nelkul-{terulet}.png"));
        let val = alap.0.join(format!("val-{terulet}.png"));
        kivag_es_ment(&teljes_nelkul, &nelkul, x, y, szel, mag)?;
        kivag_es_ment(&teljes_val, &val, x, y, szel, mag)?;
        let kulonbseg = png_osszevetese(&nelkul, &val, 16)?;
        assert!(
            kulonbseg.eltero_pixel > 0,
            "a {terulet} nem valtozott a .picasa.ini hatasara"
        );
    }
    Ok(())
}

/// A leírássor tintájának első oszlopa és szélessége: a nem közel fehér képpontokat tartalmazó
/// oszlopok szélső értékei (a fejléc háttere fehér, a leírás szövege `#5a5750`).
fn tinta_merete(ut: &Path) -> Result<(u32, u32), String> {
    let kep = image::open(ut).map_err(|h| h.to_string())?.to_rgb8();
    let tintas_oszlopok: Vec<u32> = (0..kep.width())
        .filter(|&x| {
            (0..kep.height()).any(|y| kep.get_pixel(x, y).0.iter().min().is_some_and(|c| *c < 200))
        })
        .collect();
    match (tintas_oszlopok.first(), tintas_oszlopok.last()) {
        (Some(elso), Some(utolso)) => Ok((*elso, utolso - elso + 1)),
        _ => Err(format!("nincs tinta a leírássorban: {}", ut.display())),
    }
}

/// Az első oszlop, ahol a két csík képpontra eltér.
fn elso_eltero_oszlop(egyik: &Path, masik: &Path) -> Result<Option<u32>, String> {
    let egyik = image::open(egyik).map_err(|h| h.to_string())?.to_rgb8();
    let masik = image::open(masik).map_err(|h| h.to_string())?.to_rgb8();
    if egyik.dimensions() != masik.dimensions() {
        return Err("a két csík mérete eltér".to_string());
    }
    Ok((0..egyik.width())
        .find(|&x| (0..egyik.height()).any(|y| egyik.get_pixel(x, y) != masik.get_pixel(x, y))))
}

/// A leírássor a pontos leírásszöveget rajzolja (#414): a tinta a mező bal szélén kezdődik, a
/// szélessége a szöveg hosszával arányos és a PicasaPy leírássorához közel áll, egyetlen betű
/// cseréje csak a betű helyén változtat a képen, és a PicasaPy leírássorához a helyes szöveg áll
/// a legközelebb (a hiányzó és a hosszabb, más szöveg távolabb van), nem csak "valami változott".
#[test]
fn a_leirassor_a_pontos_leirasszoveget_rajzolja_a_picasapy_szerint() -> Result<(), String> {
    const ROVID: &str = "Balatoni nyar";
    const HOSSZU: &str = "Balatoni nyar es a Tisza-to kornyeke";
    const MASIK_VEGZODES: &str = "Balatoni nyal";
    let alap = TesztMappa::uj("fejlec-leirassor")?;
    let gyorstar = alap.0.join("gyorstar");
    let mut csikok = Vec::new();
    for (nev, szoveg) in [
        ("nelkul", ""),
        ("rovid", ROVID),
        ("hosszu", HOSSZU),
        ("masik", MASIK_VEGZODES),
    ] {
        let keptar = alap.0.join(format!("keptar-{nev}"));
        keptar_ir(&keptar, &gyorstar)?;
        if !szoveg.is_empty() {
            std::fs::write(
                keptar.join(FEJLEC_MAPPA).join(".picasa.ini"),
                format!("[Picasa]\ndescription={szoveg}\n[kep-0.jpg]\nstar=yes\n"),
            )
            .map_err(|h| h.to_string())?;
        }
        let teljes = alap.0.join(format!("{nev}.png"));
        kepernyokep_moddal(&keptar, &gyorstar, &teljes, "none")?;
        let csik = alap.0.join(format!("{nev}-csik.png"));
        kivag_es_ment(&teljes, &csik, PY_RACS_X + 28, PY_RACS_Y + 113, 600, 18)?;
        csikok.push(csik);
    }
    let (nelkul, rovid, hosszu, masik) = (&csikok[0], &csikok[1], &csikok[2], &csikok[3]);

    let (rovid_elso, rovid_szel) = tinta_merete(rovid)?;
    let (hosszu_elso, hosszu_szel) = tinta_merete(hosszu)?;
    assert!(
        rovid_elso <= 6 && hosszu_elso <= 6,
        "a leírás nem a mező bal szélén kezdődik: {rovid_elso} és {hosszu_elso}"
    );
    let arany = f64::from(hosszu_szel) / f64::from(rovid_szel);
    let var = HOSSZU.chars().count() as f64 / ROVID.chars().count() as f64;
    assert!(
        arany > var * 0.75 && arany < var * 1.25,
        "a tinta szélessége nem a szöveg hosszával arányos: {rovid_szel} és {hosszu_szel} px, \
         arány {arany:.2}, várt {var:.2}"
    );

    // Az utolsó betű cseréje előtt a csík oszlopról oszlopra azonos, a változás a szöveg végén van.
    let eltero_oszlop =
        elso_eltero_oszlop(rovid, masik)?.ok_or("a különböző leírás ugyanazt a csíkot rajzolta")?;
    assert!(
        f64::from(eltero_oszlop) >= f64::from(rovid_elso) + f64::from(rovid_szel) * 0.75
            && eltero_oszlop <= rovid_elso + rovid_szel,
        "az utolsó betű cseréje nem a szöveg végén változtat: {eltero_oszlop}. oszlop, a tinta \
         {rovid_elso}..{} között van",
        rovid_elso + rovid_szel
    );

    let Some(py_mappa) = picasapy_referenciak("PICARUST_PICASAPY_FEJLEC_DIR", "picasapy-fejlec")?
    else {
        return Ok(());
    };
    let py_teljes = py_mappa.join("picasapy-fejlec.png");
    if !py_teljes.is_file() {
        return Err(format!("hianyzik a PicasaPy-kep: {}", py_teljes.display()));
    }
    let py_csik = alap.0.join("py-csik.png");
    kivag_es_ment(
        &py_teljes,
        &py_csik,
        PY_RACS_X + 28,
        PY_RACS_Y + 113,
        600,
        18,
    )?;
    // A Colabon nincs a PicasaPy betűtípusa: ugyanaz a 13 px-es szöveg ott 99 px széles, a PicasaPy-ban
    // 79 px (arány 1,25, mért 2026-12-09). A határ ezért csak a durva eltérést fogja
    // meg (törölt, elcsúszott vagy más hosszúságú szöveg); a pontos szöveget a fenti, betű szerinti
    // és arányossági próba igazolja.
    let (py_elso, py_szel) = tinta_merete(&py_csik)?;
    let szel_arany = f64::from(rovid_szel) / f64::from(py_szel);
    let mut kimenet = std::io::stdout();
    writeln!(
        kimenet,
        "FELULETHUSEG: fejlec-leirassor-tinta py={py_elso}+{py_szel} pr={rovid_elso}+{rovid_szel} arany={szel_arany:.2}"
    )
    .map_err(|hiba| hiba.to_string())?;
    assert!(
        (0.6..=1.7).contains(&szel_arany),
        "a leírás tintájának szélessége a PicasaPyétól eltér: pr {rovid_szel}, py {py_szel}"
    );
    let mut eltero = Vec::new();
    for (nev, csik) in [("nelkul", nelkul), ("rovid", rovid), ("hosszu", hosszu)] {
        let e = png_osszevetese(csik, &py_csik, 64)?;
        writeln!(
            kimenet,
            "FELULETHUSEG: fejlec-leirassor-{nev} kuszob=64 eltero={}/{}",
            e.eltero_pixel, e.osszes_pixel
        )
        .map_err(|hiba| hiba.to_string())?;
        eltero.push(e.eltero_pixel);
    }
    assert!(
        eltero[1] < eltero[0] && eltero[1] < eltero[2],
        "a PicasaPy leírássorához nem a helyes szöveg áll legközelebb: nélkül {}, helyes {}, hosszú {}",
        eltero[0],
        eltero[1],
        eltero[2]
    );
    Ok(())
}

/// A PicasaPy-referenciaképek mappája (a `racs_kep_picasapy.py` és társa kimenete): a környezeti
/// változóból, annak híján a munkafa `.meres/<almappa>/` mappájából. Ha egyik sincs (például a CI-n,
/// mert a `.meres` gitből kizárt), az összevetés kimarad; a Colabon futó `ell teszt` megkapja.
fn picasapy_referenciak(
    kornyezeti_valtozo: &str,
    almappa: &str,
) -> Result<Option<PathBuf>, String> {
    if let Some(mappa) = std::env::var_os(kornyezeti_valtozo).map(PathBuf::from) {
        return Ok(Some(mappa));
    }
    let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
    let alapertelmezett = munkafa.join(".meres").join(almappa);
    Ok(alapertelmezett.is_dir().then_some(alapertelmezett))
}

/// A menüsor feliratainak vízszintes sávjai: a festett oszlopok összefüggő szakaszai, hatképpontos
/// résnél kisebb hézaggal egyesítve, így egy cím betűi egy sávba kerülnek.
fn cimsavok(kep: &image::RgbImage) -> Vec<(u32, u32)> {
    let hatter = *kep.get_pixel(SZELESSEG / 2, 5);
    let festett = |x: u32| {
        (2..MENUSOR_MAGAS - 3).any(|y| {
            let pont = kep.get_pixel(x, y);
            (0..3).any(|csatorna| pont.0[csatorna].abs_diff(hatter.0[csatorna]) > 60)
        })
    };
    let mut savok: Vec<(u32, u32)> = Vec::new();
    for x in (0..SZELESSEG).filter(|&x| festett(x)) {
        match savok.last_mut() {
            Some(sav) if x - sav.1 <= 6 => sav.1 = x,
            _ => savok.push((x, x)),
        }
    }
    savok
}

/// A főablak, a menüsor és az állapotsor a PicasaPy képével, a program beágyazott Open Sans
/// betűjével (#419). A területek a PicasaPy 1000x680-as képéről valók: a teljes ablak, a 29 px-es
/// menüsor és a 14 px-es állapotsor az alsó sáv tetején. A főablakra az 5%-os cél kötelező; a két
/// sávra csak mért sort ír, mert a maradék eltérésük a betűmérésből és elrendezésből jön (a mérés:
/// #419 jelentése): a PicasaPy menüsora aláhúzza a gyorsbetűket, és jobbra kiírja a
/// Google-bejelentkezés linkjét, a címek és az állapotsor szövege fél képpontos törtszélességgel
/// követi egymást (a Slint egész képpontra kerekít).
#[test]
fn a_foablak_menusor_es_allapotsor_a_picasapy_kepevel_egyezik() -> Result<(), String> {
    let mut kimenet = std::io::stdout();
    let Some(py_mappa) = picasapy_referenciak("PICARUST_PICASAPY_RACS_DIR", "picasapy-racs")?
    else {
        writeln!(
            kimenet,
            "FELULETHUSEG: kimarad, nincs PicasaPy-referencia (.meres)"
        )
        .map_err(|hiba| hiba.to_string())?;
        return Ok(());
    };
    let py_teljes = py_mappa.join("picasapy-none.png");
    if !py_teljes.is_file() {
        return Err(format!("hianyzik a PicasaPy-kep: {}", py_teljes.display()));
    }
    let alap = TesztMappa::uj("foablak")?;
    let keptar = alap.0.join("keptar");
    let gyorstar = alap.0.join("gyorstar");
    keptar_ir(&keptar, &gyorstar)?;
    let pr_teljes = alap.0.join("pr-none.png");
    kepernyokep_moddal(&keptar, &gyorstar, &pr_teljes, "none")?;
    let pr_kep = image::open(&pr_teljes)
        .map_err(|h| h.to_string())?
        .into_rgb8();
    let py_kep = image::open(&py_teljes)
        .map_err(|h| h.to_string())?
        .into_rgb8();

    let allapotsor_y = MAGASSAG - ALSO_SAV_MAG;
    // (név, x, y, szélesség, magasság, kötelező-e az 5%-os cél)
    let teruletek = [
        ("foablak", 0, 0, SZELESSEG, MAGASSAG, true),
        ("menusor", 0, 0, SZELESSEG, MENUSOR_MAGAS, false),
        (
            "allapotsor",
            0,
            allapotsor_y,
            SZELESSEG,
            ALLAPOTSOR_MAG,
            false,
        ),
    ];
    let mut hibak = Vec::new();
    for (nev, x, y, szel, mag, kotelezo) in teruletek {
        let pr_resz = image::imageops::crop_imm(&pr_kep, x, y, szel, mag).to_image();
        let py_resz = image::imageops::crop_imm(&py_kep, x, y, szel, mag).to_image();
        for kuszob in KUSZOBOK {
            let e = kepek_osszevetese(&pr_resz, &py_resz, kuszob)?;
            assert!(e.osszes_pixel > 0, "ures osszevetes: {nev}");
            writeln!(
                kimenet,
                "FELULETHUSEG: {nev} kuszob={kuszob} eltero={}/{}",
                e.eltero_pixel, e.osszes_pixel
            )
            .map_err(|hiba| hiba.to_string())?;
            if kotelezo && kuszob == 64 && e.eltero_arany() >= FELULETHUSEG_HATAR {
                hibak.push(format!(
                    "{nev}: {}/{} eltero keppont ({:.2}%) a 64-es kuszobon",
                    e.eltero_pixel,
                    e.osszes_pixel,
                    e.eltero_arany() * 100.0
                ));
            }
        }
    }
    // A képernyőkép a beágyazott betűvel rajzol: a nyolc menücím sávja a PicasaPy képén mértek
    // közelében kezdődik és végződik. A tartalékbetű 10 px fölötti eltérést adna; a megengedett
    // négy képpont a Slint egész képpontra kerekített címszélességeinek halmozódó eltérése.
    let (pr_savok, py_savok) = (cimsavok(&pr_kep), cimsavok(&py_kep));
    if pr_savok.len() < MENUCIMEK_SZAMA || py_savok.len() < MENUCIMEK_SZAMA {
        hibak.push(format!(
            "a menucimek savjai: PicaRust {pr_savok:?}, PicasaPy {py_savok:?}"
        ));
    }
    for (sorszam, (pr_sav, py_sav)) in pr_savok
        .iter()
        .zip(&py_savok)
        .take(MENUCIMEK_SZAMA)
        .enumerate()
    {
        writeln!(
            kimenet,
            "BETU_MERES: menucim-{sorszam} picarust={pr_sav:?} picasapy={py_sav:?}"
        )
        .map_err(|hiba| hiba.to_string())?;
        if pr_sav.0.abs_diff(py_sav.0) > CIM_TURES || pr_sav.1.abs_diff(py_sav.1) > CIM_TURES {
            hibak.push(format!(
                "a(z) {sorszam}. menucim helye {pr_sav:?}, a PicasaPy-ban {py_sav:?}"
            ));
        }
    }
    assert!(
        hibak.is_empty(),
        "a PicasaPy-tol 5% fole teres vagy eltero menucimek: {}",
        hibak.join("; ")
    );
    Ok(())
}

/// A PicasaPy nyitott néző- és rácssávjának mért képei az indexelt mintaképtárral.
#[test]
fn az_allapotsor_kepe_racsban_es_nezoben_a_picasapyval_egyezik() -> Result<(), String> {
    let alap = TesztMappa::uj("allapotsor")?;
    let keptar = alap.0.join("keptar");
    let gyorstar = alap.0.join("gyorstar");
    keptar_ir(&keptar, &gyorstar)?;
    allapotsor_cimkek_irasa(&keptar)?;
    allapotsor_index_frissit(&keptar, &gyorstar)?;

    for (nev, nezo) in [
        ("racs", None),
        ("nezo", Some(0)),
        ("nezo-lapozott", Some(1)),
    ] {
        let py_kep = crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-racs",
            &format!("picasapy-allapotsor-{nev}.png"),
        )?;
        let (szelesseg, magassag) = image::image_dimensions(&py_kep)
            .map_err(|hiba| format!("{} mérete nem olvasható: {hiba}", py_kep.display()))?;
        assert_eq!(magassag, ALLAPOTSOR_MAG, "PicasaPy-sáv: {nev}");

        let teljes = alap.0.join(format!("picarust-{nev}.png"));
        let rust_szoveg = kepernyokep_allapotsorral(&keptar, &gyorstar, &teljes, szelesseg, nezo)?;
        let py_szoveg_ut = crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-racs",
            &format!("picasapy-allapotsor-{nev}.txt"),
        )?;
        let py_szoveg = std::fs::read_to_string(&py_szoveg_ut)
            .map_err(|hiba| format!("{} nem olvasható: {hiba}", py_szoveg_ut.display()))?;
        assert!(
            !py_szoveg.trim().is_empty(),
            "üres PicasaPy állapotszöveg: {nev}"
        );
        assert_eq!(rust_szoveg, py_szoveg, "az állapotsor szövege eltér: {nev}");

        let rust_sav = alap.0.join(format!("picarust-allapotsor-{nev}.png"));
        kivag_es_ment(
            &teljes,
            &rust_sav,
            0,
            MAGASSAG - ALSO_SAV_MAG,
            szelesseg,
            ALLAPOTSOR_MAG,
        )?;

        // A teljes sávot a betűpixelekkel együtt mérjük; a PicasaPy referenciafájl verziózott.
        let py_kivagas = image::open(&py_kep)
            .map_err(|hiba| format!("{} nem nyitható meg: {hiba}", py_kep.display()))?
            .into_rgb8();
        let rust_kivagas = image::open(&rust_sav)
            .map_err(|hiba| format!("{} nem nyitható meg: {hiba}", rust_sav.display()))?
            .into_rgb8();
        let elteres = kepek_osszevetese(&rust_kivagas, &py_kivagas, 64)?;
        assert!(elteres.osszes_pixel > 0, "üres összevetés: {nev}");
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG: allapotsor-{nev} terulet=0,{},{}x{} kuszob=64 eltero={}/{}",
            MAGASSAG - ALSO_SAV_MAG,
            szelesseg,
            ALLAPOTSOR_MAG,
            elteres.eltero_pixel,
            elteres.osszes_pixel
        )
        .map_err(|hiba| hiba.to_string())?;
        assert!(
            elteres.eltero_arany() <= FELULETHUSEG_HATAR,
            "az állapotsor a betűpixelekkel együtt több mint 5%-ban eltér: {nev}, {}/{}",
            elteres.eltero_pixel,
            elteres.osszes_pixel
        );

        let (py_bal, py_jobb) = tinta_szelessege(&py_kivagas)?;
        let (rust_bal, rust_jobb) = tinta_szelessege(&rust_kivagas)?;
        let bal_elteres = py_bal.abs_diff(rust_bal);
        let jobb_elteres = py_jobb.abs_diff(rust_jobb);
        writeln!(
            std::io::stdout(),
            "ALLAPOTSOR_SZOVEGSZEL: {nev} py={py_bal}..{py_jobb} pr={rust_bal}..{rust_jobb} elteres_bal={bal_elteres} elteres_jobb={jobb_elteres} tures=3"
        )
        .map_err(|hiba| hiba.to_string())?;
        assert!(
            bal_elteres <= 3 && jobb_elteres <= 3,
            "az állapotsor szövegszéle eltér: {nev}, PicasaPy={py_bal}..{py_jobb}, PicaRust={rust_bal}..{rust_jobb}"
        );
    }
    Ok(())
}

fn tinta_szelessege(kep: &image::RgbImage) -> Result<(u32, u32), String> {
    let hatter = kep.get_pixel(0, 0).0;
    let tinta: Vec<u32> = (0..kep.width())
        .filter(|&x| {
            (0..kep.height()).any(|y| {
                let pixel = kep.get_pixel(x, y).0;
                (0..3).any(|csatorna| pixel[csatorna].abs_diff(hatter[csatorna]) > 48)
            })
        })
        .collect();
    match (tinta.first(), tinta.last()) {
        (Some(&bal), Some(&jobb)) => Ok((bal, jobb)),
        _ => Err("az állapotsor képén nincs kimutatható szövegtinta".to_string()),
    }
}

/// A JPEG APP13 (IPTC) szegmensének kiürítése a tesztkontrollhoz, változatlan fájlmérettel, `.picasa.ini` írása nélkül.
fn jpeg_app13_nelkul(adat: &[u8]) -> Vec<u8> {
    if !adat.starts_with(b"\xff\xd8") {
        return adat.to_vec();
    }
    let mut ki = vec![0xff, 0xd8];
    let mut i = 2;
    while i + 1 < adat.len() && adat[i] == 0xff {
        let jel = adat[i + 1];
        if jel == 0xda || jel == 0xd9 {
            ki.extend_from_slice(&adat[i..]);
            return ki;
        }
        if i + 3 >= adat.len() {
            break;
        }
        let hossz = u16::from_be_bytes([adat[i + 2], adat[i + 3]]) as usize;
        let veg = (i + 2 + hossz).min(adat.len());
        if jel == 0xed {
            // azonos hosszú, üres megjegyzés: a kiírt fájlméret ne változzon, csak a címkék tűnjenek el
            ki.extend_from_slice(&[0xff, 0xfe, adat[i + 2], adat[i + 3]]);
            ki.resize(ki.len() + veg.saturating_sub(i + 4), 0);
        } else {
            ki.extend_from_slice(&adat[i..veg]);
        }
        i = veg;
    }
    ki.extend_from_slice(&adat[i..]);
    ki
}

/// Az állapotsor a képfájlokba írt IPTC-kulcsszavakat `.picasa.ini` nélkül is megjeleníti (#500).
#[test]
fn az_allapotsor_iptc_cimkes_keptarnal_ini_nelkul_is_kiirja_a_cimkeket() -> Result<(), String> {
    let alap = TesztMappa::uj("allapotsor-iptc-ini-nelkul")?;
    let keptar_iptc = alap.0.join("keptar-iptc");
    let keptar_nelkul = alap.0.join("keptar-iptc-nelkul");
    let gyorstar_iptc = alap.0.join("gyorstar-iptc");
    let gyorstar_nelkul = alap.0.join("gyorstar-nelkul");
    keptar_ir(&keptar_iptc, &gyorstar_iptc)?;
    keptar_ir(&keptar_nelkul, &gyorstar_nelkul)?;
    for minta in RACS_MINTA_KEPEK {
        let cel = keptar_nelkul.join(minta.ut);
        let eredeti = std::fs::read(&cel).map_err(|h| h.to_string())?;
        let tisztitott = jpeg_app13_nelkul(&eredeti);
        std::fs::write(&cel, tisztitott).map_err(|h| h.to_string())?;
        let fajl = std::fs::File::options()
            .write(true)
            .open(&cel)
            .map_err(|h| h.to_string())?;
        fajl.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(minta.mtime))
            .map_err(|h| h.to_string())?;
    }

    let teljes_iptc = alap.0.join("pr-iptc.png");
    let teljes_nelkul = alap.0.join("pr-nelkul.png");
    kepernyokep_moddal(&keptar_iptc, &gyorstar_iptc, &teljes_iptc, "none")?;
    kepernyokep_moddal(&keptar_nelkul, &gyorstar_nelkul, &teljes_nelkul, "none")?;

    let sav_iptc = alap.0.join("sav-iptc.png");
    let sav_nelkul = alap.0.join("sav-nelkul.png");
    let allapotsor_y = MAGASSAG - ALSO_SAV_MAG;
    kivag_es_ment(
        &teljes_iptc,
        &sav_iptc,
        0,
        allapotsor_y,
        SZELESSEG,
        ALLAPOTSOR_MAG,
    )?;
    kivag_es_ment(
        &teljes_nelkul,
        &sav_nelkul,
        0,
        allapotsor_y,
        SZELESSEG,
        ALLAPOTSOR_MAG,
    )?;

    let kulonbseg = png_osszevetese(&sav_iptc, &sav_nelkul, 64)?;
    assert!(
        kulonbseg.eltero_pixel > 100,
        "az IPTC-címkés és címke nélküli állapotsor nem tért el kellőképpen: {}/{}",
        kulonbseg.eltero_pixel,
        kulonbseg.osszes_pixel
    );
    Ok(())
}
