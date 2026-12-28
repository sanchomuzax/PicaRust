//! A diavetítés képe a háttérszálon (#724): a mentett lánc, a vágás és a felirat a képbe
//! rajzolva, a `rotate=` sor szerint állítva; a vetítés kézi forgatása ehhez adódik (#683).

use super::{dekodolt_forras, forras_doboz, kepterulet, Eredmeny};
use crate::belyeg_szerkesztes::{self, Szerkesztesek};
use crate::naplo;
use crate::szerkeszto::Elonezet;
use pr_render::lanc::szoveg::{aktiv_ertelmezese, SzovegBlokk, SzovegErtek};
use pr_render::szoveg_egy_reteg::felirat_egy_reteggel_betukkel;
use pr_thumbs::belyegkep::Pixelek;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

/// A dia képének kérése; a `generacio` a vetítés sorszáma, a válasz változatlanul visszaadja.
pub fn diavetites_kep(ut: PathBuf, generacio: u64, ki: Sender<Eredmeny>) {
    std::thread::spawn(move || {
        let kep = dia_kep(&ut)
            .map_err(|e| naplo(&format!("diavetítés: képnyitási hiba: {e}")))
            .ok();
        let _ = ki.send(Eredmeny::DiavetitesKep { ut, generacio, kep });
    });
}

#[derive(Default)]
struct Mentett {
    lanc: String,
    crop: Option<String>,
    blokkok: Vec<SzovegBlokk>,
}

/// A kép mentett szerkesztései; olvashatatlan ini esetén naplósor, és a kép szerkesztés nélküli.
fn mentett(ut: &Path) -> Mentett {
    let (Some(mappa), Some(nev)) = (ut.parent(), ut.file_name()) else {
        return Mentett::default();
    };
    let Some(ini) = [".picasa.ini", "Picasa.ini"]
        .iter()
        .map(|ini| mappa.join(ini))
        .find(|ini| ini.is_file())
    else {
        return Mentett::default();
    };
    let dokumentum = match pr_ini::iras::betolt_vagy_ures(&ini) {
        Ok(dokumentum) => dokumentum,
        Err(e) => {
            naplo(&format!("diavetítés: olvashatatlan ini: {e}"));
            return Mentett::default();
        }
    };
    let Some(szakasz) = dokumentum.section(&nev.to_string_lossy()) else {
        return Mentett::default();
    };
    let blokkok = match szakasz.get("text").map(SzovegErtek::ertelmez) {
        Some(SzovegErtek::Blokkok(b)) if aktiv_ertelmezese(szakasz.get("textactive")) => b,
        _ => Vec::new(),
    };
    Mentett {
        lanc: szakasz.get("filters").unwrap_or_default().to_owned(),
        crop: szakasz.get("crop").map(str::to_owned),
        blokkok,
    }
}

/// A teljes felbontású, a tájolás szerint beforgatott forrás; a lánc és a vágás még nincs rajta.
/// A nagyított nézet egy képnél egyszer dekódolja (#965).
pub(crate) fn teljes_forras(ut: &Path) -> Result<Elonezet, String> {
    dekodolt_forras(ut, (u32::MAX, u32::MAX))
}

/// A kép a mentett lánccal, vágással és felirattal, a `forgatas` szerint állítva; a méret a
/// forgatás előtti, vágott képé. A gyorsnéző nagyított nézetéhez (#932).
pub(crate) fn teljes_mentett_kep(
    forras: &Elonezet,
    ut: &Path,
    forgatas: u8,
) -> (Pixelek, (u32, u32)) {
    let Mentett {
        lanc,
        crop,
        blokkok,
    } = mentett(ut);
    teljes_kep_tartalommal(forras, forgatas, &lanc, crop.as_deref(), &blokkok)
}

/// Mint a [`teljes_mentett_kep`], de a megadott tartalommal: a nézőben a még ki nem írt
/// módosítás is látszik (#965).
pub(crate) fn teljes_kep_tartalommal(
    forras: &Elonezet,
    forgatas: u8,
    lanc: &str,
    crop: Option<&str>,
    blokkok: &[SzovegBlokk],
) -> (Pixelek, (u32, u32)) {
    let (kep, _) = crate::szerkeszto_tar::megnyitott_kep(forras, lanc, crop);
    let meret = kep.dimensions();
    let kep = crate::nezo_felirat::felirattal_teljes_meretben(kep, blokkok).into();
    (
        belyeg_szerkesztes::forgat_es_tukroz(kep, forgatas.into(), 0),
        meret,
    )
}

/// A felirat a lánc után, a `rotate=` előtt kerül a képbe.
fn dia_kep(ut: &Path) -> Result<Pixelek, String> {
    let Mentett {
        lanc,
        crop,
        blokkok,
    } = mentett(ut);
    let crop = crop.as_deref();
    let forgatas = Szerkesztesek::uj().olvas(ut).forgatas();
    let doboz = kepterulet::vagott_doboz(forras_doboz((2560, 2560), forgatas), &lanc, crop);
    let forras = dekodolt_forras(ut, doboz)?;
    let (kep, _) = crate::szerkeszto_tar::megnyitott_kep(&forras, &lanc, crop);
    let feloldo = crate::szoveg_betuk::mentett_betu_betoltve;
    let kep = felirat_egy_reteggel_betukkel(&kep, &blokkok, 1.0, &feloldo).into();
    Ok(belyeg_szerkesztes::forgat_es_tukroz(
        kep,
        forgatas.into(),
        0,
    ))
}
