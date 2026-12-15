//! A kép helyi menüjének mérete és kiemelése a PicasaPy-hoz képest (#490). A képösszevetés
//! (maszkolt és nyers eltérés, kiadáskép) a #395 mérőtesztjében van
//! (`megnyitas_ezzel_kep_meres_tesztek.rs`); itt a két mért tulajdonság külön, pontosan áll.

use slint::{ComponentHandle, Model, ModelRc, PhysicalSize, VecModel};

use super::super::probapad::{MAGAS, SZELES};
use super::pad::{feliratok, Eredmeny, Tarsitas};
use crate::{MenuAllapot, MenuPanel, MenuTetel};

/// A futó PicasaPy gyökérmenüje 280 képpont széles (a `PicasaMenu.qml` a rejtett tételeket is
/// beleméri: a legszélesebb az "Eltávolítás az Emberek albumból").
const PICASAPY_MENU_SZELESSEG: f32 = 280.0;
/// A geometriai tűrés képpontban (a Slint a szöveg szélességét egész, a Qt tört képpontra méri).
const TURES: f32 = 3.0;
/// A PicasaPy almenüjének kiemelt (aktuális) sora.
const PICASAPY_KIEMELES: [u8; 3] = [0x30, 0x8c, 0xc6];
const MAGASSAGOK: [u32; 3] = [MAGAS as u32 - 5, MAGAS as u32, MAGAS as u32 + 5];

fn tarsitas_magassaggal(t: &Tarsitas, magassag: u32) {
    t.proba
        .app
        .window()
        .set_size(PhysicalSize::new(SZELES as u32, magassag));
}

fn panel_beallit(
    t: &Tarsitas,
    panel: i32,
    tetelek: Vec<MenuTetel>,
    meres_tetelek: Vec<MenuTetel>,
) -> Result<(), String> {
    let allapot = t.proba.app.global::<MenuAllapot>();
    let mut panelek: Vec<MenuPanel> = allapot.get_panelek().iter().collect();
    let panel = usize::try_from(panel).map_err(|hiba| hiba.to_string())?;
    let Some(cel) = panelek.get_mut(panel) else {
        return Err(format!("hiányzó menüpanel: {panel}"));
    };
    *cel = MenuPanel {
        tetelek: ModelRc::new(VecModel::from(tetelek)),
        meres_tetelek: ModelRc::new(VecModel::from(meres_tetelek)),
    };
    allapot.set_panelek(ModelRc::new(VecModel::from(panelek)));
    Ok(())
}

#[test]
fn a_rejtett_tetel_szelesege_beleszamit_a_kep_helyi_menujebe() -> Eredmeny {
    let forras = include_str!("../ui/menusor.slint");
    let meres_sor = forras
        .split("component MenuMeresSor inherits Rectangle {")
        .nth(1)
        .and_then(|resz| resz.split("component MenuLenyilo").next())
        .ok_or("hiányzik a rejtett tételek mérőrétege")?;
    assert!(
        meres_sor.contains("opacity: 0.0;"),
        "a mérőréteg nem láthatatlan"
    );
    assert!(
        !meres_sor.contains("TouchArea"),
        "a mérőréteg nem foghat egéreseményt"
    );
    let lenyilo = forras
        .split("export component MenuLenyilo inherits Rectangle {")
        .nth(1)
        .ok_or("hiányzik a lenyíló menü")?;
    assert!(
        lenyilo.contains("height: min(lista.preferred-height + 2px, root.max-magassag);"),
        "a menü magassága a látható sorlistából számolódjon"
    );

    let t = Tarsitas::uj("rejtett-szelesseg")?;
    for magassag in MAGASSAGOK {
        t.proba.app.global::<MenuAllapot>().invoke_zarj();
        t.proba.rajz();
        t.proba.app.set_aktiv_album("".into());
        tarsitas_magassaggal(&t, magassag);
        t.jobb_kattint(1);
        t.szinkron()?;

        let gyoker = t.gyokerpanel();
        let elso = gyoker.first().ok_or("üres a kép helyi menüje")?;
        let kulso_szelesseg = elso.szelesseg + 2.0;

        assert!(
            (kulso_szelesseg - PICASAPY_MENU_SZELESSEG).abs() <= TURES,
            "a menü szélessége a PicasaPy {PICASAPY_MENU_SZELESSEG} px értékétől legfeljebb \
             {TURES} px-t térhet el {magassag} px ablaknál: {kulso_szelesseg}"
        );

        let helyi = t.proba.app.global::<crate::HelyiMenuAllapot>();
        let panelek = t.proba.app.global::<MenuAllapot>().get_panelek();
        let gyoker_modell = panelek
            .row_data(helyi.get_panel() as usize)
            .ok_or("hiányzik a kép helyi menüjének modellje")?;
        let meresi_feliratok: Vec<String> = gyoker_modell
            .meres_tetelek
            .iter()
            .map(|tetel| tetel.felirat.to_string())
            .collect();
        assert!(
            meresi_feliratok.contains(&"Eltávolítás az Emberek albumból".to_string()),
            "a rejtett tétel mérési modellje hiányzik: {meresi_feliratok:?}"
        );
        assert!(
            !feliratok(&gyoker).contains(&"Eltávolítás az Emberek albumból"),
            "a rejtett sort ne tegye a látható menüsorok közé"
        );
        let lathato_almenuk = gyoker_modell
            .tetelek
            .iter()
            .filter(|tetel| tetel.almenu >= 0)
            .count();
        assert_eq!(
            panelek.row_count(),
            lathato_almenuk + 1,
            "a rejtett almenük ne építsenek elérhetetlen paneleket"
        );

        let tarsitas_panel = t.almenu()?;
        assert_eq!(
            t.proba.app.global::<MenuAllapot>().get_al1(),
            tarsitas_panel,
            "a rejtett mérőréteg elnyelte a Társítás sorra küldött kattintást"
        );
        assert_eq!(
            feliratok(&t.panel(tarsitas_panel)),
            super::pad::ALMENU_HAROMMAL
        );

        t.proba.app.global::<MenuAllapot>().invoke_zarj();
        t.proba.app.set_aktiv_album("alb-490".into());
        t.jobb_kattint(1);
        t.szinkron()?;
        let album_gyoker = t.gyokerpanel();
        let album_sor = album_gyoker.first().ok_or("üres az album képmenüje")?;
        let album_szelesseg = album_sor.szelesseg + 2.0;
        assert!(
            (album_szelesseg - PICASAPY_MENU_SZELESSEG).abs() <= TURES,
            "album-nézetben a menü szélessége {album_szelesseg} px {magassag} px ablaknál, \
             elvárt: {PICASAPY_MENU_SZELESSEG} ± {TURES} px"
        );
        let album_helyi = t.proba.app.global::<crate::HelyiMenuAllapot>();
        let album_panelek = t.proba.app.global::<MenuAllapot>().get_panelek();
        let album_modell = album_panelek
            .row_data(album_helyi.get_panel() as usize)
            .ok_or("hiányzik az album képmenüjének modellje")?;
        assert!(album_modell
            .meres_tetelek
            .iter()
            .any(|tetel| tetel.felirat == "Eltávolítás az Emberek albumból"));
        assert!(!feliratok(&album_gyoker).contains(&"Eltávolítás az Emberek albumból"));

        let panel = album_helyi.get_panel();
        let lathato = MenuTetel {
            felirat: "A látható sor szélesebb a rejtett mérési mintánál".into(),
            ..MenuTetel::default()
        };
        let rejtett = MenuTetel {
            felirat: "Rejtett mérési minta".into(),
            ..MenuTetel::default()
        };
        panel_beallit(&t, panel, vec![lathato.clone()], Vec::new())?;
        let meres_nelkul = t.proba.rajz();
        panel_beallit(&t, panel, vec![lathato], vec![rejtett])?;
        let meressel = t.proba.rajz();
        assert_eq!(
            meressel, meres_nelkul,
            "a rejtett mérőréteg látható vagy megnöveli a menü magasságát {magassag} px ablaknál"
        );

        let hosszu = MenuTetel {
            felirat: "Félkövér, hosszú mérési tétel a szélesség összevetéséhez".into(),
            gyorsbillentyu: "Ctrl+Shift+Alt+Super+F12".into(),
            felkover: true,
            ..MenuTetel::default()
        };
        panel_beallit(&t, panel, vec![hosszu.clone()], Vec::new())?;
        t.proba.rajz();
        let lathato_szelesseg = t
            .gyokerpanel()
            .first()
            .ok_or("nem rajzolódott ki a félkövér látható sor")?
            .szelesseg;
        let rovid = MenuTetel {
            felirat: "Rövid".into(),
            ..MenuTetel::default()
        };
        panel_beallit(&t, panel, vec![rovid], vec![hosszu])?;
        t.proba.rajz();
        let mert_szelesseg = t
            .gyokerpanel()
            .first()
            .ok_or("nem rajzolódott ki a rövid látható sor")?
            .szelesseg;
        assert_eq!(
            mert_szelesseg, lathato_szelesseg,
            "a rejtett félkövér sor gyorsbillentyűje keskenyebb mérést ad {magassag} px ablaknál"
        );
    }
    Ok(())
}

#[test]
fn a_tarsitas_almenu_a_picasapyhoz_igazitva_a_menu_mellett_nyilik() -> Eredmeny {
    let t = Tarsitas::uj("almenu-x")?;
    for magassag in MAGASSAGOK {
        t.proba.app.global::<MenuAllapot>().invoke_zarj();
        t.proba.rajz();
        tarsitas_magassaggal(&t, magassag);
        let sorok = t.almenut_nyit_helyen(480.0, 306.0)?;
        let gyoker = t.gyokerpanel();
        let menualja = gyoker.first().ok_or("üres a kép helyi menüje")?;
        let almenualja = sorok.first().ok_or("üres a Társítás almenü")?;
        let elteres = (almenualja.x - menualja.x) - (PICASAPY_MENU_SZELESSEG - 2.0);

        assert!(
            elteres.abs() <= TURES,
            "a Társítás almenü a PicasaPy 278 px-es eltolásától legfeljebb {TURES} px-re \
             nyílhat {magassag} px ablaknál: gyökér={}, almenü={}, eltérés={elteres}",
            menualja.x,
            almenualja.x
        );
        let elso = sorok.first().ok_or("üres a Társítás almenü")?;
        let masodik = sorok
            .get(1)
            .ok_or("a Társítás almenüben nincs második sor")?;
        let ellenoriz = |sor: &super::super::probapad::Rajzolt, vart: [u8; 3]| -> Eredmeny {
            // A sor jobb oldali, szöveg nélküli közepét mérjük: távol a panel sarkától,
            // a felirattól és az almenünyíltól.
            for y in 12..16 {
                for x in 180..184 {
                    let pixel = t.pixel(sor.x + x as f32, sor.y + y as f32)?;
                    assert_eq!(pixel, vart, "pixel: ({x}, {y}), sor: {}", sor.felirat);
                }
            }
            Ok(())
        };

        ellenoriz(elso, PICASAPY_KIEMELES)?;
        t.proba
            .mutat(masodik.x + 12.0, masodik.y + masodik.magassag / 2.0);
        t.proba.rajz();
        ellenoriz(elso, [0xff, 0xff, 0xff])?;
        ellenoriz(masodik, PICASAPY_KIEMELES)?;
    }
    Ok(())
}

#[test]
fn a_tarsitas_programfrissites_a_mar_nyitott_almenut_modositja() -> Eredmeny {
    let t = Tarsitas::uj("program-frissites")?;
    t.jobb_kattint(1);
    t.szinkron()?;
    let panel = t.almenu()?;
    let programok = [
        crate::megnyitas_ezzel::Program {
            azonosito: "sajat-nezo.desktop".into(),
            nev: "Saját néző".into(),
            exec: "sajat-nezo %f".into(),
        },
        crate::megnyitas_ezzel::Program {
            azonosito: "kepjavito.desktop".into(),
            nev: "Képjavító".into(),
            exec: "kepjavito %f".into(),
        },
    ];
    crate::helyimenu_felulet::tarsitas_programok(&t.proba.app, &programok);
    t.proba.rajz();

    let sorok = t.panel(panel);
    assert_eq!(
        feliratok(&sorok),
        ["Saját néző", "Képjavító", "", "Társítás..."],
        "a háttérből érkező programlista nem frissítette a nyitott almenüt"
    );
    Ok(())
}
