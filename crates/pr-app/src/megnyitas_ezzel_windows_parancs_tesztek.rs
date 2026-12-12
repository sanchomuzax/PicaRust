//! A Windows megnyitó parancsok értelmezésének tesztjei (#395). A bemenetek rögzített, a
//! regisztrációs adatbázisban szokásos parancssorok; a tesztek minden rendszeren futnak.

use std::ffi::OsString;
use std::path::Path;

use super::{parancs_argumentumai, program_es_argumentumok};
use crate::megnyitas_ezzel::Hiba;

const KEP: &str = r"C:\Képek\nyári kép.jpg";

fn argv(szavak: &[&str]) -> Vec<OsString> {
    szavak.iter().map(OsString::from).collect()
}

fn kapott(parancs: &str) -> Result<Vec<OsString>, Hiba> {
    parancs_argumentumai(parancs, Path::new(KEP))
}

#[test]
fn az_idezett_program_es_az_idezett_kep_egy_egy_argumentum() {
    assert_eq!(
        kapott(r#""C:\Program Files\Paint\paint.exe" "%1""#),
        Ok(argv(&[r"C:\Program Files\Paint\paint.exe", KEP]))
    );
}

#[test]
fn az_idezojel_nelkuli_kep_helyorzo_is_egy_argumentum_marad() {
    assert_eq!(
        kapott(r"C:\Windows\system32\mspaint.exe %1"),
        Ok(argv(&[r"C:\Windows\system32\mspaint.exe", KEP]))
    );
}

#[test]
fn az_idezojel_nelkuli_szokozos_programutat_a_kiterjesztes_zarja() {
    assert_eq!(
        kapott(r"C:\Program Files\Viewer\view.exe /open %1"),
        Ok(argv(&[r"C:\Program Files\Viewer\view.exe", "/open", KEP]))
    );
    assert_eq!(
        kapott(r"C:\Program Files\Régi\futtat.BAT %1"),
        Ok(argv(&[r"C:\Program Files\Régi\futtat.BAT", KEP]))
    );
}

#[test]
fn a_kiterjesztes_nelkuli_programot_az_elso_szokoz_zarja() {
    assert_eq!(kapott("notepad %1"), Ok(argv(&["notepad", KEP])));
}

#[test]
fn minden_a_kepet_jelolo_helyorzo_a_kep_utja() {
    for helyorzo in ["%1", "%0", "%l", "%L", "%*"] {
        assert_eq!(
            kapott(&format!(r#""C:\x\y.exe" "{helyorzo}""#)),
            Ok(argv(&[r"C:\x\y.exe", KEP])),
            "{helyorzo}"
        );
    }
}

#[test]
fn a_helyorzo_egy_nagyobb_argumentum_belsejeben_is_behelyettesul() {
    assert_eq!(
        kapott(r#""C:\x\y.exe" /file:"%1" --uj"#),
        Ok(argv(&[r"C:\x\y.exe", &format!("/file:{KEP}"), "--uj"]))
    );
}

#[test]
fn a_tobbi_parameter_helyorzoja_ures_es_elmarad() {
    assert_eq!(
        kapott(r#""C:\x\y.exe" "%1" %2 "%3""#),
        Ok(argv(&[r"C:\x\y.exe", KEP]))
    );
}

#[test]
fn a_rundll32_parancs_a_dll_belepot_kulon_argumentumkent_kapja() {
    assert_eq!(
        kapott(r"rundll32.exe C:\Windows\System32\shimgvw.dll,ImageView_Fullscreen %1"),
        Ok(argv(&[
            "rundll32.exe",
            r"C:\Windows\System32\shimgvw.dll,ImageView_Fullscreen",
            KEP
        ]))
    );
}

#[test]
fn helyorzo_nelkul_a_kep_a_vegere_kerul() {
    assert_eq!(
        kapott(r#""C:\x\y.exe" /open"#),
        Ok(argv(&[r"C:\x\y.exe", "/open", KEP]))
    );
    assert_eq!(kapott(r#""C:\x\y.exe""#), Ok(argv(&[r"C:\x\y.exe", KEP])));
}

#[test]
fn a_tobbszoros_elvalasztot_egynek_veszi_az_ures_idezett_argumentumot_megtartja() {
    assert_eq!(
        kapott("\"C:\\x\\y.exe\"  \t /a   \"\"  \"%1\""),
        Ok(argv(&[r"C:\x\y.exe", "/a", "", KEP]))
    );
}

#[test]
fn a_hibas_parancsokbol_nem_lesz_argumentumlista() {
    for parancs in [
        "",
        "   ",
        r#""C:\x\y.exe" "%1"#,
        r#""C:\x\y.exe"#,
        "%1",
        r#""%1""#,
        r#""" %1"#,
    ] {
        assert_eq!(kapott(parancs), Err(Hiba::HibasParancs), "{parancs:?}");
    }
}

#[test]
fn a_kep_maga_nem_indulhat_programkent() {
    let ut = Path::new(KEP);
    assert_eq!(
        parancs_argumentumai(&format!("\"{KEP}\""), ut),
        Err(Hiba::HibasParancs)
    );
}

#[test]
fn a_program_es_az_argumentumsor_szetvalasztasa() {
    assert_eq!(
        program_es_argumentumok(r#"  "C:\a b\c.exe" "%1""#),
        Some((r"C:\a b\c.exe", r#" "%1""#))
    );
    assert_eq!(
        program_es_argumentumok(r"C:\a b\c.exe %1"),
        Some((r"C:\a b\c.exe", " %1"))
    );
    assert_eq!(program_es_argumentumok("notepad"), Some(("notepad", "")));
    assert_eq!(program_es_argumentumok(""), None);
    assert_eq!(program_es_argumentumok(r#""lezaratlan"#), None);
}

#[test]
fn a_kiterjesztes_csak_szohatarnal_zar() {
    // a `.exeption` mappa nevét nem zárja le az `.exe`
    assert_eq!(
        program_es_argumentumok(r"C:\x.exeption\y.exe %1"),
        Some((r"C:\x.exeption\y.exe", " %1"))
    );
}
