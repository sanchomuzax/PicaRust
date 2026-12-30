//! A Picasa-párbeszéd háttérszálai: felderítés, tallózás, mentés és adatimport.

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
    AdatImportFuttato, AdatImportReszlet, FelderitesiAdat, MappaValaszto, TallozasiCel, Uzenet,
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
    let mappak: Vec<PathBuf> = mappak.iter().map(|mappa| db3_mappa(mappa)).collect();
    let figyelt_mappak = picasa_figyelt_mappai(&mappak);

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
    let mut rekordok = Vec::new();
    for mappa in mappak {
        let (mappa_rekordok, beolvasas) = pr_index::pmp_importer::beolvas_db3(&mappa, &remapper)
            .map_err(|hiba| hiba.to_string())?;
        wordhash_kihagyott_naplo(beolvasas.wordhash_kihagyott, crate::naplo);
        if let Some(figyelmeztetes) = super::kiegeszites::nevjegyzek_egyesites(&mappa, index_fajl) {
            atad(AdatImportReszlet::Figyelmeztetes(figyelmeztetes));
        }
        let jelent =
            pr_index::pmp_atvetel::ini_atvetel(&mappa_rekordok).map_err(|hiba| hiba.to_string())?;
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
    pr_index::pmp_arc_atvetel::nevtelen_arcok_atvetele(&rekordok, index_fajl)
        .map_err(|hiba| hiba.to_string())?;
    let video = pr_index::pmp_atvetel::videodatumok_atvetele(&rekordok, index_fajl);
    osszead_szamlalot(&mut eredmeny.videodatum, video.videodatum)?;
    osszead_szamlalot(&mut eredmeny.videodatum_hiba, video.videodatum_hiba)?;
    // csak ép adatbázis után: a hibás átvétel semmit nem módosít (#1206)
    atad(AdatImportReszlet::FigyeltMappak(figyelt_mappak));
    Ok(Some(eredmeny))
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

/// Az átvett adatbázisok melletti `Picasa2Albums` figyelt mappái. Olvashatatlan listánál a hiba
/// a naplóba kerül, az adatátvétel folytatódik.
fn picasa_figyelt_mappai(db3_mappak: &[PathBuf]) -> Vec<String> {
    let kornyezet = KeresesiKornyezet {
        kezi_jeloltek: db3_mappak
            .iter()
            .filter_map(|db3| google_mappa(db3))
            .map(|ut| ut.to_string_lossy().into_owned())
            .collect(),
        ..KeresesiKornyezet::default()
    };
    let telepitesek = crate::picasa_atvetel::felderit_telepiteseket(&Fajlrendszer, &kornyezet);
    crate::picasa_atvetel::watched_folders_javaslatok(
        &Fajlrendszer,
        &telepitesek,
        UtvonalLekepzes::Alapertelmezett,
    )
    .unwrap_or_else(|hiba| {
        naplo(&format!("a Picasa figyelt mappái nem olvashatók: {hiba}"));
        Vec::new()
    })
    .into_iter()
    .map(|mappa| mappa.utvonal)
    .collect()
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
