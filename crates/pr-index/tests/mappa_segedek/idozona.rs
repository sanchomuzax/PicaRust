//! Rögzített időzónájú próba. A számított mappadátum helyi idő (mint a PicasaPy-ban), ezért az
//! elvárt érték csak ismert időzónában rögzíthető.

use std::process::Command;

const JELZO: &str = "PICARUST_TESZT_IDOZONA";

/// A `teszt` nevű próbát olyan gyerekfolyamatban futtatja, ahol a `TZ` értéke `idozona`. A
/// POSIX-alakú, rögzített eltolású érték nem igényel időzóna-adatbázist, és Windowson is érvényes.
pub fn rogzitett_idozonaban(
    teszt: &str,
    idozona: &str,
    proba: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if std::env::var(JELZO).is_ok_and(|ertek| ertek == idozona) {
        return proba();
    }
    let program = std::env::current_exe().map_err(|hiba| hiba.to_string())?;
    let kimenet = Command::new(program)
        .args([teszt, "--exact", "--test-threads=1"])
        .env("TZ", idozona)
        .env(JELZO, idozona)
        .output()
        .map_err(|hiba| hiba.to_string())?;
    let naplo = String::from_utf8_lossy(&kimenet.stdout);
    // az elírt tesztnév nulla futott próbával is sikeres kilépést adna
    if !kimenet.status.success() || !naplo.contains("test result: ok. 1 passed") {
        return Err(format!(
            "a(z) {teszt} próba a(z) {idozona} időzónában elbukott:\n{naplo}\n{}",
            String::from_utf8_lossy(&kimenet.stderr)
        ));
    }
    Ok(())
}
