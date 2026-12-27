//! A szerkesztés-napló próbái: a PicasaPy fájlformátuma, a veszteség szabálya, a visszaírás.

use std::time::{SystemTime, UNIX_EPOCH};

use super::*;

const IDO: &str = "2026-01-02T03:04:05+00:00";

/// A próba mappája a munkafa `.tmp/` alatt; a végén törlődik.
struct TesztMappa(PathBuf);

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn mappaban(nev: &str) -> Result<(TesztMappa, PathBuf), String> {
    let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    let ido = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|h| h.to_string())?
        .as_nanos();
    let ut = munkafa
        .join(".tmp")
        .join(format!("pr-index-{nev}-{}-{ido}", std::process::id()));
    std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
    let alap = TesztMappa(ut);
    let foto = alap.0.join("kep.jpg");
    std::fs::write(&foto, b"kep").map_err(|h| h.to_string())?;
    Ok((alap, foto))
}

#[test]
fn a_hozzafuzes_es_az_atrendezes_nem_veszteseg_931() {
    assert!(!elveszett("bw=1;sepia=1;", "sepia=1;bw=1;"));
    assert!(!elveszett("bw=1;", "BW=1;warm=1;"));
    assert!(elveszett("bw=1;sepia=1;", "bw=1;"));
    assert!(elveszett("fill=1,0.5;", "fill=1,0.2;"));
}

#[test]
fn a_naplo_a_picasapy_alakjaban_keszul_es_az_ures_lanc_torli_931() -> Result<(), String> {
    let (alap, foto) = mappaban("931-naplo")?;
    let naplo = alap.0.join("adat").join("edit-journal.json");
    let ini = alap.0.join(".picasa.ini");
    std::fs::write(&ini, "[kep.jpg]\r\nfilters=bw=1;\r\n").map_err(|h| h.to_string())?;
    rogzit_lemezrol(&naplo, &foto, IDO).map_err(|h| h.to_string())?;
    let szoveg = std::fs::read_to_string(&naplo).map_err(|h| h.to_string())?;
    let sorok: Vec<&str> = szoveg.lines().collect();
    assert_eq!(sorok[2], "  \"chain\": \"bw=1;\",", "{szoveg}");
    assert_eq!(sorok[3], format!("  \"saved_at\": \"{IDO}\""), "{szoveg}");

    let mappak: HashSet<PathBuf> = [alap.0.clone()].into_iter().collect();
    assert!(elveszettek(&naplo, &mappak).is_empty());
    std::fs::write(&ini, "[kep.jpg]\r\nrotate=rotate(0)\r\n").map_err(|h| h.to_string())?;
    let talalt = elveszettek(&naplo, &mappak);
    assert_eq!(talalt.len(), 1);
    assert!(elveszettek(&naplo, &HashSet::new()).is_empty(), "más mappa");

    visszaallit(&talalt[0]).map_err(|h| h.to_string())?;
    let vissza = std::fs::read_to_string(&ini).map_err(|h| h.to_string())?;
    assert!(vissza.lines().any(|sor| sor == "filters=bw=1;"), "{vissza}");
    assert!(
        vissza.lines().any(|sor| sor == "rotate=rotate(0)"),
        "{vissza}"
    );

    // a külső felülírás után a kiírt lánc naplózása nem a lemez üres láncát veszi át
    std::fs::write(&ini, "[kep.jpg]\r\nrotate=rotate(0)\r\n").map_err(|h| h.to_string())?;
    rogzit(&naplo, &foto, "bw=1;", IDO).map_err(|h| h.to_string())?;
    assert_eq!(elveszettek(&naplo, &mappak).len(), 1);
    assert_eq!(naplozott_mappak(&naplo), mappak);

    // a felhasználó maga vonta vissza: a bejegyzés törlődik
    std::fs::write(&ini, "[kep.jpg]\r\n").map_err(|h| h.to_string())?;
    rogzit_lemezrol(&naplo, &foto, IDO).map_err(|h| h.to_string())?;
    assert!(elveszettek(&naplo, &mappak).is_empty());
    Ok(())
}

/// Egy köteg két mappa képeivel: a lánc a lemezről jön, a lánc nélküli kép kikerül a naplóból.
#[test]
fn a_koteg_egyszerre_naplozhato_944() -> Result<(), String> {
    let (alap, foto) = mappaban("944-koteg")?;
    let naplo = alap.0.join("adat").join("edit-journal.json");
    let masik = alap.0.join("masik").join("b.jpg");
    std::fs::create_dir_all(alap.0.join("masik")).map_err(|h| h.to_string())?;
    let ures = alap.0.join("ures.jpg");
    rogzit(&naplo, &ures, "sepia=1;", IDO).map_err(|h| h.to_string())?;
    std::fs::write(
        alap.0.join(".picasa.ini"),
        "[kep.jpg]\r\nfilters=bw=1;\r\n[ures.jpg]\r\nstar=yes\r\n",
    )
    .map_err(|h| h.to_string())?;
    std::fs::write(
        alap.0.join("masik").join(".picasa.ini"),
        "[b.jpg]\r\nfilters=warm=1;\r\n",
    )
    .map_err(|h| h.to_string())?;
    let fotok = [foto.clone(), ures.clone(), masik.clone()];
    rogzit_sok_lemezrol(&naplo, &fotok, IDO).map_err(|h| h.to_string())?;
    let lanc = |kep: &Path| bejegyzes(&naplo, kep).map(|b| b.lanc);
    assert_eq!(lanc(&foto).as_deref(), Some("bw=1;"));
    assert_eq!(lanc(&masik).as_deref(), Some("warm=1;"));
    assert_eq!(lanc(&ures), None);
    Ok(())
}

#[test]
fn a_serult_naplo_uresnek_szamit_931() -> Result<(), String> {
    let (alap, foto) = mappaban("931-serult")?;
    let naplo = alap.0.join("edit-journal.json");
    std::fs::write(&naplo, "{nem json").map_err(|h| h.to_string())?;
    let mappak: HashSet<PathBuf> = [alap.0.clone()].into_iter().collect();
    assert!(elveszettek(&naplo, &mappak).is_empty());
    std::fs::write(alap.0.join(".picasa.ini"), "[kep.jpg]\r\nfilters=bw=1;\r\n")
        .map_err(|h| h.to_string())?;
    rogzit_lemezrol(&naplo, &foto, IDO).map_err(|h| h.to_string())?;
    assert!(!betolt(&naplo).is_empty());
    Ok(())
}
