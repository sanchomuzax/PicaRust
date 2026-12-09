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
// az alsó sáv 105 px magas, felső 14 px-es kék csíkja az állapotsor (#419)
const ALSO_SAV_MAG: u32 = 105;
const ALLAPOTSOR_MAG: u32 = 14;
/// A felülethűségi cél: a 64-es csatornaküszöbön eltérő képpontok aránya ez alatt marad.
const FELULETHUSEG_HATAR: f64 = 0.05;
/// A főmenü címeinek száma, és a címek helyének megengedett eltérése képpontban (#419).
const MENUCIMEK_SZAMA: usize = 8;
const CIM_TURES: u32 = 4;

const MODOK: [&str; 5] = ["none", "filename", "caption", "tags", "resolution"];
const KUSZOBOK: [u8; 3] = [0, 16, 64];

static TESZT_SORSZAM: AtomicUsize = AtomicUsize::new(0);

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

/// A PicasaPy-referencia (`racs_kep_picasapy.py` kimenete): a környezeti változóból vagy a
/// munkafa `.meres/picasapy-racs/` mappájából; ha egyik sincs, nincs mit összevetni.
fn picasapy_referencia_mappa() -> Option<PathBuf> {
    let alapertelmezett = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .map(|munkafa| munkafa.join(".meres").join("picasapy-racs"))
        .filter(|mappa| mappa.is_dir());
    std::env::var_os("PICARUST_PICASAPY_RACS_DIR")
        .map(PathBuf::from)
        .or(alapertelmezett)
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

    // A PicasaPy-referencia (racs_kep_picasapy.py kimenete) a környezeti változóból vagy a munkafa
    // `.meres/picasapy-racs/` mappájából jön (a `.tmp` nem jut ki a Colabra, a `.meres` igen, de a
    // gitből kizárt); ha egyik sincs, az összevetés kimarad.
    if let Some(py_mappa) = picasapy_referencia_mappa() {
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
    }
    Ok(())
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
/// sávra csak mért sort ír, mert a maradék eltérésük nem a betűből jön (a mérés: #419 jelentése):
/// a PicasaPy menüsora aláhúzza a gyorsbetűket, és jobbra kiírja a Google-bejelentkezés linkjét,
/// a címek fél képpontos törtszélességgel követik egymást (a Slint egész képpontra kerekít), az
/// állapotsor pedig a PicaRust indexéből nem kapja meg a Címkék részt.
#[test]
fn a_foablak_menusor_es_allapotsor_a_picasapy_kepevel_egyezik() -> Result<(), String> {
    let mut kimenet = std::io::stdout();
    let Some(py_mappa) = picasapy_referencia_mappa() else {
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
