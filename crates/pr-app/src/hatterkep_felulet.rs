//! A háttérkép felülete (#930): a Létrehozás menü pontja megerősítést kér,
//! elfogadva háttérszál írja a BMP másolatot és állítja be az asztalt.
//! A siker borostyán, a kudarc piros üzenetet ad a sávban, ahogy a PicasaPy.
use super::AthelyezesKezelo;
use crate::felulet_generalt::HatterkepAllapot;
use crate::{AppWindow, HibasavAllapot};
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
pub(super) type HatterEredmeny = Result<&'static str, String>;
/// A Képek mappa a rendszer alapján, ahogy a PicasaPy kérdezi, háttérszálon.
fn kepek_mappa() -> PathBuf {
    crate::beallitas_tar::rendszermappak_feloldasa()
        .mypics
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."))
                .join("Pictures")
        })
}
impl super::super::Kezelo {
    /// A háttérkép célképe a kérés pillanatában; nézőben és futó művelet mellett nincs.
    pub(in crate::felulet) fn hatterkep_rogzites(&self, app: &AppWindow) -> Option<PathBuf> {
        if self.athelyezes.hatterkep_fut.is_some() || app.get_nezo_nyitva() {
            return None;
        }
        self.kijeloles.kijelolt().first().and_then(|&id| {
            let allapot = self.allapot.borrow();
            allapot.fotok.get(id).map(|foto| foto.ut.clone())
        })
    }

    /// Az elsőnek kijelölt (kattintott) kép a cél; nézőben a pont szürke, ahogy a PicasaPyban.
    pub(in crate::felulet) fn hatterkep_keres(&mut self, app: &AppWindow) {
        let Some(cel) = self.hatterkep_rogzites(app) else {
            return;
        };
        self.hatterkep_keres_ut(app, cel);
    }

    /// A megerősítő ablak megnyitása adott képúttal (sorból indításhoz is).
    pub(in crate::felulet) fn hatterkep_keres_ut(&mut self, app: &AppWindow, cel: PathBuf) {
        if self.athelyezes.hatterkep_fut.is_some() || cel.as_os_str().is_empty() {
            return;
        }
        self.athelyezes.hatterkep_cel = Some(cel);
        let allapot = app.global::<HatterkepAllapot>();
        allapot.set_fokusz(0);
        allapot.set_nyitva(true);
    }
    pub(in crate::felulet) fn hatterkep_valasz(&mut self, app: &AppWindow, elfogadva: bool) {
        app.global::<HatterkepAllapot>().set_nyitva(false);
        let Some(forras) = self.athelyezes.hatterkep_cel.take() else {
            return;
        };
        if !elfogadva {
            return;
        }
        app.global::<HatterkepAllapot>().set_fut(true);
        crate::menusor_felulet::frissits(app);
        let kepek = self.athelyezes.hatterkep_kepek.clone();
        let beallito = self.athelyezes.hatterkep_beallito;
        let gyorstar = self.gyorstar.clone();
        let (ki, be) = mpsc::channel();
        let szal = std::thread::spawn(move || {
            let _ = ki.send(hatterkep_munka(
                &forras,
                &kepek,
                gyorstar.as_deref(),
                beallito,
            ));
        });
        self.athelyezes.hatterkep_fut = Some(be);
        self.athelyezes.hatterkep_szal = Some(szal);
    }
}
fn hatterkep_munka(
    forras: &Path,
    kepek: &Option<PathBuf>,
    gyorstar: Option<&Path>,
    beallito: Option<fn(&Path) -> Option<&'static str>>,
) -> HatterEredmeny {
    // A Hátterek a kollázs célmappájának szomszédja, nyelv szerint.
    let ertek = |kulcs: &str| gyorstar.and_then(|g| crate::beallitas_tar::ertek(g, kulcs));
    let magyar =
        ertek("general/language").is_none_or(|nyelv| nyelv.trim().to_lowercase().starts_with("hu"));
    let mappa = match ertek("collage/outputDir").filter(|cel| !cel.trim().is_empty()) {
        Some(cel) => {
            let cel = PathBuf::from(cel);
            let szulo = cel.parent().map(Path::to_path_buf).unwrap_or(cel);
            crate::hatterkep::hatterek_mappa_szomszed(&szulo, magyar)
        }
        None => {
            let kepek = kepek.clone().unwrap_or_else(kepek_mappa);
            crate::hatterkep::hatterek_mappa(&kepek, magyar)
        }
    };
    let bmp = crate::hatterkep::hatterkep_irasa(forras, &mappa)?;
    let beallit = beallito.unwrap_or(crate::hatterkep::beallitas);
    match beallit(&bmp) {
        Some(eszkoz) => Ok(eszkoz),
        None => Err(format!(
            "A kép elkészült itt: {} - az asztali háttérképet viszont nem sikerült magától beállítani.",
            bmp.display()
        )),
    }
}
impl AthelyezesKezelo {
    pub(super) fn hatterkep_utem(&mut self, app: &AppWindow) {
        let Some(be) = self.hatterkep_fut.take() else {
            return;
        };
        let eredmeny = match be.try_recv() {
            Ok(eredmeny) => eredmeny,
            Err(TryRecvError::Empty) => {
                self.hatterkep_fut = Some(be);
                return;
            }
            Err(TryRecvError::Disconnected) => Err("A háttérkép beállítása megszakadt.".into()),
        };
        app.global::<HatterkepAllapot>().set_fut(false);
        crate::menusor_felulet::frissits(app);
        match eredmeny {
            Ok(eszkoz) => {
                let sav = app.global::<HibasavAllapot>();
                let uzenet = format!("Az asztali háttérkép beállítva ({eszkoz}).");
                sav.set_ertesites_szoveg(uzenet.clone().into());
                sav.set_szoveg(uzenet.into());
            }
            Err(hiba) => {
                app.global::<HibasavAllapot>().set_szoveg(hiba.into());
            }
        }
    }
}
pub(super) fn bekot(
    app: &AppWindow,
    felulet_ki: &std::sync::mpsc::Sender<super::super::racs_felulet::FeluletiEsemeny>,
) {
    let ki = felulet_ki.clone();
    app.global::<HatterkepAllapot>()
        .on_valasz(move |elfogadva| {
            let _ =
                ki.send(super::super::racs_felulet::FeluletiEsemeny::HatterkepValasz(elfogadva));
        });
}
pub(super) type HatterFutas = Receiver<HatterEredmeny>;
#[cfg(test)]
#[path = "hatterkep_930_kep_tesztek.rs"]
mod kep_tesztek;
#[cfg(test)]
mod tesztek {
    use crate::felulet::racs_tesztek::Proba;
    use crate::felulet_generalt::HatterkepAllapot;
    use crate::HibasavAllapot;
    use slint::platform::Key;
    use slint::ComponentHandle;
    use std::path::{Path, PathBuf};
    type Eredmeny = Result<(), String>;
    fn hiba(e: impl std::fmt::Display) -> String {
        e.to_string()
    }
    pub(super) struct Kornyezet {
        pub(super) p: Proba,
        gyoker: PathBuf,
        kepek: PathBuf,
    }
    impl Drop for Kornyezet {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.gyoker);
        }
    }
    impl Kornyezet {
        pub(super) fn uj(
            nev: &str,
            beallito: fn(&Path) -> Option<&'static str>,
        ) -> Result<Self, String> {
            let gyoker = std::env::temp_dir()
                .join(format!("pr-hatterkep-felulet-{nev}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&gyoker);
            let album = gyoker.join("album");
            let kepek = gyoker.join("Kepek");
            std::fs::create_dir_all(&album).map_err(hiba)?;
            std::fs::create_dir_all(&kepek).map_err(hiba)?;
            let forras = album.join("kep.jpg");
            image::RgbImage::from_pixel(16, 8, image::Rgb([200, 30, 30]))
                .save(&forras)
                .map_err(hiba)?;
            let mut p = Proba::uj(680)?;
            p.kezelo.allapot.borrow_mut().fotok[0].ut = forras;
            p.kezelo.athelyezes.hatterkep_kepek = Some(kepek.clone());
            p.kezelo.athelyezes.hatterkep_beallito = Some(beallito);
            Ok(Self { p, gyoker, kepek })
        }
        fn bmp(&self) -> PathBuf {
            self.kepek
                .join("Picasa")
                .join("Hátterek")
                .join("picasabackground.bmp")
        }
        pub(super) fn nyit(&mut self) -> Eredmeny {
            self.p.kep_kattintas(0, &[])?;
            self.p.kezelo.utem(&self.p.app);
            assert!(
                crate::menusor_felulet::elerheto(&self.p.app, "menuCreateWallpaper"),
                "szürke a háttérkép menüpontja"
            );
            self.p
                .menupont_kattintas("menuCreateRoot", "menuCreateWallpaper")?;
            self.p.kezelo.utem(&self.p.app);
            assert!(
                self.p.app.global::<HatterkepAllapot>().get_nyitva(),
                "a megerősítő ablak nem nyílt meg"
            );
            Ok(())
        }
        pub(super) fn var_uzenetre(&mut self) -> Eredmeny {
            for _ in 0..500 {
                self.p.kezelo.utem(&self.p.app);
                if !self
                    .p
                    .app
                    .global::<HibasavAllapot>()
                    .get_szoveg()
                    .is_empty()
                {
                    return Ok(());
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err("nem érkezett üzenet".to_owned())
        }
    }
    #[test]
    fn a_menu_enterre_beallitja_a_hatterkepet() -> Eredmeny {
        let mut kor = Kornyezet::uj("enter", |_| Some("gsettings"))?;
        kor.nyit()?;
        kor.p.billentyu(Key::Return);
        assert!(!kor.p.app.global::<HatterkepAllapot>().get_nyitva());
        kor.var_uzenetre()?;
        assert!(kor.bmp().is_file(), "a BMP nem készült el");
        let uzenet = kor.p.app.global::<HibasavAllapot>().get_szoveg();
        assert_eq!(
            uzenet.as_str(),
            "Az asztali háttérkép beállítva (gsettings)."
        );
        assert_eq!(
            kor.p
                .app
                .global::<HibasavAllapot>()
                .get_ertesites_szoveg()
                .as_str(),
            uzenet.as_str()
        );
        Ok(())
    }
    #[test]
    fn kilepeskor_a_megkezdett_hatterkep_befejezodik() -> Eredmeny {
        let mut kor = Kornyezet::uj("kilepes", |bmp| {
            std::thread::sleep(std::time::Duration::from_millis(300));
            std::fs::write(bmp.with_file_name("beallitva"), b"").ok()?;
            Some("gsettings")
        })?;
        kor.nyit()?;
        kor.p.billentyu(Key::Return);
        for _ in 0..50 {
            if kor.p.kezelo.athelyezes.hatterkep_szal.is_some() {
                break;
            }
            kor.p.kezelo.utem(&kor.p.app);
        }
        assert!(kor.p.kezelo.athelyezes.hatterkep_szal.is_some());
        // a program kilépésekor a kezelő megszűnik
        kor.p.kezelo.athelyezes = Default::default();
        assert!(kor.bmp().is_file(), "a BMP nem készült el");
        assert!(
            kor.bmp().with_file_name("beallitva").is_file(),
            "a beállítás félbeszakadt"
        );
        Ok(())
    }
    #[test]
    fn az_esc_es_a_nem_gomb_nem_allit_be() -> Eredmeny {
        let mut kor = Kornyezet::uj("esc", |_| Some("gsettings"))?;
        kor.nyit()?;
        kor.p.billentyu(Key::Escape);
        kor.p.kezelo.utem(&kor.p.app);
        assert!(!kor.p.app.global::<HatterkepAllapot>().get_nyitva());
        assert!(
            kor.p.kezelo.athelyezes.hatterkep_fut.is_none(),
            "Esc után szál indult"
        );
        assert!(!kor.bmp().exists(), "Esc után BMP készült");
        kor.nyit()?;
        kor.p.kattint(636.0, 377.0, &[]);
        kor.p.kezelo.utem(&kor.p.app);
        assert!(!kor.p.app.global::<HatterkepAllapot>().get_nyitva());
        assert!(
            kor.p.kezelo.athelyezes.hatterkep_fut.is_none(),
            "Nem után szál indult"
        );
        assert!(!kor.bmp().exists(), "Nem után BMP készült");
        kor.nyit()?;
        kor.p.billentyu(Key::Tab);
        kor.p.billentyu(Key::Return);
        kor.p.kezelo.utem(&kor.p.app);
        assert!(!kor.p.app.global::<HatterkepAllapot>().get_nyitva());
        assert!(
            kor.p.kezelo.athelyezes.hatterkep_fut.is_none(),
            "Enter a Nemen szálat indított"
        );
        assert!(!kor.bmp().exists(), "Enter a Nemen BMP-t készített");
        kor.nyit()?;
        kor.p.kattint(100.0, 100.0, &[]);
        kor.p.kezelo.utem(&kor.p.app);
        assert!(!kor.p.app.global::<HatterkepAllapot>().get_nyitva());
        assert!(
            kor.p.kezelo.athelyezes.hatterkep_fut.is_none(),
            "kívül kattintva szál indult"
        );
        assert!(!kor.bmp().exists(), "kívül kattintva BMP készült");
        Ok(())
    }
    #[test]
    fn a_kudarc_uzenete_a_bmp_utjat_is_mutatja() -> Eredmeny {
        let mut kor = Kornyezet::uj("kudarc", |_| None)?;
        kor.nyit()?;
        kor.p.billentyu(Key::Tab);
        assert_eq!(kor.p.app.global::<HatterkepAllapot>().get_fokusz(), 1);
        kor.p.billentyu(Key::Tab);
        kor.p.billentyu(Key::Return);
        kor.var_uzenetre()?;
        let uzenet = kor.p.app.global::<HibasavAllapot>().get_szoveg();
        assert_eq!(
            uzenet.as_str(),
            format!(
                "A kép elkészült itt: {} - az asztali háttérképet viszont nem sikerült magától beállítani.",
                kor.bmp().display()
            )
        );
        assert!(kor.bmp().is_file());
        Ok(())
    }
    #[test]
    fn a_sikertelen_beallitas_utan_a_menupont_ujra_el() -> Eredmeny {
        let mut kor = Kornyezet::uj("kudarc-ujra-el", |_| None)?;
        kor.nyit()?;
        kor.p.billentyu(Key::Return);
        kor.var_uzenetre()?;
        assert!(
            crate::menusor_felulet::elerheto(&kor.p.app, "menuCreateWallpaper"),
            "sikertelen beállítás után szürke maradt a menüpont"
        );
        // nem csak a jelzés él: a pont újra megnyitja a megerősítő ablakot
        kor.p
            .menupont_kattintas("menuCreateRoot", "menuCreateWallpaper")?;
        kor.p.kezelo.utem(&kor.p.app);
        assert!(
            kor.p.app.global::<HatterkepAllapot>().get_nyitva(),
            "sikertelen beállítás után a menüpont nem nyit újra"
        );
        kor.p.billentyu(Key::Escape);
        kor.p.kezelo.utem(&kor.p.app);
        assert!(!kor.p.app.global::<HatterkepAllapot>().get_nyitva());
        Ok(())
    }
    #[test]
    fn kijeloles_nelkul_a_menupont_szurke() -> Eredmeny {
        let mut kor = Kornyezet::uj("szurke", |_| Some("gsettings"))?;
        kor.p.kezelo.utem(&kor.p.app);
        assert!(
            !crate::menusor_felulet::elerheto(&kor.p.app, "menuCreateWallpaper"),
            "kijelölés nélkül is elérhető a menüpont"
        );
        kor.p.kep_kattintas(0, &[])?;
        kor.p.kezelo.utem(&kor.p.app);
        assert!(crate::menusor_felulet::elerheto(
            &kor.p.app,
            "menuCreateWallpaper"
        ));
        kor.p.app.set_nezo_nyitva(true);
        assert!(
            !crate::menusor_felulet::elerheto(&kor.p.app, "menuCreateWallpaper"),
            "nézőben is elérhető a menüpont"
        );
        Ok(())
    }
    #[test]
    fn a_gomb_kattintasa_tobbes_kijelolesnel_az_elsonek_kattintottat_allitja() -> Eredmeny {
        let mut kor = Kornyezet::uj("gomb", |_| Some("gsettings"))?;
        let masodik = kor.gyoker.join("album/masodik.jpg");
        image::RgbImage::from_pixel(8, 8, image::Rgb([30, 30, 200]))
            .save(&masodik)
            .map_err(hiba)?;
        kor.p.kezelo.allapot.borrow_mut().fotok[1].ut = masodik;
        // a kattintás sorrendje a rácsénak a fordítottja
        kor.p.kep_kattintas(1, &[])?;
        kor.p.kep_kattintas(0, &[Key::Control])?;
        kor.p.kezelo.utem(&kor.p.app);
        kor.p
            .menupont_kattintas("menuCreateRoot", "menuCreateWallpaper")?;
        kor.p.kezelo.utem(&kor.p.app);
        assert!(kor.p.app.global::<HatterkepAllapot>().get_nyitva());
        kor.p.kattint(538.0, 377.0, &[]);
        kor.var_uzenetre()?;
        let bajtok = std::fs::read(kor.bmp()).map_err(hiba)?;
        let szel = i32::from_le_bytes(bajtok[18..22].try_into().map_err(hiba)?);
        assert_eq!(szel, 8, "nem az elsőnek kattintott kép ment háttérnek");
        Ok(())
    }
    #[test]
    fn a_video_a_feluletrol_hibat_ad() -> Eredmeny {
        let mut kor = Kornyezet::uj("video", |_| Some("gsettings"))?;
        let film = kor.gyoker.join("album/film.mp4");
        std::fs::write(&film, b"nem video").map_err(hiba)?;
        kor.p.kezelo.allapot.borrow_mut().fotok[0].ut = film;
        // a PicasaPy tétele videónál is élő (a `nyit` ezt is nézi), a hiba a megerősítés után jön
        kor.nyit()?;
        kor.p.billentyu(Key::Return);
        kor.var_uzenetre()?;
        let uzenet = kor.p.app.global::<HibasavAllapot>().get_szoveg();
        assert!(
            uzenet.contains("a kép nem olvasható"),
            "videóra üzenet: {uzenet}"
        );
        assert!(!kor.bmp().exists(), "videóra BMP készült");
        Ok(())
    }
    fn lassu_beallito(_: &Path) -> Option<&'static str> {
        std::thread::sleep(std::time::Duration::from_millis(300));
        Some("gsettings")
    }
    #[test]
    fn a_hatterkep_futas_kozben_a_menu_szurke() -> Eredmeny {
        let mut kor = Kornyezet::uj("futas-szurke", lassu_beallito)?;
        kor.nyit()?;
        kor.p.billentyu(Key::Return);
        assert!(
            !crate::menusor_felulet::elerheto(&kor.p.app, "menuCreateWallpaper"),
            "futó háttérkép-beállítás közben elérhető maradt a menüpont"
        );
        kor.var_uzenetre()?;
        assert!(crate::menusor_felulet::elerheto(
            &kor.p.app,
            "menuCreateWallpaper"
        ));
        Ok(())
    }
}
