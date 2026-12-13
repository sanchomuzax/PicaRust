//! Az állapotsor a valódi ablakon és `Kezelo`-n (#377): egérkattintás a rácsban, mappaválasztás,
//! szűrés, háttérmunka, kinézet, és az index adatainak útja a háttérszálaktól a sávig. Az elvárt
//! szövegek a futtatott PicasaPy kimenetei (`tests/data/allapotsor_picasapy_meres.rs`): egy
//! kijelölt képnél a `photo_info_text`, minden másnál a `status_text`.

use std::ffi::OsString;
use std::io::Write as _;
use std::path::Path;
use std::sync::atomic::Ordering;

use pr_index::AllapotAdat;

use super::super::allapotsor::tesztek::{MeresSor, PICASAPY_EGY_KEP, PICASAPY_MERES};
use super::super::mappalista_felulet_tesztek::TesztGyorstar;
use super::*;
use crate::felulet_generalt::KeresoAllapot;
use crate::munkasok::{AllapotAdatok, Munka};

const VARAKOZAS: Duration = Duration::from_secs(15);

fn meres(eset: &str) -> Result<&'static MeresSor, String> {
    PICASAPY_MERES
        .iter()
        .find(|sor| sor.eset == eset)
        .ok_or_else(|| format!("nincs ilyen mérés: {eset}"))
}

fn mert(eset: &str) -> Result<&'static str, String> {
    meres(eset).map(|sor| sor.vart)
}

/// Egy kijelölt kép mért sora.
fn mert_egy(eset: &str) -> Result<&'static str, String> {
    PICASAPY_EGY_KEP
        .iter()
        .find(|sor| sor.eset == eset)
        .map(|sor| sor.vart)
        .ok_or_else(|| format!("nincs ilyen egyképes mérés: {eset}"))
}

/// A mérés két mappája képenként úgy, ahogy az index adná.
fn indexadatok() -> Result<AllapotAdatok, String> {
    let mut adatok = AllapotAdatok::new();
    for (eset, mappa) in [("felulet_album", "album"), ("felulet_masodik", "masodik")] {
        for (index, kep) in meres(eset)?.kepek.iter().enumerate() {
            adatok.insert(
                OsString::from(format!("{mappa}/{index}.jpg")),
                AllapotAdat {
                    meret: kep.meret,
                    felveteli_ido: kep.felvetel.map(str::to_owned),
                    fajl_ido: kep.fajlnap.map(|nap| format!("{nap}T12:00:00")),
                    fajl_ido_pozitiv: kep.fajlnap.is_some(),
                    szelesseg: None,
                    magassag: None,
                    felirat: None,
                    cimkek: Vec::new(),
                    tajolas: 1,
                    kulcsszavak: kep.kulcsszavak.map(str::to_owned),
                },
            );
        }
    }
    Ok(adatok)
}

/// A rács minden bélyegképe megérkezik, hogy a várakozás felirata ne takarja a tartalmat.
fn belyegkepek_megjonnek(proba: &Proba) -> Result<(), String> {
    let fotok = proba.kezelo.allapot.borrow().fotok.clone();
    for (id, foto) in fotok.into_iter().enumerate() {
        proba
            .kezelo
            .eredmeny_ki
            .send(Eredmeny::Belyegkep {
                id,
                foto,
                kep: None,
            })
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

/// Két mappa (6 és 2 kép); az index adatai a háttérszálak üzenetén érkeznek.
fn proba() -> Result<Proba, String> {
    let mut proba = Proba::ket_mappas()?;
    proba
        .kezelo
        .eredmeny_ki
        .send(Eredmeny::AllapotAdatok {
            adatok: Some(indexadatok()?),
            kerelmek: 0,
        })
        .map_err(|hiba| hiba.to_string())?;
    belyegkepek_megjonnek(&proba)?;
    proba.kezelo.utem(&proba.app);
    Ok(proba)
}

/// Két ütem a megjelenési küszöb két oldalán: ami addig fut, annak a neve már a sávban áll.
fn ket_utem(proba: &mut Proba, most: Instant) {
    proba.kezelo.allapotsor_utem(&proba.app, most);
    proba
        .kezelo
        .allapotsor_utem(&proba.app, most + Duration::from_millis(300));
}

fn utem_ekkor(proba: &mut Proba, most: Instant) {
    proba.kezelo.allapotsor_utem(&proba.app, most);
}

fn mp(kezdet: Instant, masodperc: u64) -> Instant {
    kezdet + Duration::from_secs(masodperc)
}

fn sav(proba: &Proba) -> String {
    proba.app.get_allapot().to_string()
}

fn esc(proba: &mut Proba) {
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Escape.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Escape.into(),
    });
    proba.kezelo.utem(&proba.app);
}

#[test]
fn egerkattintas_a_racsban_a_sav_koveti_a_kijelolest() -> Result<(), String> {
    let mut proba = proba()?;
    assert_eq!(sav(&proba), mert("felulet_keptar")?);

    proba.kep_kattintas(0, &[])?;
    assert_eq!(proba.kijelolt(), [0]);
    assert_eq!(sav(&proba), mert_egy("felulet_0")?);
    proba.kep_kattintas(2, &[Key::Shift])?;
    assert_eq!(sav(&proba), mert("felulet_0_1_2")?);
    proba.kep_kattintas(1, &[Key::Control])?;
    assert_eq!(proba.kijelolt(), [0, 2]);
    assert_eq!(sav(&proba), mert("felulet_0_2")?);
    proba.kep_kattintas(0, &[])?;
    assert_eq!(sav(&proba), mert_egy("felulet_0")?);

    // Esc után nincs kijelölés: a teljes nézet, nem a kattintott mappa
    esc(&mut proba);
    assert_eq!(proba.kijelolt(), Vec::<usize>::new());
    assert_eq!(sav(&proba), mert("felulet_keptar")?);
    Ok(())
}

#[test]
fn egy_kijelolt_kepnel_a_neve_datuma_es_merete_all_a_savban() -> Result<(), String> {
    let mut proba = proba()?;

    proba.kep_kattintas(4, &[])?;

    assert_eq!(sav(&proba), mert_egy("felulet_4")?);
    Ok(())
}

#[test]
fn kijeloles_nelkul_mappavalasztas_utan_is_a_teljes_nezet_adatai() -> Result<(), String> {
    let mut proba = proba()?;

    for mappa in [1, 0] {
        proba.mappat_valaszt(mappa)?;
        assert_eq!(sav(&proba), mert("felulet_keptar")?, "mappa: {mappa}");
    }
    Ok(())
}

#[test]
fn szures_kozben_kijeloles_nelkul_a_latszo_kepek_adatai() -> Result<(), String> {
    let mut proba = proba()?;
    let t = Instant::now();
    // egyetlen látszó, de ki nem jelölt képnél is az összesítő alak
    for (talalatok, eset) in [
        (vec!["album/0.jpg", "album/2.jpg"], "felulet_0_2"),
        (vec!["album/0.jpg"], "felulet_0"),
    ] {
        let talalatok = talalatok.into_iter().map(PathBuf::from).collect();
        proba.kezelo.allapot.borrow_mut().szurd(Some(talalatok));
        proba.kezelo.allapotsor(&proba.app);
        assert_eq!(sav(&proba), mert(eset)?);
    }

    // a szűrés megszűnését az időzítő is észreveszi
    proba.kezelo.allapot.borrow_mut().szurd(None);
    utem_ekkor(&mut proba, mp(t, 5));
    assert_eq!(sav(&proba), mert("felulet_keptar")?);
    Ok(())
}

#[test]
fn az_erkezo_mappa_a_kovetkezo_utemben_az_osszesitesben_is_benne_van() -> Result<(), String> {
    let mut proba = proba()?;
    let t = Instant::now();
    let fotok = vec![Foto {
        ut: PathBuf::from("harmadik/0.jpg"),
        meret: 1,
        mtime_ns: 0,
    }];

    proba.kezelo.allapot.borrow_mut().hozzaad(
        Mappa {
            ut: PathBuf::from("harmadik"),
            nev: "harmadik".to_string(),
            fotok,
        },
        1,
    );
    utem_ekkor(&mut proba, mp(t, 5));

    assert!(sav(&proba).starts_with("9 kép "), "{}", sav(&proba));
    Ok(())
}

#[test]
fn indexadat_nelkul_a_sav_a_bejaras_meretet_irja_datum_nelkul() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    belyegkepek_megjonnek(&proba)?;
    proba.kezelo.utem(&proba.app);

    proba.kep_kattintas(1, &[])?;
    assert_eq!(sav(&proba), "1.jpg   1 bájt");
    proba.kep_kattintas(2, &[Key::Control])?;
    assert_eq!(sav(&proba), "2 kép   2 bájt a lemezen");
    Ok(())
}

#[test]
fn a_mappak_toltese_a_kuszob_utan_all_a_savban_es_a_vegen_a_tartalom_ter_vissza(
) -> Result<(), String> {
    let mut proba = proba()?;
    let t = mp(Instant::now(), 60);
    proba.kezelo.mappa_sor.push_back(UtemezettMappa::uj(Mappa {
        ut: PathBuf::from("harmadik"),
        nev: "harmadik".to_string(),
        fotok: Vec::new(),
    }));

    utem_ekkor(&mut proba, t);
    assert_eq!(sav(&proba), mert("felulet_keptar")?);
    utem_ekkor(&mut proba, t + Duration::from_millis(300));
    assert_eq!(sav(&proba), "Mappák betöltése");

    // az indulás betöltőszövege megelőzi a munkafeliratot
    proba.kezelo.indulo.kesz = false;
    proba.kezelo.allapotsor(&proba.app);
    assert_eq!(sav(&proba), "Képtár betöltése...");
    proba.kezelo.indulo.kesz = true;

    proba.kezelo.mappa_sor.clear();
    utem_ekkor(&mut proba, t + Duration::from_millis(400));
    assert_eq!(sav(&proba), mert("felulet_keptar")?);
    Ok(())
}

#[test]
fn az_arckereses_felirata_kattintas_utan_harminc_masodpercre_visszahuzodik() -> Result<(), String> {
    let mut proba = proba()?;
    proba.kezelo.arc_szamlalo.osszes.store(5, Ordering::SeqCst);
    ket_utem(&mut proba, Instant::now());
    assert_eq!(sav(&proba), "Arcok keresése");

    proba.kep_kattintas(4, &[])?;
    utem_ekkor(&mut proba, mp(Instant::now(), 1));
    assert_eq!(sav(&proba), mert_egy("felulet_4")?);
    ket_utem(&mut proba, mp(Instant::now(), 31));
    assert_eq!(sav(&proba), "Arcok keresése");

    proba.kezelo.arc_szamlalo.kesz.store(5, Ordering::SeqCst);
    utem_ekkor(&mut proba, mp(Instant::now(), 40));
    assert_eq!(sav(&proba), mert_egy("felulet_4")?);
    Ok(())
}

#[test]
fn a_gorgetes_nelkuli_racsmuvelet_is_felhasznaloi_bevitel() -> Result<(), String> {
    let mut proba = proba()?;
    proba.kezelo.arc_szamlalo.osszes.store(5, Ordering::SeqCst);
    ket_utem(&mut proba, Instant::now());
    assert_eq!(sav(&proba), "Arcok keresése");

    // a kijelölés törlése nem görget, tehát csak maga az esemény jelzi a bevitelt
    proba
        .felulet_ki
        .send(FeluletiEsemeny::KijelolesTorlese)
        .map_err(|hiba| hiba.to_string())?;
    proba.kezelo.utem(&proba.app);
    utem_ekkor(&mut proba, mp(Instant::now(), 1));

    assert_eq!(sav(&proba), mert("felulet_keptar")?);
    Ok(())
}

#[test]
fn a_gorgetes_es_a_keresobeiras_is_felhasznaloi_bevitel() -> Result<(), String> {
    let mut proba = proba()?;
    proba.kezelo.arc_szamlalo.osszes.store(5, Ordering::SeqCst);
    let bevitelek: [fn(&AppWindow); 3] = [
        |app| app.set_gorgetes(-40.0),
        |app| app.set_oldalsav_gorgetes(-20.0),
        |app| app.global::<KeresoAllapot>().set_szoveg("a".into()),
    ];
    let mut t = Instant::now();

    for (sorszam, bevitel) in bevitelek.into_iter().enumerate() {
        t = mp(t, 31);
        ket_utem(&mut proba, t);
        assert_eq!(sav(&proba), "Arcok keresése", "{sorszam}. bevitel előtt");
        bevitel(&proba.app);
        utem_ekkor(&mut proba, mp(t, 1));
        assert_eq!(
            sav(&proba),
            mert("felulet_keptar")?,
            "{sorszam}. bevitel után"
        );
        t = mp(t, 1);
    }
    Ok(())
}

#[test]
fn nyitott_nezonel_az_arckereses_nem_irja_felul_a_savot() -> Result<(), String> {
    let mut proba = proba()?;
    proba.kezelo.arc_szamlalo.osszes.store(5, Ordering::SeqCst);
    let t = Instant::now();

    proba.app.set_nezo_nyitva(true);
    ket_utem(&mut proba, t);
    assert_eq!(sav(&proba), mert("felulet_keptar")?);
    proba.app.set_nezo_nyitva(false);
    ket_utem(&mut proba, mp(t, 1));
    assert_eq!(sav(&proba), "Arcok keresése");
    Ok(())
}

#[test]
fn a_vart_es_a_hatterben_keszulo_belyegkepek_is_a_savban_allnak() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    let t = Instant::now();
    // a rács sorának lekérése kéri a látszó cellák bélyegképeit
    let _ = proba.kezelo.modell.row_data(1);
    ket_utem(&mut proba, t);
    assert_eq!(sav(&proba), "Bélyegképek készítése");

    belyegkepek_megjonnek(&proba)?;
    proba.kezelo.utem(&proba.app);
    utem_ekkor(&mut proba, mp(t, 2));
    assert_eq!(sav(&proba), "8 kép   8 bájt a lemezen");

    let foto = proba
        .kezelo
        .allapot
        .borrow()
        .fotok
        .first()
        .cloned()
        .ok_or("nincs kép")?;
    while proba.kezelo.munkak.kivesz_surgos().is_some() {}
    proba.kezelo.munkak.hatter([Munka {
        id: 0,
        foto,
        mutat: false,
    }]);
    ket_utem(&mut proba, mp(t, 3));
    assert_eq!(sav(&proba), "Bélyegképek készítése");
    let _ = proba.kezelo.munkak.kivesz();
    utem_ekkor(&mut proba, mp(t, 5));
    assert_eq!(sav(&proba), "8 kép   8 bájt a lemezen");
    Ok(())
}

#[test]
fn modosult_mappa_utan_a_hatterszal_valaszaig_a_szinkronizalas_all_a_savban() -> Result<(), String>
{
    let mappa = TesztGyorstar::uj("pr-377-szinkron")?;
    let mut proba = proba()?;
    proba.kezelo.inditsd_a_keresot(&proba.app, &mappa.0);

    proba.kezelo.egy_eredmeny(
        &proba.app,
        Eredmeny::Valtozasok {
            valtozasok: pr_scan::Valtozasok::default(),
            mappak: Vec::new(),
        },
    );
    ket_utem(&mut proba, Instant::now());
    assert_eq!(sav(&proba), "Módosult mappák szinkronizálása");

    loop {
        let eredmeny = proba
            .kezelo
            .be
            .recv_timeout(VARAKOZAS)
            .map_err(|hiba| hiba.to_string())?;
        let valasz = matches!(eredmeny, Eredmeny::AllapotAdatok { .. });
        proba.kezelo.egy_eredmeny(&proba.app, eredmeny);
        if valasz {
            break;
        }
    }
    utem_ekkor(&mut proba, mp(Instant::now(), 5));
    assert_ne!(sav(&proba), "Módosult mappák szinkronizálása");
    Ok(())
}

#[test]
fn a_mappaszam_a_mappalista_fejleceben_all() -> Result<(), String> {
    let proba = Proba::uj(680)?;
    let fejlec = |db: usize| format!("{} ({db})", proba.app.get_mappafejlec());
    assert_eq!(proba.app.get_mappafejlec_kiirt().as_str(), fejlec(1));

    let mappak = ["album", "masodik"].map(|nev| Mappa {
        ut: PathBuf::from(nev),
        nev: nev.to_string(),
        fotok: vec![Foto {
            ut: PathBuf::from(nev).join("0.jpg"),
            meret: 1,
            mtime_ns: 0,
        }],
    });
    proba
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .alkalmaz_mappak(&proba.app, &mappak);

    assert_eq!(proba.app.get_mappafejlec_kiirt().as_str(), fejlec(2));
    Ok(())
}

/// A PicasaPy `TrayInfoBar.qml` háttérszíne.
const SAV_HATTER: (u8, u8, u8) = (0x56, 0x8f, 0xb7);

/// A 105 képpontos tálca tetején ülő 14 soros állapotsor, kirajzolva.
fn savkep(proba: &Proba) -> Vec<Vec<(u8, u8, u8)>> {
    let szelesseg = proba.ablak.size().width as usize;
    let magas = proba.ablak.size().height as usize;
    let mut puffer = vec![slint::Rgb8Pixel::default(); szelesseg * magas];
    proba.ablak.request_redraw();
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szelesseg);
    });
    puffer
        .chunks(szelesseg)
        .skip(magas.saturating_sub(105))
        .take(14)
        .map(|sor| sor.iter().map(|p| (p.r, p.g, p.b)).collect())
        .collect()
}

fn savkep_png(proba: &Proba, cel: &Path) -> Result<(), String> {
    let meret = proba.ablak.size();
    let bajtok = savkep(proba)
        .into_iter()
        .flatten()
        .flat_map(|(r, g, b)| [r, g, b])
        .collect();
    let kep = image::RgbImage::from_raw(meret.width, 14, bajtok)
        .ok_or("az állapotsor-kép puffere hibás méretű")?;
    kep.save(cel).map_err(|hiba| hiba.to_string())
}

/// A PicasaPy állapotsorának két szöveg nélküli, 20 px-es oldalsó sávja.
type SavSorok = Vec<Vec<(u8, u8, u8)>>;

fn png_sorok(forras: &Path) -> Result<SavSorok, String> {
    let forras = image::open(forras)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    if forras.dimensions() != (960, 14) {
        return Err(format!(
            "hibás állapotsorkép-méret: {}x{}",
            forras.width(),
            forras.height()
        ));
    }
    Ok((0..forras.height())
        .map(|y| {
            (0..forras.width())
                .map(|x| {
                    let pixel = forras.get_pixel(x, y);
                    (pixel[0], pixel[1], pixel[2])
                })
                .collect()
        })
        .collect())
}

/// A felirat bal és jobb szélső oszlopa 64-es színeltérésnél.
fn felirat_szelei(kep: &[Vec<(u8, u8, u8)>]) -> Result<(usize, usize), String> {
    let tinta: Vec<usize> = kep
        .iter()
        .flat_map(|sor| {
            sor.iter()
                .enumerate()
                .filter(|(_, &(r, g, b))| {
                    r.abs_diff(SAV_HATTER.0)
                        .max(g.abs_diff(SAV_HATTER.1))
                        .max(b.abs_diff(SAV_HATTER.2))
                        > 64
                })
                .map(|(x, _)| x)
        })
        .collect();
    let bal = tinta.iter().min().ok_or("nincs felirat a sávban")?;
    let jobb = tinta.iter().max().ok_or("nincs felirat a sávban")?;
    Ok((*bal, *jobb))
}

fn picasapy_proba() -> Result<Proba, String> {
    const NEV: &str = "AI > JonasBen_he_sits_on_a_ladder_above_the_clouds_with_a_fishing-ro_0291672e-b6c3-4582-8195-fdadc0a71328.png";
    let mut proba = proba()?;
    let ut = PathBuf::from(NEV);
    if let Some(foto) = proba.kezelo.allapot.borrow_mut().fotok.first_mut() {
        foto.ut.clone_from(&ut);
    } else {
        return Err("a méréshez hiányzik a kijelölt kép".to_string());
    }
    let mut adatok = AllapotAdatok::new();
    adatok.insert(
        ut.into_os_string(),
        AllapotAdat {
            meret: 807 * 1024,
            felveteli_ido: Some("2023-05-10T16:30:05".to_string()),
            fajl_ido: None,
            fajl_ido_pozitiv: false,
            szelesseg: Some(896),
            magassag: Some(1344),
            felirat: None,
            cimkek: Vec::new(),
            tajolas: 1,
            kulcsszavak: None,
        },
    );
    proba.kezelo.egy_eredmeny(
        &proba.app,
        Eredmeny::AllapotAdatok {
            adatok: Some(adatok),
            kerelmek: 0,
        },
    );
    proba.kep_kattintas(0, &[])?;
    Ok(proba)
}

#[test]
fn a_sav_kek_a_felirata_feher_es_kozepre_zart_a_hosszu_szoveg_a_margonal_vagva(
) -> Result<(), String> {
    // egyetlen teszt, mert egy folyamatban egyszer állítható be a megjelenítő
    let proba = proba()?;
    proba.app.set_allapot("12 kép   3 MB a lemezen".into());
    let kep = savkep(&proba);
    for (sor, oszlop) in [(0, 2), (0, 997), (13, 2), (13, 997)] {
        let kapott = kep.get(sor).and_then(|s| s.get(oszlop)).copied();
        assert_eq!(kapott, Some(SAV_HATTER), "({sor}, {oszlop})");
    }
    let (bal, jobb) = felirat_szelei(&kep)?;
    assert!(
        (bal + jobb).abs_diff(1000) <= 8,
        "a felirat nincs középen: {bal}..{jobb}"
    );

    proba.app.set_allapot("W".repeat(300).into());
    let (bal, jobb) = felirat_szelei(&savkep(&proba))?;
    assert!(
        (20..40).contains(&bal) && (960..980).contains(&jobb),
        "a hosszú felirat nem a 20 px-es margónál vágódik: {bal}..{jobb}"
    );
    Ok(())
}

#[test]
fn a_roviditett_sor_a_picasapy_futtatott_ertekeivel_harom_ablakszelessegen() -> Result<(), String> {
    const NYERS: &str = "AI > JonasBen_he_sits_on_a_ladder_above_the_clouds_with_a_fishing-ro_0291672e-b6c3-4582-8195-fdadc0a71328.png   2023. 05. 10. 16:30:05   896x1344 képpont   807 KB";
    let teljes = NYERS;
    let kozepes = "JonasBen_he_sits_on_a_ladder_above_the_clouds_with_a_fishi...1672e-b6c3-4582-8195-fdadc0a71328.png   2023. 05. 10. 16:30:05   896x1344 képpont   807 KB";
    let keskeny = "JonasBen_he_sits_on_a_ladder_ab...195-fdadc0a71328.png   2023. 05. 10. 16:30:05   896x1344 képpont   807 KB";
    let mut proba = picasapy_proba()?;
    let kezdet = Instant::now();
    proba.kezelo.allapotsor_utem(&proba.app, kezdet);
    assert_ne!(sav(&proba), teljes);

    for (lepes, (szelesseg, magassag, vart)) in [
        (1920, 675, teljes),
        (680, 680, keskeny),
        (1920, 685, teljes),
        (960, 675, kozepes),
        (1920, 680, teljes),
    ]
    .into_iter()
    .enumerate()
    {
        proba.ablak.set_size(PhysicalSize::new(szelesseg, magassag));
        proba.kezelo.allapotsor_utem(
            &proba.app,
            kezdet + Duration::from_millis((lepes as u64 + 1) * 100),
        );
        let kep = savkep(&proba);
        assert_eq!(sav(&proba), vart, "ablakszélesség: {szelesseg}");

        if szelesseg == 960 {
            // A Qt és a Slint szöveg-raszterei eltérnek; a mérés ezért a két nem-háttér
            // szélső oszlopot hasonlítja, a platformszórásra ±3 px tűréssel.
            let (bal, jobb) = felirat_szelei(&kep)?;
            let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .nth(2)
                .ok_or("nem található a munkafa gyökere")?;
            let pr_kep = gyoker.join(".tmp/allapotsor-roviditett-960.png");
            let mappa = pr_kep.parent().ok_or("hiányzik a képfájl mappája")?;
            std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
            savkep_png(&proba, &pr_kep)?;
            let kepadat = std::fs::read(&pr_kep).map_err(|hiba| hiba.to_string())?;
            let mut kimenet = std::io::stdout();
            for (sorszam, darab) in kepadat.chunks(2000).enumerate() {
                let hexa: String = darab.iter().map(|bajt| format!("{bajt:02x}")).collect();
                let sor = format!("KIADASKÉP allapotsor-477 {sorszam} {hexa}\n");
                kimenet
                    .write_all(sor.as_bytes())
                    .map_err(|hiba| hiba.to_string())?;
            }
            let py_kep = gyoker.join(".meres/picasapy-infosav/picasapy-960.png");
            let (py_bal, py_jobb) = felirat_szelei(&png_sorok(&py_kep)?)?;
            let pixel_elteres = crate::kepernyokep::png_osszevetese(&pr_kep, &py_kep, 64)?;
            let eltero_szel = [bal.abs_diff(py_bal), jobb.abs_diff(py_jobb)]
                .into_iter()
                .filter(|&elteres| elteres > 3)
                .count();
            let mut kimenet = std::io::stdout();
            writeln!(
                kimenet,
                "FELULETHUSEG: allapotsor-roviditett-960 kuszob=64 eltero={eltero_szel}/2"
            )
            .map_err(|hiba| hiba.to_string())?;
            assert!(
                eltero_szel as f32 / 2.0 < 0.05,
                "a rövidített felirat széle több mint 3 px-cel eltér: PicaRust {bal}..{jobb}, PicasaPy {py_bal}..{py_jobb}"
            );
            writeln!(
                kimenet,
                "FELULETHUSEG_FELIRATSZEL: picasapy={py_bal}..{py_jobb} picarust={bal}..{jobb} px_elteres={}/{}",
                bal.abs_diff(py_bal).max(jobb.abs_diff(py_jobb)),
                2
            )
            .map_err(|hiba| hiba.to_string())?;
            writeln!(
                kimenet,
                "FELULETHUSEG_PIXELES: allapotsor-roviditett-960 kuszob=64 eltero={}/{}",
                pixel_elteres.eltero_pixel, pixel_elteres.osszes_pixel
            )
            .map_err(|hiba| hiba.to_string())?;

            proba.app.set_allapot(NYERS.into());
            let (regi_bal, regi_jobb) = felirat_szelei(&savkep(&proba))?;
            let regi_elteto = [regi_bal.abs_diff(py_bal), regi_jobb.abs_diff(py_jobb)]
                .into_iter()
                .filter(|&elteres| elteres > 3)
                .count();
            writeln!(
                kimenet,
                "FELULETHUSEG_RONTAS: ketvegu-vagas picasapy={py_bal}..{py_jobb} regi={regi_bal}..{regi_jobb} eltero={regi_elteto}/2"
            )
            .map_err(|hiba| hiba.to_string())?;
            assert_eq!(regi_elteto, 2, "a régi kétvégű vágás nem bukott a feliratmérésen");
            proba.app.set_allapot(vart.into());
        }
    }
    Ok(())
}

/// A fájl a megadott tartalommal és a Unix-korszakhoz mért módosítási idővel.
fn fajlt_ir(ut: &Path, meret: usize, masodperc: u64) -> Result<(), String> {
    std::fs::write(ut, vec![0_u8; meret]).map_err(|hiba| hiba.to_string())?;
    let ido = std::time::UNIX_EPOCH + Duration::from_secs(masodperc);
    std::fs::File::options()
        .write(true)
        .open(ut)
        .and_then(|fajl| fajl.set_times(std::fs::FileTimes::new().set_modified(ido)))
        .map_err(|hiba| hiba.to_string())
}

fn varj_savra(kezelo: &mut Kezelo, app: &AppWindow, vart: &str) -> Result<(), String> {
    let veg = Instant::now() + VARAKOZAS;
    while app.get_allapot().as_str() != vart {
        let eredmeny = kezelo
            .be
            .recv_timeout(veg.saturating_duration_since(Instant::now()))
            .map_err(|hiba| {
                format!(
                    "a sáv szövege nem {vart:?}, hanem {:?}: {hiba}",
                    app.get_allapot()
                )
            })?;
        kezelo.egy_eredmeny(app, eredmeny);
        kezelo.kepernyokep_utem(app);
    }
    Ok(())
}

#[test]
fn az_index_adatai_indulaskor_es_mappavaltozasnal_is_a_hatterbol_erkeznek() -> Result<(), String> {
    let mappa = TesztGyorstar::uj("pr-377-index")?;
    let keptar = mappa.0.join("keptar");
    let gyorstar = mappa.0.join("gyorstar");
    let album = keptar.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    // 2025-03-15 és 2025-03-20, délben (UTC)
    fajlt_ir(&album.join("a.jpg"), 2048, 1_742_040_000)?;
    let (_, app) = probaablak()?;
    let mut kezelo = Kezelo::teszt_uj(
        &app,
        keptar.clone(),
        gyorstar.clone(),
        RendszerMappak::default(),
        Vec::new(),
    );
    kezelo.inditsd_a_keresot(&app, &gyorstar);
    munkasok::indit_indulo_beolvasas_nezetre(
        keptar.clone(),
        gyorstar.clone(),
        gyorstar.join("arcok.tsv"),
        kezelo.eredmeny_kuldo().clone(),
    );
    kezelo.varj_indulora(&app, VARAKOZAS)?;
    kezelo.allapotsor(&app);
    assert_eq!(
        app.get_allapot().as_str(),
        "1 kép     2025. március 15., szombat      2 KB/lemez"
    );

    // a mappafigyelő üzenete egy új képről: az index a kereső szálán frissül
    let regi = pr_scan::fa_beolvas(&keptar);
    fajlt_ir(&album.join("b.jpg"), 4096, 1_742_472_000)?;
    let uj = pr_scan::fa_beolvas(&keptar);
    kezelo.egy_eredmeny(
        &app,
        Eredmeny::Valtozasok {
            valtozasok: pr_scan::kulonbseg(&regi, &uj),
            mappak: uj,
        },
    );

    varj_savra(&mut kezelo, &app, mert("felulet_masodik")?)
}
