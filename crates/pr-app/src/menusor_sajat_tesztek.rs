//! A saját (PicaRust-kiegészítés) menütételek próbái (#680): a felirat a PicasaPy linkkékje,
//! a pipa a szöveg színe, a súgó 600 ms után jelenik meg és eltűnik, a kép pedig a
//! PicasaPy-éval egyezik. A menüket valódi egéresemények vezérlik, az időt a próbaóra.

use std::io::Write;
use std::time::Duration;

use slint::Model;

use super::*;
use crate::ures_allapot::tesztek::ProbaOra;

#[path = "menusor_masodpeldany_kep_tesztek.rs"]
mod masodpeldany_kep;

/// A PicasaPy `Theme.linkBlue` értéke: a saját tétel felirata.
const KEK: [u8; 3] = [0x1a, 0x0d, 0xab];
const SZOVEG: [u8; 3] = [0x1c, 0x1b, 0x19];
const FEHER: [u8; 3] = [0xff, 0xff, 0xff];
const SZURKE: [u8; 3] = [0x7a, 0x77, 0x6f];
const KIJELOLES: [u8; 3] = [0x83, 0xa7, 0xbd];
const KREM: [u8; 3] = [0xf4, 0xf1, 0xe5];
/// Az élsimított betű tömör magja ennyin belül van a festék színétől.
const MAG_TURES: u8 = 24;
/// Egy menüfelirat legalább ennyi tömör betűképpontot ad.
const MAG_LEGALABB: usize = 15;
/// A PicasaPy-pipa vonásaiból a `menusor.slint` ennyi képpontot fest.
const PIPA_KEPPONT: usize = 24;

fn kozel(pixel: Rgb8Pixel, szin: [u8; 3], tures: u8) -> bool {
    pixel.r.abs_diff(szin[0]) <= tures
        && pixel.g.abs_diff(szin[1]) <= tures
        && pixel.b.abs_diff(szin[2]) <= tures
}

/// Téglalap a rajzpufferben; a jobb és az alsó széle már nem tartozik bele.
#[derive(Debug, Clone, Copy)]
struct Terulet {
    bal: usize,
    felso: usize,
    jobb: usize,
    also: usize,
}

impl Terulet {
    /// A sor feliratának területe: a jelölő és az almenünyíl helye nélkül.
    fn felirat(sor: &Rajzolt, bal_behuzas: usize) -> Self {
        Self {
            bal: sor.x as usize + bal_behuzas,
            felso: sor.y as usize,
            jobb: (sor.x + sor.szelesseg) as usize - 16,
            also: (sor.y + sor.magassag) as usize,
        }
    }

    /// A sor fölötti súgódoboz kerete alatti belső sáv (4 px hézag, 20 px magas doboz).
    fn sugo(sor: &Rajzolt) -> Self {
        Self {
            bal: sor.x as usize,
            felso: sor.y as usize - 23,
            jobb: (sor.x + sor.szelesseg) as usize,
            also: sor.y as usize - 5,
        }
    }

    fn keppontok(self) -> usize {
        (self.jobb - self.bal) * (self.also - self.felso)
    }

    fn darab(self, kep: &[Rgb8Pixel], szin: [u8; 3], tures: u8) -> usize {
        (self.felso..self.also)
            .flat_map(|y| (self.bal..self.jobb).map(move |x| y * SZELES + x))
            .filter(|i| kep.get(*i).is_some_and(|p| kozel(*p, szin, tures)))
            .count()
    }
}

/// A sor háttere: a bal felső sarkától 2 px-re, ahol felirat nincs.
fn hatter(kep: &[Rgb8Pixel], sor: &Rajzolt) -> Result<[u8; 3], String> {
    kep.get((sor.y as usize + 2) * SZELES + sor.x as usize + 2)
        .map(|p| [p.r, p.g, p.b])
        .ok_or_else(|| format!("a sor a képen kívül esik: {sor:?}"))
}

fn kozep(sor: &Rajzolt) -> (f32, f32) {
    (sor.x + sor.szelesseg / 2.0, sor.y + sor.magassag / 2.0)
}

/// Valódi rámutatás a sor közepére, utána egy rajzolás.
fn mutass(proba: &Proba, sor: &Rajzolt) -> Vec<Rgb8Pixel> {
    let (x, y) = kozep(sor);
    proba.mutat(x, y);
    proba.rajz()
}

/// Az Eszközök > Kísérleti almenü sorai, valódi kattintásokkal megnyitva.
fn kiserleti(proba: &Proba) -> Result<Vec<Rajzolt>, String> {
    let eszkozok = proba.menut_nyit(6)?;
    let nyito = proba.keresd(&eszkozok, "menuToolsExperimental")?;
    let panel = proba.tetel(nyito.panel, nyito.sor)?.almenu;
    proba.sorra_kattint(&nyito);
    Ok(proba.panel_sorai(panel))
}

/// Álló próbaóra: csak a `leptet` viszi előre, így a 600 ms terhelt gépen is pontos.
struct AlloOra(Option<ProbaOra>);

impl AlloOra {
    fn uj() -> Self {
        Self(Some(ProbaOra::megallit()))
    }

    /// Előrelép `ms`-ot, lefuttatja a lejárt időzítőket, és az órát állva hagyja.
    fn leptet(&mut self, ms: u64) {
        if let Some(ora) = self.0.take() {
            ora.leptet(Duration::from_millis(ms));
        }
        self.0 = Some(ProbaOra::megallit());
    }
}

/// A felirat tömör képpontjai a `#1a0dab` színűek, és nincs köztük más betűszín.
fn kek_a_felirat(kep: &[Rgb8Pixel], terulet: Terulet, mas_szin: &[[u8; 3]], eset: &str) {
    let kek = terulet.darab(kep, KEK, MAG_TURES);
    assert!(
        kek >= MAG_LEGALABB,
        "{eset}: a felirat nem #1a0dab színű ({kek} kék képpont)"
    );
    for szin in mas_szin {
        let darab = terulet.darab(kep, *szin, MAG_TURES);
        assert_eq!(darab, 0, "{eset}: {darab} képpont {szin:02x?} színű");
    }
}

fn sugo_latszik(proba: &Proba, kep: &[Rgb8Pixel], sor: &Rajzolt, eset: &str) {
    let sav = Terulet::sugo(sor);
    let krem = sav.darab(kep, KREM, 6);
    let jelzo = proba.app.global::<MenuAllapot>().get_sajat_sugo_lathato();
    assert!(
        jelzo && krem * 2 > sav.keppontok(),
        "{eset}: a súgódoboz nem látszik a sor fölött (jelző: {jelzo}, {krem}/{} krém képpont)",
        sav.keppontok()
    );
}

fn sugo_rejtett(proba: &Proba, kep: &[Rgb8Pixel], sor: &Rajzolt, eset: &str) {
    let krem = Terulet::sugo(sor).darab(kep, KREM, 6);
    let jelzo = proba.app.global::<MenuAllapot>().get_sajat_sugo_lathato();
    assert!(
        !jelzo && krem == 0,
        "{eset}: a súgó látszik (jelző: {jelzo}, {krem} krém képpont)"
    );
}

#[test]
fn a_sajat_tetel_felirata_linkkek_kijelolve_is() -> Result<(), String> {
    let proba = Proba::uj()?;
    let sorok = kiserleti(&proba)?;
    let sajat = proba.keresd(&sorok, "menuToolsDedupManager")?;
    assert!(proba.tetel(sajat.panel, sajat.sor)?.sajat);
    let felirat = Terulet::felirat(&sajat, 6);

    let kep = proba.rajz();
    assert_eq!(hatter(&kep, &sajat)?, FEHER, "a sor még nincs kijelölve");
    kek_a_felirat(&kep, felirat, &[SZOVEG], "nem kiemelt sor");

    let kep = mutass(&proba, &sajat);
    assert_eq!(hatter(&kep, &sajat)?, KIJELOLES, "a sor kijelölt");
    kek_a_felirat(&kep, felirat, &[SZOVEG, FEHER], "kiemelt sor");

    // ellenpróba: az eredeti Picasa tétele nem kék
    let eredeti = proba.keresd(&sorok, "menuToolsDedup")?;
    let kep = mutass(&proba, &eredeti);
    assert_eq!(
        Terulet::felirat(&eredeti, 6).darab(&kep, KEK, MAG_TURES),
        0,
        "az eredeti tétel felirata nem lehet kék"
    );
    Ok(())
}

#[test]
fn az_elso_szinten_a_letiltott_sajat_sor_szurke_a_mukodo_kek() -> Result<(), String> {
    let proba = Proba::uj()?;
    let eszkozok = proba.menut_nyit(6)?;
    let tiltott = proba.keresd(&eszkozok, "menuToolsFaceScan")?;
    let tetel = proba.tetel(tiltott.panel, tiltott.sor)?;
    assert!(tetel.sajat && tetel.tiltott, "saját, de még nem működő");
    let mukodo = proba.keresd(&eszkozok, "menuToolsImportFromPicasa")?;
    let tetel = proba.tetel(mukodo.panel, mukodo.sor)?;
    assert!(tetel.sajat && !tetel.tiltott, "saját és működő");

    let kep = mutass(&proba, &tiltott);
    let felirat = Terulet::felirat(&tiltott, 6);
    let szurke = felirat.darab(&kep, SZURKE, MAG_TURES);
    assert!(
        szurke >= MAG_LEGALABB,
        "a letiltott saját sor nem szürke ({szurke} képpont)"
    );
    assert_eq!(felirat.darab(&kep, KEK, MAG_TURES), 0, "letiltva nem kék");
    assert_eq!(felirat.darab(&kep, SZOVEG, MAG_TURES), 0, "nem fekete");
    kek_a_felirat(
        &kep,
        Terulet::felirat(&mukodo, 6),
        &[SZOVEG],
        "1. szintű működő saját sor",
    );
    Ok(())
}

#[test]
fn a_sajat_sor_pipaja_a_szovegszint_kapja_soha_nem_kek() -> Result<(), String> {
    let proba = Proba::uj()?;
    let sorok = proba.menut_nyit(7)?;
    let sor = proba.keresd(&sorok, "menuHelpPerfMonitor")?;
    // ma egy saját kapcsolható tétel sem működik: a bekötött, pipált állapotot a modellben
    // állítjuk elő
    let mut tetel = proba.tetel(sor.panel, sor.sor)?;
    assert!(tetel.sajat && tetel.kapcsolhato);
    tetel.tiltott = false;
    tetel.pipalt = true;
    proba
        .app
        .global::<MenuAllapot>()
        .get_panelek()
        .row_data(sor.panel as usize)
        .ok_or("nincs meg a Súgó menü panelje")?
        .tetelek
        .set_row_data(sor.sor as usize, tetel);
    let pipa = Terulet {
        bal: sor.x as usize + 6,
        felso: sor.y as usize + 10,
        jobb: sor.x as usize + 16,
        also: sor.y as usize + 18,
    };
    let felirat = Terulet::felirat(&sor, 24);

    let kep = proba.rajz();
    assert_eq!(pipa.darab(&kep, KEK, MAG_TURES), 0, "a pipa nem lehet kék");
    assert_eq!(
        pipa.darab(&kep, SZOVEG, 4),
        PIPA_KEPPONT,
        "szövegszínű pipa"
    );
    kek_a_felirat(&kep, felirat, &[SZOVEG], "pipált saját sor");

    let kep = mutass(&proba, &sor);
    assert_eq!(hatter(&kep, &sor)?, KIJELOLES, "a sor kijelölt");
    assert_eq!(pipa.darab(&kep, KEK, MAG_TURES), 0, "kijelölve sem kék");
    assert_eq!(pipa.darab(&kep, FEHER, 4), PIPA_KEPPONT, "kiemelt pipa");
    kek_a_felirat(&kep, felirat, &[SZOVEG, FEHER], "pipált kiemelt sor");
    Ok(())
}

#[test]
fn a_sugo_csak_600_ms_utan_jelenik_meg_es_eltunik() -> Result<(), String> {
    let proba = Proba::uj()?;
    let sorok = kiserleti(&proba)?;
    let sajat = proba.keresd(&sorok, "menuToolsDedupManager")?;
    let eredeti = proba.keresd(&sorok, "menuToolsDedup")?;
    let mut ora = AlloOra::uj();

    let kep = mutass(&proba, &sajat);
    sugo_rejtett(&proba, &kep, &sajat, "rámutatáskor");
    ora.leptet(590);
    sugo_rejtett(&proba, &proba.rajz(), &sajat, "590 ms-nál");
    ora.leptet(20);
    let kep = proba.rajz();
    sugo_latszik(&proba, &kep, &sajat, "610 ms-nál");

    let menu = proba.app.global::<MenuAllapot>();
    assert_eq!(
        menu.get_sajat_sugo_szoveg().as_str(),
        "Ez a PicaRust kiegészítése - az eredeti Picasában nem volt ilyen."
    );
    // a doboz felső belső sorában csak a kitöltés van: a két széle a sor közepére szimmetrikus
    let y = Terulet::sugo(&sajat).felso;
    let krem: Vec<usize> = (0..SZELES)
        .filter(|x| kep.get(y * SZELES + x).is_some_and(|p| kozel(*p, KREM, 6)))
        .collect();
    let (bal, jobb) = krem
        .first()
        .zip(krem.last())
        .ok_or("a súgó felső sora üres")?;
    assert!(
        ((*bal + *jobb + 1) as f32 / 2.0 - kozep(&sajat).0).abs() <= 1.5,
        "a súgó nem a sor fölött középen áll: {bal}..{jobb}, sor={sajat:?}"
    );

    proba.mutat((SZELES - 100) as f32, 600.0);
    sugo_rejtett(&proba, &proba.rajz(), &sajat, "az egér elment");

    mutass(&proba, &sajat);
    ora.leptet(610);
    sugo_latszik(&proba, &proba.rajz(), &sajat, "visszatérés után");
    let kep = mutass(&proba, &eredeti);
    sugo_rejtett(&proba, &kep, &sajat, "az eredeti tételre lépve");

    mutass(&proba, &sajat);
    ora.leptet(610);
    sugo_latszik(&proba, &proba.rajz(), &sajat, "a bezárás előtt");
    // kattintás a soron: az egér ott marad, a menü bezárul
    let (x, y) = kozep(&sajat);
    proba.kattint(x, y);
    assert!(proba.nyitott() < 0, "a kattintás bezárja a menüt");
    sugo_rejtett(&proba, &proba.rajz(), &sajat, "a menü bezárult");
    ora.leptet(610);
    sugo_rejtett(&proba, &proba.rajz(), &sajat, "a bezárás után később");
    Ok(())
}

#[test]
fn masik_sajat_sorra_lepve_a_sugo_eltunik_es_ujra_var() -> Result<(), String> {
    let proba = Proba::uj()?;
    let eszkozok = proba.menut_nyit(6)?;
    let elso = proba.keresd(&eszkozok, "menuToolsImportFromPicasa")?;
    let masik = proba.keresd(&eszkozok, "menuToolsFaceScan")?;
    let mut ora = AlloOra::uj();

    mutass(&proba, &elso);
    ora.leptet(610);
    sugo_latszik(&proba, &proba.rajz(), &elso, "az első saját soron");
    let kep = mutass(&proba, &masik);
    sugo_rejtett(&proba, &kep, &elso, "a másikra lépve a régi helyen");
    sugo_rejtett(&proba, &kep, &masik, "a másikra lépve az új helyen");
    ora.leptet(590);
    sugo_rejtett(&proba, &proba.rajz(), &masik, "590 ms-nál újra");
    ora.leptet(20);
    let kep = proba.rajz();
    sugo_latszik(&proba, &kep, &masik, "610 ms-nál az új soron");
    assert_eq!(Terulet::sugo(&elso).darab(&kep, KREM, 6), 0);
    Ok(())
}

/// Az élsimítás tűrése a maszkban: ennyin belül keverék egy szín, illetve tiszta a festék.
const KEVEREK_TURES: u8 = 16;

/// A PicasaPy-képen mért terület a saját küszöbeivel.
struct Kivagas {
    nev: &'static str,
    x: u32,
    y: u32,
    szelesseg: u32,
    magassag: u32,
    /// Az eltérő képpontok megengedett aránya a ki nem hagyottak között, százalékban.
    elteres_felso: usize,
    /// Legfeljebb ennyi élsimított betűképpont hagyható ki.
    maszk_felso: usize,
}

/// A teljes nyitott Eszközök > Kísérleti almenü.
const ALMENU: Kivagas = Kivagas {
    nev: "almenu",
    x: 510,
    y: 360,
    szelesseg: 243,
    magassag: 292,
    elteres_felso: 5,
    maszk_felso: 4300,
};
/// A súgó doboza kerettel, árnyék nélkül.
const BUBOREK: Kivagas = Kivagas {
    nev: "sugo",
    x: 446,
    y: 395,
    szelesseg: 370,
    magassag: 20,
    elteres_felso: 5,
    maszk_felso: 600,
};
/// A kijelölt saját sor. Rossz feliratszínnél 7% körüli az eltérése, ezért a küszöb szűkebb.
const SAJAT_SOR: Kivagas = Kivagas {
    nev: "sajat-sor",
    x: 511,
    y: 419,
    szelesseg: 242,
    magassag: 29,
    elteres_felso: 2,
    maszk_felso: 450,
};

impl Kivagas {
    fn tartalmazza(&self, x: u32, y: u32) -> bool {
        (self.x..self.x + self.szelesseg).contains(&x)
            && (self.y..self.y + self.magassag).contains(&y)
    }
}

/// A háttér és a festék a PicasaPy-kép adott pontján.
fn szinpar(x: u32, y: u32) -> ([u8; 3], [u8; 3]) {
    if BUBOREK.tartalmazza(x, y) {
        (KREM, SZOVEG)
    } else if SAJAT_SOR.tartalmazza(x, y) {
        (KIJELOLES, KEK)
    } else {
        (FEHER, SZOVEG)
    }
}

/// Igaz, ha a szín a háttér és a festék közötti szakaszon van.
fn keverek(szin: [u8; 3], hatter: [u8; 3], festek: [u8; 3]) -> bool {
    let irany: [f32; 3] = std::array::from_fn(|i| f32::from(festek[i]) - f32::from(hatter[i]));
    let tav: [f32; 3] = std::array::from_fn(|i| f32::from(szin[i]) - f32::from(hatter[i]));
    let hossz: f32 = irany.iter().map(|v| v * v).sum();
    let arany = (tav.iter().zip(irany).map(|(a, b)| a * b).sum::<f32>() / hossz).clamp(0.0, 1.0);
    tav.iter()
        .zip(irany)
        .all(|(t, i)| (t - arany * i).abs() <= f32::from(KEVEREK_TURES))
}

/// Csak az eltérő betűrajzolás élsimított képpontja hagyható ki: mindkét képen ugyanannak a
/// háttérnek és festéknek a keveréke, és legalább az egyiken részleges. A rossz feliratszín,
/// a hiányzó kiemelés és a hiányzó súgódoboz nem ilyen, tehát eltérésnek számít.
pub(crate) fn elsimitott_betuszel(
    a: Rgb8Pixel,
    b: Rgb8Pixel,
    hatter: [u8; 3],
    festek: [u8; 3],
) -> bool {
    let reszleges = |p: Rgb8Pixel| {
        [hatter, festek, SZURKE]
            .iter()
            .all(|szin| !kozel(p, *szin, KEVEREK_TURES))
    };
    keverek([a.r, a.g, a.b], hatter, festek)
        && keverek([b.r, b.g, b.b], hatter, festek)
        && (reszleges(a) || reszleges(b))
}

/// Egy terület összevetésének eredménye a PicasaPy-képpel.
struct Merleg {
    eltero: usize,
    osszes: usize,
    maszkolt: usize,
}

/// Az eltérő képpontok száma a területen; az élsimított betűszélek kimaradnak.
fn kivagas_merlege(
    kivagas: &Kivagas,
    kep: &[Rgb8Pixel],
    referencia: &image::RgbImage,
    szinek: impl Fn(u32, u32) -> ([u8; 3], [u8; 3]),
) -> Result<Merleg, String> {
    let mut picarust = image::RgbImage::new(kivagas.szelesseg, kivagas.magassag);
    let mut picasapy = image::RgbImage::new(kivagas.szelesseg, kivagas.magassag);
    let mut maszkolt = 0usize;
    for (px, py, cel) in picarust.enumerate_pixels_mut() {
        let (x, y) = (kivagas.x + px, kivagas.y + py);
        let minta = *referencia.get_pixel(x, y);
        let rajzolt = *kep
            .get(y as usize * SZELES + x as usize)
            .ok_or("a terület kilóg a rajzpufferből")?;
        let minta_pont = Rgb8Pixel::new(minta.0[0], minta.0[1], minta.0[2]);
        let (hatter, festek) = szinek(x, y);
        picasapy.put_pixel(px, py, minta);
        *cel = image::Rgb([rajzolt.r, rajzolt.g, rajzolt.b]);
        if !kozel(rajzolt, [minta.0[0], minta.0[1], minta.0[2]], 64)
            && elsimitott_betuszel(rajzolt, minta_pont, hatter, festek)
        {
            *cel = minta;
            maszkolt += 1;
        }
    }
    let elteres = crate::kepernyokep::kepek_osszevetese(&picarust, &picasapy, 64)?;
    Ok(Merleg {
        eltero: elteres.eltero_pixel,
        osszes: elteres.osszes_pixel - maszkolt,
        maszkolt,
    })
}

/// Összeveti a területet, kiírja a `FELULETHUSEG:` sort, és betartatja a két felső korlátot.
fn kivagast_vet_ossze(
    kivagas: &Kivagas,
    kep: &[Rgb8Pixel],
    referencia: &image::RgbImage,
    ablak_magassag: u32,
    szinek: impl Fn(u32, u32) -> ([u8; 3], [u8; 3]),
) -> Result<(), String> {
    let Merleg {
        eltero,
        osszes,
        maszkolt,
    } = kivagas_merlege(kivagas, kep, referencia, szinek)?;
    let sor = format!(
        "\nFELULETHUSEG: eszkozok-kiserleti-{}-{ablak_magassag} terulet={},{},{}x{} kuszob=64 eltero={eltero}/{osszes} maszkolt_pixel={maszkolt}\n",
        kivagas.nev, kivagas.x, kivagas.y, kivagas.szelesseg, kivagas.magassag,
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    assert!(
        maszkolt <= kivagas.maszk_felso,
        "{}: túl sok kihagyott képpont ({maszkolt} > {})",
        kivagas.nev,
        kivagas.maszk_felso
    );
    assert!(
        eltero * 100 <= osszes * kivagas.elteres_felso,
        "{}: az eltérés {}% fölötti ({eltero}/{osszes})",
        kivagas.nev,
        kivagas.elteres_felso,
    );
    Ok(())
}

#[test]
fn a_sajat_menu_kepe_egyezik_a_picasapyval() -> Result<(), String> {
    let proba = Proba::uj_magassag(MAGAS as u32 + 5)?;
    let referencia = image::open(crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-menusor-sajat/picasapy-eszkozok-kiserleti-sajat.png",
    )?)
    .map_err(|hiba| hiba.to_string())?
    .into_rgb8();
    for magassag in [MAGAS as u32 - 5, MAGAS as u32, MAGAS as u32 + 5] {
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(SZELES as u32, magassag));
        let sorok = kiserleti(&proba)?;
        let sajat = proba.keresd(&sorok, "menuToolsDedupManager")?;
        let mut ora = AlloOra::uj();
        mutass(&proba, &sajat);
        ora.leptet(610);
        let kep = proba.rajz();
        for kivagas in [&ALMENU, &BUBOREK, &SAJAT_SOR] {
            kivagast_vet_ossze(kivagas, &kep, &referencia, magassag, szinpar)?;
        }
    }
    Ok(())
}

#[test]
fn a_sugo_nevjegye_kattintasra_nyilik_es_bezar() -> Result<(), String> {
    let proba = Proba::uj()?;
    let sorok = proba.menut_nyit(7)?;
    let nevjegy = proba.keresd(&sorok, "about-picasapy")?;
    assert!(
        !proba.tetel(nevjegy.panel, nevjegy.sor)?.tiltott,
        "a névjegy pontja nem szürke"
    );
    proba.sorra_kattint(&nevjegy);
    let ablak = proba.app.global::<crate::FigyelmeztetoAllapot>();
    assert_eq!(ablak.get_ablak(), 6, "a névjegy megnyílt");
    let szovegek: Vec<String> = ablak
        .get_sorok()
        .iter()
        .map(|sor| sor.to_string())
        .collect();
    assert!(
        szovegek.first().is_some_and(|sor| sor.starts_with("PicaRust ")),
        "a névjegy a program nevét és verzióját mutatja: {szovegek:?}"
    );
    assert_eq!(szovegek.get(1).map(String::as_str), Some("GPL-3.0"));
    // a Rendben gomb a középre tett ablak jobb alsó sarkában áll
    proba.kattint(710.0, 438.0);
    assert_eq!(ablak.get_ablak(), 0, "a Rendben bezárta");

    let sorok = proba.menut_nyit(7)?;
    let nevjegy = proba.keresd(&sorok, "about-picasapy")?;
    proba.sorra_kattint(&nevjegy);
    assert_eq!(ablak.get_ablak(), 6, "a névjegy újra megnyílt");
    proba.billentyuzik("Esc")?;
    assert_eq!(ablak.get_ablak(), 0, "az Esc bezárta");
    Ok(())
}
