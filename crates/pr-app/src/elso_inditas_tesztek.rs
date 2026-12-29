//! Az első indítás felület nélküli részének tesztjei (#410): mikor jön a kérdés, mit ír le a
//! választás, mikor számít korábbi telepítés, és hogyan lép tovább a „Folytatás”.

use std::path::{Path, PathBuf};

use super::{
    alkalmaz, indulasi_terv, terv, Folytatas, Kerdes, Kornyezet, Parbeszed, Terv, FIGYELT_FAJL,
};
use pr_scan::elso_inditas::ElsoInditasValasztas;

/// Eldobható mappafa a munkafa `.tmp/` mappájában.
pub(crate) struct Probahely(PathBuf);

impl Probahely {
    pub(crate) fn uj(nev: &str) -> Result<Self, String> {
        let ut = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!("pr-410-{nev}-{}", std::process::id()));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|h| h.to_string())?;
        }
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }

    pub(crate) fn ut(&self) -> &Path {
        &self.0
    }

    /// Új mappa a próbahelyen; a `/` tagolású nevet szegmensenként fűzi,
    /// hogy Windowson is a platform elválasztója kerüljön az útba.
    pub(crate) fn mappa(&self, nev: &str) -> Result<PathBuf, String> {
        let ut = nev
            .split('/')
            .fold(self.0.clone(), |ut, resz| ut.join(resz));
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(ut)
    }
}

impl Drop for Probahely {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn szoveg(ut: &Path) -> String {
    ut.to_string_lossy().into_owned()
}

/// Home a három szűk mappával; XDG, csatolás és korábbi telepítés nélkül.
fn home_harom_mappaval(hely: &Probahely) -> Result<(PathBuf, Vec<String>), String> {
    let home = hely.mappa("home")?;
    let mut harom = Vec::new();
    for nev in ["Documents", "Pictures", "Desktop"] {
        harom.push(szoveg(&hely.mappa(&format!("home/{nev}"))?));
    }
    Ok((home, harom))
}

#[test]
fn figyelt_mappa_es_kihagyas_nelkul_jon_a_kerdes_a_ket_hatokorrel() -> Result<(), String> {
    let hely = Probahely::uj("kerdes")?;
    let (home, harom) = home_harom_mappaval(&hely)?;
    let gyorstar = hely.mappa("gyorstar")?;

    let kapott = terv(&gyorstar, &Kornyezet::proba(&home));

    assert_eq!(
        kapott,
        Terv::Kerdezz(Kerdes {
            migracio: false,
            szuk: harom,
            szeles: vec![szoveg(&home)],
        })
    );
    Ok(())
}

#[test]
fn figyelt_mappaval_nincs_kerdes_es_azokat_jarja_be() -> Result<(), String> {
    let hely = Probahely::uj("figyelt")?;
    let (home, harom) = home_harom_mappaval(&hely)?;
    let gyorstar = hely.mappa("gyorstar")?;
    std::fs::write(
        gyorstar.join(FIGYELT_FAJL),
        format!("{}\n{}\n", harom[1], harom[2]),
    )
    .map_err(|h| h.to_string())?;

    let kapott = terv(&gyorstar, &Kornyezet::proba(&home));

    assert_eq!(
        kapott,
        Terv::Indulj(vec![PathBuf::from(&harom[1]), PathBuf::from(&harom[2])])
    );
    Ok(())
}

#[test]
fn kihagyas_beallitassal_nincs_kerdes_es_ures_a_kepatar() -> Result<(), String> {
    let hely = Probahely::uj("kihagyas")?;
    let (home, _) = home_harom_mappaval(&hely)?;
    let gyorstar = hely.mappa("gyorstar")?;
    std::fs::write(
        gyorstar.join(crate::beallitas_tar::BEALLITAS_FAJL),
        "startup/skipinitialscan=true\n",
    )
    .map_err(|h| h.to_string())?;

    assert_eq!(
        terv(&gyorstar, &Kornyezet::proba(&home)),
        Terv::Indulj(Vec::new())
    );
    Ok(())
}

#[test]
fn letezo_parancssori_mappa_figyelt_mappa_nelkul_is_gyoker() -> Result<(), String> {
    let hely = Probahely::uj("parancssori-van")?;
    let (home, _) = home_harom_mappaval(&hely)?;
    let gyorstar = hely.mappa("gyorstar")?;
    let gyoker = hely.mappa("keptar")?;

    let kapott = indulasi_terv(&gyorstar, Some(&gyoker), || Kornyezet::proba(&home));

    assert_eq!(kapott, Terv::Parancssor(gyoker));
    Ok(())
}

#[test]
fn letezo_parancssori_mappa_felulirja_a_mentett_mappakat() -> Result<(), String> {
    let hely = Probahely::uj("parancssori-felulir")?;
    let (home, harom) = home_harom_mappaval(&hely)?;
    let gyorstar = hely.mappa("gyorstar")?;
    let gyoker = hely.mappa("keptar")?;
    std::fs::write(gyorstar.join(FIGYELT_FAJL), format!("{}\n", harom[0]))
        .map_err(|h| h.to_string())?;

    let kapott = indulasi_terv(&gyorstar, Some(&gyoker), || Kornyezet::proba(&home));

    assert_eq!(kapott, Terv::Parancssor(gyoker));
    Ok(())
}

#[test]
fn nem_letezo_parancssori_mappa_olyan_mint_a_kapcsolo_nelkuli() -> Result<(), String> {
    let hely = Probahely::uj("parancssori-nincs")?;
    let (home, _) = home_harom_mappaval(&hely)?;
    let gyorstar = hely.mappa("gyorstar")?;
    let nincs = hely.ut().join("nincs-ilyen");

    let kapott = indulasi_terv(&gyorstar, Some(&nincs), || Kornyezet::proba(&home));

    assert!(matches!(kapott, Terv::Kerdezz(_)), "{kapott:?}");
    assert_eq!(kapott, terv(&gyorstar, &Kornyezet::proba(&home)));
    assert_eq!(
        kapott,
        indulasi_terv(&gyorstar, None, || Kornyezet::proba(&home))
    );
    Ok(())
}

#[test]
fn fajl_a_parancssori_gyoker_helyen_nem_gyoker_ezert_kerdes() -> Result<(), String> {
    let hely = Probahely::uj("parancssori-fajl")?;
    let (home, _) = home_harom_mappaval(&hely)?;
    let gyorstar = hely.mappa("gyorstar")?;
    let fajl = hely.ut().join("kep.png");
    std::fs::write(&fajl, b"nem mappa").map_err(|h| h.to_string())?;

    let kapott = indulasi_terv(&gyorstar, Some(&fajl), || Kornyezet::proba(&home));

    assert!(matches!(kapott, Terv::Kerdezz(_)), "{kapott:?}");
    Ok(())
}

#[test]
fn nem_letezo_parancssori_mappa_mellett_a_mentett_mappak_jonnek() -> Result<(), String> {
    let hely = Probahely::uj("parancssori-nincs-figyelt")?;
    let (home, harom) = home_harom_mappaval(&hely)?;
    let gyorstar = hely.mappa("gyorstar")?;
    std::fs::write(
        gyorstar.join(FIGYELT_FAJL),
        format!("{}\n{}\n", harom[1], harom[2]),
    )
    .map_err(|h| h.to_string())?;
    let nincs = hely.ut().join("nincs-ilyen");

    let kapott = indulasi_terv(&gyorstar, Some(&nincs), || Kornyezet::proba(&home));

    assert_eq!(
        kapott,
        Terv::Indulj(vec![PathBuf::from(&harom[1]), PathBuf::from(&harom[2])])
    );
    Ok(())
}

#[test]
fn nem_letezo_mappa_es_kihagyas_beallitas_mellett_nincs_kerdes() -> Result<(), String> {
    let hely = Probahely::uj("parancssori-kihagyas")?;
    let (home, _) = home_harom_mappaval(&hely)?;
    let gyorstar = hely.mappa("gyorstar")?;
    std::fs::write(
        gyorstar.join(crate::beallitas_tar::BEALLITAS_FAJL),
        "startup/skipinitialscan=true\n",
    )
    .map_err(|h| h.to_string())?;
    let nincs = hely.ut().join("nincs-ilyen");

    let kapott = indulasi_terv(&gyorstar, Some(&nincs), || Kornyezet::proba(&home));

    assert_eq!(kapott, Terv::Indulj(Vec::new()));
    Ok(())
}

#[test]
fn a_nem_letezo_szuk_mappa_kimarad_a_hatokorbol() -> Result<(), String> {
    let hely = Probahely::uj("hianyos")?;
    let home = hely.mappa("home")?;
    let kepek = hely.mappa("home/Pictures")?;
    let kornyezet = Kornyezet::proba(&home);

    assert_eq!(
        kornyezet.mappak(ElsoInditasValasztas::Szuku),
        [szoveg(&kepek)]
    );
    assert_eq!(
        kornyezet.mappak(ElsoInditasValasztas::Szeles),
        [szoveg(&home)]
    );
    Ok(())
}

#[test]
fn az_alkalmazas_a_letezo_mappakat_irja_a_sajat_adatmappaba() -> Result<(), String> {
    let hely = Probahely::uj("alkalmaz")?;
    let (_, harom) = home_harom_mappaval(&hely)?;
    let gyorstar = hely.ut().join("meg-nincs-gyorstar");
    let valasztott = [
        harom[0].clone(),
        szoveg(&hely.ut().join("nincs")),
        harom[1].clone(),
        harom[0].clone(),
    ];

    let gyokerek = alkalmaz(&gyorstar, &valasztott)?;

    assert_eq!(
        gyokerek,
        [PathBuf::from(&harom[0]), PathBuf::from(&harom[1])]
    );
    let kiirt = std::fs::read(gyorstar.join(FIGYELT_FAJL)).map_err(|h| h.to_string())?;
    assert_eq!(
        pr_scan::watched::read_watched_folders(&kiirt).map_err(|h| h.to_string())?,
        [harom[0].clone(), harom[1].clone()]
    );
    // a képtárba nem ír
    for mappa in &harom {
        let db = std::fs::read_dir(mappa).map_err(|h| h.to_string())?.count();
        assert_eq!(db, 0, "fájl keletkezett a képtárban: {mappa}");
    }
    Ok(())
}

#[test]
fn elfogadhato_mappa_nelkul_nem_keszul_figyelt_lista() -> Result<(), String> {
    let hely = Probahely::uj("ures-valasztas")?;
    let gyorstar = hely.mappa("gyorstar")?;

    let gyokerek = alkalmaz(&gyorstar, &[szoveg(&hely.ut().join("nincs"))])?;

    assert!(gyokerek.is_empty());
    assert!(!gyorstar.join(FIGYELT_FAJL).exists());
    Ok(())
}

#[test]
fn a_nem_irhato_adatmappa_hibat_ad() -> Result<(), String> {
    let hely = Probahely::uj("nem-irhato")?;
    let kepek = hely.mappa("kepek")?;
    let fajl = hely.ut().join("fajl");
    std::fs::write(&fajl, b"x").map_err(|h| h.to_string())?;

    assert!(alkalmaz(&fajl.join("gyorstar"), &[szoveg(&kepek)]).is_err());
    Ok(())
}

#[test]
fn a_wine_alatti_picasa_adat_migraciot_jelez() -> Result<(), String> {
    for appdata in ["AppData/Local", "Local Settings/Application Data"] {
        let hely = Probahely::uj("wine")?;
        let home = hely.mappa("home")?;
        let kornyezet = Kornyezet::proba(&home);
        assert!(!kornyezet.van_korabbi_telepites());

        // a kis- és nagybetű nem számít
        hely.mappa(&format!(
            "home/.wine/drive_c/users/valaki/{appdata}/google/PICASA2ALBUMS"
        ))?;
        assert!(kornyezet.van_korabbi_telepites(), "{appdata}");
    }
    Ok(())
}

#[test]
fn a_wineprefix_a_windows_old_es_a_localappdata_is_migraciot_jelez() -> Result<(), String> {
    let hely = Probahely::uj("telepitesek")?;
    let home = hely.mappa("home")?;
    let alap = Kornyezet::proba(&home);

    hely.mappa("prefix/drive_c/users/a/AppData/Local/Google/Picasa2")?;
    let wine = Kornyezet {
        wineprefix: Some(hely.ut().join("prefix")),
        ..alap.clone()
    };
    assert!(wine.van_korabbi_telepites(), "WINEPREFIX");

    hely.mappa("old/Users/b/AppData/Local/Google/Picasa2")?;
    let regi = Kornyezet {
        windows_old: hely.ut().join("old"),
        ..alap.clone()
    };
    assert!(regi.van_korabbi_telepites(), "Windows.old");

    hely.mappa("local/Google/Picasa2Albums")?;
    let nativ = Kornyezet {
        localappdata: Some(hely.ut().join("local")),
        ..alap.clone()
    };
    assert!(nativ.van_korabbi_telepites(), "LOCALAPPDATA");

    hely.mappa("ures/Google/Chrome")?;
    let mas = Kornyezet {
        localappdata: Some(hely.ut().join("ures")),
        ..alap
    };
    assert!(!mas.van_korabbi_telepites(), "más Google-program");
    Ok(())
}

#[test]
fn tiszta_telepitesnel_a_folytatas_a_valasztast_alkalmazza() {
    for (szeles, valasztas) in [
        (false, ElsoInditasValasztas::Szuku),
        (true, ElsoInditasValasztas::Szeles),
    ] {
        let parbeszed = Parbeszed {
            szeles,
            ..Parbeszed::uj(false)
        };
        assert_eq!(
            parbeszed.folytat(),
            Folytatas::Alkalmaz {
                valasztas,
                import_kell: false
            }
        );
    }
}

#[test]
fn a_migracios_frissites_ketlepcsos_es_a_vegen_atvetelt_ker() -> Result<(), String> {
    let elso = Parbeszed::uj(true);
    assert!(elso.migracios_lepes && !elso.szeles);

    let Folytatas::Nyitva(masodik) = elso.folytat() else {
        return Err("a frissítés után a párbeszéd nyitva marad".into());
    };
    assert!(!masodik.migracios_lepes && !masodik.szeles);

    let szelesre = Parbeszed {
        szeles: true,
        ..masodik
    };
    assert_eq!(
        szelesre.folytat(),
        Folytatas::Alkalmaz {
            valasztas: ElsoInditasValasztas::Szeles,
            import_kell: true
        }
    );
    Ok(())
}

#[test]
fn a_migracios_ujrakereses_a_teljes_gepet_veszi_atvetel_nelkul() {
    let parbeszed = Parbeszed {
        szeles: true,
        ..Parbeszed::uj(true)
    };
    assert_eq!(
        parbeszed.folytat(),
        Folytatas::Alkalmaz {
            valasztas: ElsoInditasValasztas::Szeles,
            import_kell: false
        }
    );
}

/// A szűk keresés Windowson a rendszer valódi, a OneDrive-ra átirányított Képek mappáját kínálja,
/// nem a saját mappa alatti `Pictures`-t (#662); a beállított XDG-változó ennél is erősebb.
#[test]
fn a_szuk_kereses_a_rendszer_valodi_mappait_kinalja_662() -> Result<(), String> {
    use crate::rendszermappak_windows::ValodiMappak;

    let hely = Probahely::uj("valodi-662")?;
    let regi = hely.mappa("Pictures")?;
    let kepek = hely.mappa("OneDrive/Képek")?;
    let valodi = ValodiMappak {
        kepek: Some(kepek.clone()),
        ..ValodiMappak::default()
    };
    let gep = Kornyezet {
        xdg: super::xdg_valodi_mappakkal([None, None, None], &valodi),
        ..Kornyezet::proba(hely.ut())
    };

    let kapott: Vec<PathBuf> = gep
        .mappak(ElsoInditasValasztas::Szuku)
        .iter()
        .map(PathBuf::from)
        .collect();

    assert!(
        kapott.contains(&kepek),
        "a valódi Képek mappa hiányzik: {kapott:?}"
    );
    assert!(
        !kapott.contains(&regi),
        "a saját mappa alatti Pictures is bekerült: {kapott:?}"
    );
    let valtozoval = super::xdg_valodi_mappakkal([None, Some("mashol".to_owned()), None], &valodi);
    assert_eq!(valtozoval, [None, Some("mashol".to_owned()), None]);
    Ok(())
}

#[test]
fn az_ujra_kivalasztott_mappa_sirkove_torlodik_1083() -> Result<(), String> {
    use crate::munkasok::figyelt_gyokerek::{sirko_felvetele, sirkovek};
    let hely = Probahely::uj("sirko")?;
    let gyorstar = hely.mappa("gyorstar")?;
    let (kepek, masik) = (hely.mappa("kepek")?, hely.mappa("masik")?);
    sirko_felvetele(&gyorstar, &szoveg(&kepek.join("belso")))?;
    sirko_felvetele(&gyorstar, &szoveg(&masik))?;

    alkalmaz(&gyorstar, &[szoveg(&kepek)])?;

    assert_eq!(sirkovek(&gyorstar), [szoveg(&masik)]);
    Ok(())
}
