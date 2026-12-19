//! A Nézet menü bélyegfelirat-választásának felületi próbái.

use super::racs_tesztek::Proba;
use super::*;
use crate::munkasok::AllapotAdatok;
use crate::ures_allapot::tesztek::probaablak;
use crate::MenuAllapot;
use pr_index::AllapotAdat;
use slint::{ComponentHandle, Model};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

include!("../tests/data/racs_keptar_mintak.rs");
include!("../tests/data/racs_belyegfelirat_picasapy.rs");

static KOVETKEZO_MERES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

struct MeresiMappa(PathBuf);

impl MeresiMappa {
    fn uj() -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?;
        let sorszam = KOVETKEZO_MERES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let ut = gyoker.join(".tmp").join(format!(
            "pr-app-racs-felirat-{}-{sorszam}",
            std::process::id()
        ));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for MeresiMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn hex_bajtok(hex: &str) -> Result<Vec<u8>, String> {
    if !hex.len().is_multiple_of(2) {
        return Err("a hex adat hossza legyen paros".to_string());
    }
    hex.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|par| {
            let par = std::str::from_utf8(par).map_err(|hiba| hiba.to_string())?;
            u8::from_str_radix(par, 16).map_err(|hiba| hiba.to_string())
        })
        .collect()
}

#[test]
fn a_nezet_menu_belyegfelirataval_atszabja_a_racscellat() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.menupont_kattintas("menuView", "menuViewThumbCaptionFilename")?;
    assert_eq!(
        proba.app.global::<MenuAllapot>().get_nyitott(),
        -1,
        "a feliratmód menüpont nem választódott ki"
    );
    assert_eq!(
        proba.app.get_belyegfelirat_mod().as_str(),
        "filename",
        "a menükattintás nem váltotta át a feliratmódot"
    );

    let cella = proba
        .kezelo
        .modell
        .row_data(1)
        .and_then(|sor| sor.cellak.row_data(0))
        .ok_or("az első kép rácscellája hiányzik")?;
    assert_eq!(cella.felirat.as_str(), "0.jpg");
    assert_eq!(cella.felirat_sav, 16);
    assert_eq!(proba.app.get_racs_sor_magassag(), 178.0);
    Ok(())
}

#[test]
fn a_latin1_meresi_sor_a_cp1250_tol_eltero_ekezetet_tartalmazza() -> Result<(), String> {
    let (_, felirat, _, _) = RACS_PICASAPY_FELIRATOK
        .iter()
        .find(|(nev, _, _, _)| *nev == "ini_latin1.jpg")
        .ok_or("a PicasaPy Latin-1 mérési sora hiányzik")?;
    assert_eq!(*felirat, "Tópart, ñar");
    assert_ne!(*felirat, "Tópart, ńar");
    Ok(())
}

#[test]
fn a_picasapy_iptc_utf8_mintaban_egyetlen_karakterkeszlet_jelolo_van() -> Result<(), String> {
    let bajtok = hex_bajtok(RACS_PICASAPY_IPTC_UTF8_MINTA_HEXA)?;
    let jelolo = b"\x1c\x01\x5a\x00\x03\x1b%G";
    let db = bajtok
        .windows(jelolo.len())
        .filter(|ablak| *ablak == jelolo)
        .count();
    assert_eq!(
        db, 1,
        "a PicasaPy-val mért UTF-8 fájl jelölője nem ismétlődhet"
    );
    Ok(())
}

#[test]
fn a_hatterszal_indexadatai_mindharom_feliratmodban_megjelennek() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let mut adatok = AllapotAdatok::new();
    adatok.insert(
        OsString::from("album/0.jpg"),
        AllapotAdat {
            meret: 1,
            felveteli_ido: None,
            fajl_ido: None,
            fajl_ido_pozitiv: false,
            szelesseg: Some(40),
            magassag: Some(30),
            felirat: Some("Tópart".to_owned()),
            cimkek: vec![
                "család".to_owned(),
                "nyaralás".to_owned(),
                "2026".to_owned(),
            ],
            tajolas: 6,
            kulcsszavak: Some("család,nyaralás,2026".to_owned()),
        },
    );
    proba
        .kezelo
        .eredmeny_ki
        .send(Eredmeny::AllapotAdatok {
            adatok: Some(adatok),
            kerelmek: 0,
        })
        .map_err(|hiba| hiba.to_string())?;
    proba.kezelo.utem(&proba.app);

    for (mod_ertek, vart) in [
        ("caption", "Tópart"),
        ("tags", "család,nyaralás,2026"),
        ("resolution", "30x40"),
    ] {
        assert!(proba
            .kezelo
            .allapot
            .borrow_mut()
            .felirat_mod_beallit(mod_ertek));
        let cella = proba
            .kezelo
            .modell
            .row_data(1)
            .and_then(|sor| sor.cellak.row_data(0))
            .ok_or("az első kép rácscellája hiányzik")?;
        assert_eq!(cella.felirat.as_str(), vart, "mód: {mod_ertek}");
    }
    Ok(())
}

#[test]
fn a_picasapy_meresebol_minden_mintakep_harom_felirata_megjelenik() -> Result<(), String> {
    assert_eq!(
        RACS_PICASAPY_FELIRATOK.len(),
        RACS_MINTA_KEPEK.len() + 3,
        "a hét képrácsminta mellett a három ékezetes adatforrás-mérésnek is szerepelnie kell"
    );
    for nev in ["iptc_utf8.jpg", "ini_cp1250.jpg", "ini_latin1.jpg"] {
        assert!(
            RACS_PICASAPY_FELIRATOK
                .iter()
                .any(|(mert_nev, _, _, _)| *mert_nev == nev),
            "hiányzó, futtatott PicasaPy-mérési sor: {nev}"
        );
    }

    let meres = MeresiMappa::uj()?;
    let keptar = meres.0.join("keptar");
    for minta in RACS_MINTA_KEPEK {
        let ut = keptar.join(minta.ut);
        if let Some(szulo) = ut.parent() {
            std::fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::write(&ut, hex_bajtok(minta.hexa)?).map_err(|hiba| hiba.to_string())?;
        std::fs::File::options()
            .write(true)
            .open(&ut)
            .and_then(|fajl| {
                fajl.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(minta.mtime))
            })
            .map_err(|hiba| hiba.to_string())?;
    }

    let iptc = hex_bajtok(RACS_PICASAPY_IPTC_UTF8_MINTA_HEXA)?;
    std::fs::write(keptar.join("iptc_utf8.jpg"), iptc).map_err(|hiba| hiba.to_string())?;
    let kep = hex_bajtok(RACS_MINTA_KEPEK[0].hexa)?;
    let kep = jpeg_iptc_nelkul(kep)?;
    for nev in ["ini_cp1250.jpg", "ini_latin1.jpg"] {
        std::fs::write(keptar.join(nev), &kep).map_err(|hiba| hiba.to_string())?;
    }
    std::fs::write(
        keptar.join(".picasa.ini"),
        b"[ini_cp1250.jpg]\ncaption=T\xf3part, \xf5sz\n[ini_latin1.jpg]\ncaption=T\xf3part, \xf1ar\n",
    )
    .map_err(|hiba| hiba.to_string())?;

    let mappak = pr_scan::fa_beolvas(&keptar);
    let mut index =
        pr_index::Index::megnyit(&meres.0.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index.frissit(&mappak).map_err(|hiba| hiba.to_string())?;
    let adatok: AllapotAdatok = index
        .allapot_adatok()
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .map(|(ut, adat)| (ut.into_os_string(), adat))
        .collect();

    let mut proba = Proba::uj(680)?;
    for mappa in mappak {
        let teljes_db = mappa.fotok.len();
        proba.kezelo.allapot.borrow_mut().hozzaad(mappa, teljes_db);
    }
    proba
        .kezelo
        .eredmeny_ki
        .send(Eredmeny::AllapotAdatok {
            adatok: Some(adatok),
            kerelmek: 0,
        })
        .map_err(|hiba| hiba.to_string())?;
    proba.kezelo.utem(&proba.app);

    let vartak: std::collections::HashMap<_, _> = RACS_PICASAPY_FELIRATOK
        .iter()
        .map(|(nev, felirat, cimkek, felbontas)| (*nev, (*felirat, *cimkek, *felbontas)))
        .collect();
    for mod_ertek in ["caption", "tags", "resolution"] {
        assert!(proba
            .kezelo
            .allapot
            .borrow_mut()
            .felirat_mod_beallit(mod_ertek));
        let mut latott = std::collections::HashSet::new();
        for sor_index in 0..proba.kezelo.modell.row_count() {
            let Some(sor) = proba.kezelo.modell.row_data(sor_index) else {
                continue;
            };
            for cella_index in 0..sor.cellak.row_count() {
                let Some(cella) = sor.cellak.row_data(cella_index) else {
                    continue;
                };
                let nev = proba
                    .kezelo
                    .allapot
                    .borrow()
                    .fotok
                    .get(usize::try_from(cella.id).map_err(|hiba| hiba.to_string())?)
                    .and_then(|foto| foto.ut.file_name())
                    .map(|nev| nev.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let Some((felirat, cimkek, felbontas)) = vartak.get(nev.as_str()) else {
                    continue;
                };
                let vart = match mod_ertek {
                    "caption" => *felirat,
                    "tags" => *cimkek,
                    "resolution" => *felbontas,
                    _ => unreachable!(),
                };
                assert_eq!(cella.felirat.as_str(), vart, "{nev}, mód: {mod_ertek}");
                latott.insert(nev);
            }
        }
        assert_eq!(
            latott.len(),
            vartak.len(),
            "hiányos cellák, mód: {mod_ertek}"
        );
    }
    Ok(())
}

fn jpeg_iptc_nelkul(bajtok: Vec<u8>) -> Result<Vec<u8>, String> {
    let mut eredmeny = bajtok.get(..2).ok_or("rövid JPEG-minta")?.to_vec();
    let mut hely = 2;
    while hely < bajtok.len() {
        let kezdet = hely;
        if bajtok.get(hely) != Some(&0xff) {
            return Err("hibás JPEG-jelölő a mérési mintában".to_owned());
        }
        while bajtok.get(hely) == Some(&0xff) {
            hely += 1;
        }
        let jelolo = *bajtok.get(hely).ok_or("csonka JPEG-jelölő")?;
        hely += 1;
        if jelolo == 0xda {
            eredmeny.extend_from_slice(&bajtok[kezdet..]);
            break;
        }
        if (0xd0..=0xd9).contains(&jelolo) || jelolo == 0x01 {
            eredmeny.extend_from_slice(&bajtok[kezdet..hely]);
            continue;
        }
        let hossz = usize::from(u16::from_be_bytes(
            bajtok
                .get(hely..hely + 2)
                .ok_or("csonka JPEG-szegmenshossz")?
                .try_into()
                .map_err(|hiba: std::array::TryFromSliceError| hiba.to_string())?,
        ));
        let veg = hely
            .checked_add(hossz)
            .filter(|&veg| veg <= bajtok.len())
            .ok_or("csonka JPEG-szegmens")?;
        let photoshop = jelolo == 0xed
            && bajtok
                .get(hely + 2..veg)
                .is_some_and(|adat| adat.starts_with(b"Photoshop 3.0\0"));
        if !photoshop {
            eredmeny.extend_from_slice(&bajtok[kezdet..veg]);
        }
        hely = veg;
    }
    Ok(eredmeny)
}

#[test]
fn bekotott_belyegfelirat_savja_nem_log_a_kovetkezo_sorba() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    assert!(proba
        .kezelo
        .allapot
        .borrow_mut()
        .felirat_mod_beallit("filename"));
    for magassag in [675, 680, 685] {
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        proba.kezelo.atmeretezes(&proba.app);

        let sor_magassag = proba.app.get_racs_sor_magassag();
        assert_eq!(sor_magassag, 178.0);
        let Some(cella) = proba
            .kezelo
            .modell
            .row_data(1)
            .and_then(|sor| sor.cellak.row_data(0))
        else {
            return Err("a bélyegfeliratos cellának léteznie kell".to_string());
        };
        let felirat_alja = 9.0 + proba.app.get_cella_meret() + cella.felirat_sav as f32;
        assert_eq!(cella.felirat.as_str(), "0.jpg");
        assert_eq!(cella.felirat_sav, 16);
        assert!(felirat_alja <= sor_magassag);
    }
    Ok(())
}

#[test]
fn a_valodi_menu_kattintasa_a_kivalasztott_pontot_pipalja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.menupont_kattintas("menuView", "menuViewThumbCaptionTags")?;

    proba.app.global::<MenuAllapot>().invoke_nyisd(2);
    let panelek = proba.app.global::<MenuAllapot>().get_panelek();
    let talalt = panelek
        .iter()
        .flat_map(|panel| panel.tetelek.iter().collect::<Vec<_>>())
        .find(|tetel| tetel.azonosito == "menuViewThumbCaptionTags")
        .ok_or("nem található a címkék menüpont")?;
    assert!(
        talalt.pipalt,
        "a kattintott címkék menüpont nem kapott pipát"
    );
    assert_eq!(proba.app.get_belyegfelirat_mod().as_str(), "tags");
    Ok(())
}

#[test]
fn a_nezet_menu_belyegfeliratot_tarol_es_indulaskor_visszatolt() -> Result<(), String> {
    let gyorstar = super::mappalista_felulet_tesztek::TesztGyorstar::uj("felirat_menu")?;
    {
        let iro = crate::beallitas_tar::BeallitasIro::indit(gyorstar.0.clone());
        let mut proba = Proba::uj_beallitassal(680, Some(iro))?;
        proba.menupont_kattintas("menuView", "menuViewThumbCaptionTags")?;
        let iro = proba
            .kezelo
            .oldalsav_kezelo
            .borrow()
            .iro
            .clone()
            .ok_or("hiányzik a feliratmód beállításírója")?;
        iro.kivar();
        assert_eq!(
            crate::beallitas_tar::beolvas(&gyorstar.0)
                .felirat_mod
                .as_deref(),
            Some("tags")
        );
    }

    let gyorstar_ut = gyorstar.0.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let (_ablak, app) = probaablak()?;
        let _kezelo = Kezelo::teszt_uj(
            &app,
            PathBuf::from("album"),
            gyorstar_ut,
            RendszerMappak::default(),
            Vec::new(),
        );
        assert_eq!(app.get_belyegfelirat_mod().as_str(), "tags");
        assert_eq!(app.get_racs_sor_magassag(), 178.0);
        Ok(())
    })
    .join()
    .map_err(|_| "az újraindítási próbaszál pánikolt".to_owned())??;
    Ok(())
}

#[test]
fn indexadatok_erkezesekor_a_gorgetes_es_a_kijeloles_megmarad_ujraepites_nelkul(
) -> Result<(), String> {
    let mut proba = Proba::hosszu_mappa()?;
    proba.menupont_kattintas("menuView", "menuViewThumbCaptionCaption")?;
    proba.kep_kattintas(30, &[])?;
    let gorgetes_elotte = proba.app.get_gorgetes();
    assert!(
        gorgetes_elotte < 0.0,
        "a 30. kép kattintása után a rács legyen legörgetve: {gorgetes_elotte}"
    );
    assert_eq!(proba.kijelolt(), vec![30]);

    let mut adatok = AllapotAdatok::new();
    adatok.insert(
        OsString::from("album/30.jpg"),
        AllapotAdat {
            meret: 1,
            felveteli_ido: None,
            fajl_ido: None,
            fajl_ido_pozitiv: false,
            szelesseg: Some(40),
            magassag: Some(30),
            felirat: Some("Kék tó".to_owned()),
            cimkek: Vec::new(),
            tajolas: 1,
            kulcsszavak: None,
        },
    );
    adatok.insert(
        OsString::from("album/0.jpg"),
        AllapotAdat {
            meret: 1,
            felveteli_ido: None,
            fajl_ido: None,
            fajl_ido_pozitiv: false,
            szelesseg: None,
            magassag: None,
            felirat: None,
            cimkek: Vec::new(),
            tajolas: 1,
            kulcsszavak: None,
        },
    );

    proba.kezelo.modell.teszt_jelzesek_torol();
    proba
        .kezelo
        .eredmeny_ki
        .send(Eredmeny::AllapotAdatok {
            adatok: Some(adatok),
            kerelmek: 0,
        })
        .map_err(|hiba| hiba.to_string())?;
    proba.kezelo.utem(&proba.app);

    let (ujraepitesek, valtozott_sorok) = proba.kezelo.modell.teszt_jelzesek();
    assert_eq!(
        ujraepitesek, 0,
        "az indexadatok érkezése nem építheti újra a rácsot"
    );
    // A 30. kép a 8. sorban van (1 fejléc + 30/4 = 7. képsor = 8. sor); a 0. kép felirata üres maradt.
    assert_eq!(valtozott_sorok, vec![8]);
    assert_eq!(proba.app.get_gorgetes(), gorgetes_elotte);
    assert_eq!(proba.kijelolt(), vec![30]);

    let cella = proba
        .kezelo
        .modell
        .row_data(8)
        .and_then(|sor| sor.cellak.row_data(30 % 4))
        .ok_or("a 30. kép cellája hiányzik")?;
    assert_eq!(cella.felirat.as_str(), "Kék tó");
    Ok(())
}

#[test]
fn indexadatok_erkezesekor_cimkek_es_felbontas_modban_frissulnek_es_megtartjak_allapotot(
) -> Result<(), String> {
    let mut proba = Proba::hosszu_mappa()?;
    proba.menupont_kattintas("menuView", "menuViewThumbCaptionTags")?;
    proba.kep_kattintas(30, &[])?;
    for (mod_ertek, vart) in [("tags", "család,nyaralás"), ("resolution", "30x40")] {
        if mod_ertek != "tags" {
            assert!(proba
                .kezelo
                .allapot
                .borrow_mut()
                .felirat_mod_beallit(mod_ertek));
        }
        let gorgetes_elotte = proba.app.get_gorgetes();
        assert!(
            gorgetes_elotte < 0.0,
            "{mod_ertek}: a rács nincs legörgetve"
        );
        assert_eq!(proba.kijelolt(), vec![30], "{mod_ertek}");

        let mut adatok = AllapotAdatok::new();
        let adat = if mod_ertek == "tags" {
            AllapotAdat {
                cimkek: vec!["család".to_owned(), "nyaralás".to_owned()],
                ..AllapotAdat::default()
            }
        } else {
            AllapotAdat {
                szelesseg: Some(40),
                magassag: Some(30),
                tajolas: 6,
                ..AllapotAdat::default()
            }
        };
        adatok.insert(OsString::from("album/30.jpg"), adat);
        adatok.insert(OsString::from("album/0.jpg"), AllapotAdat::default());

        proba.kezelo.modell.teszt_jelzesek_torol();
        proba
            .kezelo
            .eredmeny_ki
            .send(Eredmeny::AllapotAdatok {
                adatok: Some(adatok),
                kerelmek: 0,
            })
            .map_err(|hiba| hiba.to_string())?;
        proba.kezelo.utem(&proba.app);

        let (ujraepitesek, valtozott_sorok) = proba.kezelo.modell.teszt_jelzesek();
        assert_eq!(ujraepitesek, 0, "{mod_ertek}: a rács nem épülhet újra");
        assert_eq!(valtozott_sorok, vec![8], "{mod_ertek}: érintett képsor");
        assert_eq!(proba.app.get_gorgetes(), gorgetes_elotte, "{mod_ertek}");
        assert_eq!(proba.kijelolt(), vec![30], "{mod_ertek}");

        let cella = proba
            .kezelo
            .modell
            .row_data(8)
            .and_then(|sor| sor.cellak.row_data(30 % 4))
            .ok_or_else(|| format!("{mod_ertek}: a 30. kép rácscellája hiányzik"))?;
        assert_eq!(cella.felirat.as_str(), vart, "{mod_ertek}");
        let valtozatlan = proba
            .kezelo
            .modell
            .row_data(1)
            .and_then(|sor| sor.cellak.row_data(0))
            .ok_or_else(|| format!("{mod_ertek}: a 0. kép rácscellája hiányzik"))?;
        assert!(valtozatlan.felirat.is_empty(), "{mod_ertek}: 0. kép");
    }
    Ok(())
}

/// Az albumlista minden háttérfrissítésnél megérkezik, egy leírás mentése után is. Ha a rács sorai
/// ilyenkor újraépülnek, a gépelés alatt álló leírásmező elveszti a fókuszt (#461).
#[test]
fn az_albumadat_csak_valtozott_rejtett_kepeknel_epiti_ujra_a_racsot() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let elso = proba.kezelo.allapot.borrow().fotok[0].ut.clone();
    for (rejtett, ujraepul) in [(false, false), (true, true), (true, false)] {
        let kepek = rejtett.then(|| elso.clone()).into_iter().collect();
        let lista = crate::albumlista::osszeallit(&[], u128::MAX).rejtettekkel(kepek);
        proba.kezelo.modell.teszt_jelzesek_torol();
        proba
            .kezelo
            .egy_eredmeny(&proba.app, Eredmeny::AlbumAdat(lista, None));
        let (ujraepitesek, _) = proba.kezelo.modell.teszt_jelzesek();
        assert_eq!(ujraepitesek > 0, ujraepul, "rejtett kép: {rejtett}");
    }
    Ok(())
}
