//! A mappalista Albumok szakaszának tesztjei.
//!
//! A `tests/data/albumlista_picasapy_meres.rs` tábla a `tests/albumlista_picasapy_meres.py`
//! futtatott PicasaPy-kimenete (bemenet és várt sorok); a mérő `--check` kapcsolója bájtra
//! veti össze a PicasaPy friss kimenetével.

use crate::albumlista::{
    self, AlbumDefinicio, AlbumFotoAdat, AlbumLista, AlbumMappaAdat, AlbumSor, AlbumSorTipus,
};
use std::path::PathBuf;

const NAP_MP: i64 = 86_400;
const NAP_NS: u128 = 86_400_000_000_000;
const MOST_MP: i64 = 100 * NAP_MP;
const MOST_NS: u128 = 100 * NAP_NS;
const TOKEN_ALPHA: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb02";
const TOKEN_BETA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa01";
const URES_TOKEN: &str = "ures-token";

struct MeresFoto {
    ut: &'static str,
    modositva_ns: u128,
    felvetel_mp: Option<i64>,
    kezi_datum_mp: Option<i64>,
    csillagos: bool,
    albumok: &'static [&'static str],
    albumorder: Option<&'static str>,
}

struct MeresMappa {
    albumok: &'static [(&'static str, Option<&'static str>)],
    fotok: &'static [MeresFoto],
}

struct MeresSor {
    token: &'static str,
    nev: Option<&'static str>,
    tagok: &'static [&'static str],
}

struct MeresMinta {
    mappak: &'static [MeresMappa],
    sorok: &'static [MeresSor],
}

include!("../tests/data/albumlista_picasapy_meres.rs");

type SorKep = (String, Option<String>, usize, Vec<String>);

impl MeresMinta {
    fn bemenet(&self) -> Vec<AlbumMappaAdat> {
        self.mappak
            .iter()
            .map(|mappa| AlbumMappaAdat {
                albumok: mappa
                    .albumok
                    .iter()
                    .map(|(token, nev)| AlbumDefinicio::uj(token, *nev))
                    .collect(),
                fotok: mappa.fotok.iter().map(MeresFoto::adat).collect(),
            })
            .collect()
    }

    fn vart_sorok(&self) -> Vec<SorKep> {
        self.sorok
            .iter()
            .map(|sor| {
                (
                    sor.token.to_owned(),
                    sor.nev.map(str::to_owned),
                    sor.tagok.len(),
                    utak(sor.tagok),
                )
            })
            .collect()
    }
}

impl MeresFoto {
    fn adat(&self) -> AlbumFotoAdat {
        AlbumFotoAdat {
            felvetel_mp: self.felvetel_mp,
            kezi_datum_mp: self.kezi_datum_mp,
            csillagos: self.csillagos,
            album_tokenek: utak(self.albumok),
            albumorder: self.albumorder.map(str::to_owned),
            ..puszta_foto(self.ut, self.modositva_ns)
        }
    }
}

/// Dátum-, csillag- és albumadat nélküli kép.
fn puszta_foto(ut: &str, modositva_ns: u128) -> AlbumFotoAdat {
    AlbumFotoAdat {
        ut: PathBuf::from(ut),
        modositva_ns,
        felvetel_mp: None,
        kezi_datum_mp: None,
        csillagos: false,
        album_tokenek: Vec::new(),
        albumorder: None,
    }
}

fn foto(
    ut: &str,
    napos: u128,
    csillagos: bool,
    album_tokenek: &[&str],
    albumorder: Option<&str>,
) -> AlbumFotoAdat {
    AlbumFotoAdat {
        csillagos,
        album_tokenek: utak(album_tokenek),
        albumorder: albumorder.map(str::to_owned),
        ..puszta_foto(ut, MOST_NS - napos * NAP_NS)
    }
}

fn egy_mappa(albumok: &[(&str, Option<&str>)], fotok: Vec<AlbumFotoAdat>) -> AlbumLista {
    let mappa = AlbumMappaAdat {
        albumok: albumok
            .iter()
            .map(|(token, nev)| AlbumDefinicio::uj(token, *nev))
            .collect(),
        fotok,
    };
    albumlista::osszeallit(&[mappa], MOST_NS)
}

struct Minta {
    mappak: Vec<AlbumMappaAdat>,
}

impl Minta {
    fn uj(albumorder: bool) -> Self {
        let albumok = vec![
            AlbumDefinicio::uj(TOKEN_BETA, Some("Beta album")),
            AlbumDefinicio::uj(TOKEN_ALPHA, Some("alpha Album")),
        ];
        let albumorder_a = albumorder.then(|| format!("{TOKEN_ALPHA}:2.0"));
        let albumorder_d = albumorder.then(|| format!("{TOKEN_ALPHA}:1.0"));
        Self {
            mappak: vec![
                AlbumMappaAdat {
                    albumok: albumok.clone(),
                    fotok: vec![
                        foto(
                            "01-Elso/a.jpg",
                            1,
                            true,
                            &[TOKEN_BETA, TOKEN_ALPHA],
                            albumorder_a.as_deref(),
                        ),
                        foto("01-Elso/b.jpg", 6, false, &[TOKEN_BETA], None),
                        foto("01-Elso/c.jpg", 8, false, &[], None),
                    ],
                },
                AlbumMappaAdat {
                    albumok,
                    fotok: vec![
                        foto(
                            "02-Masodik/d.jpg",
                            2,
                            false,
                            &[TOKEN_BETA, TOKEN_ALPHA],
                            albumorder_d.as_deref(),
                        ),
                        foto("02-Masodik/e.jpg", 3, true, &[TOKEN_ALPHA], None),
                        foto("02-Masodik/f.jpg", 10, false, &[], None),
                    ],
                },
            ],
        }
    }

    fn albumlista(&self) -> AlbumLista {
        albumlista::osszeallit(&self.mappak, MOST_NS)
    }

    fn ures_albummal(mut self) -> Self {
        self.mappak[0]
            .albumok
            .push(AlbumDefinicio::uj(URES_TOKEN, Some("Empty album")));
        self
    }
}

fn tagok(album: &AlbumSor) -> Vec<String> {
    album
        .tagok()
        .iter()
        .map(|ut| ut.to_string_lossy().into_owned())
        .collect()
}

fn utak(ertekek: &[&str]) -> Vec<String> {
    ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
}

fn sorkepek(lista: &AlbumLista) -> Vec<SorKep> {
    lista
        .albumok()
        .iter()
        .map(|sor| {
            (
                sor.token().to_owned(),
                sor.nev().map(str::to_owned),
                sor.kepszam(),
                tagok(sor),
            )
        })
        .collect()
}

fn album<'a>(lista: &'a AlbumLista, token: &str) -> Result<&'a AlbumSor, String> {
    lista
        .albumok()
        .iter()
        .find(|sor| sor.token() == token)
        .ok_or_else(|| format!("hiányzó album: {token}"))
}

#[test]
fn az_alapminta_sorai_egyeznek_a_picasapy_meressel() {
    let lista = albumlista::osszeallit(&ALAP_MINTA.bemenet(), MERES_MOST_NS);
    assert_eq!(sorkepek(&lista), ALAP_MINTA.vart_sorok());
}

#[test]
fn a_hetnapos_hatar_sorai_egyeznek_a_picasapy_meressel() {
    let lista = albumlista::osszeallit(&HATAR_MINTA.bemenet(), MERES_MOST_NS);
    assert_eq!(sorkepek(&lista), HATAR_MINTA.vart_sorok());
}

#[test]
fn a_friss_album_legfeljebb_250_kepet_ad_a_picasapy_meres_szerint() -> Result<(), String> {
    let fotok = (0..PLAFON_BEMENET_DB)
        .map(|sorszam| {
            puszta_foto(
                &format!("keptar/p/{sorszam:03}.jpg"),
                MERES_MOST_NS - NAP_NS,
            )
        })
        .collect();
    let mappa = AlbumMappaAdat {
        albumok: Vec::new(),
        fotok,
    };
    let lista = albumlista::osszeallit(&[mappa], MERES_MOST_NS);
    let friss = tagok(album(&lista, "]updated")?);
    assert_eq!(PLAFON_DB, 250);
    assert_eq!(friss.len(), PLAFON_DB);
    assert_eq!(friss.first().map(String::as_str), Some(PLAFON_ELSO));
    assert_eq!(friss.last().map(String::as_str), Some(PLAFON_UTOLSO));
    Ok(())
}

/// A „Legutóbb frissítve” képei az idejük miatt tagok: a kivétel nem tünteti el őket (#990).
#[test]
fn a_friss_albumbol_a_kivetel_nem_vesz_ki_kepet() -> Result<(), String> {
    let mappa = AlbumMappaAdat {
        albumok: Vec::new(),
        fotok: vec![puszta_foto("keptar/p/1.jpg", MERES_MOST_NS - NAP_NS)],
    };
    let mut lista = albumlista::osszeallit(&[mappa], MERES_MOST_NS);
    let utak: Vec<_> = album(&lista, "]updated")?.tagok().to_vec();
    assert_eq!(utak.len(), 1);
    lista.tagokat_levesz("]updated", &utak);
    assert_eq!(album(&lista, "]updated")?.tagok(), utak);
    Ok(())
}

#[test]
fn a_friss_album_ket_mappa_kepeit_a_katalogus_sorrendje_szerint_forditja() -> Result<(), String> {
    // A katalógus felvételi sorrendje: A1, B2, B3, A4. A mappákon belüli
    // rekordsorrend ezt nem őrzi meg: A1, A4, majd B2, B3.
    let mappak = vec![
        AlbumMappaAdat {
            albumok: Vec::new(),
            fotok: vec![
                foto("mappa-a/1-regi.jpg", 1, false, &[], None),
                foto("mappa-a/4-legujabb.jpg", 1, false, &[], None),
            ],
        },
        AlbumMappaAdat {
            albumok: Vec::new(),
            fotok: vec![
                foto("mappa-b/2-masodik.jpg", 1, false, &[], None),
                foto("mappa-b/3-harmadik.jpg", 1, false, &[], None),
            ],
        },
    ];
    let index_sorrend = utak(&[
        "mappa-a/1-regi.jpg",
        "mappa-b/2-masodik.jpg",
        "mappa-b/3-harmadik.jpg",
        "mappa-a/4-legujabb.jpg",
    ])
    .into_iter()
    .map(PathBuf::from)
    .collect::<Vec<_>>();
    let lista = albumlista::osszeallit_index_sorrenddel(&mappak, MOST_NS, &index_sorrend);
    assert_eq!(
        tagok(album(&lista, "]updated")?),
        utak(&[
            "mappa-a/4-legujabb.jpg",
            "mappa-b/3-harmadik.jpg",
            "mappa-b/2-masodik.jpg",
            "mappa-a/1-regi.jpg",
        ])
    );
    Ok(())
}

#[test]
fn a_datumkulcs_a_kezi_datum_majd_a_felveteli_datum_vegul_a_fajlido() -> Result<(), String> {
    let friss_ns = MOST_NS - NAP_NS;
    let regi_ns = MOST_NS - 30 * NAP_NS;
    let friss_mp = Some(MOST_MP - NAP_MP);
    let regi_mp = Some(MOST_MP - 30 * NAP_MP);
    let datumos = |ut, modositva_ns, felvetel_mp, kezi_datum_mp| AlbumFotoAdat {
        felvetel_mp,
        kezi_datum_mp,
        ..puszta_foto(ut, modositva_ns)
    };
    let lista = egy_mappa(
        &[],
        vec![
            datumos("m/1-felvetel-friss.jpg", regi_ns, friss_mp, None),
            datumos("m/2-felvetel-regi.jpg", friss_ns, regi_mp, None),
            datumos("m/3-kezi-friss.jpg", regi_ns, regi_mp, friss_mp),
            datumos("m/4-kezi-regi.jpg", friss_ns, friss_mp, regi_mp),
            datumos("m/5-csak-fajlido-friss.jpg", friss_ns, None, None),
            datumos("m/6-csak-fajlido-regi.jpg", regi_ns, None, None),
            // 1970 előtti dátum: negatív Unix-idő, nem eshet vissza a friss fájlidőre
            datumos("m/7-kezi-1960.jpg", friss_ns, None, Some(-305_042_400)),
            datumos("m/8-felvetel-1960.jpg", friss_ns, Some(-305_042_400), None),
        ],
    );
    assert_eq!(
        tagok(album(&lista, "]updated")?),
        utak(&[
            "m/5-csak-fajlido-friss.jpg",
            "m/3-kezi-friss.jpg",
            "m/1-felvetel-friss.jpg"
        ])
    );
    Ok(())
}

#[test]
fn a_pontosan_hetnapos_kep_nem_friss_az_egy_lepessel_ujabb_igen() -> Result<(), String> {
    let hatar_ns = MOST_NS - 7 * NAP_NS;
    let hatar_mp = MOST_MP - 7 * NAP_MP;
    let kezi = |ut, mp| AlbumFotoAdat {
        kezi_datum_mp: Some(mp),
        ..puszta_foto(ut, 0)
    };
    let lista = egy_mappa(
        &[],
        vec![
            puszta_foto("m/1-fajlido-hatar.jpg", hatar_ns),
            puszta_foto("m/2-fajlido-ujabb.jpg", hatar_ns + 1),
            kezi("m/3-datum-hatar.jpg", hatar_mp),
            kezi("m/4-datum-ujabb.jpg", hatar_mp + 1),
        ],
    );
    assert_eq!(
        tagok(album(&lista, "]updated")?),
        utak(&["m/4-datum-ujabb.jpg", "m/2-fajlido-ujabb.jpg"])
    );
    Ok(())
}

#[test]
fn friss_kep_nelkul_nincs_legutobb_frissitett_sor() {
    let lista = egy_mappa(
        &[],
        vec![
            puszta_foto("m/pontosan-hetnapos.jpg", MOST_NS - 7 * NAP_NS),
            puszta_foto("m/regi.jpg", MOST_NS - 30 * NAP_NS),
        ],
    );
    let tokenek: Vec<_> = lista.albumok().iter().map(AlbumSor::token).collect();
    assert_eq!(tokenek, ["]star"]);
}

#[test]
fn a_nev_nelkuli_album_a_lista_vegen_all() {
    let lista = egy_mappa(
        &[
            ("1-nevtelen", None),
            ("zz-token", Some("Zulu")),
            ("0-nevtelen", None),
            (TOKEN_ALPHA, Some("alpha Album")),
        ],
        Vec::new(),
    );
    let tokenek: Vec<_> = lista
        .albumok()
        .iter()
        .filter(|sor| sor.tipus() == AlbumSorTipus::Felhasznaloi)
        .map(AlbumSor::token)
        .collect();
    assert_eq!(
        tokenek,
        [TOKEN_ALPHA, "zz-token", "0-nevtelen", "1-nevtelen"]
    );
}

#[test]
fn az_albums_tagsaghoz_nem_kotott_albumorder_par_nem_ad_tagsagot() -> Result<(), String> {
    let csak_beta = format!("{TOKEN_ALPHA}:0.0,{TOKEN_BETA}:2.0");
    let tagsag_nelkul = format!("{TOKEN_ALPHA}:0.5");
    let lista = egy_mappa(
        &[
            (TOKEN_ALPHA, Some("alpha Album")),
            (TOKEN_BETA, Some("Beta album")),
        ],
        vec![
            foto("m/a.jpg", 20, false, &[TOKEN_BETA], Some(&csak_beta)),
            foto("m/b.jpg", 20, false, &[], Some(&tagsag_nelkul)),
            foto("m/c.jpg", 20, false, &[TOKEN_ALPHA], None),
        ],
    );
    assert_eq!(tagok(album(&lista, TOKEN_ALPHA)?), utak(&["m/c.jpg"]));
    assert_eq!(tagok(album(&lista, TOKEN_BETA)?), utak(&["m/a.jpg"]));
    Ok(())
}

#[test]
fn a_hely_nelkuli_tagok_mappautvonal_szoveg_majd_fajlnev_szerint_allnak() -> Result<(), String> {
    // Szövegként "a" < "a-b" < "a/b"; útkomponensenként "a/b/c.jpg" kerülne előre.
    let tag = |ut| foto(ut, 20, true, &[TOKEN_ALPHA], None);
    let lista = egy_mappa(
        &[(TOKEN_ALPHA, Some("alpha Album"))],
        vec![
            tag("a/b/c.jpg"),
            tag("a/z.jpg"),
            tag("a-b/d.jpg"),
            tag("a/y.jpg"),
        ],
    );
    let vart = utak(&["a/y.jpg", "a/z.jpg", "a-b/d.jpg", "a/b/c.jpg"]);
    assert_eq!(tagok(album(&lista, "]star")?), vart);
    assert_eq!(tagok(album(&lista, TOKEN_ALPHA)?), vart);
    Ok(())
}

#[test]
fn a_felhasznaloi_albumok_sorrendje_nem_erzekeny_a_nagybeture() {
    let minta = Minta::uj(false);
    let lista = minta.albumlista();
    let felhasznaloi: Vec<_> = lista
        .albumok()
        .iter()
        .filter(|sor| sor.tipus() == AlbumSorTipus::Felhasznaloi)
        .map(|sor| sor.nev().unwrap_or_default())
        .collect();
    assert_eq!(felhasznaloi, ["alpha Album", "Beta album"]);
}

#[test]
fn a_csillagozott_album_nem_vesz_fel_nem_csillagos_kepeket() -> Result<(), String> {
    let minta = Minta::uj(false);
    let lista = minta.albumlista();
    let csillagos = album(&lista, "]star")?;
    assert_eq!(csillagos.tipus(), AlbumSorTipus::Csillagozott);
    assert_eq!(
        tagok(csillagos),
        utak(&["01-Elso/a.jpg", "02-Masodik/e.jpg"])
    );
    Ok(())
}

#[test]
fn a_nevvel_definialt_ures_album_is_megjelenik() -> Result<(), String> {
    let minta = Minta::uj(false).ures_albummal();
    let lista = minta.albumlista();
    let ures = album(&lista, URES_TOKEN)?;
    assert_eq!(ures.nev(), Some("Empty album"));
    assert_eq!(ures.kepszam(), 0);
    assert!(ures.tagok().is_empty());
    Ok(())
}

#[test]
fn az_albumorder_a_kezi_helyu_tagokat_elore_rendezi() -> Result<(), String> {
    let minta = Minta::uj(true);
    let lista = minta.albumlista();
    let alpha = album(&lista, TOKEN_ALPHA)?;
    assert_eq!(
        tagok(alpha),
        utak(&["02-Masodik/d.jpg", "01-Elso/a.jpg", "02-Masodik/e.jpg"])
    );
    Ok(())
}

#[test]
fn a_legutobb_frissitett_250_es_korlatja_kikapcsolva_a_lathato_mappakbol_telik() {
    // Index sorrend híján a bemenet fordítottja a sorrend, így a rejtett mappa képei a frissebbek.
    let lathatok = (0..10).map(|i| format!("nyilt/{i:03}.jpg"));
    let titkosak: Vec<String> = (0..260).map(|i| format!("titkos/{i:03}.jpg")).collect();
    let fotok = lathatok
        .chain(titkosak.iter().cloned())
        .map(|ut| puszta_foto(&ut, MOST_NS - NAP_NS))
        .collect();
    let lista = egy_mappa(&[], fotok).rejtett_mappakkal(
        std::collections::HashSet::from([PathBuf::from("titkos")]),
        titkosak.iter().map(PathBuf::from).collect(),
    );

    assert_eq!(lista.tagok("]updated", false).len(), 10);
    assert_eq!(lista.tagok("]updated", true).len(), 250);
    let kartyak = crate::idorend_kartyak::tartalom_lathatosaggal(&[], &lista, None, false);
    assert_eq!(
        kartyak.album_kepek.get("album:]updated").map(Vec::len),
        Some(10)
    );
}

#[test]
fn a_tagok_kapcsoloval_es_a_rejtett_mappakkal_kezelik_a_rejtett_elemeket() {
    let lista = egy_mappa(
        &[(TOKEN_ALPHA, Some("alpha Album"))],
        vec![
            foto("nyilt/a.jpg", 20, false, &[TOKEN_ALPHA], None),
            foto("nyilt/r.jpg", 20, false, &[TOKEN_ALPHA], None),
            foto("titkos/b.jpg", 20, false, &[TOKEN_ALPHA], None),
        ],
    )
    .rejtettekkel(std::collections::HashSet::from([PathBuf::from(
        "nyilt/r.jpg",
    )]))
    .rejtett_mappakkal(
        std::collections::HashSet::from([PathBuf::from("titkos")]),
        std::collections::HashSet::from([PathBuf::from("titkos/b.jpg")]),
    );

    assert_eq!(
        lista.rejtett_mappak(),
        &std::collections::HashSet::from([PathBuf::from("titkos")])
    );
    assert!(lista.rejtett(&PathBuf::from("nyilt/r.jpg")));
    assert!(lista.rejtett(&PathBuf::from("titkos/b.jpg")));
    assert_eq!(lista.lathato_tagok(TOKEN_ALPHA), utak(&["nyilt/a.jpg"]));
    assert_eq!(lista.tagok(TOKEN_ALPHA, false), utak(&["nyilt/a.jpg"]));
    assert_eq!(
        lista.tagok(TOKEN_ALPHA, true),
        utak(&["nyilt/a.jpg", "nyilt/r.jpg", "titkos/b.jpg"])
    );
}
