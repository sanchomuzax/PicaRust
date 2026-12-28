//! A színindex-sáv felületi tesztjei (#455): valódi billentyű, valódi egérkattintás, valódi index és
//! a besorolás valódi háttérmunkása; a besorolás lassúságát kapus besoroló adja. A sáv helyét,
//! szövegét, tördelését és időzítését a PicasaPy offscreen futtatásával mértük
//! (`tests/szinindex_sav_picasapy.py`).

use std::io::Write;

use pr_index::{Index, KepSor};

use super::*;
use crate::munkasok::szinindex::tesztek::Kapu;
use crate::HibasavAllapot;

/// A PicasaPy sávgombjainak mért közepe (1000x680-as ablak, a gombok 66x29 és 65x29 képpontosak).
const LEALLITAS: (f32, f32) = (707.0, 103.5);
const BEZARAS: (f32, f32) = (784.5, 103.5);
/// A PicasaPy sávjának mért helye és mérete: `x, y, szélesség, magasság`.
const SAV: (u32, u32, u32, u32) = (174, 72, 651, 63);
const FELULET_KUSZOB: u8 = 64;

/// A PicasaPy `colorIndexNoticeText` magyar szövege.
fn mondat(kesz: u64, osszes: u64) -> String {
    format!(
        "A színkeresés adatai még készülnek: {osszes} fényképből eddig {kesz} van feldolgozva. \
         A még fel nem dolgozott képek most nem jelenhetnek meg a találatok között, de amint a \
         feldolgozás elkészül, a lista magától kiegészül."
    )
}

fn piros_ha_aszin(ut: &Path) -> Option<Vec<String>> {
    let aszinben = ut.parent().is_some_and(|mappa| mappa.ends_with("aszin"));
    Some(if aszinben {
        vec!["red".to_string()]
    } else {
        Vec::new()
    })
}

fn p_nevek(sorszamok: std::ops::Range<usize>) -> Vec<String> {
    sorszamok.map(|i| format!("p-{i:02}.png")).collect()
}

fn mint(nevek: &[String]) -> Vec<&str> {
    nevek.iter().map(String::as_str).collect()
}

/// A mintaképtár 5 fényképe mellé 60 képet tesz az útvonal szerint elsőként álló `aszin`
/// mappába: ezek az első kötegek. A besoroló ezeket tartja pirosnak.
fn szinproba(nev: &str, megallasok: &[usize]) -> Result<(Proba, Kapu), String> {
    let tovabbi: Vec<String> = p_nevek(0..60)
        .iter()
        .map(|kep| format!("aszin/{kep}"))
        .collect();
    let proba = Proba::uj_tovabbi(nev, &mint(&tovabbi))?;
    let (kapu, besorolo) = Kapu::uj(megallasok, piros_ha_aszin);
    proba.kezelo.szin_besorolo_teszthez(besorolo);
    Ok((proba, kapu))
}

fn szinkeresest_ir(p: &mut Proba) {
    p.kattint(MEZO);
    p.gepel("color:red");
}

fn sav(p: &Proba) -> String {
    let sorok = p.app.global::<HibasavAllapot>().get_szinindex_sorok();
    (0..sorok.row_count())
        .filter_map(|i| sorok.row_data(i))
        .collect::<Vec<_>>()
        .join(" ")
}

fn aktiv(p: &Proba) -> bool {
    p.app.global::<HibasavAllapot>().get_szinindex_aktiv()
}

fn fut(p: &Proba) -> bool {
    p.kezelo.kereses.borrow().szinindex_fut()
}

fn index_ut(p: &Proba) -> PathBuf {
    p._mappa.0.join("gyorstar").join(munkasok::INDEX_FAJL)
}

fn haladas(p: &Proba) -> Result<(u64, u64), String> {
    let index_ut = index_ut(p);
    let _sor = crate::index_sor::sorra_var(&index_ut);
    Index::megnyit(&index_ut)
        .and_then(|mut index| index.szinindex_haladas())
        .map_err(|h| h.to_string())
}

/// Egy eseményhurok-ütem.
fn utem(p: &mut Proba) {
    p.kezelo.utem(&p.app);
    slint::platform::update_timers_and_animations();
    std::thread::sleep(Duration::from_millis(5));
}

fn var_amig(p: &mut Proba, mit: &str, feltetel: impl Fn(&Proba) -> bool) -> Result<(), String> {
    let veg = Instant::now() + VARAKOZAS;
    while !feltetel(p) {
        if Instant::now() > veg {
            return Err(format!(
                "nem teljesült: {mit}; sáv: {:?}, futás: {}, állapotsor: {:?}",
                sav(p),
                fut(p),
                p.app.get_allapot()
            ));
        }
        utem(p);
    }
    Ok(())
}

/// A munkást a felület indítja az eseményhurok ütemeiben: a kapura várva is ütemezni kell.
fn var_megallasra(p: &mut Proba, kapu: &Kapu) -> Result<(), String> {
    let veg = Instant::now() + VARAKOZAS;
    while !kapu.megallt_e() {
        if Instant::now() > veg {
            return Err(format!(
                "a besorolás nem jutott el a megállásig; sáv: {:?}, futás: {}",
                sav(p),
                fut(p)
            ));
        }
        utem(p);
    }
    Ok(())
}

fn pihen(p: &mut Proba, meddig: Instant) {
    while Instant::now() < meddig {
        utem(p);
    }
}

#[test]
fn a_leallitas_valodi_kattintasra_koteghataron_all_meg_a_mentett_talalatok_maradnak(
) -> Result<(), String> {
    let (mut p, kapu) = szinproba("szin-leallitas", &[1])?;
    szinkeresest_ir(&mut p);
    var_megallasra(&mut p, &kapu)?;
    var_amig(&mut p, "a sáv a PicasaPy mondatával", |p| {
        sav(p) == mondat(0, 65)
    })?;
    assert!(aktiv(&p), "a Leállítás gomb a futás alatt látszik");
    var_amig(&mut p, "az alsó sáv mutatja a futást", |p| {
        p.app.get_allapot().contains("Háttérmunka folyamatban")
    })?;

    // a besorolás közben a szöveges keresés és az indexsor sem áll
    p.esc();
    p.gepel("kutya");
    p.var(&["kutya.png"])?;
    let (kesz_ki, kesz_be) = std::sync::mpsc::channel();
    let index_ut = index_ut(&p);
    std::thread::spawn(move || {
        let _sor = crate::index_sor::sorra_var(&index_ut);
        let _ = kesz_ki.send(());
    });
    assert!(
        kesz_be.recv_timeout(Duration::from_secs(5)).is_ok(),
        "a besorolás a közös indexsort fogva tartja"
    );
    p.esc();
    p.gepel("color:red");
    // a sáv a szöveges keresés alatt is megmaradt; az új színkeresés válasza még úton van, és a
    // Leállítás után sem hozhatja vissza
    assert_eq!(sav(&p), mondat(0, 65));

    p.kattint(LEALLITAS);
    assert_eq!(sav(&p), "", "a kattintott Leállítás eltünteti a sávot");
    assert!(!aktiv(&p));
    kapu.tovabb()?;
    var_amig(&mut p, "a futás vége", |p| !fut(p))?;

    assert_eq!(kapu.hivasok(), 25, "a megkezdett köteg végigfut");
    assert_eq!(haladas(&p)?, (25, 65), "a besorolt képek megmaradnak");
    p.var(&mint(&p_nevek(0..25)))?;
    // a végi frissítés nem indít újat (a PicasaPy-é igen, ott a Leállítás hatástalan)
    pihen(&mut p, Instant::now() + Duration::from_millis(500));
    assert!(!fut(&p));
    assert_eq!(sav(&p), "");
    assert_eq!(kapu.hivasok(), 25);

    // a következő saját keresés onnan folytatja
    p.esc();
    p.gepel("color:red");
    var_amig(&mut p, "a folytatás vége", |p| {
        !fut(p) && haladas(p) == Ok((65, 65))
    })?;
    assert_eq!(kapu.hivasok(), 65);
    p.var(&mint(&p_nevek(0..60)))?;
    Ok(())
}

#[test]
fn a_koteg_vege_elott_beirt_uj_kereses_a_leallas_utan_folytatja() -> Result<(), String> {
    let (mut p, kapu) = szinproba("szin-folytatas", &[1])?;
    szinkeresest_ir(&mut p);
    var_megallasra(&mut p, &kapu)?;
    var_amig(&mut p, "a sáv", |p| sav(p) == mondat(0, 65))?;

    p.kattint(LEALLITAS);
    p.esc();
    p.gepel("color:red");
    var_amig(&mut p, "a sáv az új keresésre visszajön", |p| {
        sav(p) == mondat(0, 65) && aktiv(p)
    })?;
    kapu.tovabb()?;
    var_amig(&mut p, "a folytatás vége", |p| {
        !fut(p) && haladas(p) == Ok((65, 65))
    })?;
    assert_eq!(kapu.hivasok(), 65);
    p.var(&mint(&p_nevek(0..60)))
}

#[test]
fn a_sav_szamai_elnek_es_a_vegen_a_talalatok_maguktol_kiegeszulnek() -> Result<(), String> {
    let (mut p, kapu) = szinproba("szin-haladas", &[26])?;
    szinkeresest_ir(&mut p);
    var_megallasra(&mut p, &kapu)?;

    var_amig(&mut p, "az első köteg száma a sávon", |p| {
        sav(p) == mondat(25, 65)
    })?;
    p.var(&[])?;
    kapu.tovabb()?;
    var_amig(&mut p, "a futás vége", |p| !fut(p))?;

    // a végén a Leállítás gomb eltűnik, a szöveg még olvasható (PicasaPy)
    var_amig(&mut p, "a záró szám", |p| sav(p) == mondat(65, 65))?;
    assert!(!aktiv(&p));
    p.var(&mint(&p_nevek(0..60)))?;
    Ok(())
}

#[test]
fn a_mar_besorolt_kepek_talalatai_azonnal_latszanak() -> Result<(), String> {
    let (mut p, kapu) = szinproba("szin-meglevo", &[1])?;
    {
        let index_ut = index_ut(&p);
        let _sor = crate::index_sor::sorra_var(&index_ut);
        let mut index = Index::megnyit(&index_ut).map_err(|h| h.to_string())?;
        let kesz: Vec<(KepSor, Vec<String>)> = index
            .szinindex_jeloltek()
            .map_err(|h| h.to_string())?
            .into_iter()
            .filter(|kep| kep.ut.ends_with("p-07.png") || kep.ut.ends_with("p-33.png"))
            .map(|kep| (kep, vec!["red".to_string()]))
            .collect();
        index
            .szintokeneket_tarol(&kesz)
            .map_err(|h| h.to_string())?;
    }

    szinkeresest_ir(&mut p);
    var_megallasra(&mut p, &kapu)?;

    p.var(&["p-07.png", "p-33.png"])?;
    var_amig(&mut p, "a sáv a már besoroltakkal", |p| {
        sav(p) == mondat(2, 65)
    })?;
    kapu.tovabb()?;
    var_amig(&mut p, "a futás vége", |p| !fut(p))?;
    p.var(&mint(&p_nevek(0..60)))?;
    Ok(())
}

#[test]
fn a_bezaras_utan_a_haladas_nem_hozza_vissza_a_savot() -> Result<(), String> {
    let (mut p, kapu) = szinproba("szin-bezaras", &[1, 26])?;
    szinkeresest_ir(&mut p);
    var_megallasra(&mut p, &kapu)?;
    var_amig(&mut p, "a sáv", |p| sav(p) == mondat(0, 65))?;

    p.kattint(BEZARAS);
    assert_eq!(sav(&p), "");
    kapu.tovabb()?;
    var_megallasra(&mut p, &kapu)?;
    pihen(&mut p, Instant::now() + Duration::from_millis(300));
    assert_eq!(sav(&p), "", "a haladásjelzés nem támasztja fel");
    assert!(fut(&p), "a Bezárás nem állítja le a besorolást");

    kapu.tovabb()?;
    var_amig(&mut p, "a futás vége", |p| !fut(p))?;
    assert_eq!(sav(&p), "");
    assert_eq!(haladas(&p)?, (65, 65));
    Ok(())
}

#[test]
fn a_sav_nyolc_masodperc_utan_eltunik_es_a_haladas_nem_inditja_ujra_az_idozitot(
) -> Result<(), String> {
    for nev in ["szin-idozito-1", "szin-idozito-2", "szin-idozito-3"] {
        // egy szálon a Slint felülete csak egyszer indítható, ezért minden kör saját szálon fut
        let kor = std::thread::spawn(move || idozito_proba(nev));
        if kor.join().map_err(|_| format!("a kör elbukott: {nev}"))?? {
            return Ok(());
        }
    }
    Err("a gép mindhárom körben nyolc másodpercnél tovább késett".into())
}

/// A sáv időzítőjének egy köre. Hamis, ha a terhelt gép a mérési pontot a nyolc másodperc utánra
/// csúsztatta: ilyenkor az üres sáv nem hiba, a kört meg kell ismételni.
fn idozito_proba(nev: &str) -> Result<bool, String> {
    const HATAR: Duration = Duration::from_secs(8);
    let (mut p, kapu) = szinproba(nev, &[26, 51])?;
    let legkorabban = Instant::now();
    szinkeresest_ir(&mut p);
    var_megallasra(&mut p, &kapu)?;
    var_amig(&mut p, "a sáv", |p| {
        sav(p) == mondat(25, 65) || legkorabban.elapsed() >= HATAR
    })?;
    if sav(&p) != mondat(25, 65) {
        kapu.tovabb()?;
        var_megallasra(&mut p, &kapu)?;
        kapu.tovabb()?;
        var_amig(&mut p, "a futás vége", |p| !fut(p))?;
        return Ok(false);
    }

    // az időzítő a két mérés között indult: a „még látszik” a korábbitól, az „eltűnt” a későbbitől számol
    let legkesobb = Instant::now();
    pihen(&mut p, legkorabban + Duration::from_secs(5));
    let otnel = sav(&p);
    if otnel != mondat(25, 65) && legkorabban.elapsed() >= HATAR {
        kapu.tovabb()?;
        var_megallasra(&mut p, &kapu)?;
        kapu.tovabb()?;
        var_amig(&mut p, "a futás vége", |p| !fut(p))?;
        return Ok(false);
    }
    assert_eq!(otnel, mondat(25, 65), "öt másodpercnél még látszik");
    kapu.tovabb()?;
    var_megallasra(&mut p, &kapu)?;
    var_amig(&mut p, "a friss szám", |p| {
        sav(p) == mondat(50, 65) || (sav(p).is_empty() && legkorabban.elapsed() >= HATAR)
    })?;
    if sav(&p) != mondat(50, 65) {
        kapu.tovabb()?;
        var_amig(&mut p, "a futás vége", |p| !fut(p))?;
        return Ok(false);
    }

    // a PicasaPy időzítője a sáv első megjelenésétől számol, a szövegfrissítés nem indítja újra
    pihen(&mut p, legkesobb + Duration::from_millis(8_500));
    assert_eq!(sav(&p), "");
    assert!(fut(&p));
    kapu.tovabb()?;
    var_amig(&mut p, "a futás vége", |p| !fut(p))?;
    assert_eq!(sav(&p), "");
    Ok(true)
}

#[test]
fn a_sav_sorai_a_picasapy_qt_tordelese_szerint_esnek() {
    // a PicasaPy betűjével és 480 px-es dobozával a Qt által mért sorok eleje
    for (kesz, osszes, masodik, harmadik) in [
        (0, 65, "nem dolgozott", "feldolgozás elkészül"),
        (25, 65, "fel nem dolgozott", "feldolgozás elkészül"),
        (111, 222, "fel nem dolgozott", "feldolgozás elkészül"),
        (1111, 2222, "még fel nem", "a feldolgozás elkészül"),
        (11111, 222_222, "A még fel", "amint a feldolgozás"),
        (111_111, 222_222, "feldolgozva. A még", "között, de amint"),
    ] {
        let sorok = super::super::szinindex::szinindex_sorok(kesz, osszes);
        assert_eq!(sorok.len(), 3, "{kesz}/{osszes}");
        assert_eq!(sorok.join(" "), mondat(kesz, osszes));
        assert!(sorok[1].starts_with(masodik), "{kesz}/{osszes}: {sorok:?}");
        assert!(sorok[2].starts_with(harmadik), "{kesz}/{osszes}: {sorok:?}");
    }
}

#[test]
fn a_sav_kepe_megfelel_a_picasapy_savjanak() -> Result<(), String> {
    let meres = crate::kepernyokep::picasapy_referencia_mappa(
        "picasapy-szinindex",
        "szinindex_sav_picasapy.py",
        None,
    )?;
    let referencia = crate::kepernyokep::referencia_mappabol(
        &meres,
        "picasapy-szinindex",
        "picasapy-sav.png",
        "szinindex_sav_picasapy.py",
    )?;
    let (mut p, kapu) = szinproba("szin-kep", &[1])?;
    szinkeresest_ir(&mut p);
    var_megallasra(&mut p, &kapu)?;
    var_amig(&mut p, "a sáv", |p| sav(p) == mondat(0, 65))?;

    let pixelek = rajz(&p.ablak);
    let szeles = p.ablak.size().width as usize;
    let (bal, fent, szel, mag) = SAV;
    let kivagas = image::RgbImage::from_fn(szel, mag, |x, y| {
        let pont = pixelek[(fent + y) as usize * szeles + (bal + x) as usize];
        image::Rgb([pont.r, pont.g, pont.b])
    });
    let kimenet = p._mappa.0.join("picarust-sav.png");
    kivagas.save(&kimenet).map_err(|h| h.to_string())?;
    let elteres = crate::kepernyokep::png_osszevetese(&kimenet, &referencia, FELULET_KUSZOB)?;
    let sor = format!(
        "FELULETHUSEG: szinindex-sav kuszob={} eltero={}/{}\n",
        FELULET_KUSZOB, elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|h| h.to_string())?;
    kapu.tovabb()?;
    assert!(elteres.eltero_arany() <= 0.05, "{sor}");
    Ok(())
}

/// Régebbi index: a színtokenek megvannak, az átlagos színek még nem. A keresés teljes, ezért a
/// pótlás sáv nélkül fut, és a besorolót nem hívja újra (#935).
#[test]
fn az_atlagos_szinek_potlasa_sav_nelkul_fut() -> Result<(), String> {
    let (mut p, kapu) = szinproba("szin-potlas", &[])?;
    let index_ut = index_ut(&p);
    let potlando = |index_ut: &Path| {
        let _sor = crate::index_sor::sorra_var(index_ut);
        Index::megnyit(index_ut)
            .and_then(|mut index| index.atlagos_szin_jeloltek())
            .map(|kepek| kepek.len())
            .map_err(|h| h.to_string())
    };
    {
        let _sor = crate::index_sor::sorra_var(&index_ut);
        let mut index = Index::megnyit(&index_ut).map_err(|h| h.to_string())?;
        let mind: Vec<(KepSor, Vec<String>)> = index
            .szinindex_jeloltek()
            .map_err(|h| h.to_string())?
            .into_iter()
            .map(|kep| (kep, vec!["red".to_string()]))
            .collect();
        index
            .szintokeneket_tarol(&mind)
            .map_err(|h| h.to_string())?;
    }
    assert_eq!(potlando(&index_ut)?, 65);

    szinkeresest_ir(&mut p);
    var_amig(&mut p, "a pótlás elindul", fut)?;
    var_amig(&mut p, "a pótlás sáv nélkül végigfut", |p| {
        assert_eq!(sav(p), "");
        assert!(!aktiv(p));
        !fut(p)
    })?;
    assert_eq!(potlando(&index_ut)?, 0, "minden kép átlagos színe megvan");
    assert_eq!(kapu.hivasok(), 0);
    Ok(())
}
