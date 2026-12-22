//! Az „Áthelyezés új mappába” ablak (#548): megnyitás, válasz, majd a mappa létrehozása és a
//! kötegelt áthelyezés háttérszálon. Mérce: PicasaPy `moveSelectionToNewFolder`: az OK után nincs
//! külön megerősítés, névütközésnél átnevezés. A zene `Tallózás…` gombja (#562) a fájlválasztót
//! szintén háttérszálon nyitja, hogy a felület közben éljen.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;

use pr_ini::tulajdonsag::MappaTulajdonsagok;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::super::racs_felulet::FeluletiEsemeny;
use super::{bezar, AthelyezesKezelo, Szakasz};
use crate::athelyezes::{self, naptar, uj_mappa};
use crate::fajlvalaszto::{self, FajlValaszto};
use crate::{
    AppWindow, AthelyezesAllapot, AthelyezesLap, HibasavAllapot, NaptarNap, UjMappaAllapot,
};

/// A PicasaPy `untitledFolderName`.
const NEVTELEN: &str = "Névtelen";

/// A zenefájl választása: a cserélhető választó és a nyitva lévő ablak eredménye.
pub(super) struct ZeneValasztas {
    pub(super) valaszto: FajlValaszto,
    pub(super) fut: Option<Receiver<Result<Option<PathBuf>, String>>>,
}

impl Default for ZeneValasztas {
    fn default() -> Self {
        Self {
            valaszto: fajlvalaszto::rendszer_valaszto(),
            fut: None,
        }
    }
}

/// Az ablak visszahívásai: a zene gombja, a dátum ellenőrzése és a lenyíló naptár.
pub(super) fn bekot(app: &AppWindow, felulet_ki: &Sender<FeluletiEsemeny>) {
    let mezok = app.global::<UjMappaAllapot>();
    let ki = felulet_ki.clone();
    mezok.on_zene_tallozas(move || {
        let _ = ki.send(FeluletiEsemeny::AthelyezesZeneTallozas);
    });
    mezok.on_datum_jo(|szoveg| uj_mappa::datum_iso(&szoveg).is_some());
    let gyenge = app.as_weak();
    mezok.on_naptar_nyit(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let mezok = app.global::<UjMappaAllapot>();
        let datum = mezok.get_datum();
        mezok.set_naptar_honap(naptar::mutatott_honap(&datum, &mezok.get_ma()));
        mezok.set_naptar_valasztott(datum);
        mezok.set_naptar_nyitva(true);
    });
    mezok.on_naptar_cim(|honap| naptar::cim(honap).into());
    mezok.on_naptar_napok(|honap, valasztott| {
        let valasztott = uj_mappa::datum_iso(&valasztott);
        let napok: Vec<NaptarNap> = naptar::racs(honap)
            .into_iter()
            .map(|nap| NaptarNap {
                szam: nap.nap.to_string().into(),
                mezo: uj_mappa::datum_mezo(&nap.iso).into(),
                sajat: nap.sajat_honap,
                valasztott: valasztott.as_deref() == Some(nap.iso.as_str()),
            })
            .collect();
        ModelRc::new(VecModel::from(napok))
    });
}

impl AthelyezesKezelo {
    /// Az ablak a PicasaPy `openFor` kezdőértékeivel; kijelölés nélkül nem nyílik. A `felvetel` a
    /// fókuszban lévő kép ideje, a `ma` a mai nap ISO alakban.
    pub(in super::super) fn uj_mappa_nyitas(
        &mut self,
        app: &AppWindow,
        utak: Vec<PathBuf>,
        felvetel: Option<&str>,
        ma: &str,
    ) {
        let mezok = app.global::<UjMappaAllapot>();
        let album = mezok.get_album_mod();
        if !matches!(self.szakasz, Szakasz::Nyugalom) || (!album && utak.is_empty()) {
            return;
        }
        // album módban a kijelölés nem számít (PicasaPy-mérés): a cél az
        // aktuális mappa ini-je, a dátum a mai nap
        let utak = if album {
            aktualis_mappa(app)
                .map(|mappa| vec![mappa.join(".picasa.ini")])
                .unwrap_or_default()
        } else {
            utak
        };
        mezok.set_nev(NEVTELEN.into());
        let datum = if album {
            ma.to_owned()
        } else {
            uj_mappa::kezdo_datum(felvetel, ma)
        };
        mezok.set_datum(uj_mappa::datum_mezo(&datum).into());
        mezok.set_zene_be(false);
        mezok.set_zene(Default::default());
        mezok.set_zene_hiba(Default::default());
        // egy korábbi, még nyitott választó eredménye nem ide tartozik
        self.zene.fut = None;
        mezok.set_hely(Default::default());
        mezok.set_leiras(Default::default());
        mezok.set_naptar_nyitva(false);
        mezok.set_ma(ma.into());
        app.global::<AthelyezesAllapot>()
            .set_lap(AthelyezesLap::UjMappa);
        self.szakasz = Szakasz::UjMappa(utak);
    }

    /// A `Tallózás…`: csak bejelölt zenénél, egyszerre egy választóval, külön szálon.
    pub(in super::super) fn zene_tallozas(&mut self, app: &AppWindow) {
        let mezok = app.global::<UjMappaAllapot>();
        let nyitva = matches!(self.szakasz, Szakasz::UjMappa(_));
        if !nyitva || !mezok.get_zene_be() || self.zene.fut.is_some() {
            return;
        }
        mezok.set_zene_hiba(Default::default());
        let valaszto = Arc::clone(&self.zene.valaszto);
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = ki.send(valaszto(&fajlvalaszto::zene_szuro()));
        });
        self.zene.fut = Some(be);
    }

    /// Az időzítőütemben: a választott útvonal a mezőbe kerül, Mégse után a mező marad.
    pub(super) fn zene_utem(&mut self, app: &AppWindow) {
        let Some(be) = &self.zene.fut else { return };
        let eredmeny = match be.try_recv() {
            Ok(eredmeny) => eredmeny,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("a választó megszakadt".to_owned()),
        };
        self.zene.fut = None;
        let mezok = app.global::<UjMappaAllapot>();
        match eredmeny {
            Ok(Some(ut)) => mezok.set_zene(ut.to_string_lossy().as_ref().into()),
            Ok(None) => {}
            Err(hiba) => {
                crate::naplo(&format!("zene tallozas: {hiba}"));
                mezok.set_zene_hiba(format!("A fájlválasztó nem indult el: {hiba}").into());
            }
        }
    }

    /// OK vagy Enter: a mappa az első kép mappájában jön létre, a képek oda kerülnek.
    pub(super) fn uj_mappa_valasz(&mut self, app: &AppWindow, utak: Vec<PathBuf>, kod: i32) {
        if app.global::<UjMappaAllapot>().get_album_mod() {
            self.uj_album_valasz(app, utak, kod);
            return;
        }
        bezar(app);
        self.zene.fut = None;
        if kod == 0 {
            return;
        }
        let mezok = app.global::<UjMappaAllapot>();
        let nev = mezok.get_nev().to_string();
        let Some(datum) = uj_mappa::datum_iso(&mezok.get_datum()) else {
            return;
        };
        let tulajdonsagok = MappaTulajdonsagok {
            datum,
            zene_be: mezok.get_zene_be(),
            zene: mezok.get_zene().into(),
            hely: mezok.get_hely().into(),
            leiras: mezok.get_leiras().into(),
        };
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let eredmeny = utak
                .first()
                .and_then(|ut| ut.parent())
                .ok_or_else(|| "a kép mappája ismeretlen".to_owned())
                .and_then(|szulo| uj_mappa::letrehoz(szulo, &nev, &tulajdonsagok))
                .and_then(|cel| {
                    athelyezes::bemenet_beolvas(utak, &cel)
                        .map_err(|hiba| format!("{}: {hiba}", cel.display()))
                });
            let _ = ki.send(eredmeny);
        });
        self.szakasz = Szakasz::UjMappaElokeszites(be);
    }

    fn uj_album_valasz(&mut self, app: &AppWindow, utak: Vec<PathBuf>, kod: i32) {
        bezar(app);
        self.zene.fut = None;
        if kod == 0 {
            return;
        }
        let mezok = app.global::<UjMappaAllapot>();
        let Some(datum) = uj_mappa::datum_iso(&mezok.get_datum()) else {
            return;
        };
        let Some(mappa) = utak.first().and_then(|ut| ut.parent()).map(PathBuf::from) else {
            app.global::<HibasavAllapot>()
                .set_szoveg("Az albumot indexelt képmappába kell menteni.".into());
            return;
        };
        let album = AlbumMezok {
            nev: mezok.get_nev().into(),
            datum,
            zene_be: mezok.get_zene_be(),
            zene: mezok.get_zene().into(),
            hely: mezok.get_hely().into(),
            leiras: mezok.get_leiras().into(),
        };
        // az ini fájl írása külön szálon fut; siker után az album megnyílik (#602)
        let nev = album_mezo(&album.nev);
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = ki.send(albumot_ir(&mappa, &album).map(|azonosito| (azonosito, nev)));
        });
        self.szakasz = Szakasz::UjAlbum(be);
    }
}

struct AlbumMezok {
    nev: String,
    datum: String,
    zene_be: bool,
    zene: String,
    hely: String,
    leiras: String,
}

fn aktualis_mappa(app: &AppWindow) -> Option<PathBuf> {
    let mappak = app.get_mappak();
    let sor = usize::try_from(app.get_aktiv_mappa()).ok();
    let elem = sor
        .and_then(|i| mappak.row_data(i))
        .filter(|e| e.fajta == "folder" && !e.ut.is_empty())
        .or_else(|| {
            (0..mappak.row_count())
                .filter_map(|i| mappak.row_data(i))
                .find(|e| e.fajta == "folder" && !e.ut.is_empty())
        })?;
    Some(PathBuf::from(elem.ut.as_str()))
}

fn album_token() -> String {
    let mut bajtok = [0_u8; 16];
    let olvasott = std::fs::File::open("/dev/urandom")
        .and_then(|mut fajl| std::io::Read::read_exact(&mut fajl, &mut bajtok))
        .is_ok();
    if !olvasott {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |ido| ido.as_nanos());
        let kevert = nanos ^ u128::from(std::process::id()) << 64;
        bajtok = kevert.to_be_bytes();
    }
    bajtok.iter().map(|b| format!("{b:02x}")).collect()
}

fn album_mezo(ertek: &str) -> Option<String> {
    let egy_soros = ertek.replace(['\r', '\n'], " ");
    let vagott = egy_soros.trim();
    (!vagott.is_empty()).then(|| vagott.to_owned())
}

/// Az üres album definíciója a mappa `.picasa.ini`-jébe, a PicasaPy
/// `ensure_album` + `with_album_fields` alakjában és kulcssorrendjében:
/// `name`, `token`, `description`, `location`, `date`, majd a zene kulcsai.
/// A PicasaPy a tag nélküli albumot az indexében tartja az első tagságig;
/// itt a definíció azonnal az ini-be kerül, így mindkét program látja.
fn albumot_ir(mappa: &Path, album: &AlbumMezok) -> Result<String, String> {
    let token = album_token();
    let szakasz = format!(".album:{token}");
    // A név kulcs üresen is bekerül: csak az azonosító kulcsot tartalmazó
    // szakaszt az olvasó törölt albumnak veszi, és kiszűri (#602).
    let mezok: [(&str, Option<String>); 6] = [
        ("name", Some(album_mezo(&album.nev).unwrap_or_default())),
        ("token", Some(token.clone())),
        ("description", album_mezo(&album.leiras)),
        ("location", album_mezo(&album.hely)),
        ("date", album_mezo(&album.datum)),
        ("usemusic", album.zene_be.then(|| "1".to_owned())),
    ];
    let zene = album_mezo(&album.zene);
    pr_ini::iras::dokumentum_frissit(&mappa.join(".picasa.ini"), true, |dokumentum| {
        let mut uj = dokumentum.clone();
        for (kulcs, ertek) in &mezok {
            if let Some(ertek) = ertek {
                uj = uj.ertek_beallitva(&szakasz, kulcs, ertek)?;
            }
        }
        if let Some(zene) = &zene {
            uj = uj.ertek_beallitva(&szakasz, "music", zene)?;
        }
        Ok(uj)
    })
    .map_err(|hiba| format!("Az albumot nem sikerült menteni: {hiba}"))?;
    Ok(token)
}

#[cfg(test)]
mod tesztek {
    use super::super::super::racs_tesztek::Proba;
    use super::*;
    use crate::felulet_generalt::KeresoAllapot;
    use crate::{MappaElem, MenuAllapot};
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    use slint::{LogicalPosition, ModelRc, SharedString, VecModel};

    fn ideiglenes_mappa(nev: &str) -> Result<PathBuf, String> {
        let ut = std::env::temp_dir().join(format!("pr-602-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ut);
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        std::fs::write(ut.join(".picasa.ini"), "[b.jpg]\r\nstar=yes\r\n")
            .map_err(|h| h.to_string())?;
        Ok(ut)
    }

    fn rajzol(proba: &Proba) -> Vec<slint::Rgb8Pixel> {
        proba.ablak.request_redraw();
        let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
        proba.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        puffer
    }

    fn kattint(proba: &mut Proba, x: f32, y: f32) {
        rajzol(proba);
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        proba.kezelo.utem(&proba.app);
        rajzol(proba);
    }

    fn gepel(proba: &mut Proba, szoveg: &str) {
        for betu in szoveg.chars() {
            let text: SharedString = betu.to_string().into();
            proba
                .app
                .window()
                .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            proba
                .app
                .window()
                .dispatch_event(WindowEvent::KeyReleased { text });
        }
        proba.kezelo.utem(&proba.app);
    }

    #[test]
    fn a_fajl_menu_uj_albumja_ures_albumot_ir_az_inibe() -> Result<(), String> {
        let mappa = ideiglenes_mappa("ui")?;
        let mut proba = Proba::uj(680)?;
        proba
            .app
            .set_mappak(ModelRc::new(VecModel::from(vec![MappaElem {
                nev: "mappa".into(),
                db: 1,
                fajta: "folder".into(),
                ut: mappa.to_string_lossy().as_ref().into(),
                ..MappaElem::default()
            }])));
        proba.app.set_aktiv_mappa(0);
        // az albumok listája is az ablakhoz kötve, ahogy induláskor
        proba.app.set_albumok(ModelRc::from(std::rc::Rc::clone(
            &proba.kezelo.oldalsav_kezelo.borrow().albumok.lista,
        )));
        crate::menusor_felulet::bekot(&proba.app);
        // aktív keresés mellett készül az album: megnyitáskor törlődik
        proba.kezelo.keress(&proba.app, "nyár");
        rajzol(&proba);

        proba
            .app
            .global::<MenuAllapot>()
            .invoke_valaszt("menuFileNewAlbum".into());
        proba.kezelo.utem(&proba.app);
        rajzol(&proba);
        proba.kezelo.utem(&proba.app);
        {
            let mezok = proba.app.global::<UjMappaAllapot>();
            assert_eq!(
                proba.app.global::<AthelyezesAllapot>().get_lap(),
                AthelyezesLap::UjMappa
            );
            assert!(mezok.get_album_mod());
            assert_eq!(mezok.get_nev(), "Névtelen");
            assert!(uj_mappa::datum_iso(&mezok.get_datum()).is_some_and(|iso| !iso.is_empty()));
        }

        kattint(&mut proba, 614.0, 264.0);
        assert_eq!(proba.app.global::<UjMappaAllapot>().get_datum(), "");
        proba
            .app
            .global::<UjMappaAllapot>()
            .set_datum("2026. 12. 19.".into());

        kattint(&mut proba, 606.0, 231.0);
        let ctrl: SharedString = Key::Control.into();
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
        gepel(&mut proba, "a");
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text: ctrl });
        gepel(&mut proba, "Teszt album");
        kattint(&mut proba, 606.0, 350.0);
        gepel(&mut proba, "Budapest");
        kattint(&mut proba, 606.0, 402.0);
        gepel(&mut proba, "Proba leiras");
        kattint(&mut proba, 644.0, 472.0);

        let ini_ut = mappa.join(".picasa.ini");
        let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let ini = loop {
            let ini = std::fs::read_to_string(&ini_ut).map_err(|h| h.to_string())?;
            if ini.contains("[.album:") {
                break ini;
            }
            if std::time::Instant::now() > hatarido {
                return Err(format!("az album nem irodott az inibe: {ini}"));
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
            proba.kezelo.utem(&proba.app);
        };
        assert!(ini.contains("name=Teszt album"), "{ini}");
        assert!(ini.contains("date=2026-12-19"), "{ini}");
        assert!(ini.contains("location=Budapest"), "{ini}");
        assert!(ini.contains("description=Proba leiras"), "{ini}");
        assert!(!ini.contains("albums="), "{ini}");
        assert!(ini.contains("[b.jpg]"), "{ini}");
        let dokumentum = pr_ini::IniDocument::parse(ini.as_bytes()).map_err(|h| h.to_string())?;
        let nevek: Vec<_> = pr_ini::mezok::albums(&dokumentum)
            .filter_map(|album| album.name)
            .collect();
        assert_eq!(nevek, ["Teszt album"]);

        // #602: az OK után az új album sora is látszik a bal oldalon, a
        // csillagos képek sora után, nulla képpel, és megnyílik üres
        // rácsban, kijelölés nélkül
        let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while proba.app.get_aktiv_album().is_empty() {
            if std::time::Instant::now() > hatarido {
                return Err("az új album nem nyílt meg".to_owned());
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
            proba.kezelo.utem(&proba.app);
        }
        rajzol(&proba);
        let sorok: Vec<(String, i32)> = (0..proba.app.get_albumok().row_count())
            .filter_map(|i| proba.app.get_albumok().row_data(i))
            .map(|elem| (elem.nev.to_string(), elem.db))
            .collect();
        assert_eq!(
            sorok,
            [
                ("Csillagozott képek".to_owned(), 0),
                ("Teszt album".to_owned(), 0)
            ]
        );
        let azonosito = proba
            .app
            .get_albumok()
            .row_data(1)
            .map(|elem| elem.token.to_string())
            .unwrap_or_default();
        assert_eq!(proba.app.get_aktiv_album().as_str(), azonosito);
        assert!(ini.contains(&format!("[.album:{azonosito}]")), "{ini}");
        assert!(proba.kezelo.allapot.borrow().fotok.is_empty());
        assert!(!proba.app.get_van_kijeloles());
        assert_eq!(
            proba.app.global::<KeresoAllapot>().get_szoveg(),
            "",
            "az album megnyitása nem törölte a keresést"
        );

        proba
            .app
            .global::<MenuAllapot>()
            .invoke_valaszt("menuFileNewAlbum".into());
        proba.kezelo.utem(&proba.app);
        rajzol(&proba);
        let esc: SharedString = Key::Escape.into();
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: esc.clone() });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text: esc });
        proba.kezelo.utem(&proba.app);
        assert_eq!(
            proba.app.global::<AthelyezesAllapot>().get_lap(),
            AthelyezesLap::Nincs
        );
        let ini = std::fs::read_to_string(&ini_ut).map_err(|h| h.to_string())?;
        assert_eq!(ini.matches("[.album:").count(), 1, "{ini}");
        // a Mégse (Esc) a nézetet sem változtatja: ugyanaz az album marad
        // nyitva, és nem kerül új sor a bal oldalra
        assert_eq!(proba.app.get_aktiv_album().as_str(), azonosito);
        assert_eq!(proba.app.get_albumok().row_count(), 2);

        // Üres névvel és üres dátummal is jön létre album: a sor neve
        // "Album <azonosító eleje>", a sor a névvel bíró albumok után áll,
        // és megnyílik. A sor az ini új olvasása után is megmarad.
        proba
            .app
            .global::<MenuAllapot>()
            .invoke_valaszt("menuFileNewAlbum".into());
        proba.kezelo.utem(&proba.app);
        rajzol(&proba);
        kattint(&mut proba, 606.0, 231.0);
        let ctrl: SharedString = Key::Control.into();
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
        gepel(&mut proba, "a");
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text: ctrl });
        let torles: SharedString = Key::Backspace.into();
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: torles });
        assert_eq!(proba.app.global::<UjMappaAllapot>().get_nev(), "");
        kattint(&mut proba, 614.0, 264.0);
        assert_eq!(proba.app.global::<UjMappaAllapot>().get_datum(), "");
        kattint(&mut proba, 644.0, 472.0);
        let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while proba.app.get_albumok().row_count() < 3 {
            if std::time::Instant::now() > hatarido {
                return Err("az üres nevű album nem jelent meg".to_owned());
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
            proba.kezelo.utem(&proba.app);
        }
        let utolso = proba
            .app
            .get_albumok()
            .row_data(2)
            .ok_or("nincs harmadik sor")?;
        assert!(utolso.nev.starts_with("Album "), "{}", utolso.nev);
        assert_eq!(proba.app.get_aktiv_album().as_str(), utolso.token.as_str());
        // Az ini új olvasása is látja a sort: üres név és üres dátum
        // mellett sem tűnik el az album (#602).
        let ini = std::fs::read_to_string(&ini_ut).map_err(|h| h.to_string())?;
        let dokumentum = pr_ini::IniDocument::parse(ini.as_bytes()).map_err(|h| h.to_string())?;
        let azonositok: Vec<&str> = pr_ini::mezok::albums(&dokumentum)
            .map(|album| album.token)
            .collect();
        assert!(
            azonositok.contains(&utolso.token.as_str()),
            "{azonositok:?}"
        );
        Ok(())
    }

    #[test]
    fn az_uj_album_hibat_ad_ha_az_ini_nem_irhato() -> Result<(), String> {
        // az ini helyén mappa áll, így az írás biztosan nem sikerül (#602)
        let mappa = ideiglenes_mappa("hiba")?;
        std::fs::remove_file(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
        std::fs::create_dir(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
        let mut proba = Proba::uj(680)?;
        proba
            .app
            .set_mappak(ModelRc::new(VecModel::from(vec![MappaElem {
                nev: "mappa".into(),
                db: 1,
                fajta: "folder".into(),
                ut: mappa.to_string_lossy().as_ref().into(),
                ..MappaElem::default()
            }])));
        proba.app.set_aktiv_mappa(0);
        proba.app.set_albumok(ModelRc::from(std::rc::Rc::clone(
            &proba.kezelo.oldalsav_kezelo.borrow().albumok.lista,
        )));
        crate::menusor_felulet::bekot(&proba.app);
        rajzol(&proba);
        let sorok_elotte = proba.app.get_albumok().row_count();

        proba
            .app
            .global::<MenuAllapot>()
            .invoke_valaszt("menuFileNewAlbum".into());
        proba.kezelo.utem(&proba.app);
        rajzol(&proba);
        kattint(&mut proba, 644.0, 472.0);

        let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while proba.app.global::<HibasavAllapot>().get_szoveg().is_empty() {
            if std::time::Instant::now() > hatarido {
                return Err("nem jelent meg a hiba".to_owned());
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
            proba.kezelo.utem(&proba.app);
        }
        // a hiba látszik, új sor nem kerül a bal oldalra, album sem nyílik
        assert!(
            proba
                .app
                .global::<HibasavAllapot>()
                .get_szoveg()
                .starts_with("Az albumot nem sikerült menteni"),
            "{}",
            proba.app.global::<HibasavAllapot>().get_szoveg()
        );
        assert_eq!(proba.app.get_albumok().row_count(), sorok_elotte);
        assert!(proba.app.get_aktiv_album().is_empty());
        Ok(())
    }

    #[test]
    #[cfg(unix)]
    fn az_uj_album_ablaka_a_picasapy_kepevel_egyezik() -> Result<(), String> {
        let proba = Proba::uj(680)?;
        proba.app.global::<UjMappaAllapot>().set_album_mod(true);
        AthelyezesKezelo::default().uj_mappa_nyitas(
            &proba.app,
            vec![PathBuf::from("/kepek/forras/kep-0.jpg")],
            Some("2024-07-15T10:00:00"),
            "2024-07-15",
        );
        rajzol(&proba);
        slint::platform::update_timers_and_animations();
        let puffer = rajzol(&proba);
        let nyers = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        let kep = image::RgbImage::from_raw(1000, 680, nyers).ok_or("hibas puffer")?;
        let minta_ut =
            crate::kepernyokep::picasapy_referencia_fajl("picasapy-athelyezes/uj-mappa.png")?;
        let minta = image::open(minta_ut)
            .map_err(|h| h.to_string())?
            .into_rgb8();
        let mut hibak = String::new();
        for (allapot, x, y, szel, mag) in [
            ("uj-album-nev", 212, 218, 569, 26),
            ("uj-album-datum", 212, 252, 120, 26),
            ("uj-album-zene", 212, 286, 569, 46),
            ("uj-album-hely", 212, 338, 569, 26),
            ("uj-album-leiras", 312, 370, 469, 64),
            ("uj-album-ok", 602, 460, 85, 24),
            ("uj-album-megse", 694, 460, 85, 24),
        ] {
            let elteres = crate::kepernyokep::kepek_osszevetese(
                &image::imageops::crop_imm(&kep, x, y, szel, mag).to_image(),
                &image::imageops::crop_imm(&minta, x, y, szel, mag).to_image(),
                64,
            )?;
            let sor = format!(
                "FELULETHUSEG: {allapot} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
                elteres.eltero_pixel, elteres.osszes_pixel
            );
            std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes())
                .map_err(|h| h.to_string())?;
            if elteres.eltero_pixel * 20 > elteres.osszes_pixel {
                hibak.push_str(&sor);
            }
        }
        if hibak.is_empty() {
            Ok(())
        } else {
            Err(hibak)
        }
    }
}
