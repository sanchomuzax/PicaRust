//! Áthelyezés új mappába (#548): a mappanév és a dátum ellenőrzése, a mappa létrehozása.
//!
//! Mérce: PicasaPy `fileops/new_folder.py`, `ujmappa_datum.js`, `FolderPropertiesDialog.qml` és
//! `fileops_controller_move_mixin.py` (`moveSelectionToNewFolder`).

use std::path::{Path, PathBuf};

use pr_ini::tulajdonsag::{mappa_tulajdonsagok_ir, MappaTulajdonsagok};

/// A Windowson tiltott karakterek Linuxon is tiltottak (PicasaPy `_TILTOTT_KARAKTEREK`).
const TILTOTT: &str = "<>:\"/\\|?*";

/// A levágott mappanév, vagy a felhasználónak szóló ok.
pub fn mappanev(nev: &str) -> Result<String, String> {
    let nev = nev.trim();
    if nev.is_empty() {
        return Err("A mappanév nem lehet üres.".to_owned());
    }
    if let Some(tiltott) = nev.chars().find(|c| TILTOTT.contains(*c)) {
        return Err(format!(
            "A mappanév nem tartalmazhatja ezt a karaktert: „{tiltott}”."
        ));
    }
    Ok(nev.to_owned())
}

/// Év, hónap, nap, ha a nap létezik.
fn nap(ev: &str, ho: &str, nap: &str) -> Option<(u32, u32, u32)> {
    let szam = |szoveg: &str| -> Option<u32> {
        let csak_szamjegy = !szoveg.is_empty() && szoveg.bytes().all(|b| b.is_ascii_digit());
        csak_szamjegy.then(|| szoveg.parse().ok()).flatten()
    };
    if ev.len() != 4 || ho.len() > 2 || nap.len() > 2 {
        return None;
    }
    let (ev, ho, nap) = (szam(ev)?, szam(ho)?, szam(nap)?);
    (ev > 0 && (1..=honap_hossza(ev, ho)?).contains(&nap)).then_some((ev, ho, nap))
}

fn honap_hossza(ev: u32, ho: u32) -> Option<u32> {
    let szokoev = ev.is_multiple_of(4) && (!ev.is_multiple_of(100) || ev.is_multiple_of(400));
    Some(match ho {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if szokoev => 29,
        2 => 28,
        _ => return None,
    })
}

fn iso((ev, ho, nap): (u32, u32, u32)) -> String {
    format!("{ev:04}-{ho:02}-{nap:02}")
}

/// A hónapok magyar neve és rövid alakja januártól, ahogy a dátummező elfogadja.
const HONAPNEVEK: [(&str, &str); 12] = [
    ("január", "jan"),
    ("február", "febr"),
    ("március", concat!("má", "rc")),
    ("április", concat!("á", "pr")),
    ("május", "máj"),
    ("június", concat!("jú", "n")),
    ("július", concat!("jú", "l")),
    ("augusztus", "aug"),
    ("szeptember", "szept"),
    ("október", "okt"),
    ("november", "nov"),
    ("december", "dec"),
];

/// A hónap sorszáma és a mező szövege a hónapnév nélkül, ha a név szerepel benne. A hosszú alak
/// előbb kell keresni, mert a rövid a hosszú eleje is lehet.
fn honapnev(mezo: &str) -> Option<(u32, String)> {
    let kicsiben = mezo.to_lowercase();
    let keres = |rovid: bool| {
        HONAPNEVEK.iter().enumerate().find_map(|(hely, nevek)| {
            let nev = if rovid { nevek.1 } else { nevek.0 };
            // a név csak önálló szóként állhat: betű nem tapadhat hozzá egyik oldalról sem
            let kezdet = kicsiben
                .match_indices(nev)
                .map(|(hely, _)| hely)
                .find(|&kezdet| {
                    let elotte = kicsiben[..kezdet].chars().next_back();
                    let utana = kicsiben[kezdet + nev.len()..].chars().next();
                    elotte.is_none_or(|c| !c.is_alphabetic())
                        && utana.is_none_or(|c| !c.is_alphabetic())
                })?;
            // a maradék a kisbetűs szövegből jön, így a vágás helye nem csúszik el
            let maradek = format!("{}{}", &kicsiben[..kezdet], &kicsiben[kezdet + nev.len()..]);
            u32::try_from(hely + 1).ok().map(|ho| (ho, maradek))
        })
    };
    keres(false).or_else(|| keres(true))
}

/// A dátummező ISO alakja: üres mezőre üres szöveg, hibásra `None`. Az ISO alak mellett a magyar
/// sorrendet (év, hónap, nap) fogadja el, a hónap nevét is (a PicasaPy `_fieldToIso`
/// hónapnév-keresése szerint): ilyenkor az év és a nap száma marad a mezőben.
pub fn datum_iso(mezo: &str) -> Option<String> {
    let mezo = mezo.trim();
    if mezo.is_empty() {
        return Some(String::new());
    }
    if let Some((ho, maradek)) = honapnev(mezo) {
        // a hónap nevén kívül betű nem maradhat a mezőben
        if maradek.chars().any(|c| c.is_alphabetic()) {
            return None;
        }
        let reszek: Vec<&str> = maradek
            .split(|c: char| !c.is_ascii_digit())
            .filter(|resz| !resz.is_empty())
            .collect();
        return match reszek[..] {
            [ev, n] => nap(ev, &ho.to_string(), n).map(iso),
            _ => None,
        };
    }
    let reszek: Vec<&str> = mezo
        .split(|c: char| !c.is_ascii_digit())
        .filter(|resz| !resz.is_empty())
        .collect();
    match reszek[..] {
        [ev, ho, n] => nap(ev, ho, n).map(iso),
        _ => None,
    }
}

/// Az ISO dátum a magyar rövid alakban, ahogy a mező mutatja.
pub fn datum_mezo(iso: &str) -> String {
    if iso.is_empty() {
        String::new()
    } else {
        format!("{}.", iso.replace('-', ". "))
    }
}

/// A kép idejének napja egy másodperccel később (az eredeti Picasa `0x005e9a47`); idő nélkül,
/// vagy érvénytelen időnél a `ma`.
pub fn kezdo_datum(felvetel: Option<&str>, ma: &str) -> String {
    felvetel
        .and_then(masodperccel_kesobbi_nap)
        .unwrap_or_else(|| ma.to_owned())
}

/// Az „Új album…” kezdő dátuma a kép menüjéből (PicasaPy `albumDatum`): a kép ideje mínusz egy
/// másodperc napja; idő nélkül vagy érvénytelen időnél üres.
pub fn album_kezdo_datum(felvetel: Option<&str>) -> String {
    felvetel
        .and_then(masodperccel_korabbi_nap)
        .unwrap_or_default()
}

fn masodperccel_korabbi_nap(felvetel: &str) -> Option<String> {
    let (datum, ido) = match felvetel.trim().split_once(['T', ' ']) {
        Some((datum, ido)) => (datum, Some(ido)),
        None => (felvetel.trim(), None),
    };
    if ido.is_some_and(|ido| !ervenyes_ido(ido)) {
        return None;
    }
    let mut reszek = datum.split('-');
    let (ev, ho, n) = nap(reszek.next()?, reszek.next()?, reszek.next()?)?;
    // a PicasaPy csak a teljes `óó:pp:mm` alakot olvassa, minden más éjfélnek számít
    let ejfel_utan = ido.is_some_and(|ido| {
        ido.as_bytes().get(2) == Some(&b':')
            && ido.as_bytes().get(5) == Some(&b':')
            && !ido.starts_with("00:00:00")
    });
    if ejfel_utan {
        return Some(iso((ev, ho, n)));
    }
    Some(iso(if n > 1 {
        (ev, ho, n - 1)
    } else if ho > 1 {
        (ev, ho - 1, honap_hossza(ev, ho - 1)?)
    } else {
        (ev - 1, 12, 31)
    }))
}

/// Hamis, ha az `óó:pp:mm` alakú idő nem létezik; ami nem ilyen alakú, azt a PicasaPy `_IDO`
/// mintája sem olvassa, az nem hiba.
fn ervenyes_ido(ido: &str) -> bool {
    let ketjegyu = |resz: Option<&str>| {
        resz.filter(|resz| resz.len() == 2 && resz.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|resz| resz.parse::<u32>().ok())
    };
    let kettospont = |hely: usize| ido.as_bytes().get(hely) == Some(&b':');
    let idopont = (
        ketjegyu(ido.get(0..2)),
        ketjegyu(ido.get(3..5)),
        ketjegyu(ido.get(6..8)),
    );
    match idopont {
        (Some(ora), Some(perc), Some(mp)) if kettospont(2) && kettospont(5) => {
            ora < 24 && perc < 60 && mp < 60
        }
        _ => true,
    }
}

fn masodperccel_kesobbi_nap(felvetel: &str) -> Option<String> {
    let (datum, ido) = match felvetel.trim().split_once(['T', ' ']) {
        Some((datum, ido)) => (datum, Some(ido)),
        None => (felvetel.trim(), None),
    };
    if ido.is_some_and(|ido| !ervenyes_ido(ido)) {
        return None;
    }
    let mut reszek = datum.split('-');
    let (ev, ho, n) = nap(reszek.next()?, reszek.next()?, reszek.next()?)?;
    if !ido.is_some_and(|ido| ido.starts_with("23:59:59")) {
        return Some(iso((ev, ho, n)));
    }
    Some(iso(if n < honap_hossza(ev, ho)? {
        (ev, ho, n + 1)
    } else if ho < 12 {
        (ev, ho + 1, 1)
    } else {
        (ev + 1, 1, 1)
    }))
}

/// Az új mappa a `szulo` alatt, a tulajdonságaival. Bukáskor a lemezen nem marad semmi.
pub fn letrehoz(szulo: &Path, nev: &str, t: &MappaTulajdonsagok) -> Result<PathBuf, String> {
    let ut = szulo.join(mappanev(nev)?);
    let foglalt = || format!("Már létezik ilyen nevű mappa: {}", ut.display());
    if ut.symlink_metadata().is_ok() {
        return Err(foglalt());
    }
    std::fs::create_dir(&ut).map_err(|hiba| match hiba.kind() {
        std::io::ErrorKind::AlreadyExists => foglalt(),
        _ => format!(
            "A mappát nem sikerült létrehozni ({}): {hiba}",
            ut.display()
        ),
    })?;
    if let Err(hiba) = mappa_tulajdonsagok_ir(&ut, t) {
        // a saját, még üres mappánkat visszavesszük
        let _ = std::fs::remove_dir(&ut);
        return Err(format!(
            "A mappa tulajdonságait nem sikerült menteni ({}): {hiba}",
            ut.display()
        ));
    }
    Ok(ut)
}

/// A felosztás előkészítése háttérszálon: testvérmappa, tulajdonságok, THM kísérők, bemenet.
pub fn felosztas_elokeszit(
    utak: Vec<PathBuf>,
    nev: &str,
    tulajdonsagok: &MappaTulajdonsagok,
) -> Result<super::FajlmuveletBemenet, String> {
    let forras = utak
        .first()
        .and_then(|ut| ut.parent())
        .ok_or_else(|| "a kép mappája ismeretlen".to_owned())?;
    if utak.iter().any(|ut| ut.parent() != Some(forras)) {
        return Err("a képek nem egy mappában vannak".to_owned());
    }
    let szulo = forras
        .parent()
        .ok_or_else(|| "a mappa szülője ismeretlen".to_owned())?;
    let cel = egyedi_testver(szulo, nev, tulajdonsagok)?;
    let mut kiserok = Vec::new();
    for ut in &utak {
        for kiterjesztes in ["THM", "thm", "Thm", "tHm"] {
            let kisero = ut.with_extension(kiterjesztes);
            if !kisero.is_file() {
                continue;
            }
            // a kísérő csak akkor költözik, ha azonos nevű fájl nem marad a forrásban
            let marad = std::fs::read_dir(forras).is_ok_and(|elemek| {
                elemek.filter_map(Result::ok).any(|elem| {
                    let masik = elem.path();
                    masik != kisero && masik.file_stem() == ut.file_stem() && !utak.contains(&masik)
                })
            });
            // egy kísérő csak egyszer kerül be, azonos nevű kép és videó mellett is (#1000)
            if !marad && !kiserok.contains(&kisero) {
                kiserok.push(kisero);
            }
            break;
        }
    }
    super::bemenet_beolvas(utak, &cel)
        .map(|bemenet| bemenet.with_felosztas_kiserok(kiserok))
        .map_err(|hiba| format!("{}: {hiba}", cel.display()))
}

/// A PicasaPy `sanitize_split_folder_name` tisztítása.
fn felosztas_nev(nev: &str) -> String {
    let mut tisztitott = String::new();
    for betu in nev.chars() {
        if (betu as u32) < 32 || "<>:\"/\\|?*".contains(betu) {
            continue;
        }
        let betu = if betu.is_whitespace() { ' ' } else { betu };
        if betu != ' ' || !tisztitott.ends_with(' ') {
            tisztitott.push(betu);
        }
    }
    let tisztitott = tisztitott.trim_matches([' ', '.']).to_owned();
    if tisztitott.is_empty() {
        return "album".to_owned();
    }
    if ["aux", "con", "nul", "prn"].contains(&tisztitott.to_lowercase().as_str()) {
        format!("{tisztitott}_")
    } else {
        tisztitott
    }
}

/// Egyedi nevű testvérmappa a tulajdonságaival; ütközésnél `_1`, `_2` és így tovább, a
/// PicasaPy `create_unique_split_folder` szerint. Bukáskor nem marad üres mappa.
fn egyedi_testver(
    szulo: &Path,
    nev: &str,
    tulajdonsagok: &MappaTulajdonsagok,
) -> Result<PathBuf, String> {
    if !szulo.is_dir() {
        return Err(format!("A szülőmappa nem létezik: {}", szulo.display()));
    }
    let tisztitott = felosztas_nev(nev);
    // a nem nulla sorszámú végződés a jelöltek alapja, mint a PicasaPy-ban
    let alap = tisztitott
        .rsplit_once('_')
        .filter(|(_, sorszam)| {
            !sorszam.is_empty()
                && sorszam.bytes().all(|b| b.is_ascii_digit())
                && sorszam.bytes().any(|b| b != b'0')
        })
        .map_or(tisztitott.as_str(), |(alap, _)| alap);
    for sorszam in 0..4096 {
        let jelolt = if sorszam == 0 {
            tisztitott.clone()
        } else {
            format!("{alap}_{sorszam}")
        };
        let cel = szulo.join(&jelolt);
        match std::fs::create_dir(&cel) {
            Ok(()) => {
                if let Err(hiba) = mappa_tulajdonsagok_ir(&cel, tulajdonsagok) {
                    let _ = std::fs::remove_dir(&cel);
                    return Err(format!(
                        "A mappa tulajdonságait nem sikerült menteni ({}): {hiba}",
                        cel.display()
                    ));
                }
                return Ok(cel);
            }
            Err(hiba) if hiba.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(hiba) => {
                return Err(format!(
                    "A mappát nem sikerült létrehozni ({}): {hiba}",
                    cel.display()
                ));
            }
        }
    }
    Err(format!(
        "Nem található szabad mappanév: {}",
        szulo.join(alap).display()
    ))
}

/// Egy mappacsoport látott képazonosítói a rács sorrendjében: szűrés közben a szűrt
/// csoport, különben a teljes tartomány. A rejtett és a kiszűrt kép kimarad (#1000).
pub(crate) fn latszo_idk(allapot: &crate::racsmodell::Allapot, mappa: usize) -> Vec<usize> {
    if allapot.racs_szurt() {
        return allapot.szurt_csoport_idk(mappa).to_vec();
    }
    match allapot.mappak.get(mappa) {
        Some(adat) => (adat.tartomany.elso..adat.tartomany.elso + adat.tartomany.db).collect(),
        None => Vec::new(),
    }
}

#[cfg(test)]
#[path = "athelyezes_uj_mappa_tesztek.rs"]
mod tesztek;

#[cfg(test)]
mod felosztas_tesztek {
    use super::*;
    use crate::feladat::Sorban;
    use crate::racsmodell::Allapot;
    use crate::tipusok::{Foto, Mappa};
    use std::sync::Arc;

    /// A felosztás tartománya a látott soroké (#1000): a rejtett és a kereséssel
    /// kiszűrt kép kimarad belőle, a helyén marad.
    #[test]
    fn a_latszo_tartomany_a_rejtett_es_kiszurt_kepet_kihagyja() {
        let mut allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
        let fotok = ["a.jpg", "b.jpg", "c.jpg"]
            .iter()
            .map(|nev| Foto {
                ut: PathBuf::from("mappa").join(nev),
                meret: 1,
                mtime_ns: 1,
            })
            .collect();
        allapot.hozzaad(
            Mappa {
                ut: "mappa".into(),
                nev: "mappa".to_owned(),
                fotok,
            },
            3,
        );
        assert_eq!(latszo_idk(&allapot, 0), [0, 1, 2]);
        allapot.rejtettek_beallit([PathBuf::from("mappa/b.jpg")].into());
        assert_eq!(latszo_idk(&allapot, 0), [0, 2], "a rejtett kép marad");
        allapot.rejtettek_beallit(Default::default());
        let talalatok = [PathBuf::from("mappa/a.jpg"), PathBuf::from("mappa/c.jpg")].into();
        allapot.szurd(Some(talalatok));
        assert_eq!(latszo_idk(&allapot, 0), [0, 2], "a kiszűrt kép marad");
    }

    fn ideiglenes(nev: &str) -> Result<PathBuf, String> {
        let ut = std::env::temp_dir().join(format!("pr-1000-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ut);
        std::fs::create_dir_all(ut.join("forras")).map_err(|hiba| hiba.to_string())?;
        Ok(ut)
    }

    fn tulajdonsagok() -> MappaTulajdonsagok {
        MappaTulajdonsagok {
            datum: "2024-05-10".to_owned(),
            zene_be: false,
            zene: String::new(),
            hely: String::new(),
            leiras: String::new(),
        }
    }

    /// Azonos nevű kép és videó mellett a THM kísérő csak egyszer kerül a mozgók
    /// közé (#1000), a lemezen a testvérmappa jön létre hiba nélkül.
    #[test]
    fn a_thm_kisero_csak_egyszer_kerul_a_mozgok_koze() -> Result<(), String> {
        let gyoker = ideiglenes("thm-egyszer")?;
        let forras = gyoker.join("forras");
        for nev in ["IMG.JPG", "IMG.MOV", "IMG.THM"] {
            std::fs::write(forras.join(nev), b"x").map_err(|hiba| hiba.to_string())?;
        }
        let utak = vec![forras.join("IMG.JPG"), forras.join("IMG.MOV")];
        let bemenet = felosztas_elokeszit(utak, "Felosztott", &tulajdonsagok())?;
        let thm = bemenet
            .felosztas_kiserok
            .as_deref()
            .unwrap_or_default()
            .iter()
            .filter(|ut| ut.file_name().is_some_and(|nev| nev == "IMG.THM"))
            .count();
        assert_eq!(
            thm, 1,
            "a THM többször szerepel: {:?}",
            bemenet.kijelolt_utak
        );
        assert!(gyoker.join("Felosztott").join(".picasa.ini").is_file());
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }

    /// Hibás képnél a felosztás megáll, a THM a helyén marad (#1000).
    #[test]
    fn hibas_kepnel_a_felosztas_megall_es_a_thm_marad() -> Result<(), String> {
        use crate::fajlmuveletek::{
            FajlmuveletFolyamat, InditasMod, MuveletFajta, ParbeszedAllapot,
        };
        let gyoker = ideiglenes("thm-hiba")?;
        let forras = gyoker.join("forras");
        for nev in ["a.jpg", "b.jpg", "b.THM"] {
            std::fs::write(forras.join(nev), b"x").map_err(|hiba| hiba.to_string())?;
        }
        let bemenet = felosztas_elokeszit(
            vec![forras.join("a.jpg"), forras.join("b.jpg")],
            "Felosztott",
            &tulajdonsagok(),
        )?;
        std::fs::remove_file(forras.join("a.jpg")).map_err(|hiba| hiba.to_string())?;
        let folyamat =
            FajlmuveletFolyamat::indit(InditasMod::Kozvetlen(MuveletFajta::Athelyezes), bemenet);
        let ParbeszedAllapot::VegrehajtasraKesz(terv) = folyamat.allapot() else {
            return Err("nincs végrehajtási terv".to_owned());
        };
        assert!(terv.megall_hibanal, "a felosztás nem áll meg hibánál");
        let mut haladas = Vec::new();
        let eredmeny = super::super::vegrehajt(
            terv,
            &super::super::Muveletek::valodi(),
            &mut |kesz, osszes| haladas.push((kesz, osszes)),
        );
        assert_eq!(eredmeny.hibas.len(), 1, "{eredmeny:?}");
        assert_eq!(eredmeny.meg_sem_probalva, [forras.join("b.jpg")]);
        assert!(forras.join("b.jpg").is_file() && forras.join("b.THM").is_file());
        assert_eq!(haladas, [(1, 2)], "a THM a haladásba számított");
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }

    /// Ha azonos nevű fájl marad a forrásban, a THM kísérő is marad (#1000).
    #[test]
    fn a_thm_marad_ha_azonos_nevu_fajl_marad() -> Result<(), String> {
        let gyoker = ideiglenes("thm-marad")?;
        let forras = gyoker.join("forras");
        for nev in ["IMG.JPG", "IMG.PNG", "IMG.THM"] {
            std::fs::write(forras.join(nev), b"x").map_err(|hiba| hiba.to_string())?;
        }
        let bemenet =
            felosztas_elokeszit(vec![forras.join("IMG.JPG")], "Felosztott", &tulajdonsagok())?;
        assert!(
            !bemenet
                .felosztas_kiserok
                .as_deref()
                .unwrap_or_default()
                .contains(&forras.join("IMG.THM")),
            "a THM költözne a maradó IMG.PNG mellől: {:?}",
            bemenet.kijelolt_utak
        );
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }
}
