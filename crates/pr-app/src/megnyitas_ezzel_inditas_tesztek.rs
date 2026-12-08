//! A valódi programindító tesztjei (#332). Csak a rendszer `sh` programja indul el.

use super::ValodiIndito;
use crate::megnyitas_ezzel::Parancs;
use crate::megnyitas_ezzel_felulet::Indito;

#[test]
fn a_nem_letezo_program_inditasa_hibat_ad() {
    for uj_munkamenet in [true, false] {
        let parancs = Parancs {
            argv: vec!["picarust-nincs-ilyen-program".into()],
            uj_munkamenet,
        };
        assert!(ValodiIndito.indit(&parancs).is_err());
    }
    let ures = Parancs {
        argv: Vec::new(),
        uj_munkamenet: true,
    };
    assert!(ValodiIndito.indit(&ures).is_err());
}

/// A gyerek folyamat a saját azonosítóját, csoportját és három csatornáját írja a fájlba.
#[cfg(target_os = "linux")]
fn gyerek_adatai(uj_munkamenet: bool) -> Result<Vec<String>, String> {
    use std::time::{Duration, Instant};

    use crate::megnyitas_ezzel_felulet::probamappa::Probamappa;

    const SZKRIPT: &str = "read -r pid nev allapot szulo csoport maradek < /proc/$$/stat\n\
        be=$(readlink /proc/$$/fd/0); ki=$(readlink /proc/$$/fd/1); hiba=$(readlink /proc/$$/fd/2)\n\
        printf '%s\\n%s\\n%s\\n%s\\n%s\\n' \"$pid\" \"$csoport\" \"$be\" \"$ki\" \"$hiba\" > \"$0.reszlet\"\n\
        mv \"$0.reszlet\" \"$0\"";
    let mappa = Probamappa::uj("indito")?;
    let fajl = mappa.ut().join("kimenet");
    let parancs = Parancs {
        argv: vec![
            "sh".into(),
            "-c".into(),
            SZKRIPT.into(),
            fajl.clone().into_os_string(),
        ],
        uj_munkamenet,
    };
    ValodiIndito
        .indit(&parancs)
        .map_err(|hiba| hiba.to_string())?;
    let kezdet = Instant::now();
    while !fajl.is_file() {
        if kezdet.elapsed() > Duration::from_secs(10) {
            return Err("a gyerek folyamat nem írta meg a fájlt".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let szoveg = std::fs::read_to_string(&fajl).map_err(|hiba| hiba.to_string())?;
    Ok(szoveg.lines().map(str::to_owned).collect())
}

#[cfg(target_os = "linux")]
#[test]
fn a_program_sajat_csoportban_indul_es_a_csatornai_a_semmibe_mennek() -> Result<(), String> {
    let adat = gyerek_adatai(true)?;
    assert_eq!(adat.len(), 5, "{adat:?}");
    assert_eq!(
        adat[0], adat[1],
        "a program a saját folyamatcsoportja vezetője"
    );
    assert_eq!(adat[2..], ["/dev/null", "/dev/null", "/dev/null"]);
    // a héj párbeszédénél (nincs új munkamenet) a program a mi csoportunkban marad
    let marad = gyerek_adatai(false)?;
    assert_ne!(marad[0], marad[1]);
    Ok(())
}
