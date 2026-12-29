//! Az áthelyezés a felületen (#548): valódi egérhúzás ideiglenes képtáron, a program betöltési
//! útján, a mappafigyelővel együtt.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, ModelRc, SharedString, VecModel};

use super::super::racs_tesztek::Proba;
use super::super::InduloAllapot;
use super::*;
use crate::athelyezes::tesztek::{ir, Tar};
use crate::racsmodell::Allapot;

type Eredmeny = Result<(), String>;

const RACS_BAL: f32 = 272.0;
const RACS_TETEJE: f32 = 90.0;

struct Kepernyo {
    proba: Proba,
    tar: Tar,
    forras: PathBuf,
    cel: PathBuf,
}

/// Két mappa ékezetes, szóközös névvel, csillagos és feliratos képpel; a program saját
/// beolvasásával betöltve.
fn kepernyo(nev: &str) -> Result<Kepernyo, String> {
    kepernyo_tovabbival(nev, &[])
}

/// Mint a `kepernyo`, a forrásmappában a `tovabbi` nevű fájlokkal is (#988).
fn kepernyo_tovabbival(nev: &str, tovabbi: &[&str]) -> Result<Kepernyo, String> {
    let tar = Tar::uj(nev)?;
    let lib = tar.mappa("Képtár")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let forras = lib.join("Nyári képek");
    let cel = lib.join("Őszi válogatás");
    for (ut, tartalom) in [
        (forras.join("a 1.jpg"), "egy"),
        (forras.join("b.jpg"), "kettő"),
        (forras.join("c.jpg"), "három"),
        (cel.join("d.jpg"), "négy"),
    ] {
        ir(&ut, tartalom.as_bytes())?;
    }
    for fajl in tovabbi {
        ir(&forras.join(fajl), fajl.as_bytes())?;
    }
    ir(
        &forras.join(".picasa.ini"),
        "[a 1.jpg]\r\nstar=yes\r\ncaption=Tópart\r\n[c.jpg]\r\nstar=yes\r\n".as_bytes(),
    )?;
    crate::athelyezes::tesztek::datumozas_utvonal_szerint(&lib)?;

    kepernyo_tarbol(tar, &gyorstar, lib, forras, cel)
}

/// A kész képtárat a program saját beolvasásával tölti be.
fn kepernyo_tarbol(
    tar: Tar,
    gyorstar: &Path,
    lib: PathBuf,
    forras: PathBuf,
    cel: PathBuf,
) -> Result<Kepernyo, String> {
    let mut proba = Proba::uj(680)?;
    let munkak = Arc::clone(&proba.kezelo.munkak);
    *proba.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
    proba.kezelo.modell.ujraepit();
    proba.kezelo.indulo = InduloAllapot::default();
    proba.kezelo.olvasd_be(gyorstar, &[lib], true);
    proba
        .kezelo
        .varj_indulora(&proba.app, Duration::from_secs(20))?;
    let mut kepernyo = Kepernyo {
        proba,
        tar,
        forras,
        cel,
    };
    kepernyo.utemek(3);
    kepernyo.rajzol();
    Ok(kepernyo)
}

impl Kepernyo {
    fn utemek(&mut self, db: usize) {
        for _ in 0..db {
            slint::platform::update_timers_and_animations();
            self.proba.kezelo.utem(&self.proba.app);
        }
    }

    fn rajzol(&mut self) -> Vec<slint::Rgb8Pixel> {
        let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
        self.proba.ablak.request_redraw();
        self.proba.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        puffer
    }

    /// Addig futtatja az eseményhurkot, amíg a feltétel igaz nem lesz.
    fn var(&mut self, mit: &str, feltetel: impl Fn(&Kepernyo) -> bool) -> Eredmeny {
        let veg = Instant::now() + Duration::from_secs(20);
        while !feltetel(self) {
            if Instant::now() > veg {
                return Err(format!("nem következett be: {mit}"));
            }
            std::thread::sleep(Duration::from_millis(20));
            self.utemek(1);
        }
        Ok(())
    }

    fn id(&self, ut: &Path) -> Result<usize, String> {
        let allapot = self.proba.kezelo.allapot.borrow();
        allapot
            .fotok
            .iter()
            .position(|foto| foto.ut == ut)
            .ok_or_else(|| format!("nincs a rácsban: {}", ut.display()))
    }

    /// A kép cellájának közepe az ablakban (a rács tetejére görgetve).
    fn cella(&mut self, ut: &Path) -> Result<(f32, f32), String> {
        let id = self.id(ut)?;
        let meret = self.proba.app.get_cella_meret();
        let szel = crate::elrendezes::cella_kiosztott_szelesseg(
            self.proba.app.get_racs_szelesseg(),
            meret,
        );
        let allapot = self.proba.kezelo.allapot.borrow();
        let sor =
            crate::elrendezes::foto_sora(&allapot.sorok, id).ok_or("a képnek nincs rácssora")?;
        let Some(crate::elrendezes::SorTipus::Kepek { elso, .. }) = allapot.sorok.get(sor) else {
            return Err("nem képsor".to_owned());
        };
        let y = RACS_TETEJE
            + crate::elrendezes::sor_teteje(&allapot.sorok, sor, allapot.sor_magassag())
            + 9.0
            + meret / 2.0
            + self.proba.app.get_gorgetes();
        Ok((RACS_BAL + (id - elso) as f32 * szel + szel / 2.0, y))
    }

    /// A mappa sorának közepe a mappapanelen.
    fn mappasor(&self, mappa: &Path) -> Result<(usize, f32, f32), String> {
        let mappak = self.proba.app.get_mappak();
        let sor = (0..mappak.row_count())
            .find(|&i| {
                mappak
                    .row_data(i)
                    .is_some_and(|elem| elem.fajta == "folder" && Path::new(&*elem.ut) == mappa)
            })
            .ok_or_else(|| format!("nincs a mappapanelen: {}", mappa.display()))?;
        let y = self.proba.app.get_mappafejlec_y()
            + 22.0
            + sor as f32 * 22.0
            + 11.0
            + self.proba.app.get_oldalsav_gorgetes();
        Ok((sor, 120.0, y))
    }

    fn mozgat(&self, (x, y): (f32, f32)) {
        self.proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(x, y),
            });
    }

    fn lenyom(&mut self, pont: (f32, f32)) {
        self.mozgat(pont);
        self.proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerPressed {
                position: LogicalPosition::new(pont.0, pont.1),
                button: PointerEventButton::Left,
            });
        self.utemek(2);
        self.rajzol();
    }

    fn felenged(&mut self, pont: (f32, f32)) {
        self.proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerReleased {
                position: LogicalPosition::new(pont.0, pont.1),
                button: PointerEventButton::Left,
            });
        self.utemek(2);
    }

    /// Lenyomás a képen, több lépésben a célig; a gomb lenyomva marad. A kijelölés közben a
    /// cellák újraépülnek, ezért a rajzolás a húzás része.
    fn huz(&mut self, honnan: (f32, f32), hova: (f32, f32)) {
        self.lenyom(honnan);
        for lepes in 1..=8 {
            let arany = lepes as f32 / 8.0;
            self.mozgat((
                honnan.0 + (hova.0 - honnan.0) * arany,
                honnan.1 + (hova.1 - honnan.1) * arany,
            ));
            self.utemek(1);
            self.rajzol();
        }
    }

    fn kattint(&mut self, pont: (f32, f32), modositok: &[Key]) {
        self.proba.kattint(pont.0, pont.1, modositok);
        self.utemek(1);
        // a dupla kattintás ne olvassa egybe a következő lenyomással
        std::thread::sleep(Duration::from_millis(550));
        slint::platform::update_timers_and_animations();
        self.rajzol();
    }

    fn lap(&self) -> AthelyezesLap {
        self.proba.app.global::<AthelyezesAllapot>().get_lap()
    }

    fn sorok(&self) -> Vec<String> {
        let szoveg = self.proba.app.global::<AthelyezesAllapot>().get_szoveg();
        szoveg.split('\n').map(String::from).collect()
    }

    fn mappa_db(&self, mappa: &Path) -> Option<i32> {
        let (sor, ..) = self.mappasor(mappa).ok()?;
        self.proba
            .app
            .get_mappak()
            .row_data(sor)
            .map(|elem| elem.db)
    }

    /// A rácsban az adott mappában látott képek száma.
    fn racs_db(&self, mappa: &Path) -> usize {
        let allapot = self.proba.kezelo.allapot.borrow();
        allapot
            .mappak
            .iter()
            .enumerate()
            .find(|(i, _)| {
                allapot
                    .mappa_utja(*i)
                    .is_some_and(|ut| Path::new(&ut) == mappa)
            })
            .map_or(0, |(_, adat)| adat.tartomany.db)
    }

    /// A húzás a célmappa soráig és elengedés.
    fn ejt(&mut self, kep: &str, cel: &Path) -> Eredmeny {
        let honnan = self.cella(&self.forras.join(kep))?;
        let (_, x, y) = self.mappasor(cel)?;
        self.huz(honnan, (x, y));
        self.felenged((x, y));
        Ok(())
    }

    fn valaszol(&mut self, pont: (f32, f32)) {
        self.rajzol();
        self.kattint(pont, &[]);
    }
}

// a párbeszédgombok közepe 1000x680-as ablakban (referencia/picasapy-athelyezes)
const ATHELYEZES_GOMB: (f32, f32) = (550.0, 357.0);
const MEGSE_GOMB: (f32, f32) = (650.0, 357.0);
const OK_GOMB: (f32, f32) = (650.0, 357.0);
const ATNEVEZES_GOMB: (f32, f32) = (395.0, 366.0);
const KIHAGYAS_GOMB: (f32, f32) = (566.0, 366.0);

#[test]
fn a_mappapanel_sora_a_pont_alatt_a_gorgetessel_egyutt() {
    let hasab = Hasab {
        szelesseg: 240.0,
        teteje: 100.0,
        magassag: 220.0,
        gorgetes: 0.0,
    };
    assert_eq!(sor_a_pontban(10.0, 100.0, hasab, 50), Some(0));
    assert_eq!(sor_a_pontban(10.0, 143.0, hasab, 50), Some(1));
    assert_eq!(sor_a_pontban(240.0, 143.0, hasab, 50), None);
    assert_eq!(sor_a_pontban(10.0, 99.0, hasab, 50), None);
    assert_eq!(sor_a_pontban(10.0, 320.0, hasab, 50), None);
    assert_eq!(sor_a_pontban(10.0, 143.0, hasab, 1), None);
    let gorgetve = Hasab {
        gorgetes: -44.0,
        ..hasab
    };
    assert_eq!(sor_a_pontban(10.0, 100.0, gorgetve, 50), Some(2));
}

#[test]
fn egy_kep_athuzasa_megerosites_utan_atviszi_a_kepet_es_frissul_a_racs() -> Eredmeny {
    let mut k = kepernyo("egy-kep")?;
    let (forras, cel) = (k.forras.clone(), k.cel.clone());
    assert_eq!((k.mappa_db(&forras), k.mappa_db(&cel)), (Some(3), Some(1)));
    // a PicasaPy a már kijelölt képet húzza
    let pont = k.cella(&forras.join("a 1.jpg"))?;
    k.kattint(pont, &[]);

    let (sor, x, y) = k.mappasor(&cel)?;
    k.huz(pont, (x, y));
    let felulet = k.proba.app.global::<AthelyezesAllapot>();
    assert!(felulet.get_huzas(), "a húzás nem indult el");
    assert_eq!(felulet.get_cel_sor(), sor as i32, "nincs kiemelt célsor");
    k.felenged((x, y));

    k.var("megerősítés", |k| k.lap() == AthelyezesLap::Megerosites)?;
    assert!(!k.proba.app.global::<AthelyezesAllapot>().get_huzas());
    assert_eq!(k.sorok()[0], "Biztosan áthelyezi a fájl(oka)t ide:");
    assert!(
        forras.join("a 1.jpg").is_file(),
        "megerősítés előtt mozgott"
    );

    k.valaszol(ATHELYEZES_GOMB);

    k.var("a fájl átkerül", |_| cel.join("a 1.jpg").is_file())?;
    k.var("a rács és a képszám frissül", |k| {
        k.racs_db(&cel) == 2
            && k.racs_db(&forras) == 2
            && k.mappa_db(&cel) == Some(2)
            && k.mappa_db(&forras) == Some(2)
    })?;
    // a mappafigyelő a két ini megírása előtt is frissítheti a rácsot; a forrás-ini íródik utoljára
    k.var("a forrás-ini szakasza átkerül", |_| {
        fs::read_to_string(forras.join(".picasa.ini")).is_ok_and(|ini| !ini.contains("[a 1.jpg]"))
    })?;
    assert_eq!(k.lap(), AthelyezesLap::Nincs);
    assert!(!forras.join("a 1.jpg").exists());
    assert_eq!(
        fs::read_to_string(cel.join(".picasa.ini")).map_err(|h| h.to_string())?,
        "[a 1.jpg]\r\nstar=yes\r\ncaption=Tópart\r\n"
    );
    assert_eq!(
        fs::read_to_string(forras.join(".picasa.ini")).map_err(|h| h.to_string())?,
        "[c.jpg]\r\nstar=yes\r\n"
    );
    Ok(())
}

#[test]
fn a_nem_kijelolt_kep_huzasa_es_a_sajat_mappa_nem_mozgat_semmit() -> Eredmeny {
    let mut k = kepernyo("nincs-mozgas")?;
    let (forras, cel) = (k.forras.clone(), k.cel.clone());

    // még ki nem jelölt képről: csak kijelöl
    k.ejt("a 1.jpg", &cel)?;
    k.utemek(3);
    assert_eq!(k.lap(), AthelyezesLap::Nincs);
    assert!(forras.join("a 1.jpg").is_file());

    // a saját mappájára ejtve nincs kérdés
    std::thread::sleep(Duration::from_millis(550));
    k.ejt("a 1.jpg", &forras)?;
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(20));
        k.utemek(1);
    }
    assert_eq!(k.lap(), AthelyezesLap::Nincs);
    assert!(forras.join("a 1.jpg").is_file());
    assert!(!forras.join("a 1-1.jpg").exists());
    Ok(())
}

#[test]
fn a_megse_es_az_esc_utan_semmi_nem_mozdul() -> Eredmeny {
    let mut k = kepernyo("megse")?;
    let (forras, cel) = (k.forras.clone(), k.cel.clone());
    let pont = k.cella(&forras.join("b.jpg"))?;
    k.kattint(pont, &[]);
    k.ejt("b.jpg", &cel)?;
    k.var("megerősítés", |k| k.lap() == AthelyezesLap::Megerosites)?;
    k.valaszol(MEGSE_GOMB);
    assert_eq!(k.lap(), AthelyezesLap::Nincs);

    k.ejt("b.jpg", &cel)?;
    k.var("megerősítés", |k| k.lap() == AthelyezesLap::Megerosites)?;
    k.proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyPressed {
            text: SharedString::from(Key::Escape),
        });
    k.utemek(2);
    assert_eq!(k.lap(), AthelyezesLap::Nincs);
    assert!(forras.join("b.jpg").is_file());
    assert!(!cel.join("b.jpg").exists());
    Ok(())
}

#[test]
fn tobb_kijelolt_kep_egyutt_megy_es_a_kattintas_huzas_nelkul_szukit() -> Eredmeny {
    let mut k = kepernyo("tobb-kep")?;
    let (forras, cel) = (k.forras.clone(), k.cel.clone());
    let elso = k.cella(&forras.join("a 1.jpg"))?;
    let harmadik = k.cella(&forras.join("c.jpg"))?;
    k.kattint(elso, &[]);
    k.kattint(harmadik, &[Key::Control]);
    assert_eq!(k.proba.app.get_kijelolt_db(), 2);
    // kijelölt képre kattintás húzás nélkül: egyedül az marad
    k.kattint(harmadik, &[]);
    assert_eq!(k.proba.app.get_kijelolt_db(), 1);
    k.kattint(elso, &[Key::Control]);

    k.ejt("c.jpg", &cel)?;
    k.var("megerősítés", |k| k.lap() == AthelyezesLap::Megerosites)?;
    k.valaszol(ATHELYEZES_GOMB);

    k.var("mindkét fájl átkerül", |_| {
        cel.join("a 1.jpg").is_file() && cel.join("c.jpg").is_file()
    })?;
    k.var("a képszám frissül", |k| {
        k.lap() == AthelyezesLap::Nincs && k.mappa_db(&cel) == Some(3)
    })?;
    assert!(forras.join("b.jpg").is_file());
    for atvitt in ["a 1.jpg", "c.jpg"] {
        assert!(
            !forras.join(atvitt).exists(),
            "a forrásban maradt: {atvitt}"
        );
    }
    Ok(())
}

fn nevutkozes_proba(nev: &str, gomb: (f32, f32), atnevezve: bool) -> Eredmeny {
    let mut k = kepernyo(nev)?;
    let (forras, cel) = (k.forras.clone(), k.cel.clone());
    ir(&cel.join("b.jpg"), b"regi")?;
    k.var("a figyelő látja", |k| k.racs_db(&k.cel) == 2)?;
    k.rajzol();
    let pont = k.cella(&forras.join("b.jpg"))?;
    k.kattint(pont, &[]);
    k.ejt("b.jpg", &cel)?;
    k.var("megerősítés", |k| k.lap() == AthelyezesLap::Megerosites)?;
    k.valaszol(ATHELYEZES_GOMB);
    assert_eq!(k.lap(), AthelyezesLap::Utkozes);

    k.valaszol(gomb);

    if atnevezve {
        k.var("átnevezve átkerül", |_| cel.join("b-1.jpg").is_file())?;
        k.var("bezár", |k| k.lap() == AthelyezesLap::Nincs)?;
        k.var("a forrás eltűnik", |_| !forras.join("b.jpg").exists())?;
    } else {
        k.var("összegzés", |k| k.lap() == AthelyezesLap::Osszegzes)?;
        assert_eq!(k.sorok()[0], "0 fájl kész.");
        assert!(forras.join("b.jpg").is_file());
        k.valaszol(OK_GOMB);
        assert_eq!(k.lap(), AthelyezesLap::Nincs);
    }
    assert_eq!(
        fs::read(cel.join("b.jpg")).map_err(|h| h.to_string())?,
        b"regi"
    );
    Ok(())
}

#[test]
fn nevutkozesnel_az_atnevezes_uj_neven_viszi_at_es_nem_ir_felul() -> Eredmeny {
    nevutkozes_proba("atnevez", ATNEVEZES_GOMB, true)
}

#[test]
fn nevutkozesnel_a_kihagyas_helyben_hagyja_es_osszegez() -> Eredmeny {
    nevutkozes_proba("kihagy", KIHAGYAS_GOMB, false)
}

#[test]
fn a_bukott_fajlt_az_osszegzes_megmondja() -> Eredmeny {
    let mut k = kepernyo("bukas")?;
    let (forras, cel) = (k.forras.clone(), k.cel.clone());
    let pont = k.cella(&forras.join("b.jpg"))?;
    k.kattint(pont, &[]);
    k.ejt("b.jpg", &cel)?;
    k.var("megerősítés", |k| k.lap() == AthelyezesLap::Megerosites)?;
    // a kérdés közben a fájlt más elviszi
    fs::rename(forras.join("b.jpg"), k.tar.gyoker.join("elvitte.jpg"))
        .map_err(|h| h.to_string())?;
    k.proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyPressed {
            text: SharedString::from(Key::Return),
        });
    k.utemek(2);

    k.var("összegzés", |k| k.lap() == AthelyezesLap::Osszegzes)?;
    let sorok = k.sorok();
    assert_eq!(sorok[1], "1 fájlt nem sikerült feldolgozni.");
    assert!(sorok[2].starts_with("b.jpg: "), "{sorok:?}");
    assert!(!cel.join("b.jpg").exists());
    Ok(())
}

#[test]
fn a_haladasablak_az_elso_jelentesre_nyilik_es_a_sebesseget_mutatja() -> Eredmeny {
    let proba = Proba::uj(680)?;
    let felulet = proba.app.global::<AthelyezesAllapot>();
    let mut kezelo = AthelyezesKezelo::default();
    let (ki, be) = mpsc::channel();
    kezelo.szakasz = Szakasz::Vegrehajtas {
        jelentesek: be,
        cel: PathBuf::from("/kepek/Nyaralas"),
        muvelet: MuveletFajta::Athelyezes,
        vagolaprol: false,
    };
    let mut jelent = |jelentes| -> Eredmeny {
        ki.send(jelentes).map_err(|h| h.to_string())?;
        kezelo.utem(&proba.app);
        Ok(())
    };
    assert_eq!(felulet.get_lap(), AthelyezesLap::Nincs);

    jelent(Jelentes::Halad(1, 3, 2.5 * 1024.0 * 1024.0))?;
    assert_eq!(felulet.get_lap(), AthelyezesLap::Halad);
    assert_eq!(felulet.get_szamlalo(), "3 / 1 fájl áthelyezése  (2.5 MB/s)");
    // sebesség nélkül nincs zárójel
    jelent(Jelentes::Halad(2, 3, 0.0))?;
    assert_eq!(felulet.get_szamlalo(), "3 / 2 fájl áthelyezése");
    // az utolsónál bezár
    jelent(Jelentes::Halad(3, 3, 1.0))?;
    assert_eq!(felulet.get_lap(), AthelyezesLap::Nincs);
    Ok(())
}

#[test]
fn a_tobb_fajlos_athelyezes_inditaskor_meg_nem_nyit_ablakot() -> Eredmeny {
    let proba = Proba::uj(680)?;
    let bemenet = FajlmuveletBemenet::uj(
        vec![
            PathBuf::from("/nincs/forras/a.jpg"),
            PathBuf::from("/nincs/forras/b.jpg"),
        ],
        "/nincs/cel",
        Vec::new(),
        Default::default(),
    );
    let mut folyamat = FajlmuveletFolyamat::indit(InditasMod::MappabaAthelyezes, bemenet);
    folyamat.megerosites_valasz(true);
    let mut kezelo = AthelyezesKezelo::default();

    kezelo.kovetkezo_lepes(&proba.app, Box::new(folyamat));

    let felulet = proba.app.global::<AthelyezesAllapot>();
    assert_eq!(felulet.get_lap(), AthelyezesLap::Nincs);
    Ok(())
}

// ---- felülethűség a PicasaPy offscreen képeivel ----

use image::{imageops::crop_imm, RgbImage};

/// Az ablak aktuális képe.
fn pillanatkep(proba: &Proba) -> Result<RgbImage, String> {
    let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
    proba.ablak.request_redraw();
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    let nyers = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    RgbImage::from_raw(1000, 680, nyers).ok_or_else(|| "hibás puffer".to_owned())
}

/// Egy terület összevetése a referenciával; a sort kiírja, 5% fölött hiba.
fn osszevet(
    allapot: &str,
    sajat: &RgbImage,
    (sx, sy): (u32, u32),
    minta: &str,
    (x, y, szel, mag): (u32, u32, u32, u32),
) -> Eredmeny {
    let ut =
        crate::kepernyokep::picasapy_referencia_fajl(&format!("picasapy-athelyezes/{minta}.png"))?;
    let minta = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
    let elteres = crate::kepernyokep::kepek_osszevetese(
        &crop_imm(sajat, sx, sy, szel, mag).to_image(),
        &crop_imm(&minta, x, y, szel, mag).to_image(),
        64,
    )?;
    let sor = format!(
        "FELULETHUSEG: {allapot} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes()).map_err(|h| h.to_string())?;
    if elteres.eltero_pixel * 20 > elteres.osszes_pixel {
        return Err(sor);
    }
    Ok(())
}

/// A modell párbeszéde a PicasaPy-képekkel azonos bemeneten.
#[cfg(unix)]
fn parbeszed(proba: &Proba, utkozes: bool) {
    let cel_nevek = if utkozes {
        vec!["kep-0.jpg".to_owned()]
    } else {
        Vec::new()
    };
    let bemenet = FajlmuveletBemenet::uj(
        vec![PathBuf::from("/kepek/forras/kep-0.jpg")],
        "/kepek/Nyaralas",
        cel_nevek,
        Default::default(),
    );
    let mut folyamat = FajlmuveletFolyamat::indit(InditasMod::MappabaAthelyezes, bemenet);
    if utkozes {
        folyamat.megerosites_valasz(true);
    }
    AthelyezesKezelo::default().kovetkezo_lepes(&proba.app, Box::new(folyamat));
}

#[test]
#[cfg(unix)]
fn a_parbeszedek_a_picasapy_kepeivel_egyeznek() -> Eredmeny {
    let proba = Proba::uj(680)?;
    let felulet = proba.app.global::<AthelyezesAllapot>();

    parbeszed(&proba, false);
    let kep = pillanatkep(&proba)?;
    osszevet(
        "megerosites",
        &kep,
        (304, 264),
        "megerosites",
        (304, 264, 392, 112),
    )?;

    parbeszed(&proba, true);
    let kep = pillanatkep(&proba)?;
    osszevet("utkozes", &kep, (304, 256), "utkozes", (304, 256, 392, 129))?;
    osszevet(
        "utkozes-megse-gomb",
        &kep,
        (653, 354),
        "utkozes",
        (653, 354, 80, 25),
    )?;

    let eredmeny = KotegEredmeny {
        kesz: vec![(PathBuf::from("a"), PathBuf::from("b"))],
        kihagyott: vec![PathBuf::from("c")],
        ..KotegEredmeny::default()
    };
    let lap = osszegzes(MuveletFajta::Athelyezes, &eredmeny, UtSzabaly::futo())
        .ok_or("nincs összegzés")?;
    felulet.set_cim(lap.cim_magyar.into());
    felulet.set_szoveg(SharedString::from(lap.uzenet_magyar.as_str()));
    felulet.set_lap(AthelyezesLap::Osszegzes);
    let kep = pillanatkep(&proba)?;
    osszevet(
        "osszegzes",
        &kep,
        (304, 264),
        "osszegzes",
        (304, 264, 392, 112),
    )?;

    felulet.set_cim("Fájlok áthelyezése".into());
    felulet.set_cel_szoveg("Fájlok áthelyezése ide: file:///kepek/Nyaralas".into());
    felulet.set_szamlalo(szamlalo(MuveletFajta::Athelyezes, 1, 3, 0.0));
    felulet.set_arany(1.0 / 3.0);
    felulet.set_lap(AthelyezesLap::Halad);
    let kep = pillanatkep(&proba)?;
    osszevet("halad", &kep, (314, 262), "halad", (314, 262, 372, 115))
}

#[test]
fn a_huzas_celsora_a_picasapy_kepevel_egyezik() -> Eredmeny {
    let proba = Proba::uj(680)?;
    let sor = crate::MappaElem {
        nev: "2025-tel".into(),
        db: 2,
        fajta: "folder".into(),
        olvasatlan: true,
        ..Default::default()
    };
    proba
        .app
        .set_mappak(ModelRc::new(VecModel::from(vec![sor])));
    let felulet = proba.app.global::<AthelyezesAllapot>();
    felulet.set_huzas(true);
    felulet.set_cel_sor(0);
    let kep = pillanatkep(&proba)?;
    let teteje = (proba.app.get_mappafejlec_y() + 22.0) as u32;
    osszevet(
        "huzas-celsor",
        &kep,
        (0, teteje),
        "huzas-cel",
        (0, 214, 228, 22),
    )
}

#[path = "athelyezes_vagolap_988_tesztek.rs"]
mod vagolap_988;

#[path = "athelyezes_kezi_sorrend_tesztek.rs"]
mod kezi_sorrend;

#[path = "athelyezes_uj_mappa_felulet_tesztek.rs"]
mod uj_mappa;

#[path = "atnevezes_kep_tesztek.rs"]
mod atnevezes_kep;

/// #787: a kézi dátum a könyvtárindexből a párbeszéd Exportálás gombján és a háttérszálon át
/// az exportált fájlig ér.
#[test]
fn az_export_a_kezi_datumot_az_indextol_az_exportalt_fajlig_viszi_787() -> Eredmeny {
    let tar = Tar::uj("export-kezi-datum")?;
    let forras = tar.mappa("forras")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let cel = tar.mappa("cel")?;
    let foto = forras.join("foto.jpg");
    image::RgbImage::from_pixel(64, 48, image::Rgb([10, 200, 30]))
        .save(&foto)
        .map_err(|e| e.to_string())?;
    let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
    let mut index = pr_index::Index::megnyit(&index_ut).map_err(|e| e.to_string())?;
    index
        .frissit(&[pr_scan::Mappa {
            ut: forras.clone(),
            nev: "forras".to_owned(),
            fotok: vec![pr_scan::Foto {
                ut: foto.clone(),
                meret: 100,
                mtime_ns: 200,
            }],
        }])
        .map_err(|e| e.to_string())?;
    let beirt = index
        .videodatumokat_beir(&[(foto.clone(), "2024-11-12T13:14:15".to_owned())])
        .map_err(|e| e.to_string())?;
    assert_eq!(beirt, 1);
    drop(index);

    let mut proba = Proba::uj_gyorstarral(680, gyorstar)?;
    let f = proba.app.global::<AthelyezesAllapot>();
    f.set_export_hely(cel.to_string_lossy().into_owned().into());
    f.set_export_nev("".into());
    f.set_export_atmeretez(false);
    f.set_export_minoseg(0);
    f.set_export_sorszamozas(false);
    proba.kezelo.athelyezes.szakasz = Szakasz::Exportalas(vec![foto]);
    proba
        .kezelo
        .athelyezes
        .export_valasz(&proba.app, 1, proba.kezelo.gyorstar.as_deref());
    let hatarido = Instant::now() + Duration::from_secs(20);
    while !matches!(proba.kezelo.athelyezes.szakasz, Szakasz::Lezaras) {
        if Instant::now() > hatarido {
            return Err("az export nem fejeződött be".to_owned());
        }
        std::thread::sleep(Duration::from_millis(20));
        proba.kezelo.utem(&proba.app);
    }
    // üres névnél a cél maga a választott hely (#738)
    let ki = fs::read(cel.join("foto.jpg")).map_err(|e| e.to_string())?;
    assert!(
        ki.windows(19).any(|w| w == b"2024:11:12 13:14:15"),
        "az exportált fájlban az index kézi dátuma legyen"
    );
    Ok(())
}
