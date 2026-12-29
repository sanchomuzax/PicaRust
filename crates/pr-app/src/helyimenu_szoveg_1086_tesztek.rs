//! A mappasoron kívüli helyi menük szövegsorainak PicasaPy-összevetése (#1086).
//!
//! A referenciákat a `tests/helyimenu_szoveg_kep_picasapy_1086.py` készíti a
//! `referencia/picasapy-helyimenuk-1086/` mappába (1000x680, magyar felület, Open Sans).

use std::io::Write;
use std::path::{Path, PathBuf};

use image::{imageops, Rgb, RgbImage};
use slint::{ComponentHandle, Model, PhysicalSize, Rgb8Pixel};

use super::super::probapad::{Proba, Rajzolt, SZELES};
use super::{kep_kozepe, Helyi};
use crate::kepernyokep::{picasapy_referencia_fajl, png_osszevetese, KepElteres};
use crate::{HelyiMenuAllapot, MenuAllapot};

const KUSZOB: u8 = 64;
const HATAR_SZAZALEK: usize = 5;
const MASZK: Rgb<u8> = Rgb([255, 0, 255]);

/// A szövegterületek (`[x, y, szélesség, magasság]` a menükivágáson belül):
/// - `photo-root`: a kép helyi menüjének összes sora (`Megjelenítés és szerkesztés` .. `Tulajdonságok`);
/// - `photo-add-to-album` és `viewer-add-to-album`: az almenü mindhárom sora (`Csillagozott képek`,
///   `Képernyővédő`, `Új album…`);
/// - `viewer-root`: a néző helyi menüjének összes sora (`Visszatérés a könyvtárhoz` .. `Tulajdonságok`);
/// - `tray-root`: a tálcamenü mind a hét sora.
const PHOTO_ROOT_TERULET: [u32; 4] = [7, 10, 265, 563];
const ADD_TO_ALBUM_TERULET: [u32; 4] = [7, 10, 188, 73];
const VIEWER_ROOT_TERULET: [u32; 4] = [7, 10, 198, 505];
const TRAY_ROOT_TERULET: [u32; 4] = [7, 10, 165, 187];

/// A PicaRustban még be nem kötött (ezért szürke), a PicasaPy-ban aktív sorok azonosítói;
/// ezeket a két nagy menü szövegmérése az összevetésnél kimaszkolja (`megnyitas_ezzel_kep_meres`
/// mintája szerint).
const PHOTO_MASZKOLT: &[&str] = &[
    "contextMenuHide",
    "contextMenuSplitFolder",
    "contextMenuOpenFile",
    "contextMenuResetFaces",
];
const VIEWER_MASZKOLT: &[&str] = &[
    "viewerMenuHide",
    "viewerMenuOpenFile",
    "viewerMenuLocate",
    "viewerMenuResetFaces",
];

fn kiir(sor: &str) -> Result<(), String> {
    writeln!(std::io::stdout().lock(), "{sor}").map_err(|hiba| hiba.to_string())
}

fn minta(fajl: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(&format!("picasapy-helyimenuk-1086/{fajl}"))?;
    Ok(image::open(&ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", ut.display()))?
        .into_rgb8())
}

fn puffer_kepe(puffer: &[Rgb8Pixel], ablakmagassag: u32) -> Result<RgbImage, String> {
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    RgbImage::from_raw(SZELES as u32, ablakmagassag, nyers)
        .ok_or_else(|| "a próbapad puffere nem az ablak mérete".to_owned())
}

fn panel_sarok(sorok: &[Rajzolt]) -> Result<(u32, u32), String> {
    let elso = sorok.first().ok_or("a menünek nincs sora")?;
    let x = (elso.x.floor() as u32)
        .checked_sub(1)
        .ok_or("a menü bal széle kilóg")?;
    let y = (elso.y.floor() as u32)
        .checked_sub(1)
        .ok_or("a menü teteje kilóg")?;
    Ok((x, y))
}

fn kivagas(kep: &RgbImage, [x, y, szel, mag]: [u32; 4]) -> Result<RgbImage, String> {
    if x + szel > kep.width() || y + mag > kep.height() {
        return Err(format!(
            "a kivágás ({x},{y},{szel}x{mag}) kilóg a {}x{} képből",
            kep.width(),
            kep.height()
        ));
    }
    Ok(imageops::crop_imm(kep, x, y, szel, mag).to_image())
}

fn maszk_savok(
    proba: &Proba,
    sorok: &[Rajzolt],
    sarok_y: u32,
    maszkolt_id: &[&str],
) -> Result<Vec<(u32, u32)>, String> {
    let mut savok = Vec::new();
    for s in sorok {
        let tetel = proba.tetel(s.panel, s.sor)?;
        if maszkolt_id.contains(&tetel.azonosito.as_str()) {
            let felso = (s.y.round() as u32).saturating_sub(sarok_y);
            let also = ((s.y + s.magassag).round() as u32).saturating_sub(sarok_y);
            savok.push((felso, also));
        }
    }
    Ok(savok)
}

fn maszkol_es_mert(
    rust: &mut RgbImage,
    py: &mut RgbImage,
    ty: u32,
    savok: &[(u32, u32)],
    munka: &Path,
    nev: &str,
) -> Result<(KepElteres, usize), String> {
    let (szel, mag) = rust.dimensions();
    let mut maszkolt_sor = vec![false; mag as usize];
    for &(felso, also) in savok {
        for y in felso.max(ty)..also.min(ty + mag) {
            maszkolt_sor[(y - ty) as usize] = true;
        }
    }
    let mut maszkolt_pixel = 0usize;
    for (sor, &m) in maszkolt_sor.iter().enumerate() {
        if !m {
            continue;
        }
        for x in 0..szel {
            rust.put_pixel(x, sor as u32, MASZK);
            py.put_pixel(x, sor as u32, MASZK);
        }
        maszkolt_pixel += szel as usize;
    }
    let rust_ut = munka.join(format!("{nev}-rust.png"));
    let py_ut = munka.join(format!("{nev}-py.png"));
    rust.save(&rust_ut).map_err(|h| h.to_string())?;
    py.save(&py_ut).map_err(|h| h.to_string())?;
    let mut e = png_osszevetese(&rust_ut, &py_ut, KUSZOB)?;
    e.osszes_pixel = e.osszes_pixel.saturating_sub(maszkolt_pixel);
    Ok((e, maszkolt_pixel))
}

fn almenut_nyit(proba: &Proba, sorok: &[Rajzolt], azonosito: &str) -> Result<Vec<Rajzolt>, String> {
    let sor = proba.keresd(sorok, azonosito)?;
    let alpanel = proba.tetel(sor.panel, sor.sor)?.almenu;
    if alpanel < 0 {
        return Err(format!("{azonosito} nem almenü"));
    }
    proba.rajzoltak.borrow_mut().clear();
    proba.sorra_kattint(&sor);
    let gyerekek = proba.panel_sorai(alpanel);
    if gyerekek.is_empty() {
        return Err(format!("{azonosito} almenüje üres"));
    }
    Ok(gyerekek)
}

struct Meres<'a> {
    nev: &'a str,
    ref_fajl: &'a str,
    terulet: [u32; 4],
    maszkolt_id: &'a [&'a str],
    ablakmagassag: u32,
    munka: &'a Path,
    almenu: bool,
}

/// Az ellenpróba rontása: a panel minden során elvégzi, a nevével együtt.
type Rontas = (&'static str, fn(&mut crate::MenuTetel));

/// A menü mérése elrontott sorokkal; utána a panel az eredeti sorokat kapja vissza.
fn ellenproba(
    proba: &Proba,
    panel_id: i32,
    sarok: (u32, u32),
    minta_kep: &RgbImage,
    savok: &[(u32, u32)],
    m: &Meres<'_>,
    (rontas_neve, rontas): Rontas,
) -> Result<KepElteres, String> {
    let i = usize::try_from(panel_id).map_err(|_| "érvénytelen panelindex")?;
    let panel = proba
        .app
        .global::<MenuAllapot>()
        .get_panelek()
        .row_data(i)
        .ok_or("nincs menüpanel")?;
    let eredeti: Vec<crate::MenuTetel> = panel.tetelek.iter().collect();
    for (sor, tetel) in eredeti.iter().enumerate() {
        let mut rontott = tetel.clone();
        rontas(&mut rontott);
        panel.tetelek.set_row_data(sor, rontott);
    }
    let kep = puffer_kepe(&proba.rajz(), m.ablakmagassag)?;
    for (sor, tetel) in eredeti.into_iter().enumerate() {
        panel.tetelek.set_row_data(sor, tetel);
    }
    let [tx, ty, tsz, tm] = m.terulet;
    let mut rust_szoveg = kivagas(&kep, [sarok.0 + tx, sarok.1 + ty, tsz, tm])?;
    let mut py_szoveg = kivagas(minta_kep, m.terulet)?;
    let (e, _) = maszkol_es_mert(
        &mut rust_szoveg,
        &mut py_szoveg,
        ty,
        savok,
        m.munka,
        &format!("{}-{rontas_neve}", m.nev),
    )?;
    kiir(&format!(
        "ELLENPROBA ({rontas_neve}): {}-{} kuszob={KUSZOB} eltero={}/{}",
        m.nev, m.ablakmagassag, e.eltero_pixel, e.osszes_pixel
    ))?;
    Ok(e)
}

/// Ellenpróbák: hiányzó felirattal az eltérés 5% fölött van, és az almenüben (ahol a szöveg
/// helye a jelöléstől függ) az 1 képponttal feljebb álló szöveg is rosszabb a mértnél.
fn ellenprobak(
    proba: &Proba,
    panel_id: i32,
    sarok: (u32, u32),
    minta_kep: &RgbImage,
    savok: &[(u32, u32)],
    m: &Meres<'_>,
    mert: &KepElteres,
) -> Result<(), String> {
    let fut = |rontas| ellenproba(proba, panel_id, sarok, minta_kep, savok, m, rontas);
    let hianyzo = fut(("hiányzó felirat", |tetel| {
        tetel.felirat = Default::default();
        tetel.gyorsbillentyu = Default::default();
    }))?;
    assert!(
        hianyzo.eltero_pixel * 100 > hianyzo.osszes_pixel * HATAR_SZAZALEK,
        "a mérés vak ({}): hiányzó felirattal is 5% alatt maradt ({}/{})",
        m.nev,
        hianyzo.eltero_pixel,
        hianyzo.osszes_pixel
    );
    if m.almenu {
        let feljebb = fut(("feljebb álló felirat", |tetel| tetel.lejjebb = false))?;
        assert!(
            feljebb.eltero_pixel * 100 > mert.eltero_pixel * 125,
            "{}: az 1 képpontos eltolás nem látszik a mérésen ({} és {})",
            m.nev,
            feljebb.eltero_pixel,
            mert.eltero_pixel
        );
    }
    Ok(())
}

fn merj_menut<F>(proba: &Proba, nyit: F, m: &Meres<'_>) -> Result<(), String>
where
    F: Fn(&Proba) -> Result<(i32, Vec<Rajzolt>), String>,
{
    let [tx, ty, tsz, tm] = m.terulet;
    let py_teljes = minta(m.ref_fajl)?;
    let (panel_id, sorok) = nyit(proba)?;
    proba.mutat(5.0, 5.0);
    let sarok = panel_sarok(&sorok)?;
    let savok = maszk_savok(proba, &sorok, sarok.1, m.maszkolt_id)?;
    let rust_kep = puffer_kepe(&proba.rajz(), m.ablakmagassag)?;
    let mut rust_szoveg = kivagas(&rust_kep, [sarok.0 + tx, sarok.1 + ty, tsz, tm])?;
    let mut py_szoveg = kivagas(&py_teljes, m.terulet)?;
    let (e, maszkolt_pixel) =
        maszkol_es_mert(&mut rust_szoveg, &mut py_szoveg, ty, &savok, m.munka, m.nev)?;
    let abs_x = sarok.0 + tx;
    let abs_y = sarok.1 + ty;
    let maszk_utotag = if maszkolt_pixel > 0 {
        format!(" maszkolt_pixel={maszkolt_pixel}")
    } else {
        String::new()
    };
    let sor = format!(
        "FELULETHUSEG: {}-{} terulet={abs_x},{abs_y},{tsz}x{tm} \
         kuszob={KUSZOB} eltero={}/{}{maszk_utotag}",
        m.nev, m.ablakmagassag, e.eltero_pixel, e.osszes_pixel
    );
    kiir(&sor)?;
    assert!(
        e.eltero_pixel * 100 <= e.osszes_pixel * HATAR_SZAZALEK,
        "{} ({}) eltérése {HATAR_SZAZALEK}% fölött van: {}/{}",
        m.nev,
        m.ablakmagassag,
        e.eltero_pixel,
        e.osszes_pixel
    );
    ellenprobak(proba, panel_id, sarok, &py_teljes, &savok, m, &e)?;
    proba.app.global::<MenuAllapot>().invoke_zarj();
    proba.rajz();
    Ok(())
}

fn munkamappa(nev: &str) -> Result<PathBuf, String> {
    let ut = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("picarust-1086-{nev}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ut);
    std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
    Ok(ut)
}

#[test]
fn a_racs_kep_helyi_menuje_es_album_almenuje_a_picasapy_szovegehez_igazodik() -> Result<(), String>
{
    let helyi = Helyi::uj()?;
    let munka = munkamappa("racs")?;
    for ablakmagassag in [675, 680, 685] {
        helyi
            .proba
            .ablak
            .set_size(PhysicalSize::new(SZELES as u32, ablakmagassag));
        helyi.proba.rajz();
        merj_menut(
            &helyi.proba,
            |_| {
                let sorok = helyi.menut_nyit(kep_kozepe(0))?;
                let panel = helyi.proba.app.global::<HelyiMenuAllapot>().get_panel();
                Ok((panel, sorok))
            },
            &Meres {
                nev: "helyimenu-racs-kep",
                ref_fajl: "photo-root.png",
                terulet: PHOTO_ROOT_TERULET,
                maszkolt_id: PHOTO_MASZKOLT,
                ablakmagassag,
                munka: &munka,
                almenu: false,
            },
        )?;
        merj_menut(
            &helyi.proba,
            |proba| {
                let gyoker = helyi.menut_nyit(kep_kozepe(0))?;
                let alsorok = almenut_nyit(proba, &gyoker, "contextMenuAddToAlbum")?;
                let alpanel = proba.app.global::<MenuAllapot>().get_al1();
                Ok((alpanel, alsorok))
            },
            &Meres {
                nev: "helyimenu-racs-album-almenu",
                ref_fajl: "photo-add-to-album.png",
                terulet: ADD_TO_ALBUM_TERULET,
                maszkolt_id: &[],
                ablakmagassag,
                munka: &munka,
                almenu: true,
            },
        )?;
    }
    let _ = std::fs::remove_dir_all(&munka);
    Ok(())
}

#[test]
fn a_nezo_kep_helyi_menuje_es_album_almenuje_a_picasapy_szovegehez_igazodik() -> Result<(), String>
{
    let proba = Proba::uj()?;
    let munka = munkamappa("nezo")?;
    for ablakmagassag in [675, 680, 685] {
        proba
            .ablak
            .set_size(PhysicalSize::new(SZELES as u32, ablakmagassag));
        proba.rajz();
        let nyit_nezo = |p: &Proba| -> Result<(i32, Vec<Rajzolt>), String> {
            p.rajzoltak.borrow_mut().clear();
            p.app
                .global::<HelyiMenuAllapot>()
                .invoke_nezo_kerve(400.0, 50.0);
            p.rajz();
            let panel = p.app.global::<HelyiMenuAllapot>().get_panel();
            let sorok = p.panel_sorai(panel);
            if sorok.is_empty() {
                return Err("a néző helyi menüje nem nyílt ki".to_owned());
            }
            Ok((panel, sorok))
        };
        merj_menut(
            &proba,
            nyit_nezo,
            &Meres {
                nev: "helyimenu-nezo-kep",
                ref_fajl: "viewer-root.png",
                terulet: VIEWER_ROOT_TERULET,
                maszkolt_id: VIEWER_MASZKOLT,
                ablakmagassag,
                munka: &munka,
                almenu: false,
            },
        )?;
        merj_menut(
            &proba,
            |p| {
                let (_, gyoker) = nyit_nezo(p)?;
                let alsorok = almenut_nyit(p, &gyoker, "viewerMenuAddToAlbum")?;
                let alpanel = p.app.global::<MenuAllapot>().get_al1();
                Ok((alpanel, alsorok))
            },
            &Meres {
                nev: "helyimenu-nezo-album-almenu",
                ref_fajl: "viewer-add-to-album.png",
                terulet: ADD_TO_ALBUM_TERULET,
                maszkolt_id: &[],
                ablakmagassag,
                munka: &munka,
                almenu: true,
            },
        )?;
    }
    let _ = std::fs::remove_dir_all(&munka);
    Ok(())
}

#[test]
fn a_talca_helyi_menuje_a_picasapy_szovegehez_igazodik() -> Result<(), String> {
    let proba = Proba::uj()?;
    let munka = munkamappa("talca")?;
    for ablakmagassag in [675, 680, 685] {
        proba
            .ablak
            .set_size(PhysicalSize::new(SZELES as u32, ablakmagassag));
        proba.rajz();
        merj_menut(
            &proba,
            |p| {
                p.rajzoltak.borrow_mut().clear();
                crate::helyimenu_felulet::talca_menut_nyit(
                    &p.app,
                    "trayContextMenu",
                    (100.0, 200.0),
                    false,
                );
                p.rajz();
                let panel = p.app.global::<HelyiMenuAllapot>().get_panel();
                let sorok = p.panel_sorai(panel);
                if sorok.is_empty() {
                    return Err("a tálca helyi menüje nem nyílt ki".to_owned());
                }
                Ok((panel, sorok))
            },
            &Meres {
                nev: "helyimenu-talca",
                ref_fajl: "tray-root.png",
                terulet: TRAY_ROOT_TERULET,
                maszkolt_id: &[],
                ablakmagassag,
                munka: &munka,
                almenu: false,
            },
        )?;
    }
    let _ = std::fs::remove_dir_all(&munka);
    Ok(())
}
