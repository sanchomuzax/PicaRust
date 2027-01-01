//! Az ini írása utáni képfájl-érintés (#935), ahogy a PicasaPy `update_document`
//! alapértéke (`ini/photo_touch.py`): a megváltozott szakaszú, létező képek
//! módosítási ideje frissül, a tartalom és az utolsó elérés nem.

use std::fs::{File, FileTimes};
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// Jövőbeli módosítási időből ennyit lépünk előre: visszafelé nem mehet.
const ELORE_LEPES: Duration = Duration::from_secs(1);
const KIKAPCSOLO_ERTEKEK: [&str; 6] = ["0", "false", "no", "off", "nem", "ki"];

/// A PicasaPy kapcsolója hiányában engedélyez, csak ismert hamis értéknél tilt.
pub(super) fn bekapcsolva(ertek: Option<&str>) -> bool {
    match ertek {
        None => true,
        Some(nyers) => !KIKAPCSOLO_ERTEKEK.contains(&nyers.trim().to_ascii_lowercase().as_str()),
    }
}

/// A felsorolt, létező képek módosítási idejét frissíti. Hibánál csak naplóz: a mentett
/// sorrend attól érvényes.
pub(super) fn erint(mappa: &Path, nevek: &[String], engedelyezett: bool) {
    if !engedelyezett {
        return;
    }
    for nev in nevek {
        let ut = mappa.join(nev);
        if !ut.is_file() {
            continue;
        }
        if let Err(hiba) = idot_frissit(&ut) {
            let ut = ut.display();
            crate::naplo(&format!("{ut}: a módosítási idő nem frissíthető: {hiba}"));
        }
    }
}

/// Az érintés a PicasaPy környezeti kapcsolójával: minden képszakaszt író művelet ezt hívja (#992).
pub(crate) fn kepeket_erint(mappa: &Path, nevek: &[String]) {
    let kapcsolo = std::env::var("PICASAPY_TOUCH_PHOTO_MTIME").ok();
    erint(mappa, nevek, bekapcsolva(kapcsolo.as_deref()));
}

fn idot_frissit(ut: &Path) -> io::Result<()> {
    let most = SystemTime::now();
    let elore = std::fs::metadata(ut)?
        .modified()?
        .checked_add(ELORE_LEPES)
        .unwrap_or(most);
    // csak a módosítási idő: az utolsó elérés a helyén marad
    idohoz_megnyit(ut)?.set_times(FileTimes::new().set_modified(most.max(elore)))
}

/// Windowson az időbélyeghez attribútumírási jog kell; írásvédett fájlon is megy.
#[cfg(windows)]
fn idohoz_megnyit(ut: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_WRITE_ATTRIBUTES: u32 = 0x0100;
    File::options().access_mode(FILE_WRITE_ATTRIBUTES).open(ut)
}

#[cfg(not(windows))]
fn idohoz_megnyit(ut: &Path) -> io::Result<File> {
    File::open(ut)
}

#[cfg(test)]
mod tesztek {
    use std::fs::{File, FileTimes};
    use std::path::Path;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use super::super::IndexeltAdat;

    fn masodperc(mp: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(mp)
    }

    fn kep(mappa: &Path, nev: &str, mtime: SystemTime) -> std::io::Result<()> {
        let ut = mappa.join(nev);
        std::fs::write(&ut, b"tartalom")?;
        let idok = FileTimes::new()
            .set_modified(mtime)
            .set_accessed(masodperc(1_000_000_000));
        File::options().write(true).open(ut)?.set_times(idok)
    }

    /// A módosítás és az utolsó elérés ideje.
    fn idok(mappa: &Path, nev: &str) -> std::io::Result<(SystemTime, SystemTime)> {
        let meta = std::fs::metadata(mappa.join(nev))?;
        Ok((meta.modified()?, meta.accessed()?))
    }

    #[test]
    fn csak_a_megvaltozott_sorrendu_kep_ideje_frissul() -> Result<(), String> {
        let h = |hiba: std::io::Error| hiba.to_string();
        let mappa = super::super::tesztek::ideiglenes_mappa("erintes")?;
        let (regi, jovo) = (masodperc(1_000_000_000), masodperc(4_000_000_000));
        kep(&mappa, "a.jpg", regi).map_err(h)?;
        kep(&mappa, "b.jpg", regi).map_err(h)?;
        kep(&mappa, "c.jpg", jovo).map_err(h)?;
        std::fs::write(mappa.join(".picasa.ini"), "[a.jpg]\npriority=1.0\n").map_err(h)?;
        // a d.jpg az indexben még szerepel, a lemezen már nincs
        let sorok: Vec<_> = ["a.jpg", "b.jpg", "c.jpg", "d.jpg"]
            .iter()
            .map(|nev| IndexeltAdat {
                ut: mappa.join(nev),
                felveteli_datum: None,
                befagyasztott_ido_ns: 0,
                atlagos_szin: None,
                meret: 8,
                mtime_ns: 0,
            })
            .collect();
        let elotte = SystemTime::now();
        assert!(super::super::rendezes_es_iras_erintessel(
            &mappa, "name", &sorok, true
        )?);
        let (a, b, c) = (
            idok(&mappa, "a.jpg").map_err(h)?,
            idok(&mappa, "b.jpg").map_err(h)?,
            idok(&mappa, "c.jpg").map_err(h)?,
        );
        assert_eq!(a.0, regi, "a helye nem változott, nem kell érinteni");
        assert!(b.0 >= elotte, "a megváltozott kép ideje a mostani");
        assert_eq!(c.0, jovo + Duration::from_secs(1), "az idő nem megy vissza");
        assert_eq!((b.1, c.1), (regi, regi), "az utolsó elérés marad");
        assert!(
            !mappa.join("d.jpg").exists(),
            "az érintés nem hoz létre fájlt"
        );
        assert_eq!(std::fs::read(mappa.join("b.jpg")).map_err(h)?, b"tartalom");
        // ugyanaz a rendezés másodszor semmit nem változtat, a képek ideje marad
        assert!(super::super::rendezes_es_iras_erintessel(
            &mappa, "name", &sorok, true
        )?);
        assert_eq!(idok(&mappa, "b.jpg").map_err(h)?.0, b.0);
        Ok(())
    }

    #[test]
    fn a_picasapy_kapcsolo_erteke_parametertol_fugg_es_nem_irja_a_kornyezetet() -> Result<(), String>
    {
        assert!(super::bekapcsolva(None), "hiányzó kapcsoló: bekapcsolva");
        for igaz in ["1", "", "ismeretlen", "be"] {
            assert!(super::bekapcsolva(Some(igaz)), "{igaz:?}");
        }
        for hamis in ["0", "false", "no", " OFF ", "nem", "Ki"] {
            assert!(!super::bekapcsolva(Some(hamis)), "{hamis:?}");
        }

        let h = |hiba: std::io::Error| hiba.to_string();
        let regi = masodperc(1_000_000_000);
        for erintse in [false, true] {
            let mappa = super::super::tesztek::ideiglenes_mappa(if erintse {
                "erintes-be"
            } else {
                "erintes-ki"
            })?;
            kep(&mappa, "a.jpg", regi).map_err(h)?;
            kep(&mappa, "b.jpg", regi).map_err(h)?;
            std::fs::write(
                mappa.join(".picasa.ini"),
                "[a.jpg]\npriority=2.0\n[b.jpg]\npriority=1.0\n",
            )
            .map_err(h)?;
            let sorok: Vec<_> = ["a.jpg", "b.jpg"]
                .iter()
                .map(|nev| IndexeltAdat {
                    ut: mappa.join(nev),
                    felveteli_datum: None,
                    befagyasztott_ido_ns: 0,
                    atlagos_szin: None,
                    meret: 8,
                    mtime_ns: 0,
                })
                .collect();

            assert!(super::super::rendezes_es_iras_erintessel(
                &mappa, "name", &sorok, erintse
            )?);
            let (a, b) = (
                idok(&mappa, "a.jpg").map_err(h)?.0,
                idok(&mappa, "b.jpg").map_err(h)?.0,
            );
            if erintse {
                assert!(
                    a > regi && b > regi,
                    "bekapcsolva mindkét változott kép frissül"
                );
            } else {
                assert_eq!(
                    (a, b),
                    (regi, regi),
                    "kikapcsolva egyik kép ideje sem változik"
                );
            }
            let ini = std::fs::read_to_string(mappa.join(".picasa.ini")).map_err(h)?;
            assert!(ini.contains("[a.jpg]\npriority=1.0"), "{ini:?}");
            assert!(ini.contains("[b.jpg]\npriority=2.0"), "{ini:?}");
        }
        Ok(())
    }

    /// A kapcsolót a rendezés a folyamat környezetéből olvassa: a próba saját magát indítja újra vele.
    #[test]
    fn a_kornyezeti_valtozo_a_futo_programban_is_tilt() -> Result<(), String> {
        const KULCS: &str = "PICARUST_935_KAPCSOLO_MAPPA";
        const JEL: &str = ".lefutott";
        let h = |hiba: std::io::Error| hiba.to_string();
        let regi = masodperc(1_000_000_000);
        if let Some(mappa) = std::env::var_os(KULCS).map(std::path::PathBuf::from) {
            let sorok = [IndexeltAdat {
                ut: mappa.join("a.jpg"),
                felveteli_datum: None,
                befagyasztott_ido_ns: 0,
                atlagos_szin: None,
                meret: 8,
                mtime_ns: 0,
            }];
            assert!(super::super::rendezes_es_iras(&mappa, "name", &sorok)?);
            return std::fs::write(mappa.join(JEL), b"").map_err(h);
        }
        for (ertek, valtozik) in [("0", false), ("1", true)] {
            let mappa = super::super::tesztek::ideiglenes_mappa(&format!("kapcsolo-{ertek}"))?;
            kep(&mappa, "a.jpg", regi).map_err(h)?;
            let program = std::env::current_exe().map_err(h)?;
            let allapot = std::process::Command::new(program)
                .env(KULCS, &mappa)
                .env("PICASAPY_TOUCH_PHOTO_MTIME", ertek)
                .args([
                    "--exact",
                    "felulet::mappa_rendezes_felulet::erintes::tesztek::a_kornyezeti_valtozo_a_futo_programban_is_tilt",
                ])
                .status()
                .map_err(h)?;
            assert!(allapot.success(), "{ertek}: {allapot}");
            assert!(mappa.join(JEL).is_file(), "{ertek}: a próba nem futott le");
            let ido = idok(&mappa, "a.jpg").map_err(h)?.0;
            assert_eq!(ido != regi, valtozik, "{ertek}");
        }
        Ok(())
    }
}
