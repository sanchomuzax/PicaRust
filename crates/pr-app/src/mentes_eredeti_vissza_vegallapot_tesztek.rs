//! A Visszaállítás és a Mentés visszavonása a PicasaPy lefuttatott végállapotához mérve,
//! és az állapotfájl sorsa (#873). A mércét a
//! `referencia/picasapy-vissza-873/mentes_vissza_873_picasapy.py --csak-vegallapot` állítja elő.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use super::super::{kapu, Pont};
use super::{allapotfajl, eredeti_visszaallitasa, kulso_valtozas, utolso_mentes_visszavonasa};
use crate::kepernyokep::picasapy_referencia_fajl;
use crate::mentes_masolat::eredeti::{kep_mentese, Hiba};

type Eredmeny = Result<(), String>;

/// A referenciaszkript bemeneti fájlideje.
const BEMENET_MP: u64 = 1_577_934_245;
const BEMENET_INI: &str = "[kep.jpg]\r\nfilters=sepia=1;\r\nstar=yes\r\nidegen=érték\r\n\
    [masik.jpg]\r\nstar=yes\r\n";
/// A referenciaszkript `FELIRAT_SOROK` értéke.
const FELIRAT_SOROK: &str = "text=1;135;12;PicasaPy7327;Times;0.316406,0.144531,0.033333,0.000000;\
    v1,4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,700,256,49152;;\r\n\
    textactive=1\r\n";
const UTOLAGOS: &str = "rotate=rotate(1)\r\ncrop=rect64(20002000e000e000)\r\n\
    originhash=abc123\r\ntext=0,0;utolag;\r\n";

fn jo<T, E: std::fmt::Debug>(eredmeny: Result<T, E>) -> Result<T, String> {
    eredmeny.map_err(|hiba| format!("{hiba:?}"))
}

/// Egy próbamappa a referencia bemenetével; eldobáskor törlődik.
struct Proba {
    mappa: PathBuf,
    kep: PathBuf,
    bemenet: Vec<u8>,
}

impl Proba {
    fn uj(nev: &str) -> Result<Self, String> {
        let mappa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.tmp")
            .join(format!(
                "picarust-873-vegallapot-{nev}-{}",
                std::process::id()
            ));
        drop(fs::remove_dir_all(&mappa));
        jo(fs::create_dir_all(&mappa))?;
        let kep = mappa.join("kep.jpg");
        let forras = picasapy_referencia_fajl("picasapy-mentes-872/bemenet.jpg")?;
        let bemenet = jo(fs::read(forras))?;
        jo(fs::write(&kep, &bemenet))?;
        let ido = UNIX_EPOCH + Duration::from_secs(BEMENET_MP);
        jo(fs::OpenOptions::new()
            .write(true)
            .open(&kep)
            .and_then(|fajl| fajl.set_modified(ido)))?;
        jo(fs::write(mappa.join(".picasa.ini"), BEMENET_INI))?;
        Ok(Self {
            mappa,
            kep,
            bemenet,
        })
    }

    fn bajtok(&self) -> Result<Vec<u8>, String> {
        jo(fs::read(&self.kep))
    }

    fn ini(&self) -> Result<String, String> {
        jo(fs::read_to_string(self.mappa.join(".picasa.ini")))
    }

    fn eredeti_ini(&self) -> Result<Vec<u8>, String> {
        let ut = self.mappa.join(".picasaoriginals/.picasa.ini");
        if ut.is_file() {
            jo(fs::read(ut))
        } else {
            Ok(Vec::new())
        }
    }

    /// Más program sorai a `kep.jpg` szakasz elejére.
    fn ini_modositas(&self, sorok: &str) -> Eredmeny {
        let elotte = self.ini()?;
        let fejlec = "[kep.jpg]\r\n";
        assert!(elotte.contains(fejlec), "{elotte}");
        let uj = elotte.replacen(fejlec, &format!("{fejlec}{sorok}"), 1);
        jo(fs::write(self.mappa.join(".picasa.ini"), uj))
    }

    fn allapotfajl(&self, sorszam: u32) -> PathBuf {
        allapotfajl(&self.mappa.join(format!(
            ".picasaoriginals/.picasapy-snapshots/kep.{sorszam}.jpg"
        )))
    }

    fn eredetik_kepei(&self) -> String {
        let mut talalt = Vec::new();
        let mut sor = vec![
            self.mappa.join("Originals"),
            self.mappa.join(".picasaoriginals"),
        ];
        while let Some(mappa) = sor.pop() {
            for ut in fs::read_dir(mappa)
                .into_iter()
                .flatten()
                .flatten()
                .map(|bejegyzes| bejegyzes.path())
            {
                if ut.is_dir() {
                    sor.push(ut);
                } else if ut.extension().is_some_and(|kit| kit == "jpg") {
                    if let Ok(relativ) = ut.strip_prefix(&self.mappa) {
                        talalt.push(relativ.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
        }
        talalt.sort();
        talalt.join(",")
    }

    /// A lemezállapot a PicasaPy `nev` forgatókönyvének végállapota.
    fn egyezik(&self, nev: &str, vart_kep: &[u8]) -> Eredmeny {
        self.egyezik_tobblettel(nev, vart_kep, &[])
    }

    /// Mint az `egyezik`, de az eredetik ini-jében a `tobblet` sorai is ott vannak.
    fn egyezik_tobblettel(&self, nev: &str, vart_kep: &[u8], tobblet: &[&str]) -> Eredmeny {
        let merce = |fajl: &str| -> Result<Vec<u8>, String> {
            let ut =
                picasapy_referencia_fajl(&format!("picasapy-vissza-873/vegallapot/{nev}/{fajl}"))?;
            jo(fs::read(ut))
        };
        assert_eq!(
            sorok(&jo(fs::read(self.mappa.join(".picasa.ini")))?),
            sorok(&merce("mappa.ini")?),
            "{nev}: mappa ini"
        );
        let mut vart_eredetik = sorok(&merce("eredetik.ini")?);
        vart_eredetik.extend(tobblet.iter().map(|sor| format!("[kep.jpg]{sor}")));
        vart_eredetik.sort();
        assert_eq!(
            sorok(&self.eredeti_ini()?),
            vart_eredetik,
            "{nev}: eredetik ini"
        );
        assert_eq!(self.bajtok()?, vart_kep, "{nev}: képbájtok");
        let ido = jo(fs::metadata(&self.kep).and_then(|adat| adat.modified()))?;
        let bemeneti = ido == UNIX_EPOCH + Duration::from_secs(BEMENET_MP);
        let allapot = format!(
            "kep=vart\nido={}\neredetik={}\n",
            if bemeneti { "bemenet" } else { "uj" },
            self.eredetik_kepei()
        );
        let vart = String::from_utf8_lossy(&merce("allapot.txt")?).replace('\r', "");
        assert_eq!(allapot, vart, "{nev}: fájlidő és eredetik");
        Ok(())
    }
}

impl Drop for Proba {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.mappa));
    }
}

/// Az ini `szakasz|kulcs=érték` sorai rendezve. A `backuphash` és a nem a bemenetből eredő
/// `moddate` az időtől függ, ezért csak a megléte számít.
fn sorok(bajtok: &[u8]) -> Vec<String> {
    let bemeneti = format!(
        "moddate={}",
        super::super::moddate(UNIX_EPOCH + Duration::from_secs(BEMENET_MP))
    );
    let mut szakasz = String::new();
    let mut ki: Vec<String> = String::from_utf8_lossy(bajtok)
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|sor| {
            let sor = sor.trim_end();
            if sor.is_empty() {
                return None;
            }
            if sor.starts_with('[') {
                sor.clone_into(&mut szakasz);
                return None;
            }
            let sor = match sor.split_once('=') {
                Some(("backuphash", _)) => "backuphash=*",
                Some(("moddate", _)) if sor != bemeneti => "moddate=*",
                _ => sor,
            };
            Some(format!("{szakasz}{sor}"))
        })
        .collect();
    ki.sort();
    ki
}

#[test]
fn a_visszavonas_a_picasapy_vegallapotat_adja() -> Eredmeny {
    let proba = Proba::uj("visszavonas")?;
    jo(kep_mentese(&proba.kep))?;
    jo(utolso_mentes_visszavonasa(&proba.kep))?;
    proba.egyezik("visszavonas", &proba.bemenet)?;
    assert!(
        !proba.allapotfajl(1).exists(),
        "a felhasznált állapot elmegy"
    );
    Ok(())
}

#[test]
fn a_visszaallitas_a_picasapy_vegallapotat_adja() -> Eredmeny {
    let proba = Proba::uj("visszaallitas")?;
    jo(kep_mentese(&proba.kep))?;
    jo(eredeti_visszaallitasa(&proba.kep))?;
    proba.egyezik("visszaallitas", &proba.bemenet)
}

#[test]
fn a_feliratos_visszaallitas_a_picasapy_vegallapotat_adja() -> Eredmeny {
    let proba = Proba::uj("visszaallitas-feliratos")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;
    jo(eredeti_visszaallitasa(&proba.kep))?;
    // a PicaRust a Picasa módján az eredetik ini-jébe teszi a ráégetett feliratot, a `revert`
    // onnan csak a `filters`-t veszi ki; a mérce PicasaPy a feliratot oda nem írja
    let tobblet: Vec<&str> = FELIRAT_SOROK.lines().collect();
    proba.egyezik_tobblettel("visszaallitas-feliratos", &proba.bemenet, &tobblet)
}

#[test]
fn a_masodik_mentes_visszavonasa_a_picasapy_vegallapotat_adja() -> Eredmeny {
    let proba = Proba::uj("ketszeri")?;
    jo(kep_mentese(&proba.kep))?;
    let elso = proba.bajtok()?;
    proba.ini_modositas("filters=bw=1;\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    jo(utolso_mentes_visszavonasa(&proba.kep))?;
    proba.egyezik("ketszeri", &elso)
}

#[test]
fn a_mentes_utan_keletkezett_ini_sorok_a_visszavonas_utan_is_megvannak() -> Eredmeny {
    let proba = Proba::uj("utolagos")?;
    jo(kep_mentese(&proba.kep))?;
    proba.ini_modositas(UTOLAGOS)?;
    jo(utolso_mentes_visszavonasa(&proba.kep))?;
    proba.egyezik("utolagos", &proba.bemenet)
}

/// A mentés a feliratot az eredetik ini-jébe teszi át; a visszavonás onnan adja vissza.
#[test]
fn a_feliratos_mentes_visszavonasa_a_picasapy_vegallapotat_adja() -> Eredmeny {
    let proba = Proba::uj("feliratos")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;
    assert!(
        !proba.ini()?.contains("text="),
        "a mentés átteszi a feliratot"
    );
    jo(utolso_mentes_visszavonasa(&proba.kep))?;
    proba.egyezik("feliratos", &proba.bemenet)
}

#[test]
fn a_pillanatkep_nelkul_maradt_allapotfajl_nem_allitja_meg_az_ujramentest() -> Eredmeny {
    let proba = Proba::uj("arva")?;
    jo(kep_mentese(&proba.kep))?;
    // a PicasaPy `undo_save` útja: a pillanatképet törli, a kísérőfájlról nem tud
    jo(fs::write(&proba.kep, &proba.bemenet))?;
    jo(fs::remove_file(
        proba
            .mappa
            .join(".picasaoriginals/.picasapy-snapshots/kep.1.jpg"),
    ))?;
    jo(fs::write(proba.mappa.join(".picasa.ini"), BEMENET_INI))?;
    assert!(proba.allapotfajl(1).is_file());

    assert_eq!(kep_mentese(&proba.kep), Ok(()));
    jo(utolso_mentes_visszavonasa(&proba.kep))?;
    assert_eq!(proba.bajtok()?, proba.bemenet);
    Ok(())
}

#[test]
fn mas_kephez_tartozo_allapotfajl_nem_ir_vissza_idegen_erteket() -> Eredmeny {
    let proba = Proba::uj("idegen")?;
    jo(fs::write(
        proba.mappa.join(".picasa.ini"),
        "[kep.jpg]\r\nfilters=sepia=1;\r\nrotate=rotate(1)\r\n",
    ))?;
    jo(kep_mentese(&proba.kep))?;
    // ugyanezen a néven egy másik kép, egy másik program mentésével és pillanatképével
    jo(fs::write(&proba.kep, b"masik kep mentett allapota"))?;
    jo(fs::write(
        proba
            .mappa
            .join(".picasaoriginals/.picasapy-snapshots/kep.1.jpg"),
        b"masodik kep tartalma",
    ))?;
    jo(fs::write(
        proba.mappa.join(".picasa.ini"),
        "[kep.jpg]\r\nstar=yes\r\n",
    ))?;

    jo(utolso_mentes_visszavonasa(&proba.kep))?;

    assert_eq!(proba.bajtok()?, b"masodik kep tartalma");
    let ini = proba.ini()?;
    assert!(!ini.contains("rotate="), "idegen forgatás: {ini}");
    Ok(())
}

#[test]
fn a_serult_allapotfajl_nem_figyelmeztet_es_nem_allit_meg() -> Eredmeny {
    let proba = Proba::uj("serult")?;
    jo(kep_mentese(&proba.kep))?;
    jo(fs::write(proba.allapotfajl(1), b"nem allapotfajl"))?;
    assert!(!kulso_valtozas(&proba.kep));
    jo(utolso_mentes_visszavonasa(&proba.kep))?;
    assert_eq!(proba.bajtok()?, proba.bemenet);
    Ok(())
}

#[test]
fn az_allapotfajl_atnevezeskor_es_athelyezeskor_a_keppel_megy() -> Eredmeny {
    let proba = Proba::uj("koltozes")?;
    jo(kep_mentese(&proba.kep))?;
    let atnevezett = proba.mappa.join("uj.jpg");
    crate::athelyezes::kep_athelyezese_fajl(&proba.kep, &atnevezett)?;
    let pillanat =
        |mappa: &Path, nev: &str| mappa.join(".picasaoriginals/.picasapy-snapshots").join(nev);
    assert!(!proba.allapotfajl(1).exists(), "a régi néven ott maradt");
    assert!(allapotfajl(&pillanat(&proba.mappa, "uj.1.jpg")).is_file());

    let cel = proba.mappa.join("cel");
    jo(fs::create_dir(&cel))?;
    let athelyezett = cel.join("uj.jpg");
    // a célban gazdátlanul maradt állapotfájl nem állítja meg az áthelyezést
    let gazdatlan = allapotfajl(&pillanat(&cel, "uj.1.jpg"));
    jo(fs::create_dir_all(pillanat(&cel, "")))?;
    jo(fs::write(&gazdatlan, b"gazdatlan"))?;
    crate::athelyezes::kep_athelyezese_fajl(&atnevezett, &athelyezett)?;
    assert!(!allapotfajl(&pillanat(&proba.mappa, "uj.1.jpg")).exists());
    assert_ne!(jo(fs::read(&gazdatlan))?, b"gazdatlan");
    // a saját állapot ment vele: a külső módosítást az új helyen is észreveszi
    assert!(!kulso_valtozas(&athelyezett));
    jo(fs::write(&athelyezett, b"idegen program tartalma"))?;
    assert!(kulso_valtozas(&athelyezett));
    Ok(())
}

#[test]
fn az_allapotfajl_lomtarba_a_keppel_megy() -> Eredmeny {
    let proba = Proba::uj("lomtar")?;
    jo(kep_mentese(&proba.kep))?;
    let kuka = proba.mappa.join("Trash");
    crate::lomtar::kep_kukaba_kerdezzel(&proba.kep, Some(&kuka), |_| false)?;
    assert!(!proba.kep.exists());
    assert!(!proba.allapotfajl(1).exists(), "az állapotfájl ott maradt");
    Ok(())
}

/// Visszaállítás és visszavonás a `Pont::Ini` ponton elbuktatva: a kép és a mappa ini-je már
/// megváltozott, az eredetik ini-je még nem.
fn megszakitva_minden_visszaall(nev: &str, muvelet: fn(&Path) -> Result<(), Hiba>) -> Eredmeny {
    let proba = Proba::uj(nev)?;
    jo(kep_mentese(&proba.kep))?;
    let (kep, ini, eredetik) = (proba.bajtok()?, proba.ini()?, proba.eredeti_ini()?);
    let kepek = proba.eredetik_kepei();
    let ido = jo(fs::metadata(&proba.kep).and_then(|adat| adat.modified()))?;
    kapu::hibat_ker(&proba.kep, Pont::Ini);

    assert_eq!(muvelet(&proba.kep), Err(Hiba::Lemez(2)));

    assert_eq!(proba.bajtok()?, kep);
    assert_eq!(proba.ini()?, ini, "a mappa ini-je bájtra a régi");
    assert_eq!(proba.eredeti_ini()?, eredetik);
    assert_eq!(proba.eredetik_kepei(), kepek);
    assert_eq!(
        jo(fs::metadata(&proba.kep).and_then(|adat| adat.modified()))?,
        ido
    );
    assert!(proba.allapotfajl(1).is_file());
    Ok(())
}

#[test]
fn a_megszakitott_visszaallitas_az_atirt_ini_t_is_visszaadja() -> Eredmeny {
    megszakitva_minden_visszaall("hiba-revert", eredeti_visszaallitasa)
}

#[test]
fn a_megszakitott_visszavonas_az_atirt_ini_t_is_visszaadja() -> Eredmeny {
    megszakitva_minden_visszaall("hiba-undo", utolso_mentes_visszavonasa)
}

/// A hiba előtt egy másik program csillagot ad egy másik képnek és feliratot ennek: a
/// visszagörgetés csak a saját kulcsainkat adja vissza.
#[test]
fn a_hibaag_a_kozben_erkezett_idegen_modositast_megtartja() -> Eredmeny {
    for (nev, visszaallitas) in [("idegen-revert", true), ("idegen-undo", false)] {
        let proba = Proba::uj(nev)?;
        jo(kep_mentese(&proba.kep))?;
        let ini_ut = proba.mappa.join(".picasa.ini");
        let regi_backuphash = proba
            .ini()?
            .lines()
            .find(|sor| sor.starts_with("backuphash="))
            .map(str::to_owned);
        let kozben = |pont: Pont| -> std::io::Result<()> {
            if pont != Pont::Ini {
                return Ok(());
            }
            let ini = fs::read_to_string(&ini_ut)?;
            let uj = ini.replacen("[masik.jpg]\r\n", "[masik.jpg]\r\ncaption=kozben\r\n", 1);
            fs::write(&ini_ut, uj)?;
            Err(std::io::Error::other("szándékos hiba"))
        };
        let eredmeny = if visszaallitas {
            super::visszaallitas_pontokkal(&proba.kep, &kozben)
        } else {
            super::visszavonas_pontokkal(&proba.kep, &kozben)
        };

        assert_eq!(eredmeny, Err(Hiba::Lemez(2)), "{nev}");
        let ini = proba.ini()?;
        assert!(ini.contains("caption=kozben"), "{nev}: {ini}");
        assert!(!ini.contains("filters="), "{nev}: {ini}");
        assert!(!ini.contains("redo="), "{nev}: {ini}");
        assert_eq!(
            ini.lines()
                .find(|sor| sor.starts_with("backuphash="))
                .map(str::to_owned),
            regi_backuphash,
            "{nev}"
        );
    }
    Ok(())
}

#[cfg(test)]
#[path = "mentes_eredeti_vissza_lelet_tesztek.rs"]
mod lelet;
