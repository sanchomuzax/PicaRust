//! Forgatás, tükrözés és csillag billentyűből, helyi menüből és a Szerkesztés menüből (#987).
//! A `.picasa.ini` elvárt bájtjai és az üzenetek a PicasaPy-ból mértek
//! (`referencia/picasapy-forgatas-csillag`, `tests/forgatas_csillag_987_picasapy.py`).
use super::allapot_nullazasa;
use super::tesztek::{indit_proba, utemek, var};
use crate::athelyezes::tesztek::{ir, Tar};
use crate::felulet::racs_tesztek::Proba;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::munkasok::indit_belyegkep_szalak;
use crate::{HelyiMenuAllapot, HibasavAllapot, MenuAllapot, TarsitasAllapot};
use crate::GyorsNezoAllapot;
use image::{imageops::crop_imm, RgbImage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, SharedString};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

type Eredmeny = Result<(), String>;

/// Egy mért eset: a mappa neve, a kijelölt képek és a lépések.
struct Eset(
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

const A: &[&str] = &["a.jpg"];
const AB: &[&str] = &["a.jpg", "b.jpg"];
const VIDEO: &[&str] = &["v.mp4"];
const FORGATO: &[Eset] = &[
    Eset("forgatas_jobbra", AB, &["ctrl+r"]),
    Eset("forgatas_balra", AB, &["ctrl+shift+r"]),
    Eset("forgatas_oda_vissza", A, &["ctrl+r", "ctrl+shift+r"]),
    Eset("forgatas_meglevore", A, &["ctrl+r"]),
];
const TUKROZO: &[Eset] = &[
    Eset("tukrozes_vizszintes", AB, &["ctrl+shift+h"]),
    Eset("tukrozes_fuggoleges", A, &["ctrl+shift+v"]),
    Eset("tukrozes_mindketto", A, &["ctrl+shift+h", "ctrl+shift+v"]),
    Eset("tukrozes_vissza", A, &["ctrl+shift+h", "ctrl+shift+h"]),
];
const CSILLAGOZO: &[Eset] = &[
    Eset("csillag_f4_tobbes", AB, &["f4"]),
    Eset("csillag_ctrl8_tobbes", AB, &["ctrl+8"]),
    Eset("csillag_f4_egy_le", &["b.jpg"], &["f4"]),
    Eset("csillag_f4_egy_fel", A, &["f4"]),
    Eset("video_csillag", VIDEO, &["f4"]),
];

struct Kornyezet {
    proba: Proba,
    lib: PathBuf,
    gyorstar: PathBuf,
    // az őr a háttérszálat a mappa törlése előtt bevárja
    _orzo: super::Orzo,
    _tar: Tar,
}

/// A referencia sora a `\r\n` jelölés visszaalakításával; a `-` a hiányzó fájl.
fn minta(fajta: &str, eset: &str) -> Result<Option<String>, String> {
    let fajl = picasapy_referencia_fajl("picasapy-forgatas-csillag/ini.txt")?;
    let szoveg = fs::read_to_string(fajl).map_err(|hiba| hiba.to_string())?;
    let elotag = format!("{fajta}|{eset}|");
    let ertek = szoveg
        .lines()
        .find_map(|sor| sor.strip_prefix(&elotag))
        .ok_or_else(|| format!("nincs ilyen sor a referenciában: {elotag}"))?;
    Ok((ertek != "-").then(|| ertek.replace("\\r", "\r").replace("\\n", "\n")))
}

fn minta_uzenet(eset: &str, lepes: &str) -> Result<String, String> {
    let fajl = picasapy_referencia_fajl("picasapy-forgatas-csillag/uzenetek.txt")?;
    let szoveg = fs::read_to_string(fajl).map_err(|hiba| hiba.to_string())?;
    let elotag = format!("uzenet|{eset}|{lepes}|");
    szoveg
        .lines()
        .find_map(|sor| sor.strip_prefix(&elotag))
        .map(str::to_owned)
        .ok_or_else(|| format!("nincs ilyen üzenet a referenciában: {elotag}"))
}

fn minta_hibasav(eset: &str, lepes: &str) -> Result<String, String> {
    let fajl = picasapy_referencia_fajl("picasapy-forgatas-csillag/uzenetek.txt")?;
    let szoveg = fs::read_to_string(fajl).map_err(|hiba| hiba.to_string())?;
    let elotag = format!("hibasav_szoveg|{eset}|{lepes}|");
    szoveg
        .lines()
        .find_map(|sor| sor.strip_prefix(&elotag))
        .map(str::to_owned)
        .ok_or_else(|| format!("nincs ilyen hibasáv-minta: {elotag}"))
}

fn hibasav_normalizalasa(szoveg: &str, mappa: &Path) -> String {
    let mappa = mappa.to_string_lossy().replace('\\', "/");
    szoveg.replace('\\', "/").replace(&mappa, "<MAPPA>")
}

/// A mért `engedely|<eset>|<tétel>|<True|False>` sorok.
fn minta_engedely(eset: &str) -> Result<Vec<(String, bool)>, String> {
    let fajl = picasapy_referencia_fajl("picasapy-forgatas-csillag/uzenetek.txt")?;
    let szoveg = fs::read_to_string(fajl).map_err(|hiba| hiba.to_string())?;
    let elotag = format!("engedely|{eset}|");
    Ok(szoveg
        .lines()
        .filter_map(|sor| sor.strip_prefix(&elotag)?.split_once('|'))
        .map(|(azonosito, ertek)| (azonosito.to_owned(), ertek == "True"))
        .collect())
}

fn kornyezet(nev: &str, esetek: &[&str]) -> Result<Kornyezet, String> {
    kornyezet_felkeszitve(nev, esetek, |_| Ok(()))
}

/// Mint a `kornyezet`, de az indulás előtt a `felkeszites` még átírhatja a képtárat.
fn kornyezet_felkeszitve(
    nev: &str,
    esetek: &[&str],
    felkeszites: impl FnOnce(&Path) -> Eredmeny,
) -> Result<Kornyezet, String> {
    allapot_nullazasa();
    let fajl = picasapy_referencia_fajl("picasapy-idobelyeg/bemenet_1.jpg")?;
    let jpg = fs::read(fajl).map_err(|hiba| hiba.to_string())?;
    let tar = Tar::uj(nev)?;
    let (lib, gyorstar) = (tar.mappa("keptar")?, tar.mappa("gyorstar")?);
    for eset in esetek {
        let mappa = lib.join(eset);
        for kep in AB {
            ir(&mappa.join(kep), &jpg)?;
        }
        if eset.starts_with("video") {
            ir(&mappa.join("v.mp4"), &jpg)?;
        }
        if let Some(kezdet) = minta("kiindulas", eset)? {
            ir(&mappa.join(".picasa.ini"), kezdet.as_bytes())?;
        }
    }
    felkeszites(&lib)?;
    let (mut proba, orzo) = indit_proba(&gyorstar, &lib)?;
    utemek(&mut proba, 4);
    Ok(Kornyezet {
        proba,
        lib,
        gyorstar,
        _orzo: orzo,
        _tar: tar,
    })
}

fn nevek(esetek: &[Eset]) -> Vec<&'static str> {
    esetek.iter().map(|eset| eset.0).collect()
}

fn idk(proba: &Proba, mappa: &Path, kepek: &[&str]) -> Result<Vec<usize>, String> {
    let allapot = proba.kezelo.allapot.borrow();
    kepek
        .iter()
        .map(|kep| {
            let ut = mappa.join(kep);
            allapot
                .fotok
                .iter()
                .position(|foto| foto.ut == ut)
                .ok_or_else(|| format!("nincs a rácsban: {}", ut.display()))
        })
        .collect()
}

/// Kijelölés a kijelölésmodellen: a mérés tárgya a parancs, a dupla kattintás nem zavarhat be.
fn kijelol(proba: &mut Proba, mappa: &Path, kepek: &[&str]) -> Eredmeny {
    proba.app.invoke_kijeloles_torles();
    utemek(proba, 2);
    for (sorszam, id) in idk(proba, mappa, kepek)?.into_iter().enumerate() {
        proba
            .kezelo
            .kijeloles
            .kattintas(id, sorszam > 0, false, None);
    }
    proba.kezelo.kijeloles_frissites(&proba.app);
    utemek(proba, 2);
    Ok(())
}

/// A kirajzolt 1000x680-as ablak.
fn ablakkep(proba: &Proba) -> Result<RgbImage, String> {
    let meret = proba.ablak.size();
    let szelesseg = meret.width as usize;
    let magassag = meret.height as usize;
    let mut puffer = vec![slint::Rgb8Pixel::default(); szelesseg * magassag];
    proba.ablak.request_redraw();
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szelesseg);
    });
    let nyers = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    RgbImage::from_raw(meret.width, meret.height, nyers)
        .ok_or_else(|| "hibás puffer".to_owned())
}

/// Az első mappafejléc ☆ gombja.
fn fejlec_csillaggombja(proba: &Proba) -> Result<RgbImage, String> {
    Ok(crop_imm(&ablakkep(proba)?, 332, 170, 30, 22).to_image())
}

/// A Szerkesztés menüt a címére kattintva nyitja, és a tétel rajzolt sorának bal felső sarkát
/// és magasságát adja.
fn szerkesztes_sora(proba: &mut Proba, azonosito: &str) -> Result<(u32, u32, u32), String> {
    proba.menut_rajzol();
    let menu = proba.app.global::<MenuAllapot>();
    let cim_sor = menu
        .get_cimek()
        .iter()
        .position(|cim| cim.azonosito == "menuEdit")
        .ok_or("nincs Szerkesztés főmenü")?;
    let cim = proba
        .menupontok
        .borrow()
        .iter()
        .rfind(|(panel, sor, ..)| *panel == -1 && *sor == cim_sor as i32)
        .copied()
        .ok_or("nem rajzolódott ki a Szerkesztés főmenü")?;
    proba.menupontok.borrow_mut().retain(|m| m.0 == -1);
    proba.kattint(cim.2 + cim.4 / 2.0, cim.3 + cim.5 / 2.0, &[]);
    proba.menut_rajzol();
    let menu = proba.app.global::<MenuAllapot>();
    let panel = menu.get_cimek().row_data(cim_sor).ok_or("nincs cím")?.panel;
    let sor = menu
        .get_panelek()
        .row_data(panel as usize)
        .ok_or("nincs menüpanel")?
        .tetelek
        .iter()
        .position(|tetel| tetel.azonosito == azonosito)
        .ok_or_else(|| format!("nincs {azonosito} tétel"))?;
    let (_, _, x, y, _, magas) = proba
        .menupontok
        .borrow()
        .iter()
        .find(|(p, s, ..)| *p == panel && *s == sor as i32)
        .copied()
        .ok_or_else(|| format!("nem rajzolódott ki: {azonosito}"))?;
    Ok((x.round() as u32, y.round() as u32, magas.round() as u32))
}

/// Valódi billentyűesemény, például `ctrl+shift+h`.
fn nyom(proba: &mut Proba, lepes: &str) {
    let mut reszek: Vec<&str> = lepes.split('+').collect();
    let nev = reszek.pop().unwrap_or_default();
    let modositok: Vec<Key> = reszek
        .iter()
        .map(|resz| match *resz {
            "ctrl" => Key::Control,
            _ => Key::Shift,
        })
        .collect();
    let text: SharedString = match nev {
        "f4" => Key::F4.into(),
        betu => betu.into(),
    };
    let ablak = proba.app.window();
    for &modosito in &modositok {
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: modosito.into(),
        });
    }
    ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text });
    for &modosito in modositok.iter().rev() {
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: modosito.into(),
        });
    }
    utemek(proba, 1);
}

/// A kirajzolt menüsorra kattint.
fn sorra_kattint(proba: &mut Proba, panel: usize, sor: usize) -> Eredmeny {
    let (x, y, szeles, magas) = proba
        .menupontok
        .borrow()
        .iter()
        .find(|(p, s, ..)| *p == panel as i32 && *s == sor as i32)
        .map(|(_, _, x, y, szeles, magas)| (*x, *y, *szeles, *magas))
        .ok_or_else(|| format!("nem rajzolódott ki a(z) {panel}/{sor} menüpont"))?;
    proba.kattint(x + szeles / 2.0, y + magas / 2.0, &[]);
    Ok(())
}

/// Jobb kattintás a ponton: a helyi menü megnyílik és kirajzolódik.
fn helyi_nyit(proba: &mut Proba, (x, y): (f32, f32)) {
    proba.menupontok.borrow_mut().retain(|m| m.0 == -1);
    let hely = LogicalPosition::new(x, y);
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: hely,
        button: PointerEventButton::Right,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: hely,
        button: PointerEventButton::Right,
    });
    utemek(proba, 2);
    proba.menut_rajzol();
}

/// A megnyitott menü tételének panelje, sora és tiltottsága.
fn menutetel(proba: &Proba, azonosito: &str) -> Result<(usize, usize, bool), String> {
    proba
        .app
        .global::<MenuAllapot>()
        .get_panelek()
        .iter()
        .enumerate()
        .find_map(|(panel, adat)| {
            adat.tetelek
                .iter()
                .enumerate()
                .find(|(_, tetel)| tetel.azonosito == azonosito)
                .map(|(sor, tetel)| (panel, sor, tetel.tiltott))
        })
        .ok_or_else(|| format!("nincs {azonosito} a megnyitott helyi menüben"))
}

/// Jobb kattintás a ponton, majd a megnyílt helyi menü tétele egérrel, az almenüjén át is.
fn helyi_valaszt(proba: &mut Proba, pont: (f32, f32), azonosito: &str) -> Eredmeny {
    helyi_nyit(proba, pont);
    let (panel, sor, tiltott) = menutetel(proba, azonosito)?;
    if tiltott {
        return Err(format!("a helyi menü {azonosito} tétele szürke"));
    }
    let gyoker = proba.app.global::<HelyiMenuAllapot>().get_panel();
    if usize::try_from(gyoker) != Ok(panel) {
        let gyoker = usize::try_from(gyoker).map_err(|hiba| hiba.to_string())?;
        let nyito = proba
            .app
            .global::<MenuAllapot>()
            .get_panelek()
            .row_data(gyoker)
            .and_then(|adat| {
                adat.tetelek
                    .iter()
                    .position(|tetel| usize::try_from(tetel.almenu) == Ok(panel))
            })
            .ok_or_else(|| format!("nincs almenü útvonal: {azonosito}"))?;
        sorra_kattint(proba, gyoker, nyito)?;
        proba.menut_rajzol();
    }
    sorra_kattint(proba, panel, sor)?;
    utemek(proba, 1);
    Ok(())
}

/// A mappa ini-je az időbélyeg értéke nélkül.
fn ini(mappa: &Path) -> Option<String> {
    let szoveg = fs::read_to_string(mappa.join(".picasa.ini")).ok()?;
    Some(
        szoveg
            .split_inclusive('\n')
            .map(|sor| match sor.strip_prefix("backuphash=") {
                Some(ertek) => format!(
                    "backuphash=X{}",
                    ertek.trim_start_matches(|c: char| c.is_ascii_digit())
                ),
                None => sor.to_owned(),
            })
            .collect(),
    )
}

fn varj_inire(proba: &mut Proba, mappa: &Path, elvart: Option<&str>) -> Eredmeny {
    let nev = mappa.display().to_string();
    var(proba, &nev, |_| ini(mappa).as_deref() == elvart).map_err(|hiba| {
        format!(
            "{hiba}: {:?} helyett ez lett: {:?}",
            elvart,
            ini(mappa).as_deref()
        )
    })?;
    // késve sem jön újabb írás
    utemek(proba, 3);
    assert_eq!(ini(mappa).as_deref(), elvart, "{nev}");
    Ok(())
}

fn uzenet(proba: &Proba) -> String {
    proba.app.global::<TarsitasAllapot>().get_hiba().to_string()
}

/// A futó köteg mögé sorolt kérés üzenete egy ütemmel később jön.
fn uzenetre_var(proba: &mut Proba, elvart: &str) -> Eredmeny {
    var(proba, "tájékoztatás", |p| !uzenet(p).is_empty())?;
    assert_eq!(uzenet(proba), elvart);
    uzenet_zarasa(proba);
    Ok(())
}

/// A tájékoztató ablak modális: a következő billentyű előtt be kell zárni.
fn uzenet_zarasa(proba: &mut Proba) {
    proba.app.global::<TarsitasAllapot>().set_hiba("".into());
    utemek(proba, 2);
}

impl Kornyezet {
    fn mappa(&self, eset: &str) -> PathBuf {
        self.lib.join(eset)
    }

    fn lepesek(&mut self, eset: &Eset) -> Eredmeny {
        let mappa = self.mappa(eset.0);
        kijelol(&mut self.proba, &mappa, eset.1)?;
        for lepes in eset.2 {
            nyom(&mut self.proba, lepes);
        }
        Ok(())
    }

    fn varj_mintara(&mut self, eset: &str) -> Eredmeny {
        let elvart = minta("eredmeny", eset)?;
        let mappa = self.mappa(eset);
        varj_inire(&mut self.proba, &mappa, elvart.as_deref())
    }

    fn futtat(&mut self, esetek: &[Eset]) -> Eredmeny {
        for eset in esetek {
            self.lepesek(eset)?;
            self.varj_mintara(eset.0)?;
        }
        Ok(())
    }

    fn helyi(&mut self, eset: &str, kepek: &[&str], azonosito: &str) -> Eredmeny {
        let mappa = self.mappa(eset);
        kijelol(&mut self.proba, &mappa, kepek)?;
        let id = idk(&self.proba, &mappa, kepek)?[0];
        let pont = self.proba.cella_kozepe(id)?;
        helyi_valaszt(&mut self.proba, pont, azonosito)
    }

    fn nezoben(&mut self, eset: &str) -> Eredmeny {
        self.nezoben_kep(eset, "a.jpg")
    }

    fn nezoben_kep(&mut self, eset: &str, kep: &str) -> Eredmeny {
        let mappa = self.mappa(eset);
        kijelol(&mut self.proba, &mappa, &[kep])?;
        let id = idk(&self.proba, &mappa, &[kep])?[0];
        self.proba.app.invoke_kep_megnyitva(id as i32);
        utemek(&mut self.proba, 3);
        assert!(self.proba.app.get_nezo_nyitva(), "{eset}");
        Ok(())
    }

    fn konyvtarba(&mut self) {
        self.proba.app.invoke_vissza();
        utemek(&mut self.proba, 3);
    }
}

#[test]
fn a_forgato_billentyuk_a_picasapy_szerint_irnak() -> Eredmeny {
    let mut esetek = nevek(FORGATO);
    esetek.push("video_es_kep");
    let mut k = kornyezet("987-forgatas", &esetek)?;
    k.futtat(FORGATO)?;
    // a videó kimarad a PicasaPy üzenetével, a mellette kijelölt kép elfordul
    k.lepesek(&Eset("video_es_kep", &["a.jpg", "v.mp4"], &["ctrl+r"]))?;
    let elvart = minta_uzenet("video_es_kep", "ctrl+r")?;
    uzenetre_var(&mut k.proba, &elvart)?;
    k.varj_mintara("video_es_kep")
}

#[test]
fn a_tukrozo_billentyuk_a_picasapy_szerint_irnak() -> Eredmeny {
    let mut esetek = nevek(TUKROZO);
    esetek.push("video_tukrozes");
    let mut k = kornyezet("987-tukrozes", &esetek)?;
    k.futtat(TUKROZO)?;
    k.lepesek(&Eset("video_tukrozes", VIDEO, &["ctrl+shift+h"]))?;
    let elvart = minta_uzenet("video_tukrozes", "ctrl+shift+h")?;
    uzenetre_var(&mut k.proba, &elvart)?;
    k.varj_mintara("video_tukrozes")
}

#[test]
fn a_csillag_billentyui_a_picasapy_szerint_irnak() -> Eredmeny {
    let mut k = kornyezet("987-csillag", &nevek(CSILLAGOZO))?;
    k.futtat(CSILLAGOZO)
}

#[test]
fn kijeloles_nelkul_a_forgatas_es_a_tukrozes_uzen_a_csillag_hallgat() -> Eredmeny {
    let mut k = kornyezet("987-ures", &["nincs_kijeloles"])?;
    let mappa = k.mappa("nincs_kijeloles");
    // a billentyűk a rács fókuszába mennek
    k.proba.kep_kattintas(0, &[])?;
    kijelol(&mut k.proba, &mappa, &[])?;
    for (lepes, minta_lepes) in [
        ("ctrl+r", "ctrl+r"),
        ("ctrl+shift+r", "ctrl+r"),
        ("ctrl+shift+h", "ctrl+shift+h"),
        ("ctrl+shift+v", "ctrl+shift+h"),
    ] {
        nyom(&mut k.proba, lepes);
        let elvart = minta_uzenet("nincs_kijeloles", minta_lepes)?;
        assert_eq!(uzenet(&k.proba), elvart, "{lepes}");
        uzenet_zarasa(&mut k.proba);
    }
    nyom(&mut k.proba, "f4");
    assert_eq!(uzenet(&k.proba), "");
    k.varj_mintara("nincs_kijeloles")
}

#[test]
fn a_kep_helyi_menujenek_forgatas_es_csillag_tetele_a_picasapy_szerint_ir() -> Eredmeny {
    let mut k = kornyezet(
        "987-helyi",
        &[
            "csillag_menu",
            "csillag_menu_mar_csillagos",
            "menu_forgatas_jobbra",
            "menu_forgatas_balra",
            "video_csillag",
        ],
    )?;
    k.helyi("csillag_menu", AB, "contextMenuAddToStarredPhotos")?;
    k.varj_mintara("csillag_menu")?;
    k.helyi("menu_forgatas_jobbra", AB, "contextMenuRotateRight")?;
    k.varj_mintara("menu_forgatas_jobbra")?;
    k.helyi("menu_forgatas_balra", A, "contextMenuRotateLeft")?;
    k.varj_mintara("menu_forgatas_balra")?;

    // a már csillagos képről a menü nem veszi le a csillagot: az utána jövő forgatás mutatja,
    // hogy közben nem íródott más
    let eset = "csillag_menu_mar_csillagos";
    k.helyi(eset, &["b.jpg"], "contextMenuAddToStarredPhotos")?;
    nyom(&mut k.proba, "ctrl+r");
    let mappa = k.mappa(eset);
    let kezdet = minta("eredmeny", eset)?.ok_or("üres minta")?;
    let elvart = format!("{kezdet}rotate=rotate(1)\r\nbackuphash=X\r\n");
    varj_inire(&mut k.proba, &mappa, Some(&elvart))?;

    // videón a PicasaPy egyik tételt sem szürkíti
    let mappa = k.mappa("video_csillag");
    kijelol(&mut k.proba, &mappa, VIDEO)?;
    let id = idk(&k.proba, &mappa, VIDEO)?[0];
    let pont = k.proba.cella_kozepe(id)?;
    helyi_nyit(&mut k.proba, pont);
    let mert = minta_engedely("video_kijelolve")?;
    assert_eq!(mert.len(), 3, "{mert:?}");
    for (azonosito, engedelyezett) in mert {
        let (.., tiltott) = menutetel(&k.proba, &azonosito)?;
        assert_eq!(!tiltott, engedelyezett, "{azonosito}");
    }
    Ok(())
}

#[test]
fn a_nezoben_a_billentyuk_es_a_nezomenu_a_nezett_kepre_hatnak() -> Eredmeny {
    const KOZEP: (f32, f32) = (500.0, 340.0);
    let mut k = kornyezet(
        "987-nezo",
        &[
            "nezo_forgatas",
            "nezo_forgatas_balra",
            "nezo_tukrozes",
            "nezo_tukrozes_fuggoleges",
            "nezo_csillag_f4",
            "nezo_csillag_ctrl8",
            "nezo_menu_forgatas",
            "nezo_menu_csillag",
        ],
    )?;
    for (eset, lepes) in [
        ("nezo_forgatas", "ctrl+r"),
        ("nezo_forgatas_balra", "ctrl+shift+r"),
        ("nezo_tukrozes", "ctrl+shift+h"),
        ("nezo_tukrozes_fuggoleges", "ctrl+shift+v"),
        ("nezo_csillag_f4", "f4"),
    ] {
        k.nezoben(eset)?;
        nyom(&mut k.proba, lepes);
        k.varj_mintara(eset)?;
        if eset == "nezo_forgatas" {
            var(&mut k.proba, "a nézett kép elfordul", |p| {
                p.app.get_nezo_forgatas() == 1
            })?;
        }
        k.konyvtarba();
    }

    // a Ctrl+8 a nézőben nem csillagoz: az utána jövő forgatás mutatja, hogy semmi más nem íródott
    k.nezoben("nezo_csillag_ctrl8")?;
    nyom(&mut k.proba, "ctrl+8");
    nyom(&mut k.proba, "ctrl+r");
    let mappa = k.mappa("nezo_csillag_ctrl8");
    let elvart = minta("eredmeny", "nezo_forgatas")?;
    varj_inire(&mut k.proba, &mappa, elvart.as_deref())?;
    k.konyvtarba();

    for (eset, azonosito) in [
        ("nezo_menu_forgatas", "viewerMenuRotateRight"),
        ("nezo_menu_csillag", "viewerMenuAddToStarredPhotos"),
    ] {
        k.nezoben(eset)?;
        helyi_valaszt(&mut k.proba, KOZEP, azonosito)?;
        k.varj_mintara(eset)?;
        k.konyvtarba();
    }

    // a balra forgatás tétele ugyanazon a képen visszafelé forgat, kétszer
    k.nezoben("nezo_menu_forgatas")?;
    let mappa = k.mappa("nezo_menu_forgatas");
    for (lepes, forgatas) in [(0, 0), (3, 3)] {
        helyi_valaszt(&mut k.proba, KOZEP, "viewerMenuRotateLeft")?;
        let elvart = format!("[a.jpg]\r\nrotate=rotate({lepes})\r\nbackuphash=X\r\n");
        varj_inire(&mut k.proba, &mappa, Some(&elvart))?;
        var(&mut k.proba, "a nézett kép visszafordul", |p| {
            p.app.get_nezo_forgatas() == forgatas
        })?;
    }
    Ok(())
}

#[test]
fn a_szerkesztes_menu_a_csoport_csillagos_kepeit_jeloli_ki() -> Eredmeny {
    let mut k = kornyezet("987-kijelol", &["csillag_menu"])?;
    let mappa = k.mappa("csillag_menu");
    let csillagos = idk(&k.proba, &mappa, &["b.jpg"])?;
    var(&mut k.proba, "a csillagok beolvasása", |p| {
        p.kezelo.allapot.borrow().csillag_e(&mappa.join("b.jpg"))
    })?;
    kijelol(&mut k.proba, &mappa, A)?;
    k.proba.menupont_kattintas("menuEdit", "select-starred")?;
    var(&mut k.proba, "a csillagosak kijelölése", |p| {
        p.kijelolt() == csillagos
    })?;
    // a nézőben sem szürke, ahogy a PicasaPy-ban
    k.nezoben("csillag_menu")?;
    assert!(crate::menusor_felulet::elerheto(
        &k.proba.app,
        "select-starred"
    ));
    k.proba.menupont_kattintas("menuEdit", "select-starred")?;
    var(&mut k.proba, "a nézőből a csillagos képek kijelölése", |p| {
        p.kijelolt() == csillagos
    })?;
    Ok(())
}

/// A rács cellája szerint: álló bélyegkép-e, és csillagos-e.
fn cella(proba: &Proba, id: usize) -> (bool, bool, bool) {
    let cella = proba.kezelo.allapot.borrow_mut().cella(id);
    (cella.van, cella.kep_mag > cella.kep_szel, cella.csillag)
}

fn belyegkepekkel(proba: &Proba, gyorstar: &Path) {
    indit_belyegkep_szalak(
        1,
        &proba.kezelo.munkak,
        proba.kezelo.eredmeny_kuldo(),
        gyorstar,
    );
}

#[test]
fn az_uj_allapot_rogton_latszik_es_ujrainditas_utan_is_megmarad() -> Eredmeny {
    let mut k = kornyezet("987-azonnal", &["forgatas_jobbra"])?;
    belyegkepekkel(&k.proba, &k.gyorstar);
    let mappa = k.mappa("forgatas_jobbra");
    let id = idk(&k.proba, &mappa, A)?[0];
    var(&mut k.proba, "a fekvő bélyegkép", |p| {
        let (van, allo, csillag) = cella(p, id);
        van && !allo && !csillag
    })?;
    kijelol(&mut k.proba, &mappa, A)?;
    nyom(&mut k.proba, "ctrl+r");
    var(&mut k.proba, "az álló bélyegkép", |p| {
        let (van, allo, _) = cella(p, id);
        van && allo
    })?;
    // a fejléc ☆ gombja csillag nélkül tiltott: a csillagozás után rögtön él
    let tiltott = fejlec_csillaggombja(&k.proba)?;
    nyom(&mut k.proba, "f4");
    var(&mut k.proba, "a csillag a cellán", |p| cella(p, id).2)?;
    assert_ne!(
        fejlec_csillaggombja(&k.proba)?,
        tiltott,
        "a fejléc csillaggombja"
    );

    // az új indítás új ablakot kér, ezért külön szálon fut
    let (lib, gyorstar, kep) = (k.lib.clone(), k.gyorstar.clone(), mappa.join("a.jpg"));
    std::thread::spawn(move || -> Eredmeny {
        let (mut proba, _orzo) = indit_proba(&gyorstar, &lib)?;
        belyegkepekkel(&proba, &gyorstar);
        let id = proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .position(|foto| foto.ut == kep)
            .ok_or("az új indítás nem látja a képet")?;
        var(
            &mut proba,
            "forgatás és csillag újraindítás után",
            |p| cella(p, id) == (true, true, true),
        )
    })
    .join()
    .map_err(|_| "az újraindítás próbája elszállt".to_string())?
}

#[test]
fn a_csillag_atvezetese_a_mappafejlec_sorat_is_ujraolvastatja() -> Eredmeny {
    let k = kornyezet("987-fejlecsor", &["csillag_f4_egy_fel"])?;
    let ut = k.mappa("csillag_f4_egy_fel").join("a.jpg");
    let sorok = super::jelek::csillagok_atvezetese(
        &mut k.proba.kezelo.allapot.borrow_mut(),
        &HashMap::from([(ut, true)]),
    );
    // a fejléc csillagos száma is változik, nem csak a kép sora
    assert_eq!(sorok, [0, 1]);
    Ok(())
}

#[test]
fn a_csillagozottak_kijelolese_sora_a_picasapy_menujevel_egyezik() -> Eredmeny {
    let mut proba = Proba::uj(680)?;
    let (x, y, magas) = szerkesztes_sora(&mut proba, "select-starred")?;
    let sajat = ablakkep(&proba)?;
    let minta_fajl = picasapy_referencia_fajl("picasapy-effektus-masolas/picasapy-menu-elo.png")?;
    let minta = image::open(minta_fajl)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    assert!(magas >= 24, "{magas}");
    let (bal, teto, szeles, mag) = (x, y, 277, magas);
    let kivag = |kep: &RgbImage| crop_imm(kep, bal, teto, szeles, mag).to_image();
    let elteres = kepek_osszevetese(&kivag(&sajat), &kivag(&minta), 64)?;
    let sor = format!(
        "FELULETHUSEG: elo-select-starred terulet={bal},{teto},{szeles}x{mag} kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    assert!(elteres.eltero_pixel * 20 <= elteres.osszes_pixel, "{sor}");
    // ellenpróba: a felirat nélküli sor (a panel háttere) a küszöbön elbukik
    let hatter = *minta.get_pixel(x + 270, y + magas / 2);
    let felirat_nelkul = RgbImage::from_pixel(szeles, mag, hatter);
    let elteres = kepek_osszevetese(&felirat_nelkul, &kivag(&minta), 64)?;
    assert!(
        elteres.eltero_pixel * 20 > elteres.osszes_pixel,
        "a felirat nélküli sor is átmenne: {}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    Ok(())
}

/// A PicasaPy írási hibánál csak egy kép F4-es csillagozásakor mutat hibasávot.
#[test]
fn irasi_hibanal_a_hibasav_a_picasapy_szerint_latszik() -> Eredmeny {
    let mut k = kornyezet("987-hiba", &["forgatas_jobbra"])?;
    let mappa = k.mappa("forgatas_jobbra");
    // az ini helyén mappa áll: az írás rendszergazdaként sem sikerülhet
    fs::create_dir(mappa.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    for (lepes, kepek, hibasav_latszik) in [
        ("ctrl+r", A, false),
        ("ctrl+shift+h", A, false),
        ("f4", AB, false),
        ("f4", A, true),
    ] {
        k.proba
            .app
            .global::<HibasavAllapot>()
            .set_szoveg("".into());
        kijelol(&mut k.proba, &mappa, kepek)?;
        let kesz_elotte = super::teszt_kesz_sorszam();
        nyom(&mut k.proba, lepes);
        var(&mut k.proba, "az írási hiba feldolgozása", |_| {
            super::teszt_kesz_sorszam() > kesz_elotte
        })?;
        let szoveg = k
            .proba
            .app
            .global::<HibasavAllapot>()
            .get_szoveg()
            .to_string();
        assert_eq!(
            !szoveg.is_empty(),
            hibasav_latszik,
            "{lepes}, {} kijelölt kép: {szoveg:?}",
            kepek.len()
        );
        if hibasav_latszik {
            let minta = minta_hibasav("1_kep_ini_mappa", "f4")?;
            let kapott = hibasav_normalizalasa(&szoveg, &mappa);
            if cfg!(windows) {
                // Windowson a rendszer szövege más, a hibás fájl útja ugyanaz
                assert!(kapott.ends_with(": '<MAPPA>/.picasa.ini'"), "{kapott}");
            } else {
                assert_eq!(kapott, minta);
            }
        }
    }
    Ok(())
}

#[path = "forgatas_csillag_987_ui_tesztek.rs"]
mod ui;

#[path = "forgatas_csillag_987_lelet_tesztek.rs"]
mod lelet;
