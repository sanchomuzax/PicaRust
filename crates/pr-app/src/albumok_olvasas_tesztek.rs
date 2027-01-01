//! Az albumforrás változásészlelésének tesztjei (#362).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pr_index::Index;

use super::{index_nelkul, AlbumForras};
use crate::munkasok::{Foto, Mappa, INDEX_FAJL};

struct Gyoker(PathBuf);

impl Gyoker {
    fn uj(nev: &str) -> Result<Self, String> {
        let ut = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-362-forras-{nev}-{}", std::process::id()));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|h| h.to_string())?;
        }
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }

    /// Egy képes mappa, a megadott ini-tartalommal.
    fn mappa(&self, ini: &str) -> Result<Mappa, String> {
        let ut = self.0.join("kepek");
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        let kep = ut.join("a.jpg");
        std::fs::write(&kep, b"ures-kep").map_err(|h| h.to_string())?;
        std::fs::write(ut.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
        Ok(Mappa {
            ut,
            nev: "kepek".to_owned(),
            fotok: vec![Foto {
                ut: kep,
                meret: 8,
                mtime_ns: 1,
            }],
        })
    }
}

impl Drop for Gyoker {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn tokenek(lista: &crate::albumlista::AlbumLista) -> Vec<&str> {
    lista.albumok().iter().map(|s| s.token()).collect()
}

#[test]
fn az_ini_irasi_hiba_fuggo_rejtese_ujrainditas_utan_is_latszik() -> Result<(), String> {
    let gyoker = Gyoker::uj("942-fuggo-rejtes")?;
    let mappa_ut = gyoker.0.join("kepek");
    std::fs::create_dir_all(&mappa_ut).map_err(|hiba| hiba.to_string())?;
    let kep = mappa_ut.join("a.jpg");
    std::fs::write(&kep, b"kep").map_err(|hiba| hiba.to_string())?;
    let mappa = Mappa {
        ut: mappa_ut.clone(),
        nev: "kepek".to_owned(),
        fotok: vec![Foto {
            ut: kep.clone(),
            meret: 3,
            mtime_ns: 1,
        }],
    };
    crate::rejtett_mappak_pending::ment(
        &gyoker.0,
        &[mappa_ut.to_string_lossy().into_owned()].into(),
    )
    .map_err(|hiba| hiba.to_string())?;

    let adatok = super::rejtett_adatok_ujraolvasasa_mappakkal(&gyoker.0, &[mappa])?;

    assert!(adatok.mappak.contains(&mappa_ut));
    assert!(adatok.kepek.contains(&kep));
    assert!(adatok.sajat.is_empty());
    Ok(())
}

fn index_elakadas(gyorstar: &Path) -> Result<(), String> {
    std::fs::create_dir_all(gyorstar.join(INDEX_FAJL).join("foglalt"))
        .map_err(|hiba| hiba.to_string())
}

fn fuggoben_olvasott_fajl_ir(
    index_ut: &Path,
    tetelek: &[(PathBuf, Vec<PathBuf>)],
) -> Result<(), String> {
    fn hex(ut: &Path) -> String {
        ut.to_string_lossy()
            .as_bytes()
            .iter()
            .map(|bajt| format!("{bajt:02x}"))
            .collect()
    }

    let mut tartalom = String::new();
    for (mappa, kepek) in tetelek {
        tartalom.push_str(&format!("M\t{}\n", hex(mappa)));
        for kep in kepek {
            tartalom.push_str(&format!("K\t{}\n", hex(kep)));
        }
    }
    std::fs::write(index_ut.with_file_name("fuggoben_olvasott.tsv"), tartalom)
        .map_err(|hiba| hiba.to_string())
}

#[test]
fn tartos_indexhibanal_ritkulnak_a_probak_es_valodi_valtozasra_azonnal_probal() -> Result<(), String>
{
    let gyoker = Gyoker::uj("indexhiba-visszalepes")?;
    let mappak = [gyoker.mappa("[a.jpg]\n")?];
    let gyorstar = gyoker.0.join("gyorstar");
    index_elakadas(&gyorstar)?;
    let mut forras = AlbumForras::uj(&gyorstar);

    forras.olvas(&mappak);
    assert_eq!(forras.indexhiba_varakozas, Duration::from_secs(2));
    assert_eq!(forras.indexproba_db, 1);
    for _ in 0..20 {
        assert!(forras.frissites(&mappak, false).is_none());
    }
    assert_eq!(
        forras.indexproba_db, 1,
        "tartós indexhibánál a várakozási időn belül nem szabad újrapróbálni"
    );

    for utem in [4, 8, 16, 32, 60, 60] {
        forras.kovetkezo_indexproba = Some(Instant::now() - Duration::from_millis(1));
        let probak = forras.indexproba_db;
        assert!(forras.frissites(&mappak, false).is_none());
        assert_eq!(forras.indexproba_db, probak + 1);
        assert_eq!(forras.indexhiba_varakozas, Duration::from_secs(utem));
        for _ in 0..20 {
            assert!(forras.frissites(&mappak, false).is_none());
        }
        assert_eq!(forras.indexproba_db, probak + 1);
    }

    let probak = forras.indexproba_db;
    assert!(forras.frissites(&mappak, true).is_none());
    assert_eq!(
        forras.indexproba_db,
        probak + 1,
        "valódi képváltozásnál az indexpróbának azonnal meg kell történnie"
    );
    Ok(())
}

#[test]
fn csak_valtozasra_ad_uj_listat() -> Result<(), String> {
    let gyoker = Gyoker::uj("valtozas")?;
    let mappak = [gyoker.mappa("[a.jpg]\n")?];
    let mut forras = AlbumForras::uj(&gyoker.0.join("gyorstar"));
    let (_, lista, csillagos) = forras.olvas(&mappak);
    assert_eq!(tokenek(&lista), ["]star"]);
    assert!(csillagos.is_empty());
    for _ in 0..10 {
        assert!(forras.frissites(&mappak, false).is_none());
    }
    // a változatlan ini nem olvasódik újra (#1116, PicasaPy 6695)
    assert_eq!(forras.indexproba_db, 1);

    std::fs::write(
        mappak[0].ut.join(".picasa.ini"),
        "[.album:uj]\nname=Uj\ntoken=uj\n[a.jpg]\nalbums=uj\n",
    )
    .map_err(|h| h.to_string())?;
    let lista = forras
        .frissites(&mappak, false)
        .ok_or("az ini változására nem jött lista")?;
    assert_eq!(tokenek(&lista), ["]star", "uj"]);
    assert!(forras.frissites(&mappak, false).is_none());
    assert!(
        forras.frissites(&mappak, true).is_some(),
        "a képek változása is új listát kér"
    );
    Ok(())
}

#[test]
fn az_indulo_olvasatlan_mappak_az_indexbol_jonnek_es_ujraindulaskor_megmaradnak(
) -> Result<(), String> {
    let gyoker = Gyoker::uj("indulo-olvasatlan")?;
    let mappak = [gyoker.mappa("[a.jpg]\n")?];
    let gyorstar = gyoker.0.join("gyorstar");

    let mut elso = AlbumForras::uj(&gyorstar);
    elso.olvas(&mappak);
    assert_eq!(
        elso.indulo_olvasatlan(),
        &HashSet::from([mappak[0].ut.clone()])
    );

    // a jelölést az index tárolja: a változatlan képtár újraindítása sem törli
    let mut masodik = AlbumForras::uj(&gyorstar);
    masodik.olvas(&mappak);
    assert_eq!(
        masodik.indulo_olvasatlan(),
        &HashSet::from([mappak[0].ut.clone()])
    );

    // a megnyitás törlése után az újraindítás már nem jelöl
    let mut index = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|hiba| hiba.to_string())?;
    index
        .olvasottra_allit(&mappak[0].ut)
        .map_err(|hiba| hiba.to_string())?;
    drop(index);
    let mut harmadik = AlbumForras::uj(&gyorstar);
    harmadik.olvas(&mappak);
    assert!(harmadik.indulo_olvasatlan().is_empty());
    Ok(())
}

#[test]
fn az_elso_sikeres_potlo_indexfrissites_feldolgozza_a_fuggo_fajlt_es_megtartja_az_uj_kepet_538(
) -> Result<(), String> {
    let gyoker = Gyoker::uj("fuggo-elso-sikeres-index-538")?;
    let mut mappak = [gyoker.mappa("[a.jpg]\n")?];
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);

    let mut eredeti = AlbumForras::uj(&gyorstar);
    eredeti.olvas(&mappak);
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .olvasottra_allit(&mappak[0].ut)
        .map_err(|hiba| hiba.to_string())?;
    drop(index);
    fuggoben_olvasott_fajl_ir(
        &index_ut,
        &[(mappak[0].ut.clone(), vec![mappak[0].fotok[0].ut.clone()])],
    )?;

    // Az induló indexolvasás hibázik, majd új kép érkezik a későbbi sikeres pótlás előtt.
    let mentett_index = gyorstar.join("index.sqlite.bak");
    std::fs::rename(&index_ut, &mentett_index).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir(&index_ut).map_err(|hiba| hiba.to_string())?;
    let mut forras = AlbumForras::uj(&gyorstar);
    forras.olvas(&mappak);
    std::fs::remove_dir(&index_ut).map_err(|hiba| hiba.to_string())?;
    std::fs::rename(&mentett_index, &index_ut).map_err(|hiba| hiba.to_string())?;

    let uj_kep = mappak[0].ut.join("b.jpg");
    std::fs::write(&uj_kep, b"b").map_err(|hiba| hiba.to_string())?;
    mappak[0].fotok.push(crate::munkasok::Foto {
        ut: uj_kep,
        meret: 1,
        mtime_ns: 2,
    });
    forras.kovetkezo_indexproba = Some(Instant::now() - Duration::from_secs(1));
    assert!(forras.frissites(&mappak, false).is_some());
    assert_eq!(
        forras.indulo_olvasatlan(),
        &HashSet::from([mappak[0].ut.clone()]),
        "a pótló indexfrissítés olvasatlan állapotát a felületi adatnak is meg kell kapnia"
    );
    assert!(forras.olvasatlan_potlas_jelentendo());
    assert!(!forras.olvasatlan_potlas_jelentendo());

    let mut ujraindult = AlbumForras::uj(&gyorstar);
    ujraindult.olvas(&mappak);
    assert_eq!(
        ujraindult.indulo_olvasatlan(),
        &HashSet::from([mappak[0].ut.clone()]),
        "az új képnek olvasatlannak kell maradnia a függő fájl későbbi feldolgozásakor"
    );
    Ok(())
}

#[test]
fn a_fuggo_fajl_ota_erkezett_kepet_rendes_indulaskor_olvasatlannak_hagyja_538() -> Result<(), String>
{
    let gyoker = Gyoker::uj("fuggo-uj-kep-indulas-538")?;
    let mut mappak = [gyoker.mappa("[a.jpg]\n")?];
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    let mut alap = AlbumForras::uj(&gyorstar);
    alap.olvas(&mappak);
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .olvasottra_allit(&mappak[0].ut)
        .map_err(|hiba| hiba.to_string())?;
    drop(index);
    fuggoben_olvasott_fajl_ir(
        &index_ut,
        &[(mappak[0].ut.clone(), vec![mappak[0].fotok[0].ut.clone()])],
    )?;

    let uj_kep = mappak[0].ut.join("b.jpg");
    std::fs::write(&uj_kep, b"b").map_err(|hiba| hiba.to_string())?;
    mappak[0].fotok.push(crate::munkasok::Foto {
        ut: uj_kep,
        meret: 1,
        mtime_ns: 2,
    });

    let mut forras = AlbumForras::uj(&gyorstar);
    forras.olvas(&mappak);
    assert_eq!(
        forras.indulo_olvasatlan(),
        &HashSet::from([mappak[0].ut.clone()]),
        "az új kép nem szerepelt a kilépéskor megnyitott képek között"
    );
    Ok(())
}

#[test]
fn az_olvasottra_hiba_utan_a_megjegyzes_megtartja_a_nem_latott_kepet_538() -> Result<(), String> {
    let gyoker = Gyoker::uj("fuggo-olvasottra-hiba-538")?;
    let mut mappak = vec![gyoker.mappa("[a.jpg]\n")?];
    let masik_mappa = gyoker.0.join("masik");
    std::fs::create_dir_all(&masik_mappa).map_err(|hiba| hiba.to_string())?;
    let masik_kep = masik_mappa.join("b.jpg");
    std::fs::write(&masik_kep, b"b").map_err(|hiba| hiba.to_string())?;
    mappak.push(Mappa {
        ut: masik_mappa.clone(),
        nev: "masik".to_owned(),
        fotok: vec![crate::munkasok::Foto {
            ut: masik_kep.clone(),
            meret: 1,
            mtime_ns: 1,
        }],
    });
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj(&gyorstar).olvas(&mappak);
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    for mappa in &mappak {
        index
            .olvasottra_allit(&mappa.ut)
            .map_err(|hiba| hiba.to_string())?;
    }
    drop(index);
    fuggoben_olvasott_fajl_ir(
        &index_ut,
        &[
            (mappak[0].ut.clone(), vec![mappak[0].fotok[0].ut.clone()]),
            (masik_mappa, vec![masik_kep]),
        ],
    )?;

    let uj_kep = mappak[0].ut.join("c.jpg");
    std::fs::write(&uj_kep, b"c").map_err(|hiba| hiba.to_string())?;
    mappak[0].fotok.push(crate::munkasok::Foto {
        ut: uj_kep,
        meret: 1,
        mtime_ns: 2,
    });

    super::teszt_olvasottra_hiba_egyszer();
    let mut forras = AlbumForras::uj(&gyorstar);
    forras.olvas(&mappak);
    let mentett = crate::olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut);
    assert!(
        mentett
            .iter()
            .any(|tetel| tetel.mappa == mappak[0].ut && tetel.ujabb_kep),
        "az új kép döntését indexfrissítés előtt kell menteni"
    );

    forras.kovetkezo_indexproba = Some(Instant::now() - Duration::from_secs(1));
    assert!(forras.frissites(&mappak, false).is_some());
    assert_eq!(
        forras.indulo_olvasatlan(),
        &HashSet::from([mappak[0].ut.clone()]),
        "az olvasottra hiba utáni sikeres próbálkozásnak vissza kell adnia az olvasatlan mappát"
    );
    assert!(
        crate::olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut).is_empty(),
        "a sikeres újrapróbálás után a saját bejegyzéseket el kell távolítani"
    );

    let mut ujraindult = AlbumForras::uj(&gyorstar);
    ujraindult.olvas(&mappak);
    assert_eq!(
        ujraindult.indulo_olvasatlan(),
        &HashSet::from([mappak[0].ut.clone()]),
        "az indexfrissítés után mentett kép olvasatlan marad újraindításkor"
    );
    Ok(())
}

#[test]
fn a_futas_kozben_erkezo_kep_mappaja_az_indexben_is_olvasatlan_lesz() -> Result<(), String> {
    let gyoker = Gyoker::uj("futas-kozbeni-olvasatlan")?;
    let mappak = [gyoker.mappa("[a.jpg]\n")?];
    let gyorstar = gyoker.0.join("gyorstar");
    let mut forras = AlbumForras::uj(&gyorstar);
    forras.olvas(&mappak);
    let mut index = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|hiba| hiba.to_string())?;
    index
        .olvasottra_allit(&mappak[0].ut)
        .map_err(|hiba| hiba.to_string())?;

    // a mappafigyelő szála ezt hívja a változás észlelése után
    std::fs::write(mappak[0].ut.join("b.jpg"), b"b").map_err(|hiba| hiba.to_string())?;
    let uj_kep = Foto {
        ut: mappak[0].ut.join("b.jpg"),
        meret: 1,
        mtime_ns: 2,
    };
    let uj_mappak = [Mappa {
        fotok: mappak[0].fotok.iter().cloned().chain([uj_kep]).collect(),
        ..mappak[0].clone()
    }];
    forras.frissites(&uj_mappak, true);

    assert_eq!(
        index.olvasatlan_mappak().map_err(|hiba| hiba.to_string())?,
        HashSet::from([mappak[0].ut.clone()]),
        "a mappafigyelő frissítése nem írta az új kép jelölését az indexbe"
    );
    Ok(())
}

#[test]
fn az_index_nelkuli_beolvasas_atveszi_a_csillagokat_az_ini_bol() -> Result<(), String> {
    let gyoker = Gyoker::uj("csillag-index-nelkul")?;
    let mappa = gyoker.mappa("[a.jpg]\nstar=yes\n[b.jpg]\n")?;
    let csillagos_ut = mappa.ut.join("a.jpg");

    let (_, csillagos) = index_nelkul(&[mappa]);

    assert_eq!(csillagos, HashSet::from([csillagos_ut]));
    Ok(())
}

#[test]
fn a_csillagos_kepek_a_frissites_utani_allapotot_adja() -> Result<(), String> {
    let gyoker = Gyoker::uj("csillag-frissites")?;
    let mappak = [gyoker.mappa("[a.jpg]\n")?];
    let csillagos_ut = mappak[0].ut.join("a.jpg");
    let mut forras = AlbumForras::uj(&gyoker.0.join("gyorstar"));

    assert!(forras.csillagos_kepek().is_empty());
    forras.olvas(&mappak);
    std::fs::write(mappak[0].ut.join(".picasa.ini"), "[a.jpg]\nstar=yes\n")
        .map_err(|h| h.to_string())?;
    assert!(forras.frissites(&mappak, false).is_some());

    assert_eq!(forras.csillagos_kepek(), HashSet::from([csillagos_ut]));
    Ok(())
}

#[test]
fn a_levalasztott_mappa_ini_hianya_nem_valtozas() -> Result<(), String> {
    let gyoker = Gyoker::uj("levalasztott")?;
    let mappak = [gyoker.mappa("[.album:uj]\nname=Uj\ntoken=uj\n")?];
    let mut forras = AlbumForras::uj(&gyoker.0.join("gyorstar"));
    forras.olvas(&mappak);

    std::fs::remove_dir_all(&mappak[0].ut).map_err(|h| h.to_string())?;
    assert!(forras.frissites(&mappak, false).is_none());
    Ok(())
}

#[test]
fn a_foglalt_index_utan_ujra_probalja_majd_index_nelkul_adja_a_listat() -> Result<(), String> {
    let gyoker = Gyoker::uj("hibas-index")?;
    let mappak = [gyoker.mappa("[.album:uj]\nname=Uj\ntoken=uj\n")?];
    // az index helyén mappa áll: a megnyitás minden próbánál hibázik
    let gyorstar = gyoker.0.join("gyorstar");
    std::fs::create_dir_all(gyorstar.join(crate::munkasok::INDEX_FAJL).join("x"))
        .map_err(|h| h.to_string())?;
    let mut forras = AlbumForras::uj(&gyorstar);

    assert!(forras.frissites(&mappak, true).is_none());
    assert!(forras.frissites(&mappak, false).is_none());
    let lista = forras
        .frissites(&mappak, false)
        .ok_or("a harmadik próba után sincs lista")?;
    assert_eq!(tokenek(&lista), ["]star", "uj"]);
    Ok(())
}

#[test]
fn harom_indexhiba_es_visszaeses_utan_helyreallo_indexnel_ujra_frissit() -> Result<(), String> {
    let gyoker = Gyoker::uj("helyreallo-index")?;
    let mut mappak = [gyoker.mappa("[.album:uj]\nname=Uj\ntoken=uj\n")?];
    let gyorstar = gyoker.0.join("gyorstar");
    let mut forras = AlbumForras::uj(&gyorstar);
    forras.olvas(&mappak);

    let mut index = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
    index
        .olvasottra_allit(&mappak[0].ut)
        .map_err(|h| h.to_string())?;
    drop(index);

    // új kép érkezik, közben az index átmenetileg nem nyitható
    std::fs::write(mappak[0].ut.join("b.jpg"), b"b").map_err(|h| h.to_string())?;
    mappak[0].fotok.push(Foto {
        ut: mappak[0].ut.join("b.jpg"),
        meret: 1,
        mtime_ns: 2,
    });
    let index_ut = gyorstar.join(INDEX_FAJL);
    let mentett = gyorstar.join("index.sqlite.bak");
    std::fs::rename(&index_ut, &mentett).map_err(|h| h.to_string())?;
    std::fs::create_dir(&index_ut).map_err(|h| h.to_string())?;

    assert!(forras.frissites(&mappak, true).is_none());
    assert!(forras.frissites(&mappak, false).is_none());
    let tartalek = forras
        .frissites(&mappak, false)
        .ok_or("a harmadik próba után sem adott tartalék listát")?;
    assert_eq!(tokenek(&tartalek), ["]star", "uj"]);

    // az index helyreáll; újabb lemezváltozás nélkül is be kell pótolnia az indexfrissítést
    std::fs::remove_dir(&index_ut).map_err(|h| h.to_string())?;
    std::fs::rename(&mentett, &index_ut).map_err(|h| h.to_string())?;
    forras.kovetkezo_indexproba = Some(Instant::now() - Duration::from_secs(1));
    let friss = forras
        .frissites(&mappak, false)
        .ok_or("a helyreállt indexnél elmaradt a pótló indexfrissítés")?;
    assert_eq!(tokenek(&friss), ["]star", "uj"]);
    let index = Index::megnyit(&index_ut).map_err(|h| h.to_string())?;
    assert_eq!(
        index.olvasatlan_mappak().map_err(|h| h.to_string())?,
        HashSet::from([mappak[0].ut.clone()]),
        "a pótló frissítés nem írta az új képet az indexbe"
    );
    Ok(())
}

#[test]
fn az_olvasatlan_fuggo_fajl_irasi_hibaja_nem_hagyja_ki_az_indexfrissitest_538() -> Result<(), String>
{
    let gyoker = Gyoker::uj("fuggo-olvasatlan-iras-hiba")?;
    let mut mappak = [gyoker.mappa("[a.jpg]\n")?];
    let gyorstar = gyoker.0.join("gyorstar");
    let mut forras = AlbumForras::uj(&gyorstar);
    forras.olvas(&mappak);
    let index_ut = gyorstar.join(INDEX_FAJL);
    fuggoben_olvasott_fajl_ir(
        &index_ut,
        &[(mappak[0].ut.clone(), vec![mappak[0].fotok[0].ut.clone()])],
    )?;

    let uj_kep = mappak[0].ut.join("b.jpg");
    std::fs::write(&uj_kep, b"b").map_err(|hiba| hiba.to_string())?;
    mappak[0].fotok.push(Foto {
        ut: uj_kep,
        meret: 1,
        mtime_ns: 2,
    });
    crate::olvasatlan_torles::teszt_fuggoben_iras_hiba_egyszer(&index_ut);

    let lista = forras
        .frissites(&mappak, true)
        .ok_or("a TSV írási hibája megállította az indexfrissítést")?;
    let index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    assert_eq!(tokenek(&lista), ["]star"]);
    assert_eq!(
        index.olvasatlan_mappak().map_err(|hiba| hiba.to_string())?,
        HashSet::from([mappak[0].ut.clone()]),
        "az új kép frissítése és olvasatlan jelölése a függőfájl hibája ellenére is fusson le"
    );
    drop(index);

    let _ = forras
        .frissites(&mappak, true)
        .ok_or("a második indexfrissítés nem futott le")?;
    let index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        index.olvasatlan_mappak().map_err(|hiba| hiba.to_string())?,
        HashSet::from([mappak[0].ut.clone()]),
        "a következő indexfrissítés nem törölheti a sikertelenül mentett újkép-jelölést"
    );
    Ok(())
}

#[test]
fn az_index_nelkuli_indulas_az_inibol_felismeri_a_rejtett_mappat() -> Result<(), String> {
    let gyoker = Gyoker::uj("rejtett-mappa-index-nelkul-indulas")?;
    let mappak = [gyoker.mappa("[Picasa]\nP2category=Hidden Folders\n[a.jpg]\nhidden=no\n")?];
    let gyorstar = gyoker.0.join("gyorstar");
    index_elakadas(&gyorstar)?;

    let (_, lista, _) = AlbumForras::uj(&gyorstar).olvas(&mappak);

    assert!(lista.rejtett_mappak().contains(&mappak[0].ut));
    assert!(lista.rejtettek().contains(&mappak[0].fotok[0].ut));
    Ok(())
}

#[test]
fn indexhiba_frissiteskor_megtartja_a_legutobb_ismert_rejtett_mappat() -> Result<(), String> {
    let gyoker = Gyoker::uj("rejtett-mappa-indexhiba-frissites")?;
    let mappak = [gyoker.mappa("[Picasa]\nP2category=Hidden Folders\n[a.jpg]\n")?];
    let gyorstar = gyoker.0.join("gyorstar");
    let mut forras = AlbumForras::uj(&gyorstar);
    let (_, indulasi_lista, _) = forras.olvas(&mappak);
    assert!(indulasi_lista.rejtett_mappak().contains(&mappak[0].ut));

    std::fs::remove_file(mappak[0].ut.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    std::fs::remove_file(gyorstar.join(INDEX_FAJL)).map_err(|hiba| hiba.to_string())?;
    index_elakadas(&gyorstar)?;

    assert!(forras.frissites(&mappak, true).is_none());
    assert!(forras.frissites(&mappak, false).is_none());
    let lista = forras
        .frissites(&mappak, false)
        .ok_or("a harmadik indexhiba után sem jött tartalék lista")?;

    assert!(lista.rejtett_mappak().contains(&mappak[0].ut));
    assert!(lista.rejtettek().contains(&mappak[0].fotok[0].ut));
    Ok(())
}

#[test]
fn az_olvasottra_hiba_utan_mas_szal_altal_indexelt_uj_kep_mappaja_olvasatlan_marad_538(
) -> Result<(), String> {
    let gyoker = Gyoker::uj("fuggo-olvasottra-hiba-masik-szal-538")?;
    let mut mappak = [gyoker.mappa("[a.jpg]\n")?];
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj(&gyorstar).olvas(&mappak);
    // a felhasználó megnyitotta a mappát, de a törlés kilépésig csak a függő fájlba jutott el
    fuggoben_olvasott_fajl_ir(
        &index_ut,
        &[(mappak[0].ut.clone(), vec![mappak[0].fotok[0].ut.clone()])],
    )?;

    // induláskor az indexfrissítés sikerül, az olvasottra állítás hibázik
    super::teszt_olvasottra_hiba_egyszer();
    let mut forras = AlbumForras::uj(&gyorstar);
    forras.olvas(&mappak);
    assert!(
        !crate::olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut).is_empty(),
        "a hibázott olvasottra állítás bejegyzése a függő fájlban marad"
    );

    // az újrapróbálás előtt új kép érkezik, és a keresőszál már be is indexeli
    let uj_kep = mappak[0].ut.join("b.jpg");
    std::fs::write(&uj_kep, b"b").map_err(|hiba| hiba.to_string())?;
    mappak[0].fotok.push(Foto {
        ut: uj_kep,
        meret: 1,
        mtime_ns: 2,
    });
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index.frissit(&mappak).map_err(|hiba| hiba.to_string())?;
    drop(index);

    forras.kovetkezo_indexproba = Some(Instant::now() - Duration::from_secs(1));
    assert!(forras.frissites(&mappak, false).is_some());
    let index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        index.olvasatlan_mappak().map_err(|hiba| hiba.to_string())?,
        HashSet::from([mappak[0].ut.clone()]),
        "a más szál által indexelt, még nem látott kép mappája nem állítható olvasottra"
    );
    assert!(
        crate::olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut).is_empty(),
        "a sikeres újrapróbálás után a feldolgozott bejegyzés nem marad a függő fájlban"
    );
    Ok(())
}

/// A #664 pontja: a régi U sor után érkező újabb megnyitás a saját képlistájával felülírja a jelzőt.
#[test]
fn az_azonos_mappa_ujabb_megnyitasa_felulirja_a_regi_u_jelzot_664() -> Result<(), String> {
    let gyoker = Gyoker::uj("fuggo-vegyes-bejegyzesek-538")?;
    let mut mappak = [gyoker.mappa("[a.jpg]\n")?];
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj(&gyorstar).olvas(&mappak);
    let regi_kep = mappak[0].fotok[0].ut.clone();

    // az újabb, még nem látott kép már az indexben van, a mappa ezért olvasatlan
    let uj_kep = mappak[0].ut.join("b.jpg");
    std::fs::write(&uj_kep, b"b").map_err(|hiba| hiba.to_string())?;
    mappak[0].fotok.push(Foto {
        ut: uj_kep.clone(),
        meret: 1,
        mtime_ns: 2,
    });
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index.frissit(&mappak).map_err(|hiba| hiba.to_string())?;
    drop(index);

    // a régi U jelző után az új munkamenet mindkét képet megnyitotta és jelöletlenül menti
    let hex = |ut: &Path| -> String {
        ut.to_string_lossy()
            .as_bytes()
            .iter()
            .map(|bajt| format!("{bajt:02x}"))
            .collect()
    };
    let tartalom = format!(
        "M\t{mappa}\tU\nK\t{regi}\nM\t{mappa}\nK\t{uj}\n",
        mappa = hex(&mappak[0].ut),
        regi = hex(&regi_kep),
        uj = hex(&uj_kep),
    );
    std::fs::write(index_ut.with_file_name("fuggoben_olvasott.tsv"), tartalom)
        .map_err(|hiba| hiba.to_string())?;

    // a friss megnyitás az összes képet tartalmazza, ezért a mappa olvasott lesz
    let mut forras = AlbumForras::uj(&gyorstar);
    forras.olvas(&mappak);
    assert!(forras.frissites(&mappak, true).is_some());
    assert_eq!(
        forras.indulo_olvasatlan(),
        &HashSet::new(),
        "a frissebb megnyitás jelzője felülírja a régi U jelzőt"
    );
    assert!(
        crate::olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut).is_empty(),
        "a feldolgozás a mappa minden bejegyzését elfogyasztja"
    );
    Ok(())
}

/// A lelet 1.7 pontja: az újabb kép jelölése nem jut lemezre, az index közben beindexeli az új
/// képet, majd egy másik mappa olvasottra állítása hibázik, és a program kilép. Újraindítás után
/// az új képet kapott mappa olvasatlan marad.
#[test]
fn a_fuggo_ujabb_kep_jelolesenek_irasi_hibaja_ujrainditas_utan_sem_veszti_el_az_olvasatlant_538(
) -> Result<(), String> {
    let gyoker = Gyoker::uj("fuggo-jeloles-hiba-ujrainditas-538")?;
    let mut mappak = vec![gyoker.mappa("[a.jpg]\n")?];
    let masik_mappa = gyoker.0.join("masik");
    std::fs::create_dir_all(&masik_mappa).map_err(|hiba| hiba.to_string())?;
    let masik_kep = masik_mappa.join("g.jpg");
    std::fs::write(&masik_kep, b"g").map_err(|hiba| hiba.to_string())?;
    mappak.push(Mappa {
        ut: masik_mappa.clone(),
        nev: "masik".to_owned(),
        fotok: vec![Foto {
            ut: masik_kep.clone(),
            meret: 1,
            mtime_ns: 1,
        }],
    });
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj(&gyorstar).olvas(&mappak);
    // az első mappát a felhasználó már látta; a másik törlése kilépéskor a függő fájlban maradt
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .olvasottra_allit(&mappak[0].ut)
        .map_err(|hiba| hiba.to_string())?;
    drop(index);
    fuggoben_olvasott_fajl_ir(
        &index_ut,
        &[
            (mappak[0].ut.clone(), vec![mappak[0].fotok[0].ut.clone()]),
            (masik_mappa.clone(), vec![masik_kep]),
        ],
    )?;

    // újabb kép érkezik az első mappába; a jelölés írása és a másik mappa törlése is hibázik
    let uj_kep = mappak[0].ut.join("b.jpg");
    std::fs::write(&uj_kep, b"b").map_err(|hiba| hiba.to_string())?;
    mappak[0].fotok.push(Foto {
        ut: uj_kep,
        meret: 1,
        mtime_ns: 2,
    });
    crate::olvasatlan_torles::teszt_fuggoben_iras_hiba_egyszer(&index_ut);
    super::teszt_olvasottra_hiba_egyszer();
    AlbumForras::uj(&gyorstar).olvas(&mappak);
    let index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    assert!(
        index
            .olvasatlan_mappak()
            .map_err(|hiba| hiba.to_string())?
            .contains(&mappak[0].ut),
        "az indexfrissítés az újabb képet beindexelte és a mappát olvasatlanra jelölte"
    );
    drop(index);

    // kilépés, majd újraindítás: a lemezen maradt bejegyzés nem állíthatja olvasottra
    let mut ujraindult = AlbumForras::uj(&gyorstar);
    ujraindult.olvas(&mappak);
    assert_eq!(
        ujraindult.indulo_olvasatlan(),
        &HashSet::from([mappak[0].ut.clone()]),
        "az újabb képet kapott mappa olvasatlan marad, a másik mappa törlése pedig pótlódik"
    );
    assert!(
        crate::olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut).is_empty(),
        "a feldolgozott bejegyzések nem maradnak a függő fájlban"
    );
    Ok(())
}
