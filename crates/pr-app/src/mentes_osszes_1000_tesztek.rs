//! Az Összes szerkesztés visszavonásának felületi próbái (#1000).

use super::*;

impl Pad {
    fn osszes_bekot(&self) -> crate::felulet::csoportos_szerkesztes_felulet::Orzo {
        crate::felulet::csoportos_szerkesztes_felulet::allapot_nullazasa();
        crate::felulet::csoportos_szerkesztes_felulet::bekot(
            &self.proba.app,
            &self.proba.kezelo.allapot,
            self.proba.kezelo.felulet_ki.clone(),
            &self.mappa.join("gyorstar"),
        )
    }

    fn osszes_elo(&self) -> bool {
        crate::menusor_felulet::elerheto(&self.proba.app, "menuPictureUndoAllEdits")
    }

    #[track_caller]
    fn osszes_var(&mut self, vart: bool) -> Eredmeny {
        for _ in 0..60 {
            self.utem();
            if self.osszes_elo() == vart {
                for _ in 0..10 {
                    self.utem();
                    std::thread::sleep(Duration::from_millis(10));
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(self.osszes_elo(), vart, "az engedély nem a várt");
        Ok(())
    }

    fn jobb_kattintas(&mut self, (x, y): (f32, f32)) {
        let position = LogicalPosition::new(x, y);
        let ablak = self.proba.app.window();
        let gomb = PointerEventButton::Right;
        for esemeny in [
            WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed {
                position,
                button: gomb,
            },
            WindowEvent::PointerReleased {
                position,
                button: gomb,
            },
        ] {
            ablak.dispatch_event(esemeny);
        }
        self.utem();
    }

    fn helyi_tetel(&mut self, azonosito: &str) -> Result<(bool, (f32, f32)), String> {
        self.utem();
        let panelek = self.proba.app.global::<MenuAllapot>().get_panelek();
        let (panel, sor, tiltott) = panelek
            .iter()
            .enumerate()
            .find_map(|(panel, adat)| {
                adat.tetelek
                    .iter()
                    .enumerate()
                    .find(|(_, tetel)| tetel.azonosito == azonosito)
                    .map(|(sor, tetel)| (panel, sor, tetel.tiltott))
            })
            .ok_or_else(|| format!("nincs {azonosito} a helyi menüben"))?;
        let hely = self
            .proba
            .menupontok
            .borrow()
            .iter()
            .rfind(|(p, s, ..)| *p == panel as i32 && *s == sor as i32)
            .map(|&(_, _, x, y, szel, mag)| (x + szel / 2.0, y + mag / 2.0))
            .ok_or_else(|| format!("a(z) {azonosito} sor nem rajzolódott ki"))?;
        Ok((tiltott, hely))
    }

    /// A háttérszál esetleges késői írását is kivárja, mielőtt az ini-t nézzük.
    fn kesoi_iras_varakozasa(&mut self) {
        for _ in 0..30 {
            self.utem();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn osszes_kerdes(&mut self) -> Eredmeny {
        self.var("megnyílt az összes visszavonása kérdése", |p| {
            p.lap() == 6
        })
    }

    fn osszes_gomb(&mut self, igen: bool) {
        let ablak = self.proba.app.global::<MentesAllapot>();
        let magassag = ablak.get_osszes_sorok().row_count() as f32 * 17.0 + 82.0;
        let y = ((self.magassag as f32 + magassag) / 2.0).round() - 20.0;
        self.egerrel((if igen { 522.0 } else { 636.0 }, y));
    }
}

#[test]
fn az_osszes_visszavonasa_allapota_a_picasapy_szerint() -> Eredmeny {
    let ini = "[1szokoz.jpg]\nfilters=  \n[2lanc.jpg]\nfilters=sepia=1;\n\
               [3forgatott.jpg]\nrotate=rotate(1)\n[4tukrozott.jpg]\nflipped=flipped(1)\n\
               [5negyedik.jpg]\nrotate=rotate(4)\n[6lancforgatva.jpg]\nfilters=sepia=1;\nrotate=rotate(1)\n\
               [7forgatva.jpg]\nrotate=rotate(2)\nflipped=flipped(1)\n";
    // számozott nevek: a sorszám a rács sorrendjét követi
    let nevek = [
        "0ures.jpg",
        "1szokoz.jpg",
        "2lanc.jpg",
        "3forgatott.jpg",
        "4tukrozott.jpg",
        "5negyedik.jpg",
        "6lancforgatva.jpg",
        "7forgatva.jpg",
    ];
    let mut pad = Pad::uj("osszes-allapot", &nevek, ini)?;
    let _orzo = pad.osszes_bekot();
    pad.osszes_var(false)?;
    for (id, vart) in [
        (2, true),
        (0, false),
        (1, false),
        (3, false),
        (4, true),
        (5, false),
        (6, true),
        (7, false),
    ] {
        pad.proba.kep_kattintas(id, &[])?;
        pad.osszes_var(vart)?;
    }
    // az első nem szerkesztetlen kép dönt a rács sorrendjében
    pad.proba.kep_kattintas(3, &[])?;
    pad.proba.kep_kattintas(4, &[Key::Shift])?;
    pad.osszes_var(false)?;
    let hely = pad.proba.cella_kozepe(4)?;
    pad.jobb_kattintas(hely);
    assert!(
        pad.helyi_tetel("contextMenuUndoAllEdits")?.0,
        "a helyi tétel él"
    );
    pad.billentyu(Key::Escape);
    // elöl két szerkesztetlen kép, utána a szerkesztett: az dönt, a későbbi elforgatott nem
    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.kep_kattintas(4, &[Key::Shift])?;
    pad.osszes_var(true)?;
    // csupa szerkesztetlen képnél szürke
    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.kep_kattintas(1, &[Key::Shift])?;
    pad.osszes_var(false)?;
    pad.proba.kep_kattintas(4, &[])?;
    pad.proba.kep_kattintas(6, &[Key::Shift])?;
    pad.osszes_var(true)?;
    Ok(())
}

#[test]
fn az_osszes_visszavonasa_kerdese_es_kulcsai() -> Eredmeny {
    let ini = "[kep.jpg]\nfilters=sepia=1;\ncrop=rect64(1,2,3,4)\nflipped=flipped(1)\nredo=bw=1;\n\
               text=1;0,0,0,0;\ntextactive=1\nrotate=rotate(1)\n[masik.jpg]\nfilters=bw=1;\ncrop=rect64(5,6,7,8)\n";
    let mut pad = Pad::uj("osszes-kulcsok", &["kep.jpg", "masik.jpg"], ini)?;
    let _orzo = pad.osszes_bekot();
    pad.proba.kep_kattintas(0, &[])?;
    pad.osszes_var(true)?;
    // könyvtárban egy képnél is a többes szöveg jár, a Nem nem töröl
    pad.proba
        .menupont_kattintas("menuPicture", "menuPictureUndoAllEdits")?;
    pad.osszes_kerdes()?;
    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(ablak.get_cim().as_str(), "Jóváhagyás");
    assert_eq!(
        ablak.get_szoveg().as_str(),
        "Ezzel a művelettel eltávolít minden módosítást, amelyet az ÖSSZES kijelölt képre alkalmazott. Folytatja?"
    );
    pad.osszes_gomb(false);
    pad.var("bezárult a kérdés", |p| p.lap() == 0)?;
    pad.kesoi_iras_varakozasa();
    assert!(pad.ini()?.contains("filters=sepia=1;"));
    // az Esc sem töröl, a helyi menüből nyitva sem
    let hely = pad.proba.cella_kozepe(0)?;
    pad.jobb_kattintas(hely);
    let (tiltott, tetel) = pad.helyi_tetel("contextMenuUndoAllEdits")?;
    assert!(!tiltott, "a helyi tétel szürke");
    pad.egerrel(tetel);
    pad.osszes_kerdes()?;
    pad.billentyu(Key::Escape);
    pad.var("bezárult a kérdés", |p| p.lap() == 0)?;
    pad.kesoi_iras_varakozasa();
    assert!(pad.ini()?.contains("filters=sepia=1;"));
    // Tab a Nem gombra lép, a Szóköz azt nyomja meg
    pad.proba
        .menupont_kattintas("menuPicture", "menuPictureUndoAllEdits")?;
    pad.osszes_kerdes()?;
    pad.billentyu(Key::Tab);
    pad.billentyu(Key::Space);
    pad.var("bezárult a kérdés", |p| p.lap() == 0)?;
    pad.kesoi_iras_varakozasa();
    assert!(pad.ini()?.contains("filters=sepia=1;"));
    // az Enter a fókuszban lévő zöld gombot nyomja: minden kulcs törlődik, a forgatás marad
    pad.proba.kep_kattintas(1, &[Key::Shift])?;
    pad.osszes_var(true)?;
    pad.proba
        .menupont_kattintas("menuPicture", "menuPictureUndoAllEdits")?;
    pad.osszes_kerdes()?;
    pad.billentyu(Key::Return);
    pad.var("törlődtek a kulcsok", |p| {
        p.ini()
            .is_ok_and(|ini| !ini.contains("filters=") && !ini.contains("crop="))
    })?;
    let ini = pad.ini()?;
    for kulcs in ["flipped=", "redo=", "text=", "textactive="] {
        assert!(!ini.contains(kulcs), "maradt {kulcs}: {ini}");
    }
    assert!(ini.contains("rotate=rotate(1)"), "{ini}");
    assert!(ini.contains("backuphash="), "{ini}");
    pad.osszes_var(false)?;
    // a kötegelt visszavonás képenként a saját kulcsait írja vissza, újat nem születik
    pad.var("van kötegelt visszavonás", |_| {
        crate::felulet::csoportos_szerkesztes_felulet::van_visszavonas()
    })?;
    pad.proba
        .menupont_kattintas("menuEdit", "menuEditUndoBatchEdit")?;
    pad.var("visszaállt minden kulcs", |p| {
        p.ini().is_ok_and(|ini| ini.contains("filters=sepia=1;"))
    })?;
    let ini = pad.ini()?;
    for kulcs in [
        "crop=rect64(1,2,3,4)",
        "flipped=flipped(1)",
        "redo=bw=1;",
        "text=1;0,0,0,0;",
        "filters=bw=1;",
        "crop=rect64(5,6,7,8)",
        "rotate=rotate(1)",
    ] {
        assert!(ini.contains(kulcs), "hiányzik {kulcs}: {ini}");
    }
    assert_eq!(ini.matches("textactive=1").count(), 1, "{ini}");
    Ok(())
}

#[test]
fn az_osszes_visszavonasa_vorosszem_figyelmeztetese() -> Eredmeny {
    let ini = "[a.jpg]\nfilters=redeye=1;\n[b.jpg]\nfilters=sepia=1;redeye=1,333333334ccd4ccd;\n\
               [c.jpg]\nfilters=sepia=1;\n";
    let mut pad = Pad::uj("osszes-vorosszem", &["a.jpg", "b.jpg", "c.jpg"], ini)?;
    let _orzo = pad.osszes_bekot();
    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.kep_kattintas(1, &[Key::Shift])?;
    pad.osszes_var(true)?;
    pad.proba
        .menupont_kattintas("menuPicture", "menuPictureUndoAllEdits")?;
    pad.osszes_kerdes()?;
    let szoveg = pad
        .proba
        .app
        .global::<MentesAllapot>()
        .get_szoveg()
        .to_string();
    assert!(
        szoveg.contains("A(z) a.jpg, b.jpg képen vörösszemjavítások történtek."),
        "{szoveg}"
    );
    assert!(
        szoveg.contains("Biztos, hogy végleg eltávolítja a javításokat?"),
        "{szoveg}"
    );
    pad.billentyu(Key::Escape);
    pad.var("bezárult a kérdés", |p| p.lap() == 0)?;
    // más effekt nem ad figyelmeztetést
    pad.proba.kep_kattintas(2, &[])?;
    pad.osszes_var(true)?;
    pad.proba
        .menupont_kattintas("menuPicture", "menuPictureUndoAllEdits")?;
    pad.osszes_kerdes()?;
    let szoveg = pad
        .proba
        .app
        .global::<MentesAllapot>()
        .get_szoveg()
        .to_string();
    assert!(!szoveg.contains("vörösszem"), "{szoveg}");
    pad.osszes_gomb(false);
    pad.var("bezárult a kérdés", |p| p.lap() == 0)?;
    Ok(())
}

#[test]
fn az_osszes_visszavonasa_a_nezoben_a_nezett_kepre_hat() -> Eredmeny {
    let ini = "[kep.jpg]\nfilters=sepia=1;\nflipped=flipped(1)\n";
    let mut pad = Pad::uj("osszes-nezo", &["kep.jpg", "masik.jpg"], ini)?;
    let _orzo = pad.osszes_bekot();
    pad.proba.kep_kattintas(1, &[])?;
    pad.osszes_var(false)?;
    assert!(pad.proba.kezelo.nyiss_nezot(&pad.proba.app, 0));
    pad.osszes_var(true)?;
    // a Kép menü nézőben a nézett képre számol, többes szöveggel kérdez
    pad.proba
        .menupont_kattintas("menuPicture", "menuPictureUndoAllEdits")?;
    pad.osszes_kerdes()?;
    let szoveg = pad
        .proba
        .app
        .global::<MentesAllapot>()
        .get_szoveg()
        .to_string();
    assert_eq!(
        szoveg,
        "Ezzel a művelettel eltávolít minden módosítást, amelyet az ÖSSZES kijelölt képre alkalmazott. Folytatja?"
    );
    pad.billentyu(Key::Escape);
    pad.var("bezárult a kérdés", |p| p.lap() == 0)?;
    // a néző helyi menüje is a nézett képre hat
    pad.jobb_kattintas((600.0, 300.0));
    let (tiltott, tetel) = pad.helyi_tetel("viewerMenuUndoAllEdits")?;
    assert!(!tiltott, "a néző tétele szürke");
    pad.egerrel(tetel);
    pad.osszes_kerdes()?;
    pad.osszes_gomb(true);
    pad.var("törlődtek a kulcsok", |p| {
        p.ini().is_ok_and(|ini| !ini.contains("filters="))
    })?;
    assert!(!pad.ini()?.contains("flipped="));
    pad.osszes_var(false)?;
    Ok(())
}

#[test]
fn az_osszes_tetele_kotegelt_szepia_utan_el_visszavonas_utan_szurke() -> Eredmeny {
    let mut pad = Pad::uj("osszes-szepia", &["a.jpg", "b.jpg"], "")?;
    let _orzo = pad.osszes_bekot();
    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.kep_kattintas(1, &[Key::Shift])?;
    pad.osszes_var(false)?;
    pad.proba
        .menupont_kattintas("menuPicture", "menuBatchSepia")?;
    pad.var("kiíródott a szépia", |p| {
        p.ini().is_ok_and(|i| i.contains("sepia=1"))
    })?;
    pad.osszes_var(true)?;
    pad.var("van kötegelt visszavonás", |_| {
        crate::felulet::csoportos_szerkesztes_felulet::van_visszavonas()
    })?;
    pad.proba
        .menupont_kattintas("menuEdit", "menuEditUndoBatchEdit")?;
    pad.var("visszavonva a szépia", |p| {
        p.ini().is_ok_and(|i| !i.contains("sepia=1"))
    })?;
    pad.osszes_var(false)
}
