//! Elérhetőnek látszik-e egy mappa, amelyet a bejárás nem talált (#316).
//!
//! A mérce a PicasaPy `index/sync_folders.py` `folder_looks_offline` és `_csatolasi_hataron_ul`
//! függvénye: a takarítás a nem talált, de korábban képet tartalmazó mappát megtartja, ha az most
//! nem elérhetőnek látszik. Az elvárt eredményeket a `pr-app/tests/valtozas_meres.py` futtatott
//! PicasaPy-mintái adják.
//!
//! A teljesen lecsatolt, beágyazott megosztás helyén maradó mappa a szülőjével azonos
//! eszközön ül, ezért mappaszinten egyszerűen üresnek számít; figyelt gyökérként az
//! [`ures_vagy_olvashatatlan`] gyökérre vonatkozó próbája tartja vissza (#1021).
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

/// Igaz, ha a figyelt gyökér üres vagy olvashatatlan, ezért a tároló jelenléte nem
/// bizonyított (#1021): a lecsatolt csatolási pont üres könyvtárként marad ott, a
/// szülőjével azonos eszközön is. Ez a gyökérre vonatkozó próba tágabb, mint a mappára vonatkozó próba,
/// ahogy a PicasaPy `_gyoker_ures_vagy_olvashatatlan` függvénye. Hiányzó gyökérre hamis.
#[must_use]
pub fn ures_vagy_olvashatatlan(mappa: &Path) -> bool {
    match std::fs::read_dir(mappa).map(|mut bejegyzesek| bejegyzesek.next()) {
        Ok(bejegyzes) => bejegyzes.is_none(),
        Err(hiba) => !megszunt_ut(&hiba),
    }
}

/// Igaz, ha a mappa szülője megvan, olvasható és nem üres, tehát a tároló jelen van:
/// a hiányzó figyelt mappát ilyenkor törölték vagy átnevezték, nem a meghajtó vált le
/// (#1021, a PicasaPy `szulo_jelen_van` próbája). Az üres szülő gyanús, eltűnt
/// csatolási pont lehet, olvashatatlan szülővel szintén hamis.
#[must_use]
pub fn szulo_elerheto(mappa: &Path) -> bool {
    mappa.parent().is_some_and(|szulo| {
        szulo != mappa
            && std::fs::read_dir(szulo)
                .is_ok_and(|mut bejegyzesek| bejegyzesek.next().is_some())
    })
}

/// Igaz, ha a mappa üresen maradt csatolási pont: olvasható, üres, és más eszközön
/// ül, mint a szülője (#1021). Ős esetén csak ez jelöli és tartja meg a részfát: a nem
/// listázható ős önmagában nem, ahogy a PicasaPy `folder_looks_offline` próbája is
/// csak magát a mappát vizsgálja.
#[must_use]
pub fn ures_csatolasi_pont(mappa: &Path) -> bool {
    std::fs::read_dir(mappa).is_ok_and(|mut bejegyzesek| bejegyzesek.next().is_none())
        && csatolasi_hataron_ul(mappa)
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

    use super::{levalasztottnak_latszik, szulo_elerheto};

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

    /// Az üres szülő gyanús, nem törlés bizonyítéka (#1021).
    #[test]
    fn az_ures_szulo_nem_elerheto_a_nem_ures_igen() -> Result<(), String> {
        let ut = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!("picarust-ures-szulo-{}", std::process::id()));
        let szulo = ut.join("media");
        std::fs::create_dir_all(&szulo).map_err(|hiba| hiba.to_string())?;
        let ures = szulo_elerheto(&szulo.join("meghajto"));
        std::fs::write(szulo.join("masik"), b"x").map_err(|hiba| hiba.to_string())?;
        let nem_ures = szulo_elerheto(&szulo.join("meghajto"));
        let hianyzo = szulo_elerheto(&ut.join("nincs").join("meghajto"));
        std::fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        assert!(!ures, "az üres szülő elérhetőnek számított");
        assert!(nem_ures, "a nem üres olvasható szülő nem számított elérhetőnek");
        assert!(!hianyzo, "a hiányzó szülő elérhetőnek számított");
        Ok(())
    }
}
