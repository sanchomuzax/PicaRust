use super::{
    alkalmaz, allapot_nullazasa, forgat, lanc_bovitese, parancs, szoveg_lathatosag,
    van_visszavonas, visszavonas, CsoportosParancs, Kesz,
};
use crate::athelyezes::tesztek::{ir, Tar};
use crate::felulet::felulet_indulo::InduloAllapot;
use crate::felulet::racs_tesztek::Proba;
use crate::felulet_generalt::CsoportosSzerkesztesAllapot;
use crate::kepernyokep::picasapy_referencia_fajl;
use crate::racsmodell::Allapot;
use crate::TarsitasAllapot;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) fn teszt_munka_fut_beallit(fut: bool) {
    if fut {
        super::sor_kapu::fuggo_effekt_novelese();
    } else {
        super::sor_kapu::fuggo_effekt_nullazasa();
    }
}

type Eredmeny = Result<(), String>;
#[path = "csoportos_befejezes_tesztek.rs"]
mod befejezes;
#[path = "csoportos_lelet_tesztek.rs"]
mod lelet;
#[path = "csoportos_panel_tesztek.rs"]
mod panel_kep;
const SZOVEG: &str = "text=1;139;9;Nyaralás;Liberation Sans;0.300000,0.600000,0.033333,0.000000;v1,4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,400,0,49152;;";
pub(super) fn utemek(proba: &mut Proba, db: usize) {
    for _ in 0..db {
        slint::platform::update_timers_and_animations();
        proba.kezelo.utem(&proba.app);
    }
}
pub(super) fn var(
    proba: &mut Proba,
    mit: &str,
    mut feltetel: impl FnMut(&Proba) -> bool,
) -> Eredmeny {
    let veg = Instant::now() + Duration::from_secs(20);
    while !feltetel(proba) {
        if Instant::now() > veg {
            return Err(format!("időtúllépés: {mit}"));
        }
        std::thread::sleep(Duration::from_millis(20));
        utemek(proba, 1);
    }
    Ok(())
}
fn felulettel(nev: &str) -> Result<(Proba, Tar, PathBuf, super::Orzo), String> {
    allapot_nullazasa();
    let fajl = picasapy_referencia_fajl("picasapy-idobelyeg/bemenet_1.jpg")?;
    let jpg = fs::read(fajl).map_err(|hiba| hiba.to_string())?;
    let tar = Tar::uj(nev)?;
    let (lib, gyorstar) = (tar.mappa("keptar")?, tar.mappa("gyorstar")?);
    // a két mappa dátuma egyforma (a mintakép EXIF-dátuma), ezért a PicasaPy és mi is útvonal
    // szerint visszafelé rendezzük őket: a nagyobb nevű az első (#1112)
    let mappa = lib.join("mappa3");
    for fajl in ["a.jpg", "b.jpg", "c.jpg"] {
        ir(&mappa.join(fajl), &jpg)?;
    }
    let tartalom =
        format!("[a.jpg]\nfilters=sepia=1;\n{SZOVEG}\n[b.jpg]\n{SZOVEG}\ntextactive=0\n");
    ir(&mappa.join(".picasa.ini"), tartalom.as_bytes())?;
    let mappa2 = lib.join("mappa2");
    ir(&mappa2.join("d.jpg"), &jpg)?;
    ir(&mappa2.join("film.mp4"), &jpg)?;
    ir(&mappa2.join(".picasa.ini"), b"[d.jpg]\nfilters=warm=1;\n")?;
    // azonos fájlidő: a mappák és a képek sorrendje így nem függ az írás pillanatától
    let ido = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    for ut in ["a.jpg", "b.jpg", "c.jpg"]
        .map(|nev| mappa.join(nev))
        .into_iter()
        .chain(["d.jpg", "film.mp4"].map(|nev| mappa2.join(nev)))
    {
        fs::File::options()
            .write(true)
            .open(ut)
            .and_then(|fajl| fajl.set_modified(ido))
            .map_err(|hiba| hiba.to_string())?;
    }
    let (mut proba, orzo) = indit_proba(&gyorstar, &lib)?;
    utemek(&mut proba, 4);
    Ok((proba, tar, mappa, orzo))
}
/// Szerkesztővel és a csoportos műveletekkel bekötött felület a megadott könyvtáron.
pub(super) fn indit_proba(gyorstar: &Path, lib: &Path) -> Result<(Proba, super::Orzo), String> {
    let mut proba = Proba::uj_szerkesztovel(680, None)?;
    let munkak = Arc::clone(&proba.kezelo.munkak);
    *proba.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
    proba.kezelo.modell.ujraepit();
    proba.kezelo.indulo = InduloAllapot::default();
    proba.kezelo.olvasd_be(gyorstar, &[lib.to_path_buf()], true);
    proba
        .kezelo
        .varj_indulora(&proba.app, Duration::from_secs(20))?;
    let ki = proba.kezelo.felulet_ki.clone();
    let orzo = super::bekot(&proba.app, &proba.kezelo.allapot, ki, gyorstar);
    Ok((proba, orzo))
}
fn panel(proba: &Proba) -> CsoportosSzerkesztesAllapot<'_> {
    proba.app.global::<CsoportosSzerkesztesAllapot>()
}
fn reszleges(kesz: &Kesz, utak: &[PathBuf]) {
    assert!(
        kesz.hiba.is_some() && kesz.utak == utak[..1],
        "{:?}",
        kesz.hiba
    );
}
/// Az `a.jpg` és a második mappa egy eleme együtt. A mappanézetben a másik mappába kattintás a
/// PicasaPy szerint elengedi a kijelölést, ezért ez kattintással nem áll elő.
fn ket_mappas_kijeloles(proba: &mut Proba, masodik: usize) {
    proba.kezelo.kijeloles.kattintas(0, false, false, None);
    proba.kezelo.kijeloles.kattintas(masodik, true, false, None);
    proba.kezelo.kijeloles_frissites(&proba.app);
    proba.kezelo.utem(&proba.app);
    assert_eq!(proba.kijelolt(), [0, masodik]);
}
fn panel_vege(proba: &mut Proba) -> Eredmeny {
    var(proba, "panel vége", |proba| !panel(proba).get_aktiv())
}
fn elerheto(proba: &Proba, azonosito: &str) -> bool {
    crate::menusor_felulet::elerheto(&proba.app, azonosito)
}
fn ini(mappa: &Path) -> String {
    fs::read_to_string(mappa.join(".picasa.ini")).unwrap_or_default()
}
#[test]
fn csoportos_effekt_a_menubol_es_visszavonas() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-menubol")?;
    assert!(!elerheto(&proba, "menuBatchSepia"));
    assert!(!elerheto(&proba, "menuEditUndoBatchEdit"));
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(2, &[Key::Control])?;
    assert!(elerheto(&proba, "menuBatchSepia"));
    proba.menupont_kattintas("menuPicture", "menuBatchBlackWhite")?;
    var(&mut proba, "csoportos effekt", |_| van_visszavonas())?;
    let tartalom = ini(&mappa);
    assert!(tartalom.contains("filters=sepia=1;bw=1;"), "{tartalom}");
    assert_eq!(tartalom.matches("bw=1;").count(), 2, "{tartalom}");
    assert!(tartalom.contains("backuphash="), "{tartalom}");
    assert!(!panel(&proba).get_aktiv());
    let naplo = mappa
        .join("../../gyorstar")
        .join(pr_index::szerkesztes_naplo::NAPLO_FAJL);
    let naplozott = |kep: &str| {
        pr_index::szerkesztes_naplo::bejegyzes(&naplo, &mappa.join(kep)).map(|b| b.lanc)
    };
    assert_eq!(naplozott("a.jpg").as_deref(), Some("sepia=1;bw=1;"));
    assert_eq!(naplozott("c.jpg").as_deref(), Some("bw=1;"));
    proba.menupont_kattintas("menuEdit", "menuEditUndoBatchEdit")?;
    // a menüpont azonnal kiszürkül, a fájlt a háttérszál írja
    var(&mut proba, "visszavonás", |_| {
        !van_visszavonas() && !ini(&mappa).contains("bw=1;")
    })?;
    let tartalom = ini(&mappa);
    assert!(tartalom.contains("filters=sepia=1;"), "{tartalom}");
    assert!(!tartalom.contains("bw=1;"), "{tartalom}");
    // a visszavonás is írás: mindkét érintett kép friss időbélyeget kap
    assert_eq!(tartalom.matches("backuphash=").count(), 2, "{tartalom}");
    // a naplóban sem marad a visszavont lánc: különben külső felülírásnak látszana
    var(&mut proba, "a visszavonás naplózása", |_| {
        naplozott("a.jpg").as_deref() == Some("sepia=1;") && naplozott("c.jpg").is_none()
    })
}
/// Futó vagy várakozó effekt alatt nincs visszavonás: a régi lépés az új effektet is elvinné.
/// A végén csak az utolsó effekt vonódik vissza.
#[test]
fn futo_effekt_alatt_nincs_visszavonas_utana_az_utolso_effekte() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-sorban")?;
    proba.kep_kattintas(2, &[])?;
    proba.menupont_kattintas("menuPicture", "menuBatchSepia")?;
    var(&mut proba, "szépia", |_| van_visszavonas())?;
    // ugyanaz a kép, közvetlen egymásutánban: a kötegek a visszavonás kérésekor még futnak
    for tetel in [
        "menuBatchWarmify",
        "menuBatchBlackWhite",
        "menuEditUndoBatchEdit",
    ] {
        let menu = proba.app.global::<crate::MenuAllapot>();
        menu.invoke_csoportos_kerve(tetel.into());
        assert!(!van_visszavonas(), "{tetel}");
    }
    var(&mut proba, "mindkét effekt", |_| van_visszavonas())?;
    assert!(
        ini(&mappa).contains("filters=sepia=1;warm=1;bw=1;"),
        "{}",
        ini(&mappa)
    );
    proba.menupont_kattintas("menuEdit", "menuEditUndoBatchEdit")?;
    var(&mut proba, "az utolsó effekt visszavonása", |_| {
        ini(&mappa).contains("filters=sepia=1;warm=1;") && !ini(&mappa).contains("bw=1;")
    })?;
    assert!(!van_visszavonas(), "a visszavont lépés nem tér vissza");
    Ok(())
}
#[test]
fn forgatas_es_szoveg_a_menubol() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-forgatas")?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    proba.menupont_kattintas("menuPicture", "menuBatchRotateRight")?;
    var(&mut proba, "forgatás", |_| {
        ini(&mappa).matches("rotate=rotate(1)").count() == 2
    })?;
    proba.menupont_kattintas("menuPicture", "menuBatchRotateLeft")?;
    var(&mut proba, "vissza forgatás", |_| {
        ini(&mappa).matches("rotate=rotate(0)").count() == 2
    })?;
    proba.menupont_kattintas("menuPicture", "menuPictureHideText")?;
    var(&mut proba, "szöveg elrejtése", |_| {
        ini(&mappa).matches("textactive=0").count() == 2
    })?;
    proba.menupont_kattintas("menuPicture", "menuPictureShowText")?;
    var(&mut proba, "szöveg megjelenítése", |_| {
        ini(&mappa).matches("textactive=1").count() == 2
    })?;
    utemek(&mut proba, 2);
    assert!(!panel(&proba).get_aktiv(), "panel csak az effektnél jár");
    assert!(!van_visszavonas() && !elerheto(&proba, "menuEditUndoBatchEdit"));
    Ok(())
}
/// Az effekt utáni forgatás és szövegváltás nem viszi el az effekt visszavonását, és a
/// visszavonás után is megmarad.
#[test]
fn a_visszavonas_csak_az_effektet_veszi_vissza() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-csak-effekt")?;
    proba.kep_kattintas(0, &[])?;
    // a három parancs várakozás nélkül követi egymást: egyik sem veszhet el
    for tetel in [
        "menuBatchBlackWhite",
        "menuBatchRotateRight",
        "menuPictureHideText",
    ] {
        proba.menupont_kattintas("menuPicture", tetel)?;
    }
    var(&mut proba, "mindhárom parancs", |_| {
        let tartalom = ini(&mappa);
        van_visszavonas()
            && tartalom.contains("filters=sepia=1;bw=1;")
            && tartalom.contains("rotate=rotate(1)")
            && tartalom.matches("textactive=0").count() == 2
    })?;
    proba.menupont_kattintas("menuEdit", "menuEditUndoBatchEdit")?;
    var(&mut proba, "visszavonás", |_| {
        !ini(&mappa).contains("bw=1;")
    })?;
    let tartalom = ini(&mappa);
    assert!(tartalom.contains("filters=sepia=1;"), "{tartalom}");
    assert!(tartalom.contains("rotate=rotate(1)"), "{tartalom}");
    assert_eq!(tartalom.matches("textactive=0").count(), 2, "{tartalom}");
    Ok(())
}
#[test]
fn a_hatastalan_szovegparancs_nem_viszi_el_a_visszavonast() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-szoveg-ures")?;
    // a c.jpg képen nincs szöveg
    proba.kep_kattintas(2, &[])?;
    proba.menupont_kattintas("menuPicture", "menuBatchSepia")?;
    var(&mut proba, "szépia", |_| van_visszavonas())?;
    assert_eq!(ini(&mappa).matches("sepia=1;").count(), 2);
    let elotte = ini(&mappa);
    proba.menupont_kattintas("menuPicture", "menuPictureHideText")?;
    for _ in 0..10 {
        std::thread::sleep(Duration::from_millis(20));
        utemek(&mut proba, 1);
    }
    assert_eq!(ini(&mappa), elotte);
    assert!(van_visszavonas(), "az előző köteg visszavonása elveszett");
    proba.menupont_kattintas("menuEdit", "menuEditUndoBatchEdit")?;
    var(&mut proba, "a szépia visszavonása", |_| {
        ini(&mappa).matches("sepia=1;").count() == 1
    })
}
#[test]
fn a_lanc_bovitese_a_picasapy_szerint() -> Eredmeny {
    let bovit = |lanc: &str, nev: &str| lanc_bovitese(lanc, nev).map_err(|hiba| hiba.to_string());
    assert_eq!(bovit("", "bw")?, "bw=1;");
    assert_eq!(bovit("sepia=1", "bw")?, "sepia=1;bw=1;");
    assert_eq!(bovit("bw=1;", "bw")?, "bw=1;bw=1;");
    assert_eq!(bovit("", "unsharp")?, "unsharp2=1,0.600000;");
    // futtatott PicasaPy (`EditSession`): üres tag kiesik, minden tag lezárva
    assert_eq!(bovit("sepia=1;;bw=1", "warm")?, "sepia=1;bw=1;warm=1;");
    // nem szabályos alakú meglévő lánc: kanonikus név és régi colorfix sorrend
    assert_eq!(bovit("Sepia=1;", "warm")?, "sepia=1;warm=1;");
    assert_eq!(
        bovit("colorfix=1,aabbcc;", "warm")?,
        "colorfix=1,0.000000,aabbcc;warm=1;"
    );
    assert_eq!(
        bovit("colorfix=1,aabbcc,0.500000;", "warm")?,
        "colorfix=1,0.500000,aabbcc;warm=1;"
    );
    // két hexa mező: a pontos nevű tag változatlan, az eltérő írásmódú egyszer cserél
    assert_eq!(
        bovit("colorfix=1,aabbcc,ddeeff;", "warm")?,
        "colorfix=1,aabbcc,ddeeff;warm=1;"
    );
    assert_eq!(
        bovit("ColorFix=1,aabbcc,ddeeff;", "warm")?,
        "colorfix=1,ddeeff,aabbcc;warm=1;"
    );
    // a meglévő hibás tag megmarad, de az átírás nem hozhat létre újat (futtatott PicasaPy)
    assert_eq!(
        bovit("sepia=1,0.500000;", "warm")?,
        "sepia=1,0.500000;warm=1;"
    );
    assert!(lanc_bovitese("Sepia=1,0.500000;", "warm").is_err());
    assert!(lanc_bovitese("sepia;", "warm").is_err());
    assert!(lanc_bovitese("sepia=1;bw;", "warm").is_err());
    assert!(lanc_bovitese("=1;", "warm").is_err());
    for azonosito in [
        "menuBatchRotateRight",
        "menuBatchRotateLeft",
        "menuBatchAutoContrast",
        "menuBatchAutoColor",
        "menuBatchEnhance",
        "menuBatchSepia",
        "menuBatchSharpen",
        "menuBatchWarmify",
        "menuBatchFilmGrain",
        "menuBatchBlackWhite",
        "menuBatchAutoRedeye",
        "menuPictureShowText",
        "menuPictureHideText",
        "menuEditUndoBatchEdit",
    ] {
        assert_eq!(parancs(azonosito).map(|p| p.azonosito()), Some(azonosito));
    }
    assert_eq!(parancs("menuBatchRename"), None);
    Ok(())
}
#[test]
fn tiz_csoportos_pont_ini_bajtra() -> Eredmeny {
    let tar = Tar::uj("csoportos-bajt")?;
    let pontok = [
        ("menuBatchAutoContrast", "autolight=1;"),
        ("menuBatchAutoColor", "autocolor=1;"),
        ("menuBatchEnhance", "enhance=1;"),
        ("menuBatchSepia", "sepia=1;"),
        ("menuBatchSharpen", "unsharp2=1,0.600000;"),
        ("menuBatchWarmify", "warm=1;"),
        ("menuBatchFilmGrain", "grain2=1;"),
        ("menuBatchBlackWhite", "bw=1;"),
        ("menuBatchAutoRedeye", "redeye=1;"),
        ("menuBatchRotateRight", "rotate=rotate(1)"),
        ("menuBatchRotateLeft", "rotate=rotate(3)"),
    ];
    for (azonosito, tag) in pontok {
        let mappak = [tar.mappa(azonosito)?, tar.mappa(&format!("{azonosito}2"))?];
        for mappa in &mappak {
            ir(
                &mappa.join(".picasa.ini"),
                b"[a.jpg]\r\nfilters=sepia=1;\r\ncrop=rect64(1)\r\n",
            )?;
        }
        let utak: Vec<PathBuf> = mappak.iter().map(|mappa| mappa.join("a.jpg")).collect();
        let kesz = match parancs(azonosito) {
            Some(CsoportosParancs::Effekt(nev)) => {
                alkalmaz(&utak, nev, &AtomicBool::new(false), &|_, _, _, _| {})
            }
            Some(CsoportosParancs::Forgatas(delta)) => {
                forgat(&utak, delta, &AtomicBool::new(false), &|_, _, _, _| {})
            }
            _ => return Err(format!("nincs parancs: {azonosito}")),
        };
        assert!(kesz.hiba.is_none(), "{azonosito}: {:?}", kesz.hiba);
        for mappa in &mappak {
            let nyers = fs::read(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
            let szoveg = String::from_utf8(nyers).map_err(|h| h.to_string())?;
            let maszkolt: Vec<String> = szoveg
                .split("\r\n")
                .map(|sor| {
                    if let Some(ertek) = sor.strip_prefix("backuphash=") {
                        // 16 bites XOR: naponta egy-két másodpercben a nulla is valódi érték
                        assert!(ertek.parse::<u16>().is_ok(), "{sor}");
                        "backuphash=X".to_owned()
                    } else {
                        sor.to_owned()
                    }
                })
                .collect();
            let vart = if tag.starts_with("rotate=") {
                format!(
                    "[a.jpg]\r\nfilters=sepia=1;\r\ncrop=rect64(1)\r\n{tag}\r\nbackuphash=X\r\n"
                )
            } else {
                format!("[a.jpg]\r\nfilters=sepia=1;{tag}\r\ncrop=rect64(1)\r\nbackuphash=X\r\n")
            };
            assert_eq!(maszkolt.join("\r\n"), vart, "{azonosito}");
        }
    }
    Ok(())
}
#[test]
fn video_kimarad_es_figyelmeztetes_jon() -> Eredmeny {
    let tar = Tar::uj("csoportos-video")?;
    let mappa = tar.mappa("mappa")?;
    ir(&mappa.join(".picasa.ini"), b"[a.jpg]\nstar=yes\n")?;
    let utak = vec![mappa.join("a.jpg"), mappa.join("film.mp4")];
    let kesz = alkalmaz(&utak, "bw", &AtomicBool::new(false), &|_, _, _, _| {});
    assert!(kesz.figyelmeztetes.is_some());
    let tartalom = ini(&mappa);
    assert!(tartalom.contains("filters=bw=1;"), "{tartalom}");
    assert!(!tartalom.contains("film.mp4"), "{tartalom}");
    let kesz = alkalmaz(&utak[1..], "bw", &AtomicBool::new(false), &|_, _, _, _| {});
    assert!(kesz.utak.is_empty() && kesz.figyelmeztetes.is_some());
    // a forgatás figyelmeztetése a kattintáskor jön, nem a végén
    let kesz = forgat(&utak, 1, &AtomicBool::new(false), &|_, _, _, _| {});
    assert!(kesz.figyelmeztetes.is_none() && kesz.korabbi.is_empty());
    assert!(ini(&mappa).contains("rotate=rotate(1)"));
    Ok(())
}
#[test]
fn megszakitas_a_meg_nem_kezdett_mappakat_hagyja_ki() -> Eredmeny {
    let tar = Tar::uj("csoportos-megszakitas")?;
    let (elso, masodik) = (tar.mappa("a-mappa")?, tar.mappa("b-mappa")?);
    let utak = vec![elso.join("a.jpg"), masodik.join("b.jpg")];
    let megszakitva = AtomicBool::new(false);
    let kesz = alkalmaz(&utak, "sepia", &megszakitva, &|_, _, kesz, osszes| {
        assert_eq!(osszes, 2);
        if kesz == 1 {
            megszakitva.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    });
    assert!(ini(&elso).contains("filters=sepia=1;"));
    assert!(
        !ini(&masodik).contains("sepia"),
        "a második mappa is íródott"
    );
    assert_eq!(kesz.utak.len(), 1);
    Ok(())
}
#[test]
fn szoveg_csak_a_szoveges_kepen_valtozik() -> Eredmeny {
    let tar = Tar::uj("csoportos-szoveg")?;
    let mappa = tar.mappa("mappa")?;
    ir(
        &mappa.join(".picasa.ini"),
        format!("[a.jpg]\n{SZOVEG}\n[b.jpg]\nstar=yes\n[c.jpg]\n{SZOVEG}\ntextactive=0\n")
            .as_bytes(),
    )?;
    let utak: Vec<PathBuf> = ["a.jpg", "b.jpg", "c.jpg", "film.mp4"]
        .iter()
        .map(|nev| mappa.join(nev))
        .collect();
    let kesz = szoveg_lathatosag(&utak, false, &AtomicBool::new(false), &|_, _, _, _| {});
    assert_eq!(kesz.utak, vec![mappa.join("a.jpg")]);
    assert_eq!(ini(&mappa).matches("textactive=0").count(), 2);
    Ok(())
}
#[test]
fn kesobbi_mappa_hibaja_reszleges_eredmenyt_ad() -> Eredmeny {
    let tar = Tar::uj("csoportos-reszleges")?;
    let masodik_ini = format!("[b.jpg]\nfilters=bw=1;\n{SZOVEG}\n");
    let keszit =
        |nev: &str, tartalom: String| -> Result<(PathBuf, PathBuf, Vec<PathBuf>), String> {
            let elso = tar.mappa(&format!("{nev}-a"))?;
            let masodik = tar.mappa(&format!("{nev}-b"))?;
            ir(&elso.join(".picasa.ini"), tartalom.as_bytes())?;
            // a második mappa ini-je ép, de a biztonsági mentése nem írható
            ir(&masodik.join(".picasa.ini"), masodik_ini.as_bytes())?;
            fs::create_dir_all(masodik.join(".picasa.ini.bak")).map_err(|h| h.to_string())?;
            let utak = vec![elso.join("a.jpg"), masodik.join("b.jpg")];
            Ok((elso, masodik, utak))
        };
    let (elso, masodik, utak) = keszit("effekt", "[a.jpg]\nstar=yes\n".into())?;
    let kesz = alkalmaz(&utak, "bw", &AtomicBool::new(false), &|_, _, _, _| {});
    reszleges(&kesz, &utak);
    assert_eq!(ini(&masodik), masodik_ini);
    assert!(ini(&elso).contains("filters=bw=1;"));
    let (elso, masodik, utak) = keszit("forgatas", "[a.jpg]\nstar=yes\n".into())?;
    let kesz = forgat(&utak, 1, &AtomicBool::new(false), &|_, _, _, _| {});
    reszleges(&kesz, &utak);
    assert_eq!(ini(&masodik), masodik_ini);
    assert!(ini(&elso).contains("rotate=rotate(1)"));
    let (elso, masodik, utak) = keszit("szoveg", format!("[a.jpg]\n{SZOVEG}\n"))?;
    let kesz = szoveg_lathatosag(&utak, false, &AtomicBool::new(false), &|_, _, _, _| {});
    reszleges(&kesz, &utak);
    assert_eq!(ini(&masodik), masodik_ini);
    assert!(ini(&elso).contains("textactive=0"));
    let (elso, masodik, utak) = keszit("visszavonas", "[a.jpg]\nfilters=bw=1;\n".into())?;
    let korabbi = vec![
        (
            utak[0].clone(),
            vec![("filters", Some("sepia=1;".into())), ("crop", None)],
        ),
        (utak[1].clone(), Vec::new()),
    ];
    let kesz = visszavonas(&korabbi, &AtomicBool::new(false), &|_, _, _, _| {});
    reszleges(&kesz, &utak);
    assert_eq!(ini(&masodik), masodik_ini);
    assert!(ini(&elso).contains("filters=sepia=1;"));
    Ok(())
}
#[test]
fn ket_mappas_menukattintas_es_visszavonas() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-ket-mappa")?;
    let mappa2 = mappa.with_file_name("mappa2");
    ket_mappas_kijeloles(&mut proba, 3);
    proba.menupont_kattintas("menuPicture", "menuBatchSepia")?;
    var(&mut proba, "kétmappás effekt", |_| van_visszavonas())?;
    assert!(ini(&mappa).contains("filters=sepia=1;sepia=1;"));
    assert!(ini(&mappa2).contains("filters=warm=1;sepia=1;"));
    assert_eq!(panel(&proba).get_osszes(), 2);
    proba.menupont_kattintas("menuEdit", "menuEditUndoBatchEdit")?;
    var(&mut proba, "kétmappás visszavonás", |_| {
        !van_visszavonas() && !ini(&mappa2).contains("sepia")
    })?;
    assert!(ini(&mappa).contains("filters=sepia=1;") && !ini(&mappa).contains("sepia=1;sepia"));
    assert!(ini(&mappa2).contains("filters=warm=1;") && !ini(&mappa2).contains("sepia"));
    Ok(())
}
#[test]
fn video_figyelmeztetes_szovege_a_feluleten() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-video-felulet")?;
    ket_mappas_kijeloles(&mut proba, 4);
    proba.menupont_kattintas("menuPicture", "menuBatchBlackWhite")?;
    var(&mut proba, "videós figyelmeztetés", |proba| {
        !proba.app.global::<TarsitasAllapot>().get_hiba().is_empty()
    })?;
    assert_eq!(
        proba.app.global::<TarsitasAllapot>().get_hiba().as_str(),
        "Néhány képet nem sikerült módosítani a fájltípusa miatt. \
         Megjegyzendő, hogy mozgóképekre nem lehet effektusokat alkalmazni."
    );
    assert!(ini(&mappa).contains("bw=1;"));
    assert!(!ini(&mappa.with_file_name("mappa2")).contains("film.mp4"));
    Ok(())
}
#[test]
fn megse_gomb_megszakit_es_a_panel_huzhato() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-megse")?;
    let mappa2 = mappa.with_file_name("mappa2");
    // nagy első ini, hogy a köteg a kattintásig biztosan fusson
    let nagy = format!("{}\n{}", ini(&mappa), "# sor\n".repeat(60_000));
    ir(&mappa.join(".picasa.ini"), nagy.as_bytes())?;
    ket_mappas_kijeloles(&mut proba, 3);
    proba.menupont_kattintas("menuPicture", "menuBatchSepia")?;
    let allapot = panel(&proba);
    assert!(
        allapot.get_aktiv() && allapot.get_osszes() == 2 && allapot.get_kesz() == 0,
        "induláskor nem az összes mappa száma látszik"
    );
    elso_iras_elindult(&mappa)?;
    proba.kattint(926.0, 314.0, &[]); // a Mégse gomb közepe
    panel_vege(&mut proba)?;
    assert!(
        ini(&mappa).contains("sepia=1;sepia=1;"),
        "az első mappa nem íródott"
    );
    assert!(
        !ini(&mappa2).contains("sepia"),
        "a második mappa is íródott"
    );
    // húzás a panel címét fogva
    panel(&proba).set_aktiv(true);
    utemek(&mut proba, 2);
    huzas(&proba, (800.0, 244.0), (760.0, 274.0));
    assert_eq!(panel(&proba).get_eltolas_x(), -40.0, "a panel nem húzható");
    assert_eq!(panel(&proba).get_eltolas_y(), 30.0, "a panel nem húzható");
    // a határok a PicasaPy `DragHandler`-éi: lefelé a tálca fölé, felfelé a tartalom tetejéig
    huzas(&proba, (760.0, 274.0), (760.0, 660.0));
    assert_eq!(panel(&proba).get_eltolas_y(), 238.0, "az alsó határ");
    huzas(&proba, (760.0, 482.0), (760.0, 2.0));
    assert_eq!(panel(&proba).get_eltolas_y(), -168.0, "a felső határ");
    Ok(())
}
/// A köteg a megszakítást mappánként, az írás előtt nézi: lassú gépen a kattintás az első mappa
/// megkezdése elé kerülhet (#1029). A háttérszál eseménykezelés nélkül halad, ezért itt sűrűn
/// lehet nézni, hogy az első mappa írása elindult-e.
fn elso_iras_elindult(mappa: &Path) -> Eredmeny {
    let mappak = std::collections::HashSet::from([mappa.to_path_buf()]);
    let veg = Instant::now() + Duration::from_secs(20);
    while crate::sajat_iras::allas(&mappak).0 == 0 {
        if Instant::now() > veg {
            return Err("időtúllépés: az első mappa írása nem indult el".into());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    Ok(())
}
fn huzas(proba: &Proba, (x0, y0): (f32, f32), (x1, y1): (f32, f32)) {
    let ablak = proba.app.window();
    let (kozep_x, kozep_y) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    for esemeny in [
        WindowEvent::PointerPressed {
            position: LogicalPosition::new(x0, y0),
            button: PointerEventButton::Left,
        },
        WindowEvent::PointerMoved {
            position: LogicalPosition::new(kozep_x, kozep_y),
        },
        WindowEvent::PointerMoved {
            position: LogicalPosition::new(x1, y1),
        },
        WindowEvent::PointerReleased {
            position: LogicalPosition::new(x1, y1),
            button: PointerEventButton::Left,
        },
    ] {
        ablak.dispatch_event(esemeny);
    }
}
#[test]
fn nezo_celkep_nelkul_szurke_es_a_nezo_kepere_hat() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-nezo")?;
    proba.app.set_nezo_nyitva(true);
    assert!(!elerheto(&proba, "menuBatchSepia"));
    proba.app.set_nezo_nyitva(false);
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 1));
    var(&mut proba, "nézőkép", |proba| {
        proba.app.get_nezo_kep().size().width > 0
    })?;
    let elotte = proba
        .app
        .get_nezo_kep()
        .to_rgb8()
        .ok_or("a néző képe nem olvasható")?
        .as_bytes()
        .to_vec();
    proba.menupont_kattintas("menuPicture", "menuBatchBlackWhite")?;
    // a nézett kép képpontjai azonnal az új állapotot mutatják
    var(&mut proba, "nézőbeli effekt képpontjai", |proba| {
        proba
            .app
            .get_nezo_kep()
            .to_rgb8()
            .is_some_and(|kep| kep.as_bytes() != elotte.as_slice())
    })?;
    let kep = proba
        .app
        .get_nezo_kep()
        .to_rgb8()
        .ok_or("a néző képe nem olvasható")?;
    assert!(
        kep.as_slice().iter().all(|p| p.r == p.g && p.g == p.b),
        "a néző képe nem fekete-fehér"
    );
    // a szerkesztő útján ment: az Effektek fül látszik, és ott vonható vissza
    let ful = |proba: &Proba| proba.app.global::<crate::EffektAllapot>().get_ful();
    assert_eq!(ful(&proba), 2);
    var(&mut proba, "nézőbeli mentés", |_| {
        ini(&mappa).matches("bw=1;").count() == 1
    })?;
    assert!(!van_visszavonas(), "a nézőben kötegelt művelet indult");
    proba.app.invoke_szerkeszto_esemeny("undo".into(), 0.0);
    var(&mut proba, "nézőbeli visszavonás", |_| {
        !ini(&mappa).contains("bw=1;")
    })?;
    // a filmszemcsének nincs csempéje, a kontraszt az első fülre vált
    proba.menupont_kattintas("menuPicture", "menuBatchFilmGrain")?;
    proba.menupont_kattintas("menuPicture", "menuBatchAutoContrast")?;
    assert_eq!(ful(&proba), 0);
    var(&mut proba, "filmszemcse és kontraszt", |_| {
        ini(&mappa).contains("filters=grain2=1;autolight=1;")
    })?;
    // a vörösszem tételnek nincs csempéje: nézőben is a köteg kapcsolja, és a köteg
    // visszavonása veszi vissza
    proba.menupont_kattintas("menuPicture", "menuBatchAutoRedeye")?;
    var(&mut proba, "nézőbeli vörösszem", |_| {
        van_visszavonas() && ini(&mappa).contains("filters=grain2=1;autolight=1;redeye=1;")
    })?;
    let kesz_elotte = super::teszt_kesz_sorszam();
    proba.menupont_kattintas("menuEdit", "menuEditUndoBatchEdit")?;
    var(&mut proba, "nézőbeli vörösszem visszavonása", |_| {
        !van_visszavonas() && !ini(&mappa).contains("redeye")
    })?;
    // a kész köteg üzenete a nézőt újraolvastatja, addig a szerkesztő nem fogad kérést; az ini
    // hamarabb kész, mint az üzenet, ezért a sorszámot is nézzük
    var(&mut proba, "a néző újra szerkeszthető", |proba| {
        super::teszt_kesz_sorszam() > kesz_elotte
            && proba.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    // az élesítés a csempéje beállítópaneljét nyitja, addig a többi effekt szürke
    proba.menupont_kattintas("menuPicture", "menuBatchSharpen")?;
    assert!(proba
        .app
        .global::<crate::EffektAllapot>()
        .get_param_panel_nyitva());
    assert!(!elerheto(&proba, "menuBatchSepia"));
    assert!(!elerheto(&proba, "menuBatchAutoRedeye"));
    // közvetlen kérésre sem fut nyitott paraméterpanelnél: a sor kiürülése
    // után olvasunk, nem az írás előtti állapotot
    proba
        .app
        .global::<crate::MenuAllapot>()
        .invoke_csoportos_kerve("menuBatchAutoRedeye".into());
    var(&mut proba, "a sor kiürülése", |proba| {
        !super::sor_kapu::fuggo_effekt() && !panel(proba).get_aktiv()
    })?;
    assert!(!ini(&mappa).contains("redeye"), "{}", ini(&mappa));
    assert!(proba.app.global::<TarsitasAllapot>().get_hiba().is_empty());
    Ok(())
}
