//! A Poszter készítése motorja (#929), csak háttérszálról. A sorok és oszlopok
//! számát a nagyítás adja mindkét tengelyen, átfedésnél a belső széleken a cella
//! tized részével nyúlik túl a vágás. Minden lap JPEG, 90-es minőséggel,
//! oszlop-sor-alapnév néven kerül a forrás mappájába, ahogy a PicasaPy teszi.
use image::RgbImage;
use pr_ini::mezok::photo_fields;
use pr_ini::{Encoding, IniDocument};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
/// A választható nagyítás értékei százalékban.
pub const NAGYITASOK: [u32; 9] = [200, 300, 400, 500, 600, 700, 800, 900, 1000];
/// A lejárt időkorlát üzenete, a PicasaPy szövege.
pub const IDOTULLEPES: &str = "A poszterlapok készítése időtúllépés miatt leállt.";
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
    )
    // a render csak a dekódoláson bukhat el, a PicasaPy az útvonalat mondja
    .map_err(|_| nem_dekodolhato(forras))?;
    Ok(kep)
}
/// A PicasaPy `_decode_image` hibaszövege.
fn nem_dekodolhato(forras: &Path) -> String {
    format!("Nem dekódolható kép: {}", forras.display())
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
/// Egy megírandó lap: a célút, a kódolt kép és a helyén álló régi tartalom.
struct Lap {
    cel: PathBuf,
    kodolt: Vec<u8>,
    regi: Option<Vec<u8>>,
}
/// A kijelölt kép vágása a saját mappájába. Előbb minden lap elkészül a
/// memóriában, és minden célt megvizsgálunk; írás csak ezután jön. Hiba vagy
/// megszakítás után az új lapok törlődnek, a régiek visszakapják a tartalmukat,
/// semmit nem nevezünk át. Visszaadja minden megírt lap útját soronként.
pub fn poszter_keszit(
    forras: &Path,
    nagyitas: u32,
    atfedes: bool,
    megszakitas: &AtomicBool,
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
        return Err(nem_dekodolhato(forras));
    }
    let eredeti = std::fs::read(forras)
        .map_err(|h| format!("A kép nem olvasható: {}: {h}", forras.display()))?;
    let kep = szerkesztett_kep(forras)?;
    if kep.width() == 0 || kep.height() == 0 {
        return Err(format!("A kép nem olvasható: {}", forras.display()));
    }
    if kep.width() < nagyitas / 100 || kep.height() < nagyitas / 100 {
        return Err("A kép túl kicsi ehhez a nagyításhoz.".to_owned());
    }
    let mut kodoltak = Vec::new();
    for (oszlop, sor, lap) in lapokra_vag(&kep, nagyitas, atfedes) {
        megszakitva(megszakitas)?;
        let cel = forras.with_file_name(lap_nev(forras, oszlop, sor));
        let kodolt = crate::exportalas::jpeg_420(&lap, 90)
            .map_err(|e| format!("A lap nem kódolható: {oszlop}-{sor}: {e}"))?;
        kodoltak.push((cel, kodolt));
    }
    irhato_mappa(forras)?;
    let mut lapok = Vec::new();
    for (cel, kodolt) in kodoltak {
        let regi = regi_tartalom(&cel, &eredeti)?;
        lapok.push(Lap { cel, kodolt, regi });
    }
    lemezre_ir(&lapok, megszakitas, haladas, &mut |cel, bajtok| {
        std::fs::write(cel, bajtok)
    })?;
    Ok(lapok.into_iter().map(|lap| lap.cel).collect())
}
fn megszakitva(megszakitas: &AtomicBool) -> Result<(), String> {
    if megszakitas.load(Ordering::SeqCst) {
        return Err(IDOTULLEPES.to_owned());
    }
    Ok(())
}
/// A minden írási jogától megfosztott mappába rendszergazdaként sem írunk.
/// Windowson a mappák írásvédett jelzője nem tiltja a fájlírást, ott a rendszer dönt.
fn irhato_mappa(forras: &Path) -> Result<(), String> {
    if cfg!(unix) {
        if let Some(mappa) = forras.parent() {
            if std::fs::metadata(mappa).is_ok_and(|adat| adat.permissions().readonly()) {
                return Err(format!("A mappa írásvédett: {}", mappa.display()));
            }
        }
    }
    Ok(())
}
/// A cél jelenlegi tartalma, ha már létezik. Mappa, írásvédett vagy törött
/// hivatkozású cél hiba; a forrás tartalmával egyező cél (a forrásra mutató
/// link, kemény hivatkozás vagy betűméretben eltérő név) szintén.
fn regi_tartalom(cel: &Path, eredeti: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let adat = match std::fs::metadata(cel) {
        Ok(adat) => adat,
        Err(h) if h.kind() == std::io::ErrorKind::NotFound => {
            if std::fs::symlink_metadata(cel).is_ok() {
                return Err(format!(
                    "A lap helyén törött hivatkozás áll: {}",
                    cel.display()
                ));
            }
            return Ok(None);
        }
        Err(h) => return Err(format!("A lap helye nem olvasható: {}: {h}", cel.display())),
    };
    if !adat.is_file() {
        return Err(format!("A lap nevén mappa áll: {}", cel.display()));
    }
    if adat.permissions().readonly() {
        return Err(format!("A lap írásvédett: {}", cel.display()));
    }
    let regi = std::fs::read(cel)
        .map_err(|h| format!("A meglévő lap nem olvasható: {}: {h}", cel.display()))?;
    if regi == eredeti {
        return Err(format!("A lap neve a forrásképre mutat: {}", cel.display()));
    }
    Ok(Some(regi))
}
/// A lapok kiírása helyben, átnevezés nélkül. A megszakítást minden lap előtt
/// és a legvégén is nézzük, így lejárt idő után nem marad új lap.
fn lemezre_ir(
    lapok: &[Lap],
    megszakitas: &AtomicBool,
    haladas: &mut dyn FnMut(usize, usize),
    ir: &mut dyn FnMut(&Path, &[u8]) -> std::io::Result<()>,
) -> Result<(), String> {
    for (sorszam, lap) in lapok.iter().enumerate() {
        if let Err(uzenet) = megszakitva(megszakitas) {
            return Err(visszaallit(&lapok[..sorszam], uzenet));
        }
        if let Err(hiba) = ir(&lap.cel, &lap.kodolt) {
            let uzenet = format!("A lap nem írható: {}: {hiba}", lap.cel.display());
            return Err(visszaallit(&lapok[..=sorszam], uzenet));
        }
        haladas(sorszam + 1, lapok.len());
    }
    megszakitva(megszakitas).map_err(|uzenet| visszaallit(lapok, uzenet))
}
/// Az új lapok törlése (ez helyet is szabadít fel), majd a régi tartalmak
/// visszaírása. A vissza nem állítható lapot a hibaüzenet megnevezi.
fn visszaallit(lapok: &[Lap], mut uzenet: String) -> String {
    for lap in lapok.iter().filter(|lap| lap.regi.is_none()) {
        if let Err(hiba) = std::fs::remove_file(&lap.cel) {
            if hiba.kind() != std::io::ErrorKind::NotFound {
                uzenet += &format!("; a félkész lap nem törölhető: {}", lap.cel.display());
            }
        }
    }
    for lap in lapok {
        if let Some(regi) = &lap.regi {
            if std::fs::write(&lap.cel, regi).is_err() {
                uzenet += &format!("; a régi lap nem állt vissza: {}", lap.cel.display());
            }
        }
    }
    uzenet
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
#[cfg(test)]
#[path = "poszter_picasapy_tesztek.rs"]
mod picasapy_tesztek;
#[cfg(test)]
#[path = "poszter_tesztek.rs"]
mod tesztek;
