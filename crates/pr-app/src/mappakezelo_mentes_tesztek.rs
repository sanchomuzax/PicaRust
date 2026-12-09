//! A Mappakezelő mentése hibánál (#360): minden tartalom elkészül, mielőtt bármelyik beállításfájl
//! cserélődne, a csere hibája pedig megjelenik. Teljes visszagörgetés nincs.

use std::fs;
use std::path::{Path, PathBuf};

use pr_scan::mappakezelo::MappakezeloMentesiTerv;
use pr_scan::scanlist::ScanList;

use super::{mentes_vegrehajtasa, FIGYELT_FAJL, SCANLIST_FAJL, SIRKOVEK_FAJL};

struct Adatmappa(PathBuf);

impl Adatmappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let ut = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-360-mentes-{nev}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&ut);
        fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        fs::write(ut.join(FIGYELT_FAJL), b"/regi/figyelt\n").map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }

    fn tartalom(&self, nev: &str) -> Result<String, String> {
        fs::read_to_string(self.0.join(nev)).map_err(|hiba| format!("{nev}: {hiba}"))
    }

    /// A beállításfájlokon kívül semmi nem maradhat az adatmappában (ideiglenes fájl sem).
    fn nevek(&self) -> Result<Vec<String>, String> {
        let mut nevek: Vec<String> = fs::read_dir(&self.0)
            .map_err(|hiba| hiba.to_string())?
            .filter_map(Result::ok)
            .map(|bejegyzes| bejegyzes.file_name().to_string_lossy().into_owned())
            .collect();
        nevek.sort();
        Ok(nevek)
    }

    fn ment(&self) -> Result<(), String> {
        let terv = MappakezeloMentesiTerv {
            watched: vec!["/uj/figyelt".to_owned()],
            ..MappakezeloMentesiTerv::default()
        };
        let scanlista = ScanList {
            excluded: vec!["/uj/kizart".to_owned()],
            ..ScanList::default()
        };
        mentes_vegrehajtasa(&self.0, terv, &[], scanlista, Vec::new(), Vec::new()).map(|_| ())
    }
}

impl Drop for Adatmappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn sikeres_mentes_utan_csak_a_beallitasfajlok_maradnak() -> Result<(), String> {
    let adat = Adatmappa::uj("siker")?;
    adat.ment()?;
    assert_eq!(adat.tartalom(FIGYELT_FAJL)?, "/uj/figyelt\n");
    assert_eq!(adat.tartalom(SCANLIST_FAJL)?, "-/uj/kizart\n");
    for nev in adat.nevek()? {
        assert!(!nev.contains(".tmp."), "ideiglenes fájl maradt: {nev}");
    }
    Ok(())
}

#[test]
fn ha_egy_tartalom_nem_irhato_egyetlen_beallitasfajl_sem_valtozik() -> Result<(), String> {
    let adat = Adatmappa::uj("elokeszites")?;
    // a scanlist ideiglenes fájljának helyén könyvtár áll: az írása bukik, a figyelt lista és
    // a sírkövek írása korábban sorra kerülne
    let akadaly = adat
        .0
        .join(format!("{SCANLIST_FAJL}.tmp.{}", std::process::id()));
    fs::create_dir(&akadaly).map_err(|hiba| hiba.to_string())?;

    let hiba = adat
        .ment()
        .err()
        .ok_or("a mentés sikeres volt, pedig egy tartalom nem írható")?;

    assert!(
        hiba.contains(SCANLIST_FAJL),
        "a hiba nem nevezi a fájlt: {hiba}"
    );
    assert_eq!(
        adat.tartalom(FIGYELT_FAJL)?,
        "/regi/figyelt\n",
        "a figyelt lista a bukott mentés ellenére cserélődött"
    );
    assert!(
        !adat.0.join(SIRKOVEK_FAJL).exists(),
        "a sírkövek fájlja a bukott mentés ellenére létrejött"
    );
    assert!(
        !adat.0.join(SCANLIST_FAJL).exists(),
        "a scanlist a bukott mentés ellenére létrejött"
    );
    // csak az akadály maradhat, a többi ideiglenes fájlt a mentés eltakarítja
    let ideiglenesek: Vec<String> = adat
        .nevek()?
        .into_iter()
        .filter(|nev| nev.contains(".tmp."))
        .collect();
    assert_eq!(
        ideiglenesek,
        [format!("{SCANLIST_FAJL}.tmp.{}", std::process::id())],
        "ideiglenes fájl maradt a bukott mentés után"
    );
    Ok(())
}

#[test]
fn a_bukott_csere_hibaja_megjelenik_es_nem_marad_ideiglenes_fajl() -> Result<(), String> {
    let adat = Adatmappa::uj("csere")?;
    // a scanlist helyén nem üres könyvtár áll: az ideiglenes fájl nem cserélhető rá
    let cel = adat.0.join(SCANLIST_FAJL);
    fs::create_dir(&cel).map_err(|hiba| hiba.to_string())?;
    fs::write(cel.join("nem-ures"), b"x").map_err(|hiba| hiba.to_string())?;

    let hiba = adat
        .ment()
        .err()
        .ok_or("a mentés sikeres volt, pedig a scanlist cseréje nem lehetséges")?;

    assert!(
        hiba.contains(SCANLIST_FAJL),
        "a hiba nem nevezi a fájlt: {hiba}"
    );
    for nev in adat.nevek()? {
        assert!(!nev.contains(".tmp."), "ideiglenes fájl maradt: {nev}");
    }
    Ok(())
}
