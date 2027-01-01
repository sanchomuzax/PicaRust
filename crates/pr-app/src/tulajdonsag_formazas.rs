//! A Tulajdonságok panel (#905) sorainak és értékeinek PicasaPy-hű formázása.
//!
//! A modul kizárólag memóriában formáz; a fájl- és `.picasa.ini`-olvasást a háttérmunkás végzi.

use std::collections::{HashMap, HashSet};

use pr_index::AllapotAdat;
use pr_meta::tulajdonsag::{Feheregyensuly, TulajdonsagMetaadat};
use pr_meta::video::VideoMetadata;

/// A Tulajdonságok panel bemenete egyetlen kijelölt vagy nézett elemhez.
#[derive(Debug, Clone)]
pub struct TulajdonsagForras {
    pub ut: String,
    pub meret: u64,
    pub fajl_elerheto: bool,
    pub allapot: Option<AllapotAdat>,
    pub fajl_ido_tartalek: Option<String>,
    pub video: Option<VideoMetadata>,
    pub meta: Option<TulajdonsagMetaadat>,
    pub szemelyek_ini: Vec<String>,
}

/// Előállítja a Tulajdonságok panel `(címke, érték)` sorait a PicasaPy `properties.xml` sorrendjében.
pub fn tulajdonsag_sorok(forras: &TulajdonsagForras) -> Vec<(String, String)> {
    let mut sorok = Vec::new();
    // az eredeti Picasa magyar feliratai: a fájl helye Hely, a kulcsszavak Címkék
    sorok.push(("Hely".to_owned(), forras.ut.clone()));
    let fajlmeret = forras.allapot.as_ref().map_or(forras.meret, |a| a.meret);
    sorok.push(("Fájlméret".to_owned(), meretszoveg(fajlmeret)));

    if let Some((Some(szel), Some(mag))) = forras
        .allapot
        .as_ref()
        .map(|a| (a.szelesseg, a.magassag))
        .filter(|(s, m)| s.is_some_and(|v| v > 0) && m.is_some_and(|v| v > 0))
    {
        sorok.push(("Méretek".to_owned(), format!("{szel}x{mag} képpont")));
    }

    if let Some(video) = forras.video.as_ref() {
        if let Some(fmt) = video.movie_format.as_deref().filter(|s| !s.is_empty()) {
            sorok.push(("Mozgófilm adatai".to_owned(), fmt.to_owned()));
        }
        if let Some(rate) = video.frame_rate.filter(|r| r.is_finite()) {
            let ertek = qt_g(rate, 6).replace('.', ",");
            sorok.push(("Képkockasebesség".to_owned(), format!("{ertek} fps")));
        }
        if let Some(sec) = video.duration_seconds.filter(|s| s.is_finite()) {
            sorok.push(("Mozgófilm hossza".to_owned(), video_hossz_szoveg(sec)));
        }
        return sorok;
    }

    let meta = forras.meta.as_ref();
    if let Some(v) = meta
        .and_then(|m| m.make.as_deref())
        .filter(|s| !s.is_empty())
    {
        sorok.push(("Fényképezőgép gyártmánya".to_owned(), v.to_owned()));
    }
    if let Some(v) = meta
        .and_then(|m| m.model.as_deref())
        .filter(|s| !s.is_empty())
    {
        sorok.push(("Fényképezőgép típusa".to_owned(), v.to_owned()));
    }

    let camera_date_iso = felveteli_datum_forras(forras.allapot.as_ref(), meta);
    if let Some(datum) = camera_date_iso.as_deref().and_then(rovid_datum_perc) {
        sorok.push(("Fényképezőgép dátuma".to_owned(), datum));
    }
    if let Some(datum) = meta
        .and_then(|m| m.datetime_digitized.as_deref())
        .and_then(rovid_datum_perc)
    {
        sorok.push(("Digitalizálás dátuma".to_owned(), datum));
    }
    if let Some(datum) = meta
        .and_then(|m| m.datetime_modified.as_deref())
        .and_then(rovid_datum_perc)
    {
        sorok.push(("Módosítás dátuma".to_owned(), datum));
    }
    if let Some(datum) = fajl_datuma_szoveg(forras) {
        sorok.push(("Fájl dátuma".to_owned(), datum));
    }
    if let Some(felirat) = meta.and_then(|m| m.orientation).and_then(tajolas_szoveg) {
        sorok.push(("Tájolás".to_owned(), felirat.to_owned()));
    }
    if let Some(villant) = meta.and_then(|m| m.flash_fired) {
        let szoveg = if villant { "Villant" } else { "Nem villant" };
        sorok.push(("Vaku".to_owned(), szoveg.to_owned()));
    }
    if let Some(v) = meta
        .and_then(|m| m.lens.as_deref())
        .filter(|s| !s.is_empty())
    {
        sorok.push(("Objektív".to_owned(), v.to_owned()));
    }
    if let Some(v) = meta
        .and_then(|m| m.focal_mm)
        .filter(|v| *v != 0.0 && v.is_finite())
    {
        sorok.push(("Fókusztávolság".to_owned(), format!("{} mm", qt_g(v, 4))));
    }
    if let Some(v) = meta.and_then(|m| m.focal_35mm).filter(|v| *v > 0) {
        sorok.push((
            "Fókusztávolság 35 mm-es filmen".to_owned(),
            format!("{v} mm"),
        ));
    }
    if let Some(v) = meta
        .and_then(|m| m.ccd_width)
        .filter(|v| *v != 0.0 && v.is_finite())
    {
        sorok.push(("CCD szélessége".to_owned(), picasa_szam(v)));
    }
    if let Some(v) = meta
        .and_then(|m| m.exposure_seconds)
        .filter(|v| *v != 0.0 && v.is_finite())
    {
        sorok.push(("Exponálási idő".to_owned(), expozicio_szoveg(v)));
    }
    if let Some(v) = meta.and_then(|m| m.aperture_apex).filter(|v| v.is_finite()) {
        sorok.push(("Rekesz".to_owned(), picasa_szam(v)));
    }
    if let Some(v) = meta
        .and_then(|m| m.f_number)
        .filter(|v| *v != 0.0 && v.is_finite())
    {
        sorok.push(("F-érték".to_owned(), format!("f/{}", qt_g(v, 3))));
    }
    if let Some(v) = meta
        .and_then(|m| m.subject_distance_m)
        .filter(|v| *v != 0.0 && v.is_finite())
    {
        sorok.push(("Téma távolsága".to_owned(), format!("{} m", qt_g(v, 3))));
    }
    if let Some(iso) = meta.and_then(|m| m.iso).filter(|v| *v != 0) {
        sorok.push(("ISO".to_owned(), iso.to_string()));
    }
    if let Some(wb) = meta.and_then(|m| m.white_balance) {
        let szoveg = match wb {
            Feheregyensuly::Auto => "Automatikus".to_owned(),
            Feheregyensuly::Manual => "Kézi".to_owned(),
            Feheregyensuly::Kod(k) => k.to_string(),
        };
        sorok.push(("Fehéregyensúly".to_owned(), szoveg));
    }
    if let Some(v) = meta
        .and_then(|m| m.metering_mode)
        .and_then(fenymeres_szoveg)
    {
        sorok.push(("Fénymérés módja".to_owned(), v.to_owned()));
    }
    if let Some(v) = meta
        .and_then(|m| m.exposure_program)
        .and_then(program_szoveg)
    {
        sorok.push(("Exponálási program".to_owned(), v.to_owned()));
    }
    if let Some(kod) = meta.and_then(|m| m.compression) {
        sorok.push(("Tömörítés".to_owned(), tomorites_szoveg(kod)));
    }
    if let Some(v) = meta.and_then(|m| m.color_space).and_then(szinter_szoveg) {
        sorok.push(("Színtér".to_owned(), v.to_owned()));
    }
    if meta.is_some_and(|m| m.has_icc_profile) {
        sorok.push(("ICC-profil".to_owned(), "Beágyazott".to_owned()));
    }
    if meta.is_some_and(|m| m.has_embedded_thumbnail) {
        sorok.push(("Beágyazott bélyegkép".to_owned(), "Igen".to_owned()));
    }
    if let Some(q) = meta
        .and_then(|m| m.jpeg_quality.as_deref())
        .filter(|s| !s.is_empty())
    {
        sorok.push(("JPEG minőség".to_owned(), q.to_owned()));
    }
    if let Some(kw) = kulcsszavak_szoveg(forras.allapot.as_ref()) {
        sorok.push(("Címkék".to_owned(), kw));
    }
    if let Some(szemelyek) = szemelycimkek_szoveg(forras, meta) {
        sorok.push(("Személycímkék".to_owned(), szemelyek));
    }
    if let Some(lat) = meta.and_then(|m| m.latitude).filter(|v| v.is_finite()) {
        sorok.push(("GPS - földrajzi szélesség".to_owned(), format!("{lat:.6}")));
    }
    if let Some(lon) = meta.and_then(|m| m.longitude).filter(|v| v.is_finite()) {
        sorok.push(("GPS - földrajzi hosszúság".to_owned(), format!("{lon:.6}")));
    }
    if let Some(alt) = meta.and_then(|m| m.altitude_m).filter(|v| v.is_finite()) {
        sorok.push(("GPS - magasság".to_owned(), format!("{} m", qt_g(alt, 5))));
    }
    if let Some(uid) = meta
        .and_then(|m| m.image_unique_id.as_deref())
        .filter(|s| !s.is_empty())
    {
        sorok.push(("Egyedi azonosító".to_owned(), uid.to_owned()));
    }
    sorok
}

fn felveteli_datum_forras<'a>(
    allapot: Option<&'a AllapotAdat>,
    meta: Option<&'a TulajdonsagMetaadat>,
) -> Option<String> {
    let orig = meta.and_then(|m| m.datetime_original.as_deref());
    let modified = meta.and_then(|m| m.datetime_modified.as_deref());
    if let Some(idx_datum) = allapot
        .and_then(|a| a.felveteli_ido.as_deref())
        .filter(|s| !s.is_empty())
    {
        if orig.is_some() || Some(idx_datum) != modified {
            return Some(idx_datum.to_owned());
        }
    }
    orig.map(str::to_owned)
}

/// A PicasaPy `photo_date`-je: az index felvételi ideje (benne a kézzel átírt dátum), a be nem
/// olvasott képnél a fájl EXIF-dátuma, és csak ezek nélkül a befagyasztott, végül az élő fájlidő.
fn fajl_datuma_szoveg(forras: &TulajdonsagForras) -> Option<String> {
    if !forras.fajl_elerheto {
        return None;
    }
    let allapot = forras.allapot.as_ref();
    let nem_ures = |s: &&str| !s.is_empty();
    let indexelt = allapot
        .and_then(|a| a.felveteli_ido.as_deref())
        .filter(nem_ures);
    let felvetel = forras.meta.as_ref().and_then(|m| {
        m.datetime_original
            .as_deref()
            .or(m.datetime_modified.as_deref())
    });
    let fajl_ido = allapot
        .filter(|a| a.fajl_ido_pozitiv)
        .and_then(|a| a.fajl_ido.as_deref())
        .filter(nem_ures);
    let forras_iso = indexelt
        .or(felvetel)
        .or(fajl_ido)
        .or(forras.fajl_ido_tartalek.as_deref())?;
    fajl_datum_masodperccel(forras_iso)
}

fn kulcsszavak_szoveg(allapot: Option<&AllapotAdat>) -> Option<String> {
    let nyers = allapot?.kulcsszavak.as_deref()?;
    let elemek: Vec<&str> = nyers
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    (!elemek.is_empty()).then(|| elemek.join(", "))
}

fn szemelycimkek_szoveg(
    forras: &TulajdonsagForras,
    meta: Option<&TulajdonsagMetaadat>,
) -> Option<String> {
    let nevek: &[String] = if !forras.szemelyek_ini.is_empty() {
        &forras.szemelyek_ini
    } else {
        meta.map(|m| m.xmp_people.as_slice())
            .filter(|s| !s.is_empty())?
    };
    let mut darab = HashMap::<&str, usize>::new();
    let mut sorrend = Vec::<&str>::new();
    for nev in nevek {
        let tiszta = nev.trim();
        if tiszta.is_empty() {
            continue;
        }
        let szamlalo = darab.entry(tiszta).or_insert(0);
        if *szamlalo == 0 {
            sorrend.push(tiszta);
        }
        *szamlalo += 1;
    }
    if sorrend.is_empty() {
        return None;
    }
    let formazott: Vec<String> = sorrend
        .into_iter()
        .map(|nev| match darab.get(nev).copied().unwrap_or(1) {
            1 => nev.to_owned(),
            n => format!("{nev} ({n})"),
        })
        .collect();
    Some(formazott.join(", "))
}

/// A kijelölés kulcsszavai a PicasaPy `keywordsOfRows` rendje szerint: képenként egyszer
/// számolva, gyakoriság, majd az ASCII-ban kisbetűsített név szerint csökkenőben; a
/// megjelenő írásmód az elsőként látott.
pub fn kulcsszavak_osszesitese(listak: &[&str]) -> String {
    let mut latott: HashMap<String, (&str, usize)> = HashMap::new();
    for lista in listak {
        let mut kepen: HashSet<String> = HashSet::new();
        for szo in lista.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let hajtott = szo.to_ascii_lowercase();
            if kepen.insert(hajtott.clone()) {
                latott.entry(hajtott).or_insert((szo, 0)).1 += 1;
            }
        }
    }
    let mut rendezett: Vec<(usize, String, &str)> = latott
        .into_iter()
        .map(|(hajtott, (szo, db))| (db, hajtott, szo))
        .collect();
    rendezett.sort_by(|a, b| (b.0, &b.1).cmp(&(a.0, &a.1)));
    rendezett
        .into_iter()
        .map(|(_, _, szo)| szo)
        .collect::<Vec<_>>()
        .join(", ")
}

fn meretszoveg(bajt: u64) -> String {
    let mut oszto = 1_u64;
    for (egyseg, tizedes) in [("bájt", 0), ("KB", 0), ("MB", 1), ("GB", 1)] {
        if bajt < oszto * 1024 {
            let ertek = bajt as f64 / oszto as f64;
            return format!("{ertek:.tizedes$} {egyseg}").replace('.', ",");
        }
        oszto *= 1024;
    }
    let ertek = bajt as f64 / oszto as f64;
    format!("{ertek:.1} TB").replace('.', ",")
}

fn video_hossz_szoveg(masodperc: f64) -> String {
    let osszes = masodperc.max(0.0).round_ties_even() as u64;
    let ora = osszes / 3600;
    let maradek = osszes % 3600;
    let perc = maradek / 60;
    let mp = maradek % 60;
    if ora > 0 {
        format!("{ora}:{perc:02}:{mp:02}")
    } else {
        format!("{perc}:{mp:02}")
    }
}

fn expozicio_szoveg(masodperc: f64) -> String {
    if masodperc > 0.0 && masodperc < 1.0 {
        format!("1/{} s", (1.0 / masodperc).round_ties_even() as i64)
    } else {
        format!("{masodperc:.1} s")
    }
}

fn bontott_idopont(iso: &str) -> Option<(u32, u8, u8, u8, u8, u8)> {
    let (datum, napszak) = iso.split_once('T')?;
    let mut d = datum.split('-');
    let ev: u32 = d.next()?.parse().ok()?;
    let honap: u8 = d.next()?.parse().ok()?;
    let nap: u8 = d.next()?.parse().ok()?;
    if d.next().is_some() || ev == 0 || !(1..=12).contains(&honap) || !(1..=31).contains(&nap) {
        return None;
    }
    let mut t = napszak.split(':');
    let ora: u8 = t.next()?.parse().ok()?;
    let perc: u8 = t.next()?.parse().ok()?;
    let mp_resz = t.next().unwrap_or("0");
    let mp: u8 = mp_resz.split('.').next()?.parse().ok()?;
    if ora >= 24 || perc >= 60 || mp >= 60 {
        return None;
    }
    Some((ev, honap, nap, ora, perc, mp))
}

fn rovid_datum_perc(iso: &str) -> Option<String> {
    let (ev, honap, nap, ora, perc, _) = bontott_idopont(iso)?;
    Some(format!("{ev:04}. {honap:02}. {nap:02}. {ora}:{perc:02}"))
}

fn fajl_datum_masodperccel(iso: &str) -> Option<String> {
    let (ev, honap, nap, ora, perc, mp) = bontott_idopont(iso)?;
    if ora == 0 && perc == 0 && mp == 0 {
        Some(format!("{ev:04}. {honap:02}. {nap:02}."))
    } else {
        Some(format!(
            "{ev:04}. {honap:02}. {nap:02}. {ora}:{perc:02}:{mp:02}"
        ))
    }
}

/// Az eredeti CRT `_vsnprintf` `0x0040fed0` formázója: `%.3g`, ha `0.01 <= v <= 999`, egyébként `%g`,
/// fél értéknél a nullától el kerekítve.
pub fn picasa_szam(ertek: f64) -> String {
    if !ertek.is_finite() {
        return format!("{ertek}");
    }
    if ertek == 0.0 {
        return "0".to_owned();
    }
    let pontossag = if (0.01..=999.0).contains(&ertek) {
        3
    } else {
        6
    };
    crt_g(ertek, pontossag, true)
}

/// A Qt `QLocale::c().toString(v, 'g', prec)` formátuma.
pub fn qt_g(ertek: f64, pontossag: usize) -> String {
    if !ertek.is_finite() {
        return format!("{ertek}");
    }
    if ertek == 0.0 {
        return "0".to_owned();
    }
    crt_g(ertek, pontossag, false)
}

fn crt_g(ertek: f64, pontossag: usize, fel_nullatol_el: bool) -> String {
    let elojel = if ertek < 0.0 { "-" } else { "" };
    let nyers = format!("{:.16e}", ertek.abs());
    let Some((mantissza_resz, exp_resz)) = nyers.split_once('e') else {
        return ertek.to_string();
    };
    let mut exp: i32 = exp_resz.parse().unwrap_or(0);
    let mut jegyek: Vec<u8> = mantissza_resz
        .bytes()
        .filter(|b| b.is_ascii_digit())
        .map(|b| b - b'0')
        .collect();
    if jegyek.len() < pontossag {
        jegyek.resize(pontossag, 0);
    }

    if let Some(&kov) = jegyek.get(pontossag) {
        let felfele = if fel_nullatol_el {
            kov >= 5
        } else {
            let van_tobb = jegyek[pontossag + 1..].iter().any(|&d| d > 0);
            kov > 5 || (kov == 5 && (van_tobb || jegyek[pontossag - 1] % 2 == 1))
        };
        if felfele {
            let mut atvitel = 1u8;
            for d in jegyek[..pontossag].iter_mut().rev() {
                let osszeg = *d + atvitel;
                *d = osszeg % 10;
                atvitel = osszeg / 10;
                if atvitel == 0 {
                    break;
                }
            }
            if atvitel > 0 {
                jegyek.insert(0, 1);
                exp += 1;
            }
        }
    }
    jegyek.truncate(pontossag);

    if (-4..pontossag as i32).contains(&exp) {
        let mut s = String::from(elojel);
        if exp < 0 {
            s.push_str("0.");
            for _ in 0..((-exp - 1) as usize) {
                s.push('0');
            }
            for &d in &jegyek {
                s.push(char::from(b'0' + d));
            }
        } else {
            let egesz_db = (exp + 1) as usize;
            for (i, &d) in jegyek.iter().enumerate() {
                if i == egesz_db {
                    s.push('.');
                }
                s.push(char::from(b'0' + d));
            }
            for _ in jegyek.len()..egesz_db {
                s.push('0');
            }
        }
        vagd_nullak(s)
    } else {
        let mut mantissza = String::new();
        for (i, &d) in jegyek.iter().enumerate() {
            if i == 1 {
                mantissza.push('.');
            }
            mantissza.push(char::from(b'0' + d));
        }
        let mantissza = vagd_nullak(mantissza);
        let exp_jel = if exp < 0 { '-' } else { '+' };
        let exp_szelesseg = if fel_nullatol_el { 3 } else { 2 };
        let exp_szoveg = format!("{:0exp_szelesseg$}", exp.abs());
        format!("{elojel}{mantissza}e{exp_jel}{exp_szoveg}")
    }
}

fn vagd_nullak(mut s: String) -> String {
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    s
}

fn tajolas_szoveg(kod: u8) -> Option<&'static str> {
    Some(match kod {
        1 => "Normál",
        2 => "Tükrözött",
        3 => "180°-kal forgatva",
        4 => "Tükrözve és 180°-kal forgatva",
        5 => "Tükrözve és 90°-kal balra forgatva",
        6 => "90°-kal jobbra forgatva",
        7 => "Tükrözve és 90°-kal jobbra forgatva",
        8 => "90°-kal balra forgatva",
        _ => return None,
    })
}

fn fenymeres_szoveg(kod: i64) -> Option<&'static str> {
    Some(match kod {
        0 => "Ismeretlen",
        1 => "Átlag",
        2 => "Középsúlyos",
        3 => "Pontszerű",
        4 => "Többpontos",
        5 => "Mátrix",
        6 => "Részleges",
        255 => "Egyéb",
        _ => return None,
    })
}

fn program_szoveg(kod: i64) -> Option<&'static str> {
    Some(match kod {
        0 => "Nincs megadva",
        1 => "Kézi",
        2 => "Normál program",
        3 => "Rekesz-előválasztásos mód",
        4 => "Záridő-előválasztásos mód",
        5 => "Kreatív",
        6 => "Akció program",
        7 => "Álló",
        8 => "Fekvő",
        _ => return None,
    })
}

fn szinter_szoveg(kod: i64) -> Option<&'static str> {
    Some(match kod {
        1 => "sRGB",
        0xFFFF => "Kalibrálatlan",
        _ => return None,
    })
}

fn tomorites_szoveg(kod: i64) -> String {
    match kod {
        0 => "Tömörítetlen",
        1 => "CCITT 1D",
        3 => "T4/Group 3 fax",
        4 => "T6/Group 4 fax",
        5 => "LZW",
        6 => "JPEG (régi típusú)",
        7 | 99 => "JPEG",
        8 => "Adobe Deflate",
        9 => "JBIG B&W",
        10 => "JBIG színes",
        262 => "Kodak 262",
        32766 => "Következő",
        32767 => "Sony ARW-tömörítésű",
        32769 => "Epson ERF-tömörítésű",
        32773 => "PackBits",
        32809 => "Thunderscan",
        32867 => "Kodak KDC-tömörítésű",
        32895 => "IT8CTPAD",
        32896 => "IT8LW",
        32897 => "IT8MP",
        32898 => "IT8BL",
        32908 => "PixarFilm",
        32909 => "PixarLog",
        32946 => "Veszteség nélküli tömörítés",
        32947 => "DCS",
        34661 => "JBIG",
        34676 => "SGILog",
        34677 => "SGILog24",
        34712 => "JPEG 2000",
        34713 => "Nikon NEF-tömörítésű",
        34718 => "MDI bináris szintű kodek",
        34719 => "MDI progresszív transzformációs kodek",
        34720 => "MDI-vektor",
        65000 => "Kodak DCR-tömörítésű",
        65535 => "Pentax PEF-tömörítésű",
        mas => return mas.to_string(),
    }
    .to_owned()
}

/// Feloldja egy kép `.picasa.ini`-beli nevesített arcait a `contacts.xml` és a `[Contacts2]` alapján.
pub fn ini_szemelyek(
    dokumentum: &pr_ini::IniDocument,
    fajlnev: &str,
    kozponti_nevek: &HashMap<String, String>,
) -> Vec<String> {
    let Some(faces_raw) = dokumentum
        .section(fajlnev)
        .and_then(|s| s.get("faces"))
        .filter(|s| !s.is_empty())
    else {
        return Vec::new();
    };
    let mut helyi_nevek: HashMap<String, String> = dokumentum
        .section("Contacts2")
        .map(|s| {
            s.items()
                .filter_map(|(id, ertek)| {
                    let mut mezok = ertek.split(';');
                    let nev = mezok.next()?.trim();
                    let _email = mezok.next()?;
                    let _gaia = mezok.next()?;
                    (mezok.next().is_none() && !nev.is_empty())
                        .then(|| (id.to_ascii_lowercase(), nev.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default();
    for (id, nev) in kozponti_nevek {
        helyi_nevek.insert(id.clone(), nev.clone());
    }
    let mut nevek = Vec::new();
    for bejegyzes in faces_raw.split(';') {
        let Some((rect, id)) = bejegyzes.split_once(',') else {
            continue;
        };
        let Some(hex) = rect
            .strip_prefix("rect64(")
            .and_then(|rect| rect.strip_suffix(')'))
        else {
            continue;
        };
        let id = id.trim().to_ascii_lowercase();
        if !(1..=16).contains(&hex.len())
            || !hex.bytes().all(|b| b.is_ascii_hexdigit())
            || !(1..=16).contains(&id.len())
            || !id.bytes().all(|b| b.is_ascii_hexdigit())
            || id.trim_matches('0').is_empty()
            || id == "ffffffffffffffff"
        {
            continue;
        }
        if let Some(nev) = helyi_nevek.get(&id).filter(|s| !s.is_empty()) {
            nevek.push(nev.clone());
        }
    }
    nevek
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn forras() -> TulajdonsagForras {
        TulajdonsagForras {
            ut: "album/kep.jpg".to_owned(),
            meret: 2048,
            fajl_elerheto: true,
            allapot: Some(AllapotAdat::default()),
            fajl_ido_tartalek: None,
            video: None,
            meta: Some(TulajdonsagMetaadat::default()),
            szemelyek_ini: Vec::new(),
        }
    }

    #[test]
    fn a_sorok_a_picasapy_panel_feliratait_es_sorrendjet_kovetik() {
        let mut forras = forras();
        let allapot = AllapotAdat {
            meret: 2048,
            szelesseg: Some(320),
            magassag: Some(240),
            kulcsszavak: Some("cimke-a".to_owned()),
            ..AllapotAdat::default()
        };
        forras.allapot = Some(allapot);

        let sorok = tulajdonsag_sorok(&forras);

        assert_eq!(sorok[0], ("Hely".to_owned(), "album/kep.jpg".to_owned()));
        assert_eq!(sorok[1], ("Fájlméret".to_owned(), "2 KB".to_owned()));
        assert_eq!(
            sorok[2],
            ("Méretek".to_owned(), "320x240 képpont".to_owned())
        );
        assert_eq!(
            sorok.last(),
            Some(&("Címkék".to_owned(), "cimke-a".to_owned()))
        );
    }

    #[test]
    fn a_fajldatum_az_exif_felvetel_idot_hasznalja_az_indexelt_fajlido_elott() {
        let mut forras = forras();
        let allapot = AllapotAdat {
            fajl_ido: Some("2019-02-03T04:05:06".to_owned()),
            fajl_ido_pozitiv: true,
            ..AllapotAdat::default()
        };
        forras.allapot = Some(allapot);
        let meta = TulajdonsagMetaadat {
            datetime_original: Some("2024-07-15T14:30:45".to_owned()),
            ..TulajdonsagMetaadat::default()
        };
        forras.meta = Some(meta);

        let sorok = tulajdonsag_sorok(&forras);
        assert!(sorok.contains(&(
            "Fájl dátuma".to_owned(),
            "2024. 07. 15. 14:30:45".to_owned()
        )));

        forras.meta = Some(TulajdonsagMetaadat::default());
        let sorok = tulajdonsag_sorok(&forras);
        assert!(sorok.contains(&("Fájl dátuma".to_owned(), "2019. 02. 03. 4:05:06".to_owned())));
    }

    #[test]
    fn a_kezzel_atirt_datum_a_fajl_datuma_sorban_is_latszik() {
        let mut forras = forras();
        forras.allapot = Some(AllapotAdat {
            felveteli_ido: Some("2021-05-06T07:08:09".to_owned()),
            fajl_ido: Some("2019-02-03T04:05:06".to_owned()),
            fajl_ido_pozitiv: true,
            ..AllapotAdat::default()
        });
        let vart = ("Fájl dátuma".to_owned(), "2021. 05. 06. 7:08:09".to_owned());

        // EXIF nélküli kép, majd olyan, amelynek a fájljában a régi dátum maradt
        forras.meta = Some(TulajdonsagMetaadat::default());
        assert!(tulajdonsag_sorok(&forras).contains(&vart));
        forras.meta = Some(TulajdonsagMetaadat {
            datetime_original: Some("2024-07-15T14:30:45".to_owned()),
            ..TulajdonsagMetaadat::default()
        });
        assert!(tulajdonsag_sorok(&forras).contains(&vart));
    }

    #[test]
    fn a_picasapy_kerekites_feleknel_parosra_kerekit() {
        assert_eq!(video_hossz_szoveg(2.5), "0:02");
    }

    #[test]
    fn az_expozicios_tort_feleknel_parosra_kerekit() {
        assert_eq!(expozicio_szoveg(0.4), "1/2 s");
    }

    #[test]
    fn az_arcnevek_kihagyjak_a_hibas_rectet_es_azonositot() {
        let dokumentum = pr_ini::IniDocument::parse(
            b"[kep.jpg]\nfaces=rect64(zz),badid;rect64(1),nothex;rect64(1),0123456789abcdef\n\
              [Contacts2]\nbadid=Hibas teglalap;;\nnothex=Hibas azonosito;;\n\
              0123456789abcdef=Anna;;\n",
        );
        let nevek = dokumentum.map_or_else(
            |_| Vec::new(),
            |dokumentum| ini_szemelyek(&dokumentum, "kep.jpg", &HashMap::new()),
        );

        assert_eq!(nevek, ["Anna"]);
    }

    #[test]
    fn a_kijeloles_kulcsszavai_gyakorisag_majd_forditott_nevsor_szerint_allnak() {
        let listak = ["nyar, varos", "Varos,ablak", ""];
        assert_eq!(kulcsszavak_osszesitese(&listak), "varos, nyar, ablak");
    }

    #[test]
    fn a_qt_g_kitevoben_ket_szamjegyet_ir() {
        assert_eq!(qt_g(1e20, 3), "1e+20");
    }
}

#[cfg(test)]
#[path = "tulajdonsag_formazas_1115_tesztek.rs"]
mod formazas_1115;

#[cfg(test)]
#[path = "tulajdonsag_formazas_905_tesztek.rs"]
mod formazas_905;
