// A belyegfelirat_picasapy_meres.py futtatott PicasaPy-kimenete.
pub struct MeresSor {
    pub eset: &'static str,
    pub mod_ertek: &'static str,
    pub fajlnev: &'static str,
    pub felirat: &'static str,
    pub cimkek: &'static [&'static str],
    pub szelesseg: Option<u32>,
    pub magassag: Option<u32>,
    pub tajolas: u8,
    pub vart_szoveg: &'static str,
    pub vart_sav: u8,
}

pub const PICASAPY_MERES: &[MeresSor] = &[
    MeresSor { eset: "nincs", mod_ertek: "none", fajlnev: "nyaralas.jpg", felirat: "Tópart", cimkek: &["család", "nyaralás", "2026"], szelesseg: Some(40), magassag: Some(30), tajolas: 6, vart_szoveg: "", vart_sav: 0 },
    MeresSor { eset: "fajlnev", mod_ertek: "filename", fajlnev: "nyaralas.jpg", felirat: "Tópart", cimkek: &["család", "nyaralás", "2026"], szelesseg: Some(40), magassag: Some(30), tajolas: 6, vart_szoveg: "nyaralas.jpg", vart_sav: 16 },
    MeresSor { eset: "felirat", mod_ertek: "caption", fajlnev: "nyaralas.jpg", felirat: "Tópart", cimkek: &["család", "nyaralás", "2026"], szelesseg: Some(40), magassag: Some(30), tajolas: 6, vart_szoveg: "Tópart", vart_sav: 16 },
    MeresSor { eset: "ures_felirat", mod_ertek: "caption", fajlnev: "ures.jpg", felirat: "", cimkek: &[], szelesseg: Some(40), magassag: Some(30), tajolas: 1, vart_szoveg: "", vart_sav: 16 },
    MeresSor { eset: "tobb_cimke", mod_ertek: "tags", fajlnev: "nyaralas.jpg", felirat: "Tópart", cimkek: &["család", "nyaralás", "2026"], szelesseg: Some(40), magassag: Some(30), tajolas: 6, vart_szoveg: "család,nyaralás,2026", vart_sav: 16 },
    MeresSor { eset: "egy_cimke", mod_ertek: "tags", fajlnev: "egy.jpg", felirat: "", cimkek: &["család"], szelesseg: Some(40), magassag: Some(30), tajolas: 1, vart_szoveg: "család", vart_sav: 16 },
    MeresSor { eset: "cimke_szokozzel", mod_ertek: "tags", fajlnev: "szokoz.jpg", felirat: "", cimkek: &["Balaton part", "nyár"], szelesseg: Some(40), magassag: Some(30), tajolas: 1, vart_szoveg: "Balaton part,nyár", vart_sav: 16 },
    MeresSor { eset: "ures_cimkelista", mod_ertek: "tags", fajlnev: "ures.jpg", felirat: "", cimkek: &[], szelesseg: Some(40), magassag: Some(30), tajolas: 1, vart_szoveg: "", vart_sav: 16 },
    MeresSor { eset: "ini_cimkek_nyersen", mod_ertek: "tags", fajlnev: "nyers.cr2", felirat: "Nyers", cimkek: &["alpha", " beta"], szelesseg: None, magassag: None, tajolas: 1, vart_szoveg: "alpha, beta", vart_sav: 16 },
    MeresSor { eset: "tajolas_1", mod_ertek: "resolution", fajlnev: "tajolas1.jpg", felirat: "", cimkek: &[], szelesseg: Some(40), magassag: Some(30), tajolas: 1, vart_szoveg: "40x30", vart_sav: 16 },
    MeresSor { eset: "tajolas_2", mod_ertek: "resolution", fajlnev: "tajolas2.jpg", felirat: "", cimkek: &[], szelesseg: Some(40), magassag: Some(30), tajolas: 2, vart_szoveg: "40x30", vart_sav: 16 },
    MeresSor { eset: "tajolas_3", mod_ertek: "resolution", fajlnev: "tajolas3.jpg", felirat: "", cimkek: &[], szelesseg: Some(40), magassag: Some(30), tajolas: 3, vart_szoveg: "40x30", vart_sav: 16 },
    MeresSor { eset: "tajolas_4", mod_ertek: "resolution", fajlnev: "tajolas4.jpg", felirat: "", cimkek: &[], szelesseg: Some(40), magassag: Some(30), tajolas: 4, vart_szoveg: "40x30", vart_sav: 16 },
    MeresSor { eset: "tajolas_5", mod_ertek: "resolution", fajlnev: "tajolas5.jpg", felirat: "", cimkek: &[], szelesseg: Some(40), magassag: Some(30), tajolas: 5, vart_szoveg: "30x40", vart_sav: 16 },
    MeresSor { eset: "tajolas_6", mod_ertek: "resolution", fajlnev: "tajolas6.jpg", felirat: "", cimkek: &[], szelesseg: Some(40), magassag: Some(30), tajolas: 6, vart_szoveg: "30x40", vart_sav: 16 },
    MeresSor { eset: "tajolas_7", mod_ertek: "resolution", fajlnev: "tajolas7.jpg", felirat: "", cimkek: &[], szelesseg: Some(40), magassag: Some(30), tajolas: 7, vart_szoveg: "30x40", vart_sav: 16 },
    MeresSor { eset: "tajolas_8", mod_ertek: "resolution", fajlnev: "tajolas8.jpg", felirat: "", cimkek: &[], szelesseg: Some(40), magassag: Some(30), tajolas: 8, vart_szoveg: "30x40", vart_sav: 16 },
    MeresSor { eset: "tajolas_0", mod_ertek: "resolution", fajlnev: "ures.jpg", felirat: "", cimkek: &[], szelesseg: Some(40), magassag: Some(30), tajolas: 0, vart_szoveg: "40x30", vart_sav: 16 },
    MeresSor { eset: "tajolas_9", mod_ertek: "resolution", fajlnev: "ures.jpg", felirat: "", cimkek: &[], szelesseg: Some(40), magassag: Some(30), tajolas: 9, vart_szoveg: "40x30", vart_sav: 16 },
    MeresSor { eset: "hianyzo_meret", mod_ertek: "resolution", fajlnev: "nyers.cr2", felirat: "Nyers", cimkek: &["alpha", " beta"], szelesseg: None, magassag: None, tajolas: 1, vart_szoveg: "", vart_sav: 16 },
    MeresSor { eset: "hianyzo_szelesseg", mod_ertek: "resolution", fajlnev: "tajolas6.jpg", felirat: "", cimkek: &[], szelesseg: None, magassag: Some(30), tajolas: 6, vart_szoveg: "", vart_sav: 16 },
    MeresSor { eset: "hianyzo_magassag", mod_ertek: "resolution", fajlnev: "tajolas1.jpg", felirat: "", cimkek: &[], szelesseg: Some(40), magassag: None, tajolas: 1, vart_szoveg: "", vart_sav: 16 },
    MeresSor { eset: "nulla_szelesseg", mod_ertek: "resolution", fajlnev: "tajolas1.jpg", felirat: "", cimkek: &[], szelesseg: Some(0), magassag: Some(30), tajolas: 1, vart_szoveg: "", vart_sav: 16 },
    MeresSor { eset: "nulla_magassag", mod_ertek: "resolution", fajlnev: "tajolas6.jpg", felirat: "", cimkek: &[], szelesseg: Some(40), magassag: Some(0), tajolas: 6, vart_szoveg: "", vart_sav: 16 },
    MeresSor { eset: "ervenytelen_mod", mod_ertek: "hibas-tarolt-ertek", fajlnev: "nyaralas.jpg", felirat: "Tópart", cimkek: &["család", "nyaralás", "2026"], szelesseg: Some(40), magassag: Some(30), tajolas: 6, vart_szoveg: "", vart_sav: 16 },
];

pub const PICASAPY_MENU: &[(&str, &str)] = &[
    ("menuViewThumbCaptionNone", "none"),
    ("menuViewThumbCaptionFilename", "filename"),
    ("menuViewThumbCaptionCaption", "caption"),
    ("menuViewThumbCaptionTags", "tags"),
    ("menuViewThumbCaptionResolution", "resolution"),
];

pub const PICASAPY_TAROLAS: &[(&str, &str, &str, &str)] = &[
    ("alap", "", "none", "tags"),
    ("ervenyes", "filename", "filename", "caption"),
    ("ervenytelen", "hibas-tarolt-ertek", "hibas-tarolt-ertek", "hibas-tarolt-ertek"),
];
