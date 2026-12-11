use std::path::Path;

use super::ut_repr;

/// A várt szövegek a PicasaPy Python 3.12 `repr` futtatásából valók.
#[test]
fn pmp_450_a_repr_a_python_idezojelet_es_escape_jeleit_hasznalja() {
    for (ut, vart) in [
        ("/mnt/kepek", r#"'/mnt/kepek'"#),
        ("/mnt/Anna's", r#""/mnt/Anna's""#),
        (r#"/mnt/"x""#, r#"'/mnt/"x"'"#),
        (r#"/mnt/'a' "b""#, r#"'/mnt/\'a\' "b"'"#),
        (r"C:\Kepek", r"'C:\\Kepek'"),
        ("a\nb\rc\td", r"'a\nb\rc\td'"),
        ("a\0b\u{1f}c\u{7f}d", r"'a\x00b\x1fc\x7fd'"),
        ("a\u{85}b\u{a0}c\u{ad}d", r"'a\x85b\xa0c\xadd'"),
        ("e\u{301} \u{e9} \u{1f600}", "'e\u{301} \u{e9} \u{1f600}'"),
        // a kombináló jel (macOS NFD-ékezet), az emoji és a nulla szélességű összekötő
        ("\u{301}", "'\u{301}'"),
        (
            "Ke\u{301}pek \u{2764}\u{fe0f} \u{34f}\u{115f}\u{3164}\u{9be}\u{ff9e}",
            "'Ke\u{301}pek \u{2764}\u{fe0f} \u{34f}\u{115f}\u{3164}\u{9be}\u{ff9e}'",
        ),
        ("\u{2764}\u{200d}\u{1f525}", "'\u{2764}\\u200d\u{1f525}'"),
        ("\u{f0000}\u{200c}", r"'\U000f0000\u200c'"),
        (
            "\u{200b}\u{2028}\u{2029}\u{3000}\u{e000}\u{feff}",
            r"'\u200b\u2028\u2029\u3000\ue000\ufeff'",
        ),
        (
            "\u{fdd0}\u{ffff}\u{e0001}\u{10ffff}",
            r"'\ufdd0\uffff\U000e0001\U0010ffff'",
        ),
        (
            "\u{61c}\u{180e}\u{2007}\u{202f}\u{205f}\u{2060}",
            r"'\u061c\u180e\u2007\u202f\u205f\u2060'",
        ),
    ] {
        assert_eq!(ut_repr(Path::new(ut)), vart, "{ut:?}");
    }
}

/// A nem UTF-8 bájtot a Python `surrogateescape` helyettesítőként írja ki.
#[cfg(unix)]
#[test]
fn pmp_450_a_repr_a_nem_utf8_bajtot_helyettesitokent_irja() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let ut = Path::new(OsStr::from_bytes(b"bad\xff\x80"));

    assert_eq!(ut_repr(ut), r"'bad\udcff\udc80'");
}
