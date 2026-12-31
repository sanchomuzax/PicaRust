//! A rács szerkesztett bélyegképeinek próbái (#549).

use super::{belyegkep_szerkesztve, Szerkesztesek};
use crate::feladat::Sorban;
use crate::munkasok::{indit_belyegkep_szalak, Eredmeny, Foto, Munka};
use image::{ImageFormat, Rgb, RgbImage};
use pr_thumbs::belyegkep::{self, Pixelek};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::Duration;

const PIROS: [u8; 3] = [200, 40, 40];
const VARAKOZAS: Duration = Duration::from_secs(30);

struct Mappa(PathBuf);

impl Mappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nincs meg a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!("picarust-549-{nev}-{}", std::process::id()));
        if gyoker.exists() {
            std::fs::remove_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        Ok(Self(gyoker))
    }

    /// 400x300 képpontos, egyszínű piros JPEG.
    fn kep(&self, nev: &str) -> Result<Foto, String> {
        let ut = self.0.join(nev);
        RgbImage::from_pixel(400, 300, Rgb(PIROS))
            .save_with_format(&ut, ImageFormat::Jpeg)
            .map_err(|hiba| hiba.to_string())?;
        let adat = std::fs::metadata(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Foto {
            ut,
            meret: adat.len(),
            mtime_ns: pr_scan::modositasi_ido_ns(&adat),
        })
    }

    fn ini(&self, tartalom: &str) -> Result<(), String> {
        std::fs::write(self.0.join(".picasa.ini"), tartalom).map_err(|hiba| hiba.to_string())
    }

    fn ini_torlese(&self) -> Result<(), String> {
        std::fs::remove_file(self.0.join(".picasa.ini")).map_err(|hiba| hiba.to_string())
    }

    fn gyorstar(&self, nev: &str) -> PathBuf {
        self.0.join(nev)
    }
}

impl Drop for Mappa {
    fn drop(&mut self) {
        // a takarítás hibája nem buktatja a próbát
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn kulcs(foto: &Foto) -> String {
    Szerkesztesek::uj().olvas(&foto.ut).kulcs().to_string()
}

fn szerkesztett(mappa: &Mappa, foto: &Foto, gyorstar: &str) -> Result<Pixelek, String> {
    let szerkesztes = Szerkesztesek::uj().olvas(&foto.ut);
    belyegkep_szerkesztve(foto, &mappa.gyorstar(gyorstar), &szerkesztes, |_| {})
}

fn nyers(mappa: &Mappa, foto: &Foto) -> Result<Pixelek, String> {
    belyegkep::betolt_vagy_keszit(
        &foto.ut,
        foto.meret,
        foto.mtime_ns,
        &mappa.gyorstar("nyers"),
        |_| {},
    )
}

fn kozepe(kep: &Pixelek) -> [u8; 3] {
    let hely = ((kep.mag / 2) * kep.szel + kep.szel / 2) as usize * 3;
    [kep.rgb[hely], kep.rgb[hely + 1], kep.rgb[hely + 2]]
}

fn szurke(kep: &Pixelek) -> bool {
    let [r, g, b] = kozepe(kep);
    r.abs_diff(g) <= 3 && g.abs_diff(b) <= 3
}

#[test]
fn szerkesztes_nelkul_ures_a_kulcs_es_a_belyegkep_a_regi() -> Result<(), String> {
    let mappa = Mappa::uj("nincs")?;
    let foto = mappa.kep("a.jpg")?;
    assert_eq!(kulcs(&foto), "", "ini nélkül nincs szerkesztés");

    mappa.ini("[a.jpg]\r\nstar=yes\r\n")?;
    assert_eq!(kulcs(&foto), "", "filters nélkül nincs szerkesztés");

    mappa.ini("[a.jpg]\r\nfilters=crop64=1,000000008000ffff;\r\n")?;
    assert_eq!(kulcs(&foto), "", "crop= nélkül a crop64 nem vág");

    let uj = szerkesztett(&mappa, &foto, "uj")?;
    let regi = nyers(&mappa, &foto)?;
    assert_eq!((uj.szel, uj.mag), (regi.szel, regi.mag));
    assert_eq!(uj.rgb, regi.rgb);
    Ok(())
}

#[test]
fn a_kulonbozo_lancok_kulonbozo_kulcsot_adnak() -> Result<(), String> {
    let mappa = Mappa::uj("kulcs")?;
    let foto = mappa.kep("a.jpg")?;
    let mut kulcsok = Vec::new();
    for ini in [
        "[a.jpg]\r\nfilters=bw=1;\r\n",
        "[a.jpg]\r\nfilters=sepia=1;\r\n",
        "[a.jpg]\r\nfilters=crop64=1,000000008000ffff;\r\ncrop=rect64(000000008000ffff)\r\n",
        "[a.jpg]\r\nfilters=crop64=1,000000008000ffff;\r\ncrop=rect64(00000000ffff8000)\r\n",
    ] {
        mappa.ini(ini)?;
        kulcsok.push(kulcs(&foto));
    }
    for (i, egyik) in kulcsok.iter().enumerate() {
        assert!(!egyik.is_empty(), "{i}. lánc: üres kulcs");
        assert!(
            !kulcsok[i + 1..].contains(egyik),
            "{i}. lánc: ismétlődő kulcs"
        );
    }
    Ok(())
}

#[test]
fn a_belyegkep_a_lanccal_es_a_vagassal_keszul() -> Result<(), String> {
    let mappa = Mappa::uj("lanc")?;
    let foto = mappa.kep("a.jpg")?;

    mappa.ini("[a.jpg]\r\nfilters=bw=1;\r\n")?;
    let fekete_feher = szerkesztett(&mappa, &foto, "gy")?;
    assert!(szurke(&fekete_feher), "{:?}", kozepe(&fekete_feher));
    assert_eq!((fekete_feher.szel, fekete_feher.mag), (144, 108));

    mappa.ini(
        "[a.jpg]\r\nfilters=crop64=1,000000008000ffff;\r\ncrop=rect64(000000008000ffff)\r\n",
    )?;
    let vagott = szerkesztett(&mappa, &foto, "gy")?;
    assert_eq!((vagott.szel, vagott.mag), (96, 144));
    Ok(())
}

#[test]
fn a_retusalt_kep_belyegkepe_is_retusaltan_keszul() -> Result<(), String> {
    // Szürke kép fekete folttal középen; az ini retusfoltja a tiszta bal
    // oldalról javítja, ezért a rács bélyegképének közepe is szürke (#596).
    let mappa = Mappa::uj("retouch")?;
    let ut = mappa.0.join("a.png");
    let mut kep = RgbImage::from_pixel(400, 300, Rgb([180, 180, 180]));
    for y in 136..165 {
        for x in 186..215 {
            kep.put_pixel(x, y, Rgb([0, 0, 0]));
        }
    }
    kep.save_with_format(&ut, ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?;
    let adat = std::fs::metadata(&ut).map_err(|hiba| hiba.to_string())?;
    let foto = Foto {
        ut,
        meret: adat.len(),
        mtime_ns: pr_scan::modositasi_ido_ns(&adat),
    };
    assert!(
        kozepe(&nyers(&mappa, &foto)?)[0] < 40,
        "nyersen fekete a folt"
    );
    mappa.ini("[a.png]\r\nfilters=retouch=2,80008000400080001555;\r\n")?;
    let retusalt = szerkesztett(&mappa, &foto, "gy")?;
    assert!(
        kozepe(&retusalt)[0] > 160,
        "a bélyegkép közepe retusált: {:?}",
        kozepe(&retusalt)
    );
    Ok(())
}

#[test]
fn serult_lancnal_a_nyers_kep_jelenik_meg() -> Result<(), String> {
    let mappa = Mappa::uj("serult")?;
    let foto = mappa.kep("a.jpg")?;
    let regi = nyers(&mappa, &foto)?;
    // a gyorstár JPEG: bájtra egyezés csak frissen készült képek között várható
    for (sorszam, ini) in [
        "[a.jpg]\r\nfilters=NincsIlyen=1;bw=1;\r\n",
        "[a.jpg]\r\nfilters=;;=;###\r\n",
        "[a.jpg]\r\nfilters=bw\r\ncrop=rect64(zzzz)\r\n",
        "[a.jpg\r\nfilters=bw=1;\r\n",
    ]
    .into_iter()
    .enumerate()
    {
        mappa.ini(ini)?;
        let kep = szerkesztett(&mappa, &foto, &format!("gy{sorszam}"))?;
        assert_eq!(kep.rgb, regi.rgb, "{ini}");
    }
    Ok(())
}

#[test]
fn az_ini_valtozasa_es_torlese_utan_csak_az_erintett_kep_kap_munkat() -> Result<(), String> {
    let mappa = Mappa::uj("valtozas")?;
    let (a, b) = (mappa.kep("a.jpg")?, mappa.kep("b.jpg")?);
    let szerkesztesek = Szerkesztesek::uj();
    for (id, foto) in [(3, &a), (4, &b)] {
        let szerkesztes = szerkesztesek.olvas(&foto.ut);
        szerkesztesek.figyel(id, foto, &szerkesztes);
    }
    let erintett = || -> Vec<(usize, PathBuf, bool)> {
        szerkesztesek
            .valtozasok()
            .into_iter()
            .map(|m| (m.id, m.foto.ut, m.mutat))
            .collect()
    };
    assert!(erintett().is_empty(), "változás nélkül nincs munka");

    mappa.ini("[a.jpg]\r\nfilters=bw=1;\r\n")?;
    assert_eq!(erintett(), vec![(3, a.ut.clone(), true)]);
    assert!(erintett().is_empty(), "ugyanaz a változás egyszer jár");

    mappa.ini("[a.jpg]\r\nfilters=bw=1;\r\n[b.jpg]\r\nstar=yes\r\n")?;
    assert!(erintett().is_empty(), "a csillag nem szerkesztés");

    mappa.ini_torlese()?;
    assert_eq!(erintett(), vec![(3, a.ut.clone(), true)]);
    Ok(())
}

#[test]
fn a_kozben_elavult_eredmeny_nem_kuldheto_el() -> Result<(), String> {
    let mappa = Mappa::uj("elavult")?;
    let foto = mappa.kep("a.jpg")?;
    let szerkesztesek = Szerkesztesek::uj();
    let regi = szerkesztesek.olvas(&foto.ut);
    szerkesztesek.figyel(1, &foto, &regi);
    assert_eq!(
        szerkesztesek.ha_ervenyes(&foto.ut, regi.kulcs(), false, || 1),
        Some(1)
    );

    mappa.ini("[a.jpg]\r\nfilters=bw=1;\r\n")?;
    assert_eq!(szerkesztesek.valtozasok().len(), 1);
    assert_eq!(
        szerkesztesek.ha_ervenyes(&foto.ut, regi.kulcs(), false, || 1),
        None,
        "a régi kulccsal készült kép nem írhatja felül az újat"
    );
    Ok(())
}

#[test]
fn a_figyelt_kepek_szama_korlatos_es_a_legregebbi_esik_ki() -> Result<(), String> {
    let mappa = Mappa::uj("korlat")?;
    let (regi, friss) = (mappa.kep("regi.jpg")?, mappa.kep("friss.jpg")?);
    let szerkesztesek = Szerkesztesek::uj();
    let figyel = |id: usize, foto: &Foto| {
        let szerkesztes = szerkesztesek.olvas(&foto.ut);
        szerkesztesek.figyel(id, foto, &szerkesztes);
    };
    figyel(1, &regi);
    figyel(2, &friss);
    for sorszam in 0..super::FIGYELT_HATAR - 1 {
        let tovabbi = Foto {
            ut: mappa.0.join(format!("tovabbi-{sorszam}.jpg")),
            meret: 1,
            mtime_ns: 1,
        };
        figyel(10 + sorszam, &tovabbi);
    }

    mappa.ini("[regi.jpg]\r\nfilters=bw=1;\r\n[friss.jpg]\r\nfilters=bw=1;\r\n")?;
    let erintett: Vec<usize> = szerkesztesek.valtozasok().iter().map(|m| m.id).collect();
    assert_eq!(erintett, vec![2], "a határon túli legrégebbi kép kiesett");
    Ok(())
}

fn kovetkezo(be: &Receiver<Eredmeny>) -> Result<(usize, Pixelek), String> {
    match be.recv_timeout(VARAKOZAS) {
        Ok(Eredmeny::Belyegkep {
            id, kep: Some(kep), ..
        }) => Ok((id, kep)),
        Ok(_) => Err("nem bélyegkép jött".to_string()),
        Err(hiba) => Err(format!("nem jött bélyegkép: {hiba}")),
    }
}

#[test]
fn a_racs_magatol_az_uj_kepet_kapja_az_ini_valtozasa_utan() -> Result<(), String> {
    let mappa = Mappa::uj("munkas")?;
    let (hatter, foto) = (mappa.kep("hatter.jpg")?, mappa.kep("a.jpg")?);
    mappa.ini("[hatter.jpg]\r\nfilters=sepia=1;\r\n")?;
    let gyorstar = mappa.gyorstar("gy");
    let hatter_szerkesztes = Szerkesztesek::uj().olvas(&hatter.ut);
    let hatter_ut = super::gyorstar_ut(&hatter, &gyorstar, &hatter_szerkesztes);

    let sor = Arc::new(Sorban::uj());
    let (ki, be) = mpsc::channel();
    sor.hatter([
        Munka {
            id: 0,
            foto: hatter,
            mutat: false,
        },
        Munka {
            id: 7,
            foto,
            mutat: true,
        },
    ]);
    indit_belyegkep_szalak(1, &sor, &ki, &gyorstar);

    let (id, elso) = kovetkezo(&be)?;
    assert_eq!(id, 7);
    assert!(!szurke(&elso));
    assert!(
        hatter_ut.exists(),
        "a nem látszó kép a lánc kulcsára készül el"
    );

    mappa.ini("[hatter.jpg]\r\nfilters=sepia=1;\r\n[a.jpg]\r\nfilters=bw=1;\r\n")?;
    let (id, masodik) = kovetkezo(&be)?;
    assert_eq!(id, 7);
    assert!(szurke(&masodik), "{:?}", kozepe(&masodik));

    mappa.ini_torlese()?;
    let (_, harmadik) = kovetkezo(&be)?;
    let elteres = kozepe(&harmadik)
        .into_iter()
        .zip(kozepe(&elso))
        .map(|(egyik, masik)| egyik.abs_diff(masik))
        .max();
    assert!(
        elteres <= Some(3),
        "törlés után a nyers kép jön: {elteres:?}"
    );
    Ok(())
}

const ZOLD: [u8; 3] = [40, 200, 40];
const KEK: [u8; 3] = [40, 40, 220];
const SARGA: [u8; 3] = [220, 220, 40];

impl Mappa {
    /// 400x300 képpontos, négy különböző színű negyedből álló JPEG.
    fn negyedes_kep(&self, nev: &str) -> Result<Foto, String> {
        let ut = self.0.join(nev);
        let kep = RgbImage::from_fn(400, 300, |x, y| {
            let szin = match (x < 200, y < 150) {
                (true, true) => PIROS,
                (false, true) => ZOLD,
                (true, false) => KEK,
                (false, false) => SARGA,
            };
            Rgb(szin)
        });
        kep.save_with_format(&ut, ImageFormat::Jpeg)
            .map_err(|hiba| hiba.to_string())?;
        let adat = std::fs::metadata(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Foto {
            ut,
            meret: adat.len(),
            mtime_ns: pr_scan::modositasi_ido_ns(&adat),
        })
    }
}

fn negyed_szine(kep: &Pixelek, jobb: bool, lent: bool) -> [u8; 3] {
    let x = if jobb { kep.szel * 3 / 4 } else { kep.szel / 4 };
    let y = if lent { kep.mag * 3 / 4 } else { kep.mag / 4 };
    let hely = (y * kep.szel + x) as usize * 3;
    [kep.rgb[hely], kep.rgb[hely + 1], kep.rgb[hely + 2]]
}

fn szin_kozel(kapott: [u8; 3], vart: [u8; 3]) -> bool {
    (0..3).all(|i| kapott[i].abs_diff(vart[i]) <= 20)
}

fn negyedek_ellenorzese(kep: &Pixelek, vart: [[u8; 3]; 4], cimke: &str) {
    let kapott = [
        negyed_szine(kep, false, false),
        negyed_szine(kep, true, false),
        negyed_szine(kep, false, true),
        negyed_szine(kep, true, true),
    ];
    for (sorszam, (k, v)) in kapott.iter().zip(vart.iter()).enumerate() {
        assert!(
            szin_kozel(*k, *v),
            "{cimke} {sorszam}. negyed: kapott={k:?}, vart={v:?}"
        );
    }
}

#[test]
fn a_negy_forgatas_es_a_ket_tukrozes_a_picasapy_szerinti_allast_adja() -> Result<(), String> {
    let mappa = Mappa::uj("forgat-tukroz")?;
    let foto = mappa.negyedes_kep("a.jpg")?;

    let esetek = [
        (
            "[a.jpg]\r\nrotate=rotate(0)\r\n",
            (144, 108),
            [PIROS, ZOLD, KEK, SARGA],
        ),
        (
            "[a.jpg]\r\nrotate=rotate(1)\r\n",
            (108, 144),
            [KEK, PIROS, SARGA, ZOLD],
        ),
        (
            "[a.jpg]\r\nrotate=rotate(2)\r\n",
            (144, 108),
            [SARGA, KEK, ZOLD, PIROS],
        ),
        (
            "[a.jpg]\r\nrotate=rotate(3)\r\n",
            (108, 144),
            [ZOLD, SARGA, PIROS, KEK],
        ),
        (
            "[a.jpg]\r\nrotate=rotate(5)\r\n",
            (108, 144),
            [KEK, PIROS, SARGA, ZOLD],
        ),
        (
            "[a.jpg]\r\nflipped=flipped(1)\r\n",
            (144, 108),
            [ZOLD, PIROS, SARGA, KEK],
        ),
        (
            "[a.jpg]\r\nflipped=flipped(2)\r\n",
            (144, 108),
            [KEK, SARGA, PIROS, ZOLD],
        ),
        (
            "[a.jpg]\r\nrotate=rotate(1)\r\nflipped=flipped(1)\r\n",
            (108, 144),
            [PIROS, KEK, ZOLD, SARGA],
        ),
    ];

    for (ini, vart_meret, vart_szinek) in esetek {
        mappa.ini(ini)?;
        // ugyanaz a gyorstár minden állásra: régi állás nem ragadhat be
        let kep = szerkesztett(&mappa, &foto, "gy")?;
        assert_eq!((kep.szel, kep.mag), vart_meret, "{ini}");
        negyedek_ellenorzese(&kep, vart_szinek, ini);
    }
    Ok(())
}

#[test]
fn a_forgatas_es_vagas_egyutt_a_vagott_forgatott_kepet_adja() -> Result<(), String> {
    let mappa = Mappa::uj("forgat-vag")?;
    let foto = mappa.negyedes_kep("a.jpg")?;
    // felső fél (piros bal, zöld jobb), majd 90 fok jobbra -> 54x144, felül piros, alul zöld
    mappa.ini(
        "[a.jpg]\r\nrotate=rotate(1)\r\nfilters=crop64=1,00000000ffff8000;\r\ncrop=rect64(00000000ffff8000)\r\n",
    )?;
    let kep = szerkesztett(&mappa, &foto, "gy")?;
    assert_eq!((kep.szel, kep.mag), (54, 144));
    negyedek_ellenorzese(&kep, [PIROS, PIROS, ZOLD, ZOLD], "rotate(1)+crop");
    Ok(())
}

#[test]
fn a_forgatas_valtozasakor_a_racs_magatol_frissul_es_nem_ragad_be() -> Result<(), String> {
    let mappa = Mappa::uj("forgat-frissul")?;
    let foto = mappa.negyedes_kep("a.jpg")?;
    let gyorstar = mappa.gyorstar("gy");
    let sor = Arc::new(Sorban::uj());
    let (ki, be) = mpsc::channel();
    sor.hatter([Munka {
        id: 5,
        foto,
        mutat: true,
    }]);
    indit_belyegkep_szalak(1, &sor, &ki, &gyorstar);

    let (id, elso) = kovetkezo(&be)?;
    assert_eq!(id, 5);
    assert_eq!((elso.szel, elso.mag), (144, 108));
    negyedek_ellenorzese(&elso, [PIROS, ZOLD, KEK, SARGA], "kezdeti");

    mappa.ini("[a.jpg]\r\nrotate=rotate(1)\r\n")?;
    let (id, masodik) = kovetkezo(&be)?;
    assert_eq!(id, 5);
    assert_eq!((masodik.szel, masodik.mag), (108, 144));
    negyedek_ellenorzese(&masodik, [KEK, PIROS, SARGA, ZOLD], "rotate(1)");

    mappa.ini("[a.jpg]\r\nflipped=flipped(1)\r\n")?;
    let (id, harmadik) = kovetkezo(&be)?;
    assert_eq!(id, 5);
    assert_eq!((harmadik.szel, harmadik.mag), (144, 108));
    negyedek_ellenorzese(&harmadik, [ZOLD, PIROS, SARGA, KEK], "flipped(1)");

    mappa.ini_torlese()?;
    let (id, negyedik) = kovetkezo(&be)?;
    assert_eq!(id, 5);
    assert_eq!((negyedik.szel, negyedik.mag), (144, 108));
    negyedek_ellenorzese(&negyedik, [PIROS, ZOLD, KEK, SARGA], "torles");
    Ok(())
}

#[test]
fn a_sarokjel_feltetele_a_filters_meglete_forgatassal_nem_aktiv() -> Result<(), String> {
    let mappa = Mappa::uj("sarokjel-feltetel")?;
    let foto = mappa.kep("a.jpg")?;
    let szerkesztesek = Szerkesztesek::uj();

    assert!(!szerkesztesek.olvas(&foto.ut).van_szerkesztese());
    for (ini, vart) in [
        ("[a.jpg]\r\nstar=yes\r\n", false),
        (
            "[a.jpg]\r\nrotate=rotate(1)\r\nflipped=flipped(2)\r\n",
            false,
        ),
        ("[a.jpg]\r\nfilters=   \r\n", false),
        ("[a.jpg]\r\nfilters=sepia=1;\r\n", true),
        ("[a.jpg]\r\nfilters=sepia\r\n", true),
        ("[a.jpg]\r\nfilters=crop64=1,000000008000ffff;\r\n", true),
    ] {
        mappa.ini(ini)?;
        assert_eq!(
            szerkesztesek.olvas(&foto.ut).van_szerkesztese(),
            vart,
            "{ini}"
        );
    }

    // sérült lánc (üres kulcs) megjelenése és eltűnése is munkát vált ki a figyelőben
    mappa.ini("[a.jpg]\r\n")?;
    let kezdeti = szerkesztesek.olvas(&foto.ut);
    szerkesztesek.figyel(9, &foto, &kezdeti);
    assert!(szerkesztesek.valtozasok().is_empty());

    mappa.ini("[a.jpg]\r\nfilters=sepia\r\n")?;
    assert_eq!(szerkesztesek.valtozasok().len(), 1);
    assert_eq!(
        szerkesztesek.ha_ervenyes(&foto.ut, kezdeti.kulcs(), false, || 1),
        None
    );

    mappa.ini("[a.jpg]\r\n")?;
    assert_eq!(szerkesztesek.valtozasok().len(), 1);
    Ok(())
}

/// A visszavonás utáni törlés a 256-os szint fájljaira is hat, a nyers és a
/// szerkesztett kulcsnál is, különben a nagy szint elavult képet adna vissza.
#[test]
fn a_visszavonas_utani_torles_a_nagy_szintre_is_hat_1027() -> Result<(), String> {
    let mappa = Mappa::uj("visszavonas-nagy-szint")?;
    let foto = mappa.kep("a.jpg")?;
    mappa.ini("[a.jpg]\r\nfilters=sepia=1;\r\n")?;
    let gyorstar = mappa.gyorstar("gyorstar");
    let szerkesztes = Szerkesztesek::uj().olvas(&foto.ut);
    let celok = [
        super::gyorstar_ut(&foto, &gyorstar, &szerkesztes),
        belyegkep::gyorstar_ut(&gyorstar, &foto.ut, foto.meret, foto.mtime_ns),
    ];
    assert_ne!(celok[0], celok[1], "a szerkesztett kulcs nem tér el");
    let mut fajlok = Vec::new();
    for cel in &celok {
        fajlok.push(cel.clone());
        fajlok.push(pr_thumbs::szintek::nagy_szint_utja(cel));
    }
    for fajl in &fajlok {
        std::fs::create_dir_all(fajl.parent().ok_or("nincs szülő")?)
            .map_err(|hiba| hiba.to_string())?;
        std::fs::write(fajl, b"belyegkep").map_err(|hiba| hiba.to_string())?;
    }
    super::elavult_belyegek_torlese(&foto.ut, &gyorstar);
    for fajl in &fajlok {
        assert!(!fajl.exists(), "megmaradt a bélyegkép: {}", fajl.display());
    }
    Ok(())
}
