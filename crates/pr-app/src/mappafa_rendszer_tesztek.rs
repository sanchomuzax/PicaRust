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

fn sorok(mappak: &[(&str, u128)], figyelt: &[&str], rendszer: &[&str]) -> Vec<Rovid> {
    let fa = build_watched_hierarchy(&bemenet(mappak), &szovegek(figyelt), &szovegek(rendszer));
    flatten(&fa, expandable_paths(&fa))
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

#[test]
fn a_figyelt_gyokerkent_is_felvett_rendszermappa_egyszer_szerepel() {
    let mappak = [("/home/user/Pictures", 1)];
    assert_eq!(
        sorok(&mappak, &["/home/user/Pictures"], &["/home/user/Pictures/"]),
        vart(&[("", "", 0, 1), ("Pictures", "/home/user/Pictures", 1, 1)])
    );
}
