//! A #664 kilépési mentési határesetek próbái.

use super::*;

#[path = "olvasatlan_torles_664_sorok_tesztek.rs"]
mod sorok;

struct TesztKonyvtar(PathBuf);

impl TesztKonyvtar {
    fn uj() -> Result<Self, String> {
        static SORSZAM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let Some(gyoker) = manifest.ancestors().nth(2) else {
            return Err("a repó gyökere elérhető".to_owned());
        };
        let gyoker = gyoker.join(".tmp").join(format!(
            "pr-664-fuggoben-{}-{}",
            std::process::id(),
            SORSZAM.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        Ok(Self(gyoker))
    }
}

impl Drop for TesztKonyvtar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A függő fájl egy mappájának feldolgozása a mostani pillanatfelvétellel.
fn feldolgoz(index_ut: &Path, mappa: &Path, kepek: Vec<PathBuf>) -> Result<(), String> {
    let (_, pillanat) = fuggoben_olvasott_pillanatfelvetel(index_ut);
    fuggoben_olvasott_torol(
        index_ut,
        &[FuggobenOlvasott {
            mappa: mappa.to_path_buf(),
            kepek,
            ujabb_kep: false,
        }],
        pillanat,
    )
    .map_err(|hiba| hiba.to_string())
}

#[test]
fn olvasatlan_osszevonasnal_az_ujabb_megnyitas_felulirja_a_regi_u_jelzot_664() -> Result<(), String>
{
    let mappa = PathBuf::from("megnyitott mappa");
    let regi_kep = mappa.join("a.jpg");
    let uj_kep = mappa.join("b.jpg");

    let osszevont = mappankent_osszevon(vec![
        FuggobenOlvasott {
            mappa: mappa.clone(),
            kepek: vec![regi_kep.clone()],
            ujabb_kep: true,
        },
        FuggobenOlvasott {
            mappa: mappa.clone(),
            kepek: vec![uj_kep.clone()],
            ujabb_kep: false,
        },
    ]);

    assert_eq!(
        osszevont,
        vec![FuggobenOlvasott {
            mappa,
            kepek: vec![regi_kep, uj_kep],
            ujabb_kep: false,
        }],
        "az újabb megnyitás jelzője írja felül a régi U jelzőt, a képek összeolvadnak"
    );
    Ok(())
}

#[test]
fn olvasatlan_ujabb_megnyitas_kilep_ujraindul_es_az_indexben_olvasott_marad_664(
) -> Result<(), String> {
    use crate::munkasok::{Foto, Mappa};

    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let mappa = konyvtar.0.join("megnyitott mappa");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let elso_kep = mappa.join("a.jpg");
    let uj_kep = mappa.join("b.jpg");
    std::fs::write(&elso_kep, b"a").map_err(|hiba| hiba.to_string())?;
    std::fs::write(&uj_kep, b"b").map_err(|hiba| hiba.to_string())?;
    let mappa_adat = Mappa {
        ut: mappa.clone(),
        nev: "megnyitott mappa".to_owned(),
        fotok: vec![
            Foto {
                ut: elso_kep.clone(),
                meret: 1,
                mtime_ns: 1,
            },
            Foto {
                ut: uj_kep.clone(),
                meret: 1,
                mtime_ns: 2,
            },
        ],
    };
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(std::slice::from_ref(&mappa_adat))
        .map_err(|hiba| hiba.to_string())?;
    index
        .olvasatlanra_allit(&mappa)
        .map_err(|hiba| hiba.to_string())?;
    drop(index);

    fuggoben_olvasott_ir(&index_ut, &[(mappa.clone(), vec![elso_kep.clone()])])
        .map_err(|hiba| hiba.to_string())?;
    fuggoben_olvasott_ujabb_kep_jelol(
        &index_ut,
        &[FuggobenOlvasott {
            mappa: mappa.clone(),
            kepek: vec![elso_kep.clone()],
            ujabb_kep: true,
        }],
    )
    .map_err(|hiba| hiba.to_string())?;

    let mentett_index = konyvtar.0.join("index.sqlite.bak");
    std::fs::rename(&index_ut, &mentett_index).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir(&index_ut).map_err(|hiba| hiba.to_string())?;
    let varakozas = OlvasatlanTorlesVarakozas::uj(index_ut.clone());
    varakozas
        .ujratorlendo
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(
            "mappa".to_owned(),
            (mappa.clone(), vec![elso_kep.clone(), uj_kep.clone()]),
        );
    varakozas.varando.store(true, Ordering::Release);
    assert_eq!(
        varakozas.varj_kilepeskor(Duration::from_secs(2)),
        Some(true)
    );
    varakozas.kivar();
    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![FuggobenOlvasott {
            mappa: mappa.clone(),
            kepek: vec![elso_kep.clone(), uj_kep.clone()],
            ujabb_kep: false,
        }],
        "az új kilépési mentés írja felül a régi U jelzőt és egyesíti a megnyitott képeket"
    );

    std::fs::remove_dir(&index_ut).map_err(|hiba| hiba.to_string())?;
    std::fs::rename(&mentett_index, &index_ut).map_err(|hiba| hiba.to_string())?;
    let mut ujraindult = crate::albumok_olvasas::AlbumForras::uj(&konyvtar.0);
    ujraindult.olvas(&[mappa_adat]);
    assert!(
        ujraindult.indulo_olvasatlan().is_empty(),
        "az újraindítás a frissen megnyitott mappát olvasottnak állítja"
    );
    Ok(())
}

#[test]
fn olvasatlan_torles_az_osszevont_mappasorbol_csak_a_feldolgozott_kepet_veszi_ki_664(
) -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let mappa = konyvtar.0.join("közös mappa");
    let elso_kep = mappa.join("a.jpg");
    let masodik_kep = mappa.join("b.jpg");
    fuggoben_olvasott_ir(&index_ut, &[(mappa.clone(), vec![elso_kep.clone()])])
        .map_err(|hiba| hiba.to_string())?;
    fuggoben_olvasott_ir(&index_ut, &[(mappa.clone(), vec![masodik_kep.clone()])])
        .map_err(|hiba| hiba.to_string())?;

    feldolgoz(&index_ut, &mappa, vec![masodik_kep])?;
    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![FuggobenOlvasott {
            mappa: mappa.clone(),
            kepek: vec![elso_kep.clone()],
            ujabb_kep: false,
        }],
        "a még fel nem dolgozott kép sora megmarad"
    );
    feldolgoz(&index_ut, &mappa, vec![elso_kep])?;
    assert!(
        !fuggoben_olvasott_ut(&index_ut).exists(),
        "ha minden kép feldolgozott, a mappa sora kikerül"
    );
    Ok(())
}

#[test]
fn olvasatlan_ujabb_kep_jeloles_megnyitas_utan_megmarad_664() -> Result<(), String> {
    use crate::munkasok::{Foto, Mappa};

    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let mappa = konyvtar.0.join("uj_kep_utan_is_olvasatlan");
    let kep = mappa.join("a.jpg");
    let uj_kep = mappa.join("b.jpg");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    std::fs::write(&kep, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    std::fs::write(&uj_kep, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    let mappa_adat = Mappa {
        ut: mappa.clone(),
        nev: "uj_kep_utan_is_olvasatlan".to_owned(),
        fotok: [&kep, &uj_kep]
            .into_iter()
            .map(|ut| Foto {
                ut: ut.clone(),
                meret: 8,
                mtime_ns: 1,
            })
            .collect(),
    };
    // az új képet a figyelő már beindexelte: újraindításkor csak az `U` jelző védi a mappát
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(std::slice::from_ref(&mappa_adat))
        .map_err(|hiba| hiba.to_string())?;
    index
        .olvasatlanra_allit(&mappa)
        .map_err(|hiba| hiba.to_string())?;
    drop(index);

    // a megnyitás mentése jelöletlen, a pillanatfelvétel után érkező kép `U` jelzést tesz rá
    fuggoben_olvasott_ir(&index_ut, &[(mappa.clone(), vec![kep.clone()])])
        .map_err(|hiba| hiba.to_string())?;
    let (_, pillanat) = fuggoben_olvasott_pillanatfelvetel(&index_ut);
    let megnyitas = FuggobenOlvasott {
        mappa: mappa.clone(),
        kepek: vec![kep],
        ujabb_kep: false,
    };
    let jelolt = FuggobenOlvasott {
        ujabb_kep: true,
        ..megnyitas.clone()
    };
    fuggoben_olvasott_ujabb_kep_jelol(&index_ut, std::slice::from_ref(&jelolt))
        .map_err(|hiba| hiba.to_string())?;
    fuggoben_olvasott_torol(&index_ut, &[megnyitas], pillanat).map_err(|hiba| hiba.to_string())?;

    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![jelolt],
        "a később érkező U jelzést a megnyitás törlése nem viheti el"
    );
    let mut albumok = crate::albumok_olvasas::AlbumForras::uj(&konyvtar.0);
    albumok.olvas(&[mappa_adat]);
    assert!(
        albumok.indulo_olvasatlan().contains(&mappa),
        "a jelölt mappa a már beindexelt új kép mellett is olvasatlan marad"
    );
    Ok(())
}

#[test]
fn olvasatlan_ures_feldolgozas_csak_a_kep_nelkuli_sort_torli_664() -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let kepes = konyvtar.0.join("kepes mappa");
    let kep_nelkuli = konyvtar.0.join("kep nelkul megnyitott mappa");
    let regi_kep = kepes.join("a.jpg");
    fuggoben_olvasott_ir(
        &index_ut,
        &[
            (kepes.clone(), vec![regi_kep.clone()]),
            (kep_nelkuli.clone(), Vec::new()),
        ],
    )
    .map_err(|hiba| hiba.to_string())?;

    feldolgoz(&index_ut, &kep_nelkuli, Vec::new())?;
    feldolgoz(&index_ut, &kepes, Vec::new())?;

    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![FuggobenOlvasott {
            mappa: kepes,
            kepek: vec![regi_kep],
            ujabb_kep: false,
        }],
        "az üres feldolgozás a még fel nem dolgozott képet nem dobhatja el"
    );
    Ok(())
}

#[test]
fn olvasatlan_kilepo_munkat_indit_ketszer_a_keso_mentest_megvarja_664() -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let elso_mappa = konyvtar.0.join("elso-mappa");
    let elso_kep = elso_mappa.join("a.jpg");
    let masodik_mappa = konyvtar.0.join("masodik-mappa");
    let masodik_kep = masodik_mappa.join("b.jpg");
    let varakozas = OlvasatlanTorlesVarakozas::uj(index_ut.clone());
    let kiirva = teszt_kilepo_iras_jelzo(&index_ut);

    let sor = index_sor::sorra_var(&index_ut);
    varakozas
        .ujratorlendo
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(
            "elso".to_owned(),
            (elso_mappa.clone(), vec![elso_kep.clone()]),
        );
    varakozas.varando.store(true, Ordering::Release);
    assert!(varakozas.kilepo_munkat_indit());
    kiirva
        .recv_timeout(Duration::from_secs(10))
        .map_err(|hiba| format!("az első kilépési mentés nem írta ki a TSV-t: {hiba}"))?;

    varakozas
        .ujratorlendo
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(
            "masodik".to_owned(),
            (masodik_mappa.clone(), vec![masodik_kep.clone()]),
        );
    varakozas.varando.store(true, Ordering::Release);
    let kilepo_torlesek_elotte = varakozas.teszt_kilepo_munkak_szama();
    assert_eq!(
        varakozas.varj_kilepeskor(Duration::from_secs(2)),
        Some(false),
        "a második kör megvárja a késői mentést, de az első indexsor-feladat kifut a határidőből"
    );
    let aktiv = *varakozas
        .aktiv
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner);

    assert_eq!(
        aktiv, 1,
        "a késői mentőszál befejeződött, az első indexmunkát továbbra is várjuk"
    );
    assert_eq!(
        varakozas.teszt_kilepo_munkak_szama(),
        kilepo_torlesek_elotte,
        "a második kör nem indít új kilépési indexmunkát"
    );
    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![
            FuggobenOlvasott {
                mappa: elso_mappa,
                kepek: vec![elso_kep],
                ujabb_kep: false,
            },
            FuggobenOlvasott {
                mappa: masodik_mappa,
                kepek: vec![masodik_kep],
                ujabb_kep: false,
            },
        ],
        "az első és a második kör munkája is a TSV-ben marad"
    );

    drop(sor);
    varakozas.kivar();
    Ok(())
}

/// Lelet 1.3: a második kör a valódi `torol_mappat` úton érkező, kép nélküli megnyitást is menti,
/// a még futó törlőszálat megvárja, és nem indít új indexmunkát.
#[test]
fn olvasatlan_masodik_kilepesi_kor_a_kep_nelkuli_megnyitast_menti_es_a_szalat_megvarja_664(
) -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let mappa = konyvtar.0.join("keson-megnyitott");
    let (ki, _be) = std::sync::mpsc::channel();
    let mut torlo = OlvasatlanTorlo::uj(index_ut.clone(), ki);
    let varakozas = torlo.varakozas();
    assert_eq!(
        varakozas.varj_kilepeskor(Duration::ZERO),
        None,
        "az első körben nincs munka"
    );

    let sor = index_sor::sorra_var(&index_ut);
    torlo.torol(mappa.clone());
    let indexmunkak = varakozas.teszt_kilepo_munkak_szama();
    assert_eq!(
        varakozas.varj_kilepeskor(Duration::from_secs(2)),
        Some(false),
        "a második kör a még futó törlőszálat megvárja"
    );
    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![FuggobenOlvasott {
            mappa,
            kepek: Vec::new(),
            ujabb_kep: false,
        }],
        "a kép nélküli késői megnyitás a függő fájlba kerül"
    );
    assert_eq!(
        varakozas.teszt_kilepo_munkak_szama(),
        indexmunkak,
        "a második kör nem indít új kilépő indexmunkát"
    );
    drop(sor);
    varakozas.kivar();
    Ok(())
}

#[test]
fn olvasatlan_kilepesi_varakozas_utan_uj_munka_a_tsvben_marad_664() -> Result<(), String> {
    use crate::munkasok::{Foto, Mappa};

    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let mappa = konyvtar.0.join("ujra_megnyitott_mappa");
    let kep = mappa.join("a.jpg");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    std::fs::write(&kep, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    let adat = Mappa {
        ut: mappa.clone(),
        nev: "ujra_megnyitott_mappa".to_owned(),
        fotok: vec![Foto {
            ut: kep.clone(),
            meret: 8,
            mtime_ns: 1,
        }],
    };
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(std::slice::from_ref(&adat))
        .map_err(|hiba| hiba.to_string())?;
    index
        .olvasatlanra_allit(&mappa)
        .map_err(|hiba| hiba.to_string())?;
    drop(index);

    let varakozas = OlvasatlanTorlesVarakozas::uj(index_ut.clone());
    assert_eq!(varakozas.varj_kilepeskor(Duration::ZERO), None);
    varakozas
        .ujratorlendo
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(
            "ujra-megnyitott".to_owned(),
            (mappa.clone(), vec![kep.clone()]),
        );
    varakozas.varando.store(true, Ordering::Release);

    let sor = index_sor::sorra_var(&index_ut);
    assert_eq!(
        varakozas.varj_kilepeskor(Duration::from_secs(2)),
        Some(true),
        "a második kör a háttérben ment, és a zárási várakozás megvárta"
    );
    let iro_szal = FUGGOBEN_IRAS_SZALAK
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&fuggoben_olvasott_ut(&index_ut))
        .cloned();
    assert_eq!(
        iro_szal.as_deref(),
        Some("picarust-olvasottra-kilepes"),
        "a második kör TSV-írása is kilépő háttérszálon fut"
    );
    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![FuggobenOlvasott {
            mappa: mappa.clone(),
            kepek: vec![kep],
            ujabb_kep: false,
        }],
        "a később sorba került mappa mentése megmarad a következő indulásra"
    );
    drop(sor);
    varakozas.kivar();
    let index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    assert!(
        index
            .olvasatlan_mappak()
            .map_err(|hiba| hiba.to_string())?
            .contains(&mappa),
        "a második körben érkező megnyitás jelölése nem törlődik megváratlan szálon"
    );
    Ok(())
}

#[test]
fn olvasatlan_kilepeskor_a_sikeres_mappak_tsv_sorai_hiba_mellett_is_torlodnek_664(
) -> Result<(), String> {
    use crate::munkasok::{Foto, Mappa};

    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let sikeres = konyvtar.0.join("a-sikeres");
    let hibas = konyvtar.0.join("b-hibas");
    let sikeres_kep = sikeres.join("a.jpg");
    let hibas_kep = hibas.join("b.jpg");
    for (mappa, kep) in [(&sikeres, &sikeres_kep), (&hibas, &hibas_kep)] {
        std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
        std::fs::write(kep, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    }
    let mappak = [
        Mappa {
            ut: sikeres.clone(),
            nev: "sikeres".to_owned(),
            fotok: vec![Foto {
                ut: sikeres_kep.clone(),
                meret: 8,
                mtime_ns: 1,
            }],
        },
        Mappa {
            ut: hibas.clone(),
            nev: "hibas".to_owned(),
            fotok: vec![Foto {
                ut: hibas_kep.clone(),
                meret: 8,
                mtime_ns: 1,
            }],
        },
    ];
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index.frissit(&mappak).map_err(|hiba| hiba.to_string())?;
    for mappa in &mappak {
        index
            .olvasatlanra_allit(&mappa.ut)
            .map_err(|hiba| hiba.to_string())?;
    }
    drop(index);

    let varakozas = OlvasatlanTorlesVarakozas::uj(index_ut.clone());
    varakozas
        .ujratorlendo
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .extend([
            ("sikeres".to_owned(), (sikeres, vec![sikeres_kep])),
            ("hibas".to_owned(), (hibas.clone(), vec![hibas_kep.clone()])),
        ]);
    varakozas.varando.store(true, Ordering::Release);
    super::tesztek::teszt_kilepo_olvasottra_hiba_egyszer(&index_ut, &hibas);
    assert_eq!(
        varakozas.varj_kilepeskor(Duration::from_secs(2)),
        Some(true)
    );
    varakozas.kivar();

    let index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        index.olvasatlan_mappak().map_err(|hiba| hiba.to_string())?,
        std::collections::HashSet::from([hibas.clone()]),
        "a hibás mappa olvasatlan marad, a másik olvasottra áll"
    );
    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![FuggobenOlvasott {
            mappa: hibas,
            kepek: vec![hibas_kep],
            ujabb_kep: false,
        }],
        "a sikertelen mappa függő sora megmarad, a másik sikeres sora törlődik"
    );
    Ok(())
}

#[test]
fn olvasatlan_kilepeskor_a_nem_indexelt_mappa_megmarad_a_sikeres_mellett_664() -> Result<(), String>
{
    use crate::munkasok::{Foto, Mappa};

    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let sikeres = konyvtar.0.join("a-sikeres");
    let nem_indexelt = konyvtar.0.join("b-nem-indexelt");
    let sikeres_kep = sikeres.join("a.jpg");
    let nem_indexelt_kep = nem_indexelt.join("b.jpg");
    std::fs::create_dir_all(&sikeres).map_err(|hiba| hiba.to_string())?;
    std::fs::write(&sikeres_kep, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&nem_indexelt).map_err(|hiba| hiba.to_string())?;
    std::fs::write(&nem_indexelt_kep, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    let sikeres_mappa = Mappa {
        ut: sikeres.clone(),
        nev: "sikeres".to_owned(),
        fotok: vec![Foto {
            ut: sikeres_kep.clone(),
            meret: 8,
            mtime_ns: 1,
        }],
    };
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(std::slice::from_ref(&sikeres_mappa))
        .map_err(|hiba| hiba.to_string())?;
    index
        .olvasatlanra_allit(&sikeres)
        .map_err(|hiba| hiba.to_string())?;
    drop(index);

    let varakozas = OlvasatlanTorlesVarakozas::uj(index_ut.clone());
    varakozas
        .ujratorlendo
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .extend([
            (
                "sikeres".to_owned(),
                (sikeres.clone(), vec![sikeres_kep.clone()]),
            ),
            (
                "nem-indexelt".to_owned(),
                (nem_indexelt.clone(), vec![nem_indexelt_kep.clone()]),
            ),
        ]);
    varakozas.varando.store(true, Ordering::Release);
    assert_eq!(
        varakozas.varj_kilepeskor(Duration::from_secs(2)),
        Some(true)
    );
    varakozas.kivar();
    let index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    assert!(
        !index
            .olvasatlan_mappak()
            .map_err(|hiba| hiba.to_string())?
            .contains(&sikeres),
        "az indexelt mappa olvasott lesz"
    );
    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![FuggobenOlvasott {
            mappa: nem_indexelt,
            kepek: vec![nem_indexelt_kep],
            ujabb_kep: false,
        }],
        "az indexelt sor eltűnik, az indexben nem található kép függő marad"
    );
    Ok(())
}

#[test]
fn olvasatlan_torles_a_bent_marado_mappa_u_jelzojet_megtartja_664() -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let kesobb_jelolt = konyvtar.0.join("a-kesobb-jelolt");
    let reszben = konyvtar.0.join("b-reszben-indexelt");
    let kesobbi = [kesobb_jelolt.join("a.jpg"), kesobb_jelolt.join("b.jpg")];
    let reszleges = [reszben.join("c.jpg"), reszben.join("d.jpg")];
    fuggoben_olvasott_ir(
        &index_ut,
        &[
            (kesobb_jelolt.clone(), kesobbi.to_vec()),
            (reszben.clone(), reszleges.to_vec()),
        ],
    )
    .map_err(|hiba| hiba.to_string())?;
    let (_, pillanat) = fuggoben_olvasott_pillanatfelvetel(&index_ut);
    // ugyanarra a mappára a pillanatfelvétel után érkezik `U`
    fuggoben_olvasott_ujabb_kep_jelol(
        &index_ut,
        &[FuggobenOlvasott {
            mappa: kesobb_jelolt.clone(),
            kepek: kesobbi.to_vec(),
            ujabb_kep: true,
        }],
    )
    .map_err(|hiba| hiba.to_string())?;

    // az egyik tétel jelöletlen megnyitás, a másiknál a feldolgozás talált újabb képet
    fuggoben_olvasott_torol(
        &index_ut,
        &[
            FuggobenOlvasott {
                mappa: kesobb_jelolt.clone(),
                kepek: vec![kesobbi[0].clone()],
                ujabb_kep: false,
            },
            FuggobenOlvasott {
                mappa: reszben.clone(),
                kepek: vec![reszleges[0].clone()],
                ujabb_kep: true,
            },
        ],
        pillanat,
    )
    .map_err(|hiba| hiba.to_string())?;

    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![
            FuggobenOlvasott {
                mappa: kesobb_jelolt,
                kepek: kesobbi.to_vec(),
                ujabb_kep: true,
            },
            FuggobenOlvasott {
                mappa: reszben,
                kepek: vec![reszleges[1].clone()],
                ujabb_kep: true,
            },
        ],
        "a később jelölt mappa sora érintetlen, a maradék sor megtartja az U jelzőt"
    );
    Ok(())
}
