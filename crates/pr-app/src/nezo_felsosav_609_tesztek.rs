//! A képnéző felső navigációs sávjának PicasaPy-mérése (#609).

use super::*;
use crate::tipusok::Mappa;
use pr_thumbs::belyegkep::Pixelek;
use slint::Model;
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
const ABLAKOK: [(u32, u32); 3] = [(800, 295), (1000, 410), (1280, 550)];
const MAGASSAGOK: [u32; 3] = [675, 680, 685];

fn referencia(szel: u32) -> Result<RgbImage, String> {
    let ut = crate::kepernyokep::picasapy_referencia_fajl(&format!(
        "picasapy-nezo-felsosav-609/picasapy-{szel}.png"
    ))?;
    image::open(ut)
        .map_err(|hiba| hiba.to_string())
        .map(|kep| kep.into_rgb8())
}

struct FelsosavProba {
    proba: Proba,
    _alap: crate::kepernyokep::racs_tesztek::TesztMappa,
    fotok: Vec<Foto>,
}

fn nagy_vermu_proba(
    proba: impl FnOnce() -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(proba)
        .map_err(|hiba| hiba.to_string())?
        .join()
        .map_err(|_| "a képnéző felső sáv próbája pánikolt".to_owned())?
}

impl FelsosavProba {
    fn uj(nev: &str) -> Result<Self, String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
        let keptar = alap.0.join("keptar");
        let gyorstar = alap.0.join("gyorstar");
        crate::kepernyokep::racs_tesztek::keptar_ir(&keptar, &gyorstar)?;
        let album = keptar.join("2024-nyar");
        let fotok: Vec<Foto> = (0..5)
            .map(|sorszam| {
                let ut = album.join(format!("kep-{sorszam}.jpg"));
                let meret = std::fs::metadata(&ut)
                    .map_err(|hiba| format!("{}: {hiba}", ut.display()))?
                    .len();
                Ok(Foto {
                    ut,
                    meret,
                    mtime_ns: 0,
                })
            })
            .collect::<Result<_, String>>()?;
        let mut proba = Proba::uj(&album, &fotok)?;
        let _ = proba.rajzol();
        let racs_szel = 1000.0 - 278.0;
        let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0);
        proba.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
        proba.varj("a képnéző megnyitása", |proba| {
            proba.app.get_nezo_nyitva() && proba.kezelo.allapot.borrow().nezett == Some(0)
        })?;
        proba.varj("a nézett kép szerkesztési állapota", |proba| {
            proba.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        Ok(Self {
            proba,
            _alap: alap,
            fotok,
        })
    }

    fn cella_idk(&self) -> Vec<i32> {
        let cellak = self.proba.app.get_nezo_filmszalag();
        (0..cellak.row_count())
            .filter_map(|i| cellak.row_data(i).map(|cella| cella.id))
            .collect()
    }

    fn kovetkezo(&mut self, vart: usize) -> Result<(), String> {
        self.proba.kattint(767.0, 52.0);
        self.proba
            .varj("a következő látható kép megnyitása", |proba| {
                proba.kezelo.allapot.borrow().nezett == Some(vart)
            })
    }

    fn idofuttatas(&mut self, idotartam: std::time::Duration) {
        let hatarido = std::time::Instant::now() + idotartam;
        while std::time::Instant::now() < hatarido {
            slint::platform::update_timers_and_animations();
            self.proba.kezelo.utem(&self.proba.app);
            let _ = self.proba.rajzol();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

fn belyegkep_eredmeny(pad: &FelsosavProba, id: usize) -> Eredmeny {
    Eredmeny::Belyegkep {
        id,
        foto: pad.fotok[id].clone(),
        kep: Some(Pixelek {
            szel: 8,
            mag: 8,
            rgb: [90, 130, 170].repeat(64),
        }),
        szerkesztett: false,
    }
}

fn sugo_felulet_pixel_db(proba: &mut Proba) -> usize {
    let kep = proba.rajzol();
    kep.enumerate_pixels()
        .filter(|(x, y, pixel)| *x < kep.width() && *y < 36 && **pixel == Rgb([244, 241, 229]))
        .count()
}

fn nyil_ikon_pixel_db(kep: &RgbImage, x: u32, y: u32) -> usize {
    (y + 8..y + 23)
        .flat_map(|py| (x + 8..x + 22).map(move |px| (px, py)))
        .filter(|&(px, py)| {
            kep.get_pixel(px, py)
                .0
                .iter()
                .all(|csatorna| (70..=130).contains(csatorna))
        })
        .count()
}

fn sotet_pixel_db(kep: &RgbImage) -> usize {
    kep.pixels()
        .filter(|pixel| pixel.0.iter().all(|csatorna| *csatorna < 160))
        .count()
}

fn felsosav_proba(alap: crate::kepernyokep::racs_tesztek::TesztMappa) -> Result<(), String> {
    let keptar = alap.0.join("keptar");
    let gyorstar = alap.0.join("gyorstar");
    crate::kepernyokep::racs_tesztek::keptar_ir(&keptar, &gyorstar)?;
    let album = keptar.join("2024-nyar");
    let fotok: Vec<Foto> = (0..5)
        .map(|sorszam| {
            let ut = album.join(format!("kep-{sorszam}.jpg"));
            let meret = std::fs::metadata(&ut)
                .map_err(|hiba| format!("{}: {hiba}", ut.display()))?
                .len();
            Ok(Foto {
                ut,
                meret,
                mtime_ns: 0,
            })
        })
        .collect::<Result<_, String>>()?;

    let mut proba = Proba::uj(&album, &fotok)?;
    munkasok::indit_belyegkep_szalak(
        1,
        &proba.kezelo.munkak,
        proba.kezelo.eredmeny_kuldo(),
        &gyorstar,
    );
    let _ = proba.rajzol();
    let racs_szel = 1000.0 - 278.0;
    let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0);
    proba.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
    if !proba.app.get_nezo_nyitva() {
        return Err("a rács dupla kattintása nem nyitotta meg a képnézőt".to_owned());
    }
    proba.varj("az első kép betöltése", |proba| {
        proba.kezelo.allapot.borrow().nezett == Some(0)
            && proba.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    proba.varj("a filmszalag szomszédos bélyegképei", |proba| {
        let cellak = proba.app.get_nezo_filmszalag();
        cellak.row_count() == 7
            && (0..cellak.row_count()).all(|i| {
                cellak
                    .row_data(i)
                    .is_some_and(|cella| cella.id < 0 || cella.van)
            })
    })?;

    let mut hibak = Vec::new();
    let mut kimenet = std::io::stdout();
    for (szel, x) in ABLAKOK {
        let py = referencia(szel)?;
        for magassag in MAGASSAGOK {
            proba.ablak.set_size(PhysicalSize::new(szel, magassag));
            let pr = proba.rajzol();
            let pr_sav = image::imageops::crop_imm(&pr, x, 36, 497, 31).to_image();
            let py_sav = image::imageops::crop_imm(&py, x, 36, 497, 31).to_image();
            let elteres = kepek_osszevetese(&pr_sav, &py_sav, 64)?;
            let sor = format!(
                "FELULETHUSEG: nezo-felsosav-{szel}-{magassag} terulet={x},36,497x31 kuszob=64 eltero={}/{}\n",
                elteres.eltero_pixel, elteres.osszes_pixel
            );
            kimenet
                .write_all(sor.as_bytes())
                .map_err(|hiba| hiba.to_string())?;
            if elteres.eltero_arany() >= 0.05 {
                hibak.push(format!(
                    "{szel}x{magassag}: {}/{} ({:.2}%)",
                    elteres.eltero_pixel,
                    elteres.osszes_pixel,
                    elteres.eltero_arany() * 100.0
                ));
            }
            if szel == 1000 && magassag == 680 {
                for (nev, terulet) in [
                    ("lejatszas", (410, 37, 83, 29)),
                    ("nezet-egy", (807, 47, 10, 9)),
                    ("nezet-ab", (839, 47, 22, 9)),
                    ("nezet-aa", (877, 47, 22, 9)),
                ] {
                    let (x, y, resz_szel, resz_mag) = terulet;
                    let py_resz =
                        image::imageops::crop_imm(&py, x, y, resz_szel, resz_mag).to_image();
                    let pr_resz =
                        image::imageops::crop_imm(&pr, x, y, resz_szel, resz_mag).to_image();
                    let elteres = kepek_osszevetese(&pr_resz, &py_resz, 64)?;
                    kimenet
                        .write_all(
                            format!(
                                "FELULETHUSEG: nezo-felsosav-{nev} terulet={x},{y},{resz_szel}x{resz_mag} kuszob=64 eltero={}/{}\n",
                                elteres.eltero_pixel, elteres.osszes_pixel
                            )
                            .as_bytes(),
                        )
                        .map_err(|hiba| hiba.to_string())?;
                    if nev.starts_with("nezet-") && sotet_pixel_db(&pr_resz) == 0 {
                        hibak.push(format!("{nev}: a betűjel nem rajzolódik ki"));
                    }
                    let mut rontott = pr.clone();
                    for py in y..y + resz_mag {
                        for px in x..x + resz_szel {
                            rontott.put_pixel(px, py, Rgb([226, 226, 226]));
                        }
                    }
                    let rontott_resz =
                        image::imageops::crop_imm(&rontott, x, y, resz_szel, resz_mag).to_image();
                    let rontas = kepek_osszevetese(&rontott_resz, &py_resz, 64)?;
                    kimenet
                        .write_all(
                            format!(
                                "FELULETHUSEG-RONTAS: nezo-felsosav-{nev} kuszob=64 eltero={}/{}\n",
                                rontas.eltero_pixel, rontas.osszes_pixel
                            )
                            .as_bytes(),
                        )
                        .map_err(|hiba| hiba.to_string())?;
                    if rontas.eltero_arany() < 0.05 {
                        hibak.push(format!(
                            "a {nev} elem eltüntetése nem piros 64-es küszöbbel: {}/{}",
                            rontas.eltero_pixel, rontas.osszes_pixel
                        ));
                    }
                }
                let ab = image::imageops::crop_imm(&pr, 839, 47, 22, 9).to_image();
                let aa = image::imageops::crop_imm(&pr, 877, 47, 22, 9).to_image();
                if kepek_osszevetese(&ab, &aa, 64)?.eltero_pixel == 0 {
                    hibak.push("az AB és az AA jelölés nem különböztethető meg".to_owned());
                }

                for (nev, terulet) in [
                    ("elozo", (498, 36, 30, 31)),
                    ("kovetkezo", (752, 36, 30, 31)),
                ] {
                    let (x, y, resz_szel, resz_mag) = terulet;
                    let py_resz =
                        image::imageops::crop_imm(&py, x, y, resz_szel, resz_mag).to_image();
                    let pr_resz =
                        image::imageops::crop_imm(&pr, x, y, resz_szel, resz_mag).to_image();
                    let elteres = kepek_osszevetese(&pr_resz, &py_resz, 64)?;
                    kimenet
                        .write_all(
                            format!(
                                "FELULETHUSEG: nezo-felsosav-{nev} terulet={x},{y},{resz_szel}x{resz_mag} kuszob=64 eltero={}/{}\n",
                                elteres.eltero_pixel, elteres.osszes_pixel
                            )
                            .as_bytes(),
                        )
                        .map_err(|hiba| hiba.to_string())?;
                    if elteres.eltero_arany() >= 0.05 {
                        hibak.push(format!(
                            "{nev}: {}/{} ({:.2}%)",
                            elteres.eltero_pixel,
                            elteres.osszes_pixel,
                            elteres.eltero_arany() * 100.0
                        ));
                    }

                    if nev == "kovetkezo" {
                        let ikon = (x + 8, y + 8, 14, 15);
                        let (ikon_x, ikon_y, ikon_szel, ikon_mag) = ikon;
                        let py_ikon =
                            image::imageops::crop_imm(&py, ikon_x, ikon_y, ikon_szel, ikon_mag)
                                .to_image();
                        let mut rontott = pr.clone();
                        for py in ikon_y..ikon_y + ikon_mag {
                            for px in ikon_x..ikon_x + ikon_szel {
                                rontott.put_pixel(px, py, Rgb([226, 226, 226]));
                            }
                        }
                        let rontott_ikon = image::imageops::crop_imm(
                            &rontott, ikon_x, ikon_y, ikon_szel, ikon_mag,
                        )
                        .to_image();
                        let rontas = kepek_osszevetese(&rontott_ikon, &py_ikon, 64)?;
                        kimenet
                            .write_all(
                                format!(
                                    "FELULETHUSEG-RONTAS: nezo-felsosav-{nev} terulet={ikon_x},{ikon_y},{ikon_szel}x{ikon_mag} kuszob=64 eltero={}/{}\n",
                                    rontas.eltero_pixel, rontas.osszes_pixel
                                )
                                .as_bytes(),
                            )
                            .map_err(|hiba| hiba.to_string())?;
                        if rontas.eltero_arany() < 0.05 {
                            hibak.push(format!(
                                "a {nev} elem eltüntetése nem piros: {}/{}",
                                rontas.eltero_pixel, rontas.osszes_pixel
                            ));
                        }
                    }
                    if nev == "kovetkezo" && nyil_ikon_pixel_db(&pr, x, y) < 48 {
                        hibak.push(format!(
                            "a {nev} nyíl rajza nem éri el a PicasaPy sötét képpontjainak számát: {}",
                            nyil_ikon_pixel_db(&pr, x, y)
                        ));
                    }
                }
            }
        }
    }
    proba.ablak.set_size(PhysicalSize::new(1000, 680));
    proba.kattint(767.0, 52.0);
    proba.varj("a korábbi nyíl engedélyezése", |proba| {
        proba.kezelo.allapot.borrow().nezett == Some(1)
    })?;
    let py = referencia(1000)?;
    let elozo_pr = image::imageops::crop_imm(&proba.rajzol(), 498, 36, 30, 31).to_image();
    let kovetkezo_py = image::imageops::crop_imm(&py, 752, 36, 30, 31).to_image();
    let elozo_py = image::imageops::flip_horizontal(&kovetkezo_py);
    let elozo_elteres = kepek_osszevetese(&elozo_pr, &elozo_py, 64)?;
    kimenet
        .write_all(
            format!(
                "FELULETHUSEG: nezo-felsosav-elozo-engedelyezett terulet=498,36,30x31 kuszob=64 eltero={}/{}\n",
                elozo_elteres.eltero_pixel, elozo_elteres.osszes_pixel
            )
            .as_bytes(),
        )
        .map_err(|hiba| hiba.to_string())?;
    if elozo_elteres.eltero_arany() >= 0.05 {
        hibak.push(format!(
            "engedélyezett előző nyíl: {}/{} ({:.2}%)",
            elozo_elteres.eltero_pixel,
            elozo_elteres.osszes_pixel,
            elozo_elteres.eltero_arany() * 100.0
        ));
    }
    let ikon_x = 506;
    let ikon_y = 44;
    let py_ikon = image::imageops::crop_imm(&elozo_py, 8, 8, 14, 15).to_image();
    let mut rontott = proba.rajzol();
    for y in ikon_y..ikon_y + 15 {
        for x in ikon_x..ikon_x + 14 {
            rontott.put_pixel(x, y, Rgb([226, 226, 226]));
        }
    }
    let rontott_ikon = image::imageops::crop_imm(&rontott, ikon_x, ikon_y, 14, 15).to_image();
    let rontas = kepek_osszevetese(&rontott_ikon, &py_ikon, 64)?;
    kimenet
        .write_all(
            format!(
                "FELULETHUSEG-RONTAS: nezo-felsosav-elozo terulet={ikon_x},{ikon_y},14x15 kuszob=64 eltero={}/{}\n",
                rontas.eltero_pixel, rontas.osszes_pixel
            )
            .as_bytes(),
        )
        .map_err(|hiba| hiba.to_string())?;
    if rontas.eltero_arany() < 0.05 {
        hibak.push(format!(
            "az engedélyezett előző nyíl eltüntetése nem piros: {}/{}",
            rontas.eltero_pixel, rontas.osszes_pixel
        ));
    }
    proba.kattint(513.0, 52.0);
    proba.varj("visszalépés az első képhez", |proba| {
        proba.kezelo.allapot.borrow().nezett == Some(0)
    })?;
    if hibak.is_empty() {
        proba.ablak.set_size(PhysicalSize::new(1000, 680));
        let _ = proba.rajzol();
        proba.kattint(513.0, 52.0);
        if proba.kezelo.allapot.borrow().nezett != Some(0) {
            return Err("a letiltott előző nyíl elmozdította az első képet".to_owned());
        }
        proba.kattint(767.0, 52.0);
        proba.varj("a következő nyíl lapozása", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(1)
        })?;
        proba.kattint(609.0, 52.0);
        proba.varj("a bélyegképről megnyitott kép", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(0)
        })?;
        proba.kattint(767.0, 52.0);
        proba.varj("a Lejátszás előtt kiválasztott kép", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(1)
        })?;
        for id in 2..=4 {
            proba.kattint(767.0, 52.0);
            proba.varj("a következő kép megnyitása", |proba| {
                proba.kezelo.allapot.borrow().nezett == Some(id)
            })?;
        }
        proba.kattint(767.0, 52.0);
        if proba.kezelo.allapot.borrow().nezett != Some(4) {
            return Err("a letiltott következő nyíl elmozdította az utolsó képet".to_owned());
        }
        proba.kattint(451.0, 52.0);
        proba.varj("a diavetítés a nézett képtől indul", |proba| {
            let dia = proba.app.global::<crate::DiavetitesAllapot>();
            dia.get_nyitva() && dia.get_aktualis_index() == 4
        })?;
        proba
            .app
            .global::<crate::DiavetitesAllapot>()
            .invoke_kilepes();
        Ok(())
    } else {
        Err(format!(
            "a felső sáv eltérése meghaladja az 5%-ot: {}",
            hibak.join(", ")
        ))
    }
}

#[test]
fn tdd609_a_nezo_felsosavja_a_picasapy_kepehez_egyezik() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("609-felsosav")?;
    nagy_vermu_proba(move || felsosav_proba(alap))
}

#[test]
fn a_filmszalag_a_lathato_fotoket_mutatja_es_mappahataron_megall() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-lathato")?;
        {
            let mut allapot = pad.proba.kezelo.allapot.borrow_mut();
            allapot.rejtettek_beallit([pad.fotok[1].ut.clone()].into_iter().collect());
            allapot.rejtettek_latszanak(true);
        }
        pad.proba
            .app
            .global::<crate::felulet_generalt::RejtettJelszoAllapot>()
            .set_rejtettek_latszanak(true);
        pad.proba
            .app
            .invoke_nezet_menu_valasztva("menuViewHidden".into());
        pad.proba.kezelo.utem(&pad.proba.app);
        assert!(
            !pad.cella_idk().contains(&1),
            "a Nézet menü Rejtett képek kapcsolójának bekapcsolása után a rejtett kép ne legyen a sáv cellája",
        );
        let masik_album = pad._alap.0.join("keptar").join("masik-mappa");
        let masik_ut = masik_album.join("kep-0.jpg");
        let masik_foto = foto_iras(
            &masik_ut,
            &RgbImage::from_pixel(12, 8, Rgb([80, 120, 160])),
            ImageFormat::Jpeg,
        )?;
        pad.proba.kezelo.allapot.borrow_mut().hozzaad(
            Mappa {
                ut: masik_album,
                nev: "masik-mappa".to_owned(),
                fotok: vec![masik_foto],
            },
            1,
        );
        crate::felulet::nezo_felulet::filmszalag_frissites(
            &pad.proba.app,
            &pad.proba.kezelo.allapot,
        );
        let idk = pad.cella_idk();
        assert_eq!(idk.len(), 7);
        assert!(!idk.contains(&1), "a rejtett kép ne legyen a sáv cellája");
        assert_eq!(idk[4], 2, "a rejtett képet a következő látható kövesse");

        // A rejtett kép korábbi helyén álló látható bélyegképről a látható kép nyíljon meg.
        pad.proba.kattint(671.0, 52.0);
        pad.proba.varj("a rejtett utáni látható kép", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(2)
        })?;
        pad.kovetkezo(3)?;
        pad.kovetkezo(4)?;
        let idk = pad.cella_idk();
        assert_eq!(idk[3], 4);
        assert_eq!(idk[4], -1, "a következő mappa képe ne kerüljön a sávba");
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezo_szomszed(1), None);

        // A gomb állapotát a visszahívás figyelésével külön ellenőrizzük: a mappahatár miatti
        // eseménytiltás akkor is látható, ha a Rust-lapozó maga is megállna a határon.
        let lapozasi_kiserletek = Rc::new(Cell::new(0));
        let kiserletek = Rc::clone(&lapozasi_kiserletek);
        pad.proba.app.on_nezo_lapozas(move |_| {
            kiserletek.set(kiserletek.get() + 1);
        });
        pad.proba.kattint(767.0, 52.0);
        assert_eq!(lapozasi_kiserletek.get(), 0, "a mappaszéli nyíl letiltott");
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(4));
        Ok(())
    })
}

#[test]
fn az_aktualis_belyegkepre_kattintas_megtartja_a_szerkesztest() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-aktualis")?;
        let nagy_kep_sorszam = pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam();
        {
            let mut szerkeszto = pad.proba.kezelo.szerkeszto.borrow_mut();
            *szerkeszto = Szerkeszto::betolt(0, "enhance=1;".to_owned());
            szerkeszto.set_aktiv_eszkoz("retouch");
            pad.proba
                .app
                .set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
        }
        assert!(pad.proba.app.get_szerkeszto_allapot().visszavonhato);
        pad.proba.kattint(640.0, 52.0);
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam(),
            nagy_kep_sorszam
        );
        let allapot = pad.proba.app.get_szerkeszto_allapot();
        assert!(allapot.visszavonhato, "a visszavonási lánc maradjon meg");
        assert_eq!(
            allapot.aktiv_eszkoz.as_str(),
            "retouch",
            "az aktív eszköz maradjon nyitva"
        );
        Ok(())
    })
}

#[test]
fn vetites_utan_a_megallt_kep_kerul_a_filmszalag_kozepere() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-vetites")?;
        pad.proba.kattint(451.0, 52.0);
        let dia = pad.proba.app.global::<crate::DiavetitesAllapot>();
        assert!(dia.get_nyitva());
        dia.invoke_kovetkezo();
        assert_eq!(dia.get_aktualis_index(), 1);
        dia.invoke_kilepes();
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(1));
        assert_eq!(
            pad.cella_idk()[3],
            1,
            "a filmszalag kövesse a vetítés végén álló képet"
        );
        Ok(())
    })
}

#[test]
fn torles_utan_a_filmszalag_uj_azonositoi_nyiljanak_meg() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-torles")?;
        pad.kovetkezo(1)?;
        pad.kovetkezo(2)?;
        let mut mappak = pad.proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
        mappak[0].fotok.remove(0);
        pad.proba.kezelo.valtozasok_erkeztek(
            &pad.proba.app,
            pr_scan::Valtozasok::default(),
            mappak,
        );
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(1));
        assert_eq!(
            pad.cella_idk()[3],
            1,
            "a középső cella az új azonosítót használja"
        );
        assert_eq!(
            pad.cella_idk()[2],
            0,
            "a szomszédcellában a megmaradt előző kép áll"
        );
        pad.proba.kattint(609.0, 52.0);
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(0));
        Ok(())
    })
}

#[test]
fn a_lenyomva_tartott_nyil_ismetelten_lapoz() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-ismetles")?;
        let pont = slint::LogicalPosition::new(767.0, 52.0);
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerMoved { position: pont });
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerPressed {
                position: pont,
                button: slint::platform::PointerEventButton::Left,
            });
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            Some(1),
            "lenyomáskor a nyíl azonnal lapozzon",
        );
        pad.idofuttatas(std::time::Duration::from_millis(250));
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            Some(1),
            "a nyíl első ismétléséig 300 ms teljen el",
        );
        let ismetles_hatarideje = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while pad.proba.kezelo.allapot.borrow().nezett.unwrap_or(0) < 3
            && std::time::Instant::now() < ismetles_hatarideje
        {
            pad.idofuttatas(std::time::Duration::from_millis(50));
        }
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerReleased {
                position: pont,
                button: slint::platform::PointerEventButton::Left,
            });
        pad.proba.kezelo.utem(&pad.proba.app);
        let felengedeskori = pad.proba.kezelo.allapot.borrow().nezett;
        let cella_idk = pad.cella_idk();
        pad.idofuttatas(std::time::Duration::from_millis(250));
        assert!(
            felengedeskori.unwrap_or(0) >= 3,
            "lenyomva tartás alatt a nyíl legalább három képet lépjen, érték: {felengedeskori:?}, cellák: {cella_idk:?}",
        );
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            felengedeskori,
            "felengedés után a nyíl ismétlése álljon meg",
        );

        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerMoved { position: pont });
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerPressed {
                position: pont,
                button: slint::platform::PointerEventButton::Left,
            });
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            Some(4),
            "a következő lenyomás érje el a mappa utolsó képét",
        );
        pad.idofuttatas(std::time::Duration::from_millis(450));
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            Some(4),
            "a nyíl ismétlése a mappahatáron álljon meg",
        );
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerReleased {
                position: pont,
                button: slint::platform::PointerEventButton::Left,
            });
        Ok(())
    })
}

#[test]
fn csak_a_filmszalag_helyen_allo_belyegkep_eredmenye_epiti_ujra_a_sort() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-belyegkep")?;
        let kezdeti = pad.proba.app.get_nezo_filmszalag();
        pad.proba
            .kezelo
            .eredmeny_kuldo()
            .send(belyegkep_eredmeny(&pad, 4))
            .map_err(|hiba| hiba.to_string())?;
        pad.proba.kezelo.utem(&pad.proba.app);
        let kulso = pad.proba.app.get_nezo_filmszalag();
        assert_eq!(
            kezdeti, kulso,
            "a cellán kívüli bélyegkép ne cserélje le a sormodellt"
        );

        pad.proba
            .kezelo
            .eredmeny_kuldo()
            .send(belyegkep_eredmeny(&pad, 0))
            .map_err(|hiba| hiba.to_string())?;
        pad.proba.kezelo.utem(&pad.proba.app);
        let cellan_beluli = pad.proba.app.get_nezo_filmszalag();
        assert_ne!(
            kulso, cellan_beluli,
            "a hét cella egyikének bélyegképe frissüljön"
        );
        Ok(())
    })
}

#[test]
fn a_felsosav_szuk_ablakban_sem_csuszik_a_vissza_gombra() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-szuk")?;
        let foto = pad.fotok[0].clone();
        pad.proba.kezelo.allapot.borrow_mut().kep_erkezett(
            0,
            &foto,
            Some(Pixelek {
                szel: 8,
                mag: 8,
                rgb: [220, 30, 40].repeat(64),
            }),
        );
        crate::felulet::nezo_felulet::filmszalag_frissites(
            &pad.proba.app,
            &pad.proba.kezelo.allapot,
        );
        pad.proba.ablak.set_size(PhysicalSize::new(400, 680));
        let kep = pad.proba.rajzol();
        assert_eq!(
            *kep.get_pixel(130, 52),
            Rgb([226, 226, 226]),
            "a 12 px-es rés maradjon a Vissza gomb után",
        );
        Ok(())
    })
}

#[test]
fn a_lejatszas_nyilak_es_nezetgombok_feletti_sugo_megjelenik() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-sugok")?;
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerMoved {
                position: slint::LogicalPosition::new(513.0, 52.0),
            });
        pad.idofuttatas(std::time::Duration::from_millis(650));
        assert_eq!(
            sugo_felulet_pixel_db(&mut pad.proba),
            0,
            "a letiltott előző nyíl fölött nem jelenhet meg súgó",
        );

        for (x, y) in [(451.0, 52.0), (767.0, 52.0), (812.0, 60.0)] {
            pad.proba
                .app
                .window()
                .dispatch_event(slint::platform::WindowEvent::PointerMoved {
                    position: slint::LogicalPosition::new(x, y),
                });
            pad.proba
                .varj(&format!("a felső sáv súgója ({x},{y})"), |proba| {
                    sugo_felulet_pixel_db(proba) > 0
                })?;
        }
        for (x, y) in [(513.0, 52.0), (850.0, 60.0), (888.0, 60.0)] {
            pad.proba
                .app
                .window()
                .dispatch_event(slint::platform::WindowEvent::PointerMoved {
                    position: slint::LogicalPosition::new(x, y),
                });
            pad.idofuttatas(std::time::Duration::from_millis(650));
            assert_eq!(
                sugo_felulet_pixel_db(&mut pad.proba),
                0,
                "tiltott eszköz fölött ne jelenjen meg súgó: {x},{y}",
            );
        }
        Ok(())
    })
}

#[path = "nezo_felsosav_609_javitas_tesztek.rs"]
mod javitas;
