//! A kép menüjének albumtételei (#990) a teljes programon, valódi egéreseményekkel: új album és
//! meglévő albumhoz adás a rácsból és a nézőből, a kivétel megerősítő ablaka és az írási hiba.

use std::io::Write;
use std::rc::Rc;

use image::RgbImage;
use pr_index::AllapotAdat;
use slint::{ModelRc, VecModel};

use super::*;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl, png_osszevetese};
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
            let vege = maradek.match_indices('\n').find_map(|(index, _)| {
                let kezdet = index + 1;
                maradek[kezdet..]
                    .strip_prefix('\r')
                    .unwrap_or(&maradek[kezdet..])
                    .starts_with('[')
                    .then_some(kezdet)
            });
            &maradek[..vege.unwrap_or(maradek.len())]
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

/// A PicasaPy nézőbeli „Eltávolítás az albumból” útjai ugyanazt a tagsági műveletet kérik.
#[test]
fn album_nezetben_a_nezo_menuje_kivesz() -> Result<(), String> {
    nezo_albumbol_kivetel("viewerMenuDelete")
}

/// A PicasaPy nézőjében csak a `Ctrl+Delete` él, a sima `Delete` nem csinál semmit (#600).
#[test]
fn album_nezetben_a_nezoben_a_sima_delete_nem_vesz_ki_kepet() -> Result<(), String> {
    let mut k = Kornyezet::uj(None)?;
    k.ini_ir(&["a.jpg", "b.jpg"])?;
    k.kijelol(&[6])?;
    k.proba.app.set_aktiv_album(TOKEN.into());
    k.proba.app.invoke_kep_megnyitva(7);
    lep(&mut k.proba);
    let elotte = ini(&k.fajlok[1]);
    k.proba.billentyu(Key::Delete);
    lep(&mut k.proba);
    assert!(!k.kerdez(), "a sima Delete kivételt kért a nézőben");
    assert!(k.proba.app.get_nezo_nyitva(), "a Delete bezárta a nézőt");
    assert_eq!(ini(&k.fajlok[1]), elotte);
    assert!(
        k.fajlok.iter().all(|kep| kep.exists()),
        "kép tűnt el a lemezről"
    );
    Ok(())
}

#[test]
fn album_nezetben_a_nezo_ctrl_delete_billentyuje_kivesz() -> Result<(), String> {
    nezo_albumbol_kivetel("Ctrl+Delete")
}

fn nezo_albumbol_kivetel(ut: &str) -> Result<(), String> {
    let mut k = Kornyezet::uj(None)?;
    k.ini_ir(&["a.jpg", "b.jpg"])?;
    k.kijelol(&[6])?;
    k.proba.app.set_aktiv_album(TOKEN.into());
    k.proba.app.invoke_kep_megnyitva(7);
    lep(&mut k.proba);
    assert!(k.proba.app.get_nezo_nyitva(), "{ut}: a néző nem nyílt meg");
    let cel = k.proba.kezelo.allapot.borrow().nezo_celkep_ut();
    assert_eq!(cel.as_deref(), Some(k.fajlok[1].as_path()), "hibás nézőcél");
    match ut {
        "viewerMenuDelete" => {
            jobb(&mut k.proba, NEZO_KOZEP);
            assert_eq!(nezo_torles_felirata(&k)?, "Eltávolítás az albumból");
            tetelre(&mut k.proba, ut)?;
        }
        "Ctrl+Delete" => modositott_billentyu(&mut k.proba, Key::Delete, Key::Control),
        _ => return Err(format!("ismeretlen kivételi út: {ut}")),
    }
    assert!(
        k.kerdez(),
        "{ut}: nem jelent meg az albumból kivétel kérdése"
    );
    bal(&mut k.proba, KIVETEL_GOMB);
    assert!(!k.kerdez(), "{ut}: Enter nem fogadta el a kivételt");
    let cel = k.fajlok[1].clone();
    var(&mut k.proba, "a nézett kép tagsága megszűnik", |_| {
        !szakasz(&ini(&cel), "b.jpg").contains(&format!("albums={TOKEN}"))
    })?;
    let nyers_ini = ini(&cel);
    assert!(
        szakasz(&nyers_ini, "a.jpg").contains(&format!("albums={TOKEN}")),
        "{ut}: a néző helyett a rács kijelölését vette ki: {nyers_ini}"
    );
    assert!(
        k.fajlok[0].exists(),
        "{ut}: a művelet lemezről törölte a képet"
    );
    Ok(())
}

/// A néző menüjének törlő tétele a mostani felirattal.
fn nezo_torles_felirata(k: &Kornyezet) -> Result<String, String> {
    let panelek = k.proba.app.global::<crate::MenuAllapot>().get_panelek();
    let felirat = panelek.iter().find_map(|panel| {
        panel
            .tetelek
            .iter()
            .find(|tetel| tetel.azonosito == "viewerMenuDelete")
            .map(|tetel| tetel.felirat.to_string())
    });
    felirat.ok_or_else(|| "nincs törlő tétel a néző menüjében".to_owned())
}

#[test]
fn mappa_nezetben_a_nezo_torlo_tetele_lemezrol_torlest_ir() -> Result<(), String> {
    let mut k = Kornyezet::uj(None)?;
    k.nezo_menuje(6);
    assert_eq!(nezo_torles_felirata(&k)?, "Törlés lemezről");
    Ok(())
}

fn modositott_billentyu(proba: &mut Proba, billentyu: Key, modosit: Key) {
    proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: modosit.into(),
        });
    proba.billentyu(billentyu);
    proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::KeyReleased {
            text: modosit.into(),
        });
    proba.kezelo.utem(&proba.app);
}

#[test]
fn az_album_kivetel_kerdese_kulso_kattintasra_egyre_es_billentyure_is_valaszol(
) -> Result<(), String> {
    let mut k = Kornyezet::uj(None)?;
    k.ini_ir(&["a.jpg"])?;
    k.kivetelt_ker(&[6])?;
    assert!(k.kerdez());
    bal(&mut k.proba, (100.0, 100.0));
    assert!(!k.kerdez(), "a párbeszéden kívüli kattintás nem zárt");
    assert!(
        szakasz(&k.ini(), "a.jpg").contains(&format!("albums={TOKEN}")),
        "a külső kattintás kivételt indított"
    );

    k.kivetelt_ker(&[6])?;
    k.proba.billentyu(Key::Escape);
    assert!(!k.kerdez(), "az Esc nem zárta a kérdést");

    k.kivetelt_ker(&[6])?;
    k.proba.billentyu(Key::Tab);
    k.proba.billentyu(Key::Space);
    assert!(k.kerdez(), "a szóköz a jelölőn bezárta a kérdést");
    k.proba.billentyu(Key::Tab);
    k.proba.billentyu(Key::Return);
    assert!(
        !k.kerdez(),
        "az Enter nem fogadta el a fókuszban lévő Igent"
    );
    assert!(
        k.proba
            .app
            .global::<crate::felulet_generalt::BeallitasokAllapot>()
            .get_album_kivetel_kerdes_nelkul(),
        "a szóközzel bejelölt beállítás nem lépett életbe"
    );
    Ok(())
}

#[test]
fn csillagozott_albumbol_kivetel_a_feluleten_azonnal_leveszi_a_csillagot() -> Result<(), String> {
    let mut k = Kornyezet::uj(None)?;
    let ut = k.fajlok[0].clone();
    std::fs::write(k.mappa()?.join(".picasa.ini"), "[a.jpg]\r\nstar=yes\r\n")
        .map_err(|hiba| hiba.to_string())?;
    k.kijelol(&[6])?;
    if !k.proba.kezelo.allapot.borrow().csillag_e(&ut) {
        k.proba.kezelo.allapot.borrow_mut().csillag_kapcsol(&ut);
    }
    k.proba.app.set_aktiv_album("]star".into());
    k.kep_menuje(6)?;
    assert!(
        k.proba.kezelo.allapot.borrow().csillag_e(&ut),
        "a kivétel előtt a rács csillagosnak mutatja a képet"
    );
    tetelre(&mut k.proba, "contextMenuRemoveFromAlbum")?;
    bal(&mut k.proba, KIVETEL_GOMB);
    var(&mut k.proba, "a csillagkulcs törlődik", |_| {
        !ini(&ut).contains("star=yes")
    })?;
    var(&mut k.proba, "a csillagozott nézet frissül", |proba| {
        !proba.kezelo.allapot.borrow().csillag_e(&ut)
    })
}

#[test]
fn az_album_kivetel_irasi_hibaja_a_hibasavon_latszik() -> Result<(), String> {
    let mut k = Kornyezet::uj(None)?;
    k.ini_ir(&["a.jpg"])?;
    let mappa = k.mappa()?.to_path_buf();
    let ini_ut = mappa.join(".picasa.ini");
    std::fs::rename(&ini_ut, mappa.join("Picasa.ini")).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir(&ini_ut).map_err(|hiba| hiba.to_string())?;
    k.kivetelt_ker(&[6])?;
    assert!(k.kerdez(), "a kivétel nem kért megerősítést");
    bal(&mut k.proba, KIVETEL_GOMB);
    assert!(!k.kerdez(), "az Enter nem fogadta el a kivételt");
    var(&mut k.proba, "a kivétel írási hibája", |proba| {
        !proba.app.global::<HibasavAllapot>().get_szoveg().is_empty()
    })?;
    let szoveg = k.proba.app.global::<HibasavAllapot>().get_szoveg();
    assert!(
        szoveg.starts_with("Az eltávolítás az albumból sikertelen: "),
        "más hiba jelent meg: {szoveg}"
    );
    Ok(())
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

#[test]
fn az_albumhoz_adas_almenuje_a_picasapy_kepet_koveti() -> Result<(), String> {
    let mut k = Kornyezet::uj(None)?;
    k.kijelol(&[6])?;
    // a kép mappája nyitva van, ahogy a PicasaPy képén (#1000)
    k.proba.app.set_aktiv_mappa(0);
    k.kep_menuje(6)?;
    let (x, y, szelesseg, magassag) = super::tetel_hely(&k.proba, "contextMenuAddToAlbum")?;
    k.proba
        .kattint(x + szelesseg / 2.0, y + magassag / 2.0, &[]);
    k.proba.menut_rajzol();
    let gyoker = usize::try_from(k.proba.app.global::<HelyiMenuAllapot>().get_panel())
        .map_err(|hiba| hiba.to_string())?;
    let almenu = usize::try_from(k.proba.app.global::<MenuAllapot>().get_al1())
        .map_err(|hiba| format!("a meglévő album almenüje nem nyílt meg: {hiba}"))?;
    assert_ne!(gyoker, almenu, "a képmenü gyökere és az almenü azonos");
    let pr = kepernyo(&k.proba)?;
    let tmp = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("990-albumalmenu-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(|hiba| hiba.to_string())?;
    for (nev, panel, fajl) in [
        ("albumhozadas-menu", gyoker, "menu.png"),
        ("albumhozadas-almenu", almenu, "almenu.png"),
    ] {
        let (x, y, szelesseg, magassag) = panel_terulet(&k.proba, panel)?;
        let pr_ut = tmp.join(format!("{nev}.png"));
        let py_ut = picasapy_referencia_fajl(&format!("picasapy-albumhozzaadas/{fajl}"))?;
        let (py_szel, py_mag) = image::image_dimensions(&py_ut).map_err(|hiba| hiba.to_string())?;
        if szelesseg.abs_diff(py_szel) > 1 || magassag.abs_diff(py_mag) > 1 {
            return Err(format!(
                "{nev}: a menü mérete {szelesseg}x{magassag}, a PicasaPyé {py_szel}x{py_mag}"
            ));
        }
        let mert_szel = szelesseg.min(py_szel);
        let mert_mag = magassag.min(py_mag);
        let maszkolt =
            szelesseg as usize * magassag as usize - mert_szel as usize * mert_mag as usize;
        image::imageops::crop_imm(&pr, x, y, mert_szel, mert_mag)
            .to_image()
            .save(&pr_ut)
            .map_err(|hiba| hiba.to_string())?;
        let elteres = png_osszevetese(&pr_ut, &py_ut, 64)?;
        kiir(&format!(
            "FELULETHUSEG: {nev} terulet={x},{y},{szelesseg}x{magassag} kuszob=64 eltero={}/{}{}\n",
            elteres.eltero_pixel,
            elteres.osszes_pixel,
            if maszkolt == 0 {
                String::new()
            } else {
                format!(" maszkolt_pixel={maszkolt}")
            }
        ))?;
        assert!(
            elteres.eltero_pixel * 20 < elteres.osszes_pixel,
            "{nev}: {} / {}",
            elteres.eltero_pixel,
            elteres.osszes_pixel
        );
    }
    std::fs::remove_dir_all(&tmp).map_err(|hiba| hiba.to_string())?;
    Ok(())
}

fn panel_terulet(proba: &Proba, panel: usize) -> Result<(u32, u32, u32, u32), String> {
    let pontok = proba.menupontok.borrow();
    let sorok: Vec<_> = pontok
        .iter()
        .filter(|(index, ..)| *index == panel as i32)
        .collect();
    let bal = sorok
        .iter()
        .map(|(_, _, x, ..)| *x)
        .reduce(f32::min)
        .ok_or_else(|| format!("a(z) {panel} menüpanel nem rajzolódott ki"))?;
    let felso = sorok
        .iter()
        .map(|(_, _, _, y, ..)| *y)
        .reduce(f32::min)
        .ok_or_else(|| format!("a(z) {panel} menüpanelnek nincs felső sora"))?;
    let jobb = sorok
        .iter()
        .map(|(_, _, x, _, szelesseg, _)| *x + *szelesseg)
        .reduce(f32::max)
        .ok_or_else(|| format!("a(z) {panel} menüpanelnek nincs jobb széle"))?;
    let also = sorok
        .iter()
        .map(|(_, _, _, y, _, magassag)| *y + *magassag)
        .reduce(f32::max)
        .ok_or_else(|| format!("a(z) {panel} menüpanelnek nincs alsó sora"))?;
    Ok((
        (bal - 1.0).floor() as u32,
        (felso - 1.0).floor() as u32,
        (jobb - bal + 2.0).ceil() as u32,
        (also - felso + 2.0).ceil() as u32,
    ))
}

#[path = "albumtagsag_nezo_utolso_990_tesztek.rs"]
mod nezo_utolso_990;

#[path = "albumtagsag_ketkep_955_tesztek.rs"]
mod ketkep_955;
