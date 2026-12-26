//! A Mappa rendezése pontjai (#935): egyszeri parancs, a teljes mappa az
//! indexből rendeződik, a sorrend az ini `priority=` értékei között marad meg.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::Sender;

use pr_index::kepsorrend::{sort_folder_blocks, szin_adat_hiany, KepSorrendRekord};
use slint::{ComponentHandle, Model};

use super::oldalsav_felulet::OldalsavKezelo;
use super::racs_felulet::FeluletiEsemeny;
use crate::{naplo, AppWindow, HelyiMenuAllapot, HibasavAllapot};

pub fn tetel_modja(azonosito: &str) -> Option<(&'static str, bool)> {
    Some(match azonosito {
        "folderMenuSortByName" => ("name", true),
        "folderMenuSortByDate" => ("date", true),
        "folderMenuSortBySize" => ("size", true),
        "folderMenuSortByColor" => ("color", true),
        "folderMenuSortByPriority" => ("priority", true),
        "folderMenuSortReverse" => ("reverse", true),
        "menuFolderSortByDate" => ("date", false),
        "menuFolderSortByName" => ("name", false),
        "menuFolderSortBySize" => ("size", false),
        "menuFolderSortReverse" => ("reverse", false),
        _ => return None,
    })
}

struct Bekotes {
    ki: Sender<FeluletiEsemeny>,
    gyorstar: PathBuf,
    oldalsav: Option<Rc<RefCell<OldalsavKezelo>>>,
}

thread_local! {
    static BEKOTES: RefCell<Option<Bekotes>> = const { RefCell::new(None) };
}

pub fn bekot(
    ki: Sender<FeluletiEsemeny>,
    gyorstar: PathBuf,
    oldalsav: Option<Rc<RefCell<OldalsavKezelo>>>,
) {
    BEKOTES.with(|b| {
        *b.borrow_mut() = Some(Bekotes {
            ki,
            gyorstar,
            oldalsav,
        })
    });
}

pub fn indit(app: &AppWindow, mod_ertek: &str, helyi: bool) {
    let Some(mappa) = cel_mappa(app, helyi) else {
        return;
    };
    let mod_ertek = mod_ertek.to_owned();
    let gyenge_hiba = app.as_weak();
    BEKOTES.with(|bekotes| {
        let bekotes = bekotes.borrow();
        let Some(bekotes) = &*bekotes else { return };
        let (ki, gyorstar) = (bekotes.ki.clone(), bekotes.gyorstar.clone());
        let inditas = std::thread::Builder::new()
            .name("mappa-rendezes".to_owned())
            .spawn(move || {
                // az index és a sorrend a közös sor zárja alatt készül (#935)
                let eredmeny = {
                    let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
                    let _sor = crate::index_sor::sorra_var(&index_ut);
                    index_sorok(&gyorstar, &mappa)
                        .and_then(|sorok| rendezes_es_iras(&mappa, &mod_ertek, &sorok))
                };
                match eredmeny {
                    Ok(true) => {
                        let olvasott = pr_scan::mappa_beolvas(&mappa);
                        let _ = ki.send(FeluletiEsemeny::MappaRendezesKesz(olvasott));
                    }
                    Ok(false) => {}
                    Err(hiba) => {
                        let uzenet = hiba_uzenet(&mappa, &hiba);
                        naplo(&uzenet);
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(app) = gyenge_hiba.upgrade() {
                                app.global::<HibasavAllapot>().set_szoveg(uzenet.into());
                            }
                        });
                    }
                }
            });
        if let Err(hiba) = inditas {
            naplo(&format!("a mappa rendezése nem indult el: {hiba}"));
        }
    });
}

/// A rendezés kész (#935): albumban csak a félretett képtár frissül, egyébként
/// a rendes változási út fut minden követő felülettel.
pub fn rendezes_kesz(
    kezelo: &mut super::Kezelo,
    app: &AppWindow,
    olvasott: crate::munkasok::Mappa,
) {
    let album_nezet = kezelo
        .oldalsav_kezelo
        .borrow()
        .albumok
        .felretett()
        .is_some();
    if album_nezet {
        let mut oldalsav = kezelo.oldalsav_kezelo.borrow_mut();
        if let Some(felretett) = oldalsav.albumok.felretett() {
            let mut mappak = felretett.mappak_masolata();
            if let Some(cel) = mappak.iter_mut().find(|m| m.ut == olvasott.ut) {
                *cel = olvasott;
                oldalsav.albumok.konyvtar_valtozott(&mappak);
                drop(oldalsav);
                kezelo.kuldd_borito_munkakat();
                kezelo.kereses.borrow_mut().mappak_valtoztak(mappak);
            }
        }
        return;
    }
    let regiek = kezelo.teljes_konyvtar();
    let mut mappak = regiek.clone();
    // a még sorban álló mappák is bekerülnek a cserébe (#935)
    for utemezett in &kezelo.mappa_sor {
        match mappak.last_mut() {
            Some(utolso) if utolso.ut == utemezett.mappa.ut => {
                utolso.fotok.extend_from_slice(&utemezett.mappa.fotok);
            }
            _ => mappak.push(utemezett.mappa.clone()),
        }
    }
    let Some(cel) = mappak.iter_mut().find(|m| m.ut == olvasott.ut) else {
        return;
    };
    *cel = olvasott;
    let szerkeszto_ut = kezelo.szerkeszto.borrow().kep_id().and_then(|id| {
        kezelo
            .allapot
            .borrow()
            .fotok
            .get(id)
            .map(|foto| foto.ut.clone())
    });
    let valtozasok = pr_scan::kulonbseg(&regiek, &mappak);
    // a kijelölést a változási út viszi át; lista nem írja felül a horgonyt
    kezelo.valtozasok_erkeztek(app, valtozasok, mappak);
    kezelo.kijeloles_frissites(app);
    let uj_hely = kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .position(|f| Some(&f.ut) == szerkeszto_ut.as_ref());
    if let Some(uj_id) = uj_hely {
        kezelo
            .szerkeszto
            .borrow_mut()
            .kep_id_frissitese(Some(uj_id));
    }
}

fn cel_mappa(app: &AppWindow, helyi: bool) -> Option<PathBuf> {
    if helyi {
        let ut = app.global::<HelyiMenuAllapot>().get_mappa_ut();
        return (!ut.is_empty()).then(|| PathBuf::from(ut.as_str()));
    }
    let aktiv_sor = usize::try_from(app.get_aktiv_mappa())
        .ok()
        .and_then(|sor| app.get_mappak().row_data(sor))
        .map(|elem| (elem.fajta.to_string(), elem.ut.to_string()));
    let megorzott = BEKOTES.with(|bekotes| {
        let bekotes = bekotes.borrow();
        let oldalsav = bekotes.as_ref().and_then(|b| b.oldalsav.as_ref());
        oldalsav.and_then(|o| o.borrow().modell.aktiv_ut().map(str::to_owned))
    });
    cel_valasztas(aktiv_sor, megorzott.as_deref().unwrap_or_default())
}

/// A főmenü célja: az aktív sor, albumban a megőrzött előző mappa (#935).
fn cel_valasztas(aktiv_sor: Option<(String, String)>, megorzott: &str) -> Option<PathBuf> {
    if let Some((fajta, ut)) = aktiv_sor {
        if fajta == "folder" && !ut.is_empty() {
            return Some(PathBuf::from(ut));
        }
    }
    (!megorzott.is_empty()).then(|| PathBuf::from(megorzott))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexeltAdat {
    pub ut: PathBuf,
    pub felveteli_datum: Option<String>,
    pub befagyasztott_ido_ns: i128,
    pub atlagos_szin: Option<i64>,
    pub meret: u64,
    pub mtime_ns: i128,
}

fn index_sorok(gyorstar: &Path, mappa: &Path) -> Result<Vec<IndexeltAdat>, String> {
    let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
    let index = pr_index::Index::megnyit(&index_ut).map_err(|h| h.to_string())?;
    let sorok = index
        .mappa_rendezesi_index(mappa)
        .map_err(|h| h.to_string())?;
    Ok(sorok
        .into_iter()
        .map(|sor| IndexeltAdat {
            ut: sor.ut,
            felveteli_datum: sor.felveteli_datum,
            befagyasztott_ido_ns: sor.befagyasztott_ido_ns,
            atlagos_szin: sor.atlagos_szin,
            meret: sor.meret,
            mtime_ns: sor.mtime_ns,
        })
        .collect())
}

pub fn hiba_uzenet(mappa: &Path, hiba: &str) -> String {
    format!(
        "A mappa sorrendje nem menthető ({}): {hiba}",
        mappa.display()
    )
}

/// A teljes mappa új sorrendje az ini fájlba; üres mappánál hamis.
pub fn rendezes_es_iras(
    mappa: &Path,
    mod_ertek: &str,
    index_sorok: &[IndexeltAdat],
) -> Result<bool, String> {
    // részben indexelt mappa: minden kép vagy hiba, részleges írás nincs (#935)
    let nev = |ut: &Path| ut.file_name().map(|n| n.to_string_lossy().into_owned());
    let lemezen: BTreeSet<String> = pr_scan::mappa_beolvas(mappa)
        .fotok
        .iter()
        .filter_map(|f| nev(&f.ut))
        .collect();
    let indexben: BTreeSet<String> = index_sorok.iter().filter_map(|sor| nev(&sor.ut)).collect();
    if lemezen != indexben {
        return Err("a mappa képei nincsenek mind az indexben".to_owned());
    }
    if index_sorok.is_empty() {
        return Ok(false);
    }
    let helyek = ini_helyek(mappa);
    let rekordok: Vec<KepSorrendRekord> = index_sorok
        .iter()
        .map(|sor| KepSorrendRekord {
            mappa: mappa.to_string_lossy().into_owned(),
            nev: sor
                .ut
                .file_name()
                .map(|nev| nev.to_string_lossy().into_owned())
                .unwrap_or_default(),
            meret: sor.meret,
            mtime_ns: sor.mtime_ns,
            datum_kulcs: datum_kulcs(sor),
        })
        .collect();
    let mut szinek = BTreeMap::new();
    if mod_ertek == "color" {
        for (sor, rekord) in index_sorok.iter().zip(&rekordok) {
            let Some(atlag) = sor.atlagos_szin else {
                return Err("a szín szerinti rendezéshez hiányzik a színadat".to_owned());
            };
            szinek.insert(
                (
                    rekord.mappa.clone(),
                    rekord.nev.clone(),
                    rekord.mtime_ns,
                    rekord.meret,
                ),
                szinezet(atlag),
            );
        }
        if szin_adat_hiany(&rekordok, &szinek) {
            return Err("a szín szerinti rendezéshez hiányzik a színadat".to_owned());
        }
    }
    let rendezett: Vec<String> = match mod_ertek {
        // a fordított a rácsban látott sorrendet fordítja meg (#935)
        "reverse" => {
            let mut tarolt: Vec<&KepSorrendRekord> = rekordok.iter().collect();
            if helyek.is_empty() {
                // tárolt hely nélkül a casefold névsorrend fordul meg (#935)
                tarolt.sort_by(|bal, jobb| {
                    pr_index::casefold(&bal.nev)
                        .cmp(&pr_index::casefold(&jobb.nev))
                        .then_with(|| bal.nev.cmp(&jobb.nev))
                });
            } else {
                let hely = |rekord: &KepSorrendRekord| {
                    helyek
                        .get(&(rekord.mappa.clone(), rekord.nev.clone()))
                        .copied()
                };
                tarolt.sort_by(|bal, jobb| {
                    let (bal_hely, jobb_hely) = (hely(bal), hely(jobb));
                    bal_hely
                        .is_none()
                        .cmp(&jobb_hely.is_none())
                        .then_with(|| bal_hely.unwrap_or(0.0).total_cmp(&jobb_hely.unwrap_or(0.0)))
                        .then_with(|| {
                            pr_index::casefold(&bal.nev).cmp(&pr_index::casefold(&jobb.nev))
                        })
                        .then_with(|| bal.nev.cmp(&jobb.nev))
                });
            }
            tarolt
                .iter()
                .rev()
                .map(|rekord| rekord.nev.clone())
                .collect()
        }
        _ => sort_folder_blocks(&rekordok, Some(mod_ertek), false, &szinek, &helyek)
            .iter()
            .map(|rekord| rekord.nev.clone())
            .collect(),
    };
    let ini = mappa.join(".picasa.ini");
    pr_ini::iras::dokumentum_frissit(&ini, false, |dokumentum| {
        let mut dokumentum = dokumentum.clone();
        for (hely, nev) in rendezett.iter().enumerate() {
            dokumentum = dokumentum.ertek_beallitva(nev, "priority", &format!("{}.0", hely + 1))?;
        }
        Ok(dokumentum)
    })
    .map_err(|h| h.to_string())?;
    Ok(true)
}

fn ini_helyek(mappa: &Path) -> BTreeMap<(String, String), f64> {
    let ini = mappa.join(".picasa.ini");
    let Ok(dokumentum) = pr_ini::iras::betolt_vagy_ures(&ini) else {
        return BTreeMap::new();
    };
    let mappa_szoveg = mappa.to_string_lossy().into_owned();
    dokumentum
        .sections()
        .filter_map(|szakasz| {
            let ertek = szakasz.get("priority")?.parse::<f64>().ok()?;
            Some(((mappa_szoveg.clone(), szakasz.name().to_owned()), ertek))
        })
        .collect()
}

/// A PicasaPy dátumkulcsa: EXIF dátum, híján a befagyasztott fájlidő helyi
/// időben, mikro másodpercre kerekítve. Romlott időnél a lista vége a helye.
fn datum_kulcs(sor: &IndexeltAdat) -> String {
    if let Some(datum) = &sor.felveteli_datum {
        return datum.clone();
    }
    let masodperc = sor.befagyasztott_ido_ns as f64 / 1_000_000_000.0;
    if !masodperc.is_finite() || masodperc.abs() > 253_402_300_799.0 {
        return "~".to_owned();
    }
    let mut egesz = masodperc.floor();
    let mut mikro = ((masodperc - egesz) * 1_000_000.0).round_ties_even() as i64;
    if mikro >= 1_000_000 {
        egesz += 1.0;
        mikro -= 1_000_000;
    }
    let Ok(mp) = i64::try_from(egesz as i128) else {
        return "~".to_owned();
    };
    let helyi_mp = mp + crate::exportalas::metaadat::helyi_eltolas(mp);
    let Some(alap) = crate::oldalsav::iso_datum_ns(i128::from(helyi_mp) * 1_000_000_000) else {
        return "~".to_owned();
    };
    if mikro == 0 {
        alap
    } else {
        format!("{alap}.{mikro:06}")
    }
}

/// Az indexelt átlagos szín folytonos színe a PicasaPy mért képletével.
fn szinezet(atlagos_szin: i64) -> Option<u8> {
    let (piros, zold, kek) = (
        ((atlagos_szin >> 16) & 0xff) as i32,
        ((atlagos_szin >> 8) & 0xff) as i32,
        (atlagos_szin & 0xff) as i32,
    );
    let maximum = piros.max(zold).max(kek);
    if maximum == 0 {
        return None;
    }
    let delta = maximum - piros.min(zold).min(kek);
    if delta * 255 / maximum <= 50 {
        return None;
    }
    let kor = if piros == maximum {
        (zold - kek) * 255 / delta
    } else if zold == maximum {
        (kek - piros) * 255 / delta + 510
    } else {
        (piros - zold) * 255 / delta + 1020
    };
    let kor = if kor < 0 { kor + 1530 } else { kor };
    u8::try_from(kor / 6).ok()
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn ideiglenes_mappa(nev: &str) -> Result<PathBuf, String> {
        let mappa = std::env::temp_dir().join(format!("picarust-935-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mappa);
        std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
        Ok(mappa)
    }

    fn sor(mappa: &Path, nev: &str, meret: u64, befagyasztott: i128) -> IndexeltAdat {
        IndexeltAdat {
            ut: mappa.join(nev),
            felveteli_datum: None,
            befagyasztott_ido_ns: befagyasztott,
            atlagos_szin: None,
            meret,
            mtime_ns: befagyasztott,
        }
    }

    fn ini_sorrend(mappa: &Path) -> Vec<String> {
        let mut parok: Vec<(f64, String)> = ini_helyek(mappa)
            .into_iter()
            .map(|((_, nev), hely)| (hely, nev))
            .collect();
        parok.sort_by(|bal, jobb| bal.0.total_cmp(&jobb.0));
        parok.into_iter().map(|(_, nev)| nev).collect()
    }

    fn ujraolvasott(mappa: &Path) -> Vec<String> {
        let nev = |f: &pr_scan::Foto| f.ut.file_name().map(|n| n.to_string_lossy().into_owned());
        pr_scan::fa_beolvas(mappa)
            .first()
            .map(|m| m.fotok.iter().filter_map(nev).collect())
            .unwrap_or_default()
    }

    fn e<T>(eredmeny: Result<T, impl std::fmt::Display>) -> Result<T, String> {
        eredmeny.map_err(|h| h.to_string())
    }

    #[test]
    fn a_picasapyval_mert_sorok_minden_modra() -> Result<(), String> {
        let mappa = ideiglenes_mappa("mert")?;
        let mut sorok = vec![
            sor(&mappa, "á2.jpg", 100, 0),
            sor(&mappa, "a10.jpg", 100, 0),
            sor(&mappa, "A2.jpg", 100, 0),
            sor(&mappa, "ő1.jpg", 50, 1_700_000_000_123_456_000),
            sor(&mappa, "b.jpg", 50, 0),
        ];
        for index in [0, 1, 2] {
            sorok[index].felveteli_datum = Some("2024-01-01T10:00:00".to_owned());
        }
        sorok[4].felveteli_datum = Some("2023-01-01T10:00:00".to_owned());
        for nev in ["á2.jpg", "a10.jpg", "A2.jpg", "ő1.jpg", "b.jpg"] {
            std::fs::write(mappa.join(nev), b"x").map_err(|h| h.to_string())?;
        }
        // a várt érték a helyi eltolásból készül, időzónától függetlenül
        let helyi_mp = 1_700_000_000 + crate::exportalas::metaadat::helyi_eltolas(1_700_000_000);
        let vart = crate::oldalsav::iso_datum_ns(i128::from(helyi_mp) * 1_000_000_000)
            .ok_or("nincs dátum")?;
        assert_eq!(datum_kulcs(&sorok[3]), format!("{vart}.123456"));
        let mut kerekitett = sorok[3].clone();
        kerekitett.befagyasztott_ido_ns = 1_700_000_000_123_456_789;
        assert!(datum_kulcs(&kerekitett).ends_with(".123457"));
        kerekitett.befagyasztott_ido_ns = 1_700_000_000_999_999_500;
        let vart = crate::oldalsav::iso_datum_ns(i128::from(helyi_mp + 1) * 1_000_000_000)
            .ok_or("nincs dátum")?;
        assert_eq!(datum_kulcs(&kerekitett), vart);
        // a várt sorok a futtatott PicasaPy kimenetéből valók (#935)
        let vart: [(&str, [&str; 5]); 3] = [
            ("date", ["b.jpg", "ő1.jpg", "a10.jpg", "A2.jpg", "á2.jpg"]),
            ("name", ["á2.jpg", "ő1.jpg", "A2.jpg", "a10.jpg", "b.jpg"]),
            ("size", ["b.jpg", "ő1.jpg", "a10.jpg", "A2.jpg", "á2.jpg"]),
        ];
        for (mod_ertek, sorrend) in vart {
            assert!(rendezes_es_iras(&mappa, mod_ertek, &sorok)?);
            assert_eq!(ini_sorrend(&mappa), sorrend, "{mod_ertek}");
            assert_eq!(ujraolvasott(&mappa), sorrend, "{mod_ertek} újraolvasva");
        }
        let ini = "[á2.jpg]\npriority=2.0\n[a10.jpg]\npriority=1.0\n";
        std::fs::write(mappa.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
        assert!(rendezes_es_iras(&mappa, "priority", &sorok)?);
        assert_eq!(
            ini_sorrend(&mappa).join(","),
            "a10.jpg,á2.jpg,A2.jpg,b.jpg,ő1.jpg"
        );
        assert!(rendezes_es_iras(&mappa, "reverse", &sorok)?);
        assert_eq!(
            ini_sorrend(&mappa).join(","),
            "ő1.jpg,b.jpg,A2.jpg,á2.jpg,a10.jpg"
        );
        assert!(!mappa.join(".picasa.ini.bak").exists(), "maradt .bak fájl");
        let par_mappa = ideiglenes_mappa("par")?;
        for nev in ["a10.jpg", "a2.jpg"] {
            std::fs::write(par_mappa.join(nev), b"x").map_err(|h| h.to_string())?;
        }
        let mut par: Vec<_> = ["a10.jpg", "a2.jpg"]
            .iter()
            .map(|n| sor(&par_mappa, n, 1, 0))
            .collect();
        for sor in &mut par {
            sor.felveteli_datum = Some("2024-01-01T10:00:00".to_owned());
        }
        assert!(rendezes_es_iras(&par_mappa, "date", &par)?);
        assert_eq!(ini_sorrend(&par_mappa), ["a10.jpg", "a2.jpg"]);
        // részben indexelt mappa: hiba, a régi sorrend marad (#935)
        std::fs::write(mappa.join("uj.jpg"), b"x").map_err(|h| h.to_string())?;
        assert!(rendezes_es_iras(&mappa, "name", &sorok).is_err());
        assert_eq!(
            ini_sorrend(&mappa).join(","),
            "ő1.jpg,b.jpg,A2.jpg,á2.jpg,a10.jpg"
        );
        Ok(())
    }

    #[test]
    fn a_szin_sorrend_az_ini_fajlba_kerul_es_nyersnel_nem_ir() -> Result<(), String> {
        let mappa = ideiglenes_mappa("szin")?;
        let kepek: [(&str, [u8; 3], [u8; 3]); 4] = [
            ("kek.png", [0, 0, 255], [0, 255, 255]),
            ("piros.png", [255, 0, 0], [255, 128, 0]),
            ("narancs2.png", [255, 255, 0], [0, 255, 0]),
            ("narancs1.png", [255, 128, 0], [255, 255, 0]),
        ];
        let mut sorok = Vec::new();
        for (index, (nev, bal, jobb)) in kepek.iter().enumerate() {
            let kep =
                image::RgbImage::from_fn(4, 4, |x, _| image::Rgb(if x < 2 { *bal } else { *jobb }));
            kep.save(mappa.join(nev)).map_err(|h| h.to_string())?;
            let mut sor = sor(&mappa, nev, 10, index as i128 + 1);
            sor.atlagos_szin = crate::munkasok::szinindex::atlagos_szin_a_fajlbol(&sor.ut);
            sorok.push(sor);
        }
        assert_eq!(
            sorok[1].atlagos_szin,
            Some((255 << 24) | (255 << 16) | (64 << 8))
        );
        assert!(rendezes_es_iras(&mappa, "color", &sorok)?);
        assert_eq!(
            ini_sorrend(&mappa).join(","),
            "piros.png,narancs1.png,narancs2.png,kek.png"
        );
        assert_eq!(ujraolvasott(&mappa), ini_sorrend(&mappa));
        // nyers kép a valódi index adatúton: nem kap átlagos színt (#935)
        std::fs::write(mappa.join("nyers.cr2"), b"x").map_err(|h| h.to_string())?;
        let gyorstar = mappa.join("gyorstar");
        std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
        let mut index = e(pr_index::Index::megnyit(
            &gyorstar.join(crate::munkasok::INDEX_FAJL),
        ))?;
        e(index.frissit(&[pr_scan::mappa_beolvas(&mappa)]))?;
        let jeloltek = e(index.szinindex_jeloltek())?;
        let tokenek: Vec<_> = jeloltek
            .iter()
            .cloned()
            .map(|k| (k, vec!["red".into()]))
            .collect();
        e(index.szintokeneket_tarol(&tokenek))?;
        let png = |kep: &pr_index::KepSor| kep.ut.extension().is_some_and(|k| k == "png");
        let szinek: Vec<_> = jeloltek
            .into_iter()
            .filter(png)
            .map(|k| (k, 0xff00_0000))
            .collect();
        e(index.atlagos_szineket_tarol(&szinek))?;
        assert!(e(index.atlagos_szin_jeloltek())?.is_empty());
        drop(index);
        let index_sorok = index_sorok(&gyorstar, &mappa)?;
        assert!(rendezes_es_iras(&mappa, "color", &index_sorok).is_err());
        assert_eq!(
            ini_sorrend(&mappa).join(","),
            "piros.png,narancs1.png,narancs2.png,kek.png"
        );
        Ok(())
    }

    #[test]
    fn a_cel_es_a_tetelek_modja() {
        let album = Some(("album".into(), "x".into()));
        assert_eq!(
            cel_valasztas(album, "/kepek").as_deref(),
            Some(Path::new("/kepek"))
        );
        assert_eq!(
            cel_valasztas(None, "/kepek").as_deref(),
            Some(Path::new("/kepek"))
        );
        let mappa = Some(("folder".into(), "/masik".into()));
        assert_eq!(
            cel_valasztas(mappa, "/kepek").as_deref(),
            Some(Path::new("/masik"))
        );
        assert_eq!(cel_valasztas(None, ""), None);
        for (azonosito, vart) in [
            ("folderMenuSortByName", ("name", true)),
            ("folderMenuSortByDate", ("date", true)),
            ("folderMenuSortBySize", ("size", true)),
            ("folderMenuSortByColor", ("color", true)),
            ("folderMenuSortByPriority", ("priority", true)),
            ("folderMenuSortReverse", ("reverse", true)),
            ("menuFolderSortByDate", ("date", false)),
            ("menuFolderSortByName", ("name", false)),
            ("menuFolderSortBySize", ("size", false)),
            ("menuFolderSortReverse", ("reverse", false)),
        ] {
            assert_eq!(tetel_modja(azonosito), Some(vart), "{azonosito}");
            // a bekötés közös próbája: minden pont parancsot ad (#935)
            assert_eq!(
                crate::menusor_felulet::tetel_parancsa(azonosito),
                Some(crate::menusor_felulet::Parancs::MappaRendezes(
                    vart.0, vart.1
                )),
                "{azonosito}"
            );
        }
        assert_eq!(tetel_modja("menuFolderSortByChanged"), None);
    }

    #[test]
    fn a_forditott_a_racsban_latott_sorrendet_forditja() -> Result<(), String> {
        // tárolt hely nélkül a rács casefold sorrendet mutat: a, B, c (#935)
        let mappa = ideiglenes_mappa("forditott")?;
        for nev in ["B.jpg", "a.jpg", "c.jpg"] {
            std::fs::write(mappa.join(nev), b"x").map_err(|h| h.to_string())?;
        }
        let sorok = vec![
            sor(&mappa, "a.jpg", 1, 1),
            sor(&mappa, "c.jpg", 1, 1),
            sor(&mappa, "B.jpg", 1, 1),
        ];
        assert!(rendezes_es_iras(&mappa, "reverse", &sorok)?);
        assert_eq!(ini_sorrend(&mappa), ["c.jpg", "B.jpg", "a.jpg"]);
        assert_eq!(ujraolvasott(&mappa), ["c.jpg", "B.jpg", "a.jpg"]);
        Ok(())
    }

    fn racs_nevek(proba: &crate::felulet::racs_tesztek::Proba) -> Vec<String> {
        let allapot = proba.kezelo.allapot.borrow();
        let modell = &proba.kezelo.modell;
        (0..modell.row_count())
            .filter_map(|sor| modell.row_data(sor))
            .flat_map(|sor| (0..sor.cellak.row_count()).filter_map(move |c| sor.cellak.row_data(c)))
            .filter(|cella| cella.van)
            .filter_map(|cella| usize::try_from(cella.id).ok())
            .filter_map(|id| allapot.fotok.get(id))
            .filter_map(|f| f.ut.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect()
    }

    fn forditott_mappa() -> crate::munkasok::Mappa {
        crate::munkasok::Mappa {
            ut: PathBuf::from("album"),
            nev: "album".to_string(),
            fotok: (0..6)
                .rev()
                .map(|index| crate::munkasok::Foto {
                    ut: PathBuf::from(format!("album/{index}.jpg")),
                    meret: 1,
                    mtime_ns: 0,
                })
                .collect(),
        }
    }

    #[test]
    fn a_rendezes_kesz_a_kirajzolt_racsot_es_a_szerkesztot_koveti() -> Result<(), String> {
        let mut proba = crate::felulet::racs_tesztek::Proba::uj(680)?;
        proba.kezelo.kijeloles.kattintas(1, false, false, None);
        proba.kezelo.kijeloles.kattintas(3, true, false, None);
        proba
            .kezelo
            .szerkeszto
            .borrow_mut()
            .kep_id_frissitese(Some(2));
        rendezes_kesz(&mut proba.kezelo, &proba.app, forditott_mappa());
        assert_eq!(
            racs_nevek(&proba).join(","),
            "5.jpg,4.jpg,3.jpg,2.jpg,1.jpg,0.jpg"
        );
        // a kijelölés, a kurzor és a szerkesztő követ; a horgony marad (#935)
        let allapot = proba.kezelo.allapot.borrow();
        let kijelolt = proba.kezelo.kijeloles.kijelolt();
        assert_eq!(kijelolt.len(), 2);
        let kijelolt_utak: Vec<_> = kijelolt.iter().map(|id| &allapot.fotok[*id].ut).collect();
        assert!(kijelolt_utak.contains(&&PathBuf::from("album/1.jpg")));
        assert!(kijelolt_utak.contains(&&PathBuf::from("album/3.jpg")));
        let kurzor = proba.kezelo.kijeloles.kurzor().ok_or("nincs kurzor")?;
        assert_eq!(allapot.fotok[kurzor].ut, PathBuf::from("album/3.jpg"));
        assert_eq!(proba.kezelo.kijeloles.horgony(), Some(3));
        drop(allapot);
        // Shift kattintás a megőrzött horgonytól jelöl ki tartományt (#935)
        proba.kezelo.kijeloles.kattintas(0, false, true, None);
        assert_eq!(proba.kezelo.kijeloles.kijelolt(), [0, 1, 2, 3]);
        let allapot = proba.kezelo.allapot.borrow();
        let szerkeszto_id = proba
            .kezelo
            .szerkeszto
            .borrow()
            .kep_id()
            .ok_or("nincs kép")?;
        assert_eq!(
            allapot.fotok[szerkeszto_id].ut,
            PathBuf::from("album/2.jpg")
        );
        Ok(())
    }

    #[test]
    fn betoltes_kozben_a_sorban_allo_mappa_sem_marad_ki() -> Result<(), String> {
        // a sorban álló mappa is bekerül a rácsba, nem dobja el a sor ürítése
        let mut proba = crate::felulet::racs_tesztek::Proba::uj(680)?;
        let foto = crate::munkasok::Foto {
            ut: PathBuf::from("sorban/9.jpg"),
            meret: 1,
            mtime_ns: 0,
        };
        let sorban = crate::munkasok::Mappa {
            ut: PathBuf::from("sorban"),
            nev: "sorban".to_string(),
            fotok: vec![foto],
        };
        proba
            .kezelo
            .mappa_sor
            .push_back(crate::felulet::felulet_indulo::UtemezettMappa::uj(sorban));
        rendezes_kesz(&mut proba.kezelo, &proba.app, forditott_mappa());
        let nevek = racs_nevek(&proba).join(",");
        assert!(
            nevek.contains("5.jpg") && nevek.contains("9.jpg"),
            "{nevek}"
        );
        Ok(())
    }

    #[test]
    fn album_nezetben_a_rendezes_kesz_nem_nyul_a_racshoz() -> Result<(), String> {
        let mut proba = crate::felulet::racs_tesztek::Proba::uj(680)?;
        let adatok = crate::albumlista::AlbumMappaAdat {
            albumok: vec![crate::albumlista::AlbumDefinicio::uj(
                "album-935",
                Some("Album"),
            )],
            fotok: (0..6)
                .map(|index| crate::albumlista::AlbumFotoAdat {
                    ut: PathBuf::from(format!("album/{index}.jpg")),
                    modositva_ns: 0,
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: false,
                    album_tokenek: (index % 2 == 0)
                        .then(|| "album-935".into())
                        .into_iter()
                        .collect(),
                    albumorder: None,
                })
                .collect(),
        };
        let lista = crate::albumlista::osszeallit(&[adatok], 0);
        let oldalsav = Rc::clone(&proba.kezelo.oldalsav_kezelo);
        let modell = Rc::clone(&proba.kezelo.modell);
        oldalsav.borrow_mut().albumok.alkalmaz(&proba.app, lista);
        {
            let mut allapot = proba.kezelo.allapot.borrow_mut();
            oldalsav.borrow_mut().albumok.album_valasztas(
                &proba.app,
                &mut allapot,
                &mut proba.kezelo.kijeloles,
                &modell,
                "album-935",
            );
        }
        assert_eq!(racs_nevek(&proba), ["0.jpg", "2.jpg", "4.jpg"]);
        rendezes_kesz(&mut proba.kezelo, &proba.app, forditott_mappa());
        assert_eq!(racs_nevek(&proba), ["0.jpg", "2.jpg", "4.jpg"]);
        let felretett = oldalsav
            .borrow()
            .albumok
            .felretett()
            .map(|f| f.mappak_masolata());
        let felretett = felretett.ok_or("nincs félretett képtár")?;
        let nev =
            |f: &crate::munkasok::Foto| f.ut.file_name().map(|n| n.to_string_lossy().into_owned());
        let nevek: Vec<String> = felretett[0].fotok.iter().filter_map(nev).collect();
        assert_eq!(nevek.join(","), "5.jpg,4.jpg,3.jpg,2.jpg,1.jpg,0.jpg");
        Ok(())
    }
}
