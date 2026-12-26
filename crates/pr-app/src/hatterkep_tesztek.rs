use super::*;
use std::cell::RefCell;

fn szam(bajtok: &[u8], kezdet: usize) -> i32 {
    i32::from_le_bytes(bajtok[kezdet..kezdet + 4].try_into().expect("szam"))
}

fn ideiglenes_mappa(nev: &str) -> PathBuf {
    let mappa = std::env::temp_dir().join(format!("pr-hatterkep-{nev}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&mappa);
    std::fs::create_dir_all(&mappa).expect("ideiglenes mappa");
    mappa
}

#[test]
fn a_hatterek_mappa_a_letezo_nevet_tartja_kulonben_honosit() {
    let gyoker = ideiglenes_mappa("mappa");
    assert_eq!(
        hatterek_mappa(&gyoker, true),
        gyoker.join("Picasa/Hátterek")
    );
    assert_eq!(
        hatterek_mappa(&gyoker, false),
        gyoker.join("Picasa/Backgrounds")
    );
    std::fs::create_dir_all(gyoker.join("Picasa").join("Backgrounds")).expect("mappa");
    // a meglévő mappa neve marad magyar felületen is
    assert_eq!(
        hatterek_mappa(&gyoker, true),
        gyoker.join("Picasa/Backgrounds")
    );
    let _ = std::fs::remove_dir_all(&gyoker);
}

#[test]
fn a_bmp_fejlece_es_kepsorai_a_mert_alakot_kovetik() {
    let mut kep = image::RgbImage::new(3, 2);
    kep.put_pixel(0, 0, image::Rgb([10, 20, 30]));
    kep.put_pixel(2, 1, image::Rgb([200, 100, 50]));
    let bajtok = bmp_bajtok(&kep);
    assert_eq!(&bajtok[0..2], b"BM");
    assert_eq!(szam(&bajtok, 2), bajtok.len() as i32);
    assert_eq!(szam(&bajtok, 18), 3);
    assert_eq!(szam(&bajtok, 22), 2);
    assert_eq!(
        u16::from_le_bytes(bajtok[28..30].try_into().expect("bit")),
        24
    );
    // a sor 9 bájt, három kitöltő bájttal; az első írt sor az alsó képsor
    assert_eq!(bajtok.len(), 54 + 2 * 12);
    assert_eq!(&bajtok[54 + 6..54 + 9], &[50, 100, 200]);
    assert_eq!(&bajtok[54 + 12..54 + 15], &[30, 20, 10]);
    assert_eq!(&bajtok[54 + 9..54 + 12], &[0, 0, 0]);
}

#[test]
fn a_szerkesztett_kep_bmp_masolata_a_hatterek_mappaba_kerul() {
    let gyoker = ideiglenes_mappa("iras");
    let forras_mappa = gyoker.join("album");
    std::fs::create_dir_all(&forras_mappa).expect("forras mappa");
    let forras = forras_mappa.join("kep.jpg");
    image::RgbImage::from_pixel(8, 4, image::Rgb([200, 30, 30]))
        .save(&forras)
        .expect("forras kep");
    // negyedfordulat az ini-ben: a másolat mérete felcserélődik
    std::fs::write(
        forras_mappa.join(".picasa.ini"),
        "[kep.jpg]\nrotate=rotate(1)\n",
    )
    .expect("ini");
    let mappa = gyoker.join("Picasa").join("Hátterek");
    let cel = hatterkep_irasa(&forras, &mappa).expect("iras");
    assert_eq!(cel, mappa.join("picasabackground.bmp"));
    let bajtok = std::fs::read(&cel).expect("bmp olvasas");
    assert_eq!(&bajtok[0..2], b"BM");
    assert_eq!(szam(&bajtok, 18), 4);
    assert_eq!(szam(&bajtok, 22), 8);
    // az eredeti fájl érintetlen, az ini nem módosult
    assert!(forras.is_file());
    assert_eq!(
        std::fs::read_to_string(forras_mappa.join(".picasa.ini")).expect("ini olvasas"),
        "[kep.jpg]\nrotate=rotate(1)\n"
    );
    let _ = std::fs::remove_dir_all(&gyoker);
}

#[test]
fn az_olvashatatlan_forras_hibat_ad_es_nem_ir_bmp_t() {
    let gyoker = ideiglenes_mappa("hiba");
    let mappa = gyoker.join("Hátterek");
    let hiba = hatterkep_irasa(&gyoker.join("nincs.jpg"), &mappa).expect_err("hiba kell");
    assert!(hiba.contains("a kép nem olvasható"), "{hiba}");
    assert!(!mappa.join("picasabackground.bmp").exists());
    let _ = std::fs::remove_dir_all(&gyoker);
}

#[test]
fn a_linux_lanc_a_felismert_asztalhoz_igazodik_es_kozepre_tesz() {
    let bmp = Path::new("/kepek/Picasa/Hátterek/picasabackground.bmp");
    let kde = linux_lanc("KDE", bmp);
    assert_eq!(kde[0].nev, "plasma-apply-wallpaperimage");
    let wlroots = linux_lanc("labwc:wlroots", bmp);
    assert_eq!(wlroots[0].nev, "swaybg");
    assert!(wlroots[0].parancsok[0].contains(&"center".to_string()));
    let lxde = linux_lanc("LXDE", bmp);
    let nevek: Vec<&str> = lxde.iter().map(|eszkoz| eszkoz.nev).collect();
    assert_eq!(nevek, ["gsettings", "pcmanfm", "xfconf-query", "feh"]);
    let gnome = linux_lanc("GNOME", bmp);
    let nevek: Vec<&str> = gnome.iter().map(|eszkoz| eszkoz.nev).collect();
    assert_eq!(nevek, ["gsettings", "xfconf-query", "feh"]);
    let gsettings = &gnome[0].parancsok;
    assert_eq!(gsettings.len(), 3);
    assert!(gsettings[0].last().expect("ut").starts_with("file://"));
    assert_eq!(gsettings[2].last().expect("mod"), "centered");
    assert!(gnome[1].parancsok[1].contains(&"1".to_string()));
    assert!(gnome[2].parancsok[0].contains(&"--bg-center".to_string()));
}

#[test]
fn a_lanc_az_elso_sikerult_eszkoznel_megall_es_kudarcra_semmit_ad() {
    let bmp = Path::new("/kepek/picasabackground.bmp");
    let lanc = linux_lanc("GNOME", bmp);
    let futtatott = RefCell::new(Vec::new());
    let eredmeny = lanc_vegrehajtasa(&lanc, &|nev| nev != "gsettings", &|parancs| {
        futtatott.borrow_mut().push(parancs[0].clone());
        true
    });
    assert_eq!(eredmeny, Some("xfconf-query"));
    assert_eq!(*futtatott.borrow(), ["xfconf-query", "xfconf-query"]);
    let eredmeny = lanc_vegrehajtasa(&lanc, &|_| true, &|_| false);
    assert_eq!(eredmeny, None);
    // részleges siker nem siker: a második parancs hibája után a lánc tovább megy
    let szam = RefCell::new(0usize);
    let eredmeny = lanc_vegrehajtasa(&lanc, &|nev| nev == "gsettings", &|_| {
        let mut szam = szam.borrow_mut();
        *szam += 1;
        *szam < 3
    });
    assert_eq!(eredmeny, None);
}

#[test]
fn a_windows_szoveg_a_rendszerhivast_es_a_ket_nulla_stilust_tartalmazza() {
    let szoveg = windows_szoveg(Path::new(
        "C:\\Kepek\\Picasa\\Hátterek\\picasabackground.bmp",
    ));
    assert!(szoveg.contains("SystemParametersInfoW(0x0014, 0,"));
    assert!(szoveg.contains("WallpaperStyle -Value '0'"));
    assert!(szoveg.contains("TileWallpaper -Value '0'"));
    let hiv = szoveg.find("SystemParametersInfoW(0x0014").expect("hivas");
    let stilus = szoveg.find("WallpaperStyle").expect("stilus");
    assert!(hiv < stilus, "a rendszerhívás előbb fut, mint a bejegyzés");
}
