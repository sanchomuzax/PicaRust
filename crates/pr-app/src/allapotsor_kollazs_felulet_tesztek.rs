//! Az állapotsor kollázs-várakozó szövege és a néző rövid alakja a valódi ablakon (#501): a
//! szövegek elsőbbsége, és a kollázs-várakozó sáv képe a futtatott PicasaPy-képpel összevetve.

use std::io::Write as _;

use super::super::allapotsor::tesztek::{PICASAPY_KOLLAZS_VARAKOZAS, PICASAPY_NEZO_ROVID};
use super::allapotsor_felulet::{
    indexadatok, mert, mert_egy, mp, png_sorok, proba, sav, savkep, utem_ekkor, SavSorok,
};
use super::allapotsor_rovidites_felulet::{felirat_doboz, felirat_elteres, felirat_ink_elteres};
use super::*;

/// A PicasaPy ablaka alatt álló 105 képpontos tálca magassága, ennek tetején ül az állapotsor.
const TALCA_MAGASSAG: usize = 105;

/// Az 5%-os felülethűségi korlát (64-es csatornaküszöbön, 3x3-as környezettel mérve).
const KORLAT: f64 = 0.05;

/// A néző rövid alakjának mért sora.
fn mert_nezo_rovid(eset: &str) -> Result<&'static str, String> {
    PICASAPY_NEZO_ROVID
        .iter()
        .find(|sor| sor.eset == eset)
        .map(|sor| sor.vart)
        .ok_or_else(|| format!("nincs ilyen rövid néző-mérés: {eset}"))
}

#[test]
fn kollazs_keszules_kozben_a_sav_a_varakozo_szoveget_mutatja_es_megelozi_a_tobbi_szoveget(
) -> Result<(), String> {
    let mut proba = proba()?;
    let t = mp(Instant::now(), 60);

    proba.kep_kattintas(0, &[])?;
    assert_eq!(sav(&proba), mert_egy("felulet_0")?);

    proba.app.set_kollazs_keszul(true);
    utem_ekkor(&mut proba, t);
    assert_eq!(sav(&proba), PICASAPY_KOLLAZS_VARAKOZAS);

    // nyitott nézőben (rövid alakkal is) a kollázs-várakozás elsőbbséget élvez
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 0));
    proba.app.set_nezo_rovid_allapot(true);
    utem_ekkor(&mut proba, t + Duration::from_millis(100));
    assert_eq!(sav(&proba), PICASAPY_KOLLAZS_VARAKOZAS);

    // a háttérmunka (TrayInfoBar `munkaSzoveg`) megelőzi a kollázst, utána visszaáll
    proba.kezelo.mappa_sor.push_back(UtemezettMappa::uj(Mappa {
        ut: PathBuf::from("harmadik"),
        nev: "harmadik".to_string(),
        fotok: Vec::new(),
    }));
    utem_ekkor(&mut proba, t + Duration::from_millis(200));
    utem_ekkor(&mut proba, t + Duration::from_millis(500));
    assert_eq!(sav(&proba), "Mappák betöltése");

    proba.kezelo.mappa_sor.clear();
    utem_ekkor(&mut proba, t + Duration::from_millis(1100));
    assert_eq!(sav(&proba), PICASAPY_KOLLAZS_VARAKOZAS);

    // a kollázs végeztével a néző rövid alakja tér vissza
    proba.app.set_kollazs_keszul(false);
    utem_ekkor(&mut proba, t + Duration::from_millis(1200));
    assert_eq!(sav(&proba), mert_nezo_rovid("felulet_0")?);
    Ok(())
}

#[test]
fn nyitott_nezonel_rovid_alappal_a_mappa_es_a_szamlalo_nelkuli_szoveg_latszik() -> Result<(), String>
{
    let mut proba = proba()?;
    let t = Instant::now();

    assert!(proba.kezelo.nyiss_nezot(&proba.app, 0));
    proba.app.set_nezo_rovid_allapot(true);
    utem_ekkor(&mut proba, t);
    assert_eq!(sav(&proba), mert_nezo_rovid("felulet_0")?);

    assert!(proba.kezelo.nyiss_nezot(&proba.app, 4));
    utem_ekkor(&mut proba, t + Duration::from_millis(100));
    assert_eq!(sav(&proba), mert_nezo_rovid("felulet_4")?);

    // címkés képnél a Címkék rész megmarad, de a mappa-előtag és a számláló elmarad
    let elso_ut = proba.kezelo.allapot.borrow().fotok[0].ut.clone();
    let mut adatok = indexadatok()?;
    if let Some(adat) = adatok.get_mut(elso_ut.as_os_str()) {
        adat.kulcsszavak = Some("AI image, portrait".to_string());
    }
    proba
        .kezelo
        .allapot
        .borrow_mut()
        .felirat_adatok_beallit(adatok);
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 0));
    utem_ekkor(&mut proba, t + Duration::from_millis(200));
    assert!(sav(&proba).ends_with("Címkék: AI image, portrait"));
    assert!(!sav(&proba).contains("album > "));
    assert!(!sav(&proba).contains("(8 / 1)"));

    // érvénytelen vagy hiányzó nézett index esetén üres szöveg, mint a PicasaPy `viewerInfo`-ban
    proba.kezelo.allapot.borrow_mut().nezett = None;
    utem_ekkor(&mut proba, t + Duration::from_millis(300));
    assert_eq!(sav(&proba), "");

    proba.app.set_nezo_nyitva(false);
    utem_ekkor(&mut proba, t + Duration::from_millis(400));
    assert_eq!(sav(&proba), mert("felulet_keptar")?);
    Ok(())
}

/// Az állapotsor és a PicasaPy-kép eltérése a felirat dobozán (3x3-as környezettel), a teljes
/// sávon (nyers), és a tintaszélek eltérése. A felirat dobozát mindkét kép tintájából számolja.
struct SavMeres {
    terulet: (usize, usize, usize, usize),
    eltero: usize,
    osszes: usize,
    nyers_eltero: usize,
    nyers_osszes: usize,
    py_szel: (usize, usize),
    pr_szel: (usize, usize),
}

impl SavMeres {
    fn arany(&self) -> f64 {
        self.eltero as f64 / self.osszes as f64
    }

    fn szel_elteres(&self) -> usize {
        self.py_szel
            .0
            .abs_diff(self.pr_szel.0)
            .max(self.py_szel.1.abs_diff(self.pr_szel.1))
    }
}

fn sav_meres(py: &SavSorok, pr: &SavSorok) -> Result<SavMeres, String> {
    let (py_bal, _, py_jobb, _) = felirat_doboz(py)?;
    let (pr_bal, _, pr_jobb, _) = felirat_doboz(pr)?;
    let (x, y, szel, mag, eltero, osszes) = felirat_ink_elteres(py, pr)?;
    let (_, _, _, _, nyers_eltero, nyers_osszes) = felirat_elteres(py, pr)?;
    if szel < 4 || mag < 4 {
        return Err(format!(
            "a feliratmérés területe túl kicsi: {szel}x{mag} képpont"
        ));
    }
    Ok(SavMeres {
        terulet: (x, y, szel, mag),
        eltero,
        osszes,
        nyers_eltero,
        nyers_osszes,
        py_szel: (py_bal, py_jobb),
        pr_szel: (pr_bal, pr_jobb),
    })
}

#[test]
fn a_kollazs_varakozas_savja_egyezik_a_picasapyvel() -> Result<(), String> {
    let py_ut = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-allapotsor/picasapy-kollazs-varakozas-sav.png",
    )?;
    let py_sorok = png_sorok(&py_ut, 1000)?;

    let mut proba = proba()?;
    proba.app.set_kollazs_keszul(true);
    utem_ekkor(&mut proba, Instant::now() + Duration::from_secs(1));
    assert_eq!(sav(&proba), PICASAPY_KOLLAZS_VARAKOZAS);

    let pr_sorok = savkep(&proba);
    let meres = sav_meres(&py_sorok, &pr_sorok)?;
    let sav_teteje = (proba.ablak.size().height as usize).saturating_sub(TALCA_MAGASSAG);
    let (x, y, szel, mag) = meres.terulet;

    // A mért terület a felirat tintadobozát fedi (két képpontos peremmel), nem az egész üres sort.
    let mut ki = std::io::stdout();
    writeln!(
        ki,
        "FELULETHUSEG: kollazs_varakozas terulet={x},{},{szel}x{mag} kuszob=64 eltero={}/{}",
        sav_teteje + y,
        meres.eltero,
        meres.osszes
    )
    .map_err(|h| h.to_string())?;
    writeln!(
        ki,
        "FELULETHUSEG-NYERS: kollazs_varakozas kuszob=64 eltero={}/{}",
        meres.nyers_eltero, meres.nyers_osszes
    )
    .map_err(|h| h.to_string())?;
    writeln!(
        ki,
        "FELULETHUSEG-SZEL: kollazs_varakozas picasapy={}..{} picarust={}..{} elteres_px={} kuszob_px=1",
        meres.py_szel.0,
        meres.py_szel.1,
        meres.pr_szel.0,
        meres.pr_szel.1,
        meres.szel_elteres()
    )
    .map_err(|h| h.to_string())?;

    // A felirat Qt-vel mért szélessége (`TrayBar.collageWaitText`, 13 px-es Open Sans).
    let py_szelesseg = 208.140_63_f32;
    let pr_szelesseg = proba.app.get_allapot_szoveg_szelesseg();
    assert!(
        (pr_szelesseg - py_szelesseg).abs() <= 1.5,
        "a kollázs-várakozó felirat szélessége {pr_szelesseg:.3} px, PicasaPy: {py_szelesseg:.3} px"
    );
    assert!(
        meres.szel_elteres() <= 1,
        "a kollázs-várakozó felirat tintaszéle több mint 1 px-cel eltér: PicasaPy={}..{}, PicaRust={}..{}",
        meres.py_szel.0,
        meres.py_szel.1,
        meres.pr_szel.0,
        meres.pr_szel.1
    );
    assert!(
        meres.arany() < KORLAT,
        "a kollázs-várakozó felirat túl nagy eltérést mutat: {}/{} ({:.2}%)",
        meres.eltero,
        meres.osszes,
        meres.arany() * 100.0
    );

    // Rontás-próba a valódi Slint-sávon: elrontott szöveggel a mérésnek át kell lépnie a korlátot,
    // különben a fenti 5%-os ellenőrzés egy rossz szöveget is átengedne.
    for (nev, rontott) in [
        ("egyetlen-szo-csere", "Várakozás a montázs elkészítésére…"),
        ("mas-szoveg", "Képtár betöltése..."),
    ] {
        proba.app.set_allapot(rontott.into());
        let rontott_meres = sav_meres(&py_sorok, &savkep(&proba))?;
        writeln!(
            ki,
            "FELULETHUSEG-RONTAS: kollazs_varakozas-{nev} px_eltero={}/{}",
            rontott_meres.eltero, rontott_meres.osszes
        )
        .map_err(|h| h.to_string())?;
        assert!(
            rontott_meres.arany() >= KORLAT,
            "az elrontott felirat ({nev}) nem lépte át az 5%-os metrikát: {}/{}",
            rontott_meres.eltero,
            rontott_meres.osszes
        );
    }
    Ok(())
}

/// A szerkesztési előnézet munkaneve a nyitott néző állapotsorán, a futtatott PicasaPy sávképével
/// összevetve (#658). A referencia a PicasaPy `picasapy-editpreview` munkája alatt készült, a
/// néző 1013 képpont széles ablakában; a PicaRust ablaka ugyanilyen széles, a számolást a próba
/// kapuja tartja a megjelenési küszöbnél tovább.
#[test]
fn a_szerkesztesi_elonezet_savja_egyezik_a_picasapyvel_658() -> Result<(), String> {
    use pr_render::reszeredmeny::Reszeredmenyek;
    use std::sync::{mpsc, Arc};

    const KESZLET: &str = "picasapy-szerkesztesi-elonezet/picasapy-szerkesztesi-elonezet-sav";
    let varakozas = Duration::from_secs(15);
    let py_ut = crate::kepernyokep::picasapy_referencia_fajl(&format!("{KESZLET}.png"))?;
    let py_szoveg = crate::kepernyokep::picasapy_referencia_fajl(&format!("{KESZLET}.txt"))
        .and_then(|ut| std::fs::read_to_string(ut).map_err(|hiba| hiba.to_string()))?;
    let (szelesseg, _) = image::image_dimensions(&py_ut).map_err(|hiba| hiba.to_string())?;
    let py_sorok = png_sorok(&py_ut, szelesseg)?;

    let mut proba = proba()?;
    let magassag = proba.ablak.size().height;
    proba.ablak.set_size(PhysicalSize::new(szelesseg, magassag));
    let (eredmeny_ki, _eredmenyek) = mpsc::channel();
    let munkas = crate::szerkeszto_munkas::SzerkesztoMunkas::indit_tarakkal(
        eredmeny_ki,
        Arc::new(Reszeredmenyek::uj(1 << 20)),
        Arc::new(Reszeredmenyek::uj(1 << 20)),
    );
    proba.kezelo.szerkeszto_munkas = Some(munkas.clone());
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 0));
    let most = Instant::now();
    utem_ekkor(&mut proba, most);
    let nezo_sora = sav(&proba);

    let (feloldas_ki, feloldas_be) = mpsc::channel();
    let (elert_ki, elert_be) = mpsc::channel();
    munkas.teszt_render_kaput_beallit(feloldas_be, elert_ki);
    let kep = crate::szerkeszto::Elonezet::from(Arc::new(image::RgbImage::new(8, 8)));
    munkas.render(0, 1, kep, "Invert=1;".to_owned(), None);
    elert_be
        .recv_timeout(varakozas)
        .map_err(|hiba| format!("a render nem ért a kapuhoz: {hiba}"))?;
    utem_ekkor(&mut proba, most + Duration::from_millis(100));
    utem_ekkor(&mut proba, most + Duration::from_millis(400));
    assert_eq!(sav(&proba), py_szoveg.trim_end());

    let meres = sav_meres(&py_sorok, &savkep(&proba))?;
    let sav_teteje = (proba.ablak.size().height as usize).saturating_sub(TALCA_MAGASSAG);
    let (x, y, szel, mag) = meres.terulet;
    let mut ki = std::io::stdout();
    writeln!(
        ki,
        "FELULETHUSEG: szerkesztesi_elonezet terulet={x},{},{szel}x{mag} kuszob=64 eltero={}/{}",
        sav_teteje + y,
        meres.eltero,
        meres.osszes
    )
    .map_err(|h| h.to_string())?;
    writeln!(
        ki,
        "FELULETHUSEG-NYERS: szerkesztesi_elonezet kuszob=64 eltero={}/{}",
        meres.nyers_eltero, meres.nyers_osszes
    )
    .map_err(|h| h.to_string())?;
    writeln!(
        ki,
        "FELULETHUSEG-SZEL: szerkesztesi_elonezet picasapy={}..{} picarust={}..{} elteres_px={} kuszob_px=1",
        meres.py_szel.0,
        meres.py_szel.1,
        meres.pr_szel.0,
        meres.pr_szel.1,
        meres.szel_elteres()
    )
    .map_err(|h| h.to_string())?;

    // Rontás-próba ugyanazon a sávon, még a számolás alatt: más munkanévvel a mérés átlépi a
    // korlátot, vagyis a lenti 5%-os ellenőrzés egy rossz feliratot nem engedne át.
    proba.app.set_allapot("Bélyegképek készítése".into());
    let rontott = sav_meres(&py_sorok, &savkep(&proba))?;
    writeln!(
        ki,
        "FELULETHUSEG-RONTAS: szerkesztesi_elonezet-mas-munkanev px_eltero={}/{}",
        rontott.eltero, rontott.osszes
    )
    .map_err(|h| h.to_string())?;

    // a kapu a mérés után nyílik: a kész kép után a néző sora áll vissza
    let _ = feloldas_ki.send(());
    let hatarido = Instant::now() + varakozas;
    while munkas.render_fut() {
        if Instant::now() > hatarido {
            return Err("a számolás nem fejeződött be".to_owned());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    utem_ekkor(&mut proba, most + Duration::from_secs(2));
    assert_eq!(sav(&proba), nezo_sora, "a kész kép után a felirat eltűnik");

    assert!(
        meres.szel_elteres() <= 1,
        "az előnézet feliratának tintaszéle több mint 1 px-cel eltér: PicasaPy={}..{}, PicaRust={}..{}",
        meres.py_szel.0,
        meres.py_szel.1,
        meres.pr_szel.0,
        meres.pr_szel.1
    );
    assert!(
        meres.arany() < KORLAT,
        "az előnézet felirata túl nagy eltérést mutat: {}/{} ({:.2}%)",
        meres.eltero,
        meres.osszes,
        meres.arany() * 100.0
    );
    assert!(
        rontott.arany() >= KORLAT,
        "az elrontott felirat nem lépte át az 5%-os metrikát: {}/{}",
        rontott.eltero,
        rontott.osszes
    );
    Ok(())
}
