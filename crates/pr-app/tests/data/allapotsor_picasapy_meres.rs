// Az allapotsor_meres.py futtatott PicasaPy-kimenete (formatting_status.status_text,
// magyar fordítás és magyar területi beállítás). Kézzel ne szerkeszd.
pub struct MeresKep {
    pub db: usize,
    pub meret: u64,
    pub felvetel: Option<&'static str>,
    pub fajlnap: Option<&'static str>,
    pub kulcsszavak: Option<&'static str>,
}

pub struct MeresSor {
    pub eset: &'static str,
    pub kepek: &'static [MeresKep],
    pub vart: &'static str,
}

pub const PICASAPY_MERES: &[MeresSor] = &[
    MeresSor { eset: "nincs_kep", kepek: &[], vart: "0 kép" },
    MeresSor { eset: "egy_kep", kepek: &[MeresKep { db: 1, meret: 1572864, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      1,5 MB/lemez" },
    MeresSor { eset: "egy_nap_ket_idopont", kepek: &[MeresKep { db: 1, meret: 100, felvetel: Some("2026-01-02T00:01:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 200, felvetel: Some("2026-01-02T23:59:59"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "2 kép     2026. január 2., péntek      300 bájt/lemez" },
    MeresSor { eset: "tartomany", kepek: &[MeresKep { db: 1, meret: 20000000, felvetel: Some("2026-05-18T09:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 19322000, felvetel: Some("2026-01-02T08:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "2 kép     2026. január 2., péntek-2026. május 18., hétfő     37,5 MB a lemezen" },
    MeresSor { eset: "tartomany_25_kep", kepek: &[MeresKep { db: 24, meret: 1500000, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 3320000, felvetel: Some("2026-05-18T07:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "25 kép     2026. január 2., péntek-2026. május 18., hétfő     37,5 MB a lemezen" },
    MeresSor { eset: "datum_nelkul_kb", kepek: &[MeresKep { db: 1, meret: 180000, felvetel: None, fajlnap: None, kulcsszavak: None }], vart: "1 kép   176 KB a lemezen" },
    MeresSor { eset: "datum_nelkul_bajt", kepek: &[MeresKep { db: 1, meret: 300, felvetel: None, fajlnap: None, kulcsszavak: None }], vart: "1 kép   300 bájt a lemezen" },
    MeresSor { eset: "datum_nelkul_mb", kepek: &[MeresKep { db: 3, meret: 2000000, felvetel: None, fajlnap: None, kulcsszavak: None }], vart: "3 kép   5,7 MB a lemezen" },
    MeresSor { eset: "datum_nelkul_gb", kepek: &[MeresKep { db: 1, meret: 1610612736, felvetel: None, fajlnap: None, kulcsszavak: None }], vart: "1 kép   1,5 GB a lemezen" },
    MeresSor { eset: "fajlido_egy_nap", kepek: &[MeresKep { db: 2, meret: 2048, felvetel: None, fajlnap: Some("2025-03-15"), kulcsszavak: None }], vart: "2 kép     2025. március 15., szombat      4 KB/lemez" },
    MeresSor { eset: "fajlido_tartomany", kepek: &[MeresKep { db: 1, meret: 4096, felvetel: None, fajlnap: Some("2025-03-20"), kulcsszavak: None }, MeresKep { db: 1, meret: 2048, felvetel: None, fajlnap: Some("2025-03-15"), kulcsszavak: None }], vart: "2 kép     2025. március 15., szombat-2025. március 20., csütörtök     6 KB a lemezen" },
    MeresSor { eset: "felveteli_ido_elnyomja_a_fajlidot", kepek: &[MeresKep { db: 1, meret: 1, felvetel: Some("2026-06-01T10:00:00"), fajlnap: Some("2001-01-01"), kulcsszavak: None }, MeresKep { db: 1, meret: 1, felvetel: None, fajlnap: Some("1999-01-01"), kulcsszavak: None }], vart: "2 kép     2026. június 1., hétfő      2 bájt/lemez" },
    MeresSor { eset: "romlott_fajlido_kimarad", kepek: &[MeresKep { db: 1, meret: 1, felvetel: None, fajlnap: None, kulcsszavak: None }, MeresKep { db: 1, meret: 1, felvetel: None, fajlnap: Some("2024-02-29"), kulcsszavak: None }], vart: "2 kép     2024. február 29., csütörtök      2 bájt/lemez" },
    MeresSor { eset: "ures_felveteli_ido", kepek: &[MeresKep { db: 1, meret: 1, felvetel: Some(""), fajlnap: Some("2023-08-20"), kulcsszavak: None }], vart: "1 kép     2023. augusztus 20., vasárnap      1 bájt/lemez" },
    MeresSor { eset: "ervenytelen_felveteli_ido", kepek: &[MeresKep { db: 1, meret: 1, felvetel: Some("0000-00-00T00:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép           1 bájt/lemez" },
    MeresSor { eset: "ervenytelen_es_ervenyes", kepek: &[MeresKep { db: 1, meret: 1, felvetel: Some("0000-00-00T00:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 1, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "2 kép     -2026. január 2., péntek     2 bájt a lemezen" },
    MeresSor { eset: "sok_kep_tagolas_nelkul", kepek: &[MeresKep { db: 1234, meret: 1000, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1234 kép     2026. január 2., péntek      1,2 MB/lemez" },
    MeresSor { eset: "cimkek", kepek: &[MeresKep { db: 1, meret: 1, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: Some("AI image") }, MeresKep { db: 1, meret: 1, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: Some("nyaralás, AI image") }, MeresKep { db: 1, meret: 1, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: Some("Zebra,alma , ") }, MeresKep { db: 1, meret: 1, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: Some("") }, MeresKep { db: 1, meret: 1, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "5 kép     2026. január 2., péntek      5 bájt/lemez     Címkék: AI image (2), Zebra (1), alma (1), nyaralás (1)" },
    MeresSor { eset: "cimke_egy_kepen_ketszer", kepek: &[MeresKep { db: 1, meret: 1, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: Some("tó,tó, Élet,zaj") }], vart: "1 kép     2026. január 2., péntek      1 bájt/lemez     Címkék: tó (2), zaj (1), Élet (1)" },
    MeresSor { eset: "cimke_datum_nelkul", kepek: &[MeresKep { db: 1, meret: 1, felvetel: None, fajlnap: None, kulcsszavak: Some("tópart") }], vart: "1 kép   1 bájt a lemezen     Címkék: tópart (1)" },
    MeresSor { eset: "csak_ures_cimke", kepek: &[MeresKep { db: 1, meret: 1, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: Some(" , ,") }], vart: "1 kép     2026. január 2., péntek      1 bájt/lemez" },
    MeresSor { eset: "meret_0", kepek: &[MeresKep { db: 1, meret: 0, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      0 bájt/lemez" },
    MeresSor { eset: "meret_1", kepek: &[MeresKep { db: 1, meret: 1, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      1 bájt/lemez" },
    MeresSor { eset: "meret_1023", kepek: &[MeresKep { db: 1, meret: 1023, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      1023 bájt/lemez" },
    MeresSor { eset: "meret_1024", kepek: &[MeresKep { db: 1, meret: 1024, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      1 KB/lemez" },
    MeresSor { eset: "meret_1536", kepek: &[MeresKep { db: 1, meret: 1536, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      2 KB/lemez" },
    MeresSor { eset: "meret_2560", kepek: &[MeresKep { db: 1, meret: 2560, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      2 KB/lemez" },
    MeresSor { eset: "meret_3584", kepek: &[MeresKep { db: 1, meret: 3584, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      4 KB/lemez" },
    MeresSor { eset: "meret_1048575", kepek: &[MeresKep { db: 1, meret: 1048575, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      1024 KB/lemez" },
    MeresSor { eset: "meret_1048576", kepek: &[MeresKep { db: 1, meret: 1048576, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      1,0 MB/lemez" },
    MeresSor { eset: "meret_1310720", kepek: &[MeresKep { db: 1, meret: 1310720, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      1,2 MB/lemez" },
    MeresSor { eset: "meret_1835008", kepek: &[MeresKep { db: 1, meret: 1835008, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      1,8 MB/lemez" },
    MeresSor { eset: "meret_39322000", kepek: &[MeresKep { db: 1, meret: 39322000, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      37,5 MB/lemez" },
    MeresSor { eset: "meret_1073741823", kepek: &[MeresKep { db: 1, meret: 1073741823, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      1024,0 MB/lemez" },
    MeresSor { eset: "meret_1073741824", kepek: &[MeresKep { db: 1, meret: 1073741824, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      1,0 GB/lemez" },
    MeresSor { eset: "meret_1099511627775", kepek: &[MeresKep { db: 1, meret: 1099511627775, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      1024,0 GB/lemez" },
    MeresSor { eset: "meret_1099511627776", kepek: &[MeresKep { db: 1, meret: 1099511627776, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      1,0 TB/lemez" },
    MeresSor { eset: "meret_5000000000000", kepek: &[MeresKep { db: 1, meret: 5000000000000, felvetel: Some("2026-01-02T10:11:12"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      4,5 TB/lemez" },
    MeresSor { eset: "nap_2026-01-05", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-01-05T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 5., hétfő      2 KB/lemez" },
    MeresSor { eset: "nap_2026-01-06", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-01-06T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 6., kedd      2 KB/lemez" },
    MeresSor { eset: "nap_2026-01-07", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-01-07T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 7., szerda      2 KB/lemez" },
    MeresSor { eset: "nap_2026-01-08", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-01-08T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 8., csütörtök      2 KB/lemez" },
    MeresSor { eset: "nap_2026-01-09", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-01-09T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 9., péntek      2 KB/lemez" },
    MeresSor { eset: "nap_2026-01-10", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-01-10T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 10., szombat      2 KB/lemez" },
    MeresSor { eset: "nap_2026-01-11", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-01-11T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 11., vasárnap      2 KB/lemez" },
    MeresSor { eset: "nap_2026-01-15", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-01-15T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 15., csütörtök      2 KB/lemez" },
    MeresSor { eset: "nap_2026-02-15", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-02-15T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. február 15., vasárnap      2 KB/lemez" },
    MeresSor { eset: "nap_2026-03-15", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-03-15T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. március 15., vasárnap      2 KB/lemez" },
    MeresSor { eset: "nap_2026-04-15", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-04-15T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. április 15., szerda      2 KB/lemez" },
    MeresSor { eset: "nap_2026-05-15", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-05-15T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. május 15., péntek      2 KB/lemez" },
    MeresSor { eset: "nap_2026-06-15", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-06-15T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. június 15., hétfő      2 KB/lemez" },
    MeresSor { eset: "nap_2026-07-15", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-07-15T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. július 15., szerda      2 KB/lemez" },
    MeresSor { eset: "nap_2026-08-15", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-08-15T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. augusztus 15., szombat      2 KB/lemez" },
    MeresSor { eset: "nap_2026-09-15", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-09-15T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. szeptember 15., kedd      2 KB/lemez" },
    MeresSor { eset: "nap_2026-10-15", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-10-15T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. október 15., csütörtök      2 KB/lemez" },
    MeresSor { eset: "nap_2026-11-15", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-11-15T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. november 15., vasárnap      2 KB/lemez" },
    MeresSor { eset: "nap_2026-12-15", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2026-12-15T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. december 15., kedd      2 KB/lemez" },
    MeresSor { eset: "nap_0999-12-31", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("0999-12-31T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     0999. december 31., kedd      2 KB/lemez" },
    MeresSor { eset: "nap_1900-01-01", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("1900-01-01T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     1900. január 1., hétfő      2 KB/lemez" },
    MeresSor { eset: "nap_1969-12-31", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("1969-12-31T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     1969. december 31., szerda      2 KB/lemez" },
    MeresSor { eset: "nap_2000-02-29", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2000-02-29T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2000. február 29., kedd      2 KB/lemez" },
    MeresSor { eset: "nap_2100-03-01", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: Some("2100-03-01T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2100. március 1., hétfő      2 KB/lemez" },
    MeresSor { eset: "felulet_album", kepek: &[MeresKep { db: 1, meret: 1572864, felvetel: Some("2026-01-02T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 2000000, felvetel: Some("2026-01-02T18:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 3000000, felvetel: Some("2026-05-18T09:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 4000000, felvetel: Some("2026-03-15T09:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 500, felvetel: None, fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 700000, felvetel: Some("2026-02-15T09:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "6 kép     2026. január 2., péntek-2026. május 18., hétfő     10,8 MB a lemezen" },
    MeresSor { eset: "felulet_masodik", kepek: &[MeresKep { db: 1, meret: 2048, felvetel: None, fajlnap: Some("2025-03-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 4096, felvetel: None, fajlnap: Some("2025-03-20"), kulcsszavak: None }], vart: "2 kép     2025. március 15., szombat-2025. március 20., csütörtök     6 KB a lemezen" },
    MeresSor { eset: "felulet_keptar", kepek: &[MeresKep { db: 1, meret: 1572864, felvetel: Some("2026-01-02T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 2000000, felvetel: Some("2026-01-02T18:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 3000000, felvetel: Some("2026-05-18T09:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 4000000, felvetel: Some("2026-03-15T09:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 500, felvetel: None, fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 700000, felvetel: Some("2026-02-15T09:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 2048, felvetel: None, fajlnap: Some("2025-03-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 4096, felvetel: None, fajlnap: Some("2025-03-20"), kulcsszavak: None }], vart: "8 kép     2026. január 2., péntek-2026. május 18., hétfő     10,8 MB a lemezen" },
    MeresSor { eset: "felulet_keptar_4_torolve", kepek: &[MeresKep { db: 1, meret: 1572864, felvetel: Some("2026-01-02T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 2000000, felvetel: Some("2026-01-02T18:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 3000000, felvetel: Some("2026-05-18T09:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 4000000, felvetel: Some("2026-03-15T09:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 700000, felvetel: Some("2026-02-15T09:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 2048, felvetel: None, fajlnap: Some("2025-03-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 4096, felvetel: None, fajlnap: Some("2025-03-20"), kulcsszavak: None }], vart: "7 kép     2026. január 2., péntek-2026. május 18., hétfő     10,8 MB a lemezen" },
    MeresSor { eset: "felulet_0", kepek: &[MeresKep { db: 1, meret: 1572864, felvetel: Some("2026-01-02T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      1,5 MB/lemez" },
    MeresSor { eset: "felulet_1", kepek: &[MeresKep { db: 1, meret: 2000000, felvetel: Some("2026-01-02T18:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "1 kép     2026. január 2., péntek      1,9 MB/lemez" },
    MeresSor { eset: "felulet_0_1", kepek: &[MeresKep { db: 1, meret: 1572864, felvetel: Some("2026-01-02T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 2000000, felvetel: Some("2026-01-02T18:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "2 kép     2026. január 2., péntek      3,4 MB/lemez" },
    MeresSor { eset: "felulet_0_2", kepek: &[MeresKep { db: 1, meret: 1572864, felvetel: Some("2026-01-02T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 3000000, felvetel: Some("2026-05-18T09:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "2 kép     2026. január 2., péntek-2026. május 18., hétfő     4,4 MB a lemezen" },
    MeresSor { eset: "felulet_0_1_2", kepek: &[MeresKep { db: 1, meret: 1572864, felvetel: Some("2026-01-02T10:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 2000000, felvetel: Some("2026-01-02T18:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }, MeresKep { db: 1, meret: 3000000, felvetel: Some("2026-05-18T09:00:00"), fajlnap: Some("2020-06-15"), kulcsszavak: None }], vart: "3 kép     2026. január 2., péntek-2026. május 18., hétfő     6,3 MB a lemezen" },
];

pub struct EgyKepSor {
    pub eset: &'static str,
    pub nev: &'static str,
    pub meret: u64,
    pub felvetel: Option<&'static str>,
    pub fajlido: Option<&'static str>,
    pub fajlido_pozitiv: bool,
    pub szelesseg: Option<u32>,
    pub magassag: Option<u32>,
    pub kulcsszavak: Option<&'static str>,
    pub vart: &'static str,
}

pub const PICASAPY_EGY_KEP: &[EgyKepSor] = &[
    EgyKepSor { eset: "teljes", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("2026-01-02T10:11:12"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   2026. 01. 02. 10:11:12   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "egyjegyu_ora", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("2026-03-05T09:05:03"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   2026. 03. 05. 9:05:03   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "ejfel", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("2026-12-31T00:00:00"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   2026. 12. 31. 0:00:00   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "regi_ev", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("0999-12-31T23:59:59"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   0999. 12. 31. 23:59:59   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "allo_kep_bajtban", nev: "IMG_0001.jpg", meret: 300, felvetel: Some("2026-01-02T10:11:12"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(3000), magassag: Some(4000), kulcsszavak: None, vart: "IMG_0001.jpg   2026. 01. 02. 10:11:12   3000x4000 képpont   300 bájt" },
    EgyKepSor { eset: "fajlido", nev: "IMG_0001.jpg", meret: 1572864, felvetel: None, fajlido: Some("2025-03-15T08:07:06"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   2025. 03. 15. 8:07:06   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "ures_felveteli_ido", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some(""), fajlido: Some("2025-03-15T08:07:06"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   2025. 03. 15. 8:07:06   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "nulla_fajlido", nev: "IMG_0001.jpg", meret: 1572864, felvetel: None, fajlido: Some("1970-01-01T00:00:00"), fajlido_pozitiv: false, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "video_meret_nelkul", nev: "film.mp4", meret: 1572864, felvetel: None, fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: None, magassag: None, kulcsszavak: None, vart: "film.mp4   2020. 06. 15. 12:00:00   1,5 MB" },
    EgyKepSor { eset: "csak_szelesseg", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("2026-01-02T10:11:12"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: None, kulcsszavak: None, vart: "IMG_0001.jpg   2026. 01. 02. 10:11:12   1,5 MB" },
    EgyKepSor { eset: "nulla_magassag", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("2026-01-02T10:11:12"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(0), kulcsszavak: None, vart: "IMG_0001.jpg   2026. 01. 02. 10:11:12   1,5 MB" },
    EgyKepSor { eset: "cimkek", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("2026-01-02T10:11:12"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: Some("nyaralás, tó ,,nyaralás"), vart: "IMG_0001.jpg   2026. 01. 02. 10:11:12   4000x3000 képpont   1,5 MB   Címkék: nyaralás, tó, nyaralás" },
    EgyKepSor { eset: "ures_cimkek", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("2026-01-02T10:11:12"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: Some(" , "), vart: "IMG_0001.jpg   2026. 01. 02. 10:11:12   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "szokozos_nev", nev: "Nyári kép (2).JPG", meret: 2500000000, felvetel: Some("2026-01-02T10:11:12"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "Nyári kép (2).JPG   2026. 01. 02. 10:11:12   4000x3000 képpont   2,3 GB" },
    EgyKepSor { eset: "hibas_0", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("0000-00-00T00:00:00"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "hibas_1", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("2026-02-30T10:00:00"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "hibas_2", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("2026-01-02T24:00:00"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "hibas_3", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("2026-01-02T10:60:00"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "hibas_4", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("2026-01-02 10:11:12"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "hibas_5", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("2026-01-02T10:11"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "hibas_6", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("2026-01-02T10:11:12.500"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "hibas_7", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("2026-01-02T10:11:12Z"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "hibas_8", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("2026-01-02T10:11:12+02:00"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "hibas_9", nev: "IMG_0001.jpg", meret: 1572864, felvetel: Some("2026-01-02"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   4000x3000 képpont   1,5 MB" },
    EgyKepSor { eset: "felulet_0", nev: "0.jpg", meret: 1572864, felvetel: Some("2026-01-02T10:00:00"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: None, magassag: None, kulcsszavak: None, vart: "0.jpg   2026. 01. 02. 10:00:00   1,5 MB" },
    EgyKepSor { eset: "felulet_0_meta", nev: "0.jpg", meret: 1572864, felvetel: Some("2026-01-02T10:00:00"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(320), magassag: Some(240), kulcsszavak: Some("csalad, nyar"), vart: "0.jpg   2026. 01. 02. 10:00:00   320x240 képpont   1,5 MB   Címkék: csalad, nyar" },
    EgyKepSor { eset: "felulet_1", nev: "1.jpg", meret: 2000000, felvetel: Some("2026-01-02T18:00:00"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: None, magassag: None, kulcsszavak: None, vart: "1.jpg   2026. 01. 02. 18:00:00   1,9 MB" },
    EgyKepSor { eset: "felulet_4", nev: "4.jpg", meret: 500, felvetel: None, fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: None, magassag: None, kulcsszavak: None, vart: "4.jpg   2020. 06. 15. 12:00:00   500 bájt" },
];

pub const PICASAPY_NEZO: &[(&str, &str)] = &[
    ("keptar_0", "album > 0.jpg   2026. 01. 02. 10:00:00   1,5 MB   (8 / 1)"),
    ("keptar_1", "album > 1.jpg   2026. 01. 02. 18:00:00   1,9 MB   (8 / 2)"),
    ("keptar_2", "album > 2.jpg   2026. 05. 18. 9:00:00   2,9 MB   (8 / 3)"),
    ("keptar_3", "album > 3.jpg   2026. 03. 15. 9:00:00   3,8 MB   (8 / 4)"),
    ("keptar_4", "album > 4.jpg   2020. 06. 15. 12:00:00   500 bájt   (8 / 5)"),
    ("keptar_5", "album > 5.jpg   2026. 02. 15. 9:00:00   684 KB   (8 / 6)"),
    ("keptar_6", "masodik > 0.jpg   2025. 03. 15. 12:00:00   2 KB   (8 / 7)"),
    ("keptar_7", "masodik > 1.jpg   2025. 03. 20. 12:00:00   4 KB   (8 / 8)"),
    ("torolt_utolso", ""),
    ("torolt_utolso_utan_balra", "masodik > 0.jpg   2025. 03. 15. 12:00:00   2 KB   (7 / 7)"),
    ("szurt_0", "album > 1.jpg   2026. 01. 02. 18:00:00   1,9 MB   (3 / 1)"),
    ("szurt_1", "album > 3.jpg   2026. 03. 15. 9:00:00   3,8 MB   (3 / 2)"),
    ("szurt_2", "masodik > 0.jpg   2025. 03. 15. 12:00:00   2 KB   (3 / 3)"),
    ("keptar_0_meta", "album > 0.jpg   2026. 01. 02. 10:00:00   320x240 képpont   1,5 MB   (8 / 1)   Címkék: csalad, nyar"),
    ("torles_utani_keptar_4", "album > 5.jpg   2026. 02. 15. 9:00:00   684 KB   (7 / 5)"),
    ("sorszam_elotet_utan", "album > 1.jpg   2026. 01. 02. 18:00:00   1,9 MB   (9 / 3)"),
    ("sorszam_elotet_utan_horgony", "album > 2.jpg   2026. 05. 18. 9:00:00   2,9 MB   (9 / 4)"),
    ("cimkek_a_szamlalo_utan", "Nyaralás 2026 > kep.jpg   2026. 01. 02. 10:11:12   896x1344 képpont   807 KB   (3 / 2)   Címkék: AI image, tó"),
];

pub struct NezoRovidSor {
    pub eset: &'static str,
    pub mappa: &'static str,
    pub nev: &'static str,
    pub sorszam: usize,
    pub osszes: usize,
    pub meret: u64,
    pub felvetel: Option<&'static str>,
    pub fajlido: Option<&'static str>,
    pub fajlido_pozitiv: bool,
    pub szelesseg: Option<u32>,
    pub magassag: Option<u32>,
    pub kulcsszavak: Option<&'static str>,
    pub vart: &'static str,
}

pub const PICASAPY_NEZO_ROVID: &[NezoRovidSor] = &[
    NezoRovidSor { eset: "teljes_tobb_kepen_belul", mappa: "Nyaralás", nev: "IMG_0001.jpg", sorszam: 2, osszes: 5, meret: 1572864, felvetel: Some("2026-01-02T10:11:12"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(4000), magassag: Some(3000), kulcsszavak: None, vart: "IMG_0001.jpg   2026. 01. 02. 10:11:12   4000x3000 képpont   1,5 MB" },
    NezoRovidSor { eset: "cimkekkel_mappaban", mappa: "AI", nev: "JonasBen.png", sorszam: 3, osszes: 82, meret: 826368, felvetel: Some("2023-05-10T16:30:05"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: Some(896), magassag: Some(1344), kulcsszavak: Some("AI image, portrait"), vart: "JonasBen.png   2023. 05. 10. 16:30:05   896x1344 képpont   807 KB   Címkék: AI image, portrait" },
    NezoRovidSor { eset: "datum_es_meret_nelkul", mappa: "Videok", nev: "film.mp4", sorszam: 1, osszes: 2, meret: 1572864, felvetel: None, fajlido: Some("1970-01-01T00:00:00"), fajlido_pozitiv: false, szelesseg: None, magassag: None, kulcsszavak: None, vart: "film.mp4   1,5 MB" },
    NezoRovidSor { eset: "fajlido_bajtban", mappa: "album", nev: "4.jpg", sorszam: 5, osszes: 8, meret: 500, felvetel: None, fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: None, magassag: None, kulcsszavak: None, vart: "4.jpg   2020. 06. 15. 12:00:00   500 bájt" },
    NezoRovidSor { eset: "felulet_0", mappa: "album", nev: "0.jpg", sorszam: 1, osszes: 8, meret: 1572864, felvetel: Some("2026-01-02T10:00:00"), fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: None, magassag: None, kulcsszavak: None, vart: "0.jpg   2026. 01. 02. 10:00:00   1,5 MB" },
    NezoRovidSor { eset: "felulet_4", mappa: "album", nev: "4.jpg", sorszam: 5, osszes: 8, meret: 500, felvetel: None, fajlido: Some("2020-06-15T12:00:00"), fajlido_pozitiv: true, szelesseg: None, magassag: None, kulcsszavak: None, vart: "4.jpg   2020. 06. 15. 12:00:00   500 bájt" },
];

pub const PICASAPY_KOLLAZS_VARAKOZAS: &str = "Várakozás a kollázs elkészítésére…";

pub const PICASAPY_MUNKANEVEK: &[(&str, &str)] = &[
    ("MappakBetoltese", "Mappák betöltése"),
    ("ModositottMappak", "Módosult mappák szinkronizálása"),
    ("Belyegkepek", "Bélyegképek készítése"),
    ("Arckereses", "Arcok keresése"),
];

pub const PICASAPY_MUNKAFELIRATOK: &[(usize, &str)] = &[
    (1, "Mappák betöltése"),
    (2, "Módosult mappák szinkronizálása (+1 további)"),
    (4, "Arcok keresése (+3 további)"),
];

pub struct IndexKepMinta {
    pub nev: &'static str,
    pub hexa: &'static str,
}

pub struct IndexCimkeSor {
    pub eset: &'static str,
    pub kepek: &'static [&'static str],
    pub vart_racs: &'static str,
    pub vart_nezo: Option<&'static str>,
}

pub const PICASAPY_INDEX_INI: &str = "[csak_ini.jpg]\u{a}keywords=ősz, tél\u{a}[iptc_es_ini.jpg]\u{a}keywords=ini_felulirando\u{a}";

pub const PICASAPY_INDEX_KEPEK: &[IndexKepMinta] = &[
    IndexKepMinta { nev: "csak_iptc.jpg", hexa: "ffd8ffe000104a46494600010100000100010000ffe100484578696600004d4d002a00000008000187690004000000010000001a00000000000190030002000000140000002c00000000323032353a30333a31352031323a30303a303000ffed003a50686f746f73686f7020332e30003842494d040400000000001e1c015a00031b25471c021900076373616cc3a1641c021900056e79c3a172ffdb0043000302020302020303030304030304050805050404050a070706080c0a0c0c0b0a0b0b0d0e12100d0e110e0b0b1016101113141515150c0f171816141812141514ffdb00430103040405040509050509140d0b0d1414141414141414141414141414141414141414141414141414141414141414141414141414141414141414141414141414ffc00011080008000803012200021101031101ffc4001f0000010501010101010100000000000000000102030405060708090a0bffc400b5100002010303020403050504040000017d01020300041105122131410613516107227114328191a1082342b1c11552d1f02433627282090a161718191a25262728292a3435363738393a434445464748494a535455565758595a636465666768696a737475767778797a838485868788898a92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3c4c5c6c7c8c9cad2d3d4d5d6d7d8d9dae1e2e3e4e5e6e7e8e9eaf1f2f3f4f5f6f7f8f9faffc4001f0100030101010101010101010000000000000102030405060708090a0bffc400b51100020102040403040705040400010277000102031104052131061241510761711322328108144291a1b1c109233352f0156272d10a162434e125f11718191a262728292a35363738393a434445464748494a535455565758595a636465666768696a737475767778797a82838485868788898a92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3c4c5c6c7c8c9cad2d3d4d5d6d7d8d9dae2e3e4e5e6e7e8e9eaf2f3f4f5f6f7f8f9faffda000c03010002110311003f00e5e8a28afd20f823ffd9" },
    IndexKepMinta { nev: "csak_ini.jpg", hexa: "ffd8ffe000104a46494600010100000100010000ffe100484578696600004d4d002a00000008000187690004000000010000001a00000000000190030002000000140000002c00000000323032353a30333a31352031323a30303a303000ffdb0043000302020302020303030304030304050805050404050a070706080c0a0c0c0b0a0b0b0d0e12100d0e110e0b0b1016101113141515150c0f171816141812141514ffdb00430103040405040509050509140d0b0d1414141414141414141414141414141414141414141414141414141414141414141414141414141414141414141414141414ffc00011080008000803012200021101031101ffc4001f0000010501010101010100000000000000000102030405060708090a0bffc400b5100002010303020403050504040000017d01020300041105122131410613516107227114328191a1082342b1c11552d1f02433627282090a161718191a25262728292a3435363738393a434445464748494a535455565758595a636465666768696a737475767778797a838485868788898a92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3c4c5c6c7c8c9cad2d3d4d5d6d7d8d9dae1e2e3e4e5e6e7e8e9eaf1f2f3f4f5f6f7f8f9faffc4001f0100030101010101010101010000000000000102030405060708090a0bffc400b51100020102040403040705040400010277000102031104052131061241510761711322328108144291a1b1c109233352f0156272d10a162434e125f11718191a262728292a35363738393a434445464748494a535455565758595a636465666768696a737475767778797a82838485868788898a92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3c4c5c6c7c8c9cad2d3d4d5d6d7d8d9dae2e3e4e5e6e7e8e9eaf2f3f4f5f6f7f8f9faffda000c03010002110311003f00e5e8a28afd20f823ffd9" },
    IndexKepMinta { nev: "iptc_es_ini.jpg", hexa: "ffd8ffe000104a46494600010100000100010000ffe100484578696600004d4d002a00000008000187690004000000010000001a00000000000190030002000000140000002c00000000323032353a30333a31352031323a30303a303000ffed004250686f746f73686f7020332e30003842494d04040000000000251c015a00031b25471c02190008697074635f6567791c0219000b697074635f6b657474c59100ffdb0043000302020302020303030304030304050805050404050a070706080c0a0c0c0b0a0b0b0d0e12100d0e110e0b0b1016101113141515150c0f171816141812141514ffdb00430103040405040509050509140d0b0d1414141414141414141414141414141414141414141414141414141414141414141414141414141414141414141414141414ffc00011080008000803012200021101031101ffc4001f0000010501010101010100000000000000000102030405060708090a0bffc400b5100002010303020403050504040000017d01020300041105122131410613516107227114328191a1082342b1c11552d1f02433627282090a161718191a25262728292a3435363738393a434445464748494a535455565758595a636465666768696a737475767778797a838485868788898a92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3c4c5c6c7c8c9cad2d3d4d5d6d7d8d9dae1e2e3e4e5e6e7e8e9eaf1f2f3f4f5f6f7f8f9faffc4001f0100030101010101010101010000000000000102030405060708090a0bffc400b51100020102040403040705040400010277000102031104052131061241510761711322328108144291a1b1c109233352f0156272d10a162434e125f11718191a262728292a35363738393a434445464748494a535455565758595a636465666768696a737475767778797a82838485868788898a92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3c4c5c6c7c8c9cad2d3d4d5d6d7d8d9dae2e3e4e5e6e7e8e9eaf2f3f4f5f6f7f8f9faffda000c03010002110311003f00e5e8a28afd20f823ffd9" },
];

pub const PICASAPY_INDEX_CIMKEK: &[IndexCimkeSor] = &[
    IndexCimkeSor { eset: "csak_iptc", kepek: &["csak_iptc.jpg"], vart_racs: "1 kép     2025. március 15., szombat      767 bájt/lemez     Címkék: család (1), nyár (1)", vart_nezo: Some("csak_iptc.jpg   2025. 03. 15. 12:00:00   8x8 képpont   767 bájt   Címkék: család, nyár") },
    IndexCimkeSor { eset: "csak_ini", kepek: &["csak_ini.jpg"], vart_racs: "1 kép     2025. március 15., szombat      707 bájt/lemez     Címkék: tél (1), ősz (1)", vart_nezo: Some("csak_ini.jpg   2025. 03. 15. 12:00:00   8x8 képpont   707 bájt   Címkék: ősz, tél") },
    IndexCimkeSor { eset: "iptc_es_ini", kepek: &["iptc_es_ini.jpg"], vart_racs: "1 kép     2025. március 15., szombat      775 bájt/lemez     Címkék: iptc_egy (1), iptc_kettő (1)", vart_nezo: Some("iptc_es_ini.jpg   2025. 03. 15. 12:00:00   8x8 képpont   775 bájt   Címkék: iptc_egy, iptc_kettő") },
    IndexCimkeSor { eset: "mindharom", kepek: &["csak_iptc.jpg", "csak_ini.jpg", "iptc_es_ini.jpg"], vart_racs: "3 kép     2025. március 15., szombat      2 KB/lemez     Címkék: család (1), iptc_egy (1), iptc_kettő (1), nyár (1), tél (1), ősz (1)", vart_nezo: None },
];
