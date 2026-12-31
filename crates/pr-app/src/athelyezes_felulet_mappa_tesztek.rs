//! A Mappa áthelyezése a felületen (#937): valódi kattintás mindhárom menüpontról, hamis
//! mappaválasztóval. Az elvárt végállapot a futtatott PicasaPy mérése.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;
use std::time::Duration;

use image::RgbImage;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, Rgb8Pixel};

use super::{listakat_atir, Szakasz, KULCS_UTOLSO_CEL};
use crate::athelyezes::mappa::vedett::{self, Vedett};
use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet::racs_tesztek::Proba;
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::{AthelyezesAllapot, AthelyezesLap, MenuAllapot};
use pr_index::mappa_rendezes::MappaRendezesiSor;
use pr_thumbs::belyegkep;

type Eredmeny = Result<(), Box<dyn std::error::Error>>;

const INI: &[u8] = b"[a.jpg]\r\nstar=yes\r\ncaption=K\xc3\xa9p\r\n";

/// A választó hívásai: kezdőhely, cím, szál.
type Hivasok = Arc<Mutex<Vec<(String, String, ThreadId)>>>;

pub(in crate::felulet) struct Kornyezet {
    pub(in crate::felulet) p: Proba,
    pub(in crate::felulet) gyoker: PathBuf,
    pub(in crate::felulet) gyorstar: PathBuf,
    hivasok: Hivasok,
    valasz: Arc<Mutex<Option<PathBuf>>>,
    /// A Mappa menü címének közepe, tartalékértékként az újrarajzolásig.
    cim: (f32, f32),
    _alap: TesztMappa,
}

pub(in crate::felulet) fn kep(ut: &Path) -> Eredmeny {
    fs::create_dir_all(ut.parent().ok_or("nincs szülő")?)?;
    RgbImage::from_pixel(64, 48, image::Rgb([40, 120, 200])).save(ut)?;
    Ok(())
}

fn megjegyzett_cel(k: &Kornyezet) -> Option<String> {
    beallitas_tar::ertek(&k.gyorstar, KULCS_UTOLSO_CEL)
        .map(|tarolt| beallitas_tar::utvonal_dekodol(&tarolt))
}

impl Kornyezet {
    pub(in crate::felulet) fn uj() -> Result<Self, Box<dyn std::error::Error>> {
        Self::felepitve(|gyoker| {
            let forras = gyoker.join("Nyári képek");
            kep(&forras.join("a.jpg"))?;
            fs::write(forras.join(".picasa.ini"), INI)?;
            kep(&forras.join("Al").join("c.jpg"))?;
            kep(&gyoker.join("Cél mappa").join("z.jpg"))?;
            kep(&gyoker.join("Évek").join("2024").join("x.jpg"))?;
            Ok(crate::athelyezes::tesztek::datumozas_utvonal_szerint(
                gyoker,
            )?)
        })
    }

    /// A környezet a hívó által felépített képtárral.
    pub(in crate::felulet) fn felepitve(
        keptar: impl FnOnce(&Path) -> Eredmeny,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let alap = TesztMappa::uj("mappa-ui")?;
        let gyoker = alap.0.join("képek");
        keptar(&gyoker)?;
        let gyorstar = alap.0.join("gyorstar");
        fs::create_dir_all(&gyorstar)?;
        let mut p = Proba::uj_szerkesztovel(680, Some(BeallitasIro::indit(gyorstar.clone())))?;
        p.kezelo.gyorstar = Some(gyorstar.clone());
        p.kezelo.gyoker = gyoker.clone();
        let mappak = pr_scan::fa_beolvas_kizarasokkal(&gyoker, &[]);
        let regi = p.kezelo.teljes_konyvtar();
        let valtozasok = pr_scan::kulonbseg(&regi, &mappak);
        p.kezelo.valtozasok_erkeztek(&p.app, valtozasok, mappak);
        p.kezelo.utem(&p.app);
        let hivasok: Hivasok = Arc::default();
        let valasz: Arc<Mutex<Option<PathBuf>>> = Arc::default();
        let (jegyzet, ertek) = (Arc::clone(&hivasok), Arc::clone(&valasz));
        p.kezelo.athelyezes.mappa_valaszto = Some(Arc::new(move |kiindulo: &str, cim: &str| {
            jegyzet.lock().map_err(|_| "mérgezett zár")?.push((
                kiindulo.to_owned(),
                cim.to_owned(),
                std::thread::current().id(),
            ));
            Ok(ertek.lock().map_err(|_| "mérgezett zár")?.clone())
        }));
        p.menut_rajzol();
        let sorszam = p
            .app
            .global::<MenuAllapot>()
            .get_cimek()
            .iter()
            .position(|cim| cim.azonosito == "menuFolder")
            .ok_or("nincs Mappa menü")?;
        let cim = p
            .menupontok
            .borrow()
            .iter()
            .find(|(panel, sor, ..)| *panel == -1 && *sor == sorszam as i32)
            .map(|(_, _, x, y, sz, m)| (x + sz / 2.0, y + m / 2.0))
            .ok_or("a Mappa menü címe nem rajzolódott ki")?;
        Ok(Self {
            p,
            gyoker,
            gyorstar,
            hivasok,
            valasz,
            cim,
            _alap: alap,
        })
    }

    /// Valódi kattintás a menüsor Mappa címére.
    pub(in crate::felulet) fn mappa_menu(&mut self) {
        crate::menusor_felulet::frissits(&self.p.app);
        let panel = self
            .p
            .app
            .global::<MenuAllapot>()
            .get_cimek()
            .iter()
            .find(|cim| cim.azonosito == "menuFolder")
            .map(|cim| cim.panel);
        self.p
            .menupontok
            .borrow_mut()
            .retain(|m| m.0 == -1 || Some(m.0) == panel);
        self.p.menut_rajzol();
        let sorszam = self
            .p
            .app
            .global::<MenuAllapot>()
            .get_cimek()
            .iter()
            .position(|cim| cim.azonosito == "menuFolder");
        if let Some(hely) = sorszam.and_then(|sor| {
            self.p
                .menupontok
                .borrow()
                .iter()
                .find(|(panel, sor_index, ..)| *panel == -1 && *sor_index == sor as i32)
                .map(|(_, _, x, y, sz, m)| (x + sz / 2.0, y + m / 2.0))
        }) {
            self.cim = hely;
        }
        self.p.kattint(self.cim.0, self.cim.1, &[]);
        self.p.menut_rajzol();
    }

    pub(in crate::felulet) fn menusor_athelyezes(&mut self) -> Eredmeny {
        self.mappa_menu();
        self.nyitott_tetel("menuFolderMove")
    }

    pub(in crate::felulet) fn mappa(&self, nev: &str) -> PathBuf {
        self.gyoker.join(nev)
    }

    pub(in crate::felulet) fn valaszt(&self, cel: &Path) -> Eredmeny {
        *self.valasz.lock().map_err(|_| "mérgezett zár")? = Some(cel.to_path_buf());
        Ok(())
    }

    pub(in crate::felulet) fn hivasok(&self) -> Vec<(String, String, ThreadId)> {
        self.hivasok.lock().map(|h| h.clone()).unwrap_or_default()
    }

    /// Az ütemeket futtatja, amíg a feltétel teljesül (legfeljebb 5 mp).
    pub(in crate::felulet) fn var(&mut self, mit: &str, kesz: impl Fn(&Self) -> bool) -> Eredmeny {
        for _ in 0..500 {
            // a törlés a Slint időzítőjén át jelez
            slint::platform::update_timers_and_animations();
            self.p.kezelo.utem(&self.p.app);
            if kesz(self) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Err(format!("nem állt elő: {mit}").into())
    }

    pub(in crate::felulet) fn lap(&self) -> AthelyezesLap {
        self.p.app.global::<AthelyezesAllapot>().get_lap()
    }

    pub(in crate::felulet) fn hibaszoveg(&self) -> String {
        self.p
            .app
            .global::<AthelyezesAllapot>()
            .get_szoveg()
            .to_string()
    }

    /// Az oldalsáv adott útvonalú sorának sorszáma.
    pub(in crate::felulet) fn sor(&self, ut: &Path) -> Result<usize, Box<dyn std::error::Error>> {
        let sorok = self.p.app.get_mappak();
        sorok
            .iter()
            .position(|sor| !sor.ut.is_empty() && Path::new(sor.ut.as_str()) == ut)
            .ok_or_else(|| {
                let utak: Vec<_> = sorok.iter().map(|sor| sor.ut).collect();
                format!("nincs {} sor az oldalsávon: {utak:?}", ut.display()).into()
            })
    }

    pub(in crate::felulet) fn bal_kattintas_a_soron(&mut self, ut: &Path) -> Eredmeny {
        let y = self.sor_kozepe(ut)?;
        self.p.kattint(80.0, y, &[]);
        self.p.kezelo.utem(&self.p.app);
        Ok(())
    }

    /// Fanézetre vált, és kinyitja a mappa őseit.
    fn fanezet(&mut self, mappa: &Path) {
        self.p
            .app
            .invoke_nezet_menu_valasztva("menuViewTreeView".into());
        self.p.kezelo.utem(&self.p.app);
        let mut oldalsav = self.p.kezelo.oldalsav_kezelo.borrow_mut();
        oldalsav.modell.reveal_path_belso(&mappa.to_string_lossy());
        oldalsav.szinkronizal(&self.p.app);
    }

    fn sor_kozepe(&mut self, ut: &Path) -> Result<f32, Box<dyn std::error::Error>> {
        self.p.menut_rajzol();
        let sor = self.sor(ut)?;
        Ok(self.p.app.get_mappafejlec_y() + 33.0 + 22.0 * sor as f32)
    }

    pub(in crate::felulet) fn jobb_kattintas_a_soron(&mut self, ut: &Path) -> Eredmeny {
        let y = self.sor_kozepe(ut)?;
        self.p.menupontok.borrow_mut().retain(|m| m.0 == -1);
        let hely = LogicalPosition::new(80.0, y);
        let ablak = self.p.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position: hely,
            button: PointerEventButton::Right,
        });
        ablak.dispatch_event(WindowEvent::PointerReleased {
            position: hely,
            button: PointerEventButton::Right,
        });
        self.p.kezelo.utem(&self.p.app);
        self.p.menut_rajzol();
        Ok(())
    }

    /// A nyitott menük tétele: (panel, sor, szürke).
    fn tetel(&self, azonosito: &str) -> Result<(usize, usize, bool), Box<dyn std::error::Error>> {
        let panelek = self.p.app.global::<MenuAllapot>().get_panelek();
        let talalat = panelek.iter().enumerate().find_map(|(panel, adat)| {
            adat.tetelek
                .iter()
                .enumerate()
                .find(|(_, tetel)| tetel.azonosito == azonosito)
                .map(|(sor, tetel)| (panel, sor, tetel.tiltott))
        });
        talalat.ok_or_else(|| format!("nincs {azonosito} a menükben").into())
    }

    /// Valódi kattintás a nyitott menü tételére.
    pub(in crate::felulet) fn nyitott_tetel(&mut self, azonosito: &str) -> Eredmeny {
        let (panel, sor, tiltott) = self.tetel(azonosito)?;
        if tiltott {
            return Err(format!("a menü {azonosito} tétele szürke").into());
        }
        let (x, y, szelesseg, magassag) = self
            .p
            .menupontok
            .borrow()
            .iter()
            .find(|(p, s, ..)| *p == panel as i32 && *s == sor as i32)
            .map(|(_, _, x, y, sz, m)| (*x, *y, *sz, *m))
            .ok_or_else(|| format!("nem rajzolódott ki a(z) {azonosito} menüpont"))?;
        self.p.kattint(x + szelesseg / 2.0, y + magassag / 2.0, &[]);
        Ok(())
    }

    pub(in crate::felulet) fn fotok(&self) -> Vec<PathBuf> {
        let allapot = self.p.kezelo.allapot.borrow();
        allapot.fotok.iter().map(|foto| foto.ut.clone()).collect()
    }
}

#[test]
fn a_mappa_menu_athelyezese_a_lemezt_es_a_program_allapotat_is_atviszi() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Cél mappa");
    let uj = cel.join("Nyári képek");
    k.bal_kattintas_a_soron(&forras)?;
    // az elkészült bélyegkép a régi útvonal kulcsán
    let adat = fs::metadata(forras.join("a.jpg"))?;
    let ido = pr_scan::modositasi_ido_ns(&adat);
    let kulcs = |ut: &Path| belyegkep::gyorstar_ut(&k.gyorstar, ut, adat.len(), ido);
    let (regi_belyeg, uj_belyeg) = (kulcs(&forras.join("a.jpg")), kulcs(&uj.join("a.jpg")));
    fs::create_dir_all(regi_belyeg.parent().ok_or("nincs szülő")?)?;
    fs::write(&regi_belyeg, b"belyegkep")?;
    // a 256-os szint fájlja is a régi kulcson áll, az áthelyezés viszi át
    let regi_nagy = pr_thumbs::szintek::nagy_szint_utja(&regi_belyeg);
    let uj_nagy = pr_thumbs::szintek::nagy_szint_utja(&uj_belyeg);
    fs::create_dir_all(regi_nagy.parent().ok_or("nincs szülő")?)?;
    fs::write(&regi_nagy, b"nagy belyegkep")?;
    // a szerkesztett bélyegkép kulcsa eltér, a nagy szintje is átkerül
    let szerkesztett_ini = b"[a.jpg]\r\nstar=yes\r\nfilters=sepia=1;\r\n";
    fs::write(forras.join(".picasa.ini"), szerkesztett_ini)?;
    let gyorstar = k.gyorstar.clone();
    let szerk_kulcs = |ut: &Path| {
        let foto = crate::munkasok::Foto {
            ut: ut.to_path_buf(),
            meret: adat.len(),
            mtime_ns: ido,
        };
        let szerkesztes = crate::belyeg_szerkesztes::Szerkesztesek::uj().olvas(ut);
        crate::belyeg_szerkesztes::gyorstar_ut(&foto, &gyorstar, &szerkesztes)
    };
    let regi_szerk = szerk_kulcs(&forras.join("a.jpg"));
    assert_ne!(regi_szerk, regi_belyeg, "a szerkesztett kulcs nem tér el");
    let regi_szerk_nagy = pr_thumbs::szintek::nagy_szint_utja(&regi_szerk);
    fs::write(&regi_szerk, b"szerkesztett belyegkep")?;
    fs::create_dir_all(regi_szerk_nagy.parent().ok_or("nincs szülő")?)?;
    fs::write(&regi_szerk_nagy, b"szerkesztett nagy belyegkep")?;
    k.valaszt(&cel)?;

    k.menusor_athelyezes()?;
    let sor = uj.to_string_lossy().into_owned();
    k.var("a mappa az új helyén", |k| {
        k.p.aktiv_mappa_ut().as_deref() == Some(sor.as_str())
    })?;

    assert!(!forras.exists(), "a forrás nem maradhat");
    assert_eq!(fs::read(uj.join(".picasa.ini"))?, szerkesztett_ini);
    assert!(uj.join("Al").join("c.jpg").is_file());
    let fotok = k.fotok();
    assert!(fotok.contains(&uj.join("a.jpg")), "{fotok:?}");
    assert!(!fotok.iter().any(|ut| ut.starts_with(&forras)), "{fotok:?}");
    assert!(k.sor(&forras).is_err(), "a régi sor eltűnt");
    assert_eq!(fs::read(&uj_belyeg)?, b"belyegkep");
    assert!(!regi_belyeg.exists());
    assert_eq!(fs::read(&uj_nagy)?, b"nagy belyegkep");
    assert!(!regi_nagy.exists(), "a nagy szint a régi kulcson maradt");
    // az új kulcs csak az áthelyezett ini-vel együtt olvasható ki
    let uj_szerk = szerk_kulcs(&uj.join("a.jpg"));
    let uj_szerk_nagy = pr_thumbs::szintek::nagy_szint_utja(&uj_szerk);
    assert_ne!(uj_szerk, uj_belyeg, "az új szerkesztett kulcs nem tér el");
    assert_eq!(fs::read(&uj_szerk)?, b"szerkesztett belyegkep");
    assert!(!regi_szerk.exists(), "a szerkesztett a régi kulcson maradt");
    assert_eq!(fs::read(&uj_szerk_nagy)?, b"szerkesztett nagy belyegkep");
    assert!(!regi_szerk_nagy.exists(), "a szerkesztett nagy maradt");
    assert_eq!(k.lap(), AthelyezesLap::Nincs);
    let hivasok = k.hivasok();
    assert_eq!(hivasok.len(), 1);
    assert_eq!(hivasok[0].0, forras.to_string_lossy());
    assert_eq!(hivasok[0].1, "Mappa tallózása");
    assert_ne!(hivasok[0].2, std::thread::current().id());
    let cel_szoveg = cel.to_string_lossy().into_owned();
    k.var("a megjegyzett cél", |k| {
        megjegyzett_cel(k).as_deref() == Some(cel_szoveg.as_str())
    })
}

#[test]
fn az_athelyezett_mappa_az_indexbeli_datumaval_marad_az_oldalsavon() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Cél mappa");
    // az index a fájlidőnél régebbi felvételi évet ismer
    let sorok = crate::oldalsav::rendezesi_sorok_mappakbol(&k.p.kezelo.teljes_konyvtar())
        .into_iter()
        .map(|sor| MappaRendezesiSor {
            datum: if Path::new(&sor.ut) == forras {
                Some("2003-07-15".to_owned())
            } else {
                sor.datum.clone()
            },
            ..sor
        })
        .collect();
    k.p.kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .alkalmaz_nezet_adat(&k.p.app, sorok);
    let ev_sor = |k: &Kornyezet| {
        let sorok = k.p.app.get_mappak();
        let hely = sorok
            .iter()
            .position(|sor| sor.fajta == "year" && sor.nev.contains("2003"))?;
        sorok
            .row_data(hely + 1)
            .map(|sor| PathBuf::from(sor.ut.as_str()))
    };
    assert_eq!(ev_sor(&k), Some(forras.clone()));
    k.valaszt(&cel)?;

    k.jobb_kattintas_a_soron(&forras)?;
    k.nyitott_tetel("folderMenuMoveFolder")?;
    let uj = cel.join("Nyári képek");
    k.var("az áthelyezett sor", |k| k.sor(&uj).is_ok())?;

    assert_eq!(ev_sor(&k), Some(uj));
    Ok(())
}

#[test]
fn a_nyitott_valaszto_alatti_kilepes_nem_var_es_a_mappa_a_helyen_marad() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Cél mappa");
    let (nyitva_ki, nyitva) = std::sync::mpsc::channel();
    let (valasz_ki, valasz) = std::sync::mpsc::channel::<PathBuf>();
    let (vege_ki, vege) = std::sync::mpsc::channel::<()>();
    let (valasz, vege_ki) = (Mutex::new(valasz), Mutex::new(Some(vege_ki)));
    k.p.kezelo.athelyezes.mappa_valaszto = Some(Arc::new(move |_: &str, _: &str| {
        nyitva_ki.send(()).map_err(|hiba| hiba.to_string())?;
        let cel = valasz
            .lock()
            .map_err(|_| "mérgezett zár")?
            .recv()
            .map_err(|hiba| hiba.to_string())?;
        drop(vege_ki.lock().map_err(|_| "mérgezett zár")?.take());
        Ok(Some(cel))
    }));
    k.jobb_kattintas_a_soron(&forras)?;
    k.nyitott_tetel("folderMenuMoveFolder")?;
    nyitva.recv_timeout(Duration::from_secs(5))?;

    // a kezelő eldobása a kilépés: a választóra várva itt örökre megállna
    let kezelo = std::mem::take(&mut k.p.kezelo.athelyezes);
    drop(kezelo);
    valasz_ki.send(cel.clone())?;
    // a szál a választó után már csak a küldésig jut
    let _ = vege.recv_timeout(Duration::from_secs(5));
    std::thread::sleep(Duration::from_millis(500));

    assert!(
        forras.join("a.jpg").is_file(),
        "a mappa kilépés után átkerült"
    );
    assert!(!cel.join("Nyári képek").exists());
    Ok(())
}

#[test]
fn az_athelyezes_kozbeni_kilepes_utan_az_index_is_az_uj_utat_ismeri() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Cél mappa");
    let uj = cel.join("Nyári képek");
    let index_ut = k.gyorstar.join(crate::munkasok::INDEX_FAJL);
    let mappak = pr_scan::fa_beolvas_kizarasokkal(&k.gyoker, &[]);
    let mut index = pr_index::Index::megnyit(&index_ut)?;
    index.frissit(&mappak)?;
    index.olvasatlanra_allit(&forras)?;
    drop(index);
    k.valaszt(&cel)?;
    k.jobb_kattintas_a_soron(&forras)?;
    k.nyitott_tetel("folderMenuMoveFolder")?;
    let hatarido = std::time::Instant::now() + Duration::from_secs(10);
    while !uj.join("a.jpg").is_file() {
        assert!(std::time::Instant::now() < hatarido, "nem indult el");
        std::thread::sleep(Duration::from_millis(5));
    }

    // a kezelő eldobása a kilépés: a kész áthelyezés üzenetét a felület már nem veszi át
    drop(std::mem::take(&mut k.p.kezelo.athelyezes));

    let index = pr_index::Index::megnyit(&index_ut)?;
    assert!(index.kepek(&forras)?.is_empty());
    let utak: Vec<PathBuf> = index.kepek(&uj)?.into_iter().map(|sor| sor.ut).collect();
    assert_eq!(utak, [uj.join("a.jpg")]);
    // a csak az indexben élő jelző a mappával megy, nem újként kerül be
    assert!(index.olvasatlan_mappak()?.contains(&uj));
    Ok(())
}

#[test]
fn a_mappasor_helyi_menuje_a_jobb_kattintott_mappat_viszi_a_megjegyzett_celrol() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Cél mappa");
    fs::write(
        k.gyorstar.join(beallitas_tar::BEALLITAS_FAJL),
        format!("{KULCS_UTOLSO_CEL}={}\n", cel.display()),
    )?;
    k.valaszt(&cel)?;

    k.jobb_kattintas_a_soron(&forras)?;
    k.nyitott_tetel("folderMenuMoveFolder")?;
    let uj = cel.join("Nyári képek");
    k.var("az áthelyezett sor", |k| k.sor(&uj).is_ok())?;

    assert!(!forras.exists());
    assert_eq!(fs::read(uj.join(".picasa.ini"))?, INI);
    assert_eq!(k.hivasok()[0].0, cel.to_string_lossy());
    Ok(())
}

#[test]
fn a_mappafa_helyi_menuje_a_koztes_mappat_is_athelyezi() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Évek");
    let cel = k.mappa("Cél mappa");
    k.fanezet(&forras);
    k.valaszt(&cel)?;

    k.jobb_kattintas_a_soron(&forras)?;
    k.nyitott_tetel("hierMenuMoveFolder")?;
    let uj = cel.join("Évek").join("2024").join("x.jpg");
    k.var("az áthelyezett kép", |k| k.fotok().contains(&uj))?;

    assert!(!forras.exists());
    assert!(uj.is_file());
    Ok(())
}

#[test]
fn foglalt_nevnel_a_picasapy_hibaszovege_jon_es_a_forras_ep() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Cél mappa");
    fs::create_dir_all(cel.join("Nyári képek"))?;
    k.bal_kattintas_a_soron(&forras)?;
    k.valaszt(&cel)?;

    k.menusor_athelyezes()?;
    k.var("a hibaablak", |k| k.lap() == AthelyezesLap::Hiba)?;

    assert_eq!(
        k.hibaszoveg(),
        "Ilyen nevű mappa már létezik a célmappában."
    );
    assert_eq!(fs::read(forras.join(".picasa.ini"))?, INI);
    assert!(forras.join("a.jpg").is_file());
    assert!(k.fotok().contains(&forras.join("a.jpg")));
    // az elfogadott cél hiba után is megmarad
    let cel_szoveg = cel.to_string_lossy().into_owned();
    k.var("a megjegyzett cél", |k| {
        megjegyzett_cel(k).as_deref() == Some(cel_szoveg.as_str())
    })
}

#[test]
fn a_visszavont_valaszto_es_az_onmagara_valasztas_nem_mozgat() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    k.bal_kattintas_a_soron(&forras)?;

    for valasz in [None, Some(forras.clone())] {
        *k.valasz.lock().map_err(|_| "mérgezett zár")? = valasz;
        let elotte = k.hivasok().len();
        k.menusor_athelyezes()?;
        k.var("a választó", |k| k.hivasok().len() > elotte)?;
        // csak a háttérszál lezárulta után biztos, hogy nem jön hibaablak
        k.var("a háttérszál vége", |k| {
            matches!(k.p.kezelo.athelyezes.szakasz, Szakasz::Nyugalom)
        })?;
        assert_eq!(k.lap(), AthelyezesLap::Nincs);
        assert!(forras.join("a.jpg").is_file());
    }
    assert_eq!(k.hivasok().len(), 2);
    Ok(())
}

/// Az áthelyezés közben megnyitott kép nézője: a futás után nyitva van-e.
fn kozben_megnyitott_nezo(kep: &str) -> Result<bool, Box<dyn std::error::Error>> {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Cél mappa");
    k.bal_kattintas_a_soron(&forras)?;
    k.valaszt(&cel)?;
    // a mappaválasztó erre a zárra vár, így a mozgatás biztosan a kép megnyitása után indul el
    let valasz = Arc::clone(&k.valasz);
    let zar = valasz.lock().map_err(|_| "mérgezett zár")?;
    k.menusor_athelyezes()?;

    let nezett = kep
        .split('/')
        .fold(k.gyoker.clone(), |ut, resz| ut.join(resz));
    let id = k.fotok().iter().position(|ut| *ut == nezett);
    let id = id.ok_or("nincs kép")?;
    k.p.app.invoke_kep_megnyitva(i32::try_from(id)?);
    assert!(k.p.app.get_nezo_nyitva());
    drop(zar);
    let uj = cel.join("Nyári képek").join("a.jpg");
    k.var("az áthelyezett kép", |k| k.fotok().contains(&uj))?;
    Ok(k.p.app.get_nezo_nyitva())
}

#[test]
fn a_kozben_megnyitott_masik_kep_nezoje_nyitva_marad() -> Eredmeny {
    assert!(kozben_megnyitott_nezo("Évek/2024/x.jpg")?);
    Ok(())
}

#[test]
fn a_kozben_megnyitott_athelyezett_kep_nezoje_becsukodik() -> Eredmeny {
    assert!(!kozben_megnyitott_nezo("Nyári képek/a.jpg")?);
    Ok(())
}

#[test]
fn vedett_mappan_mindharom_menupont_szurke() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let evek = k.mappa("Évek");
    vedett::feluleti_beallit(Vedett::uj(None, vec![forras.clone(), evek.clone()]));
    k.bal_kattintas_a_soron(&forras)?;

    k.mappa_menu();
    assert!(k.tetel("menuFolderMove")?.2, "a menüsor tétele szürke");
    k.p.app.global::<MenuAllapot>().invoke_zarj();
    k.jobb_kattintas_a_soron(&forras)?;
    assert!(k.tetel("folderMenuMoveFolder")?.2, "a helyi tétel szürke");
    k.p.app.global::<MenuAllapot>().invoke_zarj();
    k.fanezet(&evek);
    k.jobb_kattintas_a_soron(&evek)?;
    assert!(k.tetel("hierMenuMoveFolder")?.2, "a fa tétele szürke");
    assert!(k.hivasok().is_empty());
    Ok(())
}

#[test]
fn a_figyelt_es_a_kizart_mappak_listaja_koveti_az_athelyezest() -> Eredmeny {
    let alap = TesztMappa::uj("mappa-listak")?;
    let gyorstar = alap.0.join("gyorstar");
    fs::create_dir_all(&gyorstar)?;
    let gyoker = alap.0.join("képek");
    let regi = alap.0.join("figyelt");
    let belul = gyoker.join("figyelt");
    let kivul = alap.0.join("máshol").join("figyelt");
    let szoveg = |ut: &Path| ut.to_string_lossy().into_owned();
    fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[szoveg(&gyoker), szoveg(&regi)]),
    )?;
    fs::write(
        gyorstar.join(beallitas_tar::SCANLIST_FAJL),
        pr_scan::scanlist::write_scan_list(&[], &[szoveg(&regi.join("titkos"))], &[]),
    )?;

    crate::munkasok::figyelt_gyokerek::sirko_felvetele(&gyorstar, &szoveg(&regi.join("kivett")))?;

    // a figyelt mappa maga mozdul: a listában követi, tehát a képtáron belül marad
    assert!(!listakat_atir(&gyorstar, &gyoker, &regi, &belul).0);
    let figyelt =
        pr_scan::watched::read_watched_folders(&fs::read(gyorstar.join("watchedfolders.txt"))?)?;
    assert_eq!(figyelt, [szoveg(&gyoker), szoveg(&belul)]);
    let lista = beallitas_tar::scanlista_beolvas(&gyorstar);
    assert_eq!(lista.excluded, [szoveg(&belul.join("titkos"))]);
    assert_eq!(
        crate::munkasok::figyelt_gyokerek::sirkovek(&gyorstar),
        [szoveg(&belul.join("kivett"))],
        "a kivett almappa az új helyén sem tér vissza (#1083)"
    );
    // nem figyelt mappa a képtáron kívülre
    let albumom = gyoker.join("album");
    assert!(listakat_atir(&gyorstar, &gyoker, &albumom, &kivul).0);
    Ok(())
}

/// A menütétel sora a PicaRust rajzából és a PicasaPy képéből, összevetve. A visszaadott érték
/// az eltérő és az összes képpont.
fn menutetel_meres(
    k: &mut Kornyezet,
    azonosito: &str,
    nev: &str,
) -> Result<(usize, usize), Box<dyn std::error::Error>> {
    let (panel, sor, _) = k.tetel(azonosito)?;
    let (x, y, tetel_szeles) =
        k.p.menupontok
            .borrow()
            .iter()
            .find(|(p, s, ..)| *p == panel as i32 && *s == sor as i32)
            .map(|(_, _, x, y, sz, _)| (*x as u32, *y as u32, *sz as u32))
            .ok_or_else(|| format!("nem rajzolódott ki a(z) {azonosito} menüpont"))?;
    let mut puffer = vec![Rgb8Pixel::default(); 1000 * 680];
    k.p.ablak.request_redraw();
    k.p.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    let referencia = crate::kepernyokep::picasapy_referencia_fajl(&format!(
        "picasapy-mappa-athelyezes/{nev}.png"
    ))?;
    let picasapy = image::open(referencia)?.into_rgb8();
    let szelesseg = picasapy.width().min(tetel_szeles);
    let picarust = RgbImage::from_fn(szelesseg, 29, |kx, ky| {
        let pont = puffer[((y + ky) * 1000 + x + kx) as usize];
        image::Rgb([pont.r, pont.g, pont.b])
    });
    let picasapy = image::imageops::crop_imm(&picasapy, 0, 0, szelesseg, 29).to_image();
    let (pr_ut, py_ut) = (
        k.gyorstar.join(format!("{nev}-picarust.png")),
        k.gyorstar.join(format!("{nev}-picasapy.png")),
    );
    picarust.save(&pr_ut)?;
    picasapy.save(&py_ut)?;
    let elteres = crate::kepernyokep::png_osszevetese(&pr_ut, &py_ut, 64)?;
    let jelentes = format!(
        "FELULETHUSEG: {nev} terulet={x},{y},{szelesseg}x29 kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout().write_all(jelentes.as_bytes())?;
    k.p.app.global::<MenuAllapot>().invoke_zarj();
    Ok((elteres.eltero_pixel, elteres.osszes_pixel))
}

#[test]
fn a_menutetel_kepe_elo_es_szurke_allapotban_is_egyezik_a_picasapyval() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    k.bal_kattintas_a_soron(&forras)?;

    k.mappa_menu();
    let mut meresek = vec![menutetel_meres(&mut k, "menuFolderMove", "mappa-menu-elo")?];
    k.jobb_kattintas_a_soron(&forras)?;
    meresek.push(menutetel_meres(
        &mut k,
        "folderMenuMoveFolder",
        "helyi-menu-elo",
    )?);

    vedett::feluleti_beallit(Vedett::uj(None, vec![forras.clone()]));
    k.mappa_menu();
    meresek.push(menutetel_meres(
        &mut k,
        "menuFolderMove",
        "mappa-menu-szurke",
    )?);
    k.jobb_kattintas_a_soron(&forras)?;
    meresek.push(menutetel_meres(
        &mut k,
        "folderMenuMoveFolder",
        "helyi-menu-szurke",
    )?);
    for (eltero, osszes) in &meresek {
        assert!(
            eltero * 100 <= osszes * 5,
            "5% fölötti eltérés: {meresek:?}"
        );
    }
    Ok(())
}

#[test]
fn az_eltunt_megjegyzett_cel_utan_a_forras_a_kezdohely() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Cél mappa");
    let eltunt = k.gyoker.join("Eltűnt cél");
    fs::write(
        k.gyorstar.join(beallitas_tar::BEALLITAS_FAJL),
        format!("{KULCS_UTOLSO_CEL}={}\n", eltunt.display()),
    )?;
    k.bal_kattintas_a_soron(&forras)?;
    k.valaszt(&cel)?;

    k.menusor_athelyezes()?;
    let uj = cel.join("Nyári képek");
    k.var("az áthelyezett sor", |k| k.sor(&uj).is_ok())?;

    // az eltűnt megjegyzett cél helyett a forrás volt a választó kezdőhelye
    assert_eq!(k.hivasok()[0].0, forras.to_string_lossy());
    assert!(!forras.exists());
    Ok(())
}

#[test]
fn a_visszavonas_nem_jegyez_meg_az_onmagara_valasztas_megjegyez() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    k.bal_kattintas_a_soron(&forras)?;

    k.menusor_athelyezes()?;
    k.var("a háttérszál vége", |k| {
        matches!(k.p.kezelo.athelyezes.szakasz, Szakasz::Nyugalom)
    })?;
    assert_eq!(megjegyzett_cel(&k), None, "a visszavonás nem jegyez meg");

    k.valaszt(&forras)?;
    k.menusor_athelyezes()?;
    let forras_szoveg = forras.to_string_lossy().into_owned();
    k.var("a megjegyzett cél", |k| {
        megjegyzett_cel(k).as_deref() == Some(forras_szoveg.as_str())
    })?;
    k.var("a háttérszál vége", |k| {
        matches!(k.p.kezelo.athelyezes.szakasz, Szakasz::Nyugalom)
    })?;
    assert_eq!(k.lap(), AthelyezesLap::Nincs);
    assert!(forras.join("a.jpg").is_file());
    Ok(())
}
