//! A poszter motor próbái (#929): a futtatott PicasaPy kimenetéhez kötve,
//! páratlan méretű, átfedő esettel is. A próbák Result-ot adnak vissza.
use super::*;
fn minta_kep(szel: u32, mag: u32) -> RgbImage {
    RgbImage::from_fn(szel, mag, |x, y| {
        image::Rgb([(x % 256) as u8, (y % 256) as u8, 7])
    })
}
fn probamappa(nev: &str) -> Result<PathBuf, String> {
    let mappa = std::env::temp_dir().join(format!("poszter-{nev}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&mappa);
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    Ok(mappa)
}
fn keszit(forras: &Path, nagyitas: u32, atfedes: bool) -> Result<Vec<PathBuf>, String> {
    let megszakitas = AtomicBool::new(false);
    poszter_keszit(forras, nagyitas, atfedes, &megszakitas, &mut |_, _| {})
}
#[test]
fn ketszaz_szazalek_negy_lapot_ad_atfedes_nelkul() {
    let lapok = lapokra_vag(&minta_kep(800, 600), 200, false);
    assert_eq!(lapok.len(), 4);
    for (oszlop, sor, lap) in &lapok {
        assert_eq!(lap.dimensions(), (400, 300));
        assert_eq!(lap.get_pixel(0, 0).0[0], (oszlop * 400 % 256) as u8);
        assert_eq!(lap.get_pixel(0, 0).0[1], (sor * 300 % 256) as u8);
    }
}
#[test]
fn atfedes_a_picasapy_kerekitesevel_nyulik_tul() {
    // Futtatott PicasaPy (make_poster_tiles) 101x51 képen, 200%, átfedéssel:
    // oszlop határai (0,55) és (45,101), sorhatárok (0,27) és (22,51).
    assert_eq!(hatar(101, 2, 0, true), (0, 55));
    assert_eq!(hatar(101, 2, 1, true), (45, 101));
    assert_eq!(hatar(51, 2, 0, true), (0, 27));
    assert_eq!(hatar(51, 2, 1, true), (22, 51));
    // 50 képpontnál a cella 25, a tized fele párosra kerekítve 2, nem 3.
    assert_eq!(hatar(50, 2, 0, true), (0, 27));
    assert_eq!(hatar(50, 2, 1, true), (23, 50));
}
#[test]
fn paratlan_meret_atfedessel_a_futtatott_picasapy_lapjait_adja() -> Result<(), String> {
    let mappa = probamappa("paratlan")?;
    let forras = mappa.join("kep.jpg");
    minta_kep(101, 51)
        .save(&forras)
        .map_err(|h| h.to_string())?;
    let mut haladas = Vec::new();
    let megszakitas = AtomicBool::new(false);
    let utak = poszter_keszit(&forras, 200, true, &megszakitas, &mut |k, o| {
        haladas.push((k, o))
    })?;
    let meretek: Vec<(u32, u32)> = utak
        .iter()
        .map(|ut| {
            image::open(ut)
                .map(|lap| lap.into_rgb8().dimensions())
                .map_err(|h| h.to_string())
        })
        .collect::<Result<_, _>>()?;
    // A futtatott PicasaPy lap méretei ugyanerre a képre.
    assert_eq!(meretek, [(55, 27), (56, 27), (55, 29), (56, 29)]);
    assert_eq!(haladas, [(1, 4), (2, 4), (3, 4), (4, 4)]);
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}
#[test]
fn nem_oszthato_meretnel_a_hatarok_osszeernek() {
    assert_eq!(hatar(10, 3, 0, false), (0, 3));
    assert_eq!(hatar(10, 3, 1, false), (3, 6));
    assert_eq!(hatar(10, 3, 2, false), (6, 10));
}
#[test]
fn lapok_a_forras_mappajaba_kerulnek_oszlop_sor_nevvel() -> Result<(), String> {
    let mappa = probamappa("nevek")?;
    let forras = mappa.join("kep.jpg");
    minta_kep(64, 48).save(&forras).map_err(|h| h.to_string())?;
    let elotte = std::fs::read(&forras).map_err(|h| h.to_string())?;
    let utak = keszit(&forras, 200, false)?;
    assert_eq!(std::fs::read(&forras).map_err(|h| h.to_string())?, elotte);
    let nevek: Vec<String> = utak
        .iter()
        .map(|u| {
            u.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        })
        .collect();
    assert_eq!(
        nevek,
        ["0-0-kep.jpg", "1-0-kep.jpg", "0-1-kep.jpg", "1-1-kep.jpg"]
    );
    for ut in &utak {
        let lap = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
        assert_eq!(lap.dimensions(), (32, 24));
    }
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}
#[test]
fn a_szerkesztett_kep_kerul_a_lapokra() -> Result<(), String> {
    // Forgatás és tükrözés a .picasa.ini-ből: a 64x48 kép 48x64 lesz.
    let mappa = probamappa("szerkesztett")?;
    let forras = mappa.join("kep.jpg");
    minta_kep(64, 48).save(&forras).map_err(|h| h.to_string())?;
    std::fs::write(
        mappa.join(".picasa.ini"),
        "[kep.jpg]\nrotate=rotate(1)\nflipped=flipped(1)\n",
    )
    .map_err(|h| h.to_string())?;
    let utak = keszit(&forras, 200, false)?;
    let lap = image::open(&utak[0])
        .map_err(|h| h.to_string())?
        .into_rgb8();
    assert_eq!(lap.dimensions(), (24, 32));
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}
#[test]
fn olvashatatlan_ini_hibat_ad_lap_nelkul() -> Result<(), String> {
    let mappa = probamappa("ini-hiba")?;
    let forras = mappa.join("kep.jpg");
    minta_kep(64, 48).save(&forras).map_err(|h| h.to_string())?;
    // A .picasa.ini helyén mappa áll: nem olvasható.
    std::fs::create_dir(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
    let hiba = keszit(&forras, 200, false).err().unwrap_or_default();
    assert!(hiba.contains("nem olvashatók"), "{hiba}");
    assert!(!mappa.join("0-0-kep.jpg").exists());
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}
#[test]
fn ervenytelen_nagyitas_hianyzo_forras_es_video_hibat_ad() -> Result<(), String> {
    let hiba = keszit(Path::new("nincs-ilyen.jpg"), 150, false)
        .err()
        .unwrap_or_default();
    assert!(hiba.contains("200% és 1000%"), "{hiba}");
    let hiba = keszit(Path::new("nincs-ilyen.jpg"), 200, false)
        .err()
        .unwrap_or_default();
    assert!(hiba.contains("nem található"), "{hiba}");
    let mappa = probamappa("video")?;
    let film = mappa.join("film.mp4");
    std::fs::write(&film, b"nem film").map_err(|h| h.to_string())?;
    let hiba = keszit(&film, 200, false).err().unwrap_or_default();
    assert_eq!(hiba, format!("Nem dekódolható kép: {}", film.display()));
    let torott = mappa.join("torott.jpg");
    std::fs::write(&torott, b"nem kep").map_err(|h| h.to_string())?;
    let hiba = keszit(&torott, 200, false).err().unwrap_or_default();
    assert_eq!(hiba, format!("Nem dekódolható kép: {}", torott.display()));
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}
#[test]
fn irasi_hiba_utan_nem_marad_felkesz_es_a_regi_lap_visszaall() -> Result<(), String> {
    let mappa = probamappa("hiba")?;
    let lap = |nev: &str, regi: Option<&[u8]>| -> Result<Lap, String> {
        let cel = mappa.join(nev);
        if let Some(regi) = regi {
            std::fs::write(&cel, regi).map_err(|h| h.to_string())?;
        }
        Ok(Lap {
            cel,
            kodolt: b"uj tartalom".to_vec(),
            regi: regi.map(<[u8]>::to_vec),
        })
    };
    let lapok = [
        lap("0-0-kep.jpg", Some(b"regi lap"))?,
        lap("1-0-kep.jpg", None)?,
        lap("0-1-kep.jpg", Some(b"masik regi"))?,
        lap("1-1-kep.jpg", None)?,
    ];
    let mut hivas = 0;
    let megszakitas = AtomicBool::new(false);
    let eredmeny = lemezre_ir(&lapok, &megszakitas, &mut |_, _| {}, &mut |cel, bajtok| {
        hivas += 1;
        if hivas == 3 {
            // a betelt lemez félig megírt fájlt hagy maga után
            std::fs::write(cel, &bajtok[..2])?;
            return Err(std::io::Error::other("betelt a lemez"));
        }
        std::fs::write(cel, bajtok)
    });
    let uzenet = eredmeny.err().unwrap_or_default();
    assert!(uzenet.contains("betelt a lemez"), "{uzenet}");
    assert_eq!(nevek(&mappa)?, ["0-0-kep.jpg", "0-1-kep.jpg"]);
    assert_eq!(
        std::fs::read(mappa.join("0-0-kep.jpg")).map_err(|h| h.to_string())?,
        b"regi lap"
    );
    assert_eq!(
        std::fs::read(mappa.join("0-1-kep.jpg")).map_err(|h| h.to_string())?,
        b"masik regi"
    );
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}
#[test]
fn megszakitas_utan_nem_marad_uj_lap_es_a_regi_visszaall() -> Result<(), String> {
    // a második, illetve a legutolsó lap után lejáró idő
    for utolso in [2usize, 4] {
        let mappa = probamappa(&format!("megszakitas-{utolso}"))?;
        let forras = mappa.join("kep.jpg");
        minta_kep(64, 48).save(&forras).map_err(|h| h.to_string())?;
        std::fs::write(mappa.join("0-0-kep.jpg"), b"regi").map_err(|h| h.to_string())?;
        let megszakitas = AtomicBool::new(false);
        let mut irt = 0;
        let eredmeny = poszter_keszit(&forras, 200, false, &megszakitas, &mut |kesz, _| {
            irt = kesz;
            if kesz == utolso {
                megszakitas.store(true, Ordering::SeqCst);
            }
        });
        assert_eq!(eredmeny, Err(IDOTULLEPES.to_owned()));
        assert_eq!(irt, utolso, "a megszakítás után is írt lapot");
        assert_eq!(nevek(&mappa)?, ["0-0-kep.jpg", "kep.jpg"]);
        assert_eq!(
            std::fs::read(mappa.join("0-0-kep.jpg")).map_err(|h| h.to_string())?,
            b"regi"
        );
        std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())?;
    }
    Ok(())
}
#[cfg(unix)]
#[test]
fn szimbolikus_kapcsolasnal_a_cel_fajlba_ir() -> Result<(), String> {
    let mappa = probamappa("kapcsolas")?;
    let forras = mappa.join("kep.jpg");
    minta_kep(64, 48).save(&forras).map_err(|h| h.to_string())?;
    let cel = mappa.join("cel.jpg");
    std::fs::write(&cel, b"regi").map_err(|h| h.to_string())?;
    std::os::unix::fs::symlink(&cel, mappa.join("0-0-kep.jpg")).map_err(|h| h.to_string())?;
    keszit(&forras, 200, false)?;
    assert!(mappa.join("0-0-kep.jpg").is_symlink());
    assert_eq!(
        image::open(&cel)
            .map_err(|h| h.to_string())?
            .into_rgb8()
            .dimensions(),
        (32, 24)
    );
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}
#[test]
fn a_meglevo_lapot_felulirja() -> Result<(), String> {
    let mappa = probamappa("feluliras")?;
    let forras = mappa.join("kep.jpg");
    minta_kep(64, 48).save(&forras).map_err(|h| h.to_string())?;
    std::fs::write(mappa.join("0-0-kep.jpg"), b"regi").map_err(|h| h.to_string())?;
    let utak = keszit(&forras, 200, false)?;
    let lap = image::open(&utak[0])
        .map_err(|h| h.to_string())?
        .into_rgb8();
    assert_eq!(lap.dimensions(), (32, 24));
    assert!(!mappa.join("0-0-kep.jpg.poszter-mentes").exists());
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}
#[cfg(unix)]
#[test]
fn nem_irhato_mappa_hibat_ad_es_a_forras_erintetlen() -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mappa = probamappa("nem-irhato")?;
    let forras = mappa.join("kep.jpg");
    minta_kep(64, 48).save(&forras).map_err(|h| h.to_string())?;
    let elotte = std::fs::read(&forras).map_err(|h| h.to_string())?;
    std::fs::set_permissions(&mappa, std::fs::Permissions::from_mode(0o555))
        .map_err(|h| h.to_string())?;
    let eredmeny = keszit(&forras, 200, false);
    std::fs::set_permissions(&mappa, std::fs::Permissions::from_mode(0o755))
        .map_err(|h| h.to_string())?;
    assert!(eredmeny.is_err());
    assert_eq!(std::fs::read(&forras).map_err(|h| h.to_string())?, elotte);
    assert!(!mappa.join("0-0-kep.jpg").exists());
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}
#[cfg(unix)]
#[test]
fn nem_utf8_fajlnev_lapneve_az_eredeti_bajtokkal_keszul() -> Result<(), String> {
    use std::os::unix::ffi::OsStringExt;
    let mappa = probamappa("nem-utf8")?;
    let nev = std::ffi::OsString::from_vec(b"k\xe9p.jpg".to_vec());
    let forras = mappa.join(&nev);
    minta_kep(64, 48).save(&forras).map_err(|h| h.to_string())?;
    let utak = keszit(&forras, 200, false)?;
    let vart = mappa.join(std::ffi::OsString::from_vec(b"0-0-k\xe9p.jpg".to_vec()));
    assert_eq!(utak[0], vart);
    assert!(vart.exists());
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}
#[test]
fn tul_kicsi_kep_hibat_ad_ures_lap_helyett() -> Result<(), String> {
    let mappa = probamappa("kicsi")?;
    let forras = mappa.join("kep.jpg");
    minta_kep(4, 4).save(&forras).map_err(|h| h.to_string())?;
    let hiba = keszit(&forras, 1000, false).err().unwrap_or_default();
    assert!(hiba.contains("túl kicsi"), "{hiba}");
    assert!(!mappa.join("0-0-kep.jpg").exists());
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}
/// A mappa minden bejegyzésének neve, rendezve: a takarítás ellenőrzéséhez.
fn nevek(mappa: &Path) -> Result<Vec<String>, String> {
    let mut nevek = std::fs::read_dir(mappa)
        .map_err(|h| h.to_string())?
        .map(|b| b.map(|b| b.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|h| h.to_string())?;
    nevek.sort();
    Ok(nevek)
}
#[test]
fn a_cel_neven_allo_mappa_nem_nevezodik_at() -> Result<(), String> {
    let mappa = probamappa("celmappa")?;
    let forras = mappa.join("kep.jpg");
    minta_kep(64, 48).save(&forras).map_err(|h| h.to_string())?;
    std::fs::create_dir(mappa.join("1-0-kep.jpg")).map_err(|h| h.to_string())?;
    std::fs::write(mappa.join("1-0-kep.jpg").join("bent.txt"), b"enyem")
        .map_err(|h| h.to_string())?;
    assert!(keszit(&forras, 200, false).is_err());
    assert_eq!(nevek(&mappa)?, ["1-0-kep.jpg", "kep.jpg"]);
    assert_eq!(
        std::fs::read(mappa.join("1-0-kep.jpg").join("bent.txt")).map_err(|h| h.to_string())?,
        b"enyem"
    );
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}
#[test]
fn irasvedett_cel_hibat_ad_es_minden_erintetlen() -> Result<(), String> {
    let mappa = probamappa("irasvedett")?;
    let forras = mappa.join("kep.jpg");
    minta_kep(64, 48).save(&forras).map_err(|h| h.to_string())?;
    let cel = mappa.join("1-0-kep.jpg");
    std::fs::write(&cel, b"regi").map_err(|h| h.to_string())?;
    let eredeti = std::fs::metadata(&cel)
        .map_err(|h| h.to_string())?
        .permissions();
    let mut jogok = eredeti.clone();
    jogok.set_readonly(true);
    std::fs::set_permissions(&cel, jogok).map_err(|h| h.to_string())?;
    let eredmeny = keszit(&forras, 200, false);
    let tartalom = std::fs::read(&cel).map_err(|h| h.to_string())?;
    let maradt = nevek(&mappa)?;
    let irasvedett = std::fs::metadata(&cel)
        .map_err(|h| h.to_string())?
        .permissions()
        .readonly();
    // a takarításhoz az eredeti jog vissza kell (Windows)
    std::fs::set_permissions(&cel, eredeti).map_err(|h| h.to_string())?;
    assert!(eredmeny.is_err());
    assert_eq!(tartalom, b"regi");
    assert!(irasvedett, "az írásvédettség elveszett");
    assert_eq!(maradt, ["1-0-kep.jpg", "kep.jpg"]);
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}
#[cfg(unix)]
#[test]
fn a_forrasra_mutato_link_hibat_ad_es_a_forras_ep() -> Result<(), String> {
    let mappa = probamappa("forraslink")?;
    let forras = mappa.join("kep.jpg");
    minta_kep(64, 48).save(&forras).map_err(|h| h.to_string())?;
    let elotte = std::fs::read(&forras).map_err(|h| h.to_string())?;
    std::os::unix::fs::symlink(&forras, mappa.join("1-0-kep.jpg")).map_err(|h| h.to_string())?;
    assert!(keszit(&forras, 200, false).is_err());
    assert_eq!(std::fs::read(&forras).map_err(|h| h.to_string())?, elotte);
    assert_eq!(nevek(&mappa)?, ["1-0-kep.jpg", "kep.jpg"]);
    std::fs::remove_file(mappa.join("1-0-kep.jpg")).map_err(|h| h.to_string())?;
    // ugyanez kemény hivatkozással: a két név egy fájl
    std::fs::hard_link(&forras, mappa.join("1-0-kep.jpg")).map_err(|h| h.to_string())?;
    assert!(keszit(&forras, 200, false).is_err());
    assert_eq!(std::fs::read(&forras).map_err(|h| h.to_string())?, elotte);
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}
#[test]
fn a_felulirt_lap_melletti_idegen_fajl_erintetlen_marad() -> Result<(), String> {
    let mappa = probamappa("idegen")?;
    let forras = mappa.join("kep.jpg");
    minta_kep(64, 48).save(&forras).map_err(|h| h.to_string())?;
    std::fs::write(mappa.join("0-0-kep.jpg"), b"regi").map_err(|h| h.to_string())?;
    let idegen = mappa.join("0-0-kep.jpg.poszter-mentes");
    std::fs::write(&idegen, b"a felhasznalo fajlja").map_err(|h| h.to_string())?;
    keszit(&forras, 200, false)?;
    assert_eq!(
        std::fs::read(&idegen).map_err(|h| h.to_string())?,
        b"a felhasznalo fajlja"
    );
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}

/// A PicasaPy 90-es JPEG-minősége: a lap kvantálási táblái (`FF DB`) egy 90-es
/// kódolásé, nem egy gyengébbé.
#[test]
fn a_lapok_90_es_jpeg_minosegben_keszulnek() -> Result<(), String> {
    let mappa = probamappa("minoseg")?;
    let forras = mappa.join("kep.png");
    minta_kep(64, 48).save(&forras).map_err(|h| h.to_string())?;
    keszit(&forras, 200, false)?;
    let lap = std::fs::read(mappa.join("0-0-kep.jpg")).map_err(|h| h.to_string())?;
    let minta = |minoseg| crate::exportalas::jpeg_420(&minta_kep(32, 24), minoseg);
    assert!(!kvantalo_tablak(&lap).is_empty());
    assert_eq!(kvantalo_tablak(&lap), kvantalo_tablak(&minta(90)?));
    assert_ne!(kvantalo_tablak(&lap), kvantalo_tablak(&minta(89)?));
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}
/// A JPEG `DQT` szegmenseinek tartalma a képadat (`SOS`) előtt.
fn kvantalo_tablak(jpeg: &[u8]) -> Vec<u8> {
    let mut tablak = Vec::new();
    let mut hely = 2;
    while let Some(fej) = jpeg.get(hely..hely + 4) {
        let hossz = usize::from(u16::from_be_bytes([fej[2], fej[3]]));
        match fej[1] {
            0xDA => break,
            0xDB => tablak.extend_from_slice(jpeg.get(hely + 4..hely + 2 + hossz).unwrap_or(&[])),
            _ => {}
        }
        hely += 2 + hossz;
    }
    tablak
}
