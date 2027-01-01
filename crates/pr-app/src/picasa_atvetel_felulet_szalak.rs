//! A Picasa-párbeszéd háttérszálai: felderítés, tallózás, mentés és adatimport.

use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::beallitas_tar::{BeallitasIro, BEALLITAS_FAJL};
use crate::naplo;
use crate::picasa_atvetel::{
    AdatImportEredmeny, KeresesiKornyezet, Muvelet, PicasaAtvetel, PicasaTelepites,
    UtvonalLekepzes, INDULASI_AJANLAT_KULCSA,
};

use super::fajlmuveletek::{db3_mappa, figyelt_mappak_mentese, google_mappa, Fajlrendszer};
use super::{
    sor_lekepezheto, AdatImportFuttato, AdatImportReszlet, FelderitesiAdat, FigyeltLista,
    MappaValaszto, TallozasiCel, Uzenet,
};

/// A háttérmunkát elindító szál: `(név, munka)`; a próbák ezt cserélik hibázóra.
type SzalIndito<'a> = &'a dyn Fn(&str, Box<dyn FnOnce() + Send>) -> std::io::Result<()>;

fn szalat_indit(nev: &str, munka: Box<dyn FnOnce() + Send>) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name(nev.to_owned())
        .spawn(munka)
        .map(|_| ())
}

pub(super) fn inditsd_indulasi_felderitest(
    ki: Sender<Uzenet>,
    gyorstar: PathBuf,
    kornyezet: KeresesiKornyezet,
    lekepzes: UtvonalLekepzes,
    iro: Option<BeallitasIro>,
) {
    inditsd_indulasi_felderitest_szallal(ki, (gyorstar, kornyezet, lekepzes, iro), &szalat_indit);
}

pub(super) fn inditsd_indulasi_felderitest_szallal(
    ki: Sender<Uzenet>,
    (gyorstar, kornyezet, lekepzes, _iro): (
        PathBuf,
        KeresesiKornyezet,
        UtvonalLekepzes,
        Option<BeallitasIro>,
    ),
    indito: SzalIndito,
) {
    let hibaki = ki.clone();
    let inditas = indito(
        "picarust-picasa-indulas",
        Box::new(move || {
            let mar_megvolt = indulasi_ajanlat_megvolt(&gyorstar);
            let dontes = PicasaAtvetel::indulasi_kereses_inditasa(mar_megvolt);
            // A `discovery/startupOfferDone` kulcsot a felületi szál csak akkor írja ki,
            // amikor az ajánlat ténylegesen megnyílik (vagy nincs mit felajánlani): így a
            // közben megnyitott adatablak miatt elmaradt ajánlat a következő indításkor sem vész el.
            // Az induláskori keresés hibáját a PicasaPy nem mutatja (discoveryFailed "startup").
            let adat = if dontes.keres_indul {
                felderites(&kornyezet, lekepzes)
                    .map_err(|hiba| {
                        naplo(&format!(
                            "a Picasa induláskori keresése nem sikerült: {hiba}"
                        ));
                    })
                    .ok()
            } else {
                None
            };
            let _ = ki.send(Uzenet::IndulasiFelderites { mar_megvolt, adat });
        }),
    );
    if let Err(hiba) = inditas {
        // az eredmény nélküli üzenet nélkül a `keres_fut` örökre igaz maradna; a jelző állapota
        // nem ismert, ezért a már megvolt ajánlatként kezeljük, és nem nyitunk ablakot
        let _ = hibaki.send(Uzenet::IndulasiFelderites {
            mar_megvolt: true,
            adat: None,
        });
        naplo(&format!(
            "a Picasa induláskori keresése nem indult el: {hiba}"
        ));
    }
}

pub(super) fn inditsd_interaktiv_felderitest(
    ki: Sender<Uzenet>,
    kornyezet: KeresesiKornyezet,
    lekepzes: UtvonalLekepzes,
) {
    let hibaki = ki.clone();
    let inditas = std::thread::Builder::new()
        .name("picarust-picasa-kereses".to_owned())
        .spawn(move || {
            let _ = ki.send(Uzenet::InteraktivFelderites(felderites(
                &kornyezet, lekepzes,
            )));
        });
    if let Err(hiba) = inditas {
        let _ = hibaki.send(Uzenet::InteraktivFelderites(Err(hiba.to_string())));
        naplo(&format!("a Picasa keresése nem indult el: {hiba}"));
    }
}

pub(super) fn inditsd_tallozast(
    ki: Sender<Uzenet>,
    cel: TallozasiCel,
    kiindulo: String,
    cim: &'static str,
    valaszto: MappaValaszto,
) {
    inditsd_tallozast_szallal(ki, cel, kiindulo, cim, valaszto, &szalat_indit);
}

pub(super) fn inditsd_tallozast_szallal(
    ki: Sender<Uzenet>,
    cel: TallozasiCel,
    kiindulo: String,
    cim: &'static str,
    valaszto: MappaValaszto,
    indito: SzalIndito<'_>,
) {
    let hibaki = ki.clone();
    let inditas = indito(
        "picarust-picasa-tallozas",
        Box::new(move || {
            let (valasztott, hiba) = match valaszto(&kiindulo, cim) {
                Ok(mappa) => (mappa, None),
                Err(hiba) => (None, Some(hiba)),
            };
            let _ = ki.send(Uzenet::TallozasKesz {
                cel,
                valasztott,
                hiba,
            });
        }),
    );
    if let Err(hiba) = inditas {
        let _ = hibaki.send(Uzenet::TallozasKesz {
            cel,
            valasztott: None,
            hiba: Some(hiba.to_string()),
        });
        naplo(&format!("a Picasa tallózó nem indult el: {hiba}"));
    }
}

pub(super) fn inditsd_figyelt_mappak_menteset(
    ki: Sender<Uzenet>,
    fo_gyoker: PathBuf,
    gyorstar: PathBuf,
    utak: Vec<String>,
) {
    inditsd_figyelt_mappak_menteset_szallal(ki, fo_gyoker, gyorstar, utak, &szalat_indit);
}

pub(super) fn inditsd_figyelt_mappak_menteset_szallal(
    ki: Sender<Uzenet>,
    fo_gyoker: PathBuf,
    gyorstar: PathBuf,
    utak: Vec<String>,
    indito: SzalIndito<'_>,
) {
    let hibaki = ki.clone();
    let inditas = indito(
        "picarust-picasa-atvetel-mentes",
        Box::new(move || {
            let eredmeny = figyelt_mappak_mentese(&fo_gyoker, &gyorstar, &utak);
            let _ = ki.send(Uzenet::MentesKesz { eredmeny });
        }),
    );
    if let Err(hiba) = inditas {
        let _ = hibaki.send(Uzenet::MentesNemIndult(hiba.to_string()));
        naplo(&format!("a Picasa átvétel mentése nem indult el: {hiba}"));
    }
}

/// Az adatimport háttérszála. Az üres mezős (automatikus) futás a telepítéseket maga keresi
/// meg, ha a felület még nem ismeri őket: az adatablak megnyitása nem indít felderítést.
pub(super) fn inditsd_picasa_adatimportot(
    ki: Sender<Uzenet>,
    muvelet: Muvelet,
    telepitesek: Vec<PicasaTelepites>,
    kornyezet: KeresesiKornyezet,
    importalo: AdatImportFuttato,
) {
    inditsd_picasa_adatimportot_szallal(
        ki,
        muvelet,
        telepitesek,
        kornyezet,
        importalo,
        &szalat_indit,
    );
}

pub(super) fn inditsd_picasa_adatimportot_szallal(
    ki: Sender<Uzenet>,
    muvelet: Muvelet,
    telepitesek: Vec<PicasaTelepites>,
    kornyezet: KeresesiKornyezet,
    importalo: AdatImportFuttato,
    indito: SzalIndito<'_>,
) {
    let hibaki = ki.clone();
    let inditas = indito(
        "picarust-picasa-adatimport",
        Box::new(move || {
            let telepitesek =
                if muvelet == Muvelet::AutomatikusAdatAtvetel && telepitesek.is_empty() {
                    crate::picasa_atvetel::felderit_telepiteseket(&Fajlrendszer, &kornyezet)
                } else {
                    telepitesek
                };
            let reszlet_ki = ki.clone();
            let eredmeny = importalo(&muvelet, &telepitesek, &|reszlet| {
                let _ = reszlet_ki.send(Uzenet::AdatImportReszlet(reszlet));
            });
            let _ = ki.send(Uzenet::AdatImportKesz(eredmeny));
        }),
    );
    if let Err(hiba) = inditas {
        let _ = hibaki.send(Uzenet::AdatImportKesz(Err(hiba.to_string())));
        naplo(&format!("a Picasa adatimport nem indult el: {hiba}"));
    }
}

pub(super) fn picasa_adatimport_futtatasa(
    muvelet: &Muvelet,
    telepitesek: &[PicasaTelepites],
    index_fajl: &Path,
    atad: &dyn Fn(AdatImportReszlet),
) -> Result<Option<AdatImportEredmeny>, String> {
    let mappak = match muvelet {
        Muvelet::AutomatikusAdatAtvetel => telepitesek
            .iter()
            .filter_map(|telepites| telepites.picasa2_mappa.as_deref())
            .map(PathBuf::from)
            .collect::<Vec<_>>(),
        Muvelet::KeziAdatAtvetel(ut) if ut.trim().is_empty() => {
            return Err(crate::picasa_atvetel::HIBA_KOD_KEZI_FORRAS_KELL.to_string())
        }
        Muvelet::KeziAdatAtvetel(ut) => vec![PathBuf::from(ut)],
        _ => return Ok(None),
    };
    if mappak.is_empty() {
        return Ok(None);
    }
    // a megadott mappa megmarad a hibaüzenethez, a motor szövege változatlan (#1206)
    let parok: Vec<_> = mappak.iter().map(|m| (m.clone(), db3_mappa(m))).collect();
    let db3_mappak: Vec<PathBuf> = parok.iter().map(|(_, db3)| db3.clone()).collect();
    let figyelt_mappak = picasa_figyelt_mappai(&db3_mappak);

    let remapper = if cfg!(windows) {
        pr_index::pmp_thumbindex::PathRemapper::azonos_lekepezes()
    } else {
        pr_index::pmp_thumbindex::PathRemapper::from_mappings([(
            "Z:\\".to_string(),
            "/".to_string(),
        )])
    };
    // A PicasaPy menete: mappánként beolvassa a db3-at és kiírja a `.picasa.ini`-be, az indexet
    // csak a végén nyitja (névtelen arcok, videódátum), így hibás db3-nál nem jön létre index.
    // A névjegyzék figyelmeztetése és a jelszó mappánként, azonnal megy tovább: egy későbbi
    // lépés hibája így nem nyeli el őket.
    let mut eredmeny = AdatImportEredmeny::default();
    // a képek útja, amelyekhez adatot írtunk (#1206)
    let mut irt_kepek: HashSet<PathBuf> = HashSet::new();
    // a képek mappái, amelyek nem találhatók ezen a gépen (#1206)
    let mut hianyzo_mappak: HashSet<PathBuf> = HashSet::new();
    let mut rekordok = Vec::new();
    for (megadott, mappa) in parok {
        let (mappa_rekordok, beolvasas) = pr_index::pmp_importer::beolvas_db3(&mappa, &remapper)
            .map_err(|hiba| {
                let hiba = hiba.to_string();
                // későbbi adatbázis hibájánál a már átvett képek száma sem vész el (#1206)
                kepeket_jelent(atad, &irt_kepek, &hianyzo_mappak);
                if megadott != mappa && !adatbazis_van(&megadott) && !adatbazis_van(&mappa) {
                    format!("{hiba} Megadott mappa: {}", megadott.display())
                } else {
                    hiba
                }
            })?;
        for rekord in &mappa_rekordok {
            if let Some(szulo) = Path::new(&rekord.local_path).parent() {
                if !szulo.is_dir() {
                    hianyzo_mappak.insert(szulo.to_path_buf());
                }
            }
        }
        wordhash_kihagyott_naplo(beolvasas.wordhash_kihagyott, crate::naplo);
        if let Some(figyelmeztetes) = super::kiegeszites::nevjegyzek_egyesites(&mappa, index_fajl) {
            atad(AdatImportReszlet::Figyelmeztetes(figyelmeztetes));
        }
        let jelent = pr_index::pmp_atvetel::ini_atvetel_kepekkel(&mappa_rekordok, &mut irt_kepek)
            .map_err(|hiba| {
            kepeket_jelent(atad, &irt_kepek, &hianyzo_mappak);
            hiba.to_string()
        })?;
        osszead_szamlalot(&mut eredmeny.mappak, jelent.mappak)?;
        osszead_szamlalot(&mut eredmeny.kulcsszo, jelent.kulcsszo)?;
        osszead_szamlalot(&mut eredmeny.hely, jelent.hely)?;
        osszead_szamlalot(&mut eredmeny.arc, jelent.arc)?;
        osszead_szamlalot(&mut eredmeny.kihagyott, jelent.kihagyott)?;
        rekordok.extend(mappa_rekordok);
        if let Some(lenyomat) = super::kiegeszites::rejtett_jelszo_atvetel(&mappa, index_fajl) {
            atad(AdatImportReszlet::RejtettJelszo(lenyomat));
        }
    }
    let _index_sor = crate::index_sor::sorra_var(index_fajl);
    // a csak az indexbe írt adat is a képhez tartozik, minden kép egyszer számít (#1206)
    pr_index::pmp_arc_atvetel::nevtelen_arcok_atvetele_kepekkel(
        &rekordok,
        index_fajl,
        &mut irt_kepek,
    )
    .map_err(|hiba| {
        kepeket_jelent(atad, &irt_kepek, &hianyzo_mappak);
        hiba.to_string()
    })?;
    let video = pr_index::pmp_atvetel::videodatumok_atvetele_kepekkel(
        &rekordok,
        index_fajl,
        &mut irt_kepek,
    );
    osszead_szamlalot(&mut eredmeny.videodatum, video.videodatum)?;
    osszead_szamlalot(&mut eredmeny.videodatum_hiba, video.videodatum_hiba)?;
    // csak ép adatbázis után: a hibás átvétel semmit nem módosít (#1206)
    atad(AdatImportReszlet::Kepek {
        kepek: irt_kepek.len(),
        hianyzo_mappak: hianyzo_mappak.len(),
    });
    atad(AdatImportReszlet::FigyeltMappak(figyelt_mappak));
    Ok(Some(eredmeny))
}

/// A már átvett képek száma hibánál is kimegy, ha egyáltalán volt átvett kép (#1206).
fn kepeket_jelent(
    atad: &dyn Fn(AdatImportReszlet),
    irt_kepek: &HashSet<PathBuf>,
    hianyzo_mappak: &HashSet<PathBuf>,
) {
    if !irt_kepek.is_empty() {
        atad(AdatImportReszlet::Kepek {
            kepek: irt_kepek.len(),
            hianyzo_mappak: hianyzo_mappak.len(),
        });
    }
}

fn osszead_szamlalot(cel: &mut usize, ertek: u64) -> Result<(), String> {
    let ertek = usize::try_from(ertek).map_err(|hiba| hiba.to_string())?;
    *cel = cel
        .checked_add(ertek)
        .ok_or_else(|| "Az adatátvételi számláló túl nagy".to_string())?;
    Ok(())
}

/// A felismert adatmappa a `db3` almappájával, ha az adatbázis abban van (#1206).
fn db3_utvonal(ut: &str) -> String {
    db3_mappa(Path::new(ut)).to_string_lossy().into_owned()
}

/// Van-e Picasa-adatbázis a mappában (`thumbindex.db`, kis- és nagybetűtől függetlenül).
fn adatbazis_van(mappa: &Path) -> bool {
    fs::read_dir(mappa).is_ok_and(|bejegyzesek| {
        bejegyzesek.flatten().any(|bejegyzes| {
            bejegyzes
                .file_name()
                .to_str()
                .is_some_and(|nev| nev.eq_ignore_ascii_case("thumbindex.db"))
        })
    })
}

/// A `Picasa2Albums` figyelt mappái, a lista állapotával együtt (#1206).
fn picasa_figyelt_mappai(db3_mappak: &[PathBuf]) -> FigyeltLista {
    let kornyezet = KeresesiKornyezet {
        kezi_jeloltek: db3_mappak
            .iter()
            .filter_map(|db3| google_mappa(db3))
            .map(|ut| ut.to_string_lossy().into_owned())
            .collect(),
        ..KeresesiKornyezet::default()
    };
    let telepitesek = crate::picasa_atvetel::felderit_telepiteseket(&Fajlrendszer, &kornyezet);
    let lista_van = telepitesek.iter().any(|telepites| {
        telepites
            .watched_folders_fajl
            .as_deref()
            .is_some_and(|fajl| Path::new(fajl).is_file())
    });
    // kimaradtnak csak a le nem képezhető sor számít, az ismétlődő értelmezhető nem (#1206)
    let (mut sorok, mut kimaradt) = (0usize, 0usize);
    for fajl in telepitesek
        .iter()
        .filter_map(|t| t.watched_folders_fajl.as_deref())
    {
        let Ok(bajtok) = fs::read(fajl) else { continue };
        for sor in String::from_utf8_lossy(&bajtok).lines() {
            let sor = sor.trim().trim_start_matches('\u{feff}').trim();
            if !sor.is_empty() {
                sorok += 1;
                kimaradt += usize::from(!sor_lekepezheto(sor));
            }
        }
    }
    match crate::picasa_atvetel::watched_folders_javaslatok(
        &Fajlrendszer,
        &telepitesek,
        UtvonalLekepzes::Alapertelmezett,
    ) {
        Ok(javaslatok) if !javaslatok.is_empty() => {
            // a kimaradt sorok száma is kimondva, nem csak a naplóban (#1206)
            FigyeltLista::Utak(
                javaslatok.into_iter().map(|mappa| mappa.utvonal).collect(),
                kimaradt,
            )
        }
        Ok(_) if sorok > 0 => FigyeltLista::NemVehetoAt(sorok),
        Ok(_) if lista_van => FigyeltLista::Ures,
        Ok(_) => FigyeltLista::Hianyzo,
        Err(hiba) => {
            naplo(&format!("a Picasa figyelt mappái nem olvashatók: {hiba}"));
            FigyeltLista::Olvashatatlan(hiba)
        }
    }
}

/// A PicasaPy `detectedDataFolder()` megfelelője: csak a telepítéseket kérdezi, javaslatot nem tölt.
pub(super) fn inditsd_adatmappa_felismerest(ki: Sender<Uzenet>, kornyezet: KeresesiKornyezet) {
    let hibaki = ki.clone();
    let inditas = std::thread::Builder::new()
        .name("picarust-picasa-adatmappa".to_owned())
        .spawn(move || {
            let telepitesek =
                crate::picasa_atvetel::felderit_telepiteseket(&Fajlrendszer, &kornyezet);
            let mappa =
                PicasaAtvetel::elso_picasa2_adatmappa(&telepitesek).map(|ut| db3_utvonal(&ut));
            let _ = ki.send(Uzenet::AdatMappaFelismerve(mappa));
        });
    if let Err(hiba) = inditas {
        let _ = hibaki.send(Uzenet::AdatMappaFelismerve(None));
        naplo(&format!(
            "a Picasa2-adatmappa felismerése nem indult el: {hiba}"
        ));
    }
}

/// A telepítések és a `WatchedFolders.txt` javaslatai; a fájl olvasási hibája hibaként marad.
pub(super) fn felderites(
    kornyezet: &KeresesiKornyezet,
    lekepzes: UtvonalLekepzes,
) -> Result<FelderitesiAdat, String> {
    let forras = Fajlrendszer;
    let mut telepitesek = crate::picasa_atvetel::felderit_telepiteseket(&forras, kornyezet);
    for telepites in &mut telepitesek {
        telepites.picasa2_mappa = telepites.picasa2_mappa.as_deref().map(db3_utvonal);
    }
    let javaslatok =
        crate::picasa_atvetel::watched_folders_javaslatok(&forras, &telepitesek, lekepzes)?;
    Ok(FelderitesiAdat {
        telepitesek,
        javaslatok,
    })
}

pub(crate) fn keresesi_kornyezet() -> KeresesiKornyezet {
    keresesi_kornyezet_forrasbol(
        &|nev| env::var_os(nev).map(|ut| ut.to_string_lossy().into_owned()),
        cfg!(windows),
    )
}

/// A keresés környezete a megadott környezetiváltozó-olvasóból.
pub(super) fn keresesi_kornyezet_forrasbol(
    env_ut: &dyn Fn(&str) -> Option<String>,
    windows_e: bool,
) -> KeresesiKornyezet {
    // Windowson a USERPROFILE, máshol a HOME az elsődleges (a PicasaPy `Path.home()` szerint)
    let (elso, masodik) = if windows_e {
        ("USERPROFILE", "HOME")
    } else {
        ("HOME", "USERPROFILE")
    };
    let home = env_ut(elso).or_else(|| env_ut(masodik));
    KeresesiKornyezet {
        windows_e,
        localappdata: env_ut("LOCALAPPDATA"),
        home,
        wineprefix: env_ut("WINEPREFIX"),
        windows_old: None,
        kezi_jeloltek: Vec::new(),
    }
}

pub(super) fn indulasi_ajanlat_megvolt(gyorstar: &Path) -> bool {
    let tartalom = fs::read_to_string(gyorstar.join(BEALLITAS_FAJL)).unwrap_or_default();
    tartalom
        .lines()
        .filter_map(|sor| sor.split_once('='))
        .filter(|(kulcs, _)| kulcs.trim() == INDULASI_AJANLAT_KULCSA)
        .map(|(_, ertek)| ertek.trim())
        .next_back()
        .is_some_and(|ertek| PicasaAtvetel::indulasi_ajanlat_megvolt_ertek(Some(ertek)))
}

fn wordhash_kihagyott_naplo(darab: u64, naplozo: impl FnOnce(&str)) {
    if darab > 0 {
        let sor = format!("Picasa-import: wordhash_kihagyott={darab}");
        naplozo(&sor);
    }
}

#[cfg(test)]
#[path = "picasa_atvetel_felulet_szalak_450_tesztek.rs"]
mod picasa_atvetel_felulet_szalak_450_tesztek;

#[cfg(test)]
mod tesztek_1206 {
    use super::*;

    struct TesztMappa(PathBuf);

    impl Drop for TesztMappa {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn teszt_mappa(nev: &str) -> Result<TesztMappa, String> {
        let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp");
        fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        let cel = gyoker.join(format!("pr-1206-{nev}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&cel);
        fs::create_dir_all(&cel).map_err(|hiba| hiba.to_string())?;
        Ok(TesztMappa(cel))
    }

    /// A telepítés szerkezete, listával vagy anélkül.
    fn szerkezet(mappa: &TesztMappa, lista: Option<&[u8]>) -> Result<PathBuf, String> {
        let db3 = mappa.0.join("Google").join("Picasa2").join("db3");
        fs::create_dir_all(&db3).map_err(|hiba| hiba.to_string())?;
        if let Some(tartalom) = lista {
            let albumok = mappa.0.join("Google").join("Picasa2Albums");
            fs::create_dir_all(&albumok).map_err(|hiba| hiba.to_string())?;
            fs::write(albumok.join("WatchedFolders.txt"), tartalom)
                .map_err(|hiba| hiba.to_string())?;
        }
        Ok(db3)
    }

    #[test]
    fn a_figyelt_lista_harom_allapota_kulon_1206() -> Result<(), String> {
        let hianyzo = teszt_mappa("hianyzo")?;
        assert_eq!(
            picasa_figyelt_mappai(&[szerkezet(&hianyzo, None)?]),
            FigyeltLista::Hianyzo
        );
        let ures = teszt_mappa("ures")?;
        assert_eq!(
            picasa_figyelt_mappai(&[szerkezet(&ures, Some(b""))?]),
            FigyeltLista::Ures
        );
        // a BOM-os, különben üres lista is üres (#1206)
        let bom = teszt_mappa("bom")?;
        assert_eq!(
            picasa_figyelt_mappai(&[szerkezet(&bom, Some(&[0xef, 0xbb, 0xbf]))?]),
            FigyeltLista::Ures
        );
        let olvashatatlan = teszt_mappa("olvashatatlan")?;
        let allapot = picasa_figyelt_mappai(&[szerkezet(&olvashatatlan, Some(&[0xff, 0xfe]))?]);
        assert!(
            matches!(allapot, FigyeltLista::Olvashatatlan(_)),
            "{allapot:?}"
        );
        let utak = teszt_mappa("utak")?;
        let allapot = picasa_figyelt_mappai(&[szerkezet(&utak, Some(b"Z:\\fotok\r\n"))?]);
        match &allapot {
            FigyeltLista::Utak(utak, kimaradt) => {
                assert_eq!(*kimaradt, 0);
                assert_eq!(utak.len(), 1);
                assert!(utak[0].contains("fotok"), "{utak:?}");
                #[cfg(not(windows))]
                assert_eq!(utak[0], "/fotok");
            }
            mas => return Err(format!("nem Utak: {mas:?}")),
        }
        // a listán van sor, de ezen a gépen nem képezhető le: nem üres lista (#1206)
        let nem_atveheto = teszt_mappa("nem-atveheto")?;
        let allapot = picasa_figyelt_mappai(&[szerkezet(&nem_atveheto, Some(b"D:\\Fotok\r\n"))?]);
        #[cfg(not(windows))]
        assert_eq!(allapot, FigyeltLista::NemVehetoAt(1));
        #[cfg(windows)]
        assert!(matches!(allapot, FigyeltLista::Utak(_, 0)), "{allapot:?}");
        Ok(())
    }

    #[test]
    fn adatbazis_nelkul_a_hiba_a_megadott_utat_nevezi_meg_1206() -> Result<(), String> {
        let mappa = teszt_mappa("adatbazis-nelkul")?;
        let db3 = szerkezet(&mappa, None)?;
        // csak a bélyegkép-gyorstár indexe van meg, adatbázis nincs (#1206)
        fs::write(db3.join("thumbs_index.db"), b"").map_err(|hiba| hiba.to_string())?;
        let megadott = mappa.0.join("Google").join("Picasa2");
        let hiba = picasa_adatimport_futtatasa(
            &Muvelet::KeziAdatAtvetel(megadott.to_string_lossy().into_owned()),
            &[],
            &mappa.0.join("index.db"),
            &|_| {},
        )
        .err()
        .ok_or_else(|| "hibát vártam".to_string())?;
        assert!(hiba.contains("Nem található thumbindex.db"), "{hiba}");
        assert!(hiba.contains("thumbs_index.db"), "{hiba}");
        assert!(
            hiba.ends_with(format!("Megadott mappa: {}", megadott.display()).as_str()),
            "{hiba}"
        );
        // a nem létező mappa hibája is a motor szövege marad
        let nem_letezo = mappa.0.join("nincs-ilyen");
        let hiba = picasa_adatimport_futtatasa(
            &Muvelet::KeziAdatAtvetel(nem_letezo.to_string_lossy().into_owned()),
            &[],
            &mappa.0.join("index.db"),
            &|_| {},
        )
        .err()
        .ok_or_else(|| "hibát vártam".to_string())?;
        assert!(hiba.contains("[Errno 2]"), "{hiba}");
        // a motor a visszaperjelet kétszer írja ki, ahogy a PicasaPy (#1206)
        let vart_ut = nem_letezo.to_string_lossy().replace('\\', "\\\\");
        assert!(hiba.contains(&vart_ut), "{hiba}");
        Ok(())
    }

    /// Valódi db3 a motoron és az `atad` hívásán át (#1206): az a.jpg kulcsszava már bent van,
    /// ezért kihagyott, a helye és az arca új, több mezővel is egy képnek számít. A második
    /// futás semmit nem ír, a képszám nulla.
    #[test]
    fn a_kepszam_valodi_db3_mellett_pontos_1206() -> Result<(), String> {
        let mappa = teszt_mappa("kepszam")?;
        let db3 = szerkezet(&mappa, None)?;
        let picasa2 = db3
            .parent()
            .ok_or_else(|| "a db3 mappának nincs szülője".to_string())?
            .to_path_buf();
        let fotok = mappa.0.join("fotok");
        fs::create_dir_all(&fotok).map_err(|hiba| hiba.to_string())?;
        super::super::minta_tesztek::picasapy_meres_minta_ir(&db3, &fotok)?;
        for nev in ["a.jpg", "b.jpg", "c.mp4"] {
            fs::write(fotok.join(nev), nev).map_err(|hiba| hiba.to_string())?;
        }
        // az a.jpg kulcsszava már az ini-ben áll: az a mező kihagyott (#1206)
        fs::write(fotok.join(".picasa.ini"), "[a.jpg]\nkeywords=marvan\n")
            .map_err(|hiba| hiba.to_string())?;
        let index = mappa.0.join("index.db");
        let futtat = |kepek: &std::cell::RefCell<Vec<usize>>| {
            picasa_adatimport_futtatasa(
                &Muvelet::KeziAdatAtvetel(picasa2.to_string_lossy().into_owned()),
                &[],
                &index,
                &|reszlet| {
                    if let AdatImportReszlet::Kepek { kepek: szam, .. } = reszlet {
                        kepek.borrow_mut().push(szam);
                    }
                },
            )
        };
        let kepek = std::cell::RefCell::new(Vec::new());
        let eredmeny =
            futtat(&kepek)?.ok_or_else(|| "az átvétel nem adott eredményt".to_string())?;
        assert_eq!(eredmeny.kulcsszo, 0, "{eredmeny:?}");
        assert_eq!(eredmeny.hely, 1, "{eredmeny:?}");
        assert_eq!(eredmeny.arc, 1, "{eredmeny:?}");
        assert_eq!(eredmeny.kihagyott, 1, "{eredmeny:?}");
        // több írt mező is egy kép, a kihagyott mező nem növeli a számot (#1206)
        assert_eq!(*kepek.borrow(), [1]);
        let ini = fs::read_to_string(fotok.join(".picasa.ini")).map_err(|h| h.to_string())?;
        assert!(ini.contains("keywords=marvan"), "{ini}");
        assert!(ini.contains("geotag="), "{ini}");
        // második futás: minden adat már bent van, a képszám nulla (#1206)
        let eredmeny =
            futtat(&kepek)?.ok_or_else(|| "a második futás nem adott eredményt".to_string())?;
        assert_eq!(
            eredmeny.kulcsszo + eredmeny.hely + eredmeny.arc,
            0,
            "{eredmeny:?}"
        );
        assert_eq!(*kepek.borrow(), [1, 0]);
        // az ini-ben már minden megvan, de az indexbe új adat kerül: az a.jpg névtelen arca és a
        // c.mp4 dátuma is egy-egy kép
        super::super::minta_tesztek::nevtelen_arc_oszlop_ir(&db3)?;
        // valódi JPEG: az arc helyéhez az index a kép méretét kéri
        image::RgbImage::new(40, 30)
            .save(fotok.join("a.jpg"))
            .map_err(|hiba| hiba.to_string())?;
        pr_index::Index::megnyit(&index)
            .and_then(|mut index| index.frissit(&pr_scan::fa_beolvas(&fotok)))
            .map_err(|hiba| hiba.to_string())?;
        futtat(&kepek)?.ok_or_else(|| "a harmadik futás nem adott eredményt".to_string())?;
        assert_eq!(*kepek.borrow(), [1, 0, 2]);
        // változatlan adatnál a névtelen arc újraírása nem új adat
        futtat(&kepek)?.ok_or_else(|| "a negyedik futás nem adott eredményt".to_string())?;
        assert_eq!(*kepek.borrow(), [1, 0, 2, 0]);
        Ok(())
    }

    /// A figyelt lista kimaradt sorainak száma is átmegy az ablak felé (#1206).
    /// Az ismétlődő értelmezhető sor egynek számít, nem kimaradtnak (#1206).
    #[test]
    fn a_figyelt_lista_kimaradt_sorai_szamolva_1206() -> Result<(), String> {
        let mappa = teszt_mappa("kimaradt-sorok")?;
        let lista = Some(b"Z:\\fotok\r\nZ:\\fotok\r\nD:\\Masik\r\n".as_slice());
        let allapot = picasa_figyelt_mappai(&[szerkezet(&mappa, lista)?]);
        match &allapot {
            FigyeltLista::Utak(utak, kimaradt) => {
                #[cfg(not(windows))]
                assert_eq!((utak.len(), *kimaradt), (1, 1));
                #[cfg(windows)]
                assert_eq!((utak.len(), *kimaradt), (2, 0));
            }
            mas => return Err(format!("nem Utak: {mas:?}")),
        }
        Ok(())
    }

    /// A nem található képmappa száma a képszámmal együtt megy ki (#1206), és egy későbbi
    /// adatbázis hibája sem nyeli el a már átvett képek számát.
    #[test]
    fn a_hianyzo_kezmappa_es_a_kesobbi_hiba_kepszama_1206() -> Result<(), String> {
        let mappa = teszt_mappa("hianyzo-kezmappa")?;
        let db3 = szerkezet(&mappa, None)?;
        let picasa2 = db3
            .parent()
            .ok_or_else(|| "a db3 mappának nincs szülője".to_string())?
            .to_path_buf();
        let fotok = mappa.0.join("fotok");
        fs::create_dir_all(&fotok).map_err(|hiba| hiba.to_string())?;
        super::super::minta_tesztek::picasapy_meres_minta_ir(&db3, &fotok)?;
        for nev in ["a.jpg", "b.jpg", "c.mp4"] {
            fs::write(fotok.join(nev), nev).map_err(|hiba| hiba.to_string())?;
        }
        fs::write(fotok.join(".picasa.ini"), "[a.jpg]\nkeywords=marvan\n")
            .map_err(|hiba| hiba.to_string())?;
        let jelzesek = std::cell::RefCell::new(Vec::new());
        let gyujt = |reszlet| {
            if let AdatImportReszlet::Kepek {
                kepek,
                hianyzo_mappak,
            } = reszlet
            {
                jelzesek.borrow_mut().push((kepek, hianyzo_mappak));
            }
        };
        // a képmappa eltűnt: az átvétel lefut, de a hiányzó mappa kimondva
        let eltunt = mappa.0.join("eltunt");
        fs::rename(&fotok, &eltunt).map_err(|hiba| hiba.to_string())?;
        picasa_adatimport_futtatasa(
            &Muvelet::KeziAdatAtvetel(picasa2.to_string_lossy().into_owned()),
            &[],
            &mappa.0.join("index.db"),
            &gyujt,
        )?
        .ok_or_else(|| "az átvétel nem adott eredményt".to_string())?;
        assert_eq!(*jelzesek.borrow(), [(0, 1)]);
        // a mappa visszakerül, egy második, hibás adatbázis követi a jó adatbázist
        fs::rename(&eltunt, &fotok).map_err(|hiba| hiba.to_string())?;
        let rossz = mappa.0.join("rossz").join("Picasa2");
        fs::create_dir_all(&rossz).map_err(|hiba| hiba.to_string())?;
        let telepites = |ut: &Path| PicasaTelepites {
            cimke: "próba".to_string(),
            picasa2_mappa: Some(ut.to_string_lossy().into_owned()),
            picasa2_albums_mappa: None,
            watched_folders_fajl: None,
        };
        let eredmeny = picasa_adatimport_futtatasa(
            &Muvelet::AutomatikusAdatAtvetel,
            &[telepites(&picasa2), telepites(&rossz)],
            &mappa.0.join("index.db"),
            &gyujt,
        );
        assert!(eredmeny.is_err(), "{eredmeny:?}");
        // a jó adatbázisból egy kép adata átkerült, és ez a hiba mellett is kimondva
        assert_eq!(*jelzesek.borrow(), [(0, 1), (1, 0)]);
        Ok(())
    }
}
