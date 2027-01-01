//! A PicasaPy `formatting` próbáinak Rust-megfelelői (#905).

use super::{crt_g, meretszoveg, picasa_szam, tomorites_szoveg};

#[test]
fn a_crt_g_meresi_esetei_picasapyval_egyeznek_905() {
    let esetek = [
        (22.25, 3, "22.3"),
        (1.125, 3, "1.13"),
        (0.03125, 3, "0.0313"),
        (4.97, 3, "4.97"),
        (5.0, 3, "5"),
        (22.35, 3, "22.4"),
        (998.6, 3, "999"),
        (22.2504, 3, "22.3"),
        (0.0, 3, "0"),
        (-1.125, 3, "-1.13"),
        (1000.0, 1, "1e+003"),
        (1e6, 1, "1e+006"),
        (1e-5, 1, "1e-005"),
        (1234567.0, 6, "1.23457e+006"),
        (1000.0, 6, "1000"),
        (0.5, 6, "0.5"),
    ];
    for (ertek, pontossag, vart) in esetek {
        assert_eq!(crt_g(ertek, pontossag, true), vart, "crt_g({ertek})");
    }
}

#[test]
fn a_picasa_szam_kuszobei_picasapyval_egyeznek_905() {
    let esetek = [
        (4.97, "4.97"),
        (5.0, "5"),
        (1.125, "1.13"),
        (0.01, "0.01"),
        (999.0, "999"),
        (1000.0, "1000"),
        (0.005, "0.005"),
        (1234567.0, "1.23457e+006"),
    ];
    for (ertek, vart) in esetek {
        assert_eq!(picasa_szam(ertek), vart, "picasa_szam({ertek})");
    }
}

#[test]
fn a_fajlmeret_kuszobei_es_magyar_tizedesjele_picasapyval_egyeznek_905() {
    let esetek = [
        (300, "300 bájt"),
        (1023, "1023 bájt"),
        (1024, "1 KB"),
        (900 * 1024, "900 KB"),
        (1024 * 1024, "1,0 MB"),
        (5 * 1024 * 1024, "5,0 MB"),
        (3 * 1024 * 1024 * 1024, "3,0 GB"),
        (2 * 1024_u64.pow(4), "2,0 TB"),
    ];
    for (meret, vart) in esetek {
        assert_eq!(meretszoveg(meret), vart, "meretszoveg({meret})");
    }
}

#[test]
fn mind_a_36_tomoritesi_kod_picasapy_felirata_905() {
    let esetek = [
        (0, "Tömörítetlen"),
        (1, "CCITT 1D"),
        (3, "T4/Group 3 fax"),
        (4, "T6/Group 4 fax"),
        (5, "LZW"),
        (6, "JPEG (régi típusú)"),
        (7, "JPEG"),
        (8, "Adobe Deflate"),
        (9, "JBIG B&W"),
        (10, "JBIG színes"),
        (99, "JPEG"),
        (262, "Kodak 262"),
        (32766, "Következő"),
        (32767, "Sony ARW-tömörítésű"),
        (32769, "Epson ERF-tömörítésű"),
        (32773, "PackBits"),
        (32809, "Thunderscan"),
        (32867, "Kodak KDC-tömörítésű"),
        (32895, "IT8CTPAD"),
        (32896, "IT8LW"),
        (32897, "IT8MP"),
        (32898, "IT8BL"),
        (32908, "PixarFilm"),
        (32909, "PixarLog"),
        (32946, "Veszteség nélküli tömörítés"),
        (32947, "DCS"),
        (34661, "JBIG"),
        (34676, "SGILog"),
        (34677, "SGILog24"),
        (34712, "JPEG 2000"),
        (34713, "Nikon NEF-tömörítésű"),
        (34718, "MDI bináris szintű kodek"),
        (34719, "MDI progresszív transzformációs kodek"),
        (34720, "MDI-vektor"),
        (65000, "Kodak DCR-tömörítésű"),
        (65535, "Pentax PEF-tömörítésű"),
    ];
    assert_eq!(esetek.len(), 36);
    for (kod, vart) in esetek {
        assert_eq!(tomorites_szoveg(kod), vart, "tömörítési kód: {kod}");
    }
    assert_eq!(tomorites_szoveg(2), "2");
    assert_eq!(tomorites_szoveg(12345), "12345");
}
