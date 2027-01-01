//! A „Mappa tulajdonságai” ablak (#968) a felületen: valódi egér- és billentyűesemények, ideiglenes
//! képtáron. Az elvárt viselkedés és a kiírt ini a futtatott PicasaPy mérése
//! (`referencia/picasapy-mappa-tulajdonsag/meres.txt`).

use std::fs;
use std::path::{Path, PathBuf};

use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model, SharedString};

use super::super::mappa_felulet::tesztek::Kornyezet;
use super::Lepes;
use super::Szakasz;
use crate::{AthelyezesLap, HibasavAllapot, UjMappaAllapot};

type Eredmeny = Result<(), Box<dyn std::error::Error>>;

// a párbeszéd vezérlőinek közepe 1000x680-as ablakban (`referencia/picasapy-mappa-tulajdonsag/`)
const NEV: (f32, f32) = (603.0, 231.0);
const DATUM: (f32, f32) = (473.0, 265.0);
const AUTOMATIKUS: (f32, f32) = (615.0, 265.0);
const JELOLO: (f32, f32) = (439.0, 295.0);
const ZENE_UTJA: (f32, f32) = (549.0, 319.0);
const TALLOZAS: (f32, f32) = (737.0, 319.0);
const HELY: (f32, f32) = (533.0, 351.0);
const LEIRAS: (f32, f32) = (533.0, 400.0);
const OK: (f32, f32) = (644.0, 472.0);
const MEGSE: (f32, f32) = (736.0, 472.0);

/// A mérés mezői egy mappa ini-jében, a kép szakaszával együtt.
const TELJES: &str = "[Picasa]\nname=Nyári képek\ndate=45485.000000\nusemusic=1\n\
                      music=/zene/dal.mp3\nlocation=Balaton\ndescription=Nyári képek\n\
                      [a.jpg]\nstar=yes\n";

struct Minta {
    k: Kornyezet,
    mappa: PathBuf,
}

impl Minta {
    fn uj(ini: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let k = Kornyezet::uj()?;
        let mappa = k.mappa("Nyári képek");
        fs::write(mappa.join(".picasa.ini"), ini)?;
        Ok(Self { k, mappa })
    }

    fn mezok(&self) -> UjMappaAllapot<'_> {
        self.k.p.app.global::<UjMappaAllapot>()
    }

    fn ini(&self) -> std::io::Result<String> {
        fs::read_to_string(self.mappa.join(".picasa.ini"))
    }

    fn sor_y(&mut self, ut: &Path) -> Result<f32, Box<dyn std::error::Error>> {
        self.k.p.menut_rajzol();
        let sor = self.k.sor(ut)?;
        Ok(self.k.p.app.get_mappafejlec_y() + 33.0 + 22.0 * sor as f32)
    }

    fn kattint(&mut self, (x, y): (f32, f32)) {
        self.k.p.menut_rajzol();
        self.k.p.kattint(x, y, &[]);
        self.k.p.kezelo.utem(&self.k.p.app);
    }

    fn duplan_a_soron(&mut self, ut: &Path) -> Eredmeny {
        let y = self.sor_y(ut)?;
        self.k.p.kattint(80.0, y, &[]);
        self.k.p.menut_rajzol();
        self.k.p.kattint(80.0, y, &[]);
        Ok(())
    }

    fn billentyu(&mut self, szoveg: impl Into<SharedString>) {
        let text: SharedString = szoveg.into();
        let ablak = self.k.p.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
        self.k.p.kezelo.utem(&self.k.p.app);
        self.k.p.menut_rajzol();
    }

    fn gepel(&mut self, szoveg: &str) {
        for betu in szoveg.chars() {
            self.billentyu(betu.to_string());
        }
    }

    /// A mezőbe kattintás után a teljes tartalom cseréje.
    fn atir(&mut self, mezo: (f32, f32), szoveg: &str) {
        self.kattint(mezo);
        let ablak = self.k.p.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: Key::Control.into(),
        });
        ablak.dispatch_event(WindowEvent::KeyPressed { text: "a".into() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: "a".into() });
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: Key::Control.into(),
        });
        if szoveg.is_empty() {
            self.billentyu(Key::Delete);
        } else {
            self.gepel(szoveg);
        }
    }

    /// Fanézetben a mappa ágát kinyitja.
    fn kinyit(&mut self, mappa: &Path) {
        let mut oldalsav = self.k.p.kezelo.oldalsav_kezelo.borrow_mut();
        oldalsav.modell.reveal_path_belso(&mappa.to_string_lossy());
        oldalsav.szinkronizal(&self.k.p.app);
    }

    fn lap(&self) -> AthelyezesLap {
        self.k.lap()
    }

    fn var_nyitva(&mut self) -> Eredmeny {
        self.k.var("a tulajdonságok ablaka", |k| {
            k.lap() == AthelyezesLap::UjMappa
        })?;
        self.k.p.menut_rajzol();
        Ok(())
    }

    /// Megvárja a mentést: az ablak bezárul.
    fn var_bezarva(&mut self) -> Eredmeny {
        self.k
            .var("az ablak bezárása", |k| k.lap() == AthelyezesLap::Nincs)
    }

    /// Megvárja, hogy a mentő szál végezzen, akár nyitva marad az ablak, akár nem.
    fn var_mentes_vegen(&mut self) -> Eredmeny {
        self.k.var("a mentés vége", |k| {
            !matches!(&k.p.kezelo.athelyezes.szakasz,
                Szakasz::Tulajdonsag(lepes) if matches!(**lepes, Lepes::Mentes { .. }))
        })
    }

    fn nyit(&mut self) -> Eredmeny {
        let mappa = self.mappa.clone();
        self.duplan_a_soron(&mappa)?;
        self.var_nyitva()
    }

    fn fejlec_leirasa(&self, nev: &str) -> Option<String> {
        let sorok = self.k.p.app.get_sorok();
        sorok
            .iter()
            .find(|sor| sor.fejlec && sor.nev == nev)
            .map(|sor| sor.leiras.to_string())
    }
}

/// A mentett zeneút: Windowson a PicasaPy is a rendszer elválasztójával írja ki.
fn mentett_ut(ut: &str) -> String {
    if cfg!(windows) {
        ut.replace('/', "\\")
    } else {
        ut.to_owned()
    }
}

#[test]
fn a_dupla_kattintas_a_mappasoron_a_tarolt_adatokkal_nyit_es_a_nev_ki_van_jelolve() -> Eredmeny {
    let mut m = Minta::uj(TELJES)?;

    m.nyit()?;

    let mezok = m.mezok();
    assert!(mezok.get_meglevo_mappa());
    assert_eq!(mezok.get_nev(), "Nyári képek");
    assert_eq!(mezok.get_datum(), "2024. 07. 12.");
    assert!(mezok.get_zene_be());
    assert_eq!(mezok.get_zene(), "/zene/dal.mp3");
    assert_eq!(mezok.get_hely(), "Balaton");
    assert_eq!(mezok.get_leiras(), "Nyári képek");
    // a kijelölt nevet az első leütés cseréli
    m.gepel("x");
    assert_eq!(m.mezok().get_nev(), "x");
    Ok(())
}

#[test]
fn a_helyi_menu_es_a_mappa_menu_tetele_is_a_tulajdonsagokat_nyitja() -> Eredmeny {
    let mut m = Minta::uj(TELJES)?;
    let mappa = m.mappa.clone();

    m.k.jobb_kattintas_a_soron(&mappa)?;
    m.k.nyitott_tetel("folderMenuEditDescription")?;
    m.var_nyitva()?;
    assert_eq!(m.mezok().get_nev(), "Nyári képek");
    m.kattint(MEGSE);
    m.var_bezarva()?;

    m.k.bal_kattintas_a_soron(&mappa)?;
    m.k.mappa_menu();
    m.k.nyitott_tetel("menuFolderEditDescription")?;
    m.var_nyitva()?;
    assert_eq!(m.mezok().get_nev(), "Nyári képek");
    Ok(())
}

#[test]
fn a_fanezetben_a_gyerekes_sor_duplaja_az_agat_valtja_a_gyerektelen_az_ablakot() -> Eredmeny {
    let mut m = Minta::uj(TELJES)?;
    let mappa = m.mappa.clone();
    let level = mappa.join("Al");
    m.k.p
        .app
        .invoke_nezet_menu_valasztva("menuViewTreeView".into());
    m.k.p.kezelo.utem(&m.k.p.app);
    m.kinyit(&mappa);

    m.duplan_a_soron(&mappa)?;
    m.k.p.kezelo.utem(&m.k.p.app);
    assert_eq!(m.lap(), AthelyezesLap::Nincs, "a gyerekes sor ne nyisson");

    m.kinyit(&mappa);
    m.duplan_a_soron(&level)?;
    m.var_nyitva()?;
    assert_eq!(m.mezok().get_nev(), "Al");
    Ok(())
}

#[test]
fn a_megse_es_az_esc_semmit_nem_ir() -> Eredmeny {
    let mut m = Minta::uj(TELJES)?;
    for lezaras in [false, true] {
        m.nyit()?;
        m.atir(NEV, "Másik");
        m.atir(HELY, "Tihany");
        m.atir(LEIRAS, "Új leírás");
        m.kattint(JELOLO);
        if lezaras {
            m.billentyu(Key::Escape);
        } else {
            m.kattint(MEGSE);
        }
        m.var_bezarva()?;
        assert_eq!(m.ini()?, TELJES);
        assert!(!m.mappa.join(".picasa.ini.bak").exists());
        assert!(m.mappa.is_dir());
    }
    Ok(())
}

#[test]
fn az_ok_a_picasapy_alakjaban_ment_a_fejlec_es_az_index_frissul_es_ujranyitva_megvan() -> Eredmeny {
    let mut m = Minta::uj(TELJES)?;
    let index_ut = m.k.gyorstar.join(crate::munkasok::INDEX_FAJL);
    let mappak = pr_scan::fa_beolvas_kizarasokkal(&m.k.gyoker, &[]);
    pr_index::Index::megnyit(&index_ut)?.frissit(&mappak)?;
    m.nyit()?;

    m.atir(DATUM, "2019. 03. 05.");
    m.atir(HELY, "Tihany");
    m.atir(LEIRAS, "Új leírás");
    m.kattint(JELOLO);
    m.kattint(OK);
    m.var_bezarva()?;

    assert_eq!(
        m.ini()?,
        format!(
            "[Picasa]\nname=Nyári képek\ndate=43529.000000\nmusic={}\n\
             location=Tihany\ndescription=Új leírás\n[a.jpg]\nstar=yes\n",
            mentett_ut("/zene/dal.mp3")
        )
    );
    assert_eq!(
        m.fejlec_leirasa("Nyári képek").as_deref(),
        Some("Új leírás")
    );
    let index = pr_index::Index::megnyit(&index_ut)?;
    let datum = index
        .mappa_rendezesi_sorok(false)?
        .into_iter()
        .find(|sor| Path::new(&sor.ut) == m.mappa)
        .and_then(|sor| sor.datum);
    assert_eq!(datum.as_deref(), Some("2019-03-05"));

    // újranyitás: a lemezről olvassa vissza, mint újraindítás után
    m.nyit()?;
    let mezok = m.mezok();
    assert_eq!(mezok.get_datum(), "2019. 03. 05.");
    assert!(!mezok.get_zene_be());
    assert_eq!(mezok.get_zene(), mentett_ut("/zene/dal.mp3").as_str());
    assert_eq!(mezok.get_leiras(), "Új leírás");
    Ok(())
}

#[test]
fn az_automatikus_datum_gomb_es_az_ures_mezok_torlik_a_kulcsokat() -> Eredmeny {
    let mut m = Minta::uj(TELJES)?;
    m.nyit()?;

    m.kattint(AUTOMATIKUS);
    assert_eq!(m.mezok().get_datum(), "");
    m.atir(ZENE_UTJA, "");
    m.kattint(JELOLO);
    m.atir(HELY, "");
    m.atir(LEIRAS, "");
    m.kattint(OK);
    m.var_bezarva()?;

    assert_eq!(m.ini()?, "[Picasa]\nname=Nyári képek\n[a.jpg]\nstar=yes\n");
    Ok(())
}

#[test]
fn hibas_datummal_sem_az_enter_sem_az_ok_nem_ment() -> Eredmeny {
    let mut m = Minta::uj(TELJES)?;
    m.nyit()?;

    m.atir(DATUM, "nem datum");
    m.billentyu(Key::Return);
    m.kattint(OK);
    m.var_mentes_vegen()?;

    assert_eq!(m.lap(), AthelyezesLap::UjMappa);
    assert_eq!(m.mezok().get_datum(), "nem datum");
    assert_eq!(m.ini()?, TELJES);
    Ok(())
}

#[test]
fn az_atnevezes_a_mappat_a_sort_es_a_kijelolest_is_atviszi() -> Eredmeny {
    let mut m = Minta::uj(TELJES)?;
    let regi = m.mappa.clone();
    let uj = regi.with_file_name("Őszi képek");
    m.k.bal_kattintas_a_soron(&regi)?;
    m.nyit()?;

    m.gepel("Őszi képek");
    m.billentyu(Key::Return);
    m.var_bezarva()?;
    m.mappa = uj.clone();

    assert!(!regi.exists());
    assert!(uj.join("a.jpg").is_file());
    assert!(uj.join("Al").join("c.jpg").is_file());
    assert!(m
        .ini()?
        .starts_with("[Picasa]\nname=Őszi képek\ndate=45485.000000\n"));
    let sor = m.k.sor(&uj)?;
    let sorok = m.k.p.app.get_mappak();
    let elem = sorok.row_data(sor).ok_or("nincs sor")?;
    assert_eq!(elem.nev, "Őszi képek");
    assert_eq!(m.k.p.app.get_aktiv_mappa(), i32::try_from(sor)?);
    assert_eq!(
        m.fejlec_leirasa("Őszi képek").as_deref(),
        Some("Nyári képek")
    );
    Ok(())
}

#[test]
fn a_foglalt_nevre_hibaablak_nyilik_es_a_tulajdonsagok_nyitva_maradnak() -> Eredmeny {
    let mut m = Minta::uj(TELJES)?;
    m.nyit()?;

    m.gepel("Cél mappa");
    m.billentyu(Key::Return);
    m.var_mentes_vegen()?;

    assert_eq!(m.mezok().get_hiba(), "Ilyen nevű mappa már létezik.");
    assert_eq!(m.lap(), AthelyezesLap::UjMappa);
    // a hibaablak a következő kirajzolással jön létre, és magához veszi a billentyűzetet
    m.k.p.menut_rajzol();
    // az Esc csak a hibaablakot zárja
    m.billentyu(Key::Escape);
    assert_eq!(m.mezok().get_hiba(), "");
    assert_eq!(m.lap(), AthelyezesLap::UjMappa);
    assert_eq!(m.mezok().get_nev(), "Cél mappa");
    assert_eq!(m.ini()?, TELJES);
    // a fókusz visszakerült a névmezőbe: a következő Esc az ablakot zárja
    m.billentyu(Key::Escape);
    assert_eq!(m.lap(), AthelyezesLap::Nincs);
    Ok(())
}

#[test]
fn ha_a_leiras_nem_irhato_az_ablak_bezarul_es_a_hibasav_szol() -> Eredmeny {
    let mut m = Minta::uj(TELJES)?;
    // a mentés előtti biztonsági másolat helyén mappa áll: az ini nem írható át
    fs::create_dir(m.mappa.join(".picasa.ini.bak"))?;
    m.nyit()?;
    let fejlec_elotte = m.fejlec_leirasa("Nyári képek");

    m.atir(LEIRAS, "Új leírás");
    m.kattint(OK);
    m.var_bezarva()?;

    assert_eq!(m.ini()?, TELJES);
    let hiba = m.k.p.app.global::<HibasavAllapot>().get_szoveg();
    assert!(hiba.contains(".picasa.ini"), "{hiba}");
    assert_eq!(m.fejlec_leirasa("Nyári képek"), fejlec_elotte);
    Ok(())
}

#[test]
fn az_atnevezes_utani_leiras_irasihibaja_bezar_es_a_hibasavra_kerul() -> Eredmeny {
    let mentesi_ini = TELJES.replace("name=Nyári képek", "name=Őszi képek");
    let mut m = Minta::uj(&mentesi_ini)?;
    fs::create_dir(m.mappa.join(".picasa.ini.bak"))?;
    m.nyit()?;

    m.gepel("Őszi képek");
    m.atir(LEIRAS, "Új leírás");
    m.kattint(OK);
    m.var_bezarva()?;
    m.mappa = m.mappa.with_file_name("Őszi képek");

    assert!(!m.k.gyoker.join("Nyári képek").exists());
    assert!(m.mappa.is_dir(), "az átnevezett mappa hiányzik");
    assert_eq!(m.ini()?, mentesi_ini, "a hibás leírás részlegesen íródott");
    let hiba = m.k.p.app.global::<HibasavAllapot>().get_szoveg();
    assert!(hiba.contains(".picasa.ini"), "{hiba}");
    assert!(
        m.mezok().get_hiba().is_empty(),
        "az ablak külön hibaablakot nyitott"
    );
    Ok(())
}

#[test]
fn a_nevsor_irasanak_hibajanal_az_ablak_nyitva_marad() -> Eredmeny {
    let masik = TELJES.replace("name=Nyári képek", "name=régi");
    let mut m = Minta::uj(&masik)?;
    fs::create_dir(m.mappa.join(".picasa.ini.bak"))?;
    m.nyit()?;

    m.atir(LEIRAS, "Új leírás");
    m.kattint(OK);
    m.var_mentes_vegen()?;

    assert_eq!(m.lap(), AthelyezesLap::UjMappa);
    assert_eq!(m.ini()?, masik);
    let hiba = m.k.p.app.global::<HibasavAllapot>().get_szoveg();
    assert!(hiba.contains(".picasa.ini"), "{hiba}");
    Ok(())
}

#[test]
fn a_tallozas_a_valasztott_zenefajlt_a_mezobe_irja_es_a_mentes_kiirja() -> Eredmeny {
    let mut m = Minta::uj(TELJES)?;
    m.k.p.kezelo.athelyezes.zene.valaszto =
        std::sync::Arc::new(|_| Ok(Some(PathBuf::from("/zene/uj.mp3"))));
    m.nyit()?;

    m.kattint(TALLOZAS);
    m.k.var("a választott zene", |k| {
        k.p.app.global::<UjMappaAllapot>().get_zene() == "/zene/uj.mp3"
    })?;
    m.kattint(OK);
    m.var_bezarva()?;

    let sor = format!("music={}\n", mentett_ut("/zene/uj.mp3"));
    assert!(m.ini()?.contains(&sor), "{}", m.ini()?);
    Ok(())
}

#[test]
fn a_kezi_datum_mentese_azonnal_atrendezi_a_mappalistat() -> Eredmeny {
    let mut m = Minta::uj(TELJES)?;
    let (nyar, cel) = (m.mappa.clone(), m.k.mappa("Cél mappa"));
    // mint induláskor a programban: index a képtárról, és a mappalista abból rendeződik
    let index_ut = m.k.gyorstar.join(crate::munkasok::INDEX_FAJL);
    let mappak = pr_scan::fa_beolvas_kizarasokkal(&m.k.gyoker, &[]);
    pr_index::Index::megnyit(&index_ut)?.frissit(&mappak)?;
    let sorok = pr_index::Index::megnyit(&index_ut)?.mappa_rendezesi_sorok(false)?;
    m.k.p
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .alkalmaz_nezet_adat(&m.k.p.app, sorok);
    // a 2024-es kézi dátum a frissen készült mappák alá rendezi
    assert!(m.k.sor(&nyar)? > m.k.sor(&cel)?);
    m.duplan_a_soron(&nyar)?;
    m.var_nyitva()?;

    m.atir(DATUM, "2099. 01. 01.");
    m.kattint(OK);
    m.var_bezarva()?;

    assert!(m.k.sor(&nyar)? < m.k.sor(&cel)?);
    Ok(())
}

// ---- felülethűség a PicasaPy offscreen képeivel ----

use image::{imageops::crop_imm, RgbImage};
use std::io::Write;
use std::sync::Arc;

/// A PicasaPy-mérés ini-je (`tests/mappa_tulajdonsag_kep_picasapy.py`).
const MERESI_INI: &str = "[Picasa]\nname=2024-nyar\ndate=45485.000000\nusemusic=1\n\
                          music=/zene/dal.mp3\nlocation=Balaton\ndescription=Nyári képek\n";

/// A PicasaPy-mérés képtára és mintaképei.
fn meresi_minta() -> Result<Minta, Box<dyn std::error::Error>> {
    let egy = crate::kepernyokep::picasapy_referencia_fajl("picasapy-nezo-627/minta.jpg")?;
    let ketto = crate::kepernyokep::picasapy_referencia_fajl("picasapy-diavetites-638/minta.jpg")?;
    let k = Kornyezet::felepitve(|gyoker| {
        let (nyar, tel) = (gyoker.join("2024-nyar"), gyoker.join("2025-tel"));
        fs::create_dir_all(&nyar)?;
        fs::create_dir_all(&tel)?;
        fs::copy(&egy, nyar.join("a.jpg"))?;
        fs::copy(&ketto, nyar.join("b.jpg"))?;
        fs::copy(&ketto, tel.join("c.jpg"))?;
        fs::write(nyar.join(".picasa.ini"), MERESI_INI)?;
        Ok(())
    })?;
    let mappa = k.mappa("2024-nyar");
    Ok(Minta { k, mappa })
}

impl Minta {
    /// Az ablak képe a valódi bélyegképekkel.
    fn pillanatkep(&mut self) -> Result<RgbImage, Box<dyn std::error::Error>> {
        self.k.p.menut_rajzol();
        let munkak = Arc::clone(&self.k.p.kezelo.munkak);
        crate::kepernyokep::surgos_belyegkepeket_tolt(
            &self.k.p.ablak,
            &self.k.p.app,
            &mut self.k.p.kezelo,
            &munkak,
            &self.k.gyorstar,
            1000,
            680,
        );
        slint::platform::update_timers_and_animations();
        let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
        self.k.p.ablak.request_redraw();
        self.k.p.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        let nyers = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        RgbImage::from_raw(1000, 680, nyers).ok_or_else(|| "hibás puffer".into())
    }
}

/// Egy állapot területeinek összevetése; a sorokat kiírja, 5% fölött hiba.
fn osszevet(
    allapot: &str,
    sajat: &RgbImage,
    minta: &str,
    teruletek: &[(&str, u32, u32, u32, u32)],
) -> Eredmeny {
    let ut = crate::kepernyokep::picasapy_referencia_fajl(&format!(
        "picasapy-mappa-tulajdonsag/{minta}.png"
    ))?;
    let minta = image::open(ut)?.into_rgb8();
    let mut hibak = String::new();
    for &(resz, x, y, szel, mag) in teruletek {
        let elteres = crate::kepernyokep::kepek_osszevetese(
            &crop_imm(sajat, x, y, szel, mag).to_image(),
            &crop_imm(&minta, x, y, szel, mag).to_image(),
            64,
        )?;
        let sor = format!(
            "FELULETHUSEG: {allapot}-{resz} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
            elteres.eltero_pixel, elteres.osszes_pixel
        );
        std::io::stdout().write_all(sor.as_bytes())?;
        if elteres.eltero_pixel * 20 > elteres.osszes_pixel {
            hibak.push_str(&sor);
        }
    }
    if hibak.is_empty() {
        Ok(())
    } else {
        Err(hibak.into())
    }
}

#[test]
fn a_tulajdonsagok_ablaka_a_picasapy_kepevel_egyezik() -> Eredmeny {
    let mut m = meresi_minta()?;
    let mappa = m.mappa.clone();
    m.duplan_a_soron(&mappa)?;
    m.var_nyitva()?;
    // a mutató a mappasoron maradt: a sor súgója a nyitott ablak fölött nem jelenhet meg (#1261)
    let hatarido = std::time::Instant::now() + std::time::Duration::from_millis(900);
    while std::time::Instant::now() < hatarido {
        m.pillanatkep()?;
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let sugo =
        m.k.p
            .app
            .global::<crate::felulet_generalt::MappaSugoAllapot>();
    assert!(
        !sugo.get_szoveg().is_empty(),
        "a mutató nem a mappasoron áll"
    );
    assert!(!sugo.get_lathato(), "a súgó a párbeszéd fölé rajzolódott");
    let nyitott = m.pillanatkep()?;
    let mut hibak = String::new();
    let mut gyujt = |eredmeny: Eredmeny| {
        if let Err(hiba) = eredmeny {
            hibak.push_str(&hiba.to_string());
        }
    };
    gyujt(osszevet(
        "mappa-tulajdonsag",
        &nyitott,
        "ablak",
        &[
            ("cim", 208, 183, 200, 30),
            ("nev", 212, 218, 569, 26),
            ("datum", 212, 252, 473, 26),
            ("zene", 212, 286, 569, 46),
            ("zene-utja", 449, 306, 331, 26),
            ("hely", 212, 338, 569, 26),
            ("leiras", 312, 370, 469, 64),
            ("ok", 602, 460, 85, 24),
            ("megse", 694, 460, 85, 24),
            ("egesz", 208, 183, 585, 315),
            ("kornyezettel", 188, 163, 625, 355),
        ],
    ));

    // a mérés a mezőt közvetlenül írta, a fókusz a névmezőn maradt
    m.mezok().set_datum("nem-datum".into());
    let hibas = m.pillanatkep()?;
    gyujt(osszevet(
        "hibas-datum",
        &hibas,
        "ablak_hibas_datum",
        &[
            ("datum", 212, 252, 473, 40),
            ("zene", 212, 301, 569, 46),
            ("hely", 212, 353, 569, 26),
            ("leiras", 312, 385, 469, 64),
            ("ok", 602, 460, 85, 24),
            ("egesz", 208, 183, 585, 315),
        ],
    ));

    // a súgó a PicasaPy piros színe (#e04a3f): a vörös csatorna sehol nem sötétebb ennél
    let sugo = crop_imm(&hibas, 433, 280, 200, 11).to_image();
    let legsotetebb = sugo.pixels().map(|p| p.0[0]).min();
    assert!(
        legsotetebb >= Some(0xd8),
        "a súgó színe eltér: {legsotetebb:?}"
    );

    m.mezok().set_datum("2024. 07. 12.".into());
    m.kattint(JELOLO);
    let zene_nelkul = m.pillanatkep()?;
    gyujt(osszevet(
        "zene-ki",
        &zene_nelkul,
        "ablak_zene_ki",
        &[
            ("zene", 212, 286, 569, 46),
            ("zene-utja", 449, 306, 331, 26),
            ("egesz", 208, 183, 585, 315),
        ],
    ));
    if hibak.is_empty() {
        Ok(())
    } else {
        Err(hibak.into())
    }
}
