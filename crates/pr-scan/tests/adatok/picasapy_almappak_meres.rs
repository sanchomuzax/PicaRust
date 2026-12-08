const PICASAPY_ALMAPPAK_FA: &[(&str, &str, &str)] = &[
    ("fajl", "felhasznalo/dupla/cel/kep.jpg", ""),
    ("link", "felhasznalo/dupla/a_link", "@felhasznalo/dupla/cel"),
    ("link", "felhasznalo/dupla/b_link", "@felhasznalo/dupla/cel"),
    ("fajl", "felhasznalo/link_es_valodi/z_valodi/kep.jpg", ""),
    ("link", "felhasznalo/link_es_valodi/a_link", "@felhasznalo/link_es_valodi/z_valodi"),
];
const PICASAPY_ALMAPPAK_MERES: &[(&str, &str, &str)] = &[
    ("almappak_dupla_link", "felhasznalo/dupla", "felhasznalo/dupla/a_link|kep.jpg"),
    ("almappak_link_es_valodi", "felhasznalo/link_es_valodi", "felhasznalo/link_es_valodi/a_link|kep.jpg"),
];
const PICASAPY_ALMAPPAK_UTVONAL_MERES: &[(&str, bool)] = &[
    ("/proc", true),
    ("/sys", true),
    ("/usr", true),
    ("/usrbin", false),
    ("/tmp", false),
    ("felhasznalo/proc", true),
    ("felhasznalo/sys", true),
    ("felhasznalo/usr", true),
    ("felhasznalo/tmp", false),
];
