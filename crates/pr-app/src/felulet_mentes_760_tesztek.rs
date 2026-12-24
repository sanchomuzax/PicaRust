//! A #760 valódi utas próbái: a program saját bekötése (`visszahivasok`), lemezen lévő képek,
//! valódi rácskattintás, menü, az értesítő kattintása és az üteme.

use super::racs_tesztek::Proba;
use super::*;
use crate::munkasok::{Foto, Mappa};
use crate::ures_allapot::tesztek::ProbaOra;
use crate::{HibasavAllapot, MenuAllapot};
use image::{Rgb, RgbImage};
use slint::{Model, Rgb8Pixel};

/// Az értesítő cellájának bal felső sarka az 1000x680-as ablakban (PicasaPy: jobb szél, alj - 144).
const CELLA_X: u32 = 753;
const CELLA_Y: u32 = 536;
const CELLA_MAGAS: u32 = 45;
/// Az `album` mappa rövid és hosszú (az értesítő alá is érő) képszáma.
const ROVID_ALBUM: usize = 6;
const HOSSZU_ALBUM: usize = 42;

const ZOLD: [u8; 3] = [0x3b, 0x8f, 0x00];
const HATTER: [u8; 3] = [0xe2, 0xe2, 0xe2];

struct Pad {
    proba: Proba,
    mappa: PathBuf,
    /// A próbaképtár első képének (a.jpg) azonosítója a rácsban.
    elso: usize,
}

fn jo<T>(e: Result<T, impl std::fmt::Display>) -> Result<T, String> {
    e.map_err(|h| h.to_string())
}

fn mintakep(sorszam: u32) -> RgbImage {
    RgbImage::from_fn(160, 120, |x, y| {
        let folt = (x / 20 + y / 20 + sorszam).is_multiple_of(3);
        Rgb([
            (x + sorszam * 40) as u8,
            (y * 2) as u8,
            if folt { 220 } else { 70 },
        ])
    })
}

fn album_mappa(db: usize) -> Mappa {
    Mappa {
        ut: PathBuf::from("album"),
        nev: "album".to_string(),
        fotok: (0..db)
            .map(|index| Foto {
                ut: PathBuf::from(format!("album/{index}.jpg")),
                meret: 1,
                mtime_ns: 0,
            })
            .collect(),
    }
}

/// Valódi képek ideiglenes mappában az `album_db` képes `album` mappa után, a program teljes
/// bekötésével. A `tovabbi` nem `.jpg` fájlja videónak számít.
fn pad(nev: &str, album_db: usize, tovabbi: &[&str]) -> Result<Pad, String> {
    let tmp = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.tmp");
    let mappa = tmp.join(format!("picarust-760-{nev}-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&mappa));
    jo(std::fs::create_dir_all(&mappa))?;
    // a figyelő a feloldott utat adja vissza, a próbák ahhoz mérnek
    let mappa = jo(mappa.canonicalize())?;
    let mut fotok = Vec::new();
    for (sorszam, fajl) in (0..).zip(["a.jpg", "b.jpg", "c.jpg"].iter().chain(tovabbi)) {
        let ut = mappa.join(fajl);
        if fajl.ends_with(".jpg") {
            jo(mintakep(sorszam).save(&ut))?;
        } else {
            jo(std::fs::write(&ut, b"video"))?;
        }
        fotok.push(Foto {
            ut,
            meret: 1,
            mtime_ns: 0,
        });
    }
    let proba = Proba::uj(680)?;
    if album_db > ROVID_ALBUM {
        // az `album` még az utolsó mappa, ezért a további képek ugyanahhoz kerülnek
        let mut folytatas = album_mappa(album_db);
        folytatas.fotok.drain(..ROVID_ALBUM);
        proba
            .kezelo
            .allapot
            .borrow_mut()
            .hozzaad(folytatas, album_db);
    }
    let uj = Mappa {
        ut: mappa.clone(),
        nev: "keptar".to_string(),
        fotok,
    };
    let db = uj.fotok.len();
    proba.kezelo.allapot.borrow_mut().hozzaad(uj.clone(), db);
    proba
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .alkalmaz_mappak(&proba.app, &[album_mappa(album_db), uj]);
    proba.kezelo.modell.ujraepit();
    Ok(Pad {
        proba,
        mappa,
        elso: album_db,
    })
}

impl Drop for Pad {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.mappa));
    }
}

impl Pad {
    fn mappa_utja(&self) -> Result<String, String> {
        self.mappa
            .to_str()
            .map(str::to_owned)
            .ok_or_else(|| "a próbamappa útja nem szöveg".to_string())
    }

    fn kep(&self) -> RgbImage {
        let meret = self.proba.ablak.size();
        let szelesseg = meret.width as usize;
        let mut puffer = vec![Rgb8Pixel::default(); szelesseg * meret.height as usize];
        self.proba.ablak.request_redraw();
        self.proba.ablak.draw_if_needed(|r| {
            let _ = r.render(&mut puffer, szelesseg);
        });
        RgbImage::from_fn(meret.width, meret.height, |x, y| {
            let p = puffer[y as usize * szelesseg + x as usize];
            Rgb([p.r, p.g, p.b])
        })
    }

    fn pixel(&self, x: u32, y: u32) -> [u8; 3] {
        self.kep().get_pixel(x, y).0
    }

    /// A sorszámadik cella zöld sávjának közepe.
    fn zold_sav(&self, sorszam: u32) -> [u8; 3] {
        self.pixel(CELLA_X + 6, CELLA_Y + sorszam * CELLA_MAGAS + 22)
    }

    fn cellak(&self) -> usize {
        self.proba
            .app
            .global::<HibasavAllapot>()
            .get_mentesi_cellak()
            .row_count()
    }

    fn utem(&mut self) {
        slint::platform::update_timers_and_animations();
        self.proba.kezelo.utem(&self.proba.app);
    }

    /// Feltételre vár a program ütemével, legfeljebb 30 s-ig.
    fn var(&mut self, mi: &str, mut felt: impl FnMut(&Self) -> bool) -> Result<(), String> {
        for _ in 0..1500 {
            self.utem();
            if felt(self) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Err(format!("időtúllépés: {mi}"))
    }

    /// A próbaóra léptetése 100 ms-os adagokban, hogy minden időzítő sorra kerüljön.
    fn ido(&mut self, ms: u64) {
        let _ = self.kep();
        let mut hatra = ms;
        while hatra > 0 {
            let lepes = hatra.min(100);
            ProbaOra::megallit().leptet(Duration::from_millis(lepes));
            self.utem();
            hatra -= lepes;
        }
        let _ = self.kep();
    }

    /// Az értesítő sorában a bal szélétől az első nem háttérszínű képpont helye.
    fn bal_szel(&self, y: u32) -> Option<u32> {
        let kep = self.kep();
        (0..kep.width() - CELLA_X).find(|&dx| kep.get_pixel(CELLA_X + dx, y).0 != HATTER)
    }

    /// 20 ms-os lépések álló óra mellett, amíg a feltétel teljesül; a lépések száma.
    fn leptet_amig(&mut self, mut felt: impl FnMut(&Self) -> bool) -> Option<usize> {
        (0..300).position(|_| {
            ProbaOra::megallit().leptet(Duration::from_millis(20));
            let _all = ProbaOra::megallit();
            self.utem();
            felt(self)
        })
    }

    /// A Fájl menüt a címére kattintva nyitja meg; a kért sor panelje, sorszáma és
    /// szürkesége. A menü paneljei csak nyitáskor frissülnek.
    fn fajl_menu(&mut self, azonosito: &str) -> Result<(i32, i32, bool), String> {
        self.proba.menupontok.borrow_mut().clear();
        self.proba.kattint(14.0, 14.0, &[]);
        self.proba.menut_rajzol();
        let panelek = self.proba.app.global::<MenuAllapot>().get_panelek();
        (0..)
            .zip(panelek.iter())
            .find_map(|(panel, adatok)| {
                (0..)
                    .zip(adatok.tetelek.iter())
                    .find(|(_, tetel)| tetel.azonosito == azonosito)
                    .map(|(sor, tetel)| (panel, sor, tetel.tiltott))
            })
            .ok_or_else(|| format!("nincs {azonosito} a Fájl menüben"))
    }

    /// Szürke-e a Fájl menü sora; a menü utána bezárul.
    fn szurke(&mut self, azonosito: &str) -> Result<bool, String> {
        let (.., tiltott) = self.fajl_menu(azonosito)?;
        self.proba.app.global::<MenuAllapot>().set_nyitott(-1);
        Ok(tiltott)
    }

    /// Fájl > a kért tétel, valódi kattintásokkal.
    fn menubol(&mut self, azonosito: &str) -> Result<(), String> {
        let (panel, sor, tiltott) = self.fajl_menu(azonosito)?;
        if tiltott {
            return Err(format!("a(z) {azonosito} sor szürke"));
        }
        let pont = self
            .proba
            .menupontok
            .borrow()
            .iter()
            .find(|(p, s, ..)| *p == panel && *s == sor)
            .copied()
            .ok_or_else(|| format!("nem rajzolódott ki a(z) {azonosito} menütétel"))?;
        self.proba
            .kattint(pont.2 + pont.4 / 2.0, pont.3 + pont.5 / 2.0, &[]);
        Ok(())
    }

    /// Rácskattintás a képre, majd Fájl > Másolat mentése; megvárja a kész fájlt és a cellát.
    fn masolatot_ment(&mut self, kep: usize, kesz: &str) -> Result<(), String> {
        self.proba.kep_kattintas(kep, &[])?;
        self.utem();
        self.menubol("menuFileSaveCopy")?;
        let cel = self.mappa.join(kesz);
        self.var(kesz, |_| cel.is_file())?;
        // a háttérszál a fájl után küldi az eredményt, a 30 ms-os óra veszi át
        std::thread::sleep(Duration::from_millis(100));
        for _ in 0..3 {
            self.utem();
            std::thread::sleep(Duration::from_millis(40));
        }
        let _ = self.kep();
        Ok(())
    }

    /// Kattintás az első cella megadott pontjára.
    fn cellara_kattint(&mut self, x: u32, y: u32) {
        let _ = self.kep();
        self.proba
            .kattint((CELLA_X + x) as f32 + 0.5, (CELLA_Y + y) as f32 + 0.5, &[]);
        self.utem();
        let _ = self.kep();
    }

    /// Kattintás a megtekintés-sorra, majd a program ütemei, amíg a mappaváltás lefut.
    fn ertesitore_kattint(&mut self) {
        self.cellara_kattint(100, 32);
        for _ in 0..4 {
            self.utem();
            let _ = self.kep();
        }
    }

    /// A rács görgetése, amelynél a mentett kép mappájának fejléce látszik legfelül.
    fn mappa_gorgetese(&self) -> Result<f32, String> {
        let ut = self.mappa_utja()?;
        let a = self.proba.kezelo.allapot.borrow();
        let mappa = a.mappa_index_ut(&ut).ok_or("a mappa nincs a rácsban")?;
        let sor = crate::elrendezes::mappa_sora(&a.sorok, mappa).ok_or("nincs fejléc")?;
        Ok(crate::elrendezes::gorgetes_sorhoz(
            &a.sorok,
            sor,
            self.proba.app.get_racs_magassag(),
            a.sor_magassag(),
        ))
    }

    fn aktiv_mappa(&self) -> Option<String> {
        self.proba
            .kezelo
            .oldalsav_kezelo
            .borrow()
            .modell
            .aktiv_ut()
            .map(str::to_owned)
    }
}

#[test]
fn ket_mentes_ket_cellat_ad_egymas_alatt_es_mindegyik_a_sajat_orajan_jar() -> Result<(), String> {
    let mut pad = pad("halmozas", ROVID_ALBUM, &[])?;
    pad.masolatot_ment(pad.elso, "a-001.jpg")?;
    // a mentés valódi ideje is beleszámít a cellák 6 másodpercébe, ezért van ráhagyás
    pad.ido(2500);
    assert_eq!(pad.zold_sav(0), ZOLD, "az első cella nem látszik");

    pad.masolatot_ment(pad.elso, "a-002.jpg")?;
    pad.ido(700);
    assert_eq!(pad.zold_sav(0), ZOLD, "az első cella eltűnt");
    assert_eq!(pad.zold_sav(1), ZOLD, "nincs második cella az első alatt");

    // az első cella 6 s-a lejár, a második órája csak a második mentéstől jár
    pad.ido(2400);
    pad.ido(400);
    pad.ido(800);
    assert_eq!(pad.zold_sav(0), ZOLD, "a második cella nem maradt meg");
    assert_ne!(
        pad.zold_sav(1),
        ZOLD,
        "a második cella nem lépett a helyére"
    );

    pad.ido(4000);
    pad.ido(400);
    assert_ne!(pad.zold_sav(0), ZOLD, "a második cella nem járt le");
    Ok(())
}

#[test]
fn az_ertesito_600_ms_alatt_csuszik_be_300_alatt_ki_es_halvanyul() -> Result<(), String> {
    let mut pad = pad("csuszas", ROVID_ALBUM, &[])?;
    pad.proba.kep_kattintas(pad.elso, &[])?;
    pad.utem();
    let (x, y) = (CELLA_X + 6, CELLA_Y + 22);
    let alatta = pad.pixel(x, y);
    pad.menubol("menuFileSaveCopy")?;
    {
        // álló órával: a cella a megjelenés pillanatában még az ablakon kívül van
        let _all = ProbaOra::megallit();
        let cel = pad.mappa.join("a-001.jpg");
        for _ in 0..1500 {
            if cel.is_file() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    ProbaOra::megallit().leptet(Duration::from_millis(40));
    {
        let _all = ProbaOra::megallit();
        pad.utem();
        assert_eq!(pad.pixel(x, y), HATTER, "a cella nem csúszva érkezik");
    }
    // 100 ms-nál a cella még csak részben jött be
    ProbaOra::megallit().leptet(Duration::from_millis(100));
    {
        let _all = ProbaOra::megallit();
        let bal = pad.bal_szel(y).ok_or("a cella nem látszik")?;
        assert!((20..230).contains(&bal), "a cella nem csúszik: {bal}");
    }
    // a PicasaPy mért halványulása befelé 500 ms: félúton a zöld sáv még kevert
    ProbaOra::megallit().leptet(Duration::from_millis(150));
    {
        let _all = ProbaOra::megallit();
        let [r, ..] = pad.pixel(CELLA_X + 19, y);
        assert!((90..200).contains(&r), "nincs halványulás: {r}");
    }
    pad.ido(450);
    assert_eq!(pad.zold_sav(0), ZOLD, "700 ms után a cella nincs a helyén");

    // 6 s után 300 ms alatt kicsúszik; a próbaóra mellett a valódi idő is telik, ezért apró
    // adagokban lépünk, amíg a zöld sáv el nem indul
    pad.ido(4500);
    let elindult = pad.leptet_amig(|pad| pad.zold_sav(0) != ZOLD);
    assert!(elindult.is_some(), "a cella nem csúszik kifelé");
    assert_eq!(pad.cellak(), 1, "a csúszás vége előtt eltűnt a cella");
    let lepesek = pad.leptet_amig(|pad| pad.cellak() == 0);
    assert!(
        lepesek.is_some_and(|n| (6..=20).contains(&n)),
        "a kicsúszás nem 300 ms körüli: {lepesek:?} lépés"
    );
    {
        // az üres ablak a halványulás 250 ms-áig még látszik
        let _all = ProbaOra::megallit();
        assert_eq!(pad.pixel(x, y), HATTER, "az ablak azonnal eltűnt");
    }
    pad.ido(400);
    assert_eq!(pad.pixel(x, y), alatta, "az üres ablak ott maradt");
    Ok(())
}

#[test]
fn az_ertesito_zold_savja_es_fogantyuja_is_elnyeli_a_kattintast() -> Result<(), String> {
    let mut pad = pad("elnyeles", ROVID_ALBUM, &[])?;
    pad.masolatot_ment(pad.elso, "a-001.jpg")?;
    pad.ido(700);
    // nyitott menünél a menü háttere minden át nem fogott kattintást a menü zárására használ
    let nyitott = |pad: &Pad| pad.proba.app.global::<MenuAllapot>().get_nyitott();
    pad.proba.app.global::<MenuAllapot>().set_nyitott(0);

    // a zöld sáv közepe és a fogantyú rajza (233..240, 19..26)
    pad.cellara_kattint(6, 22);
    pad.cellara_kattint(236, 22);

    assert_eq!(nyitott(&pad), 0, "a kattintás átment az értesítőn");
    assert_eq!(pad.zold_sav(0), ZOLD, "az értesítő bezárult");
    // az értesítő mellett ugyanez a kattintás zárja a menüt: a próba nem üres
    pad.proba
        .kattint((CELLA_X - 20) as f32, (CELLA_Y + 22) as f32, &[]);
    pad.utem();
    assert_eq!(
        nyitott(&pad),
        -1,
        "a menü háttere nem kapta meg a kattintást"
    );
    Ok(())
}

#[test]
fn albumbol_kattintva_a_mappa_nyilik_meg_es_kep_nem_jelolodik_ki() -> Result<(), String> {
    let mut pad = pad("albumbol", HOSSZU_ALBUM, &[])?;
    pad.masolatot_ment(pad.elso, "a-001.jpg")?;
    pad.proba
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .albumok
        .albumlista
        .uj_ures_album("proba".to_string(), Some("Próba".to_string()));
    jo(pad
        .proba
        .kezelo
        .felulet_ki
        .send(racs_felulet::FeluletiEsemeny::AlbumValasztva(
            "proba".to_string(),
        )))?;
    pad.utem();
    assert!(pad.proba.kezelo.oldalsav_kezelo.borrow().albumok.aktiv_e());
    pad.ido(700);

    pad.ertesitore_kattint();

    assert!(
        !pad.proba.kezelo.oldalsav_kezelo.borrow().albumok.aktiv_e(),
        "az album nyitva maradt"
    );
    assert_eq!(pad.aktiv_mappa(), Some(pad.mappa_utja()?));
    assert!(
        pad.proba.kezelo.kijeloles.kijelolt().is_empty(),
        "a kattintás képet jelölt ki: {:?}",
        pad.proba.kezelo.kijeloles.kijelolt()
    );
    assert_eq!(pad.proba.app.get_gorgetes(), pad.mappa_gorgetese()?);
    Ok(())
}

#[test]
fn keresesbol_kattintva_a_kereses_elmarad_es_a_mezo_szovege_marad() -> Result<(), String> {
    let mut pad = pad("keresesbol", HOSSZU_ALBUM, &[])?;
    pad.masolatot_ment(pad.elso, "a-001.jpg")?;
    let gyorstar = pad.mappa.join("gyorstar");
    jo(std::fs::create_dir_all(&gyorstar))?;
    pad.proba
        .kezelo
        .inditsd_a_keresot(&pad.proba.app, &gyorstar);
    pad.proba.kezelo.keress(&pad.proba.app, "nincsilyen");
    pad.proba
        .kezelo
        .varj_keresesre(&pad.proba.app, Duration::from_secs(30))?;
    assert!(pad.proba.kezelo.allapot.borrow().szurt(), "nem szűr");
    pad.ido(700);

    pad.ertesitore_kattint();

    assert!(
        !pad.proba.kezelo.allapot.borrow().szurt(),
        "a keresés szűrése megmaradt"
    );
    let mezo = pad
        .proba
        .app
        .global::<crate::felulet_generalt::KeresoAllapot>()
        .get_szoveg();
    assert_eq!(mezo.as_str(), "nincsilyen", "a PicasaPy a szöveget hagyja");
    assert_eq!(pad.aktiv_mappa(), Some(pad.mappa_utja()?));
    for _ in 0..3 {
        pad.utem();
        let _ = pad.kep();
    }
    assert_eq!(pad.proba.app.get_gorgetes(), pad.mappa_gorgetese()?);
    Ok(())
}

#[test]
fn racskattintas_utan_a_fokuszalt_kep_menti_es_az_uj_fajl_a_racsba_kerul() -> Result<(), String> {
    let mut pad = pad("fokusz", ROVID_ALBUM, &[])?;
    let mappa = pad.mappa.clone();
    let elozo = Mappa {
        ut: mappa.clone(),
        nev: "keptar".to_string(),
        fotok: pad.proba.kezelo.allapot.borrow().fotok[pad.elso..].to_vec(),
    };
    pad.proba.kezelo.gyoker = mappa.clone();
    pad.proba.kezelo.figyelot_indito_mappak = Some(vec![elozo]);
    pad.utem();

    pad.masolatot_ment(pad.elso + 1, "b-001.jpg")?;

    assert!(!mappa.join("a-001.jpg").exists(), "nem a fókuszált kép");
    let uj = mappa.join("b-001.jpg");
    pad.var("az új fájl a rácsban", |pad| {
        let a = pad.proba.kezelo.allapot.borrow();
        a.fotok
            .iter()
            .position(|f| f.ut == uj)
            .is_some_and(|id| a.foto_helye(id).is_some())
    })
}

#[test]
fn videot_kijelolve_a_ket_mentesi_tetel_szurke() -> Result<(), String> {
    let mut pad = pad("video", ROVID_ALBUM, &["film.mp4"])?;
    pad.proba.kep_kattintas(pad.elso, &[])?;
    pad.utem();
    assert!(!pad.szurke("menuFileSaveCopy")?, "a fotó nem menthető");
    pad.proba.kep_kattintas(pad.elso + 3, &[])?;
    pad.utem();
    assert!(pad.szurke("menuFileSaveCopy")?, "a videó menthető");
    assert!(pad.szurke("menuFileSaveAs")?, "a videó menthető másként");
    Ok(())
}
