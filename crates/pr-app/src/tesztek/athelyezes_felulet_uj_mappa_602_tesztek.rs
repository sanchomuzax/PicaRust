//! A #602 üres albumának valódi menü- és billentyűútja, a mentett mezők visszaolvasása az
//! indexből, és a PicasaPy-képpróba.

use super::*;
use crate::felulet_generalt::KeresoAllapot;
use crate::MenuAllapot;
use pr_index::{Index, IndexUresAlbum};
use pr_scan::{Foto, Mappa, Valtozasok};
use slint::platform::Key;
use slint::{Model, ModelRc};
use std::time::Duration;

/// A PicasaPy `createEmptyAlbum` hibája a magyar fordításból (`picasapy_hu.ts`).
const MAPPA_HIBA: &str = "Albumot csak indexelt képmappába lehet menteni.";

/// Egy valódi mappából álló képtár a profil-indexével.
struct Keptar {
    mappa: IdeiglenesMappa,
    gyorstar: IdeiglenesMappa,
}

impl Keptar {
    /// A mappa bekerül az indexbe; az ini-jében egy régi album és egy csillagos kép áll.
    fn uj(nev: &str) -> Result<Self, String> {
        let keptar = Self {
            mappa: ideiglenes_mappa(&format!("{nev}-mappa"))?,
            gyorstar: ideiglenes_mappa(&format!("{nev}-profil"))?,
        };
        let mut index = Index::megnyit(&keptar.index_ut()).map_err(|hiba| hiba.to_string())?;
        let mappa = keptar.index_mappa(&[]);
        index.frissit(&[mappa]).map_err(|h| h.to_string())?;
        Ok(keptar)
    }

    fn index_ut(&self) -> PathBuf {
        self.gyorstar.join(crate::munkasok::INDEX_FAJL)
    }

    fn index_mappa(&self, kepek: &[&str]) -> Mappa {
        Mappa {
            ut: self.mappa.to_path_buf(),
            nev: "mappa".to_owned(),
            fotok: kepek
                .iter()
                .map(|kep| Foto {
                    ut: self.mappa.join(kep),
                    meret: 1,
                    mtime_ns: 0,
                })
                .collect(),
        }
    }

    /// A próbapad ezzel a képtárral: az oldalsáv és a rács a mappát mutatja, megnyitott mappa
    /// és kijelölés nélkül.
    fn proba(&self, kepek: &[&str]) -> Result<Proba, String> {
        let proba = Proba::uj_gyorstarral(680, self.gyorstar.to_path_buf())?;
        konyvtarat_cserel(&proba, &[self.index_mappa(kepek)]);
        // az albumok listája is az ablakhoz kötve, ahogy induláskor
        proba.app.set_albumok(ModelRc::from(std::rc::Rc::clone(
            &proba.kezelo.oldalsav_kezelo.borrow().albumok.lista,
        )));
        crate::menusor_felulet::bekot(&proba.app);
        Ok(proba)
    }

    /// Az újranyitott index üres albumai, minden mentett mezővel.
    fn ures_albumok(&self) -> Result<Vec<IndexUresAlbum>, String> {
        Index::megnyit(&self.index_ut())
            .and_then(|index| index.ures_albumok())
            .map_err(|hiba| hiba.to_string())
    }
}

fn konyvtarat_cserel(proba: &Proba, mappak: &[Mappa]) {
    let mut oldalsav = proba.kezelo.oldalsav_kezelo.borrow_mut();
    oldalsav.alkalmaz_mappak(&proba.app, mappak);
    drop(oldalsav);
    let mut allapot = proba.kezelo.allapot.borrow_mut();
    let _ = allapot.alkalmaz_valtozasok(mappak, &Valtozasok::default());
    proba.kezelo.modell.ujraepit();
}

/// Az oldalsáv mappasorának kattintása: ettől lesz a mappa a megnyitott (PicasaPy
/// `currentFolder`).
fn mappat_megnyit(proba: &mut Proba, mappa: &Path) -> Result<(), String> {
    let ut = mappa.to_string_lossy().into_owned();
    let sor = proba
        .app
        .get_mappak()
        .iter()
        .position(|elem| elem.fajta == "folder" && elem.ut.as_str() == ut)
        .ok_or("a mappa sora nincs az oldalsávban")?;
    let sor = i32::try_from(sor).map_err(|h| h.to_string())?;
    proba.app.invoke_mappa_valasztva(sor);
    proba.kezelo.utem(&proba.app);
    let megnyitott = proba.kezelo.oldalsav_kezelo.borrow();
    assert_eq!(megnyitott.modell.aktiv_ut(), Some(ut.as_str()));
    Ok(())
}

fn billentyu(proba: &mut Proba, jel: impl Into<SharedString>) {
    let text: SharedString = jel.into();
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text });
    proba.kezelo.utem(&proba.app);
}

/// Ctrl és egy betű, valódi billentyűeseményekkel.
fn ctrl(proba: &mut Proba, betu: &str) {
    let ctrl: SharedString = Key::Control.into();
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
    billentyu(proba, betu);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: ctrl });
}

/// A menüsor parancsa az azonosítójával: ugyanaz az út, amelyet a menütétel kattintása jár.
fn menuparancs(proba: &mut Proba, azonosito: &str) {
    let menu = proba.app.global::<MenuAllapot>();
    menu.invoke_valaszt(azonosito.into());
    proba.kezelo.utem(&proba.app);
    rajzol(proba);
}

fn ablak_nyitva(proba: &Proba) -> bool {
    proba.app.global::<AthelyezesAllapot>().get_lap() == AthelyezesLap::UjMappa
}

fn hibasav(proba: &Proba) -> String {
    proba
        .app
        .global::<HibasavAllapot>()
        .get_szoveg()
        .to_string()
}

fn var_amig(proba: &mut Proba, mire: &str, kesz: impl Fn(&Proba) -> bool) -> Result<(), String> {
    let hatarido = std::time::Instant::now() + Duration::from_secs(10);
    while !kesz(proba) {
        if std::time::Instant::now() > hatarido {
            return Err(format!(
                "nem következett be: {mire}; hibasáv: {:?}, ablak nyitva: {}",
                hibasav(proba),
                ablak_nyitva(proba)
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
        proba.kezelo.utem(&proba.app);
    }
    Ok(())
}

/// Megvárja, hogy az új album megnyíljon, és visszaadja az azonosítóját.
fn megnyilt_album(proba: &mut Proba) -> Result<String, String> {
    var_amig(proba, "az új album megnyílik", |p| {
        !p.app.get_aktiv_album().is_empty()
    })?;
    Ok(proba.app.get_aktiv_album().to_string())
}

/// Enter a nyitott ablakon, majd a PicasaPy hibája; album nem keletkezik.
fn mentes_mappahibat_ad(proba: &mut Proba, sorok_elotte: usize) -> Result<(), String> {
    assert!(
        ablak_nyitva(proba),
        "az Új album célmappa nélkül is megnyitja a párbeszédet"
    );
    billentyu(proba, Key::Return);
    var_amig(proba, "hiba a célmappa nélküli mentésre", |p| {
        !hibasav(p).is_empty()
    })?;
    assert_eq!(hibasav(proba), MAPPA_HIBA);
    assert!(!ablak_nyitva(proba));
    assert!(proba.app.get_aktiv_album().is_empty());
    assert_eq!(proba.app.get_albumok().row_count(), sorok_elotte);
    let hibasav = proba.app.global::<HibasavAllapot>();
    hibasav.set_szoveg(Default::default());
    Ok(())
}

#[test]
fn az_album_celmappaja_a_megnyitott_mappa_enelkul_a_kep_mappaja() {
    let megnyitott = PathBuf::from("kepek/nyar");
    let kep = PathBuf::from("kepek/tel/a.jpg");
    let elso = PathBuf::from("kepek/elso");
    assert_eq!(
        album_celmappa(Some(megnyitott.clone()), Some(&kep), Some(elso.clone())),
        Some(megnyitott)
    );
    assert_eq!(
        album_celmappa(None, Some(&kep), Some(elso.clone())),
        Some(PathBuf::from("kepek/tel"))
    );
    // friss indítás után, kattintás és kijelölés nélkül a könyvtár első mappája a cél (#687)
    assert_eq!(album_celmappa(None, None, Some(elso.clone())), Some(elso));
    // mappa nélküli képútból és könyvtár nélkül nincs célmappa
    assert_eq!(
        album_celmappa(None, Some(&PathBuf::from("a.jpg")), None),
        None
    );
    assert_eq!(album_celmappa(None, None, None), None);
}

#[test]
fn local_empty_album_602_mappa_nelkul_es_indexen_kivuli_mappaba_mentes_hibat_ad(
) -> Result<(), String> {
    let keptar = Keptar::uj("mentesi-hiba")?;
    let idegen = ideiglenes_mappa("mentesi-hiba-idegen")?;
    let mut proba = keptar.proba(&[])?;
    let sorok = proba.app.get_albumok().row_count();
    rajzol(&proba);
    // 1. friss indítás után kattintás nélkül: nincs megnyitott mappa és kijelölés sem,
    // az album a könyvtár első mappájába mentődik (#687)
    ctrl(&mut proba, "n");
    rajzol(&proba);
    assert!(ablak_nyitva(&proba), "az Új album ablaka nem nyílt meg");
    billentyu(&mut proba, Key::Return);
    megnyilt_album(&mut proba)?;
    assert_eq!(keptar.ures_albumok()?[0].mappa, keptar.mappa.to_path_buf());
    // 2. a megnyitott mappa nincs az indexben
    konyvtarat_cserel(
        &proba,
        &[Mappa {
            ut: idegen.to_path_buf(),
            nev: "idegen".to_owned(),
            fotok: Vec::new(),
        }],
    );
    mappat_megnyit(&mut proba, &idegen)?;
    menuparancs(&mut proba, "menuFileNewAlbum");
    mentes_mappahibat_ad(&mut proba, sorok + 1)?;
    // 3. profil-index nélkül nincs hova menteni
    proba.kezelo.gyorstar = None;
    menuparancs(&mut proba, "menuFileNewAlbum");
    mentes_mappahibat_ad(&mut proba, sorok + 1)?;
    assert_eq!(keptar.ures_albumok()?.len(), 1);
    // 4. újraindítás ugyanazzal a profillal, külön szálon: az album sora kattintás nélkül áll
    drop(proba);
    let indit = || -> Result<Vec<String>, String> {
        let mut ujra = keptar.proba(&[])?;
        ujra.kezelo.indulo = Default::default();
        let (gyokerek, hatarido) = ([keptar.mappa.to_path_buf()], Duration::from_secs(20));
        ujra.kezelo.olvasd_be(&keptar.gyorstar, &gyokerek, true);
        ujra.kezelo.varj_indulora(&ujra.app, hatarido)?;
        let albumok = ujra.app.get_albumok();
        Ok(albumok.iter().map(|elem| elem.nev.to_string()).collect())
    };
    let nevek = std::thread::scope(|szal| szal.spawn(indit).join())
        .map_err(|_| "az újraindított próbapad szála pánikolt".to_owned())??;
    assert!(nevek.iter().any(|nev| nev == "Névtelen"), "{nevek:?}");
    Ok(())
}

#[test]
fn local_empty_album_602_app_file_menu_az_indexbe_ment_es_az_inihez_nem_nyul() -> Result<(), String>
{
    let keptar = Keptar::uj("index")?;
    let ini_ut = keptar.mappa.join(".picasa.ini");
    let ini_elotte = std::fs::read(&ini_ut).map_err(|hiba| hiba.to_string())?;
    let mut proba = keptar.proba(&[])?;
    mappat_megnyit(&mut proba, &keptar.mappa)?;

    // valódi egérkattintás a Fájl menün, majd az Új album... során
    proba.menupont_kattintas("menuFile", "menuFileNewAlbum")?;
    rajzol(&proba);
    assert!(
        ablak_nyitva(&proba),
        "a Fájl > Új album... nem nyitotta meg az ablakot"
    );
    let datum = uj_mappa::datum_iso(&proba.app.global::<UjMappaAllapot>().get_datum())
        .filter(|iso| !iso.is_empty())
        .ok_or("az ablak dátuma nem a mai nap")?;
    billentyu(&mut proba, Key::Return);
    let token = megnyilt_album(&mut proba)?;

    assert_eq!(
        std::fs::read(&ini_ut).map_err(|hiba| hiba.to_string())?,
        ini_elotte
    );
    // az újranyitott index a kezdőértékeket adja vissza: Névtelen, mai nap, zene nélkül
    assert_eq!(
        keptar.ures_albumok()?,
        [IndexUresAlbum {
            token: token.clone(),
            mappa: keptar.mappa.to_path_buf(),
            nev: Some("Névtelen".to_owned()),
            datum,
            hely: String::new(),
            leiras: String::new(),
            zene_be: false,
            zene: String::new(),
        }]
    );
    let index = Index::megnyit(&keptar.index_ut()).map_err(|hiba| hiba.to_string())?;
    let albumok = index
        .album_mappa_adatok(&[keptar.index_mappa(&[])])
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        albumok[0]
            .albumok
            .iter()
            .map(|album| (album.token.as_str(), album.nev.as_deref()))
            .collect::<Vec<_>>(),
        [
            ("regi", Some("Regi album")),
            (token.as_str(), Some("Névtelen"))
        ]
    );
    assert!(proba.kezelo.allapot.borrow().fotok.is_empty());
    Ok(())
}

#[test]
fn a_fajl_menu_uj_albumja_ures_albumot_ir_az_indexbe() -> Result<(), String> {
    let keptar = Keptar::uj("ui")?;
    let ini_ut = keptar.mappa.join(".picasa.ini");
    let ini_elotte = std::fs::read(&ini_ut).map_err(|hiba| hiba.to_string())?;
    let mut proba = keptar.proba(&[])?;
    mappat_megnyit(&mut proba, &keptar.mappa)?;
    // a zene `Tallózás…` gombja a próba választóját nyitja, valódi ablak nélkül
    proba.kezelo.athelyezes.zene.valaszto =
        std::sync::Arc::new(|_: &crate::fajlvalaszto::FajlSzuro| {
            Ok::<_, String>(Some(PathBuf::from("zene/dal.mp3")))
        });
    proba.ablak.set_size(slint::PhysicalSize::new(1000, 675));
    let elmozdulas = parbeszed_elmozdulas(675);
    // aktív keresés mellett készül az album: megnyitáskor törlődik
    proba.kezelo.keress(&proba.app, "nyár");
    rajzol(&proba);

    menuparancs(&mut proba, "menuFileNewAlbum");
    proba.kezelo.utem(&proba.app);
    {
        let mezok = proba.app.global::<UjMappaAllapot>();
        assert!(ablak_nyitva(&proba));
        assert!(mezok.get_album_mod());
        assert_eq!(mezok.get_nev(), "Névtelen");
        assert!(uj_mappa::datum_iso(&mezok.get_datum()).is_some_and(|iso| !iso.is_empty()));
    }

    // az Automatikus dátum gomb üríti a mezőt; a dátum ezután gépelve kerül bele
    kattint(&mut proba, 614.0, 264.0 + elmozdulas);
    assert_eq!(proba.app.global::<UjMappaAllapot>().get_datum(), "");
    kattint(&mut proba, 470.0, 265.0 + elmozdulas);
    gepel(&mut proba, "2026. 12. 19.");
    assert_eq!(
        proba.app.global::<UjMappaAllapot>().get_datum(),
        "2026. 12. 19."
    );

    kattint(&mut proba, 606.0, 231.0 + elmozdulas);
    ctrl(&mut proba, "a");
    gepel(&mut proba, "Teszt album");
    // zene: a jelölőnégyzet, majd a Tallózás… a választott útvonallal
    kattint(&mut proba, 439.0, 295.0 + elmozdulas);
    assert!(proba.app.global::<UjMappaAllapot>().get_zene_be());
    kattint(&mut proba, 737.0, 319.0 + elmozdulas);
    var_amig(&mut proba, "a választott zene a mezőben", |p| {
        p.app.global::<UjMappaAllapot>().get_zene() == "zene/dal.mp3"
    })?;
    kattint(&mut proba, 606.0, 350.0 + elmozdulas);
    gepel(&mut proba, "Budapest");
    kattint(&mut proba, 606.0, 402.0 + elmozdulas);
    gepel(&mut proba, "Proba leiras");
    kattint(&mut proba, 644.0, 472.0 + elmozdulas);

    // #602: az OK után az új album sora is látszik a bal oldalon, a csillagos képek sora
    // után, nulla képpel, és megnyílik üres rácsban, kijelölés nélkül
    let azonosito = megnyilt_album(&mut proba)?;
    rajzol(&proba);
    assert_eq!(
        std::fs::read(&ini_ut).map_err(|hiba| hiba.to_string())?,
        ini_elotte
    );
    // a felületen megadott minden mező visszajön az újranyitott indexből
    let elso = IndexUresAlbum {
        token: azonosito.clone(),
        mappa: keptar.mappa.to_path_buf(),
        nev: Some("Teszt album".to_owned()),
        datum: "2026-12-19".to_owned(),
        hely: "Budapest".to_owned(),
        leiras: "Proba leiras".to_owned(),
        zene_be: true,
        zene: "zene/dal.mp3".to_owned(),
    };
    assert_eq!(keptar.ures_albumok()?, std::slice::from_ref(&elso));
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
    assert!(proba.kezelo.allapot.borrow().fotok.is_empty());
    assert!(!proba.app.get_van_kijeloles());
    assert_eq!(
        proba.app.global::<KeresoAllapot>().get_szoveg(),
        "",
        "az album megnyitása nem törölte a keresést"
    );

    // a Mégse (Esc) a nézetet sem változtatja: ugyanaz az album marad nyitva, és nem kerül
    // új sor se a bal oldalra, se az indexbe
    proba.ablak.set_size(slint::PhysicalSize::new(1000, 680));
    menuparancs(&mut proba, "menuFileNewAlbum");
    billentyu(&mut proba, Key::Escape);
    assert!(!ablak_nyitva(&proba));
    assert_eq!(proba.app.get_aktiv_album().as_str(), azonosito);
    assert_eq!(proba.app.get_albumok().row_count(), 2);
    assert_eq!(keptar.ures_albumok()?, std::slice::from_ref(&elso));

    // Album-nézetből, üres névvel és üres dátummal is jön létre album, a korábban megnyitott
    // mappához (PicasaPy `currentFolder`): a sor neve "Album <azonosító eleje>", a névvel
    // bíró albumok után áll, és megnyílik.
    proba.ablak.set_size(slint::PhysicalSize::new(1000, 685));
    let elmozdulas = parbeszed_elmozdulas(685);
    menuparancs(&mut proba, "menuFileNewAlbum");
    kattint(&mut proba, 606.0, 231.0 + elmozdulas);
    ctrl(&mut proba, "a");
    billentyu(&mut proba, Key::Backspace);
    assert_eq!(proba.app.global::<UjMappaAllapot>().get_nev(), "");
    kattint(&mut proba, 614.0, 264.0 + elmozdulas);
    assert_eq!(proba.app.global::<UjMappaAllapot>().get_datum(), "");
    kattint(&mut proba, 644.0, 472.0 + elmozdulas);
    var_amig(&mut proba, "az üres nevű album sora megjelenik", |p| {
        p.app.get_albumok().row_count() == 3
    })?;
    let utolso = proba
        .app
        .get_albumok()
        .row_data(2)
        .ok_or("nincs harmadik sor")?;
    assert!(utolso.nev.starts_with("Album "), "{}", utolso.nev);
    assert_eq!(proba.app.get_aktiv_album().as_str(), utolso.token.as_str());
    // az újranyitott indexben a második sor is megvan, ugyanahhoz a mappához, üres mezőkkel
    let masodik = IndexUresAlbum {
        token: utolso.token.to_string(),
        mappa: keptar.mappa.to_path_buf(),
        nev: None,
        datum: String::new(),
        hely: String::new(),
        leiras: String::new(),
        zene_be: false,
        zene: String::new(),
    };
    assert_eq!(keptar.ures_albumok()?, [elso, masodik]);
    Ok(())
}

#[test]
fn az_uj_album_az_indexbe_ment_ha_az_ini_nem_irhato() -> Result<(), String> {
    // Az üres album az indexbe kerül, ezért az ini útvonalának nem írhatósága nem akadály.
    let keptar = Keptar::uj("ini-hiba")?;
    let ini_ut = keptar.mappa.join(".picasa.ini");
    std::fs::remove_file(&ini_ut).map_err(|h| h.to_string())?;
    std::fs::create_dir(&ini_ut).map_err(|h| h.to_string())?;
    let mut proba = keptar.proba(&[])?;
    mappat_megnyit(&mut proba, &keptar.mappa)?;
    let sorok_elotte = proba.app.get_albumok().row_count();

    menuparancs(&mut proba, "menuFileNewAlbum");
    billentyu(&mut proba, Key::Return);
    let token = megnyilt_album(&mut proba)?;
    assert_eq!(hibasav(&proba), "");
    assert_eq!(proba.app.get_albumok().row_count(), sorok_elotte + 1);
    assert!(ini_ut.is_dir());
    let albumok = keptar.ures_albumok()?;
    assert_eq!(albumok.len(), 1, "{albumok:?}");
    assert_eq!(albumok[0].token, token);
    Ok(())
}

#[test]
fn megnyithatatlan_indexnel_az_uj_album_hibat_ad_es_a_nezet_marad() -> Result<(), String> {
    let keptar = Keptar::uj("index-hiba")?;
    let mut proba = keptar.proba(&[])?;
    mappat_megnyit(&mut proba, &keptar.mappa)?;
    let sorok_elotte = proba.app.get_albumok().row_count();
    // a profil helyén közönséges fájl áll: az index ott se létre nem hozható, se nem írható
    // (jogosultságtól függetlenül, rendszergazdaként is)
    let foglalt = keptar.gyorstar.join("foglalt");
    std::fs::write(&foglalt, b"nem mappa").map_err(|h| h.to_string())?;
    proba.kezelo.gyorstar = Some(foglalt.join("profil"));

    menuparancs(&mut proba, "menuFileNewAlbum");
    assert!(ablak_nyitva(&proba));
    billentyu(&mut proba, Key::Return);
    var_amig(&mut proba, "hiba a megnyithatatlan indexre", |p| {
        !hibasav(p).is_empty()
    })?;
    let hiba = hibasav(&proba);
    assert!(
        hiba.starts_with("Az albumot nem sikerült menteni: "),
        "{hiba}"
    );
    assert!(!ablak_nyitva(&proba));
    assert!(proba.app.get_aktiv_album().is_empty());
    assert_eq!(proba.app.get_albumok().row_count(), sorok_elotte);
    // a könyvtár nézete marad: a rács nem váltott üres albumra, és a valódi index is érintetlen
    assert!(std::fs::read(&foglalt).is_ok_and(|tartalom| tartalom == b"nem mappa"));
    assert!(keptar.ures_albumok()?.is_empty());
    Ok(())
}

#[test]
fn nyitott_athelyezesi_ablaknal_az_uj_album_parancs_nem_valt_modot() -> Result<(), String> {
    let keptar = Keptar::uj("mod")?;
    let kep = keptar.mappa.join("b.jpg");
    std::fs::write(&kep, b"kep").map_err(|h| h.to_string())?;
    let mut proba = keptar.proba(&["b.jpg"])?;
    mappat_megnyit(&mut proba, &keptar.mappa)?;
    let sorok_elotte = proba.app.get_albumok().row_count();
    // az „Áthelyezés új mappába” ablak a képpel: a kezelő azt kapja, amit a menü adna
    proba
        .kezelo
        .athelyezes
        .uj_mappa_nyitas(&proba.app, vec![kep], None, "2026-12-16");
    rajzol(&proba);
    assert!(ablak_nyitva(&proba));
    assert!(!proba.app.global::<UjMappaAllapot>().get_album_mod());

    // a nyitott ablak alatt kiváltott Új album parancs hatástalan: a mód és a mezők maradnak
    menuparancs(&mut proba, "menuFileNewAlbum");
    assert!(ablak_nyitva(&proba));
    assert!(
        !proba.app.global::<UjMappaAllapot>().get_album_mod(),
        "az Új album parancs átállította a nyitott áthelyezési ablak módját"
    );

    // az OK ezért áthelyez: létrejön az új mappa a képpel, album nem készül
    billentyu(&mut proba, Key::Return);
    let uj_kep = keptar.mappa.join("Névtelen").join("b.jpg");
    var_amig(&mut proba, "a kép az új mappába kerül", |_| {
        uj_kep.is_file()
    })?;
    assert!(proba.app.get_aktiv_album().is_empty());
    assert_eq!(proba.app.get_albumok().row_count(), sorok_elotte);
    assert!(keptar.ures_albumok()?.is_empty());
    Ok(())
}

#[test]
fn kijelolt_keppel_az_uj_album_a_kep_mappajahoz_kerul_es_nyitott_ablaka_modot_nem_valt(
) -> Result<(), String> {
    let keptar = Keptar::uj("kijelolt")?;
    let mut proba = keptar.proba(&["b.jpg"])?;
    rajzol(&proba);
    // egyetlen mappasor sincs megnyitva az oldalsávon: a cél a kijelölt kép mappája
    proba.kep_kattintas(0, &[])?;
    assert_eq!(proba.kijelolt(), [0]);
    menuparancs(&mut proba, "menuFileNewAlbum");
    assert!(ablak_nyitva(&proba));

    // nyitott albumablaknál az Áthelyezés új mappába parancs sem vált módot
    menuparancs(&mut proba, "menuFileMoveToNewFolder");
    assert!(ablak_nyitva(&proba));
    assert!(
        proba.app.global::<UjMappaAllapot>().get_album_mod(),
        "az Áthelyezés új mappába parancs átállította a nyitott albumablak módját"
    );

    billentyu(&mut proba, Key::Return);
    let token = megnyilt_album(&mut proba)?;
    // a PicasaPy módjára a kijelölt kép nem kerül az albumba: üres album a kép mappájához
    let albumok = keptar.ures_albumok()?;
    assert_eq!(albumok.len(), 1, "{albumok:?}");
    assert_eq!(albumok[0].token, token);
    assert_eq!(albumok[0].mappa, keptar.mappa.to_path_buf());
    assert!(proba.kezelo.allapot.borrow().fotok.is_empty());
    assert!(!keptar.mappa.join("Névtelen").exists());
    Ok(())
}

#[test]
fn a_nezobol_inditott_uj_album_utan_a_nezo_nyitva_marad_es_alatta_az_uj_album_all(
) -> Result<(), String> {
    // PicasaPy-mérés (2026-12-23, offscreen, valódi Ctrl+N és OK a nézőben): a `viewerOpen`
    // igaz marad, alatta a nézet az új albumra vált; a nézőből kilépve az üres album rácsa áll.
    let keptar = Keptar::uj("nezo")?;
    let mut proba = keptar.proba(&["b.jpg"])?;
    mappat_megnyit(&mut proba, &keptar.mappa)?;
    proba.app.set_nezo_nyitva(true);
    slint::platform::update_timers_and_animations();
    rajzol(&proba);

    ctrl(&mut proba, "n");
    rajzol(&proba);
    assert!(
        ablak_nyitva(&proba),
        "a Ctrl+N a nézőben nem nyitotta meg az ablakot"
    );
    assert!(proba.app.global::<UjMappaAllapot>().get_album_mod());
    billentyu(&mut proba, Key::Return);
    let token = megnyilt_album(&mut proba)?;
    assert!(
        proba.app.get_nezo_nyitva(),
        "az új album bezárta a nézőt (a PicasaPy nyitva hagyja)"
    );

    // vissza a könyvtárba: az új album üres rácsa látszik, a sora ki van választva
    proba.app.invoke_vissza();
    proba.kezelo.utem(&proba.app);
    rajzol(&proba);
    assert!(!proba.app.get_nezo_nyitva());
    assert_eq!(proba.app.get_aktiv_album().as_str(), token);
    assert!(proba.kezelo.allapot.borrow().fotok.is_empty());
    let albumok = keptar.ures_albumok()?;
    assert_eq!(albumok.len(), 1, "{albumok:?}");
    assert_eq!(albumok[0].mappa, keptar.mappa.to_path_buf());
    Ok(())
}

/// A PicasaPy `geometria.txt` egy sora: x, y, szélesség, magasság.
fn geometria(nev: &str) -> Result<(u32, u32, u32, u32), String> {
    let ut =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-album-tulajdonsagok/geometria.txt")?;
    let szoveg = std::fs::read_to_string(ut).map_err(|hiba| hiba.to_string())?;
    let sor = szoveg
        .lines()
        .find_map(|sor| sor.strip_prefix(nev)?.strip_prefix(' '))
        .ok_or_else(|| format!("nincs {nev} sor a geometriában"))?;
    let szamok = sor
        .split_whitespace()
        .map(|szam| szam.parse::<u32>().map_err(|hiba| hiba.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    match szamok[..] {
        [x, y, szelesseg, magassag] => Ok((x, y, szelesseg, magassag)),
        _ => Err(format!("hibás {nev} sor a geometriában: {sor}")),
    }
}

/// A próbapad „mai napja”: a helyi idő eltérése úgy áll, hogy a mostani pillanat a megadott
/// UTC-másodpercre essen.
#[cfg(unix)]
fn ma_legyen(proba: &Proba, utc_mp: i64) -> Result<(), String> {
    let most = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|hiba| hiba.to_string())?;
    let most = i64::try_from(most.as_secs()).map_err(|hiba| hiba.to_string())?;
    let mut oldalsav = proba.kezelo.oldalsav_kezelo.borrow_mut();
    let lista = std::mem::replace(
        &mut oldalsav.albumok.albumlista,
        crate::albumlista::osszeallit(&[], 0),
    );
    oldalsav.albumok.albumlista = lista.idokkal(Vec::new(), utc_mp - most);
    Ok(())
}

/// Hibás dátumnál az elfogadás nem zárja be az ablakot, és a figyelmeztetés nem lóg a Zene sorába.
#[test]
fn hibas_datummal_az_uj_album_ablaka_nyitva_marad_es_a_zene_sora_olvashato() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.menupont_kattintas("menuFile", "menuFileNewAlbum")?;
    let kep = |proba: &Proba| {
        proba.ablak.request_redraw();
        slint::platform::update_timers_and_animations();
        let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
        proba.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        puffer
    };
    let jo = kep(&proba);
    let mezok = proba.app.global::<UjMappaAllapot>();
    mezok.set_nev("Balaton".into());
    mezok.set_datum("rossz".into());
    let hibas = kep(&proba);
    let (bal, teto, szel, _) = geometria("album-parbeszed")?;
    let terulet = |puffer: &[slint::Rgb8Pixel], sorok: std::ops::Range<u32>| {
        sorok
            .flat_map(|y| (bal + 220..bal + szel - 13).map(move |x| (y * 1000 + x) as usize))
            .map(|hely| (puffer[hely].r, puffer[hely].g, puffer[hely].b))
            .collect::<Vec<_>>()
    };
    let piros = terulet(&hibas, teto + 92..teto + 107)
        .iter()
        .filter(|(r, g, _)| *r > 150 && *g < 120)
        .count();
    assert!(piros > 20, "a hibás dátum figyelmeztetése nem látszik");
    assert!(
        terulet(&jo, teto + 107..teto + 124) == terulet(&hibas, teto + 107..teto + 124),
        "a figyelmeztetés a Zene sorába lóg"
    );

    proba.kezelo.athelyezes.valasz(&proba.app, 3, None);
    assert!(ablak_nyitva(&proba), "hibás dátummal bezárult az ablak");
    assert_eq!(proba.app.global::<UjMappaAllapot>().get_nev(), "Balaton");
    proba.kezelo.athelyezes.valasz(&proba.app, 0, None);
    assert!(!ablak_nyitva(&proba), "a Mégse nem zárta be az ablakot");
    Ok(())
}

#[test]
#[cfg(unix)]
fn az_uj_album_ablaka_a_picasapy_kepevel_egyezik() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    // a referenciakép rögzített napja 2026. 12. 22.: a próbapad mai napja ennek a dele (UTC)
    ma_legyen(&proba, 1_797_940_800)?;
    // valódi egérkattintás a Fájl menün, majd az Új album... során
    proba.menupont_kattintas("menuFile", "menuFileNewAlbum")?;
    assert!(
        ablak_nyitva(&proba),
        "a Fájl > Új album... nem nyitotta meg az ablakot"
    );
    assert_eq!(
        proba.app.global::<UjMappaAllapot>().get_datum(),
        "2026. 12. 22."
    );

    let minta_ut = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-album-tulajdonsagok/album-tulajdonsagok.png",
    )?;
    let minta = image::open(minta_ut)
        .map_err(|h| h.to_string())?
        .into_rgb8();
    // a mért területek a PicasaPy geometriájából: a párbeszéd és a mezők ott mért helye
    let parbeszed = geometria("album-parbeszed")?;
    let (zene, hely, leiras) = (
        geometria("album-zene-jelolo")?,
        geometria("album-hely")?,
        geometria("album-leiras")?,
    );
    let (bal, jobb) = (parbeszed.0 + 4, parbeszed.0 + parbeszed.2 - 12);
    // a teljes sor: a felirat, a mező és ami mellette áll (naptárjel, Automatikus dátum)
    let sor = |mezo: (u32, u32, u32, u32)| (bal, mezo.1, jobb - bal, mezo.3);
    let leiras_bal = leiras.0 - 120;
    let teruletek = [
        ("uj-album-cim", (parbeszed.0 + 1, parbeszed.1 + 4, 200, 22)),
        ("uj-album-nev", sor(geometria("album-nev")?)),
        ("uj-album-datum", sor(geometria("album-datum")?)),
        // a jelölő sora a zenemezővel és a Tallózás… gombbal, a hely mezőjéig
        (
            "uj-album-zene",
            (bal, zene.1, jobb - bal, hely.1 - 6 - zene.1),
        ),
        ("uj-album-hely", sor(hely)),
        (
            "uj-album-leiras",
            (leiras_bal, leiras.1, jobb - leiras_bal, leiras.3),
        ),
        ("uj-album-ok", geometria("album-ok")?),
        ("uj-album-megse", geometria("album-megse")?),
    ];
    // a párbeszéd az ablak közepén áll: más ablakmagasságnál ennyivel kerül odébb
    let kozep = |magassag: u32| ((magassag as f32 - parbeszed.3 as f32) / 2.0).round() as i32;
    let meres_mappa = ideiglenes_mappa("album-kepernyokep")?;
    let mut hibak = String::new();
    for magassag in [675_u32, 680, 685] {
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        proba.ablak.request_redraw();
        slint::platform::update_timers_and_animations();
        let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * magassag as usize];
        proba.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        let nyers = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        let kep = image::RgbImage::from_raw(1000, magassag, nyers).ok_or("hibas puffer")?;
        let eltol = kozep(magassag) - kozep(minta.height());
        for (allapot, (x, y, szel, mag)) in teruletek {
            let rust_y = (y as i32 + eltol) as u32;
            let rust_ut = meres_mappa.join(format!("{allapot}-{magassag}-rust.png"));
            let picasapy_ut = meres_mappa.join(format!("{allapot}-{magassag}-picasapy.png"));
            image::imageops::crop_imm(&kep, x, rust_y, szel, mag)
                .to_image()
                .save(&rust_ut)
                .map_err(|hiba| hiba.to_string())?;
            image::imageops::crop_imm(&minta, x, y, szel, mag)
                .to_image()
                .save(&picasapy_ut)
                .map_err(|hiba| hiba.to_string())?;
            let elteres = crate::kepernyokep::png_osszevetese(&rust_ut, &picasapy_ut, 64)?;
            let sor = format!(
                "FELULETHUSEG: {allapot}-{magassag} terulet={x},{rust_y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
                elteres.eltero_pixel, elteres.osszes_pixel
            );
            std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes())
                .map_err(|h| h.to_string())?;
            if elteres.eltero_pixel * 20 > elteres.osszes_pixel {
                hibak.push_str(&sor);
            }
        }
    }
    if hibak.is_empty() {
        Ok(())
    } else {
        Err(hibak)
    }
}
