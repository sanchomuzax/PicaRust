//! Elérhetőnek látszik-e egy mappa, amelyet a bejárás nem talált (#316).
//!
//! A mérce a PicasaPy `index/sync_folders.py` `folder_looks_offline` és `_csatolasi_hataron_ul`
//! függvénye: a takarítás a nem talált, de korábban képet tartalmazó mappát megtartja, ha az most
//! nem elérhetőnek látszik. Az elvárt eredményeket a `pr-app/tests/valtozas_meres.py` futtatott
//! PicasaPy-mintái adják.
//!
//! Ismert korlát, mint a PicasaPy-ban: a teljesen lecsatolt, beágyazott megosztás helyén maradó
//! mappa a szülőjével azonos eszközön ül, ezért egyszerűen üresnek számít.
//!
//! Az eszközt unixon a `st_dev` azonosítja. Máshol a stabil `std` ezt nem adja, ott a feloldott
//! útvonal kötetgyökere a kulcs; hogy ez miben tér el a `st_dev`-től, a `kotetkulcs` modul írja le.

use std::path::Path;

use crate::bejaras_szabalyok::megszunt_ut;

/// Igaz, ha a mappa most nem elérhetőnek látszik, ezért a képeit nem szabad eltűntnek venni.
///
/// - Nem listázható (elvett jog, levált megosztás, linkhurok): igaz.
/// - Nincs meg, vagy nem mappa: hamis.
/// - Van benne bármi: hamis.
/// - Üres: akkor igaz, ha a linkeket követve más eszközön (Windowson más meghajtón vagy
///   megosztáson) ül, mint a szülője, vagy ez nem deríthető ki.
#[must_use]
pub fn levalasztottnak_latszik(mappa: &Path) -> bool {
    match std::fs::read_dir(mappa).map(|mut bejegyzesek| bejegyzesek.next()) {
        Ok(None) => csatolasi_hataron_ul(mappa),
        Ok(Some(Ok(_))) => false,
        Ok(Some(Err(hiba))) | Err(hiba) => !megszunt_ut(&hiba),
    }
}

fn csatolasi_hataron_ul(mappa: &Path) -> bool {
    match (eszkoz(mappa), eszkoz(szulo(mappa))) {
        (Ok(sajat), Ok(szuloe)) => sajat != szuloe,
        _ => true,
    }
}

/// A mappa szülője a Python `Path.parent` szerint: az egytagú relatív útvonalé `.`, a
/// fájlrendszer gyökeréé önmaga.
fn szulo(mappa: &Path) -> &Path {
    match mappa.parent() {
        Some(szulo) if szulo.as_os_str().is_empty() => Path::new("."),
        Some(szulo) => szulo,
        None => mappa,
    }
}

#[cfg(unix)]
fn eszkoz(ut: &Path) -> std::io::Result<u64> {
    use std::os::unix::fs::MetadataExt;

    std::fs::metadata(ut).map(|adat| adat.dev())
}

#[cfg(not(unix))]
fn eszkoz(ut: &Path) -> std::io::Result<String> {
    crate::kotetkulcs::kotetkulcs(ut)
}

#[cfg(test)]
mod tesztek {
    use std::path::Path;

    use super::levalasztottnak_latszik;

    /// Minden rendszeren fut: Windowson ez a kötetkulcsos ág valódi útvonalakkal.
    #[test]
    fn az_azonos_koteten_ulo_ures_mappa_nem_levalasztott() -> Result<(), String> {
        let ut = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!("picarust-azonos-kotet-{}", std::process::id()));
        std::fs::create_dir_all(ut.join("ures")).map_err(|hiba| hiba.to_string())?;
        let levalasztott = levalasztottnak_latszik(&ut.join("ures"));
        std::fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        assert!(!levalasztott);
        Ok(())
    }
}
