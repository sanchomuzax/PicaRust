//! A Poszter készítése motorja (#929), csak háttérszálról. A sorok és oszlopok
//! számát a nagyítás adja mindkét tengelyen, átfedésnél a belső széleken a cella
//! tized részével nyúlik túl a vágás. Minden lap JPEG, 90-es minőséggel,
//! oszlop-sor-alapnév néven kerül a forrás mappájába, ahogy a PicasaPy teszi.
use image::RgbImage;
use pr_ini::mezok::photo_fields;
use pr_ini::{Encoding, IniDocument};
use std::path::{Path, PathBuf};
/// A választható nagyítás értékei százalékban.
pub const NAGYITASOK: [u32; 9] = [200, 300, 400, 500, 600, 700, 800, 900, 1000];
/// Egy cella vágási határa egy tengelyen, átfedés esetén a belső széleken
/// a cella méretének tized részével kiterjesztett, ahogy a PicasaPy számolja.
fn hatar(hossz: u32, darab: u32, sorszam: u32, atfedes: bool) -> (u32, u32) {
    let mut kezdet = sorszam * hossz / darab;
    let mut veg = (sorszam + 1) * hossz / darab;
    if atfedes {
        // A PicasaPy kerekítése a felet a páros szám felé viszi.
        let nyulas = ((veg - kezdet) as f64 * 0.10).round_ties_even() as u32;
        if sorszam > 0 {
            kezdet = kezdet.saturating_sub(nyulas);
        }
        if sorszam + 1 < darab {
            veg = (veg + nyulas).min(hossz);
        }
    }
    (kezdet, veg)
}
/// A kép vágása soronként, oszloponként. Minden lap az oszlop és a
/// sor sorszámával együtt érkezik, nullától számolva.
pub fn lapokra_vag(kep: &RgbImage, nagyitas: u32, atfedes: bool) -> Vec<(u32, u32, RgbImage)> {
    let darab = nagyitas / 100;
    let (szel, mag) = kep.dimensions();
    let mut lapok = Vec::new();
    for sor in 0..darab {
        let (felso, also) = hatar(mag, darab, sor, atfedes);
        for oszlop in 0..darab {
            let (bal, jobb) = hatar(szel, darab, oszlop, atfedes);
            let lap =
                image::imageops::crop_imm(kep, bal, felso, jobb - bal, also - felso).to_image();
            lapok.push((oszlop, sor, lap));
        }
    }
    lapok
}
/// A szerkesztett forráskép: EXIF-tájolás, a `.picasa.ini` szűrői, vágása,
/// tükrözése és forgatása, ahogy a PicasaPy poszter olvassa. A mentett
/// felirat nem kerül rá, a PicasaPy sem rajzolja rá. Olvashatatlan ini
/// esetén hiba jön, mert szerkesztés nélkül minden lap mást adna, mint
/// amit a felhasználó lát. A `.picasa.ini` fájlba nem írunk.
fn szerkesztett_kep(forras: &Path) -> Result<RgbImage, String> {
    let mut lanc = String::new();
    let mut crop = None;
    let mut forgatas = 0;
    let mut tukrozes = 0;
    if let (Some(mappa), Some(nev)) = (forras.parent(), forras.file_name()) {
        let ini_ut = [".picasa.ini", "Picasa.ini"]
            .iter()
            .map(|n| mappa.join(n))
            .find(|ut| ut.exists());
        if let Some(ini_ut) = ini_ut {
            let dokumentum = std::fs::read(&ini_ut)
                .map_err(|e| e.to_string())
                .and_then(|bajtok| IniDocument::parse(&bajtok).map_err(|e| e.to_string()))
                .map_err(|e| {
                    format!(
                        "a kép szerkesztései nem olvashatók ({}): {e}",
                        ini_ut.display()
                    )
                })?;
            if let Some(szakasz) = szakasz(&dokumentum, nev) {
                let mezok = photo_fields(&dokumentum, szakasz.name());
                lanc = mezok.filters.unwrap_or_default().to_owned();
                crop = szakasz.get("crop").map(str::to_owned);
                forgatas = mezok.rotate_steps;
                tukrozes = mezok.flip_flags;
            }
        }
    }
    let mut szemcsek = 0;
    let (kep, _) = crate::exportalas::renderel_szerkesztessel(
        forras,
        &lanc,
        crop.as_deref(),
        &[],
        tukrozes,
        forgatas,
        &mut szemcsek,
    )?;
    Ok(kep)
}
/// A kép szakasza a ini fájlban, nem UTF-8 fájlnévnél is, ahogy az
/// exportálás keresi: a kódolás szerint a latin betűs és a veszteséges
/// alak közül az első találat számít, így a szerkesztések nem maradnak el.
fn szakasz<'a>(
    dokumentum: &'a IniDocument,
    nev: &std::ffi::OsStr,
) -> Option<pr_ini::IniSection<'a>> {
    if let Some(nev) = nev.to_str() {
        return dokumentum.section(nev);
    }
    let veszteseges = nev.to_string_lossy();
    #[cfg(unix)]
    let latin_buf: String = {
        use std::os::unix::ffi::OsStrExt;
        nev.as_bytes().iter().map(|&b| char::from(b)).collect()
    };
    #[cfg(unix)]
    let latin = latin_buf.as_str();
    #[cfg(not(unix))]
    let latin = veszteseges.as_ref();
    let jeloltek: [&str; 2] = match dokumentum.encoding() {
        Encoding::Latin1 => [latin, veszteseges.as_ref()],
        Encoding::Utf8 => [veszteseges.as_ref(), latin],
    };
    let talalat = jeloltek.into_iter().find_map(|n| dokumentum.section(n));
    talalat
}
/// A kijelölt kép vágása a saját mappájába. Előbb minden lap
/// elkészül a memóriában, és csak utána írunk, így kódolási hiba nem hagy
/// félkész sorozatot. Visszaadja minden megírt lap útját soronként.
pub fn poszter_keszit(
    forras: &Path,
    nagyitas: u32,
    atfedes: bool,
    haladas: &mut dyn FnMut(usize, usize),
) -> Result<Vec<PathBuf>, String> {
    if !NAGYITASOK.contains(&nagyitas) {
        return Err("A poszter nagyítása 200% és 1000% között választható.".to_owned());
    }
    if !forras.is_file() {
        return Err(format!("A kép nem található: {}", forras.display()));
    }
    // A PicasaPy dekódolója videóra hibát ad, képkockát nem vág lapokra.
    if pr_scan::fajltipusok::media_fajta(forras) == Some(pr_scan::fajltipusok::Fajta::Video) {
        return Err("Nem dekódolható kép.".to_owned());
    }
    let kep = szerkesztett_kep(forras)?;
    if kep.width() == 0 || kep.height() == 0 {
        return Err(format!(
            "A kép nem olvasható: {}",
            forras
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        ));
    }
    if kep.width() < nagyitas / 100 || kep.height() < nagyitas / 100 {
        return Err("A kép túl kicsi ehhez a nagyításhoz.".to_owned());
    }
    let mut kesz = Vec::new();
    for (oszlop, sor, lap) in lapokra_vag(&kep, nagyitas, atfedes) {
        let cel = forras.with_file_name(lap_nev(forras, oszlop, sor));
        let kodolt = crate::exportalas::jpeg_420(&lap, 90)
            .map_err(|e| format!("A lap nem kódolható: {oszlop}-{sor}: {e}"))?;
        kesz.push((cel, kodolt));
    }
    let osszes = kesz.len();
    let mut utak = Vec::new();
    let mut ujak = Vec::new();
    let mut mentettek: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (cel, kodolt) in kesz {
        // A meglévő lap félre kerül, az új cél még írás előtt a takarítási
        // listába kerül: hiba esetén sem csonka, sem felülírt lap nem marad.
        // szimbolikus kapcsolásnál a cél fájlba írunk, ahogy a PicasaPy
        let kapcsolt =
            std::fs::symlink_metadata(&cel).is_ok_and(|adat| adat.file_type().is_symlink());
        let mentes = if kapcsolt {
            None
        } else if cel.exists() {
            let mentes = cel.with_extension("jpg.poszter-mentes");
            if let Err(hiba) = std::fs::rename(&cel, &mentes) {
                takarit(&ujak, &mentettek);
                return Err(hiba.to_string());
            }
            mentettek.push((cel.clone(), mentes.clone()));
            Some(mentes)
        } else {
            ujak.push(cel.clone());
            None
        };
        if let Err(hiba) = std::fs::write(&cel, &kodolt) {
            takarit(&ujak, &mentettek);
            return Err(hiba.to_string());
        }
        let _ = mentes;
        utak.push(cel);
        haladas(utak.len(), osszes);
    }
    for (_, mentes) in &mentettek {
        let _ = std::fs::remove_file(mentes);
    }
    Ok(utak)
}
/// A lap neve a forrás alap nevével, nem UTF-8 névnél is az eredeti
/// bájtokkal, ahogy a PicasaPy név képzése megőrzi őket.
fn lap_nev(forras: &Path, oszlop: u32, sor: u32) -> std::ffi::OsString {
    let alap = forras.file_stem().unwrap_or_default();
    #[cfg(unix)]
    {
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        let mut bajtok = format!("{oszlop}-{sor}-").into_bytes();
        bajtok.extend_from_slice(alap.as_bytes());
        bajtok.extend_from_slice(b".jpg");
        std::ffi::OsString::from_vec(bajtok)
    }
    #[cfg(not(unix))]
    {
        std::ffi::OsString::from(format!("{oszlop}-{sor}-{}.jpg", alap.to_string_lossy()))
    }
}
/// Írás hiba után az új lapok törlődnek, a félretett régiek visszaállnak.
fn takarit(ujak: &[PathBuf], mentettek: &[(PathBuf, PathBuf)]) {
    for ut in ujak {
        let _ = std::fs::remove_file(ut);
    }
    for (cel, mentes) in mentettek {
        let _ = std::fs::remove_file(cel);
        let _ = std::fs::rename(mentes, cel);
    }
}
#[cfg(test)]
#[path = "poszter_tesztek.rs"]
mod tesztek;
