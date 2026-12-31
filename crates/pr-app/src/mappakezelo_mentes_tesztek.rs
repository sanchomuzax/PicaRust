//! A Mappakezelő mentése hibánál (#360): minden tartalom elkészül, mielőtt bármelyik beállításfájl
//! cserélődne, a csere hibája pedig megjelenik. Teljes visszagörgetés nincs.

use std::fs;
use std::path::{Path, PathBuf};

use pr_scan::mappakezelo::MappakezeloMentesiTerv;
use pr_scan::scanlist::ScanList;

use super::{mentes_vegrehajtasa, ARCKIZARAS_FAJL, FIGYELT_FAJL, SCANLIST_FAJL, SIRKOVEK_FAJL};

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
        mentes_vegrehajtasa(
            &self.0,
            &self.0,
            terv,
            &[],
            ScanList::default(),
            scanlista,
            Vec::new(),
        )
        .map(|_| ())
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
fn nyitott_mappakezelo_mentese_megorizi_a_kozben_rogzult_scanlista_bejegyzest_1017(
) -> Result<(), String> {
    let adat = Adatmappa::uj("nyitott-kepernyofelvetel")?;
    let korabbi = ScanList {
        excluded: vec!["/regi/kizaras".to_owned()],
        ..ScanList::default()
    };
    fs::write(
        adat.0.join(SCANLIST_FAJL),
        pr_scan::scanlist::write_scan_list(&korabbi.scanned, &korabbi.excluded, &korabbi.included),
    )
    .map_err(|hiba| hiba.to_string())?;

    let felvetel = adat
        .0
        .join("Pictures")
        .join("Picasa")
        .join("Screen Captures");
    let mut friss = korabbi.clone();
    friss.scanned.push(felvetel.to_string_lossy().into_owned());
    fs::write(
        adat.0.join(SCANLIST_FAJL),
        pr_scan::scanlist::write_scan_list(&friss.scanned, &friss.excluded, &friss.included),
    )
    .map_err(|hiba| hiba.to_string())?;

    let mut felhasznaloi = korabbi.clone();
    felhasznaloi.included.push("/uj/figyelendo".to_owned());
    let mentett = mentes_vegrehajtasa(
        &adat.0,
        &adat.0,
        MappakezeloMentesiTerv::default(),
        &[],
        korabbi,
        felhasznaloi,
        Vec::new(),
    )?;

    assert!(mentett
        .scanlista
        .scanned
        .contains(&felvetel.to_string_lossy().into_owned()));
    assert!(mentett
        .scanlista
        .included
        .contains(&"/uj/figyelendo".to_owned()));
    assert!(mentett
        .scanlista
        .excluded
        .contains(&"/regi/kizaras".to_owned()));
    let lemez = pr_scan::scanlist::read_scan_list(
        &fs::read(adat.0.join(SCANLIST_FAJL)).map_err(|hiba| hiba.to_string())?,
    )
    .map_err(|hiba| hiba.to_string())?;
    assert_eq!(lemez, mentett.scanlista);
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

/// Az OK utáni beolvasás (#662): a képtár alatti kérés is beolvasódik, ha fölötte kizárt mappa
/// áll, mert a képtár bejárása a kizárt mappánál megáll; a kizárás nélkül elérhető kérést a
/// képtár már ismeri.
#[test]
fn az_ok_a_kizart_szulo_alatti_kerest_a_keptaron_belul_is_beolvassa_662() -> Result<(), String> {
    use crate::mappakezelo_megerosites::Kerelem;
    use crate::munkasok::figyelt_gyokerek::feloldott_utvonal;

    let mappa = Adatmappa::uj("ujak-662")?;
    let keptar = feloldott_utvonal(&mappa.0).join("keptar");
    let szulo = keptar.join("szulo");
    let (figyelt, egyszer, szabad) = (
        szulo.join("figyelt"),
        szulo.join("egyszer"),
        keptar.join("szabad"),
    );
    for ut in [&figyelt, &egyszer, &szabad, &szulo.join("egyeb")] {
        fs::create_dir_all(ut).map_err(|hiba| hiba.to_string())?;
        fs::write(ut.join("kep.jpg"), b"kep").map_err(|hiba| hiba.to_string())?;
    }
    let szoveg = |ut: &Path| ut.to_string_lossy().into_owned();
    let kerelmek = [
        (Kerelem::Figyeles, szoveg(&figyelt)),
        (Kerelem::EgyszeriKereses, szoveg(&egyszer)),
        (Kerelem::Figyeles, szoveg(&szabad)),
    ];

    let mappak = super::ujakat_beolvas(
        &kerelmek,
        &[],
        &[],
        &keptar,
        &[szoveg(&szulo)],
        &[szoveg(&szulo)],
    );

    let utak: Vec<PathBuf> = mappak.into_iter().map(|mappa| mappa.ut).collect();
    assert_eq!(utak, [egyszer, figyelt]);
    Ok(())
}

/// A Windows-on mentett útvonal és a bejárt út alakja eltérhet kisbetűben, perjelben vagy a
/// `canonicalize` által adott `\\?\` előtagban. Ezek ugyanazt a képtár alatti mappát jelölik.
#[test]
fn a_keptar_utvonala_windows_alakban_is_azonos_662() {
    use super::keptar_gyoker_alatt;

    let gyoker = Path::new(r"c:/Users/user/OneDrive/Képek");
    assert!(keptar_gyoker_alatt(
        Path::new(r"C:\users\user\onedrive\képek\Nyaralás"),
        gyoker
    ));
    assert!(keptar_gyoker_alatt(
        Path::new(r"\\?\C:\Users\user\OneDrive\Képek\Nyaralás"),
        gyoker
    ));
    assert!(!keptar_gyoker_alatt(
        Path::new(r"C:\Users\user\OneDrive\Képek2\Nyaralás"),
        gyoker
    ));
}

fn sirko_elrendezes(nev: &str) -> Result<(Adatmappa, PathBuf, PathBuf), String> {
    let adat = Adatmappa::uj(nev)?;
    let keptar = adat.0.join("keptar");
    let kulso = adat.0.join("kulso");
    for kep in [keptar.join("marad/a.jpg"), kulso.join("marad/f.jpg")] {
        if let Some(szulo) = kep.parent() {
            fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
        }
        fs::write(&kep, b"kep").map_err(|hiba| hiba.to_string())?;
    }
    fs::write(
        adat.0.join(FIGYELT_FAJL),
        pr_scan::watched::write_watched_folders(&[kulso.to_string_lossy().into_owned()]),
    )
    .map_err(|hiba| hiba.to_string())?;
    Ok((adat, keptar, kulso))
}
fn latszik_a_kulso(gyorstar: &Path, keptar: &Path, kulso: &Path) -> bool {
    let beallitas = crate::munkasok::figyelt_gyokerek::indulo_beallitas(gyorstar, keptar);
    crate::munkasok::figyelt_gyokerek::fa_beolvas_figyelt_gyokerekkel(
        keptar,
        &beallitas.befoglalo_gyokerek,
        &beallitas.kizart_gyokerek,
    )
    .iter()
    .any(|mappa| {
        mappa.ut == kulso.join("marad") && mappa.fotok.iter().any(|foto| foto.ut.ends_with("f.jpg"))
    })
}
/// Eltávolítás, frissítés, újra felvétel: a mappa képeivel újra látszik (#1083).
#[test]
fn az_ujra_felvett_mappa_sirkove_torlodik_1083() -> Result<(), String> {
    use crate::mappakezelo_megerosites::Kerelem;
    use crate::munkasok::figyelt_gyokerek::{fa_beolvas_figyelt_gyokerekkel, mappafigyelo_lepes};
    let (adat, keptar, kulso) = sirko_elrendezes("sirko-ujrafelvetel")?;
    let kulso_szoveg = kulso.to_string_lossy().into_owned();
    let mut elozo =
        fa_beolvas_figyelt_gyokerekkel(&keptar, std::slice::from_ref(&kulso_szoveg), &[]);
    assert!(elozo.iter().any(|mappa| mappa.ut == kulso.join("marad")));
    let terv = MappakezeloMentesiTerv {
        watched: Vec::new(),
        tombstones: vec![kulso_szoveg.clone()],
        ..MappakezeloMentesiTerv::default()
    };
    mentes_vegrehajtasa(
        &keptar,
        &adat.0,
        terv,
        &[],
        ScanList::default(),
        ScanList::default(),
        Vec::new(),
    )?;
    let (ki, be) = std::sync::mpsc::channel();
    let mut emlek = crate::munkasok::egyszeri::FigyeloEmlek::default();
    assert_eq!(
        mappafigyelo_lepes(&keptar, &adat.0, &mut elozo, &mut emlek, &ki),
        Some(true),
        "a frissítés nem vette észre az eltávolítást"
    );
    let crate::munkasok::Eredmeny::Valtozasok { mappak, .. } = be
        .try_recv()
        .map_err(|hiba| format!("nem érkezett figyelőváltozás: {hiba}"))?
    else {
        return Err("a figyelő nem mappaváltozást küldött".to_owned());
    };
    assert!(mappak.iter().all(|mappa| !mappa.ut.starts_with(&kulso)));
    assert!(!latszik_a_kulso(&adat.0, &keptar, &kulso));
    let terv = MappakezeloMentesiTerv {
        watched: vec![kulso_szoveg.clone()],
        ..MappakezeloMentesiTerv::default()
    };
    mentes_vegrehajtasa(
        &keptar,
        &adat.0,
        terv,
        &[(Kerelem::Figyeles, kulso_szoveg)],
        ScanList::default(),
        ScanList::default(),
        Vec::new(),
    )?;
    assert!(crate::munkasok::figyelt_gyokerek::sirkovek(&adat.0).is_empty());
    assert!(
        latszik_a_kulso(&adat.0, &keptar, &kulso),
        "az újra felvett mappa nem látszik"
    );
    Ok(())
}
/// Csak a valóban új felvétel oldja fel a sírkövet: a más írásmóddal mentett, már figyelt mappa
/// és a hiányzó lista tartalék gyökere nem az (#1083).
#[cfg(unix)]
#[test]
fn a_fuggetlen_mentes_nem_torli_a_sirkovet_1083() -> Result<(), String> {
    use crate::munkasok::figyelt_gyokerek::{sirko_felvetele, sirkovek};
    let (adat, keptar, kulso) = sirko_elrendezes("sirko-fuggetlen")?;
    let link = adat.0.join("link");
    std::os::unix::fs::symlink(&kulso, &link).map_err(|hiba| hiba.to_string())?;
    let rejtett = kulso.join("marad").to_string_lossy().into_owned();
    let ment = |watched: Vec<String>, scanlista: ScanList| {
        let terv = MappakezeloMentesiTerv {
            watched,
            ..MappakezeloMentesiTerv::default()
        };
        mentes_vegrehajtasa(
            &keptar,
            &adat.0,
            terv,
            &[],
            ScanList::default(),
            scanlista,
            Vec::new(),
        )
        .map(|_| ())
    };
    let listat_ir = |ut: &Path| {
        fs::write(
            adat.0.join(FIGYELT_FAJL),
            pr_scan::watched::write_watched_folders(&[ut.to_string_lossy().into_owned()]),
        )
        .map_err(|hiba| hiba.to_string())
    };
    let kulso_szoveg = kulso.to_string_lossy().into_owned();

    // a lista linkes alakot tárol, a Mappakezelő a feloldottat adja vissza
    listat_ir(&link)?;
    sirko_felvetele(&adat.0, &rejtett)?;
    ment(vec![kulso_szoveg.clone()], ScanList::default())?;
    assert_eq!(sirkovek(&adat.0), std::slice::from_ref(&rejtett));

    // figyelt lista nélkül a képtár gyökere a tartalék, az sem új felvétel
    fs::remove_file(adat.0.join(FIGYELT_FAJL)).map_err(|hiba| hiba.to_string())?;
    let belso = keptar.join("marad").to_string_lossy().into_owned();
    sirko_felvetele(&adat.0, &belso)?;
    ment(
        vec![keptar.to_string_lossy().into_owned()],
        ScanList::default(),
    )?;
    assert_eq!(sirkovek(&adat.0), [rejtett.clone(), belso]);

    // a figyelt, a "mindig" és az "egyszer" lista új bejegyzése külön-külön is felold
    let ujak = [
        (vec![kulso_szoveg.clone()], ScanList::default()),
        (
            Vec::new(),
            ScanList {
                included: vec![kulso_szoveg.clone()],
                ..ScanList::default()
            },
        ),
        (
            Vec::new(),
            ScanList {
                scanned: vec![kulso_szoveg],
                ..ScanList::default()
            },
        ),
    ];
    for (sorszam, (watched, scanlista)) in ujak.into_iter().enumerate() {
        listat_ir(&keptar)?;
        fs::write(
            adat.0.join(SCANLIST_FAJL),
            pr_scan::scanlist::write_scan_list(&[], &[], &[]),
        )
        .map_err(|hiba| hiba.to_string())?;
        sirko_felvetele(&adat.0, &rejtett)?;
        ment(watched, scanlista)?;
        assert!(
            !sirkovek(&adat.0).contains(&rejtett),
            "{sorszam}. új bejegyzés"
        );
    }
    Ok(())
}
/// Olvashatatlan sírkőfájl és áthelyezési átírás (#1083).
#[test]
fn olvashatatlan_sirko_es_athelyezes_1083() -> Result<(), String> {
    let (adat, _keptar, kulso) = sirko_elrendezes("sirko-olvashatatlan")?;
    let kulso_szoveg = kulso.to_string_lossy().into_owned();
    fs::write(
        adat.0.join(SIRKOVEK_FAJL),
        pr_scan::watched::write_watched_folders(std::slice::from_ref(&kulso_szoveg)),
    )
    .map_err(|hiba| hiba.to_string())?;
    let ismert = crate::munkasok::figyelt_gyokerek::sirkovek(&adat.0);
    assert_eq!(ismert, vec![kulso_szoveg.clone()]);
    fs::remove_file(adat.0.join(SIRKOVEK_FAJL)).map_err(|hiba| hiba.to_string())?;
    fs::create_dir(adat.0.join(SIRKOVEK_FAJL)).map_err(|hiba| hiba.to_string())?;
    assert_eq!(crate::munkasok::figyelt_gyokerek::sirkovek(&adat.0), ismert);
    fs::remove_dir(adat.0.join(SIRKOVEK_FAJL)).map_err(|hiba| hiba.to_string())?;
    fs::write(
        adat.0.join(SIRKOVEK_FAJL),
        pr_scan::watched::write_watched_folders(std::slice::from_ref(&kulso_szoveg)),
    )
    .map_err(|hiba| hiba.to_string())?;
    let uj = adat.0.join("athelyezett");
    crate::munkasok::figyelt_gyokerek::sirkovek_atirasa(&adat.0, &kulso, &uj);
    assert_eq!(
        crate::munkasok::figyelt_gyokerek::sirkovek(&adat.0),
        vec![uj.to_string_lossy().into_owned()]
    );
    Ok(())
}

/// A PicasaPy `test_watched.py` és `test_exclude.py` mentési esetei a
/// program saját mentési útján: a hiányzó szülőmappa létrejön, a hiányzó
/// figyelt fájl a képtár gyökere, a nem üres kiírás bájtra visszaolvasható, az üres
/// lista írása kiüríti a fájlt.
#[test]
fn a_figyelt_es_kizart_lista_a_program_mentesevel_bajtra_visszaolvashato() -> Result<(), String> {
    let adat = Adatmappa::uj("lista-mentes")?;
    let gyorstar = adat.0.join("mely").join("alatta");
    assert!(!gyorstar.exists(), "a szülőmappa előre megvolt");
    let gyoker = adat.0.join("keptar");
    let figyelt_olvasva = || crate::beallitas_tar::figyelt_gyokerek_beolvas(&gyorstar, &gyoker);
    let arckizart_olvasva =
        || super::betolt(&gyoker, &gyorstar, Some(&[])).map(|betoltott| betoltott.arckizart);
    assert_eq!(
        figyelt_olvasva(),
        vec![gyoker.to_string_lossy().into_owned()],
        "hiányzó figyelt fájlnál a képtár gyökere a figyelt lista"
    );
    assert!(
        arckizart_olvasva()?.is_empty(),
        "a hiányzó arckizárási fájl nem üres lista"
    );

    let figyelt = vec![
        "/mnt/nas/fotok".to_owned(),
        "/home/felhasznalo/Képek".to_owned(),
    ];
    let kizart = vec![
        "/mnt/nas/privat".to_owned(),
        "/home/felhasznalo/Titkos".to_owned(),
    ];
    let terv = MappakezeloMentesiTerv {
        watched: figyelt.clone(),
        faces_excluded: kizart.clone(),
        faces_added: kizart.clone(),
        ..MappakezeloMentesiTerv::default()
    };
    mentes_vegrehajtasa(
        &adat.0,
        &gyorstar,
        terv,
        &[],
        ScanList::default(),
        ScanList::default(),
        Vec::new(),
    )?;

    assert!(gyorstar.is_dir(), "a hiányzó szülőmappa nem jött létre");
    let figyelt_bajtok = fs::read(gyorstar.join(FIGYELT_FAJL)).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        figyelt_bajtok,
        "/mnt/nas/fotok\n/home/felhasznalo/Képek\n".as_bytes(),
        "a figyelt lista kiírása nem bájtra a várt"
    );
    assert_eq!(
        pr_scan::watched::read_watched_folders(&figyelt_bajtok),
        Ok(figyelt.clone())
    );
    assert_eq!(figyelt_olvasva(), figyelt, "a program mást olvas vissza");
    let kizart_bajtok =
        fs::read(gyorstar.join(ARCKIZARAS_FAJL)).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        kizart_bajtok,
        "/mnt/nas/privat\n/home/felhasznalo/Titkos\n".as_bytes(),
        "a kizárt lista kiírása nem bájtra a várt"
    );
    assert_eq!(
        pr_scan::exclude::read_exclude_folders(&kizart_bajtok),
        Ok(kizart.clone())
    );
    let vart_arckizart: Vec<String> = kizart
        .iter()
        .map(|ut| super::normalizalt(Path::new(ut)))
        .collect();
    assert!(
        arckizart_olvasva()?.iter().eq(vart_arckizart.iter()),
        "a program más arckizárási listát olvas vissza"
    );

    let terv = MappakezeloMentesiTerv {
        faces_removed: kizart,
        ..MappakezeloMentesiTerv::default()
    };
    mentes_vegrehajtasa(
        &adat.0,
        &gyorstar,
        terv,
        &[],
        ScanList::default(),
        ScanList::default(),
        Vec::new(),
    )?;
    assert_eq!(
        fs::read(gyorstar.join(FIGYELT_FAJL)).map_err(|hiba| hiba.to_string())?,
        Vec::<u8>::new(),
        "az üres figyelt lista nem ürítette ki a fájlt"
    );
    assert_eq!(
        fs::read(gyorstar.join(ARCKIZARAS_FAJL)).map_err(|hiba| hiba.to_string())?,
        Vec::<u8>::new(),
        "az üres kizárt lista nem ürítette ki a fájlt"
    );
    assert!(
        figyelt_olvasva().is_empty(),
        "a kiürített figyelt lista visszaesett a képtár gyökerére"
    );
    assert!(
        arckizart_olvasva()?.is_empty(),
        "a kiürített arckizárási lista nem üres"
    );
    Ok(())
}

/// Az egyszeri keresés valódi fájlokkal (#1213): az eltűnt mappa jelzést kap, az új mappa
/// ténylegesen beolvasódik, a már figyelt, de elérhetetlen gyökér némán kimarad, ahogy a
/// PicasaPy teszi.
#[test]
fn az_egyszeri_kereses_jelzese_es_beolvasasa_valodi_fajlokkal_1213() -> Result<(), String> {
    use crate::mappakezelo_megerosites::{ElutasitasOk, Kerelem};

    let adat = Adatmappa::uj("egyszeri-1213")?;
    let keptar = adat.0.join("keptar");
    let kulso = adat.0.join("kulso");
    let figyelt_gyoker = adat.0.join("figyelt-gyoker");
    fs::create_dir_all(&keptar).map_err(|hiba| hiba.to_string())?;
    fs::create_dir_all(&kulso).map_err(|hiba| hiba.to_string())?;
    fs::create_dir_all(&figyelt_gyoker).map_err(|hiba| hiba.to_string())?;
    fs::write(kulso.join("kep.jpg"), b"kep").map_err(|hiba| hiba.to_string())?;
    fs::write(figyelt_gyoker.join("kep.jpg"), b"kep").map_err(|hiba| hiba.to_string())?;
    let szoveg = |ut: &Path| ut.to_string_lossy().into_owned();
    let hianyzo = adat.0.join("nincs-ilyen");
    let figyelt_hianyzo = adat.0.join("figyelt-de-elerhetetlen");
    // a korábban eltávolított almappa sírköve a lemezen áll, nem a tervben
    let sirko = szoveg(&figyelt_hianyzo.join("eltavolitott"));
    fs::write(
        adat.0.join(SIRKOVEK_FAJL),
        pr_scan::watched::write_watched_folders(std::slice::from_ref(&sirko)),
    )
    .map_err(|hiba| hiba.to_string())?;
    let kerelmek = [
        (Kerelem::EgyszeriKereses, szoveg(&hianyzo)),
        (Kerelem::EgyszeriKereses, szoveg(&kulso)),
        (Kerelem::EgyszeriKereses, szoveg(&figyelt_hianyzo)),
        (Kerelem::EgyszeriKereses, szoveg(&figyelt_gyoker)),
    ];
    // a figyelt lista záró perjeles alakot őriz, a kérés perjel nélkül jön: az eltérő
    // írásmód esete, mellette a betűre egyező, létező figyelt gyökér is szerepel
    let figyelt_alak = format!("{}/", szoveg(&figyelt_hianyzo));
    // a gyökér már a lemezen őrzött figyelt listán áll, nem most kerül fel rá
    fs::write(
        adat.0.join(FIGYELT_FAJL),
        pr_scan::watched::write_watched_folders(std::slice::from_ref(&figyelt_alak)),
    )
    .map_err(|hiba| hiba.to_string())?;
    let terv = MappakezeloMentesiTerv {
        watched: vec![figyelt_alak.clone(), szoveg(&figyelt_gyoker)],
        ..MappakezeloMentesiTerv::default()
    };

    let mentett = mentes_vegrehajtasa(
        &keptar,
        &adat.0,
        terv,
        &kerelmek,
        ScanList::default(),
        ScanList::default(),
        Vec::new(),
    )?;

    assert_eq!(mentett.elutasitasok.len(), 1, "{:?}", mentett.elutasitasok);
    assert_eq!(mentett.elutasitasok[0].utvonal, szoveg(&hianyzo));
    assert_eq!(mentett.elutasitasok[0].ok, ElutasitasOk::NemMappa);
    assert_eq!(mentett.elutasitasok[0].ok.azonosito(), "nem-mappa");

    // a kihagyott kérés nem olvasódik be újra, a létező figyelt gyökér sem
    assert_eq!(
        mentett.kihagyottak,
        [szoveg(&figyelt_hianyzo), szoveg(&figyelt_gyoker)]
    );
    let mappak = super::ujakat_beolvas(
        &kerelmek,
        &mentett.elutasitasok,
        &mentett.kihagyottak,
        &keptar,
        &[],
        &[],
    );
    assert!(
        mappak
            .iter()
            .all(|mappa| !mappa.ut.ends_with("figyelt-gyoker")),
        "a már figyelt gyökér újra beolvasódott"
    );
    let kulso_mappa = mappak
        .iter()
        .find(|mappa| mappa.ut.ends_with("kulso"))
        .ok_or("az új mappa nem olvasódott be")?;
    assert_eq!(kulso_mappa.fotok.len(), 1);
    assert!(
        mappak
            .iter()
            .all(|mappa| !mappa.ut.ends_with("figyelt-de-elerhetetlen")),
        "az elérhetetlen figyelt gyökér bekerült a keresésbe"
    );
    // a néma kihagyás nem felvétel: a gyökér a figyelt listán marad, a sírkő sem törlődik
    assert!(
        mentett.figyelt.contains(&figyelt_alak),
        "{:?}",
        mentett.figyelt
    );
    assert!(mentett.sirkovek.contains(&sirko), "{:?}", mentett.sirkovek);
    Ok(())
}
