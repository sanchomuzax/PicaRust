//! Az 1970 előtti módosítási idő a bejárásban előjeles, mint a PicasaPy `st_mtime_ns` értéke.

use std::fs::{self, File, FileTimes};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use pr_scan::{fa_beolvas, fa_beolvas_hibaval, kulonbseg, Mappa};

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?;
        let ut = munkafa
            .join(".tmp")
            .join(format!("picarust-regi-ido-{nev}-{}", std::process::id()));
        if ut.exists() {
            fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        }
        fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Deref for TesztMappa {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A fájlt a Unix-korszak elé keltezi a megadott távolsággal.
fn korszak_ele(fajl: &Path, tavolsag: Duration) -> Result<(), String> {
    File::options()
        .write(true)
        .open(fajl)
        .and_then(|fajl| fajl.set_times(FileTimes::new().set_modified(UNIX_EPOCH - tavolsag)))
        .map_err(|hiba| hiba.to_string())
}

fn idok(mappak: &[Mappa]) -> Vec<String> {
    mappak
        .iter()
        .flat_map(|mappa| &mappa.fotok)
        .map(|foto| foto.mtime_ns.to_string())
        .collect()
}

#[test]
fn mindket_bejaras_elojelesen_adja_az_unix_korszak_elotti_idot() -> Result<(), String> {
    let gy = TesztMappa::uj("elojeles")?;
    for (nev, tavolsag) in [
        ("a.jpg", Duration::from_secs(2)),
        ("b.jpg", Duration::from_millis(1500)),
    ] {
        fs::write(gy.join(nev), b"kep").map_err(|hiba| hiba.to_string())?;
        korszak_ele(&gy.join(nev), tavolsag)?;
    }
    let vart = ["-2000000000", "-1500000000"];

    assert_eq!(idok(&fa_beolvas(&gy)), vart);
    assert_eq!(idok(&fa_beolvas_hibaval(&gy).mappak), vart);
    Ok(())
}

#[test]
fn a_kulonbseg_eszreveszi_a_korszak_elotti_modositast() -> Result<(), String> {
    let gy = TesztMappa::uj("valtozas")?;
    let foto = gy.join("a.jpg");
    fs::write(&foto, b"kep").map_err(|hiba| hiba.to_string())?;
    korszak_ele(&foto, Duration::from_secs(10))?;
    let regi = fa_beolvas(&gy);
    korszak_ele(&foto, Duration::from_secs(9))?;

    let valtozasok = kulonbseg(&regi, &fa_beolvas(&gy));

    assert_eq!(valtozasok.modosult_kepek, [foto]);
    Ok(())
}
