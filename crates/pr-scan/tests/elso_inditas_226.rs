use pr_scan::elso_inditas::{
    kezdo_mappak, Csatolas, CsatolasiGyoker, ElsoInditasValasztas, PlatformBemenet,
    TildeFeloldasiHiba, XdgMappak,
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
fn meresi_tabla_a_windows_ntpath_mintakat_is_tartalmazza() {
    assert!(!meresi_mintak::PICASAPY_WINDOWS_SPLITDRIVE_MERESI_MINTAK.is_empty());
    assert!(!meresi_mintak::PICASAPY_WINDOWS_JOIN_MERESI_MINTAK.is_empty());
    assert!(!meresi_mintak::PICASAPY_WINDOWS_EXPANDUSER_MERESI_MINTAK.is_empty());
}

#[test]
fn linux_ismeretlen_tilde_hibat_ad_letezo_kepek_es_asztal_mellett() {
    let linux = PlatformBemenet::Linux {
        home: "/home/felhasznalo",
        csatolasok: &[],
    };
    let letezo_xdg_mappak = ["/home/felhasznalo/Pictures", "/home/felhasznalo/Desktop"];

    for (minta, xdg) in [
        (
            "linux_xdg_tilde_visszaperjellel",
            XdgMappak {
                dokumentumok: Some("~\\Documents"),
                kepek: Some("/home/felhasznalo/Pictures"),
                asztal: Some("/home/felhasznalo/Desktop"),
            },
        ),
        (
            "linux_xdg_ismeretlen_felhasznalo",
            XdgMappak {
                dokumentumok: Some("~ismeretlen/Képek"),
                kepek: Some("/home/felhasznalo/Pictures"),
                asztal: Some("/home/felhasznalo/Desktop"),
            },
        ),
        (
            "linux_xdg_ismeretlen_felhasznalo_kepek",
            XdgMappak {
                dokumentumok: None,
                kepek: Some("~ismeretlen/Képek"),
                asztal: Some("/home/felhasznalo/Desktop"),
            },
        ),
        (
            "linux_xdg_ismeretlen_felhasznalo_asztal",
            XdgMappak {
                dokumentumok: None,
                kepek: None,
                asztal: Some("~ismeretlen/Asztal"),
            },
        ),
    ] {
        assert_eq!(mert_kivetel(minta), "RuntimeError", "{minta}");
        let eredmeny = kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            linux,
            xdg,
            |utvonal| letezo_xdg_mappak.contains(&utvonal),
            |_| None,
        );
        assert_eq!(eredmeny, Err(TildeFeloldasiHiba), "{minta}");
    }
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

    for (minta, xdg) in [
        (
            "windows_xdg_tilde_username_nem_egyezik",
            XdgMappak {
                dokumentumok: Some("~z/P"),
                kepek: None,
                asztal: None,
            },
        ),
        (
            "windows_xdg_tilde_username_nem_egyezik_kepek",
            XdgMappak {
                dokumentumok: None,
                kepek: Some("~z/P"),
                asztal: None,
            },
        ),
        (
            "windows_xdg_tilde_username_nem_egyezik_asztal",
            XdgMappak {
                dokumentumok: None,
                kepek: None,
                asztal: Some("~z/P"),
            },
        ),
    ] {
        assert_eq!(mert_kivetel(minta), "RuntimeError", "{minta}");
        assert_eq!(
            kezdo_mappak(
                ElsoInditasValasztas::Szuku,
                windows,
                xdg,
                |_| false,
                |_| None
            ),
            Err(TildeFeloldasiHiba),
            "{minta}"
        );
    }
}

#[test]
fn windows_gyoker_unc_es_zaro_perjeles_home_tilde_egyezik_a_meressel() {
    for (minta, home, username, dokumentumok) in [
        (
            "windows_xdg_tilde_gyoker_hianyzo_username",
            r"C:\",
            None,
            "~y/P",
        ),
        (
            "windows_xdg_tilde_unc_hianyzo_username",
            r"\\srv\share",
            None,
            "~y/P",
        ),
        (
            "windows_xdg_tilde_zaro_perjel_username_x",
            r"D:\Users\x\",
            Some("x"),
            "~y/P",
        ),
    ] {
        assert_eq!(mert_kivetel(minta), "RuntimeError", "{minta}");
        let eredmeny = kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            PlatformBemenet::Windows {
                home,
                username,
                meghajtok: &[],
            },
            XdgMappak {
                dokumentumok: Some(dokumentumok),
                kepek: None,
                asztal: None,
            },
            |_| true,
            |_| None,
        );
        assert_eq!(eredmeny, Err(TildeFeloldasiHiba), "{minta}");
    }

    for (minta, home, username, dokumentumok, vart_ut) in [
        (
            "windows_xdg_tilde_gyoker_ures_username",
            r"C:\",
            Some(""),
            "~y/P",
            r"C:\y\P",
        ),
        (
            "windows_xdg_tilde_unc_ures_username",
            r"\\srv\share",
            Some(""),
            "~y/P",
            r"\\srv\share\y\P",
        ),
        (
            "windows_xdg_tilde_zaro_perjel_ures_username",
            r"D:\Users\x\",
            Some(""),
            "~y/P",
            r"D:\Users\x\y\P",
        ),
        (
            "windows_xdg_tilde_zaro_perjel_sajat_username",
            r"D:\Users\x\",
            Some("x"),
            "~x/P",
            r"D:\Users\x\P",
        ),
    ] {
        let eredmeny = kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            PlatformBemenet::Windows {
                home,
                username,
                meghajtok: &[],
            },
            XdgMappak {
                dokumentumok: Some(dokumentumok),
                kepek: None,
                asztal: None,
            },
            |utvonal| utvonal == vart_ut,
            |_| None,
        );
        assert_eq!(eredmeny, Ok(mert_minta(minta)), "{minta}");
    }
}

#[test]
fn linux_szeles_csak_a_kozvetlen_csatolasi_gyerekeket_fogadja_el() {
    let mely_csatolasok = [
        Csatolas {
            gyoker: CsatolasiGyoker::RunMedia,
            utvonal: "/run/media/felhasznalo/usb",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Media,
            utvonal: "/media/felhasznalo/sub",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Media,
            utvonal: "/media/felhasznalo/sub/x",
        },
    ];
    let letezo = [
        "/home/felhasznalo",
        "/media/felhasznalo/sub",
        "/media/felhasznalo/sub/x",
        "/run/media/felhasznalo/usb",
    ];
    let eredmeny = kezdo_mappak(
        ElsoInditasValasztas::Szeles,
        PlatformBemenet::Linux {
            home: "/home/felhasznalo",
            csatolasok: &mely_csatolasok,
        },
        XdgMappak::default(),
        |utvonal| letezo.contains(&utvonal),
        |_| None,
    );
    assert_eq!(
        eredmeny,
        Ok(mert_minta("linux_szeles_mely_csatolas_kizarva"))
    );

    let gyoker_csatolasok = [
        Csatolas {
            gyoker: CsatolasiGyoker::RunMedia,
            utvonal: "/run/media/usb",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Media,
            utvonal: "/media/kulso",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Media,
            utvonal: "/media/kulso/x",
        },
    ];
    let gyoker_letezo = ["/", "/media/kulso", "/media/kulso/x", "/run/media/usb"];
    let gyoker_eredmeny = kezdo_mappak(
        ElsoInditasValasztas::Szeles,
        PlatformBemenet::Linux {
            home: "/",
            csatolasok: &gyoker_csatolasok,
        },
        XdgMappak::default(),
        |utvonal| gyoker_letezo.contains(&utvonal),
        |_| None,
    );
    assert_eq!(
        gyoker_eredmeny,
        Ok(mert_minta("linux_szeles_home_gyoker_mely_csatolas_kizarva"))
    );
}
