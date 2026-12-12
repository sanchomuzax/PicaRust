//! A regisztrációs adatbázis lekérdezésének platformfüggetlen tesztjei (#395): a PowerShell
//! szkript összeállítása és kódolása. A valódi lekérdezést a windowsos CI-láb próbálja
//! (`megnyitas_ezzel_windows_tesztek.rs`).

use super::{kodolt, ps_szoveg, szkript};

#[test]
fn a_kodolas_az_utf16_little_endian_bajtok_base64_alakja() {
    // a PowerShell `-EncodedCommand` kapcsolójának formátuma
    assert_eq!(kodolt(""), "");
    assert_eq!(kodolt("a"), "YQA=");
    assert_eq!(kodolt("ab"), "YQBiAA==");
    assert_eq!(kodolt("abc"), "YQBiAGMA");
    // az ékezetes betű: U+00E9 -> E9 00
    assert_eq!(kodolt("é"), "6QA=");
    // a kiegészítő síkú jel helyettesítő párral: U+1F600 -> 3D D8 00 DE
    assert_eq!(kodolt("\u{1F600}"), "PdgA3g==");
}

#[test]
fn az_egyidezojeles_szoveg_minden_idezojel_valtozatot_megkettoz() {
    assert_eq!(ps_szoveg("abc"), "'abc'");
    assert_eq!(ps_szoveg("it's"), "'it''s'");
    // a PowerShell ezeket is idézőjelnek veszi
    assert_eq!(
        ps_szoveg("\u{2018}\u{2019}\u{201A}\u{201B}"),
        "'\u{2018}\u{2018}\u{2019}\u{2019}\u{201A}\u{201A}\u{201B}\u{201B}'"
    );
    assert_eq!(ps_szoveg(r"C:\Képek\a b"), r"'C:\Képek\a b'");
}

#[test]
fn a_szkript_a_kiterjesztest_es_a_heji_forrasokat_tartalmazza() {
    let szoveg = szkript(".jpg").unwrap_or_default();
    assert!(szoveg.contains("$ext = '.jpg'"), "{szoveg}");
    for resz in [
        r"Explorer\FileExts\",
        r"\OpenWithList",
        r"\OpenWithProgids",
        r"HKCR\Applications\",
        r"\shell\open\command",
        "OpenStandardOutput",
    ] {
        assert!(szoveg.contains(resz), "{resz}: {szoveg}");
    }
}

#[test]
fn a_szkriptbe_csak_veszelytelen_kiterjesztes_kerul() {
    assert!(szkript(".tar-gz_1+2").is_some());
    assert!(szkript(".fénykép").is_some());
    for rossz in [
        "",
        ".",
        "jpg",
        ".a'b",
        ".a\u{2019}b",
        ".jpg; calc",
        ".a b",
        ".a\\b",
        ".a\"b",
        ".a\nb",
        ".a$b",
        ".a`b",
        &format!(".{}", "x".repeat(41)),
    ] {
        assert_eq!(szkript(rossz), None, "{rossz:?}");
    }
}
