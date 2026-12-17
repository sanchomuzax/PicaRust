//! A Vágás és Kiegyenesítés mind az öt mért PicasaPy-állapotának felülethűsége (#552):
//! `vagas-alap`, `vagas-lista`, `vagas-kijeloles`, `kiegyenesites`, `kiegyenesites-huzva`.
//!
//! Az ablak 888x636, így a festett 320x240-es kép pontosan 608x456 képpont, mint a PicasaPy
//! képén: a kép felülete a mérce képéhez képest csak eltolt ((62, 14) képpont), ezért a kép
//! rétegei (halványítás, keret, fogantyúk, rács) képpontra vethetők össze.

use super::*;

/// A PicasaPy festett képének bal felső sarka a mérce képén.
const PY_KEP_X: u32 = 342;
const PY_KEP_Y: u32 = 89;
/// A PicaRust festett képének bal felső sarka a 888x636-os ablakban.
const PR_KEP_X: u32 = 280;
const PR_KEP_Y: u32 = 75;
/// A kép felső sávjában a néző címe fut: az összevetés ez alatt kezdődik.
const CIM_SAV: u32 = 30;

#[derive(Clone, Copy)]
struct Terulet {
    nev: &'static str,
    x: u32,
    y: u32,
    szel: u32,
    mag: u32,
    /// A kép felületén van: a PicaRust-képen eltolva kell olvasni.
    kepen: bool,
}

const fn panel(nev: &'static str, x: u32, y: u32, szel: u32, mag: u32) -> Terulet {
    Terulet {
        nev,
        x,
        y,
        szel,
        mag,
        kepen: false,
    }
}

const fn kep(nev: &'static str, x: u32, y: u32, szel: u32, mag: u32) -> Terulet {
    Terulet {
        nev,
        x,
        y,
        szel,
        mag,
        kepen: true,
    }
}

fn py_kep_betoltese(fajl: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(&format!("picasapy-szerkeszto/{fajl}"))?;
    Ok(image::open(ut).map_err(|h| h.to_string())?.into_rgb8())
}

/// Egy állapot összes területének összevetése; a `FELULETHUSEG:` sorokat kiírja.
fn terulet_osszevetes(
    allapot: &str,
    pr: &RgbImage,
    py: &RgbImage,
    teruletek: &[Terulet],
    hibak: &mut Vec<String>,
) -> Result<(), String> {
    let mut kimenet = std::io::stdout();
    for t in teruletek {
        let (px, py_y) = if t.kepen {
            (t.x - (PY_KEP_X - PR_KEP_X), t.y - (PY_KEP_Y - PR_KEP_Y))
        } else {
            (t.x, t.y)
        };
        let pr_resz = image::imageops::crop_imm(pr, px, py_y, t.szel, t.mag).to_image();
        let py_resz = image::imageops::crop_imm(py, t.x, t.y, t.szel, t.mag).to_image();
        let e = kepek_osszevetese(&pr_resz, &py_resz, 64)?;
        let sor = format!(
            "FELULETHUSEG: {allapot}-{} terulet={},{},{}x{} kuszob=64 eltero={}/{}\n",
            t.nev, t.x, t.y, t.szel, t.mag, e.eltero_pixel, e.osszes_pixel
        );
        kimenet
            .write_all(sor.as_bytes())
            .map_err(|h| h.to_string())?;
        if e.eltero_arany() >= 0.05 {
            hibak.push(format!(
                "{allapot}-{}: {}/{}",
                t.nev, e.eltero_pixel, e.osszes_pixel
            ));
        }
    }
    Ok(())
}

/// A PicaRust öt mért állapota, ugyanabban a sorrendben, ahogy a PicasaPy-szkript készíti.
struct Allapotok {
    vagas_alap: RgbImage,
    vagas_lista: RgbImage,
    vagas_kijeloles: RgbImage,
    kiegyenesites: RgbImage,
    kiegyenesites_huzva: RgbImage,
}

fn allapotok_keszitese(keptar: &Path, foto: Foto) -> Result<Allapotok, String> {
    let mut p = VagasProba::uj_merettel(keptar, &[foto], 888, 636)?;
    p.kezelo.nyiss_nezot(&p.app, 0);
    p.varj("nagy kép", |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    let (fx, fy, fw, fh) = p.festett_kep_doboz();
    if (fx, fy, fw, fh) != (280.0, 75.0, 608.0, 456.0) {
        return Err(format!(
            "a festett kép nem a mérce 608x456-os mérete: {fx},{fy} {fw}x{fh}"
        ));
    }

    p.kattint(59.0, 152.0);
    p.varj("a vágás panelje megnyílt", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
    })?;
    let vagas_alap = p.rajzol();

    p.kattint(131.0, 227.0);
    p.varj("a képarány-lista kinyílt", |p| {
        p.app.global::<VagasAllapot>().get_lista_nyitva()
    })?;
    let vagas_lista = p.rajzol();
    p.kattint(131.0, 227.0);
    p.varj("a képarány-lista bezárult", |p| {
        !p.app.global::<VagasAllapot>().get_lista_nyitva()
    })?;

    // A PicasaPy-szkript a festett kép 20 és 75 százaléka között húz.
    p.huz(
        fx + (fw * 0.2).round(),
        fy + (fh * 0.2).round(),
        fx + (fw * 0.75).round(),
        fy + (fh * 0.75).round(),
    );
    p.varj("a kijelölés megjelent", |p| {
        p.app.global::<VagasAllapot>().get_sel_van()
    })?;
    let vagas_kijeloles = p.rajzol();

    p.kattint(192.0, 413.0);
    p.varj("a vágás mégse kilépett", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
    })?;

    p.kattint(140.0, 152.0);
    p.varj("a kiegyenesítés megnyílt", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "tilt"
    })?;
    let kiegyenesites = p.rajzol();

    // A csúszka a PicasaPy-ban a sáv x=430..683 sávjában fut: középről a 80 százalékig húzzuk.
    let sav_x = fx + ((fw - 447.0) / 2.0).round();
    let sav_y = fy + fh - 38.0;
    p.huz(
        sav_x + 133.5,
        sav_y + 14.0,
        sav_x + 7.0 + (253.0_f32 * 0.8).round(),
        sav_y + 14.0,
    );
    let kiegyenesites_huzva = p.rajzol();
    Ok(Allapotok {
        vagas_alap,
        vagas_lista,
        vagas_kijeloles,
        kiegyenesites,
        kiegyenesites_huzva,
    })
}

#[test]
fn a_vagas_es_kiegyenesites_mind_az_ot_allapota_egyezik_a_picasapyvel() -> Result<(), String> {
    let py_vagas_alap = py_kep_betoltese("picasapy-szerkeszto-vagas-alap.png")?;
    let py_vagas_lista = py_kep_betoltese("picasapy-szerkeszto-vagas-lista.png")?;
    let py_vagas_kijeloles = py_kep_betoltese("picasapy-szerkeszto-vagas-kijeloles.png")?;
    let py_kiegyenesites = py_kep_betoltese("picasapy-szerkeszto-kiegyenesites.png")?;
    let py_kiegyenesites_huzva = py_kep_betoltese("picasapy-szerkeszto-kiegyenesites-huzva.png")?;

    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("552-ot-allapot")?;
    let keptar = alap.0.join("keptar");
    let gyorstar = alap.0.join("gyorstar");
    crate::kepernyokep::racs_tesztek::keptar_ir(&keptar, &gyorstar)?;
    let kep0_ut = keptar.join("2024-nyar").join("kep-0.jpg");
    let meret = std::fs::metadata(&kep0_ut)
        .map_err(|h| h.to_string())?
        .len();
    let foto = Foto {
        ut: kep0_ut,
        meret,
        mtime_ns: 1,
    };
    let pr = std::thread::spawn(move || allapotok_keszitese(&keptar, foto))
        .join()
        .map_err(|_| "az öt állapot tesztszála pánikolt".to_owned())??;

    let mut hibak = Vec::new();
    let vagas_panel = [
        panel("fejlec", 10, 120, 260, 34),
        panel("kombo", 10, 217, 260, 21),
        panel("javaslatok", 10, 248, 260, 71),
        panel("gombok", 39, 327, 202, 100),
    ];
    let kep_felulet = kep("kep", PY_KEP_X, PY_KEP_Y + CIM_SAV, 608, 456 - CIM_SAV);
    terulet_osszevetes(
        "vagas-alap",
        &pr.vagas_alap,
        &py_vagas_alap,
        &[
            vagas_panel[0],
            vagas_panel[1],
            vagas_panel[2],
            vagas_panel[3],
            kep_felulet,
        ],
        &mut hibak,
    )?;
    terulet_osszevetes(
        "vagas-lista",
        &pr.vagas_lista,
        &py_vagas_lista,
        &[panel("lista", 10, 246, 260, 180)],
        &mut hibak,
    )?;
    // A kijelölés a festett kép (0,2;0,2)-(0,75;0,75) része: a PicasaPy-n 464,180 és 798,431.
    terulet_osszevetes(
        "vagas-kijeloles",
        &pr.vagas_kijeloles,
        &py_vagas_kijeloles,
        &[
            panel("kombo", 10, 217, 260, 21),
            panel("gombok", 39, 327, 202, 100),
            kep_felulet,
            kep("sarok-eszak-nyugat", 452, 168, 24, 24),
            kep("sarok-del-kelet", 786, 419, 24, 24),
            kep("fogantyu-eszak", 619, 168, 24, 24),
        ],
        &mut hibak,
    )?;
    let kiegy_panel = panel("panel", 19, 120, 242, 250);
    let kiegy_sav = kep("sav", 423, 507, 447, 28);
    // a PicasaPy kiegyenesítés közben elrejti a Visszavonás és Újra sort: a helyén sima panelszín áll
    let kiegy_visszavonas = panel("visszavonas-sor-rejtve", 7, 372, 269, 26);
    let racs = kep("racs", PY_KEP_X, PY_KEP_Y + CIM_SAV, 608, 418 - CIM_SAV);
    terulet_osszevetes(
        "kiegyenesites",
        &pr.kiegyenesites,
        &py_kiegyenesites,
        &[kiegy_panel, kiegy_visszavonas, kiegy_sav, racs],
        &mut hibak,
    )?;
    terulet_osszevetes(
        "kiegyenesites-huzva",
        &pr.kiegyenesites_huzva,
        &py_kiegyenesites_huzva,
        &[kiegy_panel, kiegy_visszavonas, kiegy_sav, racs],
        &mut hibak,
    )?;

    if !hibak.is_empty() {
        return Err(format!(
            "a felülethűség 5% fölött van: {}",
            hibak.join(", ")
        ));
    }
    Ok(())
}
