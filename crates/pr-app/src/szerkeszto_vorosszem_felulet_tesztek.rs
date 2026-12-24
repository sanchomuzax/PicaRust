//! A Vörösszem eszköz valódi megnyitási utas próbája (#598): rács, szerkesztő,
//! Vörösszem csempe, húzás a képen, Alkalmaz és Mégse, valamint a megnyitott
//! panel felülethűsége a PicasaPy offscreen képéhez mérve.

use super::*;
use crate::VorosszemAllapot;
use slint::Model as _;

/// 720x500-as fotó vörös szemfolttal: a margós képterületen (#608) a festett
/// kép 657x456, bal felső sarka (311,5, 89).
fn vorosszem_foto(album: &Path) -> Result<Foto, String> {
    let mut kep = RgbImage::from_pixel(720, 500, Rgb([70, 110, 160]));
    for y in 80..140 {
        for x in 130..190 {
            kep.put_pixel(x, y, Rgb([200, 40, 30]));
        }
    }
    foto_iras(&album.join("kep-0.png"), &kep, ImageFormat::Png)
}

fn filters_sor(ini: &Path) -> Result<String, String> {
    let tartalom = std::fs::read_to_string(ini).map_err(|h| h.to_string())?;
    tartalom
        .lines()
        .find(|sor| sor.starts_with("filters="))
        .map(str::to_owned)
        .ok_or_else(|| format!("nincs filters= sor: {tartalom}"))
}

/// Modell nélküli állapot: a keresés a teljes képes tartalékot adja.
fn modell_nelkul(p: &Proba, album: &Path) {
    if let Some(munkas) = &p.kezelo.szerkeszto_munkas {
        munkas.modell_beallitasa(album.join("nincs-ilyen-modell.onnx"));
    }
}

/// A panel kerete a Visszavonás sor helyére tart, a hisztogramdoboz helyét nem tartja
/// fenn, ahogy a PicasaPy mód kerete (#800): 1000x680-as ablakban a keret 423 képpont
/// magas, a sikerüzenet alatti utolsó gombsorhoz 32 képpont görgetés kell, és a gombok
/// a doboz mögött is kattinthatók, mert a doboznak nincs egér területe.
fn panel_aljara(p: &mut Proba) {
    p.app.window().dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(131.0, 300.0),
        delta_x: 0.0,
        delta_y: -400.0,
    });
    slint::platform::update_timers_and_animations();
    p.kezelo.utem(&p.app);
    let _ = p.rajzol();
}

fn megnyit(p: &mut Proba) -> Result<(), String> {
    let _ = p.rajzol();
    let racs_szel = 1000.0 - 278.0;
    let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0);
    p.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
    if !p.app.get_nezo_nyitva() {
        return Err("dupla kattintásra nem nyílt meg a néző".to_owned());
    }
    p.varj("nagy kép betöltés", |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
    })
}

#[test]
fn vorosszem_gomb_megnyitja_a_panelt_es_alkalmaz_ini_bejegyzest_ir() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("598-vorosszem")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let foto = vorosszem_foto(&album)?;
    let album_klon = album.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album_klon, &[foto])?;
        modell_nelkul(&p, &album_klon);
        megnyit(&mut p)?;

        // A Vörösszem csempe (181..261, 120..184) valódi kattintással nyit.
        p.kattint(221.0, 152.0);
        p.varj("vörösszem automatika", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
                && p.app.global::<VorosszemAllapot>().get_talalt() == 1
        })?;
        let globalis = p.app.global::<VorosszemAllapot>();
        // Az automatika háttérben futott le: egy vörös folt, ini még nincs.
        assert!(!globalis.get_auto_elerheto());
        assert!(globalis.get_alaphelyzet_elerheto());
        assert_eq!(globalis.get_regiok().row_count(), 0);
        assert!(!ini.exists(), "megnyitáskor nem íródhat ini");
        // A keret közvetlenül mért magassága 1000x680-as ablakban: a Visszavonás
        // sor helyére tart, a hisztogramdoboz helyét nem tartja fenn (#800).
        assert_eq!(
            globalis.get_keret_magassag(),
            423.0,
            "a Vörösszem kerete 423 képpont magas legyen"
        );

        // Húzás a szem körül: (0,15, 0,125) és (0,35, 0,375) között.
        p.huz(410.05, 146.0, 541.45, 260.0);
        p.varj("kézi régió", |p| {
            p.app.global::<VorosszemAllapot>().get_regiok().row_count() == 1
        })?;

        // Előnézet görgetés nélkül: a gomb a sikerüzenet alatt, a hisztogramdoboz
        // mögött áll (a doboz 427..571 képpont között van), a kattintás átmegy rajta,
        // ahogy a PicasaPyban is (#800).
        p.kattint(192.0, 479.0);
        assert!(p.app.global::<VorosszemAllapot>().get_keretek_rejtve());
        p.kattint(192.0, 479.0);
        assert!(!p.app.global::<VorosszemAllapot>().get_keretek_rejtve());

        // Alkalmaz a keret aljára görgetve, szintén a doboz mögött: a mért ini-alak,
        // a panel bezárul.
        panel_aljara(&mut p);
        p.kattint(88.0, 515.0);
        p.varj("alkalmazás mentése", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
                && filters_sor(&ini)
                    .map(|s| s == "filters=redeye=1,26662000599a6000,autofull64();")
                    .unwrap_or(false)
        })?;
        assert_eq!(
            filters_sor(&ini)?,
            "filters=redeye=1,26662000599a6000,autofull64();"
        );
        assert_eq!(
            p.app.get_szerkeszto_allapot().visszavonas,
            "Visszavonás: Vörösszem"
        );

        // Újranyitás: a mentett kézi régió a pufferben van; Alaphelyzet után
        // az Automatikus újra él, a Mégse pedig semmit nem ír.
        let ini_alkalmazas_utan = std::fs::read_to_string(&ini).map_err(|h| h.to_string())?;
        p.kattint(221.0, 152.0);
        p.varj("vörösszem újranyitás", |p| {
            let g = p.app.global::<VorosszemAllapot>();
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
                && g.get_regiok().row_count() == 1
                && g.get_talalt() == 1
        })?;
        // Alaphelyzet görgetés nélkül, a doboz mögött kattintható.
        p.kattint(140.0, 513.0);
        p.varj("alaphelyzet", |p| {
            let g = p.app.global::<VorosszemAllapot>();
            g.get_regiok().row_count() == 0 && g.get_auto_elerheto() && g.get_alaphelyzet_uzenet()
        })?;
        // az alaphelyzet üzenete rövidebb, a gomb görgetés nélkül elérhető
        p.kattint(88.0, 362.0);
        p.varj("automatikus újra", |p| {
            let g = p.app.global::<VorosszemAllapot>();
            !g.get_auto_elerheto() && g.get_talalt() == 1
        })?;
        panel_aljara(&mut p);
        p.kattint(192.0, 515.0);
        p.varj("mégse", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
        })?;
        assert_eq!(
            std::fs::read_to_string(&ini).map_err(|h| h.to_string())?,
            ini_alkalmazas_utan,
            "a Mégse nem írhat inibe"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn vorosszem_panel_felulethusege_egyezik_a_picasapyvel() -> Result<(), String> {
    let py_ut = picasapy_referencia_fajl("picasapy-szerkeszto/picasapy-szerkeszto-vorosszem.png")?;
    let py_kep = image::open(&py_ut).map_err(|h| h.to_string())?.into_rgb8();
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("598-felulethuseg")?;
    let album = alap.0.join("album");
    // Ugyanaz a kék fotó, mint a PicasaPy mérés első képe: találat nélkül
    // nyílik a panel, az útmutató szöveggel.
    let foto = foto_iras(
        &album.join("kep-0.png"),
        &RgbImage::from_pixel(320, 240, Rgb([70, 110, 160])),
        ImageFormat::Png,
    )?;
    let album_klon = album.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album_klon, &[foto])?;
        modell_nelkul(&p, &album_klon);
        megnyit(&mut p)?;
        p.kattint(221.0, 152.0);
        p.varj("vörösszem panel", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
                && p.app.global::<VorosszemAllapot>().get_talalt() == 0
        })?;
        // Az egér a képterület közepére áll, hogy súgó ne kerüljön a képre.
        p.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(900.0, 560.0),
        });
        p.kezelo.utem(&p.app);
        let pr_kep = p.rajzol();
        let teruletek = [
            ("fulsav", 3_u32, 85_u32, 276_u32, 25_u32),
            ("cim", 10, 120, 260, 30),
            ("utmutato", 19, 158, 242, 129),
            ("gombok", 39, 323, 202, 96),
        ];
        let mut kimenet = std::io::stdout();
        let mut hibak = Vec::new();
        for (nev, x, y, szel, mag) in teruletek {
            let pr_resz = image::imageops::crop_imm(&pr_kep, x, y, szel, mag).to_image();
            let py_resz = image::imageops::crop_imm(&py_kep, x, y, szel, mag).to_image();
            let e = kepek_osszevetese(&pr_resz, &py_resz, 64)?;
            let sor = format!(
                "FELULETHUSEG: vorosszem-{nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
                e.eltero_pixel, e.osszes_pixel
            );
            kimenet
                .write_all(sor.as_bytes())
                .map_err(|h| h.to_string())?;
            if e.eltero_arany() >= 0.05 {
                hibak.push(format!(
                    "vorosszem-{nev}: {}/{} ({:.2}%)",
                    e.eltero_pixel,
                    e.osszes_pixel,
                    e.eltero_arany() * 100.0
                ));
            }
        }
        if hibak.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "a felülethűség 5% fölött van: {}",
                hibak.join(", ")
            ))
        }
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn vorosszem_sikeruzenete_a_picarust_nevet_irja() -> Result<(), String> {
    let forras = include_str!("../ui/vorosszem_panel.slint");
    let siker_allapot = forras
        .split_once(
            "if !VorosszemAllapot.alaphelyzet-uzenet && VorosszemAllapot.talalt > 0: Rectangle {",
        )
        .ok_or_else(|| "a talált vörösszemek sikerüzenetének ága hiányzik".to_owned())?
        .1
        .split_once("if VorosszemAllapot.alaphelyzet-uzenet: Text {")
        .ok_or_else(|| "a vörösszem sikerág lezárása hiányzik".to_owned())?
        .0;
    assert!(
        siker_allapot.contains("A PicaRust vörösszem-effektusokat talált a képen"),
        "a sikerüzenet a saját program nevét írja"
    );
    assert!(
        siker_allapot.contains("A PicaRust által esetleg figyelmen kívül hagyott"),
        "a kihagyott vörösszemek mondata is a saját program nevét írja"
    );
    assert!(
        !siker_allapot.contains("PicasaPy"),
        "a sikerüzenetben nincs indokolatlan PicasaPy név"
    );
    Ok(())
}

#[test]
fn vorosszem_sikerallapot_felulethusege_egyezik_a_picasapyvel() -> Result<(), String> {
    let py_ut =
        picasapy_referencia_fajl("picasapy-szerkeszto/picasapy-szerkeszto-vorosszem-talalt.png")?;
    let py_kep = image::open(&py_ut)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("625-vorosszem-talalt")?;
    let album = alap.0.join("album");
    let foto = foto_iras(
        &album.join("kep-0.png"),
        &RgbImage::from_pixel(320, 240, Rgb([70, 110, 160])),
        ImageFormat::Png,
    )?;
    let album_klon = album.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album_klon, &[foto])?;
        modell_nelkul(&p, &album_klon);
        megnyit(&mut p)?;
        p.kattint(221.0, 152.0);
        p.varj("vörösszem sikerállapot", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
                && p.app.global::<VorosszemAllapot>().get_talalt() == 0
        })?;
        p.app.global::<VorosszemAllapot>().set_talalt(1);
        p.kezelo.utem(&p.app);
        p.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(900.0, 560.0),
        });
        let pr_kep = p.rajzol();
        let teruletek = [
            ("fulsav", 3_u32, 85_u32, 276_u32, 25_u32),
            ("cim", 10, 120, 260, 30),
            // a gombokat a PicasaPy képén itt a hisztogram-panel takarja, azokat az alapállapot próbája méri;
            // a sikerüzenetnek ez a két sora nem tartalmaz programnevet, ezért képpontra összevethető
            ("megjegyzes", 10, 336, 260, 32),
        ];
        let mut kimenet = std::io::stdout();
        let mut hibak = Vec::new();
        for (nev, x, y, szel, mag) in teruletek {
            let pr_resz = image::imageops::crop_imm(&pr_kep, x, y, szel, mag).to_image();
            let py_resz = image::imageops::crop_imm(&py_kep, x, y, szel, mag).to_image();
            let e = kepek_osszevetese(&pr_resz, &py_resz, 64)?;
            let sor = format!(
                "FELULETHUSEG: vorosszem-talalt-{nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
                e.eltero_pixel, e.osszes_pixel
            );
            kimenet
                .write_all(sor.as_bytes())
                .map_err(|hiba| hiba.to_string())?;
            if e.eltero_arany() >= 0.05 {
                hibak.push(format!(
                    "vorosszem-talalt-{nev}: {}/{} ({:.2}%)",
                    e.eltero_pixel,
                    e.osszes_pixel,
                    e.eltero_arany() * 100.0
                ));
            }
        }
        if hibak.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "a sikerállapot felülethűsége 5% fölött van: {}",
                hibak.join(", ")
            ))
        }
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn vagott_kepen_huzott_regio_a_felismeresi_helyere_kerul() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("598-vorosszem-vagas")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let foto = vorosszem_foto(&album)?;
    // Vágás a redeye után: a felismerés a teljes képen fut, a húzás a
    // megjelenített (vágott) képről számolódik vissza.
    std::fs::write(
        &ini,
        "[kep-0.png]\nfilters=redeye=1;crop64=1,40004000c000c000;\ncrop=rect64(40004000c000c000)\n",
    )
    .map_err(|h| h.to_string())?;
    let album_klon = album.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album_klon, &[foto])?;
        modell_nelkul(&p, &album_klon);
        megnyit(&mut p)?;
        p.kattint(221.0, 152.0);
        p.varj("vörösszem automatika vágott képen", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
                && p.app.global::<VorosszemAllapot>().get_talalt() == 1
        })?;
        // Húzás a megjelenített kép (0,25,0,25)-(0,75,0,75) részén: ez a
        // felismerési kép (0,375,0,375)-(0,625,0,625) téglalapja.
        p.huz(475.75, 203.0, 804.25, 431.0);
        p.varj("kézi régió vágott képen", |p| {
            p.app.global::<VorosszemAllapot>().get_regiok().row_count() == 1
        })?;
        panel_aljara(&mut p);
        // Az Alkalmaz gomb a keret aljára görgetve a doboz mögött áll (515): a keret
        // a Visszavonás sor helyére tart (#800).
        p.kattint(88.0, 515.0);
        p.varj("alkalmazás mentése vágott képen", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
                && filters_sor(&ini)
                    .map(|s| {
                        s == "filters=redeye=1,60006000a000a000,autofull64();crop64=1,40004000c000c000;"
                    })
                    .unwrap_or(false)
        })?;
        assert_eq!(
            filters_sor(&ini)?,
            "filters=redeye=1,60006000a000a000,autofull64();crop64=1,40004000c000c000;"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn lapozas_kozben_erkezo_eredmeny_elodobodik() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("598-vorosszem-lapozas")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let foto0 = vorosszem_foto(&album)?;
    let foto1 = foto_iras(
        &album.join("kep-1.png"),
        &RgbImage::from_pixel(720, 500, Rgb([70, 110, 160])),
        ImageFormat::Png,
    )?;
    let album_klon = album.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album_klon, &[foto0, foto1])?;
        modell_nelkul(&p, &album_klon);
        megnyit(&mut p)?;
        // A keresés a tesztkapunál megáll, így biztosan lapozás közben érkezik.
        let (feloldas_ki, feloldas_be) = std::sync::mpsc::channel();
        let (elert_ki, elert_be) = std::sync::mpsc::channel();
        if let Some(munkas) = &p.kezelo.szerkeszto_munkas {
            munkas.teszt_vorosszem_kaput_beallit(feloldas_be, elert_ki);
        }
        p.kattint(221.0, 152.0);
        elert_be
            .recv_timeout(Duration::from_secs(5))
            .map_err(|h| format!("a keresés nem ért a tesztkapuhoz: {h}"))?;
        // Lapozás a második képre: az eszköz nyitva marad, a puffer eldobódik.
        p.jobb_nyil();
        assert_eq!(p.app.global::<VorosszemAllapot>().get_talalt(), -1);
        p.varj("lapozott kép betöltve", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && p.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
        })?;
        assert_eq!(
            p.app.global::<VorosszemAllapot>().get_talalt(),
            -1,
            "az előző kép eredménye nem maradhat kint"
        );
        let _ = feloldas_ki.send(());
        // A második képen az új keresés találat nélkül zár: modell híján a
        // tartalék miatt az Alaphelyzet él, mint a PicasaPyban.
        p.varj("vörösszem a második képen", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
                && p.app.global::<VorosszemAllapot>().get_talalt() == 0
        })?;
        assert!(p
            .app
            .global::<VorosszemAllapot>()
            .get_alaphelyzet_elerheto());
        assert_eq!(
            p.app.global::<VorosszemAllapot>().get_regiok().row_count(),
            0
        );
        assert!(!ini.exists(), "az elavult eredmény nem írhat inibe");
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}
