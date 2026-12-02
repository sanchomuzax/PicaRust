use pr_scan::elso_inditas::{
    kezdo_mappak, ElsoInditasValasztas, PlatformBemenet, TildeFeloldasiHiba, XdgMappak,
};

#[path = "adatok/elso_inditas_picasapy.rs"]
mod meresi_mintak;

fn mert_minta(nev: &str) -> Vec<String> {
    meresi_mintak::PICASAPY_MERESI_MINTAK
        .iter()
        .find(|(minta_nev, _)| *minta_nev == nev)
        .map_or_else(Vec::new, |(_, mappak)| {
            mappak.iter().map(|mappa| (*mappa).to_owned()).collect()
        })
}

fn mert_kivetel(nev: &str) -> &'static str {
    meresi_mintak::PICASAPY_KIVETELEK
        .iter()
        .find(|(minta_nev, _)| *minta_nev == nev)
        .map_or("", |(_, hibatipus)| hibatipus)
}

#[test]
fn meresi_tabla_az_indulasi_beallitasi_mintakat_is_tartalmazza() {
    assert_eq!(
        meresi_mintak::PICASAPY_KIHAGYAS_BEALLITAS_KULCSA,
        "startup/skipinitialscan"
    );
    assert_eq!(meresi_mintak::PICASAPY_KIHAGYAS_BEALLITAS_ERTEKE, "true");
    assert!(!meresi_mintak::PICASAPY_KIHAGYAS_MERESI_MINTAK.is_empty());
    assert!(!meresi_mintak::PICASAPY_ELSO_IND_MERESI_MINTAK.is_empty());
}

#[test]
fn linux_ismeretlen_tilde_hibat_ad_letezo_kepek_es_asztal_mellett() {
    let linux = PlatformBemenet::Linux {
        home: "/home/felhasznalo",
        csatolasok: &[],
    };
    let letezo_xdg_mappak = ["/home/felhasznalo/Pictures", "/home/felhasznalo/Desktop"];
    assert!(letezo_xdg_mappak.contains(&"/home/felhasznalo/Pictures"));
    assert!(letezo_xdg_mappak.contains(&"/home/felhasznalo/Desktop"));

    let eredmenyek = [
        ("~\\Documents", "linux_xdg_tilde_visszaperjellel"),
        ("~ismeretlen/Képek", "linux_xdg_ismeretlen_felhasznalo"),
    ]
    .into_iter()
    .map(|(dokumentumok, minta)| {
        assert_eq!(mert_kivetel(minta), "RuntimeError");
        kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            linux,
            XdgMappak {
                dokumentumok: Some(dokumentumok),
                kepek: Some("/home/felhasznalo/Pictures"),
                asztal: Some("/home/felhasznalo/Desktop"),
            },
            |utvonal| letezo_xdg_mappak.contains(&utvonal),
            |_| None,
        )
    })
    .collect::<Vec<_>>();
    assert_eq!(
        eredmenyek,
        vec![Err(TildeFeloldasiHiba), Err(TildeFeloldasiHiba),]
    );
}

#[test]
fn windows_username_donti_el_a_tilde_feloldasat() {
    let windows = PlatformBemenet::Windows {
        home: r"D:\Users\x",
        username: Some("y"),
        meghajtok: &[],
    };
    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            windows,
            XdgMappak {
                dokumentumok: Some("~y/P"),
                kepek: None,
                asztal: None,
            },
            |utvonal| utvonal == r"D:\Users\x\P",
            |_| None,
        ),
        Ok(mert_minta("windows_xdg_tilde_username_home_nev_elter"))
    );

    assert_eq!(
        mert_kivetel("windows_xdg_tilde_username_nem_egyezik"),
        "RuntimeError"
    );
    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            windows,
            XdgMappak {
                dokumentumok: Some("~z/P"),
                kepek: None,
                asztal: None,
            },
            |_| false,
            |_| None,
        ),
        Err(TildeFeloldasiHiba)
    );
}
