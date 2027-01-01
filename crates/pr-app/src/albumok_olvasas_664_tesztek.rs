use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use pr_index::Index;

use super::AlbumForras;
use crate::munkasok::{Foto, Mappa, INDEX_FAJL};

pub(super) struct Gyoker(pub(super) PathBuf);

static GYOKER_SORSZAM: AtomicU64 = AtomicU64::new(0);

impl Gyoker {
    pub(super) fn uj() -> Result<Self, String> {
        let sorszam = GYOKER_SORSZAM.fetch_add(1, Ordering::Relaxed);
        let ut = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-664-albumok-{}-{sorszam}", std::process::id()));
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }

    pub(super) fn mappa(&self, nev: &str) -> Result<Mappa, String> {
        let ut = self.0.join(nev);
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        let kep = ut.join("a.jpg");
        std::fs::write(&kep, b"tesztkep").map_err(|hiba| hiba.to_string())?;
        Ok(Mappa {
            ut,
            nev: nev.to_owned(),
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

#[test]
fn az_olvasottra_hiba_utan_a_tobbi_fuggo_mappa_feldolgozodik_664() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let mappak = [gyoker.mappa("a-hibas")?, gyoker.mappa("b-sikeres")?];
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    let mut albumok = AlbumForras::uj(&gyorstar);
    albumok.olvas(&mappak);

    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    for mappa in &mappak {
        index
            .olvasatlanra_allit(&mappa.ut)
            .map_err(|hiba| hiba.to_string())?;
    }
    drop(index);
    crate::olvasatlan_torles::tesztek::teszt_fuggoben_olvasott_ir(
        &index_ut,
        &mappak
            .iter()
            .map(|mappa| {
                (
                    mappa.ut.clone(),
                    mappa.fotok.iter().map(|foto| foto.ut.clone()).collect(),
                )
            })
            .collect::<Vec<_>>(),
    )
    .map_err(|hiba| hiba.to_string())?;

    crate::albumok_olvasas::teszt_olvasottra_hiba_egyszer();
    albumok.olvas(&mappak);
    assert!(
        !albumok.utolso_index_frissult(),
        "az induló indexolvasás hibás, ezért az albumlista tartalékból jött"
    );

    let index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        index.olvasatlan_mappak().map_err(|hiba| hiba.to_string())?,
        HashSet::from([mappak[0].ut.clone()]),
        "az első hiba mellett a második mappa olvasottra állítása is lefut"
    );
    assert_eq!(
        crate::olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut)
            .into_iter()
            .map(|tetel| tetel.mappa)
            .collect::<HashSet<_>>(),
        HashSet::from([mappak[0].ut.clone()]),
        "a sikeres mappa TSV-bejegyzése törlődik, a hibásé megmarad"
    );
    assert!(
        albumok.frissites(&mappak, true).is_some(),
        "az indexelés újrapróbálása friss listát ad"
    );
    assert!(albumok.utolso_index_frissult());
    assert!(albumok.indulo_olvasatlan().is_empty());
    assert!(
        crate::olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut).is_empty(),
        "az újrapróbálás törli az első menetben hibásan maradt sort"
    );
    Ok(())
}

#[test]
fn ures_feldolgozott_kotegnel_az_albumindexeles_nem_irja_ujra_a_tsvt_664() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let mappa = gyoker.mappa("csak-hibas")?;
    let mappak = [mappa.clone()];
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    let mut albumok = AlbumForras::uj(&gyorstar);
    albumok.olvas(&mappak);

    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .olvasatlanra_allit(&mappa.ut)
        .map_err(|hiba| hiba.to_string())?;
    drop(index);
    crate::olvasatlan_torles::tesztek::teszt_fuggoben_olvasott_ir(
        &index_ut,
        &[(
            mappa.ut.clone(),
            mappa.fotok.iter().map(|foto| foto.ut.clone()).collect(),
        )],
    )
    .map_err(|hiba| hiba.to_string())?;
    let tsv = index_ut.with_file_name("fuggoben_olvasott.tsv");
    let mut tartalom = std::fs::read(&tsv).map_err(|hiba| hiba.to_string())?;
    tartalom.extend_from_slice(b"csonka-sor\n");
    std::fs::write(&tsv, &tartalom).map_err(|hiba| hiba.to_string())?;

    crate::albumok_olvasas::teszt_olvasottra_hiba_egyszer();
    albumok.olvas(&mappak);

    assert_eq!(
        std::fs::read(&tsv).map_err(|hiba| hiba.to_string())?,
        tartalom,
        "ha egy mappa sem állt sikeresen olvasottra, az albumindexelés ne írja át a TSV-t"
    );
    Ok(())
}

/// A függő fájl mappák szerint rendezve, a mappa, a képek és az `U` jelző hármasaként.
pub(super) fn fuggo_sorok(index_ut: &std::path::Path) -> Vec<(PathBuf, Vec<PathBuf>, bool)> {
    let mut sorok: Vec<_> = crate::olvasatlan_torles::fuggoben_olvasott_beolvas(index_ut)
        .into_iter()
        .map(|tetel| (tetel.mappa, tetel.kepek, tetel.ujabb_kep))
        .collect();
    sorok.sort();
    sorok
}

/// Lelet 1.1: az indexolvasás sem dobja el a még nem indexelt kép sorát.
#[test]
fn az_indexolvasas_a_meg_nem_indexelt_kepet_a_sorban_hagyja_664() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let mappa = gyoker.mappa("mappa")?;
    let mappak = [mappa.clone()];
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    let mut albumok = AlbumForras::uj(&gyorstar);
    albumok.olvas(&mappak);
    let indexelt = mappa.fotok[0].ut.clone();
    // a lemezen ott van, de az index még nem látta
    let nem_indexelt = mappa.ut.join("z.jpg");
    std::fs::write(&nem_indexelt, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    crate::olvasatlan_torles::tesztek::teszt_fuggoben_olvasott_ir(
        &index_ut,
        &[(mappa.ut.clone(), vec![indexelt, nem_indexelt.clone()])],
    )
    .map_err(|hiba| hiba.to_string())?;

    albumok.olvas(&mappak);

    assert_eq!(
        fuggo_sorok(&index_ut),
        vec![(mappa.ut, vec![nem_indexelt], false)]
    );
    Ok(())
}

/// Lelet 1.2: a beolvasás és a törlés között hozzáírt kép és megnyitás megmarad, a régi `U`
/// jelzős mappánál is.
#[test]
fn az_indexolvasas_kozben_hozzairt_kep_es_megnyitas_megmarad_664() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let mut kepes = gyoker.mappa("a-kepes")?;
    let jelolt = gyoker.mappa("b-jelolt")?;
    let kesoi = kepes.ut.join("b.jpg");
    std::fs::write(&kesoi, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    kepes.fotok.push(Foto {
        ut: kesoi.clone(),
        meret: 8,
        mtime_ns: 2,
    });
    let mappak = [kepes.clone(), jelolt.clone()];
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    let mut albumok = AlbumForras::uj(&gyorstar);
    albumok.olvas(&mappak);
    let jelolt_kepek: Vec<PathBuf> = jelolt.fotok.iter().map(|foto| foto.ut.clone()).collect();
    crate::olvasatlan_torles::tesztek::teszt_fuggoben_olvasott_ir(
        &index_ut,
        &[
            (kepes.ut.clone(), vec![kepes.fotok[0].ut.clone()]),
            (jelolt.ut.clone(), jelolt_kepek.clone()),
        ],
    )
    .map_err(|hiba| hiba.to_string())?;
    crate::olvasatlan_torles::fuggoben_olvasott_ujabb_kep_jelol(
        &index_ut,
        &[crate::olvasatlan_torles::FuggobenOlvasott {
            mappa: jelolt.ut.clone(),
            kepek: jelolt_kepek,
            ujabb_kep: true,
        }],
    )
    .map_err(|hiba| hiba.to_string())?;

    crate::albumok_olvasas::teszt_kozbeni_iras(vec![
        (kepes.ut.clone(), vec![kesoi.clone()]),
        (jelolt.ut.clone(), Vec::new()),
    ]);
    albumok.olvas(&mappak);

    assert_eq!(
        fuggo_sorok(&index_ut),
        vec![
            (kepes.ut, vec![kesoi], false),
            (jelolt.ut, Vec::new(), false),
        ],
        "csak a beolvasáskor látott rész kerül ki, a közben írt megnyitás marad"
    );
    Ok(())
}

pub(super) fn fuggoben_ir(
    index_ut: &std::path::Path,
    tetelek: &[(PathBuf, Vec<PathBuf>)],
) -> Result<(), String> {
    crate::olvasatlan_torles::tesztek::teszt_fuggoben_olvasott_ir(index_ut, tetelek)
        .map_err(|hiba| hiba.to_string())
}

fn jelol_ujabb_kepet(
    index_ut: &std::path::Path,
    mappa: &std::path::Path,
    kepek: Vec<PathBuf>,
) -> Result<(), String> {
    crate::olvasatlan_torles::fuggoben_olvasott_ujabb_kep_jelol(
        index_ut,
        &[crate::olvasatlan_torles::FuggobenOlvasott {
            mappa: mappa.to_path_buf(),
            kepek,
            ujabb_kep: true,
        }],
    )
    .map_err(|hiba| hiba.to_string())
}

/// Még egy kép a mappában, a lemezen és a beolvasott listában is.
fn masodik_kep(mappa: &mut Mappa) -> Result<PathBuf, String> {
    let ut = mappa.ut.join("b.jpg");
    std::fs::write(&ut, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    mappa.fotok.push(Foto {
        ut: ut.clone(),
        meret: 8,
        mtime_ns: 2,
    });
    Ok(ut)
}

/// Lelet 1.1: a törölt kép sora a következő induláskor kikerül, `U` jelzővel is.
#[test]
fn a_torolt_kep_sora_a_kovetkezo_indulaskor_kikerul_664() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let mut mappak = [gyoker.mappa("sima")?, gyoker.mappa("u-jelolt")?];
    let torolt = [masodik_kep(&mut mappak[0])?, masodik_kep(&mut mappak[1])?];
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj(&gyorstar).olvas(&mappak);
    fuggoben_ir(
        &index_ut,
        &[
            (mappak[0].ut.clone(), vec![torolt[0].clone()]),
            (mappak[1].ut.clone(), vec![torolt[1].clone()]),
        ],
    )?;
    jelol_ujabb_kepet(&index_ut, &mappak[1].ut, vec![torolt[1].clone()])?;

    for (mappa, kep) in mappak.iter_mut().zip(&torolt) {
        std::fs::remove_file(kep).map_err(|hiba| hiba.to_string())?;
        mappa.fotok.retain(|foto| foto.ut != *kep);
    }
    AlbumForras::uj(&gyorstar).olvas(&mappak);

    assert_eq!(fuggo_sorok(&index_ut), Vec::new());
    Ok(())
}

/// Lelet 1.1: az átnevezett kép régi neve alatt sem marad sor.
#[test]
fn az_atnevezett_kep_sora_a_kovetkezo_indulaskor_kikerul_664() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let mut mappak = [gyoker.mappa("mappa")?];
    let regi = mappak[0].fotok[0].ut.clone();
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj(&gyorstar).olvas(&mappak);
    fuggoben_ir(&index_ut, &[(mappak[0].ut.clone(), vec![regi.clone()])])?;

    let uj = mappak[0].ut.join("atnevezett.jpg");
    crate::lomtar::atnevez_kivarva(&regi, &uj).map_err(|hiba| hiba.to_string())?;
    mappak[0].fotok[0].ut = uj;
    AlbumForras::uj(&gyorstar).olvas(&mappak);

    assert_eq!(fuggo_sorok(&index_ut), Vec::new());
    Ok(())
}

/// Lelet 1.1: a törölt mappa (olvasható szülővel) minden sora kikerül, `U` jelzővel is.
#[test]
fn a_torolt_mappa_sora_a_kovetkezo_indulaskor_kikerul_664() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let torolt = [gyoker.mappa("torolt")?, gyoker.mappa("torolt-u")?];
    let megmarado = gyoker.mappa("megmarado")?;
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj(&gyorstar).olvas(&[torolt[0].clone(), torolt[1].clone(), megmarado.clone()]);
    let kepek = |mappa: &Mappa| vec![mappa.fotok[0].ut.clone(), mappa.ut.join("z.jpg")];
    fuggoben_ir(
        &index_ut,
        &[
            (torolt[0].ut.clone(), kepek(&torolt[0])),
            (torolt[1].ut.clone(), kepek(&torolt[1])),
        ],
    )?;
    jelol_ujabb_kepet(&index_ut, &torolt[1].ut, kepek(&torolt[1]))?;

    for mappa in &torolt {
        std::fs::remove_dir_all(&mappa.ut).map_err(|hiba| hiba.to_string())?;
    }
    AlbumForras::uj(&gyorstar).olvas(&[megmarado]);

    assert_eq!(fuggo_sorok(&index_ut), Vec::new());
    Ok(())
}

/// Lelet 1.1: ha a szülő sem érhető el (leválasztott meghajtó), a sor marad.
#[test]
fn elerhetetlen_szulonel_a_fuggo_sor_marad_664() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let mappak = [gyoker.mappa("mappa")?];
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj(&gyorstar).olvas(&mappak);
    let meghajto = gyoker.0.join("levalasztott");
    let (sima, jelolt) = (meghajto.join("a-sima"), meghajto.join("b-u"));
    fuggoben_ir(
        &index_ut,
        &[
            (sima.clone(), vec![sima.join("z.jpg")]),
            (jelolt.clone(), vec![jelolt.join("z.jpg")]),
        ],
    )?;
    jelol_ujabb_kepet(&index_ut, &jelolt, vec![jelolt.join("z.jpg")])?;

    AlbumForras::uj(&gyorstar).olvas(&mappak);

    assert_eq!(
        fuggo_sorok(&index_ut),
        vec![
            (sima.clone(), vec![sima.join("z.jpg")], false),
            (jelolt.clone(), vec![jelolt.join("z.jpg")], true),
        ]
    );
    Ok(())
}

/// Lelet 1.1: az olvasási hiba nem hiány. A túl hosszú név és a mappa helyén álló fájl nem
/// "nem található" hibát ad, ezért a sor marad.
#[cfg(unix)]
#[test]
fn az_olvasasi_hiba_nem_hiany_a_fuggo_sor_marad_664() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let mappak = [gyoker.mappa("mappa")?];
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj(&gyorstar).olvas(&mappak);
    let hosszu = mappak[0].ut.join("h".repeat(300));
    let fajl = gyoker.0.join("nem-mappa");
    std::fs::write(&fajl, b"x").map_err(|hiba| hiba.to_string())?;
    fuggoben_ir(
        &index_ut,
        &[
            (mappak[0].ut.clone(), vec![hosszu.clone()]),
            (fajl.clone(), vec![fajl.join("z.jpg")]),
        ],
    )?;

    AlbumForras::uj(&gyorstar).olvas(&mappak);

    assert_eq!(
        fuggo_sorok(&index_ut),
        vec![
            (mappak[0].ut.clone(), vec![hosszu], false),
            (fajl.clone(), vec![fajl.join("z.jpg")], false),
        ]
    );
    Ok(())
}

/// Lelet 1.3: egy mappa sikertelen képolvasása nem dobja el a többi mappa takarítását, a hiba
/// pedig utánuk visszamegy.
#[test]
fn egy_mappa_kepolvasasi_hibaja_nem_allitja_meg_a_tobbi_takaritasat_664() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let mappak = [gyoker.mappa("a-hibas")?, gyoker.mappa("b-sikeres")?];
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    let mut albumok = AlbumForras::uj(&gyorstar);
    albumok.olvas(&mappak);
    let kepek = |mappa: &Mappa| vec![mappa.fotok[0].ut.clone()];
    fuggoben_ir(
        &index_ut,
        &[
            (mappak[0].ut.clone(), kepek(&mappak[0])),
            (mappak[1].ut.clone(), kepek(&mappak[1])),
        ],
    )?;

    super::feldolgozott::teszt_kepek_hiba_egyszer(&mappak[0].ut);
    albumok.olvas(&mappak);

    assert!(
        !albumok.utolso_index_frissult(),
        "a képolvasási hiba visszamegy a hívónak"
    );
    assert_eq!(
        fuggo_sorok(&index_ut),
        vec![(mappak[0].ut.clone(), kepek(&mappak[0]), false)]
    );
    Ok(())
}

/// #719: egy meglévő, üres mappa a `helyi` mappától eltérő fájlrendszeren.
#[cfg(unix)]
fn idegen_ures_mappa(helyi: &std::path::Path) -> Result<PathBuf, String> {
    use std::os::unix::fs::MetadataExt;

    const JELOLTEK: [&str; 5] = [
        "/dev/mqueue",
        "/dev/hugepages",
        "/dev/shm",
        "/run/lock",
        "/run",
    ];
    let sajat = std::fs::metadata(helyi)
        .map_err(|hiba| hiba.to_string())?
        .dev();
    JELOLTEK
        .iter()
        .map(std::path::Path::new)
        .find(|jelolt| {
            std::fs::metadata(jelolt).is_ok_and(|adat| adat.dev() != sajat)
                && std::fs::read_dir(jelolt).is_ok_and(|mut tartalom| tartalom.next().is_none())
        })
        .map(std::path::Path::to_path_buf)
        .ok_or_else(|| format!("nincs üres mappa másik fájlrendszeren: {JELOLTEK:?}"))
}

/// #719: az üres, de olvasható csatolási ponton a hiányzó képek nem számítanak eltűntnek,
/// és az alatta lévő, nem található mappa függő sora is megmarad.
#[cfg(unix)]
#[test]
fn ures_olvashato_csatolasi_pontnal_a_fuggo_sor_marad_719() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let mappak = [gyoker.mappa("mappa")?];
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj(&gyorstar).olvas(&mappak);

    let idegen = idegen_ures_mappa(&gyoker.0)?;
    let csatolas = gyoker.0.join("csatolas");
    std::os::unix::fs::symlink(&idegen, &csatolas).map_err(|hiba| hiba.to_string())?;
    let al = csatolas.join("al");
    let (pont_kep, al_kep) = (csatolas.join("a.jpg"), al.join("b.jpg"));
    fuggoben_ir(
        &index_ut,
        &[
            (csatolas.clone(), vec![pont_kep.clone()]),
            (al.clone(), vec![al_kep.clone()]),
        ],
    )?;
    jelol_ujabb_kepet(&index_ut, &al, vec![al_kep.clone()])?;

    AlbumForras::uj(&gyorstar).olvas(&mappak);

    let mut vart = vec![(csatolas, vec![pont_kep], false), (al, vec![al_kep], true)];
    vart.sort();
    assert_eq!(fuggo_sorok(&index_ut), vart);
    Ok(())
}

/// #719: a szülőjével együtt törölt mappa függő sora kikerül, ha a figyelt gyökér elérhető.
#[test]
fn torolt_szulomappa_fuggo_sora_kikerul_a_kovetkezo_indulaskor_719() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let keptar = gyoker.0.join("keptar");
    let mappaut = |nev: &str| -> Result<Mappa, String> {
        let ut = keptar.join(nev);
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        let kep = ut.join("a.jpg");
        std::fs::write(&kep, b"tesztkep").map_err(|hiba| hiba.to_string())?;
        Ok(Mappa {
            ut,
            nev: nev.to_owned(),
            fotok: vec![Foto {
                ut: kep,
                meret: 8,
                mtime_ns: 1,
            }],
        })
    };
    let gyerek = mappaut("szulo/gyerek")?;
    let gyerek_u = mappaut("szulo-u/gyerek")?;
    let megmarado = mappaut("megmarado")?;
    let gyorstar = gyoker.0.join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
    std::fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[keptar.to_string_lossy().into_owned()]),
    )
    .map_err(|hiba| hiba.to_string())?;
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj(&gyorstar).olvas(&[gyerek.clone(), gyerek_u.clone(), megmarado.clone()]);

    let kepek = |mappa: &Mappa| vec![mappa.fotok[0].ut.clone(), mappa.ut.join("z.jpg")];
    fuggoben_ir(
        &index_ut,
        &[
            (gyerek.ut.clone(), kepek(&gyerek)),
            (gyerek_u.ut.clone(), kepek(&gyerek_u)),
        ],
    )?;
    jelol_ujabb_kepet(&index_ut, &gyerek_u.ut, kepek(&gyerek_u))?;

    std::fs::remove_dir_all(keptar.join("szulo")).map_err(|hiba| hiba.to_string())?;
    std::fs::remove_dir_all(keptar.join("szulo-u")).map_err(|hiba| hiba.to_string())?;
    AlbumForras::uj(&gyorstar).olvas(&[megmarado]);

    assert_eq!(fuggo_sorok(&index_ut), Vec::new());
    Ok(())
}

/// #719: a kizárt mappa függő sora nem marad bent örökre, `U` jelzővel sem.
#[test]
fn kizart_mappa_fuggo_sora_nem_marad_bent_orokre_719() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let kizart = gyoker.mappa("kizart")?;
    let kizart_al = gyoker.mappa("kizart-os/al")?;
    let megmarado = gyoker.mappa("megmarado")?;
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj(&gyorstar).olvas(&[kizart.clone(), kizart_al.clone(), megmarado.clone()]);

    let kepek = |mappa: &Mappa| vec![mappa.fotok[0].ut.clone()];
    fuggoben_ir(
        &index_ut,
        &[
            (kizart.ut.clone(), kepek(&kizart)),
            (kizart_al.ut.clone(), kepek(&kizart_al)),
        ],
    )?;
    jelol_ujabb_kepet(&index_ut, &kizart_al.ut, kepek(&kizart_al))?;

    let kizart_os = gyoker.0.join("kizart-os");
    let scanlist = pr_scan::scanlist::write_scan_list(
        &[],
        &[
            kizart.ut.to_string_lossy().into_owned(),
            kizart_os.to_string_lossy().into_owned(),
        ],
        &[],
    );
    std::fs::write(gyorstar.join(crate::beallitas_tar::SCANLIST_FAJL), scanlist)
        .map_err(|hiba| hiba.to_string())?;
    AlbumForras::uj(&gyorstar).olvas(&[megmarado]);

    assert_eq!(fuggo_sorok(&index_ut), Vec::new());
    Ok(())
}

/// #719: a megadott fő gyökér (`uj_gyokerrel`) `watchedfolders.txt` nélkül is jelzi a törölt
/// szülőmappát, a hiányzó külön figyelt gyökér viszont leválasztott meghajtóként megmarad.
#[test]
fn torolt_szulomappa_gyokerrel_es_hianyzo_figyelt_gyoker_719() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let keptar = gyoker.0.join("keptar");
    let szulo_gyerek = keptar.join("szulo/gyerek");
    let megmarado_ut = keptar.join("megmarado");
    std::fs::create_dir_all(&szulo_gyerek).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&megmarado_ut).map_err(|hiba| hiba.to_string())?;
    let kep_1 = szulo_gyerek.join("a.jpg");
    let kep_2 = megmarado_ut.join("b.jpg");
    std::fs::write(&kep_1, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    std::fs::write(&kep_2, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    let gyerek = Mappa {
        ut: szulo_gyerek.clone(),
        nev: "gyerek".to_owned(),
        fotok: vec![Foto {
            ut: kep_1.clone(),
            meret: 8,
            mtime_ns: 1,
        }],
    };
    let megmarado = Mappa {
        ut: megmarado_ut,
        nev: "megmarado".to_owned(),
        fotok: vec![Foto {
            ut: kep_2,
            meret: 8,
            mtime_ns: 1,
        }],
    };

    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj_gyokerrel(&gyorstar, &keptar).olvas(&[gyerek, megmarado.clone()]);

    let kulso_meghajto = gyoker.0.join("kulso-usb");
    let kulso_mappa = kulso_meghajto.join("2025/nyar");
    let kulso_kep = kulso_mappa.join("k.jpg");
    std::fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[
            keptar.to_string_lossy().into_owned(),
            kulso_meghajto.to_string_lossy().into_owned(),
        ]),
    )
    .map_err(|hiba| hiba.to_string())?;
    fuggoben_ir(
        &index_ut,
        &[
            (szulo_gyerek, vec![kep_1]),
            (kulso_mappa.clone(), vec![kulso_kep.clone()]),
        ],
    )?;

    std::fs::remove_dir_all(keptar.join("szulo")).map_err(|hiba| hiba.to_string())?;
    AlbumForras::uj_gyokerrel(&gyorstar, &keptar).olvas(&[megmarado]);

    assert_eq!(
        fuggo_sorok(&index_ut),
        vec![(kulso_mappa, vec![kulso_kep], false)],
        "a gyökér alatti törölt szülőmappa kikerül, a hiányzó külső figyelt gyökér marad"
    );
    Ok(())
}
