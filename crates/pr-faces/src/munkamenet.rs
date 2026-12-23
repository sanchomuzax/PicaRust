//! Az ONNX Runtime-munkamenet betöltése: a futtatókönyvtár kiválasztása (#704) és az érthető
//! hibák. A program a saját mappájába csomagolt `onnxruntime.dll`-t tölti be teljes úttal, hogy a
//! Windows rendszermappájának régebbi példánya ne kerülhessen elé.

use std::any::Any;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use ort::session::{builder::GraphOptimizationLevel, Session};

/// A kiadás által a program mellé tett futtatókönyvtár neve.
const SAJAT_KONYVTAR: &str = "onnxruntime.dll";

/// A program mappájába csomagolt könyvtár teljes útja, ha azt kell betölteni: a felhasználó nem
/// adott meg `ORT_DYLIB_PATH`-ot (az üres érték is ilyen, az `ort` is így veszi), és a fájl a
/// helyén van. Különben `None`, és az `ort` saját keresése dönt.
fn sajat_konyvtar(megadott: Option<&OsStr>, program_mappa: Option<&Path>) -> Option<PathBuf> {
    if megadott.is_some_and(|ertek| !ertek.is_empty()) {
        return None;
    }
    let ut = program_mappa?.join(SAJAT_KONYVTAR);
    ut.is_file().then_some(ut)
}

/// Egy szálon fut (a hívó szálán), így annak alacsony prioritása érvényes rá.
pub(crate) fn betolt(modell: &Path) -> Result<Session, String> {
    if !modell.is_file() {
        return Err(format!("nincs modellfájl: {}", modell.display()));
    }
    let megadott = std::env::var_os("ORT_DYLIB_PATH").filter(|ertek| !ertek.is_empty());
    let program = std::env::current_exe().ok();
    let sajat = sajat_konyvtar(
        megadott.as_deref(),
        program.as_deref().and_then(Path::parent),
    );
    let dll = sajat
        .as_deref()
        .map(Path::as_os_str)
        .or(megadott.as_deref())
        .map_or_else(
            || "az alapértelmezett hely".to_string(),
            |ut| ut.to_string_lossy().into_owned(),
        );
    if let Some(ut) = megadott.as_deref().map(Path::new) {
        if ut.components().count() > 1 && !ut.is_file() {
            return Err(ort_hiba(
                &dll,
                format!("a megadott DLL útvonal nem található: {dll}"),
            ));
        }
    }
    let betoltes = std::panic::catch_unwind(|| epit(modell, sajat.as_deref()));
    match betoltes {
        Ok(Ok(munkamenet)) => Ok(munkamenet),
        Ok(Err(hiba)) => Err(format!(
            "az ONNX Runtime munkamenet nem tölthető be: {hiba}"
        )),
        Err(hiba) => Err(ort_hiba(&dll, panik_szoveg(hiba.as_ref()))),
    }
}

/// A munkamenet építése. Hiányzó vagy rossz könyvtárnál az `ort` pánikol, ezt a hívó kapja el.
fn epit(modell: &Path, sajat: Option<&Path>) -> Result<Session, String> {
    kornyezetet_ad(sajat)?;
    Session::builder()
        .map_err(szoveg)?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(szoveg)?
        .with_intra_threads(1)
        .map_err(szoveg)?
        .commit_from_file(modell)
        .map_err(szoveg)
}

/// A környezet létrehozása: a megadott könyvtárral, ennek hiányában az `ort` saját keresésével.
/// Az első `ort` hívás előtt kell futnia. A Microsoft windowsos könyvtárának alapból bekapcsolt
/// telemetriája mindkét úton kikapcsol.
fn kornyezetet_ad(sajat: Option<&Path>) -> Result<(), String> {
    let epito = match sajat {
        Some(ut) => ort::init_from(
            ut.to_str()
                .ok_or_else(|| format!("a könyvtár útja nem Unicode: {}", ut.display()))?,
        ),
        None => ort::init(),
    };
    epito.with_telemetry(false).commit().map_err(szoveg)?;
    Ok(())
}

fn szoveg<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn panik_szoveg(hiba: &(dyn Any + Send)) -> &str {
    if let Some(szoveg) = hiba.downcast_ref::<String>() {
        szoveg.as_str()
    } else if let Some(szoveg) = hiba.downcast_ref::<&str>() {
        szoveg
    } else {
        "ismeretlen ONNX Runtime hiba"
    }
}

fn ort_hiba<E: std::fmt::Display>(dll: &str, hiba: E) -> String {
    format!(
        "az ONNX Runtime DLL nem tölthető be ({dll}); ellenőrizd az ORT_DYLIB_PATH beállítását: {hiba}"
    )
}

#[cfg(test)]
mod tesztek {
    use super::*;

    use std::fs;
    use std::process::Command;

    const KONYVTAR: &str = "onnxruntime.dll";

    /// Üres próbamappa a munkafa `.tmp` mappájában; a próba végén törlődik.
    struct Mappa(PathBuf);

    impl Mappa {
        fn uj(nev: &str) -> Result<Self, String> {
            let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .nth(2)
                .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
            let ut = gyoker
                .join(".tmp")
                .join(format!("pr-faces-{nev}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&ut);
            fs::create_dir_all(&ut).map_err(szoveg)?;
            Ok(Self(ut))
        }
    }

    impl Drop for Mappa {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_program_melletti_konyvtar_teljes_uttal_kerul_elo() -> Result<(), String> {
        let mappa = Mappa::uj("mellette")?;
        fs::write(mappa.0.join(KONYVTAR), b"x").map_err(szoveg)?;

        assert_eq!(
            sajat_konyvtar(None, Some(&mappa.0)),
            Some(mappa.0.join(KONYVTAR))
        );
        // az üres ORT_DYLIB_PATH nem megadás, az `ort` is így veszi
        assert_eq!(
            sajat_konyvtar(Some(OsStr::new("")), Some(&mappa.0)),
            Some(mappa.0.join(KONYVTAR))
        );
        Ok(())
    }

    #[test]
    fn a_felhasznalo_megadasa_elsobbseget_kap() -> Result<(), String> {
        let mappa = Mappa::uj("megadott")?;
        fs::write(mappa.0.join(KONYVTAR), b"x").map_err(szoveg)?;

        assert_eq!(
            sajat_konyvtar(Some(OsStr::new("sajat.dll")), Some(&mappa.0)),
            None
        );
        Ok(())
    }

    #[test]
    fn konyvtar_nelkul_az_ort_sajat_keresese_dont() -> Result<(), String> {
        let mappa = Mappa::uj("nincs")?;

        assert_eq!(sajat_konyvtar(None, Some(&mappa.0)), None);
        assert_eq!(sajat_konyvtar(None, None), None);
        // azonos nevű mappa nem könyvtár
        fs::create_dir_all(mappa.0.join(KONYVTAR)).map_err(szoveg)?;
        assert_eq!(sajat_konyvtar(None, Some(&mappa.0)), None);
        Ok(())
    }

    /// A próbaprogram másolata egy hibás `onnxruntime.dll` mellől indul: az `ort`-nak ezt a
    /// fájlt kell teljes úttal megnyitnia, nem a rendszer keresési útján talált példányt.
    #[test]
    fn a_betoltes_a_program_melletti_konyvtarat_nyitja_meg() -> Result<(), String> {
        const GYERMEK: &str = "PICARUST_PR_FACES_SAJAT_DLL_GYERMEK";
        const PROBA: &str =
            "munkamenet::tesztek::a_betoltes_a_program_melletti_konyvtarat_nyitja_meg";
        let binaris = std::env::current_exe().map_err(szoveg)?;
        if std::env::var_os(GYERMEK).is_some() {
            let mappa = binaris
                .parent()
                .ok_or_else(|| "a binárisnak nincs szülőmappája".to_string())?;
            let vart = format!("binary at `{}`", mappa.join(KONYVTAR).display());
            let hiba = match betolt(&mappa.join("modell.onnx")) {
                Ok(_) => return Err("a hibás könyvtárral sikerült a betöltés".to_string()),
                Err(hiba) => hiba,
            };
            return if hiba.contains(&vart) {
                Ok(())
            } else {
                Err(format!(
                    "nem a program melletti könyvtárat nyitotta meg: {hiba}"
                ))
            };
        }

        let mappa = Mappa::uj("gyermek")?;
        let nev = binaris
            .file_name()
            .ok_or_else(|| "a binárisnak nincs neve".to_string())?;
        let masolat = mappa.0.join(nev);
        // a kemény link nem ír futtatható fájlt, más fájlrendszeren másolunk
        if fs::hard_link(&binaris, &masolat).is_err() {
            fs::copy(&binaris, &masolat).map_err(szoveg)?;
        }
        fs::write(mappa.0.join(KONYVTAR), "nem érvényes dinamikus könyvtár").map_err(szoveg)?;
        fs::write(mappa.0.join("modell.onnx"), b"tesztmodell").map_err(szoveg)?;
        let eredmeny = Command::new(&masolat)
            .args(["--exact", PROBA, "--nocapture"])
            .env(GYERMEK, "1")
            .env_remove("ORT_DYLIB_PATH")
            .output()
            .map_err(szoveg)?;
        let kimenet = String::from_utf8_lossy(&eredmeny.stdout);
        if eredmeny.status.success() && kimenet.lines().any(|sor| sor == "running 1 test") {
            return Ok(());
        }
        Err(format!(
            "a gyermekpróba elbukott ({}): {kimenet}{}",
            eredmeny.status,
            String::from_utf8_lossy(&eredmeny.stderr)
        ))
    }
}
