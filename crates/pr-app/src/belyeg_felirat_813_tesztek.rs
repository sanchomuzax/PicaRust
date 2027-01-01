//! A mentett `text=` felirat a rács bélyegképén (#813). Az eredeti Picasa a feliratot rárajzolja a
//! rács bélyegképére; a `referencia/picasa-felirat-belyegkep/` az eredeti program kivágása. A PicasaPy
//! rácsa nem rajzolja: itt szándékosan az eredeti a mérce.

use super::{belyegkep_szerkesztve, forgat_es_tukroz, gyorstar_ut, Szerkesztesek};
use crate::feladat::Sorban;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::munkasok::{indit_belyegkep_szalak, Eredmeny, Foto, Munka};
use image::codecs::jpeg::JpegEncoder;
use image::{imageops, Rgb, RgbImage};
use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};
use pr_render::vagas::tenyleges_lepesek;
use pr_thumbs::belyegkep::{self, Pixelek};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::Duration;

const KESZLET: &str = "picasa-felirat-belyegkep";
/// A felirat sávja az eredeti Picasa kivágásában: (x, y, szélesség, magasság).
const SAV: (u32, u32, u32, u32) = (0, 4, 80, 4);
/// Ennyi fokozat eltérés még a más betűtípus: a felirat legfeljebb 64 fokozattal világosít.
const SZIGORU: u8 = 32;
/// A sáv legfeljebb ekkora része térhet el a `SZIGORU` küszöbön; a felirat nélküli kép nem fér bele.
const HATAR: f64 = 0.2;
const VARAKOZAS: Duration = Duration::from_secs(30);

struct Mappa(PathBuf);

impl Mappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nincs meg a munkafa gyökere")?
            .join(".tmp")
            .join(format!("picarust-813-{nev}-{}", std::process::id()));
        if gyoker.exists() {
            std::fs::remove_dir_all(&gyoker).map_err(|h| h.to_string())?;
        }
        std::fs::create_dir_all(gyoker.join("keptar")).map_err(|h| h.to_string())?;
        Ok(Self(gyoker))
    }

    fn ini(&self, tartalom: &str) -> Result<(), String> {
        std::fs::write(self.0.join("keptar/.picasa.ini"), tartalom).map_err(|h| h.to_string())
    }

    fn kep(&self, nev: &str, kep: &RgbImage) -> Result<Foto, String> {
        let ut = self.0.join("keptar").join(nev);
        let mut bajtok = Vec::new();
        JpegEncoder::new_with_quality(&mut bajtok, 100)
            .encode_image(kep)
            .map_err(|h| h.to_string())?;
        std::fs::write(&ut, bajtok).map_err(|h| h.to_string())?;
        let adat = std::fs::metadata(&ut).map_err(|h| h.to_string())?;
        Ok(Foto {
            ut,
            meret: adat.len(),
            mtime_ns: pr_scan::modositasi_ido_ns(&adat),
        })
    }

    /// A kép bélyegképe a mostani ini-vel, a megadott nevű gyorstárból.
    fn belyeg(&self, foto: &Foto, gyorstar: &str) -> Result<RgbImage, String> {
        let szerkesztes = Szerkesztesek::uj().olvas(&foto.ut);
        rgb(belyegkep_szerkesztve(
            foto,
            &self.0.join(gyorstar),
            &szerkesztes,
            |_| {},
        )?)
    }
}

impl Drop for Mappa {
    fn drop(&mut self) {
        // a takarítás hibája nem buktatja a próbát
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn rgb(kep: Pixelek) -> Result<RgbImage, String> {
    RgbImage::from_raw(kep.szel, kep.mag, kep.rgb).ok_or_else(|| "hibás bélyegkép".to_owned())
}

/// Az eredeti mérés képe: vízszintes szürke átmenet, 1024x256.
fn szinatmenet() -> RgbImage {
    RgbImage::from_fn(1024, 256, |x, _| {
        let v = (x * 255 / 1023) as u8;
        Rgb([v, v, v])
    })
}

/// Sötét, enyhe átmenetű fotó a helymérésekhez: a fehér felirat jól elválik.
fn sotet_kep() -> RgbImage {
    RgbImage::from_fn(640, 480, |x, y| {
        Rgb([40 + (x / 16) as u8, 40 + (y / 16) as u8, 60])
    })
}

/// Az eredeti Picasa mérés ini-je, a `text=` és `textactive=1` sorral.
fn picasa_ini() -> Result<String, String> {
    let ut = picasapy_referencia_fajl(&format!("{KESZLET}/picasa.ini"))?;
    std::fs::read_to_string(ut).map_err(|h| h.to_string())
}

/// Ugyanaz az ini a `textactive=` és a `text=` sorok nélkül.
fn felirat_nelkul(ini: &str) -> String {
    ini.lines()
        .filter(|sor| !sor.starts_with("text"))
        .map(|sor| format!("{sor}\r\n"))
        .collect()
}

fn referencia_kep(nev: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(&format!("{KESZLET}/{nev}"))?;
    Ok(image::open(&ut)
        .map_err(|h| format!("{} nem olvasható: {h}", ut.display()))?
        .into_rgb8())
}

/// Az eredeti kivágás helye a 144x36-os bélyegképen: a (4; 4) ponttól 137x26 képpont.
fn kivagas(kep: &RgbImage) -> Result<RgbImage, String> {
    if kep.dimensions() != (144, 36) {
        return Err(format!("váratlan bélyegképméret: {:?}", kep.dimensions()));
    }
    Ok(imageops::crop_imm(kep, 4, 4, 137, 26).to_image())
}

fn sav(kivagas: &RgbImage) -> RgbImage {
    let (x, y, szel, mag) = SAV;
    imageops::crop_imm(kivagas, x, y, szel, mag).to_image()
}

fn atlag(kep: &RgbImage) -> f64 {
    let osszeg: u64 = kep.pixels().map(|p| u64::from(p.0[0])).sum();
    osszeg as f64 / f64::from((kep.width() * kep.height()).max(1))
}

/// Legfeljebb a JPEG-gyorstár zaja: a képpontok 1%-a térhet el 12 fokozatnál jobban.
fn hasonlo(egyik: &RgbImage, masik: &RgbImage) -> Result<bool, String> {
    Ok(kepek_osszevetese(egyik, masik, 12)?.eltero_arany() <= 0.01)
}

#[test]
fn a_felirat_az_eredeti_picasa_belyegkepevel_egyezik_813() -> Result<(), String> {
    let mappa = Mappa::uj("picasa")?;
    let foto = mappa.kep("gray_ramp.jpg", &szinatmenet())?;
    let ini = picasa_ini()?;
    mappa.ini(&felirat_nelkul(&ini))?;
    let nelkule = kivagas(&mappa.belyeg(&foto, "nelkul")?)?;
    mappa.ini(&ini)?;
    let vele = kivagas(&mappa.belyeg(&foto, "vele")?)?;
    let picasa = referencia_kep("felirattal.png")?;

    let mut kimenet = std::io::stdout();
    let (x, y, szel, mag) = SAV;
    for (allapot, hol, rust, minta) in [
        (
            "racs-belyeg-felirat",
            format!("{x},{y},{szel}x{mag}"),
            sav(&vele),
            sav(&picasa),
        ),
        (
            "racs-belyeg-felirat-kivagas",
            "0,0,137x26".to_owned(),
            vele.clone(),
            picasa.clone(),
        ),
    ] {
        let e = kepek_osszevetese(&rust, &minta, 64)?;
        writeln!(
            kimenet,
            "FELULETHUSEG: {allapot} terulet={hol} kuszob=64 eltero={}/{}",
            e.eltero_pixel, e.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        assert!(e.eltero_arany() <= 0.05, "{allapot}: {}", e.eltero_pixel);
    }

    let egyezik = kepek_osszevetese(&sav(&vele), &sav(&picasa), SZIGORU)?;
    let ellenproba = kepek_osszevetese(&sav(&nelkule), &sav(&picasa), SZIGORU)?;
    let vilagosodas = atlag(&sav(&vele)) - atlag(&sav(&nelkule));
    writeln!(
        kimenet,
        "ELLENPROBA: kuszob={SZIGORU} felirattal={}/{} felirat-nelkul={}/{} vilagosodas={vilagosodas:.1}",
        egyezik.eltero_pixel,
        egyezik.osszes_pixel,
        ellenproba.eltero_pixel,
        ellenproba.osszes_pixel
    )
    .map_err(|h| h.to_string())?;
    assert!(
        egyezik.eltero_arany() <= HATAR,
        "a sáv eltér az eredetitől: {}/{}",
        egyezik.eltero_pixel,
        egyezik.osszes_pixel
    );
    assert!(
        ellenproba.eltero_arany() > HATAR,
        "a küszöb a felirat nélküli képet is elfogadná: {}/{}",
        ellenproba.eltero_pixel,
        ellenproba.osszes_pixel
    );
    assert!(vilagosodas >= 20.0, "a sáv alig világosabb: {vilagosodas}");
    // A többi sor változatlan. A bélyegkép kicsinyítő szűrője (#1109) a feliratot a sáv melletti
    // egy-egy sorba is átviszi: a mért legnagyobb eltérés a felirat nélküli képtől a 2. és a
    // 9. sorban 3 fokozat (a 3..=8 sorokban 5-66, az összes többiben legfeljebb 2).
    for (x, y, p) in vele
        .enumerate_pixels()
        .filter(|(_, y, _)| !(3..=8).contains(y))
    {
        let q = nelkule.get_pixel(x, y);
        let tures = if y == 2 || y == 9 { 3 } else { 2 };
        assert!(p.0[0].abs_diff(q.0[0]) <= tures, "({x}; {y}): {p:?} {q:?}");
    }
    Ok(())
}

#[test]
fn az_elrejtett_felirat_nem_latszik_es_a_kulcs_sem_valtozik_813() -> Result<(), String> {
    let mappa = Mappa::uj("rejtett")?;
    let foto = mappa.kep("gray_ramp.jpg", &szinatmenet())?;
    let ini = picasa_ini()?;
    let allapot = |ini: &str, gyorstar: &str| -> Result<_, String> {
        mappa.ini(ini)?;
        let kep = mappa.belyeg(&foto, gyorstar)?;
        let szerkesztes = Szerkesztesek::uj().olvas(&foto.ut);
        let fajl = gyorstar_ut(&foto, Path::new("gy"), &szerkesztes);
        Ok((kep, fajl, szerkesztes.kulcs().to_owned()))
    };
    let (ures, ures_fajl, ures_kulcs) = allapot(&felirat_nelkul(&ini), "nelkul")?;
    let (lathato, lathato_fajl, lathato_kulcs) = allapot(&ini, "lathato")?;
    let rejtett_ini = ini.replace("textactive=1", "textactive=0");
    let (rejtett, rejtett_fajl, rejtett_kulcs) = allapot(&rejtett_ini, "rejtett")?;

    assert!(
        lathato != ures,
        "a látható felirat nem került a bélyegképre"
    );
    assert!(lathato_fajl != ures_fajl && lathato_kulcs != ures_kulcs);
    assert!(rejtett == ures, "az elrejtett felirat a bélyegképre került");
    assert_eq!(rejtett_fajl, ures_fajl, "a gyorstárfájl neve változott");
    assert_eq!(rejtett_kulcs, ures_kulcs);
    Ok(())
}

fn kovetkezo(be: &Receiver<Eredmeny>) -> Result<RgbImage, String> {
    match be.recv_timeout(VARAKOZAS) {
        Ok(Eredmeny::Belyegkep { kep: Some(kep), .. }) => rgb(kep),
        Ok(_) => Err("nem bélyegkép jött".to_string()),
        Err(hiba) => Err(format!("nem jött bélyegkép: {hiba}")),
    }
}

#[test]
fn a_hatterszal_felirattal_indul_es_a_valtozasra_frissit_813() -> Result<(), String> {
    let mappa = Mappa::uj("munkas")?;
    let foto = mappa.kep("gray_ramp.jpg", &szinatmenet())?;
    let ini = picasa_ini()?;
    let nelkul = felirat_nelkul(&ini);
    mappa.ini(&nelkul)?;
    let ures = mappa.belyeg(&foto, "minta")?;
    let ures_sav = atlag(&sav(&kivagas(&ures)?));

    mappa.ini(&ini)?;
    let sor = Arc::new(Sorban::uj());
    let (ki, be) = mpsc::channel();
    sor.hatter(vec![Munka {
        id: 0,
        foto: foto.clone(),
        mutat: true,
    }]);
    indit_belyegkep_szalak(1, &sor, &ki, &mappa.0.join("gyorstar"));
    let indulo = kovetkezo(&be)?;
    let indulo_sav = atlag(&sav(&kivagas(&indulo)?));
    assert!(
        indulo_sav - ures_sav >= 20.0,
        "a kezdő bélyegképen nincs felirat: {indulo_sav} {ures_sav}"
    );

    // módosítás: a felirat lejjebb kerül
    mappa.ini(&ini.replace("0.226563", "0.600000"))?;
    let lejjebb = kivagas(&kovetkezo(&be)?)?;
    assert!(
        (atlag(&sav(&lejjebb)) - ures_sav).abs() < 5.0,
        "a régi helyen maradt"
    );
    let alul = |kep: &RgbImage| atlag(&imageops::crop_imm(kep, 0, 18, 80, 4).to_image());
    assert!(
        alul(&lejjebb) - alul(&kivagas(&ures)?) >= 20.0,
        "az új helyen nincs felirat"
    );

    // elrejtés, visszakapcsolás, törlés
    mappa.ini(&ini.replace("textactive=1", "textactive=0"))?;
    assert!(
        hasonlo(&kovetkezo(&be)?, &ures)?,
        "az elrejtett felirat maradt"
    );
    mappa.ini(&ini)?;
    assert!(
        hasonlo(&kovetkezo(&be)?, &indulo)?,
        "a visszakapcsolt felirat hiányzik"
    );
    mappa.ini(&nelkul)?;
    assert!(hasonlo(&kovetkezo(&be)?, &ures)?, "a törölt felirat maradt");
    Ok(())
}

/// A felirat helye: a felirattal és anélkül készült bélyegkép eltérő képpontjainak befoglalója.
fn elteres_doboza(vele: &RgbImage, nelkule: &RgbImage) -> Option<(u32, u32, u32, u32)> {
    let mut doboz: Option<(u32, u32, u32, u32)> = None;
    for (x, y, p) in vele.enumerate_pixels() {
        if p.0[1].abs_diff(nelkule.get_pixel(x, y).0[1]) > 40 {
            let (x0, y0, x1, y1) = doboz.unwrap_or((x, y, x, y));
            doboz = Some((x0.min(x), y0.min(y), x1.max(x), y1.max(y)));
        }
    }
    doboz.map(|(x0, y0, x1, y1)| (x0, y0, x1 - x0 + 1, y1 - y0 + 1))
}

#[test]
fn forgatott_es_vagott_kepen_a_felirat_a_keppel_egyutt_fordul_813() -> Result<(), String> {
    let mappa = Mappa::uj("forgatott")?;
    let foto = mappa.kep("a.jpg", &sotet_kep())?;
    let mut blokk = SzovegBlokk::uj("FELIRAT".to_owned(), 0.1, 0.2);
    blokk.meret = 0.12;
    let felirat = format!("text={}\r\ntextactive=1\r\n", sorosit(&[blokk]));
    let vagas = "filters=crop64=1,40004000c000c000;\r\ncrop=rect64(40004000c000c000)\r\n";
    for (nev, vagas, forgatas, tukrozes) in [
        ("sima", "", 0, 0),
        ("forgatott", "", 1, 0),
        ("forgatott-tukrozott", "", 3, 1),
        ("vagott", vagas, 0, 0),
        ("vagott-forgatott", vagas, 1, 0),
    ] {
        let sorok = format!("{vagas}rotate=rotate({forgatas})\r\nflipped=flipped({tukrozes})\r\n");
        mappa.ini(&format!("[a.jpg]\r\n{sorok}"))?;
        let nelkule = mappa.belyeg(&foto, &format!("{nev}-nelkul"))?;
        mappa.ini(&format!("[a.jpg]\r\n{sorok}{felirat}"))?;
        let vele = mappa.belyeg(&foto, &format!("{nev}-vele"))?;
        // visszafordítva a felirat a forgatás előtti kép (x; y) arányos pontján, vízszintesen áll
        let vissza = |kep: RgbImage| {
            let tukrozetlen = forgat_es_tukroz(kep.into(), 0, tukrozes);
            rgb(forgat_es_tukroz(tukrozetlen, 4 - forgatas, 0))
        };
        let (vele, nelkule) = (vissza(vele)?, vissza(nelkule)?);
        assert_eq!(vele.dimensions(), (144, 108), "{nev}");
        let (x, y, szel, mag) =
            elteres_doboza(&vele, &nelkule).ok_or_else(|| format!("{nev}: nincs felirat"))?;
        let (bal, teto, betu) = (14.4, 21.6, 0.12 * 108.0);
        let hely = format!("{nev}: {x},{y},{szel}x{mag}");
        assert!((bal - 2.0..=bal + 4.0).contains(&f64::from(x)), "{hely}");
        assert!(
            (teto - 1.0..=teto + 0.5 * betu).contains(&f64::from(y)),
            "{hely}"
        );
        assert!(szel > 2 * mag, "nem vízszintes: {hely}");
        assert!(f64::from(mag) <= 1.3 * betu, "{hely}");
    }
    Ok(())
}

/// Az eredeti Picasában elforgatott képre írt, majd még egyszer elforgatott felirat
/// (picasa-colab-jobs #969): a `text=` sora -90 fokot tárol, a bélyegképen fentről lefelé fut.
#[test]
fn a_forgatott_kepre_irt_felirat_az_eredeti_picasa_iranyaban_fut_813() -> Result<(), String> {
    let mappa = Mappa::uj("forgatott-eredeti")?;
    let foto = mappa.kep("a.jpg", &RgbImage::from_pixel(768, 512, Rgb([40, 40, 60])))?;
    mappa.ini("[a.jpg]\r\nrotate=rotate(2)\r\n")?;
    let nelkule = mappa.belyeg(&foto, "nelkul")?;
    let text = "text=1;133;11;FELIRAT abc;Times;0.451823,0.658203,0.050000,-1.570796;v1,\
                4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,400,0,49152;;";
    mappa.ini(&format!(
        "[a.jpg]\r\nrotate=rotate(2)\r\n{text}\r\ntextactive=1\r\n"
    ))?;
    let vele = mappa.belyeg(&foto, "vele")?;
    assert_eq!(vele.dimensions(), (144, 96));
    let (x, y, szel, mag) = elteres_doboza(&vele, &nelkule).ok_or("nincs felirat")?;
    let hely = format!("{x},{y},{szel}x{mag}");
    // az eredeti kivágásán a felirat a 73-77. oszlopban, a 33-61. sorban áll (a doboz a mentett
    // pont körül fordul, #843); a betűtípus más, ezért pár képpont a tűrés
    assert!((72..=75).contains(&x) && x + szel <= 80, "{hely}");
    assert!(
        (30..=36).contains(&y) && (57..=64).contains(&(y + mag)) && mag > 2 * szel,
        "{hely}"
    );
    Ok(())
}

#[test]
fn ezer_felirat_nelkuli_kep_kulcsa_a_main_belivel_azonos_813() -> Result<(), String> {
    let mappa = Mappa::uj("kulcsok")?;
    let ini = picasa_ini()?;
    let text = ini
        .lines()
        .find(|sor| sor.starts_with("text="))
        .ok_or("nincs text= sor a mérés ini-jében")?;
    let sorok: String = (0..1000)
        .map(|i| {
            let sor = match i % 5 {
                0 => "star=yes".to_owned(),
                1 => "rotate=rotate(1)".to_owned(),
                2 => "filters=bw=1;".to_owned(),
                3 => format!("textactive=0\r\n{text}"),
                _ => "text=hibas".to_owned(),
            };
            format!("[k{i}.jpg]\r\n{sor}\r\n")
        })
        .collect();
    mappa.ini(&sorok)?;
    let szerkesztesek = Szerkesztesek::uj();
    let gy = Path::new("gy");
    let mut azonos = 0;
    for i in 0..1000u64 {
        let foto = Foto {
            ut: mappa.0.join(format!("keptar/k{i}.jpg")),
            meret: 1000 + i,
            mtime_ns: i128::from(i) + 7,
        };
        let szerkesztes = szerkesztesek.olvas(&foto.ut);
        // a main képlete: a gyorstár nevében csak a hatályos lépések kulcsa van
        let lanc: String = tenyleges_lepesek(if i % 5 == 2 { "bw=1;" } else { "" }, None)
            .iter()
            .map(|l| format!("{}={};", l.nev, l.parameterek.join(",")))
            .collect();
        let fajl = belyegkep::gyorstar_ut_lanccal(gy, &foto.ut, foto.meret, foto.mtime_ns, &lanc);
        let forgatas = if i % 5 == 1 { "r=1;" } else { "" };
        if gyorstar_ut(&foto, gy, &szerkesztes) == fajl
            && szerkesztes.kulcs() == format!("{lanc}{forgatas}")
        {
            azonos += 1;
        }
    }
    writeln!(
        std::io::stdout(),
        "MERES: felirat-nelkuli-kulcs azonos={azonos}/1000"
    )
    .map_err(|h| h.to_string())?;
    assert_eq!(azonos, 1000);
    Ok(())
}
