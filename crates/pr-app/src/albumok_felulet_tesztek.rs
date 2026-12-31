//! Az Albumok szakasz (#362) TDD-tesztjei: háttérolvasás, valódi egéreseményes váltás,
//! felületiszál-védelem és képernyőkép-mód.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use image::{ImageFormat, Rgb, RgbImage};
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, Rgb8Pixel};

use crate::beallitas::Beallitas;
use crate::felulet::mappalista_felulet_tesztek::rajz;
use crate::felulet::Kezelo;
use crate::kepernyokep;
use crate::munkasok;
use crate::ures_allapot::tesztek::probaablak;
use crate::{AlbumElem, AppWindow};

#[path = "albumok_elo_tesztek.rs"]
mod elo;

static TESZT_SORSZAM: AtomicUsize = AtomicUsize::new(0);

const SOR_MAGASSAG: f32 = 22.0;
/// Menüsor (29) és eszköztár (35): az oldalsáv itt kezdődik.
const OLDALSAV_TETEJE: f32 = 29.0 + 35.0;
const KIJELOLES: Rgb8Pixel = Rgb8Pixel {
    r: 0x25,
    g: 0x64,
    b: 0x8b,
};

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let sorszam = TESZT_SORSZAM.fetch_add(1, Ordering::SeqCst);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!("pr-362-{nev}-{}-{sorszam}", std::process::id()));
        if gyoker.exists() {
            std::fs::remove_dir_all(&gyoker).map_err(|h| h.to_string())?;
        }
        std::fs::create_dir_all(&gyoker).map_err(|h| h.to_string())?;
        Ok(Self(gyoker))
    }
}

impl std::ops::Deref for TesztMappa {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn teszt_kepet_ir(ut: &Path, szel: u32, mag: u32, szin: Rgb<u8>) -> Result<(), String> {
    if let Some(szulo) = ut.parent() {
        std::fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
    }
    RgbImage::from_pixel(szel, mag, szin)
        .save_with_format(ut, ImageFormat::Png)
        .map_err(|h| h.to_string())
}

fn regi_ido_beallitas(ut: &Path, mp: u64) -> Result<(), String> {
    let fajl = std::fs::File::options()
        .write(true)
        .open(ut)
        .map_err(|h| h.to_string())?;
    let regi = UNIX_EPOCH + Duration::from_secs(mp);
    fajl.set_modified(regi).map_err(|h| h.to_string())
}

fn minta_keptar(gyoker: &Path) -> Result<(), String> {
    let alfa = gyoker.join("01-Alfa");
    let beta = gyoker.join("02-Beta");
    let rejtett = gyoker.join("03-Rejtett");

    let a1 = alfa.join("a1.png");
    let a2 = alfa.join("a2.png");
    let a3_rejtett = alfa.join("a3.png");
    let b1 = beta.join("b1.png");
    let r1 = rejtett.join("r1.png");

    teszt_kepet_ir(&a1, 120, 90, Rgb([220, 40, 40]))?;
    teszt_kepet_ir(&a2, 120, 90, Rgb([40, 180, 40]))?;
    teszt_kepet_ir(&a3_rejtett, 120, 90, Rgb([100, 100, 100]))?;
    teszt_kepet_ir(&b1, 120, 90, Rgb([40, 80, 220]))?;
    teszt_kepet_ir(&r1, 120, 90, Rgb([200, 200, 40]))?;

    // Csak az a1.png maradjon 7 napon belüli; a többi régi legyen, hogy a Recently Updated
    // pontosan 1 képet tartalmazzon. A mappák dátuma Alfa, Beta, Rejtett sorrendben csökken,
    // így a PicasaPy dátum szerinti rendezése is ezt a sorrendet adja (#1112).
    for (ut, mp) in [
        (&a2, 1_600_200_000),
        (&a3_rejtett, 1_600_200_000),
        (&b1, 1_600_100_000),
        (&r1, 1_600_000_000),
    ] {
        regi_ido_beallitas(ut, mp)?;
    }

    std::fs::write(
        alfa.join(".picasa.ini"),
        concat!(
            "[.album:alb-nyar]\n",
            "name=Nyár\n",
            "token=alb-nyar\n",
            "[.album:alb-alfa]\n",
            "name=Alfa album\n",
            "token=alb-alfa\n",
            "[a1.png]\n",
            "star=yes\n",
            "albums=alb-nyar\n",
            "albumorder=alb-nyar:2.0\n",
            "[a2.png]\n",
            "albums=alb-alfa\n",
            "[a3.png]\n",
            "hidden=yes\n",
            "star=yes\n",
            "albums=alb-nyar\n",
        ),
    )
    .map_err(|h| h.to_string())?;

    std::fs::write(
        beta.join(".picasa.ini"),
        concat!(
            "[.album:alb-nyar]\n",
            "name=Nyár\n",
            "token=alb-nyar\n",
            "[b1.png]\n",
            "star=yes\n",
            "albums=alb-nyar\n",
            "albumorder=alb-nyar:1.0\n",
        ),
    )
    .map_err(|h| h.to_string())?;

    std::fs::write(
        rejtett.join(".picasa.ini"),
        concat!(
            "[Picasa]\n",
            "P2category=Hidden Folders\n",
            "[.album:alb-rejtett]\n",
            "name=Rejtett album\n",
            "token=alb-rejtett\n",
            "[r1.png]\n",
            "star=yes\n",
            "albums=alb-rejtett,alb-nyar\n",
        ),
    )
    .map_err(|h| h.to_string())?;

    Ok(())
}

struct Proba {
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
    kezelo: Kezelo,
    _alap: TesztMappa,
}

impl Proba {
    fn uj(nev: &str, magassag: u32) -> Result<Self, String> {
        let alap = TesztMappa::uj(nev)?;
        let keptar = alap.join("keptar");
        let gyorstar = alap.join("gyorstar");
        std::fs::create_dir_all(&keptar).map_err(|h| h.to_string())?;
        std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
        minta_keptar(&keptar)?;

        let (ablak, app) = probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, magassag));
        let mut kezelo = Kezelo::teszt_uj(
            &app,
            keptar.clone(),
            gyorstar.clone(),
            Default::default(),
            Vec::new(),
        );
        munkasok::indit_indulo_beolvasas_nezetre(
            keptar,
            gyorstar.clone(),
            gyorstar.join("arcok.tsv"),
            kezelo.eredmeny_kuldo().clone(),
        );
        // Windowson az első beolvasás a rendszermappák PowerShell-lekérdezésére is vár
        kezelo.varj_indulora(&app, Duration::from_secs(60))?;
        kezelo.kepernyokep_utem(&app);
        rajz(&ablak);
        Ok(Self {
            ablak,
            app,
            kezelo,
            _alap: alap,
        })
    }

    fn kattint(&mut self, x: f32, y: f32) {
        rajz(&self.ablak);
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position });
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        std::thread::sleep(Duration::from_millis(120));
        slint::platform::update_timers_and_animations();
        ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
        slint::platform::update_timers_and_animations();
        self.kezelo.utem(&self.app);
        rajz(&self.ablak);
    }

    fn album_elemek(&self) -> Vec<AlbumElem> {
        let modell = self.app.get_hasab_albumok();
        (0..modell.row_count())
            .filter_map(|i| modell.row_data(i))
            .collect()
    }

    fn album_pont(&self, token: &str) -> Result<(f32, f32), String> {
        let elemek = self.album_elemek();
        let idx = elemek
            .iter()
            .position(|e| e.token == token)
            .ok_or_else(|| format!("hiányzó album a felületen: {token}"))?;
        let y = OLDALSAV_TETEJE + SOR_MAGASSAG + (idx as f32) * SOR_MAGASSAG + SOR_MAGASSAG / 2.0;
        Ok((80.0, y))
    }

    fn mappa_pont(&self, nev: &str) -> Result<(f32, f32), String> {
        let lista = self.kezelo.oldalsav_lista();
        let idx = (0..lista.row_count())
            .filter_map(|i| lista.row_data(i))
            .position(|m| m.nev == nev)
            .ok_or_else(|| format!("hiányzó mappa a felületen: {nev}"))?;
        let fejlec_y = self.app.get_mappafejlec_y();
        let y = fejlec_y + SOR_MAGASSAG + (idx as f32) * SOR_MAGASSAG + SOR_MAGASSAG / 2.0;
        Ok((80.0, y))
    }

    fn racs_fotoutak(&self) -> Vec<String> {
        self.kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .filter_map(|f| {
                let szulo = f.ut.parent()?.file_name()?.to_string_lossy();
                let nev = f.ut.file_name()?.to_string_lossy();
                Some(format!("{szulo}/{nev}"))
            })
            .collect()
    }
}

/// Token, név, képszám, különleges-e, látszik-e a képszám, a tagok sorrendben.
type VartSor = (
    &'static str,
    &'static str,
    i32,
    bool,
    bool,
    &'static [&'static str],
);

#[test]
fn az_albumok_szakasz_sorai_egyeznek_a_modellel() -> Result<(), String> {
    let mut p = Proba::uj("modell-egyezes", 680)?;
    let vart: [VartSor; 5] = [
        (
            "]updated",
            "Legutóbb frissítve",
            1,
            true,
            true,
            &["01-Alfa/a1.png"],
        ),
        (
            "]star",
            "Csillagozott képek",
            // a ki nem írt szám is a rejtett a3.png-vel együtt értendő
            3,
            true,
            false,
            &["01-Alfa/a1.png", "02-Beta/b1.png"],
        ),
        (
            "alb-alfa",
            "Alfa album",
            1,
            false,
            true,
            &["01-Alfa/a2.png"],
        ),
        (
            "alb-nyar",
            "Nyár",
            // a rejtett a3.png beleszámít a képszámba (PicasaPy), a rácsban nem látszik
            3,
            false,
            true,
            &["02-Beta/b1.png", "01-Alfa/a1.png"],
        ),
        // a rejtett mappa albuma a PicasaPy szerint látszik, 0 képpel
        ("alb-rejtett", "Rejtett album", 0, false, true, &[]),
    ];

    let elemek = p.album_elemek();
    let tokenek: Vec<_> = elemek.iter().map(|e| e.token.as_str()).collect();
    assert_eq!(tokenek, vart.map(|v| v.0));
    for (elem, (token, nev, db, kulonleges, mutat_darab, _)) in elemek.iter().zip(vart) {
        assert_eq!(
            (
                elem.nev.as_str(),
                elem.db,
                elem.kulonleges,
                elem.mutat_darab
            ),
            (nev, db, kulonleges, mutat_darab),
            "a(z) {token} sor"
        );
    }
    for (token, .., tagok) in vart {
        let (x, y) = p.album_pont(token)?;
        p.kattint(x, y);
        assert_eq!(p.app.get_aktiv_album().as_str(), token);
        assert_eq!(p.racs_fotoutak(), tagok, "a(z) {token} album tagjai");
    }
    Ok(())
}

#[test]
fn local_empty_album_602_bal_hasab_albumvalasztas_torli_a_keresest() -> Result<(), String> {
    let mut p = Proba::uj("album-kereses-torles", 680)?;
    let gyorstar = p._alap.join("gyorstar");
    p.kezelo.inditsd_a_keresot(&p.app, &gyorstar);
    // a szűrőgombok közepe az 1000 képpont széles ablak eszköztárában
    let gombok = [(409.0, "csillag"), (434.0, "arc"), (459.0, "videó")];
    for magassag in [675, 680, 685] {
        p.ablak.set_size(PhysicalSize::new(1000, magassag));
        for (sorszam, (gomb_x, gomb_nev)) in gombok.into_iter().enumerate() {
            p.kezelo.keress(&p.app, "rejtett");
            assert_eq!(
                p.app
                    .global::<crate::felulet_generalt::KeresoAllapot>()
                    .get_szoveg(),
                "rejtett"
            );
            // a gomb keresés mellé kötve kapcsol be, valódi kattintással
            p.kattint(gomb_x, 46.5);
            let sav = p.app.global::<crate::felulet_generalt::KeresoAllapot>();
            assert_eq!(
                (
                    sav.get_csillag_aktiv(),
                    sav.get_arc_aktiv(),
                    sav.get_video_aktiv()
                ),
                (sorszam == 0, sorszam == 1, sorszam == 2),
                "{magassag}px ablakban nem a {gomb_nev} gomb kapcsolt be"
            );

            // kereséskor a saját albumok neve is szűrődik (PicasaPy `FolderPane.qml`): a
            // "rejtett" szóra a "Rejtett album" marad a listában, látható képtalálat nélkül,
            // így a találati sor sem tolja lejjebb (#1115)
            let (x, y) = p.album_pont("alb-rejtett")?;
            p.kattint(x, y);

            assert_eq!(p.app.get_aktiv_album(), "alb-rejtett");
            let sav = p.app.global::<crate::felulet_generalt::KeresoAllapot>();
            assert_eq!(
                sav.get_szoveg(),
                "",
                "{magassag}px ablakban az albumsorra kattintás nem törölte a keresést"
            );
            // PicasaPy-mérés (#687): az albumsorra kattintás a csillag, az arc
            // és a videó gombot is kikapcsolja, keresés mellé kötve is
            assert!(
                !sav.get_csillag_aktiv() && !sav.get_arc_aktiv() && !sav.get_video_aktiv(),
                "{magassag}px ablakban a {gomb_nev} gomb bekapcsolva maradt"
            );
        }
    }
    Ok(())
}

#[test]
fn a_rejtett_kepek_kapcsolo_az_albumokban_is_megjeleniti_es_elrejti_a_rejtett_mappa_kepeit(
) -> Result<(), String> {
    let mut p = Proba::uj("rejtett-album-kapcsolo", 680)?;
    let album_db = |p: &Proba, token: &str| {
        p.album_elemek()
            .into_iter()
            .find(|e| e.token == token)
            .map(|e| e.db)
    };
    let varj_albumra = |p: &mut Proba, token: &str, vart_db: i32| -> Result<(), String> {
        let hatarido = std::time::Instant::now() + Duration::from_secs(3);
        loop {
            p.kezelo.utem(&p.app);
            if album_db(p, token) == Some(vart_db) {
                return Ok(());
            }
            if std::time::Instant::now() >= hatarido {
                return Err(format!(
                    "a(z) {token} album darabszáma nem lett {vart_db}, maradt: {:?}",
                    album_db(p, token)
                ));
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    };

    // Kikapcsolva a rejtett mappa képe sem az album képszámában, sem a rácsban nem látszik.
    assert_eq!(album_db(&p, "alb-rejtett"), Some(0));
    assert_eq!(album_db(&p, "alb-nyar"), Some(3));
    let (x, y) = p.album_pont("alb-rejtett")?;
    p.kattint(x, y);
    assert!(p.racs_fotoutak().is_empty());

    // Bekapcsolva a rejtett mappa képe megjelenik a saját és a közös albumban is.
    p.app.invoke_nezet_menu_valasztva("menuViewHidden".into());
    varj_albumra(&mut p, "alb-rejtett", 1)?;
    assert_eq!(album_db(&p, "alb-nyar"), Some(4));
    assert_eq!(p.racs_fotoutak(), ["03-Rejtett/r1.png"]);

    let (x, y) = p.album_pont("alb-nyar")?;
    p.kattint(x, y);
    assert_eq!(
        p.racs_fotoutak(),
        [
            "02-Beta/b1.png",
            "01-Alfa/a1.png",
            "01-Alfa/a3.png",
            "03-Rejtett/r1.png"
        ]
    );

    let (x, y) = p.album_pont("]star")?;
    p.kattint(x, y);
    assert_eq!(
        p.racs_fotoutak(),
        [
            "01-Alfa/a1.png",
            "01-Alfa/a3.png",
            "02-Beta/b1.png",
            "03-Rejtett/r1.png"
        ]
    );

    // Kikapcsolva újra eltűnik az albumokból.
    p.app.invoke_nezet_menu_valasztva("menuViewHidden".into());
    varj_albumra(&mut p, "alb-rejtett", 0)?;
    assert_eq!(album_db(&p, "alb-nyar"), Some(3));
    let (x, y) = p.album_pont("alb-nyar")?;
    p.kattint(x, y);
    assert_eq!(p.racs_fotoutak(), ["02-Beta/b1.png", "01-Alfa/a1.png"]);
    Ok(())
}

#[test]
fn valodi_egerkattintas_albumra_es_vissza_mappara() -> Result<(), String> {
    for magassag in [675, 680, 685] {
        std::thread::spawn(move || -> Result<(), String> {
            let mut p = Proba::uj(&format!("kattintas-{magassag}"), magassag)?;
            // Kezdetben a teljes könyvtár látszik (5 kép a 3 mappából).
            assert_eq!(
                p.racs_fotoutak(),
                [
                    "01-Alfa/a1.png",
                    "01-Alfa/a2.png",
                    "01-Alfa/a3.png",
                    "02-Beta/b1.png",
                    "03-Rejtett/r1.png"
                ]
            );

            // 1. Kattintás a "Nyár" felhasználói albumra (albumorder: b1 előbb, utána a1).
            let (x, y) = p.album_pont("alb-nyar")?;
            p.kattint(x, y);
            assert_eq!(p.app.get_aktiv_album().as_str(), "alb-nyar");
            assert_eq!(p.racs_fotoutak(), ["02-Beta/b1.png", "01-Alfa/a1.png"]);

            // A kijelölő kék szín megjelenik az album sorában.
            let kep = rajz(&p.ablak);
            let szel = p.ablak.size().width as usize;
            assert_eq!(
                kep[(y as usize) * szel + 5],
                KIJELOLES,
                "a kijelölt albumsor nem kék"
            );

            // 2. Kattintás a "Csillagozott képek" sorra: csak a csillagos látható képek (a1, b1).
            let (x, y) = p.album_pont("]star")?;
            p.kattint(x, y);
            assert_eq!(p.app.get_aktiv_album().as_str(), "]star");
            assert_eq!(p.racs_fotoutak(), ["01-Alfa/a1.png", "02-Beta/b1.png"]);

            // 3. Kattintás a "Legutóbb frissítve" sorra: csak az a1.png (a többi régi).
            let (x, y) = p.album_pont("]updated")?;
            p.kattint(x, y);
            assert_eq!(p.app.get_aktiv_album().as_str(), "]updated");
            assert_eq!(p.racs_fotoutak(), ["01-Alfa/a1.png"]);

            // 4. Kattintás egy mappára: visszavált a teljes könyvtár-rácsra és kijelöli a mappát.
            let (mx, my) = p.mappa_pont("02-Beta")?;
            p.kattint(mx, my);
            assert_eq!(p.app.get_aktiv_album().as_str(), "");
            assert_eq!(
                p.racs_fotoutak(),
                [
                    "01-Alfa/a1.png",
                    "01-Alfa/a2.png",
                    "01-Alfa/a3.png",
                    "02-Beta/b1.png",
                    "03-Rejtett/r1.png"
                ]
            );
            let kep_mappa = rajz(&p.ablak);
            assert_eq!(
                kep_mappa[(my as usize) * szel + 5],
                KIJELOLES,
                "a mappasor nem kék visszaállás után"
            );
            // Az album sora már nem kijelölt.
            assert_ne!(kep_mappa[(y as usize) * szel + 5], KIJELOLES);

            // 5. Az "Albumok" fejlécre kattintva összecsukódik és a Mappák fejléc feljebb lép.
            let fejlec_nyitva = p.app.get_mappafejlec_y();
            let szakaszfej = OLDALSAV_TETEJE + SOR_MAGASSAG / 2.0;
            p.kattint(80.0, szakaszfej);
            assert!(p.app.get_albumok_csukva());
            assert!(p.app.get_mappafejlec_y() < fejlec_nyitva);
            p.kattint(80.0, szakaszfej);
            assert!(!p.app.get_albumok_csukva());
            assert_eq!(p.app.get_mappafejlec_y(), fejlec_nyitva);
            Ok(())
        })
        .join()
        .map_err(|_| format!("a {magassag} px-es tesztszál pánikolt"))??;
    }
    Ok(())
}

#[test]
fn a_felulet_szalan_nincs_lemez_es_adatbazis_hivas() {
    for (nev, teljes) in [
        ("album_nezet.rs", include_str!("album_nezet.rs")),
        ("albumok_felulet.rs", include_str!("albumok_felulet.rs")),
        ("konyvtar_valtozas.rs", include_str!("konyvtar_valtozas.rs")),
        ("oldalsav_felulet.rs", include_str!("oldalsav_felulet.rs")),
        ("racs_felulet.rs", include_str!("racs_felulet.rs")),
        ("felulet.rs", include_str!("felulet.rs")),
        ("felulet_futtat.rs", include_str!("felulet_futtat.rs")),
        ("nezo_felulet.rs", include_str!("nezo_felulet.rs")),
    ] {
        let kod = teljes
            .split_once("#[cfg(test)]")
            .map(|(elo, _)| elo)
            .unwrap_or(teljes);
        for tiltott in [
            "std::fs",
            "pr_ini",
            "Index::",
            "IniDocument",
            "rusqlite",
            "Connection",
            // a felület nem áll be az index sorába
            "sorra_var",
        ] {
            assert!(
                !kod.contains(tiltott),
                "{nev} tartalmazza a tiltott '{tiltott}' hivatkozást"
            );
        }
    }
}

#[test]
fn a_kepernyokep_megjeleniti_az_albumok_szakaszt() -> Result<(), String> {
    let alap = TesztMappa::uj("kk")?;
    let keptar = alap.join("keptar");
    let gyorstar = alap.join("gyorstar");
    let kimenet = alap.join("albumok.png");
    std::fs::create_dir_all(&keptar).map_err(|h| h.to_string())?;
    minta_keptar(&keptar)?;

    let b = Beallitas::ertelmez(
        [
            "--kepernyokep",
            kimenet.to_str().ok_or("érvénytelen útvonal")?,
            "--meret",
            "1000x680",
            "--kepek",
            keptar.to_str().ok_or("érvénytelen útvonal")?,
            "--gyorstar",
            gyorstar.to_str().ok_or("érvénytelen útvonal")?,
        ]
        .into_iter()
        .map(str::to_string),
    )?;
    let cel = b
        .kepernyokep
        .clone()
        .ok_or("hiányzik a képernyőkép-beállítás")?;
    std::thread::spawn(move || kepernyokep::futtat(&b, &cel))
        .join()
        .map_err(|_| "a képernyőkép-szál pánikolt".to_string())??;

    let kep = image::open(&kimenet)
        .map_err(|h| h.to_string())?
        .into_rgb8();
    assert_eq!(kep.dimensions(), (1000, 680));
    // A zöld nyíl (▼) az Albumok szakasz fejlécében (y=64..86) és a különleges/rendes album
    // ikonok színe (#7fbe78 zöld könyv és #eeae5e narancs könyv) megjelenik az oldalsávban.
    let van_zold_ikon =
        (86..175).any(|y| (10..40).any(|x| *kep.get_pixel(x, y) == Rgb([127, 190, 120])));
    let van_narancs_ikon =
        (86..195).any(|y| (10..40).any(|x| *kep.get_pixel(x, y) == Rgb([238, 174, 94])));
    let van_csillag =
        (86..130).any(|y| (16..30).any(|x| *kep.get_pixel(x, y) == Rgb([245, 197, 24])));
    assert!(van_zold_ikon, "hiányzik a zöld különleges album ikon");
    assert!(
        van_csillag,
        "hiányzik a csillag a különleges album ikonjáról"
    );
    assert!(
        van_narancs_ikon,
        "hiányzik a narancs felhasználói album ikon"
    );
    Ok(())
}

#[test]
fn a_legutobb_frissitett_albumba_lepes_es_az_album_frissitesi_jelzes_utvonala_6851_1115(
) -> Result<(), String> {
    use crate::albumlista::{osszeallit, AlbumFotoAdat, AlbumMappaAdat};
    use crate::munkasok::Eredmeny;

    let mut p = Proba::uj("recent-frissites-1115", 680)?;
    let recent_db = |p: &Proba| {
        p.album_elemek()
            .into_iter()
            .find(|e| e.token == "]updated")
            .map(|e| e.db)
    };
    assert_eq!(recent_db(&p), Some(1));

    // Belépés a "Legutóbb frissítve" albumba.
    let (x, y) = p.album_pont("]updated")?;
    p.kattint(x, y);
    assert_eq!(p.app.get_aktiv_album().as_str(), "]updated");
    assert_eq!(p.racs_fotoutak(), ["01-Alfa/a1.png"]);

    // Album-frissítési jelzés útja: a friss albumadat érkezése frissíti a darabszámot és a nézetet.
    let a1 = p._alap.join("keptar").join("01-Alfa").join("a1.png");
    let b1 = p._alap.join("keptar").join("02-Beta").join("b1.png");
    let most_ns = 1_800_000_200_000_000_000_u128;
    let friss_lista = osszeallit(
        &[AlbumMappaAdat {
            albumok: Vec::new(),
            fotok: vec![
                AlbumFotoAdat {
                    ut: a1,
                    modositva_ns: 1_800_000_000_000_000_000,
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: true,
                    album_tokenek: Vec::new(),
                    albumorder: None,
                },
                AlbumFotoAdat {
                    ut: b1,
                    modositva_ns: 1_800_000_100_000_000_000,
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: false,
                    album_tokenek: Vec::new(),
                    albumorder: None,
                },
            ],
        }],
        most_ns,
    );
    p.kezelo
        .eredmeny_kuldo()
        .send(Eredmeny::AlbumAdat(friss_lista, None))
        .map_err(|h| h.to_string())?;
    p.kezelo.utem(&p.app);

    assert_eq!(recent_db(&p), Some(2));
    assert_eq!(p.racs_fotoutak(), ["02-Beta/b1.png", "01-Alfa/a1.png"]);
    Ok(())
}
