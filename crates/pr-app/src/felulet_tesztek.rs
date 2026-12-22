use super::*;
use crate::feladat::Sorban;
use crate::munkasok::{Foto, InduloAdat, Mappa};
use crate::racsmodell::Allapot;

#[test]
fn felulet_nem_hivja_a_lemezolvasokat_a_felepitesben() {
    let vege = include_str!("felulet.rs");
    let forras = vege
        .split_once("#[cfg(test)]")
        .map(|(forras, _)| forras)
        .unwrap_or(vege);

    assert!(
        !forras.contains("fa_beolvas"),
        "a felulet fajaban ne legyen mappafa-beolvasas"
    );
    assert!(
        !forras.contains("pr_scan"),
        "a felület ne érje el a pr-scan csomagot, átnevezett importtal sem"
    );
    assert!(
        !forras.contains("arcnaplo::beolvas"),
        "a felulet fajaban ne legyen arcnaplo-beolvasas"
    );
    assert!(
        forras.contains("munkasok::indit_indulo_beolvasas"),
        "az indulo lemezbeolvasast a munkasok modul inditsa"
    );
}

#[test]
fn indulo_kezeles_arcnaplo_kulccsal_es_figyelovel_slint_nelkul() {
    let gyoker = Path::new("keptar");
    let foto = Foto {
        ut: gyoker.join("album/foto.jpg"),
        meret: 123,
        mtime_ns: 456,
    };
    let mappa = Mappa {
        ut: gyoker.join("album"),
        nev: "album".to_string(),
        fotok: vec![foto.clone()],
    };
    let kulcs = pr_faces::arcnaplo::kulcs(&foto.ut, foto.meret, foto.mtime_ns);
    let mut allapot = InduloAllapot::default();

    let muvelet = allapot.kezeld(
        gyoker,
        Ok(InduloAdat {
            mappak: vec![mappa.clone()],
            arc_kesz_kulcsok: HashSet::from([kulcs.clone()]),
        }),
    );

    assert!(muvelet.figyelot_indit);
    assert_eq!(
        muvelet.ismert_almappak,
        HashSet::from([gyoker.join("album")])
    );
    assert_eq!(muvelet.mappak, vec![mappa]);
    assert!(allapot.arc_kesz_kulcsok.contains(&kulcs));
    assert_eq!(allapot.allapotszoveg(), None);
}

#[test]
fn indulo_hibanal_magyar_allapotot_es_figyelot_ad() {
    let gyoker = Path::new("keptar");
    let mut allapot = InduloAllapot::default();
    let muvelet = allapot.kezeld(gyoker, Err("teszt hiba".to_string()));

    assert!(muvelet.figyelot_indit);
    assert!(muvelet.mappak.is_empty());
    assert_eq!(
        allapot.allapotszoveg().as_deref(),
        Some("A képtár betöltése nem sikerült: teszt hiba")
    );
}

#[test]
fn sikertelen_indulas_utan_a_sikeres_mappa_betoltes_darabszamot_mutat() {
    let gyoker = Path::new("keptar");
    let mut allapot = InduloAllapot::default();
    allapot.kezeld(gyoker, Err("teszt hiba".to_string()));
    let munkak = Arc::new(Sorban::uj());
    let mut racs = Allapot::uj(4, munkak);

    let ures = allapot.regisztral_mappakat(&mut racs, Vec::new());
    assert!(ures.arcra_kuldo.is_empty());
    assert_eq!(
        allapot.allapotszoveg().as_deref(),
        Some("A képtár betöltése nem sikerült: teszt hiba")
    );

    let feldolgozott = Foto {
        ut: PathBuf::from("keptar/album/elkeszult.jpg"),
        meret: 1,
        mtime_ns: 2,
    };
    let uj = Foto {
        ut: PathBuf::from("keptar/album/uj.jpg"),
        meret: 3,
        mtime_ns: 4,
    };
    allapot.arc_kesz_kulcsok.insert(pr_faces::arcnaplo::kulcs(
        &feldolgozott.ut,
        feldolgozott.meret,
        feldolgozott.mtime_ns,
    ));
    let eredmeny = allapot.regisztral_mappakat(
        &mut racs,
        vec![UtemezettMappa::uj(Mappa {
            ut: PathBuf::from("keptar/album"),
            nev: "album".to_string(),
            fotok: vec![feldolgozott, uj.clone()],
        })],
    );

    assert_eq!(allapot.allapotszoveg(), None);
    assert_eq!(eredmeny.arcra_kuldo, vec![uj]);
    assert_eq!((racs.fotok.len(), racs.mappak.len()), (2, 1));
    assert_eq!(
        allapotsor::kepek_szovege(&Default::default(), &racs.fotok),
        "2 kép   4 bájt a lemezen"
    );
}

#[test]
fn ket_utem_ertesit_a_bovulo_regi_sorrol_es_csak_az_elso_fejlecerol() {
    fn utem(kezdo: usize, db: usize) -> UtemezettMappa {
        UtemezettMappa {
            mappa: Mappa {
                ut: PathBuf::from("keptar/album"),
                nev: "album".to_string(),
                fotok: (kezdo..kezdo + db)
                    .map(|index| Foto {
                        ut: PathBuf::from(format!("keptar/album/{index}.jpg")),
                        meret: index as u64,
                        mtime_ns: 0,
                    })
                    .collect(),
            },
            teljes_kep_db: 5,
        }
    }

    let mut indulo = InduloAllapot::default();
    let mut racs = Allapot::uj(4, Arc::new(Sorban::uj()));

    let elso = indulo.regisztral_mappakat(&mut racs, vec![utem(0, 3)]);
    assert_eq!(elso.uj_sorok, Some((0, 2)));
    assert_eq!(elso.uj_fejlecek.len(), 1);

    let masodik = indulo.regisztral_mappakat(&mut racs, vec![utem(3, 2)]);
    assert_eq!(masodik.uj_sorok, Some((1, 2)));
    assert!(masodik.uj_fejlecek.is_empty());
    assert_eq!(
        racs.sorok,
        vec![
            crate::elrendezes::SorTipus::Fejlec { mappa: 0 },
            crate::elrendezes::SorTipus::Kepek { elso: 0, db: 4 },
            crate::elrendezes::SorTipus::Kepek { elso: 4, db: 1 },
        ]
    );
}

#[test]
fn egy_idozito_utem_legfeljebb_a_nevezett_mennyisegu_mappat_veszi_fel() {
    let mut mappak = (0..MAX_MAPPANKENTI_UTEM + 2)
        .map(|index| Mappa {
            ut: PathBuf::from(format!("album-{index}")),
            nev: format!("album-{index}"),
            fotok: Vec::new(),
        })
        .map(UtemezettMappa::uj)
        .collect::<std::collections::VecDeque<_>>();

    let elso_utem = kovetkezo_mappa_utem(&mut mappak);

    assert_eq!(elso_utem.len(), MAX_MAPPANKENTI_UTEM);
    assert_eq!(mappak.len(), 2);
}

#[test]
fn egy_idozito_utem_kepszam_alapjan_felosztja_a_nagy_mappat() {
    fn mappa(nev: &str, kezdo: usize, db: usize) -> Mappa {
        Mappa {
            ut: PathBuf::from(nev),
            nev: nev.to_string(),
            fotok: (kezdo..kezdo + db)
                .map(|index| Foto {
                    ut: PathBuf::from(format!("{nev}/{index}.jpg")),
                    meret: index as u64,
                    mtime_ns: 0,
                })
                .collect(),
        }
    }
    let mut mappak = std::collections::VecDeque::from([
        UtemezettMappa::uj(mappa("elso", 0, 200)),
        UtemezettMappa::uj(mappa("masodik", 200, 100)),
    ]);

    let elso_utem = kovetkezo_mappa_utem(&mut mappak);
    let masodik_utem = kovetkezo_mappa_utem(&mut mappak);

    assert_eq!(
        elso_utem
            .iter()
            .map(|m| m.mappa.fotok.len())
            .collect::<Vec<_>>(),
        vec![200, 56]
    );
    assert_eq!(elso_utem[0].mappa.ut, PathBuf::from("elso"));
    assert_eq!(elso_utem[1].mappa.ut, PathBuf::from("masodik"));
    assert_eq!(elso_utem[1].teljes_kep_db, 100);
    assert_eq!(masodik_utem.len(), 1);
    assert_eq!(masodik_utem[0].mappa.ut, PathBuf::from("masodik"));
    assert_eq!(masodik_utem[0].teljes_kep_db, 100);
    assert_eq!(masodik_utem[0].mappa.fotok.len(), 44);
    assert!(mappak.is_empty());

    let mut kapott = elso_utem
        .iter()
        .chain(masodik_utem.iter())
        .flat_map(|m| m.mappa.fotok.iter().map(|foto| foto.ut.clone()))
        .collect::<Vec<_>>();
    let vart = (0..300)
        .map(|index| {
            let nev = if index < 200 { "elso" } else { "masodik" };
            PathBuf::from(format!("{nev}/{index}.jpg"))
        })
        .collect::<Vec<_>>();
    assert_eq!(kapott, vart);
    kapott.sort();
    kapott.dedup();
    assert_eq!(kapott.len(), 300);
}

impl super::Kezelo {
    pub(crate) fn bekot_nezet_menut(&self, app: &crate::AppWindow) {
        super::racs_felulet::bekot_nezet_menu(
            app,
            &self.allapot,
            &self.oldalsav_kezelo,
            &self.felulet_ki,
        );
    }
}

#[path = "duplikatum_felulet_tesztek.rs"]
mod duplikatum_tesztek;
