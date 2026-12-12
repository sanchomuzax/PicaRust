//! A Windows regisztrációs adatbázis kivonatának értelmezési tesztjei (#395). A bemenet a
//! PowerShell-lekérdezés (`megnyitas_ezzel_regiszter_lekerdezes.rs`) kimenetének rögzített
//! mintája; a tesztek minden rendszeren futnak, a valódi lekérdezést a windowsos CI-láb próbálja.

use super::Regisztracio;
use crate::megnyitas_ezzel::Program;

const FILEEXTS: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts";

/// A kivonat sorai: `K` kulcs, `V` érték (név, adat), `S` alkulcs; tabulátorral tagolva.
fn kivonat(sorok: &[&str]) -> String {
    sorok
        .iter()
        .map(|sor| sor.replace("<>", "\t").replace("FILEEXTS", FILEEXTS))
        .collect::<Vec<_>>()
        .join("\n")
}

fn program(azonosito: &str, nev: &str, exec: &str) -> Program {
    Program {
        azonosito: azonosito.to_owned(),
        nev: nev.to_owned(),
        exec: exec.to_owned(),
    }
}

/// Egy JPEG-kiterjesztés regisztrációja mind a négy forrással.
fn jpg_kivonat() -> String {
    kivonat(&[
        r"K<>FILEEXTS\.jpg\OpenWithList",
        "V<>a<>paint.exe",
        "V<>b<>Fotónéző.exe",
        "V<>MRUList<>ba",
        r"K<>FILEEXTS\.jpg\OpenWithProgids",
        "V<>PhotoViewer.FileAssoc.Jpeg<>",
        r"K<>HKCR\.jpg\OpenWithProgids",
        "V<>jpegfile<>",
        "V<>PhotoViewer.FileAssoc.Jpeg<>",
        "V<>AppX43hnxtbyyps62jhe9sqpdzxn1790zetc<>",
        r"K<>HKCR\.jpg\OpenWithList",
        "S<>paint.exe",
        "S<>paint2.exe",
        "S<>Számológép.exe",
        r"K<>HKCR\Applications\paint.exe",
        "V<>FriendlyAppName<>Paint",
        r"K<>HKCR\Applications\paint.exe\shell\open\command",
        r#"V<><>C:\Windows\system32\mspaint.exe "%1""#,
        r"K<>HKCR\Applications\paint2.exe\shell\open\command",
        r#"V<><>C:\Windows\system32\mspaint.exe "%1""#,
        r"K<>HKCR\Applications\Fotónéző.exe\shell\open\command",
        r#"V<><>"C:\Program Files\Fotónéző\nezo.exe" "%1""#,
        r"K<>HKCR\jpegfile\shell\open\command",
        r#"V<><>"C:\Program Files\Képek\kep.exe" /o "%1""#,
        r"K<>HKCR\PhotoViewer.FileAssoc.Jpeg\shell\open",
        "V<>FriendlyAppName<>Windows Photo Viewer",
        r"K<>HKCR\PhotoViewer.FileAssoc.Jpeg\shell\open\command",
        r#"V<><>"C:\Program Files\Windows Photo Viewer\viewer.exe" %1"#,
        r"K<>HKCR\AppX43hnxtbyyps62jhe9sqpdzxn1790zetc\shell\open\command",
        "V<>DelegateExecute<>{17B1583C-3C8A-4D1C-B5CE-1B9DA1E2C1A8}",
        "V<><>",
    ])
}

#[test]
fn a_program_lista_a_heji_sorrendben_all_elo_es_nincs_benne_ismetles() {
    let kapott = Regisztracio::kivonatbol(&jpg_kivonat()).programok(".jpg");
    assert_eq!(
        kapott,
        [
            // a legutóbb használt elöl (MRUList: b, a)
            program(
                r"Applications\Fotónéző.exe",
                "Fotónéző",
                r#""C:\Program Files\Fotónéző\nezo.exe" "%1""#
            ),
            program(
                r"Applications\paint.exe",
                "Paint",
                r#"C:\Windows\system32\mspaint.exe "%1""#
            ),
            program(
                "PhotoViewer.FileAssoc.Jpeg",
                "Windows Photo Viewer",
                r#""C:\Program Files\Windows Photo Viewer\viewer.exe" %1"#
            ),
            // a fájlnévből a program neve: a ProgID parancsának programja
            program(
                "jpegfile",
                "kep",
                r#""C:\Program Files\Képek\kep.exe" /o "%1""#
            ),
        ]
    );
}

#[test]
fn a_nem_inditthato_es_a_parancs_nelkuli_bejegyzes_kimarad() {
    let kapott = Regisztracio::kivonatbol(&jpg_kivonat()).programok(".jpg");
    let azonositok: Vec<&str> = kapott.iter().map(|p| p.azonosito.as_str()).collect();
    // DelegateExecute (nincs parancssor), Számológép.exe (nincs parancs), paint2.exe (ugyanaz a parancs)
    for kimarad in [
        "AppX43hnxtbyyps62jhe9sqpdzxn1790zetc",
        r"Applications\Számológép.exe",
        r"Applications\paint2.exe",
    ] {
        assert!(!azonositok.contains(&kimarad), "{kimarad}: {azonositok:?}");
    }
}

#[test]
fn az_mrulist_nelkul_az_ertekek_sorrendje_szamit_es_a_lista_maga_nem_program() {
    let kapott = Regisztracio::kivonatbol(&kivonat(&[
        r"K<>FILEEXTS\.png\OpenWithList",
        "V<>a<>egy.exe",
        "V<>b<>ketto.exe",
        r"K<>HKCR\Applications\egy.exe\shell\open\command",
        r#"V<><>C:\egy.exe "%1""#,
        r"K<>HKCR\Applications\ketto.exe\shell\open\command",
        r#"V<><>C:\ketto.exe "%1""#,
    ]))
    .programok(".png");
    let nevek: Vec<&str> = kapott.iter().map(|p| p.nev.as_str()).collect();
    assert_eq!(nevek, ["egy", "ketto"]);
}

#[test]
fn az_mrulist_csak_a_megnevezett_betuket_adja_es_a_tobbit_a_vegere_teszi() {
    let kapott = Regisztracio::kivonatbol(&kivonat(&[
        r"K<>FILEEXTS\.png\OpenWithList",
        "V<>a<>egy.exe",
        "V<>b<>ketto.exe",
        "V<>c<>harom.exe",
        "V<>MRUList<>c",
        r"K<>HKCR\Applications\egy.exe\shell\open\command",
        r#"V<><>C:\egy.exe "%1""#,
        r"K<>HKCR\Applications\ketto.exe\shell\open\command",
        r#"V<><>C:\ketto.exe "%1""#,
        r"K<>HKCR\Applications\harom.exe\shell\open\command",
        r#"V<><>C:\harom.exe "%1""#,
    ]))
    .programok(".png");
    let nevek: Vec<&str> = kapott.iter().map(|p| p.nev.as_str()).collect();
    assert_eq!(nevek, ["harom", "egy", "ketto"]);
}

#[test]
fn az_utvonalak_es_az_ertekek_nevei_kis_es_nagybetutol_fuggetlenek() {
    let kapott = Regisztracio::kivonatbol(&kivonat(&[
        r"K<>HKCR\.JPG\OPENWITHLIST",
        "S<>Paint.EXE",
        r"K<>hkcr\applications\PAINT.exe\shell\OPEN\Command",
        r#"V<><>C:\mspaint.exe "%1""#,
        r"K<>HKCR\Applications\paint.exe",
        "V<>friendlyappname<>Paint",
    ]))
    .programok(".jpg");
    assert_eq!(
        kapott,
        [program(
            r"Applications\Paint.EXE",
            "Paint",
            r#"C:\mspaint.exe "%1""#
        )]
    );
}

#[test]
fn a_resource_hivatkozas_nev_nem_jelenik_meg_hanem_a_program_neve() {
    let kapott = Regisztracio::kivonatbol(&kivonat(&[
        r"K<>HKCR\.gif\OpenWithProgids",
        "V<>giffile<>",
        r"K<>HKCR\giffile\shell\open",
        r"V<>FriendlyAppName<>@%SystemRoot%\system32\shell32.dll,-22563",
        r"K<>HKCR\giffile\shell\open\command",
        r#"V<><>"C:\Program Files\Nézőke\nezoke.exe" "%1""#,
    ]))
    .programok(".gif");
    assert_eq!(
        kapott,
        [program(
            "giffile",
            "nezoke",
            r#""C:\Program Files\Nézőke\nezoke.exe" "%1""#
        )]
    );
}

#[test]
fn a_sorvegek_es_a_haszontalan_sorok_nem_zavarnak() {
    let szoveg = format!(
        "V\tkulcs nelkul\tertek\r\nvalami\r\n\r\n{}\r\n",
        kivonat(&[
            r"K<>HKCR\.bmp\OpenWithList",
            "S<>x.exe",
            r"K<>HKCR\Applications\x.exe\shell\open\command",
            r#"V<><>C:\x.exe "%1""#,
        ])
        .replace('\n', "\r\n")
    );
    assert_eq!(
        Regisztracio::kivonatbol(&szoveg).programok(".bmp"),
        [program(r"Applications\x.exe", "x", r#"C:\x.exe "%1""#)]
    );
}

#[test]
fn ures_kivonatra_vagy_ismeretlen_kiterjesztesre_nincs_program() {
    assert!(Regisztracio::kivonatbol("").programok(".jpg").is_empty());
    assert!(Regisztracio::kivonatbol(&jpg_kivonat())
        .programok(".xyz")
        .is_empty());
    assert!(Regisztracio::kivonatbol(&jpg_kivonat())
        .programok("")
        .is_empty());
}
