use super::meresi_mintak::{
    PICASAPY_ELSO_IND_MERESI_MINTAK, PICASAPY_KIHAGYAS_BEALLITAS_ERTEKE,
    PICASAPY_KIHAGYAS_BEALLITAS_KULCSA, PICASAPY_KIHAGYAS_MERESI_MINTAK, PICASAPY_KIVETELEK,
    PICASAPY_MERESI_MINTAK,
};
use super::{
    elso_inditas_allapot, kezdo_mappak as kezdo_mappak_eredmeny, kihagyas_beallitva,
    migracio_erzekelt, Csatolas, CsatolasiGyoker, ElsoInditasValasztas, PlatformBemenet,
    TildeFeloldasiHiba, XdgMappak, KIHAGYAS_BEALLITAS_ERTEKE, KIHAGYAS_BEALLITAS_KULCSA,
};
use crate::watched::{read_watched_folders, write_watched_folders};
use std::cell::RefCell;

fn kezdo_mappak(
    valasztas: ElsoInditasValasztas,
    platform: PlatformBemenet<'_>,
    xdg: XdgMappak<'_>,
    mappa_letezik: impl Fn(&str) -> bool,
    felhasznalo_home: impl Fn(&str) -> Option<String>,
) -> Vec<String> {
    let eredmeny = kezdo_mappak_eredmeny(valasztas, platform, xdg, mappa_letezik, felhasznalo_home);
    assert!(
        eredmeny.is_ok(),
        "a sikeres mérési minta feloldása hibát adott"
    );
    eredmeny.unwrap_or_default()
}

fn mert_minta(nev: &str) -> Vec<String> {
    let minta = PICASAPY_MERESI_MINTAK
        .iter()
        .find(|(minta_nev, _)| *minta_nev == nev);
    assert!(
        minta.is_some(),
        "Nincs ilyen futtatott PicasaPy-minta: {nev}"
    );
    let Some((_, mappak)) = minta else {
        return Vec::new();
    };
    mappak.iter().map(|mappa| (*mappa).to_owned()).collect()
}

fn mert_kivetel(nev: &str) -> &'static str {
    let kivetel = PICASAPY_KIVETELEK
        .iter()
        .find(|(minta_nev, _)| *minta_nev == nev);
    assert!(
        kivetel.is_some(),
        "Nincs ilyen futtatott PicasaPy-kivétel: {nev}"
    );
    kivetel.map_or("", |(_, tipus)| *tipus)
}

fn letezik_e(letezo_mappak: &[&str], utvonal: &str) -> bool {
    letezo_mappak.contains(&utvonal)
}

#[test]
fn teljes_gep_mappalistaja_egyezik_a_futtatott_picasapyval() {
    let meghajtok = [r"C:\", r"E:\", r"Z:\"];
    let windows = PlatformBemenet::Windows {
        home: r"C:\Users\felhasznalo",
        username: Some("felhasznalo"),
        meghajtok: &meghajtok,
    };
    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szeles,
            windows,
            XdgMappak::default(),
            |_| false,
            |_| None,
        ),
        mert_minta("windows_szeles")
    );

    let csatolasok = [
        Csatolas {
            gyoker: CsatolasiGyoker::RunMedia,
            utvonal: "/run/media/felhasznalo/usb",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Mnt,
            utvonal: "/mnt/pelda",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Media,
            utvonal: "/media/masik-felhasznalo/idegen",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Media,
            utvonal: "/media/felhasznalo/kulso",
        },
    ];
    let linux = PlatformBemenet::Linux {
        home: "/home/felhasznalo",
        csatolasok: &csatolasok,
    };
    let letezo = [
        "/home/felhasznalo",
        "/media/felhasznalo/kulso",
        "/media/masik-felhasznalo/idegen",
        "/mnt/pelda",
        "/run/media/felhasznalo/usb",
    ];
    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szeles,
            linux,
            XdgMappak::default(),
            |utvonal| letezik_e(&letezo, utvonal),
            |_| None,
        ),
        mert_minta("linux_szeles")
    );
}

#[test]
fn szuku_valasztas_mappalistaja_egyezik_a_mertekkel() {
    let meghajtok = [r"C:\"];
    let windows = PlatformBemenet::Windows {
        home: r"C:\Users\felhasznalo",
        username: Some("felhasznalo"),
        meghajtok: &meghajtok,
    };
    let windows_letezo = [
        r"C:\Users\felhasznalo\Documents",
        r"C:\Users\felhasznalo\Pictures",
    ];
    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            windows,
            XdgMappak::default(),
            |utvonal| letezik_e(&windows_letezo, utvonal),
            |_| None,
        ),
        mert_minta("windows_szuku_hianyzo_asztal")
    );

    let linux = PlatformBemenet::Linux {
        home: "/home/felhasznalo",
        csatolasok: &[],
    };
    let angol_mappak = [
        "/home/felhasznalo/Documents",
        "/home/felhasznalo/Pictures",
        "/home/felhasznalo/Desktop",
    ];
    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            linux,
            XdgMappak::default(),
            |utvonal| letezik_e(&angol_mappak, utvonal),
            |_| None,
        ),
        mert_minta("linux_szuku_angol_alapnevek")
    );

    let nem_angol = XdgMappak {
        dokumentumok: Some("/home/felhasznalo/Dokumentumok"),
        kepek: Some("/home/felhasznalo/Képek"),
        asztal: Some("/home/felhasznalo/Asztal"),
    };
    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            linux,
            nem_angol,
            |utvonal| utvonal == "/home/felhasznalo/Dokumentumok",
            |_| None,
        ),
        mert_minta("linux_szuku_nem_angol_hianyzo_kepek_asztal")
    );
}

#[test]
fn xdg_utvonalak_picasapy_path_alakra_normalizalodnak() {
    let linux = PlatformBemenet::Linux {
        home: "/home/felhasznalo",
        csatolasok: &[],
    };
    let angol_mappak = [
        "/home/felhasznalo/Documents",
        "/home/felhasznalo/Pictures",
        "/home/felhasznalo/Desktop",
    ];
    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            linux,
            XdgMappak {
                dokumentumok: Some("~"),
                kepek: Some("~/"),
                asztal: None,
            },
            |utvonal| utvonal == "/home/felhasznalo" || letezik_e(&angol_mappak, utvonal),
            |_| None,
        ),
        mert_minta("linux_xdg_tilde_es_tilde_perjellel")
    );

    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            linux,
            XdgMappak {
                dokumentumok: Some("~felhasznalo-masik/Képek"),
                kepek: None,
                asztal: None,
            },
            |utvonal| {
                utvonal == "/home/felhasznalo-masik/Képek" || letezik_e(&angol_mappak, utvonal)
            },
            |felhasznalo| (felhasznalo == "felhasznalo-masik")
                .then(|| "/home/felhasznalo-masik".to_owned()),
        ),
        mert_minta("linux_xdg_masik_felhasznalo")
    );

    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            linux,
            XdgMappak {
                dokumentumok: Some("Photos"),
                kepek: Some("./Other/Pictures"),
                asztal: Some("Asztal/"),
            },
            |utvonal| {
                matches!(
                    utvonal,
                    "/home/felhasznalo/Photos"
                        | "/home/felhasznalo/Other/Pictures"
                        | "/home/felhasznalo/Asztal"
                )
            },
            |_| None,
        ),
        mert_minta("linux_xdg_relativ_pont_es_zaro_perjel")
    );

    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            linux,
            XdgMappak {
                dokumentumok: Some("//home//felhasznalo/./Documents/"),
                kepek: None,
                asztal: None,
            },
            |utvonal| {
                utvonal == "//home/felhasznalo/Documents" || letezik_e(&angol_mappak, utvonal)
            },
            |_| None,
        ),
        mert_minta("linux_xdg_dupla_perjel_pont_es_zaro_perjel")
    );

    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            linux,
            XdgMappak {
                dokumentumok: None,
                kepek: None,
                asztal: Some("/home/felhasznalo/"),
            },
            |utvonal| utvonal == "/home/felhasznalo" || letezik_e(&angol_mappak, utvonal),
            |_| None,
        ),
        mert_minta("linux_xdg_home_zaro_perjel_asztal")
    );

    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            linux,
            XdgMappak {
                dokumentumok: None,
                kepek: Some("/home/felhasználó/Képek"),
                asztal: None,
            },
            |utvonal| {
                utvonal == "/home/felhasználó/Képek" || letezik_e(&angol_mappak, utvonal)
            },
            |_| None,
        ),
        mert_minta("linux_xdg_ekezetes_utvonal")
    );
}

#[test]
fn windows_xdg_utvonalak_normalizalodnak_es_a_lekerdezo_ezt_kapja() {
    let windows = PlatformBemenet::Windows {
        home: r"C:\Users\felhasznalo",
        username: Some("felhasznalo"),
        meghajtok: &[],
    };
    let mappak = [
        r"C:\Users\felhasznalo\Documents",
        r"C:\Users\felhasznalo\Pictures",
    ];
    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            windows,
            XdgMappak {
                dokumentumok: Some("C:/Users//felhasznalo/./Documents/"),
                kepek: None,
                asztal: None,
            },
            |utvonal| letezik_e(&mappak, utvonal),
            |_| None,
        ),
        mert_minta("windows_xdg_perjeles_normalizalasa")
    );

    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szuku,
            windows,
            XdgMappak {
                dokumentumok: Some("\\\\server\\share\\Fotos\\"),
                kepek: None,
                asztal: None,
            },
            |utvonal| utvonal == r"\\server\share\Fotos" || letezik_e(&mappak, utvonal),
            |_| None,
        ),
        mert_minta("windows_xdg_unc")
    );
}

#[test]
fn linux_csatolasok_picasapy_sorrendben_kerulnek_a_listaba() {
    let csatolasok = [
        Csatolas {
            gyoker: CsatolasiGyoker::RunMedia,
            utvonal: "/run/media/felhasznalo/usb",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Media,
            utvonal: "/media/masik-felhasznalo/idegen",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Mnt,
            utvonal: "/mnt/felhasznalo/ignoralt",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Media,
            utvonal: "/media/felhasznalo/kulso",
        },
    ];
    let linux = PlatformBemenet::Linux {
        home: "/home/felhasznalo/",
        csatolasok: &csatolasok,
    };
    let letezo = [
        "/home/felhasznalo",
        "/media/felhasznalo/kulso",
        "/media/masik-felhasznalo/idegen",
        "/mnt/felhasznalo/ignoralt",
        "/run/media/felhasznalo/usb",
    ];
    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szeles,
            linux,
            XdgMappak::default(),
            |utvonal| letezik_e(&letezo, utvonal),
            |_| None,
        ),
        mert_minta("linux_szeles")
    );

    let csatolasok = [
        Csatolas {
            gyoker: CsatolasiGyoker::RunMedia,
            utvonal: "/run/media/felhasznalo/usb",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Media,
            utvonal: "/media/felhasznalo/dupla",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Media,
            utvonal: "/media/felhasznalo/dupla",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Media,
            utvonal: "/media/felhasznalo/sub/x",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Media,
            utvonal: "/media/felhasznalo/nem-mappa",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Mnt,
            utvonal: "/mnt/felhasznalo/ignoralt",
        },
    ];
    let linux = PlatformBemenet::Linux {
        home: "/home/felhasznalo",
        csatolasok: &csatolasok,
    };
    let letezo = [
        "/home/felhasznalo",
        "/media/felhasznalo/sub/x",
        "/media/felhasznalo/dupla",
        "/run/media/felhasznalo/usb",
        "/mnt/felhasznalo/ignoralt",
    ];
    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szeles,
            linux,
            XdgMappak::default(),
            |utvonal| letezik_e(&letezo, utvonal),
            |_| None,
        ),
        mert_minta("linux_szeles_nem_mappa_duplazas_beagyazott_sub_x_mnt")
    );

    let csatolasok = [
        Csatolas {
            gyoker: CsatolasiGyoker::RunMedia,
            utvonal: "/run/media/felhasznalo/usb",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Media,
            utvonal: "/media/felhasznalo/dupla",
        },
    ];
    let linux = PlatformBemenet::Linux {
        home: "/home/felhasznalo",
        csatolasok: &csatolasok,
    };
    let letezo = [
        "/home/felhasznalo",
        "/media/felhasznalo/dupla",
        "/run/media/felhasznalo/usb",
    ];
    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szeles,
            linux,
            XdgMappak::default(),
            |utvonal| letezik_e(&letezo, utvonal),
            |_| None,
        ),
        mert_minta("linux_szeles_forditott_bemeneti_sorrend")
    );

    let csatolasok = [
        Csatolas {
            gyoker: CsatolasiGyoker::RunMedia,
            utvonal: "/run/media/usb",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Media,
            utvonal: "/media/kulso",
        },
    ];
    let linux = PlatformBemenet::Linux {
        home: "/",
        csatolasok: &csatolasok,
    };
    let letezo = ["/", "/media/kulso", "/run/media/usb"];
    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szeles,
            linux,
            XdgMappak::default(),
            |utvonal| letezik_e(&letezo, utvonal),
            |_| None,
        ),
        mert_minta("linux_szeles_home_gyoker")
    );
}

#[test]
fn ismeretlen_tilde_hibat_ad_es_a_letezo_kepek_es_asztal_sem_kerul_vissza() {
    assert_eq!(
        mert_kivetel("linux_xdg_tilde_visszaperjellel"),
        "RuntimeError"
    );
    let linux = PlatformBemenet::Linux {
        home: "/home/felhasznalo",
        csatolasok: &[],
    };
    let letezo_xdg_mappak = [
        "/home/felhasznalo/Documents",
        "/home/felhasznalo/Pictures",
        "/home/felhasznalo/Desktop",
    ];
    let linux_esetek = [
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
    ];
    for (minta, xdg) in linux_esetek {
        assert_eq!(mert_kivetel(minta), "RuntimeError", "{minta}");
        let kerdezett = RefCell::new(Vec::new());
        let eredmeny = kezdo_mappak_eredmeny(
            ElsoInditasValasztas::Szuku,
            linux,
            xdg,
            |utvonal| {
                kerdezett.borrow_mut().push(utvonal.to_owned());
                letezik_e(&letezo_xdg_mappak, utvonal)
            },
            |_| None,
        );
        assert_eq!(eredmeny, Err(TildeFeloldasiHiba), "{minta}");
        if xdg.dokumentumok.is_some() {
            assert!(kerdezett.borrow().is_empty(), "{minta}");
        } else {
            assert!(
                !kerdezett
                    .borrow()
                    .iter()
                    .any(|u| u == "/home/felhasznalo/Desktop"),
                "{minta}"
            );
        }
    }

    let windows = PlatformBemenet::Windows {
        home: r"D:\Users\x",
        username: Some("y"),
        meghajtok: &[],
    };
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
            kezdo_mappak_eredmeny(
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
fn figyelt_mappat_a_206_iroja_menti_es_visszaolvassa_windows_listaval() {
    let meghajtok = [r"C:\", r"E:\", r"Z:\"];
    let lista = kezdo_mappak(
        ElsoInditasValasztas::Szeles,
        PlatformBemenet::Windows {
            home: r"C:\Users\felhasznalo",
            username: Some("felhasznalo"),
            meghajtok: &meghajtok,
        },
        XdgMappak::default(),
        |_| false,
        |_| None,
    );
    assert_eq!(lista, mert_minta("windows_szeles_mentes_visszaolvasas"));
    let kiirt = write_watched_folders(&lista);
    assert_eq!(read_watched_folders(&kiirt), Ok(lista));

    let csatolasok = [
        Csatolas {
            gyoker: CsatolasiGyoker::RunMedia,
            utvonal: "/run/media/felhasznalo/usb",
        },
        Csatolas {
            gyoker: CsatolasiGyoker::Media,
            utvonal: "/media/felhasznalo/kulso",
        },
    ];
    let linux_lista = kezdo_mappak(
        ElsoInditasValasztas::Szeles,
        PlatformBemenet::Linux {
            home: "/home/felhasznalo",
            csatolasok: &csatolasok,
        },
        XdgMappak::default(),
        |utvonal| {
            matches!(
                utvonal,
                "/home/felhasznalo" | "/media/felhasznalo/kulso" | "/run/media/felhasznalo/usb"
            )
        },
        |_| None,
    );
    assert_eq!(linux_lista, mert_minta("linux_szeles_mentes_visszaolvasas"));
    let kiirt = write_watched_folders(&linux_lista);
    assert_eq!(read_watched_folders(&kiirt), Ok(linux_lista));
}

#[test]
fn indulaskerdes_es_migraciojelzes_a_futtatott_picasapyval_egyezik() {
    assert_eq!(
        KIHAGYAS_BEALLITAS_KULCSA,
        PICASAPY_KIHAGYAS_BEALLITAS_KULCSA
    );
    for (nev, figyelt_db, kihagy, telepitesek, vart_kerdes, vart_migracio) in
        PICASAPY_ELSO_IND_MERESI_MINTAK
    {
        let figyeltek = vec!["/pelda".to_owned(); *figyelt_db];
        let migracio = migracio_erzekelt(*telepitesek);
        assert_eq!(migracio, *vart_migracio, "{nev}");
        let allapot = elso_inditas_allapot(&figyeltek, *kihagy, migracio);
        assert_eq!(allapot.kerdes_szukseges, *vart_kerdes, "{nev}");
        assert_eq!(allapot.migracio_erzekelve, migracio, "{nev}");
    }
}

#[test]
fn kihagyas_beallitas_es_iras_a_futtatott_picasapyval_egyezik() {
    assert_eq!(
        KIHAGYAS_BEALLITAS_KULCSA,
        PICASAPY_KIHAGYAS_BEALLITAS_KULCSA
    );
    assert_eq!(
        KIHAGYAS_BEALLITAS_ERTEKE,
        PICASAPY_KIHAGYAS_BEALLITAS_ERTEKE
    );
    for (nev, ertek, vart) in PICASAPY_KIHAGYAS_MERESI_MINTAK {
        assert_eq!(kihagyas_beallitva(*ertek), *vart, "{nev}");
    }
}

#[path = "elso_inditas_regresszio_tesztek.rs"]
mod regresszio;

#[test]
#[should_panic(expected = "Nincs ilyen futtatott PicasaPy-minta")]
fn hianyzo_meresi_mintanev_hangosan_hibazik() {
    let _ = mert_minta("hibas_mintanev");
}
