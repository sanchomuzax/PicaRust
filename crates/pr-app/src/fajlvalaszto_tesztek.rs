//! A fájlválasztó parancsai és a kimenet értelmezése, folyamat indítása nélkül.

use super::*;

const WINDOWSOS_SZURO: FajlSzuro = FajlSzuro {
    cim: "Hangfájlok",
    nev: "Zenei fájlok (*.mp3, *.wma)",
    kiterjesztesek: ["mp3", "wma"],
};

#[test]
fn a_zene_szuroje_a_picasapy_cime_es_a_platform_formatumai() {
    let szuro = zene_szuro();
    assert_eq!(szuro.cim, "Hangfájlok");
    let [elso, masodik] = szuro.kiterjesztesek;
    assert_eq!(szuro.nev, format!("Zenei fájlok (*.{elso}, *.{masodik})"));
    assert_eq!(masodik, if cfg!(windows) { "wma" } else { "m4a" });
}

#[test]
fn a_windows_parancs_cimet_szurot_es_utf8_kimenetet_ad() {
    let parancs = windows_parancs(&WINDOWSOS_SZURO);
    for resz in [
        "Add-Type -AssemblyName System.Windows.Forms",
        "System.Windows.Forms.OpenFileDialog",
        "$d.Title='Hangfájlok'",
        "$d.Filter='Zenei fájlok (*.mp3, *.wma)|*.mp3;*.wma'",
        "$d.FileName",
        // ékezetes útvonal csak UTF-8 kimenettel érkezik épen
        "[Console]::OutputEncoding",
        "UTF8Encoding",
    ] {
        assert!(parancs.contains(resz), "hiányzik: {resz}\n{parancs}");
    }
    assert!(!parancs.contains('"'), "{parancs}");
}

#[test]
fn a_windows_parancsban_az_aposztrof_meg_van_kettozve() {
    let szuro = FajlSzuro {
        cim: "Anna's",
        ..WINDOWSOS_SZURO
    };
    assert!(windows_parancs(&szuro).contains("$d.Title='Anna''s'"));
}

#[test]
fn a_zenity_szuroje_nagybetus_kiterjesztest_is_mutat() {
    let szuro = FajlSzuro {
        nev: "Zenei fájlok (*.mp3, *.m4a)",
        kiterjesztesek: ["mp3", "m4a"],
        ..WINDOWSOS_SZURO
    };
    assert_eq!(
        zenity_ervek(&szuro),
        [
            "--file-selection",
            "--title",
            "Hangfájlok",
            "--file-filter",
            "Zenei fájlok (*.mp3, *.m4a) | *.[mM][pP]3 *.[mM]4[aA]",
        ]
    );
    assert_eq!(
        kdialog_ervek(&szuro),
        [
            "--getopenfilename",
            ".",
            "*.mp3 *.m4a|Zenei fájlok (*.mp3, *.m4a)",
            "--title",
            "Hangfájlok",
        ]
    );
}

#[test]
fn a_kimenetbol_a_valasztas_a_megse_es_a_hiba_kulonvalik() {
    let valasztas = |ki: &str| kimenetbol(Some(0), ki.as_bytes(), b"");
    assert_eq!(
        valasztas("/zene/Ünnepi dal.mp3\n"),
        Ok(Some(PathBuf::from("/zene/Ünnepi dal.mp3")))
    );
    assert_eq!(
        valasztas("\u{feff}C:\\zene\\dal.wma\r\n"),
        Ok(Some(PathBuf::from("C:\\zene\\dal.wma")))
    );
    // a szóköz a fájlnév része
    assert_eq!(
        valasztas("/zene/ a \n"),
        Ok(Some(PathBuf::from("/zene/ a ")))
    );
    assert_eq!(valasztas(""), Ok(None));
    assert_eq!(kimenetbol(Some(1), b"", b"Gtk-WARNING"), Ok(None));
    assert_eq!(
        kimenetbol(Some(2), b"", b"elso sor\nnincs WinForms\n"),
        Err("nincs WinForms".to_owned())
    );
    assert_eq!(
        kimenetbol(Some(255), b"", b""),
        Err("kilépési kód: 255".to_owned())
    );
    assert_eq!(
        kimenetbol(None, b"", b""),
        Err("a választó megszakadt".to_owned())
    );
}
