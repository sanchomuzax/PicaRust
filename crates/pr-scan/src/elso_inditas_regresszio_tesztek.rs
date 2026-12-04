use super::super::{normalizal_windows, ut_abszolut_e, utvonal_osszeilleszt};
use super::*;
use std::cell::RefCell;

fn windows_szuku_xdg(
    home: &str,
    xdg: XdgMappak<'_>,
    letezik: impl Fn(&str) -> bool,
) -> Vec<String> {
    kezdo_mappak(
        ElsoInditasValasztas::Szuku,
        PlatformBemenet::Windows {
            home,
            username: Some("felhasznalo"),
            meghajtok: &[],
        },
        xdg,
        letezik,
        |_| None,
    )
}

#[test]
fn windows_utvonal_normalizalas_a_futtatott_picasapy_es_purepath_szerint() {
    for (bemenet, vart) in [
        ("C:foo", "C:foo"),
        (r"\\x", r"\\x"),
        ("//", r"\\"),
        ("\\\\x\\", "\\\\x\\"),
        (r"\\srv\.\x/user", r"\\srv\.\x\user"),
        ("C:/", "C:\\"),
    ] {
        assert_eq!(normalizal_windows(bemenet), vart, "{bemenet:?}");
    }
    for (utvonal, abszolut) in [
        (r"\\x", false),
        (r"\\", false),
        ("\\\\x\\", false),
        ("C:/", true),
    ] {
        let normalizalt = normalizal_windows(utvonal);
        assert_eq!(ut_abszolut_e(&normalizalt, true), abszolut, "{utvonal:?}");
    }
    assert!(!ut_abszolut_e(r"\x", true));

    assert_eq!(
        windows_szuku_xdg(
            r"D:\h",
            XdgMappak {
                dokumentumok: Some("C:y"),
                kepek: None,
                asztal: None,
            },
            |utvonal| utvonal == "C:y",
        ),
        mert_minta("windows_xdg_meghajto_relativ_c_y")
    );
    assert_eq!(
        windows_szuku_xdg(
            r"\\srv\sh\u",
            XdgMappak {
                dokumentumok: Some(r"\user"),
                kepek: None,
                asztal: None,
            },
            |utvonal| utvonal == r"\\srv\sh\user",
        ),
        mert_minta("windows_xdg_unc_home_gyokeres")
    );
    assert_eq!(
        windows_szuku_xdg(
            r"D:\h",
            XdgMappak {
                dokumentumok: Some(r"\\srv\.\x/user"),
                kepek: None,
                asztal: None,
            },
            |utvonal| utvonal == r"\\srv\.\x\user",
        ),
        mert_minta("windows_xdg_unc_pont_megosztas")
    );
    assert_eq!(
        windows_szuku_xdg(
            r"D:\h",
            XdgMappak {
                dokumentumok: None,
                kepek: None,
                asztal: Some("//"),
            },
            |utvonal| utvonal == r"\\",
        ),
        mert_minta("windows_xdg_csupasz_unc_asztal")
    );
    assert_eq!(
        windows_szuku_xdg(
            r"D:\h",
            XdgMappak {
                dokumentumok: Some("//server/share"),
                kepek: None,
                asztal: None,
            },
            |utvonal| utvonal == "\\\\server\\share\\",
        ),
        mert_minta("windows_xdg_perjeles_unc")
    );
    assert_eq!(
        windows_szuku_xdg(
            r"D:\Users\felhasznalo",
            XdgMappak {
                dokumentumok: Some("~felhasznalo2/Pictures"),
                kepek: None,
                asztal: None,
            },
            |utvonal| utvonal == r"D:\Users\felhasznalo2\Pictures",
        ),
        mert_minta("windows_xdg_tilde_masik_felhasznalo")
    );
    assert_eq!(utvonal_osszeilleszt(r"D:\h", "C:y", true), "C:y");
    assert_eq!(
        utvonal_osszeilleszt(r"\\srv\sh\u", r"\user", true),
        r"\\srv\sh\user"
    );
}

#[test]
fn windows_tilde_a_username_es_home_nev_eltereset_a_meres_szerint_oldja_fel() {
    let username = PlatformBemenet::Windows {
        home: r"D:\Users\x",
        username: Some("y"),
        meghajtok: &[],
    };
    let xdg = XdgMappak {
        dokumentumok: Some("~y/P"),
        kepek: None,
        asztal: None,
    };
    assert_eq!(
        super::kezdo_mappak_eredmeny(
            ElsoInditasValasztas::Szuku,
            username,
            xdg,
            |utvonal| utvonal == r"D:\Users\x\P",
            |_| None,
        ),
        Ok(super::mert_minta(
            "windows_xdg_tilde_username_home_nev_elter"
        ))
    );

    let nem_egyezik = super::kezdo_mappak_eredmeny(
        ElsoInditasValasztas::Szuku,
        username,
        XdgMappak {
            dokumentumok: Some("~z/P"),
            kepek: None,
            asztal: None,
        },
        |_| false,
        |_| None,
    );
    assert_eq!(
        super::mert_kivetel("windows_xdg_tilde_username_nem_egyezik"),
        "RuntimeError"
    );
    assert_eq!(nem_egyezik, Err(super::TildeFeloldasiHiba));
}

#[test]
fn linux_szeles_hianyzo_homeot_kihagyja() {
    let kerdezett = RefCell::new(Vec::new());
    assert_eq!(
        kezdo_mappak(
            ElsoInditasValasztas::Szeles,
            PlatformBemenet::Linux {
                home: "/home/felhasznalo-nincs",
                csatolasok: &[],
            },
            XdgMappak::default(),
            |utvonal| {
                kerdezett.borrow_mut().push(utvonal.to_owned());
                false
            },
            |_| None,
        ),
        mert_minta("linux_szeles_hianyzo_home")
    );
    assert_eq!(&*kerdezett.borrow(), &["/home/felhasznalo-nincs"]);
}

#[test]
fn linux_home_csatolaskent_nem_ismetlodik() {
    let csatolasok = [Csatolas {
        gyoker: CsatolasiGyoker::Media,
        utvonal: "/media/felhasznalo/felhasznalo",
    }];
    let letezo = kezdo_mappak(
        ElsoInditasValasztas::Szeles,
        PlatformBemenet::Linux {
            home: "/media/felhasznalo/felhasznalo",
            csatolasok: &csatolasok,
        },
        XdgMappak::default(),
        |utvonal| utvonal == "/media/felhasznalo/felhasznalo",
        |_| None,
    );
    assert_eq!(letezo, mert_minta("linux_szeles_home_dupla_csatolaskent"));
}

#[test]
fn linux_tilde_es_xdg_strip_minta_ellenorzi_a_lekerdezett_utakat() {
    let linux = PlatformBemenet::Linux {
        home: "/home/felhasznalo",
        csatolasok: &[],
    };
    let kerdezett = RefCell::new(Vec::new());
    let csapda = kezdo_mappak(
        ElsoInditasValasztas::Szuku,
        linux,
        XdgMappak {
            dokumentumok: Some("~\\Documents"),
            kepek: None,
            asztal: None,
        },
        |utvonal| {
            kerdezett.borrow_mut().push(utvonal.to_owned());
            utvonal == "/home/\\Documents"
        },
        |nev| Some(format!("/home/{nev}")),
    );
    assert_eq!(csapda, vec!["/home/\\Documents"]);
    assert_eq!(
        kerdezett.borrow().first().map(String::as_str),
        Some("/home/\\Documents")
    );
    assert!(!kerdezett
        .borrow()
        .iter()
        .any(|utvonal| utvonal == "/home/felhasznalo/Documents"));
}

#[test]
fn linux_xdg_strip_vezerlokaraktereket_es_ures_erteket_kezel() {
    let linux = PlatformBemenet::Linux {
        home: "/home/felhasznalo",
        csatolasok: &[],
    };
    let kerdezett = RefCell::new(Vec::new());
    let dokumentumok = kezdo_mappak(
        ElsoInditasValasztas::Szuku,
        linux,
        XdgMappak {
            dokumentumok: Some(" \x1c/home/felhasznalo/Documents\x1c "),
            kepek: Some("\x1c \x1c"),
            asztal: None,
        },
        |utvonal| {
            kerdezett.borrow_mut().push(utvonal.to_owned());
            matches!(
                utvonal,
                "/home/felhasznalo/Documents"
                    | "/home/felhasznalo/Pictures"
                    | "/home/felhasznalo/Desktop"
            )
        },
        |_| None,
    );
    assert_eq!(
        dokumentumok,
        vec![
            "/home/felhasznalo/Documents",
            "/home/felhasznalo/Pictures",
            "/home/felhasznalo/Desktop",
        ]
    );
    assert_eq!(
        &*kerdezett.borrow(),
        &[
            "/home/felhasznalo/Documents",
            "/home/felhasznalo/Pictures",
            "/home/felhasznalo/Desktop",
        ]
    );
}

#[test]
fn ismeretlen_linux_tilde_hibat_ad_a_jelenlegi_home_helyett() {
    let felhasznalo_nevek = RefCell::new(Vec::new());
    let kerdezett = RefCell::new(Vec::new());
    let mappak = super::kezdo_mappak_eredmeny(
        ElsoInditasValasztas::Szuku,
        PlatformBemenet::Linux {
            home: "/home/felhasznalo",
            csatolasok: &[],
        },
        XdgMappak {
            dokumentumok: Some("~ismeretlen/Képek"),
            kepek: None,
            asztal: None,
        },
        |utvonal| {
            kerdezett.borrow_mut().push(utvonal.to_owned());
            false
        },
        |nev| {
            felhasznalo_nevek.borrow_mut().push(nev.to_owned());
            None
        },
    );
    assert_eq!(mappak, Err(super::TildeFeloldasiHiba));
    assert_eq!(&*felhasznalo_nevek.borrow(), &["ismeretlen"]);
    assert!(kerdezett.borrow().is_empty());
}
