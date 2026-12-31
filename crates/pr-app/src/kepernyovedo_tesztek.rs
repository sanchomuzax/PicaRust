use super::forrasok::*;
use super::*;
use crate::felulet::racs_tesztek::Proba;
use crate::felulet_generalt::{DiavetitesAllapot, KepernyovedoFokusz};
use crate::megnyitas_ezzel_felulet::probamappa::Probamappa;
use crate::munkasok::{Foto, Mappa, INDEX_FAJL};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{LogicalPosition, SharedString};
use std::path::Path;
use std::time::Instant;

#[path = "kepernyovedo_kep_tesztek.rs"]
mod kep;
#[path = "kepernyovedo_vetites_tesztek.rs"]
mod vetites_tesztek;

fn lep(proba: &mut Proba) {
    proba.menut_rajzol();
    proba.kezelo.utem(&proba.app);
    proba.menut_rajzol();
}
fn bal(proba: &mut Proba, pont: (f32, f32)) {
    proba.kattint(pont.0, pont.1, &[]);
    lep(proba);
}
fn gomb(proba: &mut Proba, billentyu: Key) {
    proba.billentyu(billentyu);
    lep(proba);
}
fn gepel(proba: &mut Proba, szoveg: &str) {
    for lenyomva in [true, false] {
        let text = SharedString::from(szoveg);
        proba.app.window().dispatch_event(if lenyomva {
            WindowEvent::KeyPressed { text }
        } else {
            WindowEvent::KeyReleased { text }
        });
    }
    lep(proba);
}
fn huz(proba: &mut Proba, honnan: (f32, f32), hova: (f32, f32)) {
    let hely = |pont: (f32, f32)| LogicalPosition::new(pont.0, pont.1);
    let button = PointerEventButton::Left;
    for esemeny in [
        WindowEvent::PointerMoved {
            position: hely(honnan),
        },
        WindowEvent::PointerPressed {
            position: hely(honnan),
            button,
        },
        WindowEvent::PointerMoved {
            position: hely(hova),
        },
        WindowEvent::PointerReleased {
            position: hely(hova),
            button,
        },
    ] {
        proba.app.window().dispatch_event(esemeny);
        lep(proba);
    }
}

/// Valódi kis kép, hogy az index és a vetítő is olvashassa.
fn kepfajl(ut: &Path, szin: [u8; 3]) -> Result<(), String> {
    image::RgbImage::from_pixel(48, 32, image::Rgb(szin))
        .save(ut)
        .map_err(|hiba| hiba.to_string())
}

/// A `kepek` gyökér mappái a valódi olvasóval indexelve, egy elérhetetlen mappával.
fn indexel(gyoker: &Path, gyorstar: &Path, elerhetetlen: &Path) -> Result<(), String> {
    let mut mappak = pr_scan::fa_beolvas_kizarasokkal(gyoker, &[]);
    mappak.push(Mappa {
        fotok: vec![Foto {
            ut: elerhetetlen.join("a.jpg"),
            meret: 1,
            mtime_ns: 0,
        }],
        ut: elerhetetlen.to_path_buf(),
        nev: "offline".to_owned(),
    });
    let mut index =
        pr_index::Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&mappak)
        .map(|_| ())
        .map_err(|hiba| hiba.to_string())
}

struct Kornyezet {
    proba: Proba,
    tar: Probamappa,
    gyorstar: PathBuf,
    iro: Rc<BeallitasIro>,
    elso_kulcs: String,
    masodik_kulcs: String,
}
impl Kornyezet {
    fn uj(kezdeti: &str) -> Result<Self, String> {
        Self::felepit(kezdeti, false, &|_| Ok(()))
    }
    /// `elokeszit` az indexelés előtt módosítja a képmappát.
    fn felepit(
        kezdeti: &str,
        gyoker_maga: bool,
        elokeszit: &dyn Fn(&Path) -> Result<(), String>,
    ) -> Result<Self, String> {
        let tar = Probamappa::uj("996-kepernyovedo")?;
        let gyorstar = tar.ut().join("adat");
        std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
        std::fs::write(gyorstar.join(beallitas_tar::BEALLITAS_FAJL), kezdeti)
            .map_err(|hiba| hiba.to_string())?;
        // két elérhető mappa a figyelt gyökér alatt, egy offline az indexben
        let gyoker = tar.ut().join("kepek");
        for (nev, szin) in [("egy", [200, 40, 40]), ("ketto", [40, 160, 60])] {
            let ut = gyoker.join(nev);
            std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
            kepfajl(&ut.join("a.jpg"), szin)?;
        }
        elokeszit(&gyoker)?;
        let kulcs = |nev: &str| format!("folder:{}", gyoker.join(nev).to_string_lossy());
        let (elso_kulcs, masodik_kulcs) = (kulcs("egy"), kulcs("ketto"));
        indexel(&gyoker, &gyorstar, &tar.ut().join("offline"))?;
        let figyelt = if gyoker_maga {
            gyoker.join("egy")
        } else {
            gyoker.clone()
        };
        std::fs::write(
            gyorstar.join("watchedfolders.txt"),
            pr_scan::watched::write_watched_folders(&[figyelt.to_string_lossy().into_owned()]),
        )
        .map_err(|hiba| hiba.to_string())?;
        let proba = Proba::valodi(gyoker, gyorstar.clone())?;
        let iro = proba
            .kezelo
            .oldalsav_kezelo
            .borrow()
            .iro
            .clone()
            .ok_or("nincs beállításíró")?;
        let mut kornyezet = Self {
            proba,
            tar,
            gyorstar,
            iro,
            elso_kulcs,
            masodik_kulcs,
        };
        kornyezet.varj("nem töltődtek be a tárolt értékek", |_| betoltott_e())?;
        Ok(kornyezet)
    }
    fn varj(&mut self, uzenet: &str, feltetel: impl Fn(&Proba) -> bool) -> Result<(), String> {
        let hatarido = Instant::now() + Duration::from_secs(20);
        loop {
            lep(&mut self.proba);
            if feltetel(&self.proba) {
                return Ok(());
            }
            if Instant::now() > hatarido {
                return Err(uzenet.to_owned());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    fn allapot(&self) -> KepernyovedoAllapot<'_> {
        self.proba.app.global::<KepernyovedoAllapot>()
    }
    fn ertek(&self, kulcs: &str) -> Option<String> {
        self.iro.varj_hataridovel(Duration::from_secs(5));
        beallitas_tar::ertek(&self.gyorstar, kulcs)
    }
    fn mentett_forrasok(&self) -> Result<Vec<String>, String> {
        let ertek = self
            .ertek(KULCS_FORRASOK)
            .ok_or("a forráskulcs nem mentődött")?;
        Ok(lista_dekodol(&ertek))
    }
    /// Az Eszközök menüből nyit, és megvárja a forráslistát.
    fn nyit(&mut self) -> Result<(), String> {
        self.proba
            .menupont_kattintas("menuTools", "menuToolsScreensaver")?;
        self.varj("az ablak nem nyílt meg", |p| {
            let allapot = p.app.global::<KepernyovedoAllapot>();
            allapot.get_nyitva() && !allapot.get_betoltes()
        })
    }
    fn sor(&self, kulcs: &str) -> Result<usize, String> {
        self.allapot()
            .get_forrasok()
            .iter()
            .position(|sor| sor.kulcs.as_str() == kulcs)
            .ok_or_else(|| format!("nincs ilyen forrás: {kulcs}"))
    }
    fn jelolt(&self, kulcs: &str) -> bool {
        self.allapot()
            .get_forrasok()
            .iter()
            .any(|sor| sor.kulcs.as_str() == kulcs && sor.kivalasztva)
    }
    fn kulcsok(&self) -> Vec<String> {
        self.allapot()
            .get_forrasok()
            .iter()
            .map(|sor| sor.kulcs.to_string())
            .collect()
    }
    /// Az ablak vezérlőinek helye a `kepernyovedo.slint` elrendezése szerint.
    fn elrendezes(&self) -> Elrendezes {
        let allapot = self.allapot();
        let darab = allapot.get_forrasok().row_count() as f32;
        let ures = darab == 0.0 && !allapot.get_betoltes();
        let lista = (darab * 31.0 - 2.0).clamp(64.0, 176.0);
        let effekt = 72.0 + lista + if ures { 25.0 } else { 0.0 };
        let uzenet = match allapot.get_tetlen_uzenet_sorok() {
            0 => 0.0,
            sorok => sorok as f32 * 15.0 + 10.0,
        };
        let elonezet = effekt + 101.0 + 39.0 + uzenet;
        let magassag = elonezet + 31.0 + 37.0;
        Elrendezes {
            teteje: ((680.0 - magassag) / 2.0).floor(),
            magassag,
            effekt,
            elonezet,
        }
    }
    fn forras_pont(&self, kulcs: &str) -> Result<(f32, f32), String> {
        let sor = self.sor(kulcs)? as f32;
        Ok((269.0, self.elrendezes().teteje + 62.0 + sor * 31.0 + 14.0))
    }
    fn album_beallit(&mut self) {
        let fotok = vec![crate::albumlista::AlbumFotoAdat {
            ut: self.tar.ut().join("kepek").join("ketto").join("a.jpg"),
            modositva_ns: 1,
            felvetel_mp: None,
            kezi_datum_mp: None,
            csillagos: true,
            album_tokenek: vec!["a1".to_owned()],
            albumorder: None,
        }];
        let albumok = vec![crate::albumlista::AlbumDefinicio::uj(
            "a1",
            Some("Nyaralás"),
        )];
        let lista = crate::albumlista::osszeallit(
            &[crate::albumlista::AlbumMappaAdat { albumok, fotok }],
            1,
        );
        self.proba
            .kezelo
            .oldalsav_kezelo
            .borrow_mut()
            .albumok
            .alkalmaz(&self.proba.app, lista);
    }
}

struct Elrendezes {
    teteje: f32,
    magassag: f32,
    effekt: f32,
    elonezet: f32,
}
impl Elrendezes {
    fn hatas(&self) -> (f32, f32) {
        (554.0, self.teteje + self.effekt + 12.0)
    }
    fn hatas_tetel(&self, hely: f32) -> (f32, f32) {
        (554.0, self.teteje + self.effekt + 1.0 + hely * 29.0 + 14.0)
    }
    fn csuszka(&self, masodperc: f32) -> (f32, f32) {
        let x = 341.0 + 6.5 + (masodperc - 1.0) / 29.0 * 318.0;
        (x, self.teteje + self.effekt + 43.0)
    }
    fn felirat(&self) -> (f32, f32) {
        (310.0, self.teteje + self.effekt + 76.0)
    }
    fn elonezet(&self) -> (f32, f32) {
        (704.0, self.teteje + self.elonezet + 12.0)
    }
    fn ok(&self) -> (f32, f32) {
        (618.0, self.teteje + self.elonezet + 49.0)
    }
    fn megse(&self) -> (f32, f32) {
        (704.0, self.teteje + self.elonezet + 49.0)
    }
}

#[test]
fn a_lista_kodolasa_oda_vissza_ugyanaz() {
    let elemek = vec![
        "folder:/kepek;nyar% ".to_owned(),
        "folder:/kepek/tab\t".to_owned(),
        "folder:/kepek/nbsp\u{a0}".to_owned(),
        KIJELOLT_FORRAS.to_owned(),
    ];
    assert_eq!(lista_dekodol(lista_kodol(&elemek).trim_end()), elemek);
    assert!(lista_dekodol(&lista_kodol(&[])).is_empty());
    let tarolt = taroltbol(|_| None);
    assert_eq!(tarolt.hatas, "dissolve");
    assert_eq!(tarolt.masodperc, 3);
    assert!(tarolt.felirat);
    assert_eq!(tarolt.tetlen, 10);
    assert!(tarolt.forrasok.is_none());
    let hibas = taroltbol(|k| match k {
        KULCS_HATAS => Some("rossz".into()),
        KULCS_MASODPERC => Some("31".into()),
        _ => None,
    });
    assert_eq!((hibas.hatas.as_str(), hibas.masodperc), ("dissolve", 3));
}

#[test]
fn a_tetlen_sor_uzenete_a_picasapy_felismerese_szerinti() {
    let allapot = |linux: bool, parok: &[(&str, &str)], swayidle: bool| {
        tamogatas::tetlen_allapot(
            linux,
            &|nev| {
                parok
                    .iter()
                    .find(|(kulcs, _)| *kulcs == nev)
                    .map(|(_, ertek)| (*ertek).to_owned())
            },
            &|| swayidle,
        )
    };
    let windows = allapot(false, &[], true);
    assert_eq!(windows.sorok, 1);
    assert!(windows.uzenet.contains("csak Linuxon"));
    let gnome = allapot(
        true,
        &[
            ("XDG_CURRENT_DESKTOP", "GNOME"),
            ("WAYLAND_DISPLAY", "wayland-0"),
        ],
        true,
    );
    assert_eq!(gnome.sorok, 2);
    assert!(gnome
        .uzenet
        .starts_with("Ezen az asztali környezeten (GNOME)"));
    let x11 = allapot(true, &[("DISPLAY", ":0")], true);
    assert!(x11.uzenet.contains("(X11)"));
    let semmi = allapot(true, &[], true);
    assert!(semmi.uzenet.contains("(ismeretlen)"));
    let sway = [
        ("XDG_CURRENT_DESKTOP", "sway"),
        ("XDG_SESSION_TYPE", "wayland"),
    ];
    let csomag = allapot(true, &sway, false);
    assert_eq!(
        csomag.uzenet,
        "A beállításhoz telepítse a swayidle csomagot."
    );
    assert_eq!(allapot(true, &sway, true), tamogatas::Tetlen::default());
}

#[test]
fn az_ablak_az_eszkozok_menubol_nyilik_es_minden_valtozas_mentodik() -> Result<(), String> {
    let kezdeti = "screensaver/effect=dissolveblack\nscreensaver/seconds=5\n\
        screensaver/showCaptions=false\nscreensaver/idleMinutes=15\n";
    let mut k = Kornyezet::uj(kezdeti)?;
    k.nyit()?;
    let allapot = k.allapot();
    assert_eq!(allapot.get_hatas_index(), 2);
    assert_eq!(allapot.get_masodperc(), 5);
    assert!(!allapot.get_felirat());
    assert_eq!(allapot.get_tetlen_perc(), 15);
    let kulcsok = k.kulcsok();
    assert_eq!(kulcsok.len(), 2, "az offline mappa kimarad: {kulcsok:?}");
    assert!(
        k.jelolt(&k.elso_kulcs) && k.jelolt(&k.masodik_kulcs),
        "mentett választás nélkül a figyelt gyökér mappái jelöltek"
    );
    let pont = k.forras_pont(&k.masodik_kulcs)?;
    bal(&mut k.proba, pont);
    let pont = k.elrendezes().hatas();
    bal(&mut k.proba, pont);
    let pont = k.elrendezes().hatas_tetel(0.0);
    bal(&mut k.proba, pont);
    let pont = k.elrendezes().csuszka(10.0);
    bal(&mut k.proba, pont);
    let pont = k.elrendezes().felirat();
    bal(&mut k.proba, pont);
    assert_eq!(k.ertek(KULCS_HATAS).as_deref(), Some("cut"));
    assert_eq!(k.ertek(KULCS_MASODPERC).as_deref(), Some("10"));
    assert_eq!(k.ertek(KULCS_FELIRAT).as_deref(), Some("true"));
    assert_eq!(
        k.mentett_forrasok()?,
        vec![k.elso_kulcs.clone()],
        "a levett forrás nem maradhat, a másik bent marad"
    );
    assert_eq!(
        k.allapot().get_hatas_index(),
        0,
        "a választott hatás azonnal látszik"
    );
    let pont = k.elrendezes().ok();
    bal(&mut k.proba, pont);
    assert!(!k.allapot().get_nyitva(), "az OK nem zárta be az ablakot");
    // újranyitáskor a mentett értékek és a levett jelölés látszik
    k.nyit()?;
    assert_eq!(k.allapot().get_hatas_index(), 0);
    assert_eq!(k.allapot().get_masodperc(), 10);
    assert!(k.allapot().get_felirat());
    assert!(!k.jelolt(&k.masodik_kulcs), "a levett forrás újra bejelölt");
    assert!(k.jelolt(&k.elso_kulcs));
    let pont = k.forras_pont(&k.masodik_kulcs)?;
    bal(&mut k.proba, pont);
    assert_eq!(k.mentett_forrasok()?.len(), 2);
    Ok(())
}

#[test]
fn csak_felhasznaloi_album_es_a_tarolt_kijelolt_kepek_kerulnek_a_forrasok_koze(
) -> Result<(), String> {
    let kezdeti = "screensaver/sources=photos:selected\n\
        screensaver/photoPaths=/kepek/a.jpg;/kepek/b.jpg\n";
    let mut k = Kornyezet::uj(kezdeti)?;
    k.album_beallit();
    k.nyit()?;
    let kulcsok = k.kulcsok();
    assert!(
        kulcsok.iter().any(|kulcs| kulcs == "album:a1"),
        "{kulcsok:?}"
    );
    assert!(
        !kulcsok.iter().any(|kulcs| kulcs.contains(']')),
        "beépített album nem lehet forrás: {kulcsok:?}"
    );
    let kijelolt = k.allapot().get_forrasok().row_data(k.sor(KIJELOLT_FORRAS)?);
    let kijelolt = kijelolt.ok_or("a Kijelölt képek sor hiányzik")?;
    assert!(
        kijelolt.kivalasztva && kijelolt.db == 2,
        "a tárolt érték nem látszik"
    );
    // nyitott hatás lista esetén az Esc és a kívülre kattintás csak a listát zárja
    let pont = k.elrendezes().hatas();
    bal(&mut k.proba, pont);
    assert!(k.allapot().get_hatas_lista());
    gomb(&mut k.proba, Key::Escape);
    assert!(k.allapot().get_nyitva() && !k.allapot().get_hatas_lista());
    bal(&mut k.proba, pont);
    bal(&mut k.proba, (60.0, 60.0));
    assert!(k.allapot().get_nyitva() && !k.allapot().get_hatas_lista());
    // az Esc bezárja az ablakot, a Mégse ugyanígy
    gomb(&mut k.proba, Key::Escape);
    assert!(!k.allapot().get_nyitva(), "az Esc nem zárta be az ablakot");
    k.nyit()?;
    let pont = k.elrendezes().megse();
    bal(&mut k.proba, pont);
    assert!(!k.allapot().get_nyitva(), "a Mégse nem zárta be az ablakot");
    // újranyitáskor a forráslista újraolvasódik: az új mappa megjelenik
    let harom = k.tar.ut().join("kepek").join("harom");
    std::fs::create_dir_all(&harom).map_err(|hiba| hiba.to_string())?;
    kepfajl(&harom.join("a.jpg"), [10, 10, 200])?;
    indexel(
        &k.tar.ut().join("kepek"),
        &k.gyorstar,
        &k.tar.ut().join("offline"),
    )?;
    k.nyit()?;
    let kulcs = format!("folder:{}", harom.to_string_lossy());
    k.varj("az új mappa nem jelent meg újranyitáskor", |p| {
        p.app
            .global::<KepernyovedoAllapot>()
            .get_forrasok()
            .iter()
            .any(|sor| sor.kulcs.as_str() == kulcs)
    })
}

#[test]
fn alapbol_csak_a_figyelt_gyokermappa_jelolt_ha_szerepel_a_listaban() -> Result<(), String> {
    let mut k = Kornyezet::felepit("", true, &|_| Ok(()))?;
    k.nyit()?;
    assert!(k.jelolt(&k.elso_kulcs), "a figyelt gyökérmappa jelölt");
    assert!(
        !k.jelolt(&k.masodik_kulcs),
        "a gyökér alatti másik mappa nem jelölt"
    );
    Ok(())
}

#[test]
fn az_album_forras_album_token_kulccsal_mentodik() -> Result<(), String> {
    let mut k = Kornyezet::uj("")?;
    k.album_beallit();
    k.nyit()?;
    assert!(!k.jelolt("album:a1"), "alapból album nem jelölt");
    let pont = k.forras_pont("album:a1")?;
    bal(&mut k.proba, pont);
    assert!(k.jelolt("album:a1"));
    let mentett = k.mentett_forrasok()?;
    assert!(
        mentett.contains(&"album:a1".to_owned()) && mentett.contains(&k.elso_kulcs),
        "{mentett:?}"
    );
    Ok(())
}

/// A `titkos` mappa egyetlen képe rejtett; a Rejtett képek kapcsoló dönti el, látszik-e.
fn titkos_mappa_latszik(kezdeti: &str) -> Result<bool, String> {
    let titkos = |gyoker: &Path| {
        let mappa = gyoker.join("titkos");
        std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        kepfajl(&mappa.join("r.jpg"), [90, 90, 90])?;
        std::fs::write(mappa.join(".picasa.ini"), "[r.jpg]\r\nhidden=yes\r\n")
            .map_err(|hiba| hiba.to_string())
    };
    let mut k = Kornyezet::felepit(kezdeti, false, &titkos)?;
    k.nyit()?;
    Ok(k.kulcsok().iter().any(|kulcs| kulcs.ends_with("titkos")))
}

#[test]
fn kikapcsolt_rejtett_kepekkel_a_csak_rejtettet_tarto_mappa_kimarad() -> Result<(), String> {
    assert!(!titkos_mappa_latszik("")?);
    Ok(())
}

#[test]
fn bekapcsolt_rejtett_kepekkel_a_csak_rejtettet_tarto_mappa_is_forras() -> Result<(), String> {
    assert!(titkos_mappa_latszik("view/showHidden=true\n")?);
    Ok(())
}

#[test]
fn indexhiba_eseten_az_albumok_kattinthatok_maradnak() -> Result<(), String> {
    let mut k = Kornyezet::uj("")?;
    std::fs::write(
        k.gyorstar.join(INDEX_FAJL),
        b"ez nem adatbazis, hanem szemet",
    )
    .map_err(|hiba| hiba.to_string())?;
    k.album_beallit();
    k.nyit()?;
    assert!(k.allapot().get_forras_hiba(), "az indexhiba nem látszik");
    assert_eq!(k.kulcsok(), vec!["album:a1".to_owned()]);
    let pont = k.forras_pont("album:a1")?;
    bal(&mut k.proba, pont);
    let gyoker = k.tar.ut().join("kepek");
    assert_eq!(
        k.mentett_forrasok()?,
        vec![
            format!("folder:{}", gyoker.to_string_lossy()),
            "album:a1".to_owned()
        ],
        "a figyelt gyökér az alap választás marad"
    );
    Ok(())
}

#[test]
fn az_ablak_csak_beolvasott_ertekekkel_nyilik() -> Result<(), String> {
    let k = Kornyezet::uj("screensaver/seconds=4\n")?;
    let b = bekotes().ok_or("nincs bekötés")?;
    *b.tarolt.borrow_mut() = None;
    nyitas(&k.proba.app);
    assert!(
        !k.allapot().get_nyitva(),
        "beolvasás előtt nem látszhatnak alapértékek"
    );
    let tarolt = taroltbol(|kulcs| (kulcs == KULCS_MASODPERC).then(|| "7".to_owned()));
    valaszt_feldolgoz(
        &k.proba.app,
        &b,
        Valasz::Ertekek {
            nemzedek: b.nemzedek.get(),
            tarolt,
            tetlen: Tetlen::default(),
        },
    );
    assert!(k.allapot().get_nyitva());
    assert_eq!(k.allapot().get_masodperc(), 7);
    Ok(())
}

#[test]
fn az_olvasas_alatti_modositas_nem_veszik_el() -> Result<(), String> {
    let mut k = Kornyezet::uj("")?;
    k.album_beallit();
    k.nyit()?;
    let b = bekotes().ok_or("nincs bekötés")?;
    // az index még nem válaszolt: a kattintás sorba áll, mentett érték nem íródik felül
    b.forras_valaszolt.set(false);
    k.allapot().invoke_forras_valtas("album:a1".into(), true);
    assert_eq!(k.ertek(KULCS_FORRASOK), None);
    let valasz = Valasz::Forrasok {
        nemzedek: b.nemzedek.get(),
        mappak: Some(b.mappak.borrow().clone()),
        gyokerek: b.gyokerek.borrow().clone(),
    };
    valaszt_feldolgoz(&k.proba.app, &b, valasz);
    let mentett = k.mentett_forrasok()?;
    assert!(
        mentett.contains(&"album:a1".to_owned()) && mentett.contains(&k.elso_kulcs),
        "{mentett:?}"
    );
    // a későn érkező régi beolvasás nem írja felül a módosítást
    k.allapot().invoke_masodperc_valtas(9);
    valaszt_feldolgoz(
        &k.proba.app,
        &b,
        Valasz::Ertekek {
            nemzedek: b.nemzedek.get(),
            tarolt: Tarolt::default(),
            tetlen: Tetlen::default(),
        },
    );
    assert_eq!(k.allapot().get_masodperc(), 9);
    Ok(())
}

#[test]
fn a_billentyuzet_a_mert_sorrendet_koveti() -> Result<(), String> {
    let mut k = Kornyezet::uj("")?;
    k.nyit()?;
    let fokusz = k.proba.app.global::<KepernyovedoFokusz>();
    let (forras, hatas, csuszka, felirat) = (
        fokusz.get_forras(),
        fokusz.get_hatas(),
        fokusz.get_csuszka(),
        fokusz.get_felirat(),
    );
    let (elonezet, ok, megse) = (fokusz.get_elonezet(), fokusz.get_ok(), fokusz.get_megse());
    let hol = |k: &Kornyezet| k.allapot().get_fokusz_fajta();
    assert_eq!(hol(&k), ok, "nyitáskor az OK a fókusz");
    assert!(!k.allapot().get_fokusz_lathato());
    gomb(&mut k.proba, Key::Tab);
    assert_eq!(hol(&k), megse);
    assert!(k.allapot().get_fokusz_lathato());
    gomb(&mut k.proba, Key::Tab);
    assert_eq!((hol(&k), k.allapot().get_fokusz_forras()), (forras, 0));
    let elso = k.kulcsok().first().cloned().ok_or("üres lista")?;
    gepel(&mut k.proba, " ");
    assert!(!k.jelolt(&elso), "a Space nem váltotta a jelölőt");
    assert!(!k.mentett_forrasok()?.contains(&elso));
    gomb(&mut k.proba, Key::Tab);
    assert_eq!(k.allapot().get_fokusz_forras(), 1);
    gomb(&mut k.proba, Key::Tab);
    assert_eq!(hol(&k), hatas);
    gomb(&mut k.proba, Key::DownArrow);
    assert_eq!(k.ertek(KULCS_HATAS).as_deref(), Some("dissolveblack"));
    gomb(&mut k.proba, Key::UpArrow);
    assert_eq!(k.ertek(KULCS_HATAS).as_deref(), Some("dissolve"));
    gepel(&mut k.proba, " ");
    assert!(k.allapot().get_hatas_lista());
    gomb(&mut k.proba, Key::DownArrow);
    gomb(&mut k.proba, Key::DownArrow);
    gomb(&mut k.proba, Key::Return);
    assert!(!k.allapot().get_hatas_lista());
    assert_eq!(k.ertek(KULCS_HATAS).as_deref(), Some("dissolvewhite"));
    gomb(&mut k.proba, Key::Tab);
    assert_eq!(hol(&k), csuszka);
    gomb(&mut k.proba, Key::RightArrow);
    assert_eq!(k.ertek(KULCS_MASODPERC).as_deref(), Some("4"));
    gomb(&mut k.proba, Key::LeftArrow);
    gomb(&mut k.proba, Key::UpArrow);
    assert_eq!(k.ertek(KULCS_MASODPERC).as_deref(), Some("3"));
    gomb(&mut k.proba, Key::Tab);
    assert_eq!(hol(&k), felirat);
    gepel(&mut k.proba, " ");
    assert_eq!(k.ertek(KULCS_FELIRAT).as_deref(), Some("false"));
    gomb(&mut k.proba, Key::Tab);
    assert_eq!(hol(&k), elonezet);
    gomb(&mut k.proba, Key::Tab);
    assert_eq!(hol(&k), ok);
    gomb(&mut k.proba, Key::Return);
    assert!(k.allapot().get_nyitva(), "az Enter nem tesz semmit");
    gomb(&mut k.proba, Key::Backtab);
    assert_eq!(hol(&k), elonezet);
    gomb(&mut k.proba, Key::Tab);
    gepel(&mut k.proba, " ");
    assert!(!k.allapot().get_nyitva(), "a Space nem működtette az OK-t");
    k.nyit()?;
    assert_eq!(hol(&k), k.proba.app.global::<KepernyovedoFokusz>().get_ok());
    gomb(&mut k.proba, Key::Escape);
    assert!(!k.allapot().get_nyitva());
    assert!(
        !k.proba.app.global::<DiavetitesAllapot>().get_nyitva(),
        "a billentyűk nem indíthattak vetítést"
    );
    Ok(())
}

#[test]
fn a_gorditosav_huzhato() -> Result<(), String> {
    let sok = |gyoker: &Path| {
        for sorszam in 0..12 {
            let mappa = gyoker.join(format!("mappa{sorszam:02}"));
            std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
            kepfajl(&mappa.join("a.jpg"), [sorszam * 20, 80, 80])?;
        }
        Ok(())
    };
    let mut k = Kornyezet::felepit("", false, &sok)?;
    k.nyit()?;
    let kulcsok = k.kulcsok();
    assert_eq!(kulcsok.len(), 14);
    let teteje = k.elrendezes().teteje + 62.0;
    // a hüvelyk 50 képpontos húzása a tartalmat 50 * 432 / 176 = 122,7 képponttal viszi
    huz(&mut k.proba, (738.0, teteje + 10.0), (738.0, teteje + 60.0));
    bal(&mut k.proba, (269.0, teteje + 14.0));
    let mentett = k.mentett_forrasok()?;
    assert_eq!(mentett.len(), 13);
    let hianyzik: Vec<_> = kulcsok
        .iter()
        .filter(|kulcs| !mentett.contains(kulcs))
        .collect();
    assert_eq!(hianyzik, vec![&kulcsok[4]], "a lista nem gördült el");
    Ok(())
}

#[test]
fn az_ismeretlen_forraskulcs_mentes_utan_is_megmarad() -> Result<(), String> {
    let mut k = Kornyezet::uj("screensaver/sources=folder:/lecsatolt\n")?;
    k.nyit()?;
    let pont = k.forras_pont(&k.elso_kulcs)?;
    bal(&mut k.proba, pont);
    assert_eq!(
        k.mentett_forrasok()?,
        vec!["folder:/lecsatolt".to_owned(), k.elso_kulcs.clone()]
    );
    Ok(())
}

#[test]
fn nyitott_ablaknal_az_uj_album_is_megjelenik() -> Result<(), String> {
    let mut k = Kornyezet::uj("")?;
    k.nyit()?;
    assert!(!k.kulcsok().iter().any(|kulcs| kulcs == "album:a1"));
    k.album_beallit();
    k.varj("az új album nem jelent meg", |p| {
        p.app
            .global::<KepernyovedoAllapot>()
            .get_forrasok()
            .iter()
            .any(|sor| sor.kulcs.as_str() == "album:a1")
    })
}

#[test]
fn a_csuszka_huzhato() -> Result<(), String> {
    let mut k = Kornyezet::uj("")?;
    k.nyit()?;
    let e = k.elrendezes();
    huz(&mut k.proba, e.csuszka(3.0), e.csuszka(20.0));
    assert_eq!(k.allapot().get_masodperc(), 20);
    assert_eq!(k.ertek(KULCS_MASODPERC).as_deref(), Some("20"));
    Ok(())
}
