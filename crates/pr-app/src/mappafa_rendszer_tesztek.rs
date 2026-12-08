//! Az egyszerűsített fanézet rendszermappái (#342). Forrás: `picasa-mappanezet.md`
//! ("Mindkét gyökér megkapja ugyanazt az öt rendszermappát"); az egygyermekes köztes
//! szintek összevonása a PicasaPy `simplify()` mért viselkedése.

use super::*;

/// Név, útvonal, mélység, részfa-képszám: minden ág kinyitva.
type Rovid = (String, String, usize, u128);

fn bemenet(mappak: &[(&str, u128)]) -> Vec<MappaBemenet> {
    mappak
        .iter()
        .map(|&(path, count)| MappaBemenet {
            path: path.to_owned(),
            count,
        })
        .collect()
}

fn szovegek(utak: &[&str]) -> Vec<String> {
    utak.iter().map(|&ut| ut.to_owned()).collect()
}

fn lapit(fa: &HierNode) -> Vec<Rovid> {
    flatten(fa, expandable_paths(fa))
        .iter()
        .map(|s| {
            (
                s.name().to_owned(),
                s.path().to_owned(),
                s.depth(),
                s.count(),
            )
        })
        .collect()
}

fn sorok(mappak: &[(&str, u128)], figyelt: &[&str], rendszer: &[&str]) -> Vec<Rovid> {
    let fa = build_watched_hierarchy(&bemenet(mappak), &szovegek(figyelt), &szovegek(rendszer));
    lapit(&fa)
}

fn teljes_sorok(mappak: &[(&str, u128)], rendszer: &[&str]) -> Vec<Rovid> {
    let fa = build_full_hierarchy(&bemenet(mappak), &szovegek(rendszer));
    lapit(&fa)
}

fn vart(sorok: &[(&str, &str, usize, u128)]) -> Vec<Rovid> {
    sorok
        .iter()
        .map(|&(nev, ut, melyseg, db)| (nev.to_owned(), ut.to_owned(), melyseg, db))
        .collect()
}

const OT_MAPPA: &[&str] = &[
    "/home/user/Pictures",
    "/home/user/Music",
    "/home/user/Videos",
    "/home/user/Documents",
    "/home/user/Desktop",
];

#[test]
fn a_figyelt_agak_mellett_mind_az_ot_rendszermappa_megjelenik() {
    let mappak = [
        ("/keptar/alpha/egy", 2),
        ("/keptar/beta", 1),
        ("/home/user/Pictures/nyar", 3),
    ];
    assert_eq!(
        sorok(&mappak, &["/keptar/alpha"], OT_MAPPA),
        vart(&[
            ("", "", 0, 5),
            ("alpha/egy", "/keptar/alpha/egy", 1, 2),
            ("Pictures", "/home/user/Pictures", 1, 3),
            ("nyar", "/home/user/Pictures/nyar", 2, 3),
            ("Music", "/home/user/Music", 1, 0),
            ("Videos", "/home/user/Videos", 1, 0),
            ("Documents", "/home/user/Documents", 1, 0),
            ("Desktop", "/home/user/Desktop", 1, 0),
        ])
    );
}

#[test]
fn a_figyelt_agon_beluli_rendszermappa_nem_szamit_ketszer_a_gyokerben() {
    let mappak = [("/home/user/Pictures/nyar", 3)];
    assert_eq!(
        sorok(&mappak, &["/home/user"], &["/home/user/Pictures"]),
        vart(&[
            ("", "", 0, 3),
            ("user/Pictures", "/home/user/Pictures", 1, 3),
            ("nyar", "/home/user/Pictures/nyar", 2, 3),
            ("Pictures", "/home/user/Pictures", 1, 3),
            ("nyar", "/home/user/Pictures/nyar", 2, 3),
        ])
    );
}

#[test]
fn figyelt_ag_nelkul_a_teljes_fa_marad_es_a_hianyzo_rendszermappak_melle_kerulnek() {
    let mappak = [("/home/user/Pictures/nyar", 3)];
    assert_eq!(
        sorok(&mappak, &[], &["/home/user/Pictures", "/home/user/Music"]),
        vart(&[
            ("", "", 0, 3),
            ("/home/user/Pictures", "/home/user/Pictures", 1, 3),
            ("nyar", "/home/user/Pictures/nyar", 2, 3),
            ("Music", "/home/user/Music", 1, 0),
        ])
    );
}

/// A teljes fa gyökere alatti sorok: név, útvonal, részfa-képszám; mellettük a gyökér képszáma.
fn teljes_felso_szint(
    mappak: &[(&str, u128)],
    rendszer: &[&str],
) -> (u128, Vec<(String, String, u128)>) {
    let fa = build_full_hierarchy(&bemenet(mappak), &szovegek(rendszer));
    let sorok = fa
        .children()
        .iter()
        .map(|ag| (ag.name().to_owned(), ag.path().to_owned(), ag.total()))
        .collect();
    (fa.total(), sorok)
}

fn felso(sorok: &[(&str, &str, u128)]) -> Vec<(String, String, u128)> {
    sorok
        .iter()
        .map(|&(nev, ut, db)| (nev.to_owned(), ut.to_owned(), db))
        .collect()
}

#[test]
fn a_teljes_fa_elejen_az_ot_rendszermappa_a_spec_sorrendjeben_all() {
    // A képes Videók és Dokumentumok a rögzített sorrendben későbbi, mint a kép nélküli Képek
    // és Zene: a hiányzók nem kerülhetnek a meglévők mögé, a lista végére.
    let mappak = [
        ("/home/user/Documents/szken", 2),
        ("/home/user/Videos/klip", 1),
        ("/mnt/foto", 4),
    ];
    assert_eq!(
        teljes_felso_szint(&mappak, OT_MAPPA),
        (
            // a rendszermappák képei csak a gyökérükben szerepelnek (`0x004b6190`, `0x004b7830`),
            // ezért a `/` ágban már csak a `/mnt/foto` marad
            7,
            felso(&[
                ("Pictures", "/home/user/Pictures", 0),
                ("Music", "/home/user/Music", 0),
                ("Videos", "/home/user/Videos", 1),
                ("Documents", "/home/user/Documents", 2),
                ("Desktop", "/home/user/Desktop", 0),
                ("/", "/", 4),
            ])
        )
    );
}

#[test]
fn a_teljes_fa_felso_agakent_is_meglevo_rendszermappa_egyszer_szerepel() {
    let mappak = [("Alfa", 2), ("Pictures/nyar", 1)];
    assert_eq!(
        teljes_felso_szint(&mappak, &["Pictures", "Music"]),
        (
            3,
            felso(&[
                ("Pictures", "Pictures", 1),
                ("Music", "Music", 0),
                ("Alfa", "Alfa", 2),
            ])
        )
    );
}

#[test]
fn a_figyelt_gyokerkent_is_felvett_rendszermappa_egyszer_szerepel() {
    let mappak = [("/home/user/Pictures", 1)];
    assert_eq!(
        sorok(&mappak, &["/home/user/Pictures"], &["/home/user/Pictures/"]),
        vart(&[("", "", 0, 1), ("Pictures", "/home/user/Pictures", 1, 1)])
    );
}

#[test]
fn a_teljes_faban_a_meghajton_beluli_rendszermappa_nem_szerepel_az_eredeti_helyen() {
    let mappak = [
        ("/home/user/Pictures/nyar", 3),
        ("/home/user/Downloads/foto", 2),
    ];
    assert_eq!(
        teljes_sorok(&mappak, OT_MAPPA),
        vart(&[
            ("", "", 0, 5),
            ("Pictures", "/home/user/Pictures", 1, 3),
            ("nyar", "/home/user/Pictures/nyar", 2, 3),
            ("Music", "/home/user/Music", 1, 0),
            ("Videos", "/home/user/Videos", 1, 0),
            ("Documents", "/home/user/Documents", 1, 0),
            ("Desktop", "/home/user/Desktop", 1, 0),
            ("/", "/", 1, 2),
            ("home", "/home", 2, 2),
            ("user", "/home/user", 3, 2),
            ("Downloads", "/home/user/Downloads", 4, 2),
            ("foto", "/home/user/Downloads/foto", 5, 2),
        ])
    );
}

#[test]
fn a_teljes_faban_a_rendszermappak_kivetele_utan_kiurult_meghajtoag_elmarad() {
    let mappak = [("/home/user/Pictures/nyar", 3)];
    assert_eq!(
        teljes_sorok(&mappak, OT_MAPPA),
        vart(&[
            ("", "", 0, 3),
            ("Pictures", "/home/user/Pictures", 1, 3),
            ("nyar", "/home/user/Pictures/nyar", 2, 3),
            ("Music", "/home/user/Music", 1, 0),
            ("Videos", "/home/user/Videos", 1, 0),
            ("Documents", "/home/user/Documents", 1, 0),
            ("Desktop", "/home/user/Desktop", 1, 0),
        ])
    );
}

#[test]
fn a_teljes_faban_a_szulo_sajat_kepe_megtartja_az_agat_a_rendszermappa_nelkul() {
    let mappak = [("/home/user", 5), ("/home/user/Pictures/nyar", 3)];
    assert_eq!(
        teljes_sorok(&mappak, &["/home/user/Pictures"]),
        vart(&[
            ("", "", 0, 8),
            ("Pictures", "/home/user/Pictures", 1, 3),
            ("nyar", "/home/user/Pictures/nyar", 2, 3),
            ("/", "/", 1, 5),
            ("home", "/home", 2, 5),
            ("user", "/home/user", 3, 5),
        ])
    );
}

#[test]
fn a_teljes_faban_egymasba_agyazott_rendszermappak_sem_duplazodnak() {
    let mappak = [
        ("/home/user/Documents/a", 1),
        ("/home/user/Documents/Pictures/b", 2),
    ];
    assert_eq!(
        teljes_sorok(
            &mappak,
            &["/home/user/Documents", "/home/user/Documents/Pictures"],
        ),
        vart(&[
            ("", "", 0, 3),
            ("Documents", "/home/user/Documents", 1, 1),
            ("a", "/home/user/Documents/a", 2, 1),
            ("Pictures", "/home/user/Documents/Pictures", 1, 2),
            ("b", "/home/user/Documents/Pictures/b", 2, 2),
        ])
    );
}

#[test]
fn a_teljes_faban_a_nem_erintett_nulla_kepes_mappa_megmarad() {
    let mappak = [
        ("D:/Archive", 0),
        (r"C:\Users\felhasznalo\Pictures\nyar", 3),
    ];
    assert_eq!(
        teljes_sorok(&mappak, &[r"C:\Users\felhasznalo\Pictures"]),
        vart(&[
            ("", "", 0, 3),
            ("Pictures", "C:/Users/felhasznalo/Pictures", 1, 3),
            ("nyar", r"C:\Users\felhasznalo\Pictures\nyar", 2, 3),
            ("D:", "D:", 1, 0),
            ("Archive", "D:/Archive", 2, 0),
        ])
    );
}
