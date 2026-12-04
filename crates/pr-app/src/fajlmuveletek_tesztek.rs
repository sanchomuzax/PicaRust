//! A fájlműveleti modell tesztjei a PicasaPy futtatott értékeivel (#302).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::*;

#[path = "../tests/data/fajlmuveletek_mintak.rs"]
pub(super) mod mintak;

use mintak::{
    MeroEredetiMappa, MeroTeendo, CANCEL_ANGOL, CANCEL_MAGYAR, DUP_COPY_CIM_ANGOL,
    DUP_COPY_CIM_MAGYAR, DUP_MOVE_CIM_ANGOL, DUP_MOVE_CIM_MAGYAR, DUP_RENAME_ANGOL,
    DUP_RENAME_MAGYAR, DUP_SKIP_ANGOL, DUP_SKIP_MAGYAR, DUP_UZENET_ANGOL, DUP_UZENET_MAGYAR,
    HIBA_CIM_ANGOL, HIBA_CIM_MAGYAR, KOTEG_MINTAK, MOVE_CONFIRM_CIM_ANGOL, MOVE_CONFIRM_CIM_MAGYAR,
    MOVE_CONFIRM_UZENET_ANGOL, MOVE_CONFIRM_UZENET_MAGYAR, OSSZEGZES_CIM_ANGOL,
    OSSZEGZES_CIM_MAGYAR, OSSZEGZES_MINTAK, PASTE_COPY_CIM_ANGOL, PASTE_COPY_CIM_MAGYAR,
    PASTE_COPY_GOMB_ANGOL, PASTE_COPY_GOMB_MAGYAR, PASTE_COPY_UZENET_ANGOL,
    PASTE_COPY_UZENET_MAGYAR, PASTE_MINTAK, PASTE_MOVE_CIM_ANGOL, PASTE_MOVE_CIM_MAGYAR,
    PASTE_MOVE_GOMB_ANGOL, PASTE_MOVE_GOMB_MAGYAR, PASTE_MOVE_UZENET_ANGOL,
    PASTE_MOVE_UZENET_MAGYAR, UTKULCS_MINTAK,
};

fn fajlnev_szoveg_teszt(rel: &str) -> String {
    Path::new(rel)
        .file_name()
        .map_or_else(|| rel.to_owned(), |nev| nev.to_string_lossy().into_owned())
}

fn bemenet_mintabol(minta: &mintak::KotegMinta) -> FajlmuveletBemenet {
    let gyoker = Path::new("/gy");
    let forrasok: Vec<PathBuf> = minta.forrasok.iter().map(|rel| gyoker.join(rel)).collect();
    let celmappa = gyoker.join("dst");
    let cel_meglevo: Vec<String> = minta
        .cel_meglevo
        .iter()
        .map(|nev| (*nev).to_owned())
        .collect();

    let mut forras_meglevo: HashMap<PathBuf, Vec<String>> = HashMap::new();
    let mut forras_eredetik: HashMap<PathBuf, EredetiMappaAllapot> = HashMap::new();
    for extra in minta.forras_extra {
        let mut reszek = extra.splitn(2, '/');
        if let (Some(mappa), Some(maradek)) = (reszek.next(), reszek.next()) {
            let szulo = gyoker.join(mappa);
            if maradek.starts_with("Originals/") || maradek.starts_with(".picasaoriginals/") {
                forras_eredetik
                    .entry(szulo)
                    .or_default()
                    .hozzaad_relativ(maradek);
            } else {
                forras_meglevo
                    .entry(szulo)
                    .or_default()
                    .push(maradek.to_owned());
            }
        }
    }
    for ut in &forrasok {
        if let (Some(szulo), Some(nev)) = (ut.parent(), ut.file_name()) {
            forras_meglevo
                .entry(szulo.to_path_buf())
                .or_default()
                .push(nev.to_string_lossy().into_owned());
        }
    }

    let mut cel_eredetik = EredetiMappaAllapot::default();
    for rel in minta.cel_eredetik {
        cel_eredetik.hozzaad_relativ(rel);
    }

    let mut forras_kiserok: HashMap<PathBuf, Vec<KiseroFajl>> = HashMap::new();
    assert_eq!(
        forrasok.len(),
        minta.forras_kiserok.len(),
        "források és kísérők hossza eltér: {}",
        minta.nev
    );
    for (ut, kiserok) in forrasok.iter().zip(minta.forras_kiserok.iter()) {
        let lista = kiserok
            .iter()
            .map(|(mappa, uj_helyen, sorszam)| {
                let m = match mappa {
                    MeroEredetiMappa::Originals => EredetiMappaFajta::Originals,
                    MeroEredetiMappa::PicasaOriginals => EredetiMappaFajta::PicasaOriginals,
                };
                match sorszam {
                    None => KiseroFajl::Eredeti { mappa: m },
                    Some(sz) => KiseroFajl::Pillanatkep {
                        mappa: m,
                        uj_helyen: *uj_helyen,
                        sorszam: (*sz).to_owned(),
                    },
                }
            })
            .collect();
        forras_kiserok.insert(ut.clone(), lista);
    }

    FajlmuveletBemenet::uj(forrasok, celmappa, cel_meglevo, forras_meglevo)
        .with_cel_eredetik(cel_eredetik)
        .with_forras_eredetik(forras_eredetik)
        .with_forras_kiserok(forras_kiserok)
        .with_ut_szabaly(UtSzabaly::Posix)
}

#[test]
fn koteg_mintak_egyeznek_a_futtatott_picasapyval() {
    for minta in KOTEG_MINTAK {
        let muvelet = match minta.muvelet {
            "copy" => MuveletFajta::Masolas,
            "move" => MuveletFajta::Athelyezes,
            mas => {
                assert_eq!(mas, "copy", "ismeretlen művelet: {}", minta.nev);
                continue;
            }
        };
        let hazirend = match minta.hazirend {
            "rename" => UtkozesHazirend::Atnevezes,
            "skip" => UtkozesHazirend::Kihagyas,
            mas => {
                assert_eq!(mas, "rename", "ismeretlen házirend: {}", minta.nev);
                continue;
            }
        };
        let bemenet = bemenet_mintabol(minta);
        let kapott_utkozok = utkozo_nevek(&bemenet);
        let vart_utkozok: Vec<String> = minta.utkozok.iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(
            kapott_utkozok, vart_utkozok,
            "ütköző nevek eltérése: {}",
            minta.nev
        );

        let terv = tervez_muveletet(muvelet, hazirend, &bemenet, false);
        assert_eq!(
            terv.lepesek.len(),
            minta.lepesek.len(),
            "lépésszám eltérése: {}",
            minta.nev
        );
        let mut kesz = 0usize;
        let mut kihagyott = 0usize;
        for (index, (lepes, (vart_teendo, vart_nev))) in
            terv.lepesek.iter().zip(minta.lepesek.iter()).enumerate()
        {
            let vart = match vart_teendo {
                MeroTeendo::Masol => FajlTeendo::Masolas,
                MeroTeendo::Athelyez => FajlTeendo::Athelyezes,
                MeroTeendo::Kihagy => FajlTeendo::Kihagyas,
            };
            assert_eq!(
                lepes.teendo, vart,
                "teendő eltérése ({} #{index})",
                minta.nev
            );
            let vart_nev = vart_nev.map(str::to_owned);
            assert_eq!(
                lepes.celnev, vart_nev,
                "célnév eltérése ({} #{index})",
                minta.nev
            );
            let vart_cel_ut = vart_nev.as_ref().map(|nev| bemenet.celmappa.join(nev));
            assert_eq!(
                lepes.cel_ut, vart_cel_ut,
                "célút eltérése ({} #{index})",
                minta.nev
            );
            match lepes.teendo {
                FajlTeendo::Kihagyas => kihagyott += 1,
                FajlTeendo::Masolas | FajlTeendo::Athelyezes => kesz += 1,
            }
        }
        assert_eq!(kesz, minta.kesz_db, "kész darabszám: {}", minta.nev);
        assert_eq!(
            kihagyott, minta.kihagyott_db,
            "kihagyott darabszám: {}",
            minta.nev
        );
        assert_eq!(0, minta.hibas_db, "hibás darabszám: {}", minta.nev);
    }
}

#[test]
fn paste_megerositesi_mintak_egyeznek_a_picasapyval() {
    let m1 = PathBuf::from("/vagolap/m1");
    let m2 = PathBuf::from("/vagolap/m2");
    let alias_m1 = PathBuf::from("/vagolap/alias_m1");
    let m1_pont = PathBuf::from("/vagolap/m1/./");
    let m1_szulo = PathBuf::from("/vagolap/m2/../m1");
    // A mért minták POSIX-utak: a `join` Windowson `\\` elválasztót tenne, amit a `Posix` szabály nem bont.
    let f1 = PathBuf::from("/vagolap/m1/a.jpg");
    let f1_nagy = PathBuf::from("/vagolap/M1/c.jpg");
    let f2 = PathBuf::from("/vagolap/m2/b.jpg");
    // A QML `selectedFolder.toString()` alakja: a `#` és a `%` kódolt marad.
    let m_jeles_url = PathBuf::from("file:///vagolap/m 3%23%25é");

    for minta in PASTE_MINTAK {
        let (muvelet, utak, cel, kozonseges, azonositok) = match minta.nev {
            "paste_copy_eltero_mappa" => (
                MuveletFajta::Masolas,
                vec![f1.clone()],
                &m2,
                true,
                HashMap::new(),
            ),
            "paste_cut_eltero_mappa" => (
                MuveletFajta::Athelyezes,
                vec![f1.clone()],
                &m2,
                true,
                HashMap::new(),
            ),
            "paste_azonos_mappa" => (
                MuveletFajta::Masolas,
                vec![f1.clone()],
                &m1,
                true,
                HashMap::new(),
            ),
            "paste_azonos_mappa_pont_perjel" => (
                MuveletFajta::Masolas,
                vec![f1.clone()],
                &m1_pont,
                true,
                HashMap::new(),
            ),
            "paste_azonos_mappa_szulolepes" => (
                MuveletFajta::Masolas,
                vec![f1.clone()],
                &m1_szulo,
                true,
                HashMap::new(),
            ),
            "paste_eltero_kis_nagybetu_posix" => (
                MuveletFajta::Masolas,
                vec![f1_nagy.clone()],
                &m1,
                true,
                HashMap::new(),
            ),
            "paste_azonos_index_id" => (
                MuveletFajta::Masolas,
                vec![f1.clone()],
                &alias_m1,
                true,
                HashMap::from([(m1.clone(), 42), (alias_m1.clone(), 42)]),
            ),
            "paste_vegyes_mappa" => (
                MuveletFajta::Masolas,
                vec![f1.clone(), f2.clone()],
                &m2,
                true,
                HashMap::new(),
            ),
            "paste_nem_kozonseges_cel" => (
                MuveletFajta::Masolas,
                vec![f1.clone()],
                &m2,
                false,
                HashMap::new(),
            ),
            "paste_azonos_mappa_url_celkent" => (
                MuveletFajta::Masolas,
                vec![PathBuf::from("/vagolap/m 3#%é/d.jpg")],
                &m_jeles_url,
                true,
                HashMap::new(),
            ),
            mas => {
                assert_eq!(mas, "", "ismeretlen paste minta");
                continue;
            }
        };
        let cel_meglevo = if minta.nev == "paste_nem_kozonseges_cel" {
            vec!["a.jpg".to_owned()]
        } else {
            Vec::new()
        };
        let bemenet = FajlmuveletBemenet::uj(utak, cel, cel_meglevo, HashMap::new())
            .with_mappa_azonositok(azonositok)
            .with_ut_szabaly(UtSzabaly::Posix);
        let inditas = InditasMod::VagolapBeillesztes {
            muvelet,
            kozonseges_mappacel: kozonseges,
        };
        let folyamat = FajlmuveletFolyamat::indit(inditas, bemenet);
        let vart_nevek: Vec<String> = minta.szurt_nevek.iter().map(|s| (*s).to_owned()).collect();
        let elindult = !matches!(folyamat.allapot(), ParbeszedAllapot::Megszakitva);
        assert_eq!(elindult, minta.elindult, "elindult eltérés: {}", minta.nev);

        match folyamat.allapot() {
            ParbeszedAllapot::Megszakitva => {
                assert!(!minta.elindult, "váratlan megszakítás: {}", minta.nev);
                assert!(
                    !minta.kert_megerositest,
                    "megerősítést kellett volna kérnie: {}",
                    minta.nev
                );
                assert!(vart_nevek.is_empty(), "szűrt nevek: {}", minta.nev);
            }
            ParbeszedAllapot::Megerosites(parb) => {
                assert!(
                    minta.elindult,
                    "nem szabadott volna indulnia: {}",
                    minta.nev
                );
                assert!(
                    minta.kert_megerositest,
                    "nem kérhetett volna megerősítést: {}",
                    minta.nev
                );
                let kapott_nevek: Vec<String> = parb
                    .erintett_utak
                    .iter()
                    .map(|p| fajlnev_szoveg_teszt(&p.to_string_lossy()))
                    .collect();
                assert_eq!(kapott_nevek, vart_nevek, "szűrt nevek: {}", minta.nev);
                let vart_muvelet = if minta.kert_muvelet == "cut" {
                    MuveletFajta::Athelyezes
                } else {
                    MuveletFajta::Masolas
                };
                assert_eq!(parb.muvelet, vart_muvelet, "művelet: {}", minta.nev);
            }
            ParbeszedAllapot::VegrehajtasraKesz(terv) => {
                assert!(
                    minta.elindult,
                    "nem szabadott volna indulnia: {}",
                    minta.nev
                );
                assert!(
                    !minta.kert_megerositest,
                    "megerősítést kellett volna kérnie: {}",
                    minta.nev
                );
                let kapott_nevek: Vec<String> = terv
                    .lepesek
                    .iter()
                    .map(|l| fajlnev_szoveg_teszt(&l.forras.to_string_lossy()))
                    .collect();
                assert_eq!(kapott_nevek, vart_nevek, "szűrt nevek: {}", minta.nev);
                assert!(
                    terv.megall_hibanal,
                    "paste kötegnek meg kell állnia hibánál"
                );
                if minta.nev == "paste_nem_kozonseges_cel" {
                    assert_eq!(terv.hazirend, UtkozesHazirend::Atnevezes);
                    assert_eq!(terv.lepesek[0].celnev.as_deref(), Some("a-1.jpg"));
                }
            }
            ParbeszedAllapot::UtkozesValasztas(_) => {
                assert!(
                    matches!(folyamat.allapot(), ParbeszedAllapot::VegrehajtasraKesz(_)),
                    "a vágólap-indítás sosem adhat közvetlen ütközésválasztót: {}",
                    minta.nev
                );
            }
        }
    }
}

#[test]
fn utkulcs_normalizalas_egyezik_a_picasapyval() {
    for minta in UTKULCS_MINTAK {
        let szabaly = if minta.windows {
            UtSzabaly::Windows
        } else {
            UtSzabaly::Posix
        };
        let bal = utkulcs(Path::new(minta.bal), szabaly);
        let jobb = utkulcs(Path::new(minta.jobb), szabaly);
        assert_eq!(
            bal == jobb,
            minta.azonos,
            "útkulcs-összevetés eltérése ({}): {bal:?} vs {jobb:?}",
            minta.nev
        );
    }

    // Windows elválasztók és kis-nagybetű vágólapos szűrésben is egyeznek
    let win_bemenet = FajlmuveletBemenet::uj(
        vec![PathBuf::from(r"C:\Fotos\A\..\Nyár\kep.jpg")],
        PathBuf::from("c:/fotos/nyár/"),
        Vec::new(),
        HashMap::new(),
    )
    .with_ut_szabaly(UtSzabaly::Windows);
    let win_folyamat = FajlmuveletFolyamat::indit(
        InditasMod::VagolapBeillesztes {
            muvelet: MuveletFajta::Masolas,
            kozonseges_mappacel: true,
        },
        win_bemenet,
    );
    assert_eq!(win_folyamat.allapot(), &ParbeszedAllapot::Megszakitva);
}

#[test]
fn parbeszed_szovegek_angolul_es_magyarul_egyeznek() {
    let cel = PathBuf::from("/cel/mappa");
    let utak = vec![PathBuf::from("/src/a.jpg")];

    let paste_copy = kell_megerosites(
        InditasMod::VagolapBeillesztes {
            muvelet: MuveletFajta::Masolas,
            kozonseges_mappacel: true,
        },
        &FajlmuveletBemenet::uj(utak.clone(), &cel, Vec::new(), HashMap::new()),
    );
    assert!(paste_copy.is_some());
    if let Some(p) = paste_copy {
        assert_eq!(p.fajta, MegerositoFajta::VagolapBeillesztes);
        assert_eq!(p.cim_angol, PASTE_COPY_CIM_ANGOL);
        assert_eq!(p.cim_magyar, PASTE_COPY_CIM_MAGYAR);
        assert_eq!(p.uzenet_angol, PASTE_COPY_UZENET_ANGOL);
        assert_eq!(p.uzenet_magyar, PASTE_COPY_UZENET_MAGYAR);
        assert_eq!(p.elfogado_angol, PASTE_COPY_GOMB_ANGOL);
        assert_eq!(p.elfogado_magyar, PASTE_COPY_GOMB_MAGYAR);
        assert_eq!(p.elveto_angol, CANCEL_ANGOL);
        assert_eq!(p.elveto_magyar, CANCEL_MAGYAR);
    }

    let paste_move = kell_megerosites(
        InditasMod::VagolapBeillesztes {
            muvelet: MuveletFajta::Athelyezes,
            kozonseges_mappacel: true,
        },
        &FajlmuveletBemenet::uj(utak.clone(), &cel, Vec::new(), HashMap::new()),
    );
    assert!(paste_move.is_some());
    if let Some(p) = paste_move {
        assert_eq!(p.fajta, MegerositoFajta::VagolapBeillesztes);
        assert_eq!(p.cim_angol, PASTE_MOVE_CIM_ANGOL);
        assert_eq!(p.cim_magyar, PASTE_MOVE_CIM_MAGYAR);
        assert_eq!(p.uzenet_angol, PASTE_MOVE_UZENET_ANGOL);
        assert_eq!(p.uzenet_magyar, PASTE_MOVE_UZENET_MAGYAR);
        assert_eq!(p.elfogado_angol, PASTE_MOVE_GOMB_ANGOL);
        assert_eq!(p.elfogado_magyar, PASTE_MOVE_GOMB_MAGYAR);
        assert_eq!(p.elveto_angol, CANCEL_ANGOL);
        assert_eq!(p.elveto_magyar, CANCEL_MAGYAR);
    }

    let move_confirm = kell_megerosites(
        InditasMod::MappabaAthelyezes,
        &FajlmuveletBemenet::uj(utak.clone(), &cel, Vec::new(), HashMap::new())
            .with_ut_szabaly(UtSzabaly::Posix),
    );
    assert!(move_confirm.is_some());
    if let Some(p) = move_confirm {
        assert_eq!(p.fajta, MegerositoFajta::MappaAthelyezes);
        assert_eq!(p.muvelet, MuveletFajta::Athelyezes);
        assert_eq!(p.celmappa, cel);
        assert_eq!(p.cim_angol, MOVE_CONFIRM_CIM_ANGOL);
        assert_eq!(p.cim_magyar, MOVE_CONFIRM_CIM_MAGYAR);
        assert_eq!(p.uzenet_angol, MOVE_CONFIRM_UZENET_ANGOL);
        assert_eq!(p.uzenet_magyar, MOVE_CONFIRM_UZENET_MAGYAR);
        assert_eq!(p.elfogado_angol, PASTE_MOVE_GOMB_ANGOL);
        assert_eq!(p.elfogado_magyar, PASTE_MOVE_GOMB_MAGYAR);
        assert_eq!(p.elveto_angol, CANCEL_ANGOL);
        assert_eq!(p.elveto_magyar, CANCEL_MAGYAR);
    }

    let mut dup_copy = FajlmuveletFolyamat::indit(
        InditasMod::Kozvetlen(MuveletFajta::Masolas),
        FajlmuveletBemenet::uj(utak.clone(), &cel, vec!["a.jpg".to_owned()], HashMap::new()),
    );
    assert!(matches!(
        dup_copy.allapot(),
        ParbeszedAllapot::UtkozesValasztas(_)
    ));
    if let ParbeszedAllapot::UtkozesValasztas(u) = dup_copy.allapot() {
        assert_eq!(u.cim_angol, DUP_COPY_CIM_ANGOL);
        assert_eq!(u.cim_magyar, DUP_COPY_CIM_MAGYAR);
        assert_eq!(u.uzenet_angol, DUP_UZENET_ANGOL);
        assert_eq!(u.uzenet_magyar, DUP_UZENET_MAGYAR);
        assert_eq!(u.atnevezes_gomb_angol, DUP_RENAME_ANGOL);
        assert_eq!(u.atnevezes_gomb_magyar, DUP_RENAME_MAGYAR);
        assert_eq!(u.kihagyas_gomb_angol, DUP_SKIP_ANGOL);
        assert_eq!(u.kihagyas_gomb_magyar, DUP_SKIP_MAGYAR);
        assert_eq!(u.megse_gomb_angol, CANCEL_ANGOL);
        assert_eq!(u.megse_gomb_magyar, CANCEL_MAGYAR);
    }
    dup_copy.utkozes_valasz(None);
    assert_eq!(dup_copy.allapot(), &ParbeszedAllapot::Megszakitva);

    let dup_move = FajlmuveletFolyamat::indit(
        InditasMod::Kozvetlen(MuveletFajta::Athelyezes),
        FajlmuveletBemenet::uj(utak, &cel, vec!["a.jpg".to_owned()], HashMap::new()),
    );
    assert!(matches!(
        dup_move.allapot(),
        ParbeszedAllapot::UtkozesValasztas(_)
    ));
    if let ParbeszedAllapot::UtkozesValasztas(u) = dup_move.allapot() {
        assert_eq!(u.cim_angol, DUP_MOVE_CIM_ANGOL);
        assert_eq!(u.cim_magyar, DUP_MOVE_CIM_MAGYAR);
    }

    let hiba = hiba_parbeszed("move", "Nem írható célmappa");
    assert_eq!(hiba.cim_angol, HIBA_CIM_ANGOL);
    assert_eq!(hiba.cim_magyar, HIBA_CIM_MAGYAR);
    assert_eq!(hiba.uzenet, "Nem írható célmappa");
}

#[test]
fn osszegzes_mintak_egyeznek_a_picasapyval() {
    for minta in OSSZEGZES_MINTAK {
        let muvelet = if minta.muvelet == "move" {
            MuveletFajta::Athelyezes
        } else {
            MuveletFajta::Masolas
        };

        let mut eredmeny = KotegEredmeny {
            kesz: (0..minta.kesz_db)
                .map(|i| {
                    (
                        PathBuf::from(format!("/a/ok{i}.jpg")),
                        PathBuf::from(format!("/b/ok{i}.jpg")),
                    )
                })
                .collect(),
            kihagyott: (0..minta.kihagyott_db)
                .map(|i| PathBuf::from(format!("/a/skip{i}.jpg")))
                .collect(),
            hibas: Vec::new(),
            meg_sem_probalva: Vec::new(),
        };
        if minta.nev == "egyszeri_hiba" {
            eredmeny.hibas.push((
                PathBuf::from("/a/rossz.jpg"),
                "Engedély megtagadva".to_owned(),
            ));
        } else {
            for i in 1..=minta.hibas_db {
                eredmeny
                    .hibas
                    .push((PathBuf::from(format!("/a/f{i}.jpg")), format!("oka {i}")));
            }
        }

        assert_eq!(
            hibaok_szoveg(&eredmeny.hibas, UtSzabaly::Posix),
            minta.hibaok,
            "hibaok eltérés: {}",
            minta.nev
        );
        let kapott = osszegzes(muvelet, &eredmeny, UtSzabaly::Posix);
        assert_eq!(
            kapott.is_some(),
            minta.megjelent,
            "megjelenés eltérés: {}",
            minta.nev
        );
        if let Some(parb) = kapott {
            assert_eq!(parb.cim_angol, OSSZEGZES_CIM_ANGOL);
            assert_eq!(parb.cim_magyar, OSSZEGZES_CIM_MAGYAR);
            assert_eq!(parb.kesz_db, minta.kesz_db);
            assert_eq!(parb.kihagyott_db, minta.kihagyott_db);
            assert_eq!(parb.hibas_db, minta.hibas_db);
            assert_eq!(parb.hibaok, minta.hibaok);
            assert_eq!(
                parb.uzenet_angol, minta.angol_uzenet,
                "angol összegzés: {}",
                minta.nev
            );
            assert_eq!(
                parb.uzenet_magyar, minta.magyar_uzenet,
                "magyar összegzés: {}",
                minta.nev
            );
        }
    }
}

#[test]
fn folyamat_allapotgep_atmenetek() {
    let forras = vec![PathBuf::from("/src/a.jpg"), PathBuf::from("/src/b.jpg")];
    let forras_nevek = HashMap::from([(
        PathBuf::from("/src"),
        vec!["a.jpg".to_owned(), "b.jpg".to_owned()],
    )]);
    let cel = PathBuf::from("/dst");

    // 1. Move -> megerősítés -> Mégse
    let mut f = FajlmuveletFolyamat::indit(
        InditasMod::MappabaAthelyezes,
        FajlmuveletBemenet::uj(forras.clone(), &cel, Vec::new(), forras_nevek.clone()),
    );
    assert!(matches!(f.allapot(), ParbeszedAllapot::Megerosites(_)));
    f.megerosites_valasz(false);
    assert_eq!(f.allapot(), &ParbeszedAllapot::Megszakitva);

    // 2. Move -> megerősítés -> elfogad -> nincs ütközés -> rögtön terv
    let mut f = FajlmuveletFolyamat::indit(
        InditasMod::MappabaAthelyezes,
        FajlmuveletBemenet::uj(forras.clone(), &cel, Vec::new(), forras_nevek.clone()),
    );
    f.megerosites_valasz(true);
    match f.allapot() {
        ParbeszedAllapot::VegrehajtasraKesz(terv) => {
            assert!(!terv.megall_hibanal);
            assert_eq!(terv.muvelet, MuveletFajta::Athelyezes);
            assert_eq!(terv.hazirend, UtkozesHazirend::Atnevezes);
            assert_eq!(terv.lepesek.len(), 2);
            assert_eq!(terv.lepesek[0].celnev.as_deref(), Some("a.jpg"));
            assert_eq!(terv.lepesek[1].celnev.as_deref(), Some("b.jpg"));
        }
        mas => assert!(
            matches!(mas, ParbeszedAllapot::VegrehajtasraKesz(_)),
            "várt VegrehajtasraKesz, kapott: {mas:?}"
        ),
    }

    // 3. Move -> megerősítés -> elfogad -> ütközés -> Rename Duplicates
    let mut f = FajlmuveletFolyamat::indit(
        InditasMod::MappabaAthelyezes,
        FajlmuveletBemenet::uj(
            forras.clone(),
            &cel,
            vec!["a.jpg".to_owned()],
            forras_nevek.clone(),
        ),
    );
    f.megerosites_valasz(true);
    match f.allapot() {
        ParbeszedAllapot::UtkozesValasztas(u) => {
            assert_eq!(u.utkozo_nevek, vec!["a.jpg".to_owned()]);
        }
        mas => assert!(
            matches!(mas, ParbeszedAllapot::UtkozesValasztas(_)),
            "várt UtkozesValasztas, kapott: {mas:?}"
        ),
    }
    f.utkozes_valasz(Some(UtkozesHazirend::Atnevezes));
    match f.allapot() {
        ParbeszedAllapot::VegrehajtasraKesz(terv) => {
            assert_eq!(terv.hazirend, UtkozesHazirend::Atnevezes);
            assert_eq!(terv.lepesek[0].celnev.as_deref(), Some("a-1.jpg"));
            assert_eq!(terv.lepesek[1].celnev.as_deref(), Some("b.jpg"));
        }
        mas => assert!(
            matches!(mas, ParbeszedAllapot::VegrehajtasraKesz(_)),
            "várt VegrehajtasraKesz (átnevezés), kapott: {mas:?}"
        ),
    }

    // 4. Paste Copy -> megerősítés -> elfogad -> ütközés -> Skip Duplicates
    let mut f = FajlmuveletFolyamat::indit(
        InditasMod::VagolapBeillesztes {
            muvelet: MuveletFajta::Masolas,
            kozonseges_mappacel: true,
        },
        FajlmuveletBemenet::uj(forras, &cel, vec!["a.jpg".to_owned()], forras_nevek),
    );
    f.megerosites_valasz(true);
    assert!(matches!(f.allapot(), ParbeszedAllapot::UtkozesValasztas(_)));
    f.utkozes_valasz(Some(UtkozesHazirend::Kihagyas));
    match f.allapot() {
        ParbeszedAllapot::VegrehajtasraKesz(terv) => {
            assert!(terv.megall_hibanal);
            assert_eq!(terv.hazirend, UtkozesHazirend::Kihagyas);
            assert_eq!(terv.lepesek[0].teendo, FajlTeendo::Kihagyas);
            assert_eq!(terv.lepesek[0].celnev, None);
            assert_eq!(terv.lepesek[1].teendo, FajlTeendo::Masolas);
            assert_eq!(terv.lepesek[1].celnev.as_deref(), Some("b.jpg"));
        }
        mas => assert!(
            matches!(mas, ParbeszedAllapot::VegrehajtasraKesz(_)),
            "várt VegrehajtasraKesz (kihagyás), kapott: {mas:?}"
        ),
    }

    // 5. Üres kijelölés -> rögtön Megszakítva
    let ures = FajlmuveletFolyamat::indit(
        InditasMod::MappabaAthelyezes,
        FajlmuveletBemenet::uj(Vec::new(), &cel, Vec::new(), HashMap::new()),
    );
    assert_eq!(ures.allapot(), &ParbeszedAllapot::Megszakitva);
}
