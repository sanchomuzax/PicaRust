//! Az ini írása utáni képfájl-érintés (#935), ahogy a PicasaPy `update_document`
//! alapértéke (`ini/photo_touch.py`): a megváltozott szakaszú, létező képek
//! módosítási ideje frissül, a tartalom és az utolsó elérés nem.

use std::fs::{File, FileTimes};
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// Jövőbeli módosítási időből ennyit lépünk előre: visszafelé nem mehet.
const ELORE_LEPES: Duration = Duration::from_secs(1);

/// A felsorolt, létező képek módosítási idejét frissíti. Hibánál csak naplóz: a mentett
/// sorrend attól érvényes.
pub(super) fn erint(mappa: &Path, nevek: &[String]) {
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

    use super::super::{rendezes_es_iras, IndexeltAdat};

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
        assert!(rendezes_es_iras(&mappa, "name", &sorok)?);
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
        assert!(rendezes_es_iras(&mappa, "name", &sorok)?);
        assert_eq!(idok(&mappa, "b.jpg").map_err(h)?.0, b.0);
        Ok(())
    }
}
