//! A keresés háttérszálának tesztjei (#355) valódi indexszel.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use super::*;
use crate::munkasok::{fajl_besorolo, indit_szinindex};
use crate::szurogombok::Gomb;

#[path = "kereso_szal_felirat_1024_tesztek.rs"]
mod felirat;

#[path = "kereso_szal_helyadat_tesztek.rs"]
mod helyadat;

static SORSZAM: AtomicUsize = AtomicUsize::new(0);

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj() -> Result<Self, String> {
        let ut = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!(
                "pr-355-szal-{}-{}",
                std::process::id(),
                SORSZAM.fetch_add(1, Ordering::SeqCst)
            ));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|h| h.to_string())?;
        }
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Proba {
    kuldo: Sender<KeresoKeres>,
    valaszok: Receiver<Eredmeny>,
    keptar: PathBuf,
    sorszam: u64,
    index_ut: PathBuf,
    /// A legutóbbi hiányjelzés: sorszám, kész, összes.
    hiany: Option<(u64, u64, u64)>,
    _mappa: TesztMappa,
}

fn fajlt_ir(ut: &Path, tartalom: &[u8]) -> Result<(), String> {
    if let Some(szulo) = ut.parent() {
        std::fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
    }
    std::fs::write(ut, tartalom).map_err(|h| h.to_string())
}

impl Proba {
    fn uj() -> Result<Self, String> {
        let mappa = TesztMappa::uj()?;
        let keptar = mappa.0.join("keptar");
        for nev in ["a/tenger.jpg", "a/hegy.jpg", "b/tenger.mp4", "b/nyers.nef"] {
            fajlt_ir(&keptar.join(nev), b"teszt")?;
        }
        fajlt_ir(
            &keptar.join("a/.picasa.ini"),
            b"[tenger.jpg]\r\nstar=yes\r\nfaces=rect64(1),ffffffffffffffff\r\n",
        )?;
        let index_ut = mappa.0.join("index.sqlite");
        Index::megnyit(&index_ut)
            .and_then(|mut index| index.frissit(&pr_scan::fa_beolvas(&keptar)))
            .map_err(|h| h.to_string())?;
        let (ki, valaszok) = mpsc::channel();
        Ok(Self {
            kuldo: indit_kereso(index_ut.clone(), ki),
            valaszok,
            keptar,
            sorszam: 0,
            index_ut,
            hiany: None,
            _mappa: mappa,
        })
    }

    fn bejaras_ujra(&self) -> Result<(), String> {
        self.kuldo
            .send(KeresoKeres::Mappak(pr_scan::fa_beolvas(&self.keptar)))
            .map_err(|h| h.to_string())
    }

    fn relativ<'a>(&self, utak: impl IntoIterator<Item = &'a PathBuf>) -> BTreeSet<String> {
        utak.into_iter()
            .filter_map(|ut| ut.strip_prefix(&self.keptar).ok())
            .map(|ut| ut.to_string_lossy().replace('\\', "/"))
            .collect()
    }

    /// A még színtoken nélkül álló képek: ezeket a következő színkeresés dolgozza fel.
    fn fuggoben(&self) -> Result<Option<BTreeSet<String>>, String> {
        let kepek = Index::megnyit(&self.index_ut)
            .and_then(|mut index| index.szinre_varo_kepek("color:red"))
            .map_err(|h| h.to_string())?;
        Ok(Some(self.relativ(kepek.iter().map(|kep| &kep.ut))))
    }

    /// A kért állapot látszó képei a képtárhoz viszonyítva; `None` a teljes képtár.
    fn keres(&mut self, szuro: SzuroAllapot) -> Result<Option<BTreeSet<String>>, String> {
        self.keres_rejtettekkel(szuro, false)
    }

    fn keres_rejtettekkel(
        &mut self,
        szuro: SzuroAllapot,
        rejtettek_latszanak: bool,
    ) -> Result<Option<BTreeSet<String>>, String> {
        self.sorszam += 1;
        self.kuldo
            .send(KeresoKeres::Szures {
                sorszam: self.sorszam,
                szuro,
                rejtettek_latszanak,
            })
            .map_err(|h| h.to_string())?;
        let valasz = loop {
            let valasz = self
                .valaszok
                .recv_timeout(Duration::from_secs(10))
                .map_err(|h| h.to_string())?;
            let Eredmeny::Szinindex(jel) = valasz else {
                break valasz;
            };
            if let SzinindexJel::Hiany {
                sorszam,
                kesz,
                osszes,
            } = jel
            {
                self.hiany = Some((sorszam, kesz, osszes));
            }
        };
        let Eredmeny::Kereses { sorszam, talalat } = valasz else {
            return Err("nem keresési válasz érkezett".to_string());
        };
        assert_eq!(sorszam, self.sorszam, "a válasz a kérés sorszámát viszi");
        Ok(talalat?.map(|utak| self.relativ(&utak)))
    }

    /// A háttérbesorolás végigfuttatása a program saját munkásával, mint egy színkeresés után.
    fn besorol(&mut self) -> Result<(), String> {
        // ez a körfordulat bevárja a korábban küldött bejárást
        self.keres(SzuroAllapot::default().kereses("nincsilyen"))?;
        let (ki, be) = mpsc::channel();
        indit_szinindex(self.index_ut.clone(), fajl_besorolo(), ki)
            .ok_or("a besorolás nem indult el")?;
        loop {
            let jel = be
                .recv_timeout(Duration::from_secs(20))
                .map_err(|h| h.to_string())?;
            if matches!(jel, Eredmeny::Szinindex(SzinindexJel::Vege)) {
                return Ok(());
            }
        }
    }
}

/// Fájlokat ír a képtárba, majd a kereső indexét hozzájuk igazítja.
fn hozzaad(p: &mut Proba, fajlok: &[(&str, &[u8])]) -> Result<(), String> {
    for (nev, tartalom) in fajlok {
        fajlt_ir(&p.keptar.join(nev), tartalom)?;
    }
    p.kuldo
        .send(KeresoKeres::Mappak(pr_scan::fa_beolvas(&p.keptar)))
        .map_err(|h| h.to_string())
}

const NEVJEGY: &str = "[Contacts2]\r\n0123456789abcdef=Minta Nev;;\r\n";
const ARC: &str = "faces=rect64(3f845bcb59418507),0123456789abcdef\r\n";

fn nevek<const N: usize>(nevek: [&str; N]) -> Option<BTreeSet<String>> {
    Some(nevek.iter().map(|nev| (*nev).to_string()).collect())
}

#[test]
fn a_szoveg_a_nev_talalatait_adja_az_ures_allapot_a_teljes_keptarat() -> Result<(), String> {
    let mut p = Proba::uj()?;
    let alap = SzuroAllapot::default();
    assert_eq!(p.keres(alap.clone())?, None);
    assert_eq!(
        p.keres(alap.kereses("teng"))?,
        nevek(["a/tenger.jpg", "b/tenger.mp4"])
    );
    assert_eq!(p.keres(alap.kereses("nincsilyen"))?, nevek([]));
    Ok(())
}

fn rejtett_mintat_felallit(p: &mut Proba) -> Result<(), String> {
    fajlt_ir(&p.keptar.join("b/tenger.jpg"), b"teszt")?;
    fajlt_ir(
        &p.keptar.join("a/.picasa.ini"),
        b"[Picasa]\nP2category=Hidden Folders\n",
    )?;
    fajlt_ir(
        &p.keptar.join("b/.picasa.ini"),
        b"[tenger.jpg]\nhidden=yes\n",
    )?;
    p.bejaras_ujra()
}

#[test]
fn a_kereses_alapbol_kihagyja_a_rejtett_kepeket_es_mappakat() -> Result<(), String> {
    let mut p = Proba::uj()?;
    rejtett_mintat_felallit(&mut p)?;

    assert_eq!(
        p.keres(SzuroAllapot::default().kereses("teng"))?,
        nevek(["b/tenger.mp4"]),
        "kikapcsolt rejtett nézetben a rejtett kép és a rejtett mappa képe nem keresési találat"
    );
    Ok(())
}

#[test]
fn a_kereses_a_rejtett_kepeket_es_mappakat_a_kapcsoloval_mutatja() -> Result<(), String> {
    let mut p = Proba::uj()?;
    rejtett_mintat_felallit(&mut p)?;

    assert_eq!(
        p.keres_rejtettekkel(SzuroAllapot::default().kereses("teng"), true)?,
        nevek(["a/tenger.jpg", "b/tenger.jpg", "b/tenger.mp4"])
    );
    assert_eq!(
        p.keres_rejtettekkel(SzuroAllapot::default().kereses("teng"), false)?,
        nevek(["b/tenger.mp4"])
    );
    Ok(())
}

#[test]
fn a_szinkereso_a_hatterben_szamol_es_a_racsot_szintoken_szerint_szuri() -> Result<(), String> {
    let mut p = Proba::uj()?;
    for (nev, rgb) in [
        ("a/holiday-piros.png", [255, 0, 0]),
        ("a/holiday-kek.png", [0, 0, 255]),
        ("a/holiday-szurke.png", [128, 128, 128]),
    ] {
        let ut = p.keptar.join(nev);
        if let Some(szulo) = ut.parent() {
            std::fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
        }
        image::RgbImage::from_pixel(1, 1, image::Rgb(rgb))
            .save(&ut)
            .map_err(|hiba| hiba.to_string())?;
    }
    p.kuldo
        .send(KeresoKeres::Mappak(pr_scan::fa_beolvas(&p.keptar)))
        .map_err(|hiba| hiba.to_string())?;
    p.besorol()?;

    let alap = SzuroAllapot::default();
    assert_eq!(
        p.keres(alap.kereses("color:red"))?,
        nevek(["a/holiday-piros.png"])
    );
    assert_eq!(
        p.keres(alap.kereses("color:white"))?,
        nevek(["a/holiday-szurke.png"])
    );
    assert_eq!(
        p.keres(alap.kereses("color:red holiday"))?,
        nevek(["a/holiday-piros.png"])
    );
    Ok(())
}

#[test]
fn a_szinkereses_nem_sorol_be_a_keresoszalon_hanem_a_hianyt_jelzi() -> Result<(), String> {
    let mut p = Proba::uj()?;
    image::RgbImage::from_pixel(1, 1, image::Rgb([255, 0, 0]))
        .save(p.keptar.join("a/piros.png"))
        .map_err(|h| h.to_string())?;
    p.bejaras_ujra()?;
    let alap = SzuroAllapot::default();

    assert_eq!(p.keres(alap.kereses("color:red"))?, nevek([]));
    // három fénykép és egy nyers kép vár, a videó nem számít
    assert_eq!(p.hiany.take(), Some((p.sorszam, 0, 4)));
    assert_eq!(
        p.fuggoben()?,
        nevek(["a/hegy.jpg", "a/piros.png", "a/tenger.jpg", "b/nyers.nef"])
    );

    p.besorol()?;
    p.hiany = None;
    assert_eq!(p.keres(alap.kereses("color:red"))?, nevek(["a/piros.png"]));
    assert_eq!(p.hiany, None);
    Ok(())
}

/// Hexa leírás bájtokká; a minták a PicasaPy (Pillow) által írt fájlok.
fn hexbol(hex: &str) -> Result<Vec<u8>, String> {
    (0..hex.len())
        .step_by(2)
        .map(|i| {
            let ketto = hex.get(i..i + 2).ok_or("páratlan hexa")?;
            u8::from_str_radix(ketto, 16).map_err(|h| h.to_string())
        })
        .collect()
}

/// 2x2-es egyszínű képek: sárga TIFF, zöld BMP, kék GIF, lila WebP, `.jpg` nevű narancs PNG
/// és piros TGA. A PicasaPy az első ötöt a megnevezett színbe sorolja, a TGA-t nem tudja
/// dekódolni (az `compute_photo_color` futtatásával mérve).
const FORMATUM_MINTAK: [(&str, &str); 6] = [
    (
        "a/minta.tif",
        "49492a00080000000a0000010400010000000200000001010400010000000200000002010300030000008600000003010300010000000100000006010300010000000200000011010400010000008c00000015010300010000000300000016010400010000000200000017010400010000000c0000001c010300010000000100000000000000080008000800ffff00ffff00ffff00ffff00",
    ),
    (
        "a/minta.bmp",
        "424d460000000000000036000000280000000200000002000000010018000000000010000000c40e0000c40e0000000000000000000000ff0000ff00000000ff0000ff000000",
    ),
    (
        "a/minta.gif",
        "474946383761020002008100000000ff0000000000000000002c0000000002000200000806000108041010003b",
    ),
    (
        "a/minta.webp",
        "524946461c000000574542505650384c100000002f01400000071005ec7fff0311d1ff00",
    ),
    (
        "a/alnevu.jpg",
        "89504e470d0a1a0a0000000d4948445200000002000000020802000000fdd49a730000001649444154789c63fcdfc0c0c0c0c0c4c0c0c0c0c00000131d0183191f647d0000000049454e44ae426082",
    ),
    (
        "a/minta.tga",
        "0000020000000000000000000200020018000000ff0000ff0000ff0000ff000000000000000054525545564953494f4e2d5846494c452e00",
    ),
];

#[test]
fn besorolas_a_tobbi_formatumban_es_alnevu_png_nel_is_tortenik() -> Result<(), String> {
    let mut p = Proba::uj()?;
    for (nev, hex) in FORMATUM_MINTAK {
        fajlt_ir(&p.keptar.join(nev), &hexbol(hex)?)?;
    }
    p.bejaras_ujra()?;
    p.besorol()?;

    let alap = SzuroAllapot::default();
    for (szin, nev) in [
        ("color:yellow", "a/minta.tif"),
        ("color:green", "a/minta.bmp"),
        ("color:blue", "a/minta.gif"),
        ("color:purple", "a/minta.webp"),
        ("color:orange", "a/alnevu.jpg"),
    ] {
        assert_eq!(p.keres(alap.kereses(szin))?, nevek([nev]), "{szin}");
    }
    // a TGA-t a PicasaPy sem tudja dekódolni: üres sort kap, nem próbáljuk újra
    assert_eq!(p.keres(alap.kereses("color:red"))?, nevek([]));
    assert_eq!(p.fuggoben()?, nevek([]));
    Ok(())
}

const PIROS: image::Rgb<u8> = image::Rgb([255, 0, 0]);
const ZOLD: image::Rgb<u8> = image::Rgb([0, 255, 0]);
const KEK: image::Rgb<u8> = image::Rgb([0, 0, 255]);

#[test]
fn besorolas_a_picasapy_kicsinyitett_rasztere_szerint_tortenik() -> Result<(), String> {
    let mut p = Proba::uj()?;
    // 4x4-es blokkok, a középső 2x2 kék: teljes felbontásban piros, a negyedelt raszter
    // viszont a középső képpontokat mintázza (PicasaPy: `blue`)
    let kozep = |v: u32| v % 4 == 1 || v % 4 == 2;
    image::RgbImage::from_fn(
        1024,
        1024,
        |x, y| {
            if kozep(x) && kozep(y) {
                KEK
            } else {
                PIROS
            }
        },
    )
    .save(p.keptar.join("a/blokk.png"))
    .map_err(|h| h.to_string())?;
    // egy képpont széles piros és zöld oszlopok: teljes felbontásban zöld, a felezett JPEG
    // rasztere a kettő átlaga (PicasaPy: `yellow`)
    let oszlopok = image::RgbImage::from_fn(512, 8, |x, _| if x % 2 == 0 { PIROS } else { ZOLD });
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95)
        .encode_image(&oszlopok)
        .map_err(|h| h.to_string())?;
    fajlt_ir(&p.keptar.join("a/oszlop.jpg"), &jpeg)?;
    p.bejaras_ujra()?;
    p.besorol()?;

    let alap = SzuroAllapot::default();
    assert_eq!(p.keres(alap.kereses("color:blue"))?, nevek(["a/blokk.png"]));
    assert_eq!(
        p.keres(alap.kereses("color:yellow"))?,
        nevek(["a/oszlop.jpg"])
    );
    Ok(())
}

#[test]
fn besorolas_olvasasi_hiba_utan_ujraprobalkozik_serult_fajlnal_nem() -> Result<(), String> {
    let mut p = Proba::uj()?;
    let zart = p.keptar.join("a/zart.png");
    let felretett = p.keptar.join("a/zart.felre");
    image::RgbImage::from_pixel(1, 1, PIROS)
        .save(&zart)
        .map_err(|h| h.to_string())?;
    fajlt_ir(&p.keptar.join("a/serult.png"), b"nem kep")?;
    fajlt_ir(&p.keptar.join("a/ures.jpg"), b"")?;
    p.bejaras_ujra()?;
    let alap = SzuroAllapot::default();
    // a sima szöveges keresés megvárja, hogy a bejárás bekerüljön az indexbe
    assert_eq!(p.keres(alap.kereses("zart"))?, nevek(["a/zart.png"]));

    // a fájl helyén mappa áll: az olvasás hibát ad, mint egy lecsatolt meghajtónál
    std::fs::rename(&zart, &felretett).map_err(|h| h.to_string())?;
    std::fs::create_dir(&zart).map_err(|h| h.to_string())?;
    p.besorol()?;
    assert_eq!(p.keres(alap.kereses("color:red"))?, nevek([]));
    // a sérült és az üres fájl üres sort kapott, az olvashatatlan még függőben van
    assert_eq!(p.fuggoben()?, nevek(["a/zart.png"]));

    // az átnevezés megőrzi a méretet és a módosítás idejét
    std::fs::remove_dir(&zart).map_err(|h| h.to_string())?;
    std::fs::rename(&felretett, &zart).map_err(|h| h.to_string())?;
    p.besorol()?;
    assert_eq!(p.keres(alap.kereses("color:red"))?, nevek(["a/zart.png"]));
    assert_eq!(p.fuggoben()?, nevek([]));
    Ok(())
}

fn egyszinu_jpeg(szel: u32, mag: u32, szin: image::Rgb<u8>) -> Result<Vec<u8>, String> {
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
        .encode_image(&image::RgbImage::from_pixel(szel, mag, szin))
        .map_err(|h| h.to_string())?;
    Ok(jpeg)
}

#[test]
fn besorolas_nyers_fajlnal_a_legnagyobb_beagyazott_elonezetbol_tortenik() -> Result<(), String> {
    let mut p = Proba::uj()?;
    // nyers tároló: kis kék bélyegkép, hamis JPEG-kezdet, nagy piros előnézet (a LibRaw is a
    // legnagyobbat adja: mesterséges DNG-n mérve `red`)
    let tartalom = [
        b"II*\0\x08\0\0\0".to_vec(),
        egyszinu_jpeg(32, 24, KEK)?,
        vec![0xff, 0xd8, 0xff, 0x00, 0x11, 0x22],
        egyszinu_jpeg(320, 240, PIROS)?,
        vec![0x5a; 64],
    ]
    .concat();
    fajlt_ir(&p.keptar.join("a/felvetel.NEF"), &tartalom)?;
    p.bejaras_ujra()?;
    p.besorol()?;

    let alap = SzuroAllapot::default();
    assert_eq!(
        p.keres(alap.kereses("color:red"))?,
        nevek(["a/felvetel.NEF"])
    );
    assert_eq!(p.keres(alap.kereses("color:blue"))?, nevek([]));
    // az előnézet nélküli `b/nyers.nef` is kapott (üres) sort
    assert_eq!(p.fuggoben()?, nevek([]));
    Ok(())
}

#[test]
fn a_gombok_az_index_csillagat_es_fajtajat_a_modell_szerint_szurik() -> Result<(), String> {
    let mut p = Proba::uj()?;
    let alap = SzuroAllapot::default();
    assert_eq!(
        p.keres(alap.gombnyomas(Gomb::Csillag))?,
        nevek(["a/tenger.jpg"])
    );
    assert_eq!(
        p.keres(alap.gombnyomas(Gomb::Video))?,
        nevek(["b/tenger.mp4"])
    );
    // az arcadat nincs az indexben: az arcgomb a felületen tiltott
    assert_eq!(p.keres(alap.gombnyomas(Gomb::Arc))?, nevek([]));
    assert_eq!(
        p.keres(alap.kereses("tenger").gombnyomas(Gomb::Video))?,
        nevek(["b/tenger.mp4"])
    );
    assert_eq!(
        p.keres(alap.kereses("hegy").gombnyomas(Gomb::Csillag))?,
        nevek([])
    );
    Ok(())
}

#[test]
fn az_arc_szuro_a_picasapy_ervenyes_ini_arcadatabol_fotot_ad() -> Result<(), String> {
    let mut p = Proba::uj()?;
    fajlt_ir(
        &p.keptar.join("a/.picasa.ini"),
        b"[Contacts2]\r\n0123456789abcdef=Minta Nev;;\r\n[tenger.jpg]\r\nfaces=rect64(3f845bcb59418507),0123456789abcdef\r\n",
    )?;
    assert_eq!(
        p.keres(SzuroAllapot::default().gombnyomas(Gomb::Arc))?,
        nevek(["a/tenger.jpg"])
    );
    Ok(())
}

#[test]
fn a_duplikatum_szuro_a_picasapy_gyorskulcsu_videot_is_visszaadja() -> Result<(), String> {
    let mut p = Proba::uj()?;
    assert_eq!(
        p.keres(SzuroAllapot::default().gombnyomas(Gomb::Masodpeldany))?,
        nevek(["a/hegy.jpg", "a/tenger.jpg", "b/nyers.nef", "b/tenger.mp4",])
    );
    Ok(())
}

// Az elvárások a futtatott PicasaPy `photos_with_faces` és `_duplicate_records` eredményei.

#[test]
fn az_arc_szuro_a_regi_picasa_ini_arcadatat_is_latja() -> Result<(), String> {
    let mut p = Proba::uj()?;
    let ini = format!("{NEVJEGY}[regi.jpg]\r\n{ARC}");
    hozzaad(
        &mut p,
        &[("c/regi.jpg", b"regi"), ("c/Picasa.ini", ini.as_bytes())],
    )?;
    assert_eq!(
        p.keres(SzuroAllapot::default().gombnyomas(Gomb::Arc))?,
        nevek(["c/regi.jpg"])
    );
    Ok(())
}

#[test]
fn a_rejtett_kep_szamit_a_masodpeldanyhoz_de_sem_ott_sem_az_arcoknal_nem_latszik(
) -> Result<(), String> {
    let mut p = Proba::uj()?;
    let ini = format!("{NEVJEGY}[latszik.jpg]\r\n{ARC}[rejtett.jpg]\r\nhidden=yes\r\n{ARC}");
    hozzaad(
        &mut p,
        &[
            ("c/latszik.jpg", b"rejtett-par"),
            ("c/rejtett.jpg", b"rejtett-par"),
            ("c/.picasa.ini", ini.as_bytes()),
        ],
    )?;
    let alap = SzuroAllapot::default();
    assert_eq!(
        p.keres(alap.gombnyomas(Gomb::Masodpeldany))?,
        nevek([
            "a/hegy.jpg",
            "a/tenger.jpg",
            "b/nyers.nef",
            "b/tenger.mp4",
            "c/latszik.jpg",
        ])
    );
    assert_eq!(
        p.keres(alap.gombnyomas(Gomb::Arc))?,
        nevek(["c/latszik.jpg"])
    );
    Ok(())
}

#[test]
fn a_rejtett_mappa_sem_a_masodpeldanyba_sem_az_arcok_koze_nem_szamit() -> Result<(), String> {
    let mut p = Proba::uj()?;
    let lathato = format!("{NEVJEGY}[ikertag.jpg]\r\n{ARC}");
    let rejtett =
        format!("[Picasa]\r\nP2category=Hidden Folders\r\n{NEVJEGY}[titkos.jpg]\r\n{ARC}");
    hozzaad(
        &mut p,
        &[
            ("c/ikertag.jpg", b"mappa-par"),
            ("c/.picasa.ini", lathato.as_bytes()),
            ("d/titkos.jpg", b"mappa-par"),
            ("d/.picasa.ini", rejtett.as_bytes()),
        ],
    )?;
    let alap = SzuroAllapot::default();
    assert_eq!(
        p.keres(alap.gombnyomas(Gomb::Masodpeldany))?,
        nevek(["a/hegy.jpg", "a/tenger.jpg", "b/nyers.nef", "b/tenger.mp4",])
    );
    assert_eq!(
        p.keres(alap.gombnyomas(Gomb::Arc))?,
        nevek(["c/ikertag.jpg"])
    );
    Ok(())
}

#[test]
fn a_masodpeldany_nezetben_beirt_kereses_minden_talalatot_mutat() -> Result<(), String> {
    let mut p = Proba::uj()?;
    hozzaad(&mut p, &[("c/hegyes.jpg", b"egyedi")])?;
    let dupe = SzuroAllapot::default().masodpeldany_nezet();
    assert_eq!(
        p.keres(dupe.kereses("heg"))?,
        nevek(["a/hegy.jpg", "c/hegyes.jpg"])
    );
    Ok(())
}

#[test]
fn az_uj_mappaallapot_a_kovetkezo_keresesben_mar_latszik() -> Result<(), String> {
    let mut p = Proba::uj()?;
    let alap = SzuroAllapot::default();
    // a gombhoz gyűjtött jellemzők is elévülnek a változással
    assert_eq!(
        p.keres(alap.gombnyomas(Gomb::Video))?,
        nevek(["b/tenger.mp4"])
    );
    fajlt_ir(&p.keptar.join("c/uj.mp4"), b"teszt")?;
    p.kuldo
        .send(KeresoKeres::Mappak(pr_scan::fa_beolvas(&p.keptar)))
        .map_err(|h| h.to_string())?;
    assert_eq!(p.keres(alap.kereses("uj"))?, nevek(["c/uj.mp4"]));
    assert_eq!(
        p.keres(alap.gombnyomas(Gomb::Video))?,
        nevek(["b/tenger.mp4", "c/uj.mp4"])
    );
    Ok(())
}

#[test]
fn a_nem_nyithato_index_hibauzenetet_ad_nem_ures_talalatot() -> Result<(), String> {
    let mappa = TesztMappa::uj()?;
    let (ki, valaszok) = mpsc::channel();
    // az index helyén lévő mappa nem hozható létre, mert a szülője egy fájl
    let fajl = mappa.0.join("fajl");
    fajlt_ir(&fajl, b"nem mappa")?;
    let kuldo = indit_kereso(fajl.join("index.sqlite"), ki);
    kuldo
        .send(KeresoKeres::Szures {
            sorszam: 7,
            szuro: SzuroAllapot::default().kereses("x"),
            rejtettek_latszanak: false,
        })
        .map_err(|h| h.to_string())?;
    let valasz = valaszok
        .recv_timeout(Duration::from_secs(10))
        .map_err(|h| h.to_string())?;
    assert!(matches!(
        valasz,
        Eredmeny::Kereses {
            sorszam: 7,
            talalat: Err(_)
        }
    ));
    Ok(())
}

#[test]
fn az_allapotsor_adatait_a_friss_indexbol_adja() -> Result<(), String> {
    let p = Proba::uj()?;
    fajlt_ir(&p.keptar.join("c/uj.mp4"), b"hosszabb teszt")?;
    for keres in [
        KeresoKeres::Mappak(pr_scan::fa_beolvas(&p.keptar)),
        KeresoKeres::AllapotAdatok,
    ] {
        p.kuldo.send(keres).map_err(|h| h.to_string())?;
    }
    let valasz = p
        .valaszok
        .recv_timeout(Duration::from_secs(10))
        .map_err(|h| h.to_string())?;
    let Eredmeny::AllapotAdatok {
        adatok: Some(adatok),
        kerelmek: 1,
    } = valasz
    else {
        return Err("nem az állapotsor adatai érkeztek".to_string());
    };
    assert_eq!(adatok.len(), 5);
    let uj = adatok.get(p.keptar.join("c").join("uj.mp4").as_os_str());
    assert_eq!(uj.map(|adat| adat.meret), Some(14));
    Ok(())
}

#[test]
fn az_osszevont_allapotsori_keresekre_egy_valasz_jon_a_darabszammal_hibanal_is(
) -> Result<(), String> {
    let mappa = TesztMappa::uj()?;
    let fajl = mappa.0.join("fajl");
    fajlt_ir(&fajl, b"nem mappa")?;
    let (ki, valaszok) = mpsc::channel();
    // a kérések a szál indulása előtt felgyűlnek, a küldő zárása után a szál leáll
    let (kuldo, be) = mpsc::channel();
    for _ in 0..2 {
        kuldo
            .send(KeresoKeres::AllapotAdatok)
            .map_err(|h| h.to_string())?;
    }
    drop(kuldo);

    Kereso::uj(fajl.join("index.sqlite")).futtat(&be, &ki);

    let valasz = valaszok.try_recv().map_err(|h| h.to_string())?;
    assert!(matches!(
        valasz,
        Eredmeny::AllapotAdatok {
            adatok: None,
            kerelmek: 2
        }
    ));
    assert!(valaszok.try_recv().is_err());
    Ok(())
}

#[test]
fn az_elso_kor_indexhibaja_megmarad_a_kovetkezo_korben_erkezo_allapotadatokig() -> Result<(), String>
{
    let p = Proba::uj()?;
    let mentett_index = p._mappa.0.join("index.sqlite.bak");
    std::fs::rename(&p.index_ut, &mentett_index).map_err(|h| h.to_string())?;
    std::fs::create_dir(&p.index_ut).map_err(|h| h.to_string())?;

    // 1. kör: csak Mappak (és egy szűrés, hogy az 1. kör végét meg lehessen várni)
    p.kuldo
        .send(KeresoKeres::Mappak(pr_scan::fa_beolvas(&p.keptar)))
        .map_err(|h| h.to_string())?;
    p.kuldo
        .send(KeresoKeres::Szures {
            sorszam: 1,
            szuro: SzuroAllapot::default().kereses("tenger"),
            rejtettek_latszanak: false,
        })
        .map_err(|h| h.to_string())?;
    let elso_valasz = p
        .valaszok
        .recv_timeout(Duration::from_secs(10))
        .map_err(|h| h.to_string())?;
    assert!(matches!(
        elso_valasz,
        Eredmeny::Kereses {
            sorszam: 1,
            talalat: Err(_)
        }
    ));

    // az index helyreáll, de új Mappak még nem jött; a 2. körben AllapotAdatok érkezik
    std::fs::remove_dir(&p.index_ut).map_err(|h| h.to_string())?;
    std::fs::rename(&mentett_index, &p.index_ut).map_err(|h| h.to_string())?;
    p.kuldo
        .send(KeresoKeres::AllapotAdatok)
        .map_err(|h| h.to_string())?;
    let masodik_valasz = p
        .valaszok
        .recv_timeout(Duration::from_secs(10))
        .map_err(|h| h.to_string())?;
    assert!(
        matches!(
            masodik_valasz,
            Eredmeny::AllapotAdatok {
                adatok: None,
                kerelmek: 1
            }
        ),
        "az első kör indexhibája elveszett a második körös adatkérelemig"
    );

    // 3. kör: egy valóban sikeres Mappak frissítés után az AllapotAdatok már adhat adatot
    p.kuldo
        .send(KeresoKeres::Mappak(pr_scan::fa_beolvas(&p.keptar)))
        .map_err(|h| h.to_string())?;
    p.kuldo
        .send(KeresoKeres::AllapotAdatok)
        .map_err(|h| h.to_string())?;
    let harmadik_valasz = p
        .valaszok
        .recv_timeout(Duration::from_secs(10))
        .map_err(|h| h.to_string())?;
    assert!(matches!(
        harmadik_valasz,
        Eredmeny::AllapotAdatok {
            adatok: Some(_),
            kerelmek: 1
        }
    ));
    Ok(())
}
