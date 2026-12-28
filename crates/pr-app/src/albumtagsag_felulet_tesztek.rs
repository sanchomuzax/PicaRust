//! A kép menüjének albumtételei (#990) a teljes programon, valódi egéreseményekkel: új album és
//! meglévő albumhoz adás a rácsból és a nézőből, a kivétel megerősítő ablaka és az írási hiba.

use std::io::Write;
use std::rc::Rc;

use image::RgbImage;
use pr_index::AllapotAdat;
use slint::{ModelRc, VecModel};

use super::*;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::{AlbumElem, HelyiMenuAllapot, UjMappaAllapot};

/// Az album a próbaképtár ini-fájljában és az albumlistában.
const TOKEN: &str = "alb-proba";
/// A megerősítő ablak (PicasaPy `removeFromAlbumDialog`, 332x140 az 1000x680-as ablak közepén).
const JELOLO: (f32, f32) = (350.0, 348.0);
const KIVETEL_GOMB: (f32, f32) = (486.0, 389.0);
const NEM_GOMB: (f32, f32) = (571.0, 389.0);
/// A nézőben a nagy kép területe.
const NEZO_KOZEP: (f32, f32) = (600.0, 350.0);

struct Kornyezet {
    proba: Proba,
    _tar: Probamappa,
    /// `a.jpg`, `b.jpg`, `c.jpg`, a rácsban a 6., 7. és 8. kép.
    fajlok: Vec<PathBuf>,
}

impl Kornyezet {
    fn uj(iro: Option<Rc<BeallitasIro>>) -> Result<Self, String> {
        let mut proba = Proba::uj(680)?;
        let (tar, fajlok) = lemezes_mappa(&mut proba)?;
        crate::felulet::albumtagsag_felulet::bekot(
            &proba.app,
            Rc::clone(&proba.kezelo.allapot),
            proba.kezelo.felulet_ki.clone(),
            iro,
        );
        proba
            .app
            .set_albumok(ModelRc::new(VecModel::from(vec![AlbumElem {
                token: TOKEN.into(),
                nev: "Próba".into(),
                db: 0,
                kulonleges: false,
                mutat_darab: true,
            }])));
        lep(&mut proba);
        Ok(Self {
            proba,
            _tar: tar,
            fajlok,
        })
    }

    fn mappa(&self) -> Result<&Path, String> {
        self.fajlok[0]
            .parent()
            .ok_or_else(|| "a kép mappája ismeretlen".to_owned())
    }

    fn ini_ir(&self, kepek: &[&str]) -> Result<(), String> {
        let mut szoveg = format!("[.album:{TOKEN}]\r\nname=Próba\r\ntoken={TOKEN}\r\n");
        for kep in kepek {
            szoveg.push_str(&format!("[{kep}]\r\nalbums={TOKEN}\r\n"));
        }
        std::fs::write(self.mappa()?.join(".picasa.ini"), szoveg).map_err(|h| h.to_string())
    }

    fn ini(&self) -> String {
        ini(&self.fajlok[0])
    }

    /// A megadott rácsbeli képek kijelölése, Ctrl+kattintással.
    fn kijelol(&mut self, idk: &[usize]) -> Result<(), String> {
        for (hely, id) in idk.iter().enumerate() {
            let modositok: &[Key] = if hely == 0 { &[] } else { &[Key::Control] };
            self.proba.kep_kattintas(*id, modositok)?;
            lep(&mut self.proba);
        }
        Ok(())
    }

    fn kep_menuje(&mut self, id: usize) -> Result<(), String> {
        let pont = self.proba.cella_kozepe(id)?;
        jobb(&mut self.proba, pont);
        Ok(())
    }

    fn nezo_menuje(&mut self, id: i32) {
        self.proba.app.invoke_kep_megnyitva(id);
        lep(&mut self.proba);
        assert!(self.proba.app.get_nezo_nyitva(), "a néző nem nyílt meg");
        jobb(&mut self.proba, NEZO_KOZEP);
    }

    /// Az „Eltávolítás az albumból” tétel a kijelölt képek menüjében, album-nézetben.
    fn kivetelt_ker(&mut self, kepek: &[usize]) -> Result<(), String> {
        self.kijelol(kepek)?;
        // a rácskattintás a mappanézetet állítja vissza, ezért az album a kijelölés után jön
        self.proba.app.set_aktiv_album(TOKEN.into());
        self.kep_menuje(kepek[0])?;
        tetelre(&mut self.proba, "contextMenuRemoveFromAlbum")
    }

    fn kerdez(&self) -> bool {
        self.proba
            .app
            .global::<HelyiMenuAllapot>()
            .get_album_kivetel_kerdes()
    }
}

/// Az ini `[kep]` szakasza a következő szakaszig.
fn szakasz<'a>(szoveg: &'a str, kep: &str) -> &'a str {
    szoveg
        .split_once(&format!("[{kep}]"))
        .map_or("", |(_, maradek)| {
            maradek.split("\n[").next().unwrap_or_default()
        })
}

/// Jobb kattintás után a „Hozzáadás az albumhoz” almenü megnevezett tétele.
fn albumtetelre(proba: &mut Proba, menu: &str, tetel: &str) -> Result<(), String> {
    tetelre(proba, &format!("{menu}AddToAlbum"))?;
    tetelre(proba, &format!("{menu}{tetel}"))
}

/// Az „Album tulajdonságai” ablakra vár, majd Enterrel elfogadja; az új album tokenje.
fn albumot_elfogad(proba: &mut Proba) -> Result<String, String> {
    proba.billentyu(Key::Return);
    var(proba, "az új album megnyílik", |proba| {
        !proba.app.get_aktiv_album().is_empty()
    })?;
    Ok(proba.app.get_aktiv_album().to_string())
}

fn album_ablakra_var(proba: &mut Proba) -> Result<(), String> {
    var(proba, "Album tulajdonságai ablak", |proba| {
        proba.app.global::<AthelyezesAllapot>().get_lap() == AthelyezesLap::UjMappa
    })?;
    assert!(proba.app.global::<UjMappaAllapot>().get_album_mod());
    lep(proba);
    Ok(())
}

#[test]
fn az_uj_album_a_racs_menujebol_a_kijelolt_kepekkel_jon_letre() -> Result<(), String> {
    let mut k = Kornyezet::uj(None)?;
    // éjfélkor készült kép: a PicasaPy az előző napot írja a dátummezőbe
    let adat = AllapotAdat {
        felveteli_ido: Some("2024-07-15T00:00:00".to_owned()),
        ..AllapotAdat::default()
    };
    let kulcs = k.fajlok[0].clone().into_os_string();
    k.proba
        .kezelo
        .allapot
        .borrow_mut()
        .felirat_adatok_beallit([(kulcs, adat)].into());
    k.kijelol(&[6, 7])?;
    k.kep_menuje(6)?;
    albumtetelre(&mut k.proba, "contextMenu", "NewAlbum")?;
    album_ablakra_var(&mut k.proba)?;
    let datum = k.proba.app.global::<UjMappaAllapot>().get_datum();
    assert_eq!(datum.as_str(), "2024. 07. 14.");
    let token = albumot_elfogad(&mut k.proba)?;
    let szoveg = k.ini();
    assert!(szoveg.contains(&format!("[.album:{token}]")), "{szoveg}");
    for kep in ["a.jpg", "b.jpg"] {
        assert!(
            szakasz(&szoveg, kep).contains(&format!("albums={token}")),
            "{kep}: {szoveg}"
        );
    }
    assert!(!szoveg.contains("[c.jpg]"), "{szoveg}");
    let tagok = |proba: &Proba| {
        let oldalsav = proba.kezelo.oldalsav_kezelo.borrow();
        let albumok = oldalsav.albumok.albumlista.albumok();
        let sor = albumok.iter().find(|sor| sor.token() == token);
        sor.map_or(0, |sor| sor.tagok().len())
    };
    var(&mut k.proba, "az album két képpel", |proba| {
        tagok(proba) == 2
    })?;

    // a nyitott albumból kivett kép a rácsból és az album sorából is azonnal eltűnik
    lep(&mut k.proba);
    k.kijelol(&[0])?;
    assert_eq!(k.proba.app.get_aktiv_album().as_str(), token);
    k.kep_menuje(0)?;
    tetelre(&mut k.proba, "contextMenuRemoveFromAlbum")?;
    bal(&mut k.proba, KIVETEL_GOMB);
    let b = k.fajlok[1].clone();
    var(&mut k.proba, "a kivett kép eltűnik", |proba| {
        let allapot = proba.kezelo.allapot.borrow();
        tagok(proba) == 1 && allapot.fotok.iter().map(|foto| &foto.ut).eq([&b])
    })
}

/// A PicasaPy az elsőként kijelölt kép dátumából indul (`rows[0]`), nem a rács első képéből.
#[test]
fn az_uj_album_datuma_az_elsokent_kijelolt_kepe() -> Result<(), String> {
    let mut k = Kornyezet::uj(None)?;
    let adatok = [(0, "2024-07-15T12:00:00"), (1, "2021-03-09T12:00:00")].map(|(hely, ido)| {
        let adat = AllapotAdat {
            felveteli_ido: Some(ido.to_owned()),
            ..AllapotAdat::default()
        };
        (k.fajlok[hely].clone().into_os_string(), adat)
    });
    k.proba
        .kezelo
        .allapot
        .borrow_mut()
        .felirat_adatok_beallit(adatok.into());
    k.kijelol(&[7, 6])?;
    k.kep_menuje(6)?;
    albumtetelre(&mut k.proba, "contextMenu", "NewAlbum")?;
    album_ablakra_var(&mut k.proba)?;
    let datum = k.proba.app.global::<UjMappaAllapot>().get_datum();
    assert_eq!(datum.as_str(), "2021. 03. 09.");
    Ok(())
}

#[test]
fn az_uj_album_a_nezobol_a_nezett_keppel_jon_letre() -> Result<(), String> {
    let mut k = Kornyezet::uj(None)?;
    k.kijelol(&[6])?;
    k.nezo_menuje(7);
    albumtetelre(&mut k.proba, "viewerMenu", "NewAlbum")?;
    album_ablakra_var(&mut k.proba)?;
    let token = albumot_elfogad(&mut k.proba)?;
    let szoveg = k.ini();
    assert!(
        szakasz(&szoveg, "b.jpg").contains(&format!("albums={token}")),
        "{szoveg}"
    );
    assert_eq!(
        szoveg.matches(&format!("albums={token}")).count(),
        1,
        "{szoveg}"
    );
    Ok(())
}

#[test]
fn meglevo_albumhoz_a_racsbol_a_kijeloles_a_nezobol_a_nezett_kep_kerul() -> Result<(), String> {
    let mut k = Kornyezet::uj(None)?;
    let tetel = format!("AddToAlbumItem_{TOKEN}");
    let sor = format!("albums={TOKEN}");
    k.kijelol(&[6, 7])?;
    k.kep_menuje(6)?;
    albumtetelre(&mut k.proba, "contextMenu", &tetel)?;
    let mappa = k.fajlok[0].clone();
    var(&mut k.proba, "a két kijelölt kép az albumban", |_| {
        ini(&mappa).matches(&sor).count() == 2
    })?;
    let szoveg = k.ini();
    assert!(szakasz(&szoveg, "a.jpg").contains(&sor), "{szoveg}");
    assert!(szakasz(&szoveg, "b.jpg").contains(&sor), "{szoveg}");

    // az album listabeli neve nem kerül a definíció nélküli mappába (PicasaPy)
    assert!(!szoveg.contains("name="), "{szoveg}");

    // a nézőben a látott kép a cél, nem a rács kijelölése
    k.nezo_menuje(8);
    albumtetelre(&mut k.proba, "viewerMenu", &tetel)?;
    var(&mut k.proba, "a nézett kép az albumban", |_| {
        szakasz(&ini(&mappa), "c.jpg").contains(&sor)
    })
}

#[test]
fn a_ne_kerdezze_meg_ujra_elmenti_a_beallitast_es_tobbet_nem_kerdez() -> Result<(), String> {
    let beallitas = Probamappa::uj("990-beallitas")?;
    let iro = Rc::new(BeallitasIro::indit(beallitas.ut().to_path_buf()));
    let mut k = Kornyezet::uj(Some(Rc::clone(&iro)))?;
    k.ini_ir(&["a.jpg", "b.jpg"])?;
    let mentett =
        || beallitas_tar::ertek(beallitas.ut(), beallitas_tar::KULCS_ALBUM_KIVETEL_KIHAGYASA);
    let mappa = k.fajlok[0].clone();
    let sor = format!("albums={TOKEN}");

    // „Nem”: nem vesz ki, a bejelölt jelölő sem mentődik
    k.kivetelt_ker(&[7])?;
    assert!(k.kerdez(), "a kivétel nem kért megerősítést");
    bal(&mut k.proba, JELOLO);
    bal(&mut k.proba, NEM_GOMB);
    assert!(!k.kerdez(), "a Nem nem zárta az ablakot");
    iro.kivar();
    assert_eq!(mentett(), None);
    assert_eq!(k.ini().matches(&sor).count(), 2);

    // bejelölt jelölővel az elfogadás elmenti a beállítást
    k.kivetelt_ker(&[6])?;
    bal(&mut k.proba, JELOLO);
    bal(&mut k.proba, KIVETEL_GOMB);
    var(&mut k.proba, "az első kép kikerül", |_| {
        !szakasz(&ini(&mappa), "a.jpg").contains(&sor)
    })?;
    iro.kivar();
    assert_eq!(mentett().as_deref(), Some("true"));
    // az írások sorban mennek: egy tévesen elindult kivétel a „Nem” után már kiíródott volna
    assert!(szakasz(&k.ini(), "b.jpg").contains(&sor));

    // a következő kivétel már nem kérdez
    k.kivetelt_ker(&[7])?;
    assert!(!k.kerdez(), "a beállítás ellenére kérdez");
    var(
        &mut k.proba,
        "a második kép kérdés nélkül kikerül",
        |_| !szakasz(&ini(&mappa), "b.jpg").contains(&sor),
    )
}

/// A mappa írhatatlan lesz. Rendszergazdaként (Colab) a jogosultság nem fog meg semmit, ott és
/// Windowson az ini helyén álló könyvtár buktatja el az írást.
fn irhatatlanna_tesz(mappa: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let jogok = |mod_ertek| {
            std::fs::set_permissions(mappa, std::fs::Permissions::from_mode(mod_ertek))
                .map_err(|h| h.to_string())
        };
        jogok(0o555)?;
        if std::fs::write(mappa.join("proba"), b"").is_err() {
            return Ok(());
        }
        jogok(0o755)?;
    }
    let ini_ut = mappa.join(".picasa.ini");
    std::fs::remove_file(&ini_ut).map_err(|h| h.to_string())?;
    std::fs::create_dir(&ini_ut).map_err(|h| h.to_string())
}

#[test]
fn az_irasi_hiba_a_hibasavon_latszik() -> Result<(), String> {
    let mut k = Kornyezet::uj(None)?;
    k.ini_ir(&[])?;
    k.kijelol(&[6])?;
    let mappa = k.mappa()?.to_path_buf();
    irhatatlanna_tesz(&mappa)?;
    k.kep_menuje(6)?;
    let eredmeny = albumtetelre(
        &mut k.proba,
        "contextMenu",
        &format!("AddToAlbumItem_{TOKEN}"),
    )
    .and_then(|()| {
        var(&mut k.proba, "a hibasáv", |proba| {
            proba
                .app
                .global::<HibasavAllapot>()
                .get_szoveg()
                .starts_with("Albumhoz adás sikertelen: ")
        })
    });
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // a takarításhoz vissza kell kapnunk az írás jogát
        std::fs::set_permissions(&mappa, std::fs::Permissions::from_mode(0o755))
            .map_err(|h| h.to_string())?;
    }
    eredmeny
}

fn kepernyo(proba: &Proba) -> Result<RgbImage, String> {
    slint::platform::update_timers_and_animations();
    proba.ablak.request_redraw();
    let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    let bajtok = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    RgbImage::from_raw(1000, 680, bajtok).ok_or_else(|| "hibás képpuffer".to_owned())
}

/// A PicasaPy-képtől eltérő képpontok száma a területen, a PicaRust-képet `(dx, dy)`-nal eltolva.
fn elteres(
    pr: &RgbImage,
    py: &RgbImage,
    (x, y, szeles, magas): (u32, u32, u32, u32),
    (dx, dy): (i32, i32),
) -> Result<(usize, usize), String> {
    let resz =
        |kep: &RgbImage, x, y| image::imageops::crop_imm(kep, x, y, szeles, magas).to_image();
    let (px, py_) = (x.saturating_add_signed(dx), y.saturating_add_signed(dy));
    let e = kepek_osszevetese(&resz(pr, px, py_), &resz(py, x, y), 64)?;
    Ok((e.eltero_pixel, e.osszes_pixel))
}

fn kiir(sor: &str) -> Result<(), String> {
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|h| h.to_string())
}

/// Sűrű szövegű részlet: az élsimítás a Qt-től néhány százalékban eltér, a helyzet viszont nem
/// térhet el. A nulla eltolásnak kell a legjobbnak lennie, és a tartalomnak egyeznie.
fn helyen_all(
    pr: &RgbImage,
    py: &RgbImage,
    nev: &str,
    terulet: (u32, u32, u32, u32),
) -> Result<(), String> {
    let (eltero, osszes) = elteres(pr, py, terulet, (0, 0))?;
    kiir(&format!("RESZLET: {nev} eltero={eltero}/{osszes}\n"))?;
    for dx in -1..=1 {
        for dy in -1..=1 {
            if elteres(pr, py, terulet, (dx, dy))?.0 < eltero {
                return Err(format!("{nev}: ({dx}, {dy}) eltolással jobban egyezne"));
            }
        }
    }
    if eltero * 100 >= osszes * 15 {
        return Err(format!("{nev}: {eltero}/{osszes} képpont tér el"));
    }
    Ok(())
}

/// A megerősítő ablak képe a `referencia` PicasaPy-képhez mérve; az elfogadó gomb szélessége a
/// feliratától függ, ezért paraméter.
fn megerosito_a_picasapy_kepen(
    referencia: &str,
    kepek: &[usize],
    (gomb_x, gomb_szel): (u32, u32),
) -> Result<(), String> {
    let mut k = Kornyezet::uj(None)?;
    k.kivetelt_ker(kepek)?;
    assert!(k.kerdez(), "a kivétel nem kért megerősítést");
    let pr = kepernyo(&k.proba)?;
    let ut = picasapy_referencia_fajl(&format!("picasapy-albumkivetel/{referencia}.png"))?;
    let py = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
    let (eltero, osszes) = elteres(&pr, &py, (334, 270, 332, 140), (0, 0))?;
    kiir(&format!(
        "FELULETHUSEG: {referencia} terulet=334,270,332x140 kuszob=64 eltero={eltero}/{osszes}\n"
    ))?;
    assert!(eltero * 20 < osszes, "{referencia}: {eltero}/{osszes}");
    // a részletek külön: az ablak 5%-ába egy elcsúszott gomb vagy sor is beleférne
    for (resz, terulet) in [
        ("gomb", (gomb_x, 375, gomb_szel, 29)),
        ("jelolo", (340, 334, 154, 29)),
        ("cim", (340, 277, 130, 15)),
        ("uzenet", (340, 305, 320, 17)),
    ] {
        helyen_all(&pr, &py, &format!("{referencia}-{resz}"), terulet)?;
    }
    Ok(())
}

#[test]
fn a_megerosito_ablak_a_picasapy_kepet_koveti() -> Result<(), String> {
    megerosito_a_picasapy_kepen("albumkivetel", &[6], (432, 108))
}

#[test]
fn a_tobbes_szamu_megerosito_is_a_picasapy_kepet_koveti() -> Result<(), String> {
    megerosito_a_picasapy_kepen("albumkivetel-tobb", &[6, 7, 8], (419, 121))
}
