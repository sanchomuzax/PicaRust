//! A webexport biztonsági próbái (#991): a Létrehozás előtt semmi nem íródik a lemezre,
//! idegen fájl nem íródik felül, a záró üzenet megmondja a nem olvasható képek számát.

use super::*;

/// Egy mappa teljes tartalma: minden fájl útja (a gyökérhez képest) és bájtjai.
pub(super) fn pillanatkep(gyoker: &Path) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    let mut ki = Vec::new();
    let mut sorban = vec![gyoker.to_path_buf()];
    while let Some(mappa) = sorban.pop() {
        for bejegyzes in std::fs::read_dir(&mappa).map_err(hiba)? {
            let ut = bejegyzes.map_err(hiba)?.path();
            let rel = ut.strip_prefix(gyoker).map_err(hiba)?.to_path_buf();
            if ut.is_dir() {
                ki.push((rel, Vec::new()));
                sorban.push(ut);
            } else {
                ki.push((rel, std::fs::read(&ut).map_err(hiba)?));
            }
        }
    }
    ki.sort();
    Ok(ki)
}

struct Probapad {
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
    vez: WebExportVezeteke,
    tmp: Ideiglenes,
    keptar_mappa: PathBuf,
}

impl Probapad {
    /// A párbeszédet egy `kepek` képes mappával nyitható próbapad; `rontott` a nem olvasható
    /// képek száma ugyanabban a mappában.
    fn uj(nev: &str, kepek: usize, rontott: usize) -> Result<Self, String> {
        let (ablak, app) = probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, 680));
        let tmp = Ideiglenes::uj(nev)?;
        let gyorstar = tmp.path().join("gyorstar");
        let keptar = tmp.path().join("keptar");
        std::fs::create_dir_all(&gyorstar).map_err(hiba)?;
        let (allapot, keptar_mappa) =
            teszt_mappa_allapottal(&keptar, "2024-nyar", kepek + rontott)?;
        for i in kepek..kepek + rontott {
            std::fs::write(keptar_mappa.join(format!("kep-{i}.jpg")), b"ez nem kep")
                .map_err(hiba)?;
        }
        let valasztott = tmp.path().join("kimenet");
        let kornyezet = WebExportKornyezet {
            gyorstar: Some(gyorstar),
            mappa_valaszto: Arc::new(move |_, _| Ok(Some(valasztott.clone()))),
            titok_forras: Arc::new(|| Box::new(MemoriaTitokKliens(Default::default()))),
            ..WebExportKornyezet::default()
        };
        let vez = bekot(&app, allapot, None, kornyezet);
        Ok(Self {
            ablak,
            app,
            vez,
            tmp,
            keptar_mappa,
        })
    }

    /// A párbeszéd megnyitása, a háttérben betöltött beállítások bevárásával.
    fn nyit(&self, cel: WebExportCel) -> Result<(), String> {
        if cel == WebExportCel::Ftp {
            // Windowson a menüpont szürke, a párbeszéd ott is próbálható
            self.app
                .global::<WebExportAllapot>()
                .invoke_nyitas_kerve(true, Default::default());
        } else {
            vegrehajt(&self.app, Parancs::WebExport(cel), &|| {});
        }
        varj_feltetelre(&self.app, &self.ablak, &self.vez, |a| {
            let f = a.global::<WebExportAllapot>();
            if f.get_ftp_mod() {
                f.get_ftp_szerkeszto_nyitva()
            } else {
                !f.get_celmappa().is_empty()
            }
        })
    }

    fn lapon_kattint(&self, x: f32, y: f32) {
        let f = self.app.global::<WebExportAllapot>();
        kattint(&self.ablak, f.get_lap_x() + x, f.get_lap_y() + y);
    }

    /// Az Exportálás gomb a `cel` célmappával; megvárja a záró állapotot.
    fn exportal(&self, cel: &Path) -> Result<(), String> {
        self.nyit(WebExportCel::Megnyitott)?;
        let f = self.app.global::<WebExportAllapot>();
        f.set_celmappa(cel.to_string_lossy().into_owned().into());
        self.lapon_kattint(643.0, 494.0);
        varj_feltetelre(&self.app, &self.ablak, &self.vez, |a| {
            let f = a.global::<WebExportAllapot>();
            !f.get_futasban() && !(f.get_kesz_mappa().is_empty() && f.get_hiba_uzenet().is_empty())
        })
    }
}

#[test]
fn letrehozas_elott_semmi_nem_irodik_a_lemezre_991() -> Result<(), String> {
    let pad = Probapad::uj("elotte", 1, 0)?;
    let elotte = pillanatkep(pad.tmp.path())?;

    pad.nyit(WebExportCel::Megnyitott)?;
    let cel = pad.tmp.path().join("kimenet");
    pad.lapon_kattint(710.0, 157.0); // Tallózás…
    varj_feltetelre(&pad.app, &pad.ablak, &pad.vez, |a| {
        a.global::<WebExportAllapot>().get_celmappa().as_str() == cel.to_string_lossy()
    })?;
    pad.lapon_kattint(120.0, 286.0); // a harmadik sablon
    pad.lapon_kattint(720.0, 494.0); // Mégse
    assert!(!pad.app.global::<WebExportAllapot>().get_nyitva());

    // FTP-módban az Esc előbb a fiókkezelőt, aztán a párbeszédet zárja
    pad.nyit(WebExportCel::Ftp)?;
    let f = pad.app.global::<WebExportAllapot>();
    let esc: slint::SharedString = Key::Escape.into();
    for (szerkeszto, parbeszed) in [(false, true), (false, false)] {
        pad.ablak
            .dispatch_event(WindowEvent::KeyPressed { text: esc.clone() });
        pad.ablak
            .dispatch_event(WindowEvent::KeyReleased { text: esc.clone() });
        slint::platform::update_timers_and_animations();
        assert_eq!(f.get_ftp_szerkeszto_nyitva(), szerkeszto);
        assert_eq!(f.get_nyitva(), parbeszed);
    }

    assert!(!cel.exists(), "a célmappa a Létrehozás előtt létrejött");
    assert_eq!(pillanatkep(pad.tmp.path())?, elotte);
    Ok(())
}

#[test]
fn idegen_fajlt_a_weboldal_nem_ir_felul_991() -> Result<(), String> {
    let pad = Probapad::uj("idegen", 2, 0)?;
    let cel = pad.tmp.path().join("sajat-mappa");
    std::fs::create_dir_all(cel.join("image")).map_err(hiba)?;
    std::fs::write(cel.join("index.html"), b"a felhasznalo oldala").map_err(hiba)?;
    std::fs::write(cel.join("image").join("kep-0.jpg"), b"a felhasznalo kepe").map_err(hiba)?;
    let elotte = pillanatkep(&cel)?;

    pad.exportal(&cel)?;
    let f = pad.app.global::<WebExportAllapot>();
    let uzenet = f.get_hiba_uzenet().to_string();
    assert!(uzenet.contains("index.html"), "{uzenet}");
    assert!(uzenet.contains("2 olyan fájl"), "{uzenet}");
    assert_eq!(f.get_kesz_mappa().as_str(), "");
    assert_eq!(pillanatkep(&cel)?, elotte, "a célmappa megváltozott");
    Ok(())
}

#[test]
fn a_sajat_kimenet_ujra_exportalhato_a_kezzel_atirt_fajl_megmarad_991() -> Result<(), String> {
    let pad = Probapad::uj("ujra", 1, 0)?;
    let cel = pad.tmp.path().join("kimenet-ujra");
    pad.exportal(&cel)?;
    let f = pad.app.global::<WebExportAllapot>();
    assert_eq!(f.get_hiba_uzenet().as_str(), "");

    // más címmel a saját oldalai felülíródnak
    f.set_nyitva(false);
    pad.nyit(WebExportCel::Megnyitott)?;
    f.set_album_cim("Masodik cim".into());
    f.set_celmappa(cel.to_string_lossy().into_owned().into());
    pad.lapon_kattint(643.0, 494.0);
    varj_feltetelre(&pad.app, &pad.ablak, &pad.vez, |a| {
        let f = a.global::<WebExportAllapot>();
        !f.get_futasban() && !(f.get_kesz_mappa().is_empty() && f.get_hiba_uzenet().is_empty())
    })?;
    assert_eq!(f.get_hiba_uzenet().as_str(), "");
    let oldal = std::fs::read_to_string(cel.join("index.html")).map_err(hiba)?;
    assert!(oldal.contains("Masodik cim"), "az oldal nem frissült");
    assert!(
        !pillanatkep(&cel)?
            .iter()
            .any(|(ut, _)| ut.to_string_lossy().contains("picarust-keszul")),
        "átmeneti mappa maradt a célmappában"
    );

    // a kézzel átírt fájl már nem a miénk
    std::fs::write(cel.join("index.html"), b"kezzel atirva").map_err(hiba)?;
    let elotte = pillanatkep(&cel)?;
    f.set_nyitva(false);
    pad.exportal(&cel)?;
    assert!(f.get_hiba_uzenet().contains("index.html"));
    assert_eq!(pillanatkep(&cel)?, elotte);
    Ok(())
}

#[test]
fn a_zaro_uzenet_megmondja_a_nem_olvashato_kepek_szamat_991() -> Result<(), String> {
    let pad = Probapad::uj("rontott", 1, 2)?;
    let cel = pad.tmp.path().join("kimenet-rontott");
    pad.exportal(&cel)?;
    let f = pad.app.global::<WebExportAllapot>();
    assert_eq!(f.get_hiba_uzenet().as_str(), "");
    assert_eq!(f.get_kesz_mappa().as_str(), cel.to_string_lossy());
    let kihagyott = f.get_kihagyott_figyelmeztetes().to_string();
    assert!(kihagyott.starts_with("Kihagyott képek (2):"), "{kihagyott}");

    // ha egy kép sem olvasható, a hibaüzenet mondja a számot, és a célmappa nem jön létre
    std::fs::write(pad.keptar_mappa.join("kep-0.jpg"), b"ez sem kep").map_err(hiba)?;
    let ures_cel = pad.tmp.path().join("kimenet-ures");
    f.set_nyitva(false);
    pad.exportal(&ures_cel)?;
    let uzenet = f.get_hiba_uzenet().to_string();
    assert!(uzenet.contains("(3 nem olvasható)"), "{uzenet}");
    assert!(!ures_cel.exists(), "üres célmappa maradt");
    Ok(())
}

#[test]
fn az_ftp_utak_nem_naploznak_991() {
    for (nev, forras) in [
        ("webexport_ftp.rs", include_str!("webexport_ftp.rs")),
        (
            "webexport_ftp_kliens.rs",
            include_str!("webexport_ftp_kliens.rs"),
        ),
        ("webexport_felulet.rs", include_str!("webexport_felulet.rs")),
        (
            "webexport_felulet_hatter.rs",
            include_str!("webexport_felulet_hatter.rs"),
        ),
    ] {
        for naplozo in ["naplo(", "println!", "eprint!", "dbg!("] {
            assert!(!forras.contains(naplozo), "{nev}: {naplozo}");
        }
    }
}

#[test]
fn a_kiszolgalo_altal_visszakuldott_jelszo_nem_jut_tovabb_991() -> Result<(), String> {
    const JELSZO: &str = "Jelszo-Q7x-titok";
    let listener = TcpListener::bind("127.0.0.1:0").map_err(hiba)?;
    let port = listener.local_addr().map_err(hiba)?.port();
    let szal = std::thread::spawn(move || {
        let Ok((mut ctrl, _)) = listener.accept() else {
            return;
        };
        let _ = ctrl.write_all(b"220 Teszt FTP\r\n");
        let Ok(masolat) = ctrl.try_clone() else {
            return;
        };
        for sor in BufReader::new(masolat).lines().map_while(Result::ok) {
            if sor.starts_with("USER ") {
                let _ = ctrl.write_all(b"331 PW\r\n");
            } else {
                let _ = ctrl.write_all(format!("530 rossz: {sor}\r\n").as_bytes());
                break;
            }
        }
    });
    let tmp = Ideiglenes::uj("visszhang")?;
    let fiok = crate::webexport_ftp::FtpFiok {
        account_id: "a".to_owned(),
        name: "n".to_owned(),
        domain: "127.0.0.1".to_owned(),
        user: "teszt".to_owned(),
        root: "/".to_owned(),
    };
    let eredmeny = crate::webexport_ftp::FtpFeltolto::porttal(port, Duration::from_secs(5))?
        .feltolt(tmp.path(), &fiok, JELSZO);
    let _ = szal.join();
    let uzenet = eredmeny.err().ok_or("a rossz belépés nem adott hibát")?;
    assert!(uzenet.contains("530"), "{uzenet}");
    assert!(!uzenet.contains(JELSZO), "{uzenet}");
    Ok(())
}

#[test]
fn azonos_tartalmu_idegen_fajl_erintetlen_marad_991() -> Result<(), String> {
    let pad = Probapad::uj("azonos-idegen", 1, 0)?;
    let cel = pad.tmp.path().join("idegen-azonos");
    let css_cel = cel.join("assets").join("extra.css");
    std::fs::create_dir_all(css_cel.parent().ok_or("szulo")?).map_err(hiba)?;
    let sablonok = crate::webexport_sablonok::csomagolt_sablonok();
    let szurke = sablonok
        .iter()
        .find(|s| s.id == "szurke")
        .ok_or("szurke hiányzik")?;
    let extra_css = szurke.forras.bajtok_olvas("assets/extra.css")?;
    std::fs::write(&css_cel, &extra_css).map_err(hiba)?;
    let regi_ido = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    std::fs::File::options()
        .write(true)
        .open(&css_cel)
        .map_err(hiba)?
        .set_modified(regi_ido)
        .map_err(hiba)?;

    pad.exportal(&cel)?;
    let f = pad.app.global::<WebExportAllapot>();
    assert_eq!(f.get_hiba_uzenet().as_str(), "");
    assert_eq!(f.get_kesz_mappa().as_str(), cel.to_string_lossy());
    assert_eq!(
        std::fs::metadata(&css_cel)
            .map_err(hiba)?
            .modified()
            .map_err(hiba)?,
        regi_ido,
        "az azonos tartalmú idegen fájl lecserélődött"
    );
    let jegyzek = std::fs::read_to_string(cel.join(".picarust-export")).map_err(hiba)?;
    assert!(
        !jegyzek.contains("assets/extra.css"),
        "az idegen fájl bekerült a jegyzékbe: {jegyzek}"
    );
    Ok(())
}

#[test]
fn masodik_eltero_export_utkozik_az_azonos_idegen_fajllal_991() -> Result<(), String> {
    let pad = Probapad::uj("idegen-masodik", 1, 0)?;
    let cel = pad.tmp.path().join("idegen-masodik");
    let css_cel = cel.join("style.css");
    std::fs::create_dir_all(&cel).map_err(hiba)?;
    let sablonok = crate::webexport_sablonok::csomagolt_sablonok();
    let szurke = sablonok
        .iter()
        .find(|s| s.id == "szurke")
        .ok_or("szurke hiányzik")?;
    let szurke_css = szurke.forras.bajtok_olvas("style.css")?;
    std::fs::write(&css_cel, &szurke_css).map_err(hiba)?;

    // Az azonos tartalmú idegen style.css mellett az első szürke export sikerül, de nem jegyzi fel.
    pad.exportal(&cel)?;
    let f = pad.app.global::<WebExportAllapot>();
    assert_eq!(f.get_hiba_uzenet().as_str(), "");
    assert_eq!(f.get_kesz_mappa().as_str(), cel.to_string_lossy());
    let jegyzek = std::fs::read_to_string(cel.join(".picarust-export")).map_err(hiba)?;
    assert!(!jegyzek.contains("style.css"), "{jegyzek}");

    // A második, eltérő sablonú (fekete) export ütközik a nem saját style.css-sel, és nem írja felül.
    f.set_nyitva(false);
    pad.nyit(WebExportCel::Megnyitott)?;
    f.set_sablon_id("fekete".into());
    f.set_celmappa(cel.to_string_lossy().into_owned().into());
    pad.lapon_kattint(643.0, 494.0);
    varj_feltetelre(&pad.app, &pad.ablak, &pad.vez, |a| {
        let f = a.global::<WebExportAllapot>();
        !f.get_futasban() && !(f.get_kesz_mappa().is_empty() && f.get_hiba_uzenet().is_empty())
    })?;
    let hiba_uz = f.get_hiba_uzenet().to_string();
    assert!(hiba_uz.contains("style.css"), "{hiba_uz}");
    assert_eq!(std::fs::read(&css_cel).map_err(hiba)?, szurke_css);
    Ok(())
}
