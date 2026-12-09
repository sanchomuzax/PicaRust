// A betu_picasapy_meres.py kimenete (#419): a PicasaPy Open Sans feliratainak szélessége.
// Mért PicasaPy verzió: 0.8.517, betűméret: 12 px.

pub struct SzovegMeres {
    pub szoveg: &'static str,
    pub vastag: bool,
    pub szelesseg: f32,
}

pub const SZOVEG_MERESEK: &[SzovegMeres] = &[
    SzovegMeres { szoveg: "Fájl", vastag: false, szelesseg: 18.875 },
    SzovegMeres { szoveg: "Szerkesztés", vastag: false, szelesseg: 64.922 },
    SzovegMeres { szoveg: "Nézet", vastag: false, szelesseg: 32.391 },
    SzovegMeres { szoveg: "Mappa", vastag: false, szelesseg: 38.750 },
    SzovegMeres { szoveg: "Kép", vastag: false, szelesseg: 21.406 },
    SzovegMeres { szoveg: "Létrehozás", vastag: false, szelesseg: 61.453 },
    SzovegMeres { szoveg: "Eszközök", vastag: false, szelesseg: 51.656 },
    SzovegMeres { szoveg: "Súgó", vastag: false, szelesseg: 27.672 },
    SzovegMeres { szoveg: "Kilépés", vastag: false, szelesseg: 39.891 },
    SzovegMeres { szoveg: "Árvíztűrő tükörfúrógép, 2024. május 7. (12 kép)", vastag: false, szelesseg: 262.266 },
    SzovegMeres { szoveg: "Kilépés", vastag: true, szelesseg: 42.984 },
    SzovegMeres { szoveg: "13 KB a lemezen", vastag: true, szelesseg: 96.703 },
    SzovegMeres { szoveg: "7 kép, 2 mappa", vastag: true, szelesseg: 90.016 },
    SzovegMeres { szoveg: "Címkék: nyár (2), tel (2), 2024 (1), család (1)", vastag: true, szelesseg: 252.094 },
    SzovegMeres { szoveg: "Árvíztűrő tükörfúrógép, 2024. május 7. (12 kép)", vastag: true, szelesseg: 279.812 },
];

// Tájékoztató: a `PicasaButton` valódi szélessége a diavetítés Kilépés gombjának
// feliratával ("✕ Kilépés"): 73.047 px.
