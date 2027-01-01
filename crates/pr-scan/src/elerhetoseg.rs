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

use std::io;
use std::path::Path;

use crate::bejaras_szabalyok::megszunt_ut;

/// Egy mappa olvasata: a `read_dir` hibája kívül, az első bejegyzés hibája belül. A próbák hibát
/// adó olvasót adnak be, mert az iterátor hibáját valódi lemezen nem lehet előidézni.
pub type ElsoBejegyzes = io::Result<Option<io::Result<()>>>;

/// A valódi olvasó: megnyitja a mappát, és csak az első bejegyzést kéri.
pub fn elso_bejegyzes(mappa: &Path) -> ElsoBejegyzes {
    std::fs::read_dir(mappa)
        .map(|mut bejegyzesek| bejegyzesek.next().map(|bejegyzes| bejegyzes.map(drop)))
}

/// Mit mond az olvasat a mappáról.
#[derive(PartialEq, Eq)]
enum Tartalom {
    Ures,
    VanBenne,
    Megszunt,
    Olvashatatlan,
}

fn tartalom(olvasat: ElsoBejegyzes) -> Tartalom {
    match olvasat {
        Ok(None) => Tartalom::Ures,
        Ok(Some(Ok(()))) => Tartalom::VanBenne,
        // a megnyitás után, az iterálás közben jelentkező hiba is olvashatatlanság
        Ok(Some(Err(hiba))) | Err(hiba) if megszunt_ut(&hiba) => Tartalom::Megszunt,
        Ok(Some(Err(_))) | Err(_) => Tartalom::Olvashatatlan,
    }
}

/// Igaz, ha a mappa most nem elérhetőnek látszik, ezért a képeit nem szabad eltűntnek venni.
///
/// - Nem listázható (elvett jog, levált megosztás, linkhurok): igaz.
/// - Nincs meg, vagy nem mappa: hamis.
/// - Van benne bármi: hamis.
/// - Üres: akkor igaz, ha a linkeket követve más eszközön (Windowson más meghajtón vagy
///   megosztáson) ül, mint a szülője, vagy ez nem deríthető ki.
#[must_use]
pub fn levalasztottnak_latszik(mappa: &Path) -> bool {
    match tartalom(elso_bejegyzes(mappa)) {
        Tartalom::Ures => csatolasi_hataron_ul(mappa),
        Tartalom::VanBenne | Tartalom::Megszunt => false,
        Tartalom::Olvashatatlan => true,
    }
}

/// Igaz, ha a figyelt gyökér üres vagy olvashatatlan, ezért a tároló jelenléte nem
/// bizonyított (#1021): a lecsatolt csatolási pont üres könyvtárként marad ott, a
/// szülőjével azonos eszközön is. Ez a gyökérre vonatkozó próba tágabb, mint a mappára vonatkozó próba,
/// ahogy a PicasaPy `_gyoker_ures_vagy_olvashatatlan` függvénye. Hiányzó gyökérre hamis.
#[must_use]
pub fn ures_vagy_olvashatatlan(mappa: &Path) -> bool {
    ures_vagy_olvashatatlan_olvasoval(mappa, &elso_bejegyzes)
}

/// Az [`ures_vagy_olvashatatlan`] cserélhető olvasóval.
#[must_use]
pub fn ures_vagy_olvashatatlan_olvasoval(
    mappa: &Path,
    olvaso: &dyn Fn(&Path) -> ElsoBejegyzes,
) -> bool {
    matches!(
        tartalom(olvaso(mappa)),
        Tartalom::Ures | Tartalom::Olvashatatlan
    )
}

/// Igaz, ha a mappa szülője megvan, olvasható és nem üres, tehát a tároló jelen van:
/// a hiányzó figyelt mappát ilyenkor törölték vagy átnevezték, nem a meghajtó vált le
/// (#1021, a PicasaPy `szulo_jelen_van` próbája). Az üres szülő gyanús, eltűnt
/// csatolási pont lehet, olvashatatlan szülővel szintén hamis.
#[must_use]
pub fn szulo_elerheto(mappa: &Path) -> bool {
    szulo_elerheto_olvasoval(mappa, &elso_bejegyzes)
}

fn szulo_elerheto_olvasoval(mappa: &Path, olvaso: &dyn Fn(&Path) -> ElsoBejegyzes) -> bool {
    mappa
        .parent()
        .is_some_and(|szulo| szulo != mappa && tartalom(olvaso(szulo)) == Tartalom::VanBenne)
}

/// Igaz, ha a mappa üresen maradt csatolási pont: olvasható, üres, és más eszközön
/// ül, mint a szülője (#1021). Ős esetén csak ez jelöli a részfát: a nem listázható ős
/// önmagában nem. A mappa olvasója cserélhető.
#[must_use]
pub fn ures_csatolasi_pont_olvasoval(
    mappa: &Path,
    olvaso: &dyn Fn(&Path) -> ElsoBejegyzes,
) -> bool {
    tartalom(olvaso(mappa)) == Tartalom::Ures && csatolasi_hataron_ul(mappa)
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
    use std::io::ErrorKind;
    use std::path::Path;

    use super::{
        levalasztottnak_latszik, szulo_elerheto, szulo_elerheto_olvasoval,
        ures_csatolasi_pont_olvasoval, ures_vagy_olvashatatlan_olvasoval, ElsoBejegyzes,
    };

    fn iterator_hiba(fajta: ErrorKind) -> impl Fn(&Path) -> ElsoBejegyzes {
        move |_| Ok(Some(Err(fajta.into())))
    }

    /// Az iterátor első elemének hibája olvashatatlanság mindhárom segédfüggvényben (PicasaPy
    /// `_gyoker_ures_vagy_olvashatatlan`, `szulo_jelen_van`), a megszűnt útvonal viszont nem az.
    /// Nem létező útvonalon a csatolási határ minden rendszeren igaz, ezért a csatolási pont
    /// próbája is megkülönbözteti a hibát az üres mappától.
    #[test]
    fn az_iterator_elso_hibaja_olvashatatlan() {
        let ut = Path::new("nincs-ilyen-mappa").join("alatta");
        let felbeszakad = iterator_hiba(ErrorKind::PermissionDenied);
        let eltunt = iterator_hiba(ErrorKind::NotFound);
        let ures = |_: &Path| -> ElsoBejegyzes { Ok(None) };
        let van_benne = |_: &Path| -> ElsoBejegyzes { Ok(Some(Ok(()))) };

        assert!(ures_vagy_olvashatatlan_olvasoval(&ut, &felbeszakad));
        assert!(!szulo_elerheto_olvasoval(&ut, &felbeszakad));
        assert!(!ures_csatolasi_pont_olvasoval(&ut, &felbeszakad));

        assert!(!ures_vagy_olvashatatlan_olvasoval(&ut, &eltunt));
        assert!(ures_vagy_olvashatatlan_olvasoval(&ut, &ures));
        assert!(!ures_vagy_olvashatatlan_olvasoval(&ut, &van_benne));
        assert!(szulo_elerheto_olvasoval(&ut, &van_benne));
        assert!(ures_csatolasi_pont_olvasoval(&ut, &ures));
    }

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
        assert!(
            nem_ures,
            "a nem üres olvasható szülő nem számított elérhetőnek"
        );
        assert!(!hianyzo, "a hiányzó szülő elérhetőnek számított");
        Ok(())
    }
}
