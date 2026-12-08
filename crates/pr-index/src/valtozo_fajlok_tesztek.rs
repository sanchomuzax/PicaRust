use std::fs::{self, FileTimes, OpenOptions};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pr_scan::fa_beolvas;
use rusqlite::Connection;

use super::Index;

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj() -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
        let ido = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|hiba| hiba.to_string())?
            .as_nanos();
        let ut = munkafa.join(".tmp").join(format!(
            "pr-index-valtozo-fajlok-{}-{ido}",
            std::process::id()
        ));
        fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Deref for TesztMappa {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ido_beallit(fajl: &Path, mtime_ns: u64) -> Result<(), String> {
    let modified = UNIX_EPOCH + Duration::from_nanos(mtime_ns);
    OpenOptions::new()
        .write(true)
        .open(fajl)
        .and_then(|fajl| fajl.set_times(FileTimes::new().set_modified(modified)))
        .map_err(|hiba| hiba.to_string())
}

fn picasapy_mintak(gy: &Path) -> Result<PathBuf, String> {
    let cel = gy.join("mintak");
    let generalo = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/generate_metadata_225.py");
    let kimenet = Command::new("python3")
        .arg(generalo)
        .arg(&cel)
        .output()
        .map_err(|hiba| hiba.to_string())?;
    if !kimenet.status.success() {
        return Err(String::from_utf8_lossy(&kimenet.stderr).into_owned());
    }
    Ok(cel)
}

fn picasapy_album(gy: &Path) -> Result<PathBuf, String> {
    let album = gy.join("konyvtar").join("album");
    fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let mintak = picasapy_mintak(gy)?;
    let valtozo = album.join("changed.jpg");
    let masik = album.join("other.jpg");
    fs::copy(mintak.join("dated.jpg"), &valtozo).map_err(|hiba| hiba.to_string())?;
    fs::copy(mintak.join("plain.jpg"), &masik).map_err(|hiba| hiba.to_string())?;
    ido_beallit(&valtozo, 1_700_000_000_000_000_000)?;
    ido_beallit(&masik, 1_700_000_000_000_000_000)?;
    Ok(album)
}

fn valtoztatott_tartalom(fajl: &Path) -> Result<(), String> {
    let tartalom = fs::read(fajl).map_err(|hiba| hiba.to_string())?;
    let regi_datum = b"2024:05:06 07:08:09";
    if !tartalom
        .windows(regi_datum.len())
        .any(|ablak| ablak == regi_datum)
    {
        return Err("hiányzik a várt PicasaPy EXIF-dátum".to_string());
    }
    let hely = tartalom
        .windows(regi_datum.len())
        .position(|ablak| ablak == regi_datum)
        .ok_or_else(|| "hiányzik a várt PicasaPy EXIF-dátum".to_string())?;
    let mut uj_tartalom = tartalom;
    uj_tartalom.splice(
        hely..hely + regi_datum.len(),
        b"2025:05:06 07:08:09".iter().copied(),
    );
    uj_tartalom.extend_from_slice(&[0, 0, 0, 0]);
    fs::write(fajl, uj_tartalom).map_err(|hiba| hiba.to_string())?;
    ido_beallit(fajl, 1_700_000_018_000_000_000)
}

fn indito_valtozas(fajl: &Path) -> Result<(), String> {
    OpenOptions::new()
        .append(true)
        .open(fajl)
        .and_then(|mut adat| std::io::Write::write_all(&mut adat, &[0]))
        .map_err(|hiba| hiba.to_string())?;
    ido_beallit(fajl, 1_700_000_009_000_000_000)
}

fn picasapy_meresi_sor(eset: &str, fazis: &str) -> Result<Vec<String>, String> {
    let tabla = include_str!("valtozo_fajlok_247_meres.tsv");
    tabla
        .lines()
        .skip(1)
        .map(|sor| sor.split('\t').map(str::to_string).collect::<Vec<_>>())
        .find(|sor| {
            sor.first().is_some_and(|ertek| ertek == eset)
                && sor.get(1).is_some_and(|ertek| ertek == fazis)
        })
        .ok_or_else(|| format!("nincs PicasaPy-mérési sor: {eset}/{fazis}"))
}

fn picasapy_kepet_ellenoriz(kep: &crate::KepBongeszesiSor, sor: &[String]) -> Result<(), String> {
    assert_eq!(sor.len(), 9);
    let meret = sor[2].parse::<u64>().map_err(|hiba| hiba.to_string())?;
    let mtime_ns = sor[3].parse::<i128>().map_err(|hiba| hiba.to_string())?;
    assert_eq!(kep.meret, meret);
    assert_eq!(kep.mtime_ns, mtime_ns);
    assert_eq!(
        kep.taken_at.as_deref(),
        (sor[4] != "NULL").then_some(sor[4].as_str())
    );
    assert_eq!(
        kep.width
            .map(|ertek| ertek.to_string())
            .unwrap_or_else(|| "NULL".to_string()),
        sor[5]
    );
    assert_eq!(
        kep.height
            .map(|ertek| ertek.to_string())
            .unwrap_or_else(|| "NULL".to_string()),
        sor[6]
    );
    Ok(())
}

#[test]
fn bejaras_utan_valtozo_kepnel_a_tobbi_kep_frissul_es_a_kovetkezo_kor_atveszi() -> Result<(), String>
{
    let gy = TesztMappa::uj()?;
    let fajl = gy.join("index.sqlite");
    let album = picasapy_album(&gy)?;
    let gyoker = album
        .parent()
        .ok_or_else(|| "hiányzik a képtár".to_string())?;
    let valtozo = album.join("valtozo.jpg");
    fs::rename(album.join("changed.jpg"), &valtozo).map_err(|hiba| hiba.to_string())?;
    let masik = album.join("other.jpg");

    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    let kezdo = index
        .frissit(&fa_beolvas(gyoker))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(kezdo.uj, 2);
    indito_valtozas(&valtozo)?;
    let cel_mappak = fa_beolvas(gyoker);
    let zar = Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    zar.execute_batch("BEGIN IMMEDIATE; UPDATE mappak SET nev = 'zárolt'")
        .map_err(|hiba| hiba.to_string())?;
    let (busy_kuldo, busy_fogado) = mpsc::channel();
    index
        .kapcsolat
        .busy_handler(Some(move |ujraproba| {
            if ujraproba == 0 {
                let _ = busy_kuldo.send(());
            }
            true
        }))
        .map_err(|hiba| hiba.to_string())?;

    let munkas = std::thread::spawn(move || {
        let frissites = index.frissit(&cel_mappak);
        (index, frissites)
    });
    let busy_esemeny = busy_fogado.recv_timeout(Duration::from_secs(2));
    let modositas = if busy_esemeny.is_ok() {
        valtoztatott_tartalom(&valtozo)
    } else {
        Ok(())
    };
    let zar_feloldasa = zar.execute_batch("ROLLBACK");
    let (mut index, frissites) = munkas
        .join()
        .map_err(|_| "a frissítő munkaszál összeomlott".to_string())?;
    assert!(
        busy_esemeny.is_ok(),
        "a frissítés nem jelzett zárra várást a tranzakció megkezdésekor"
    );
    modositas?;
    zar_feloldasa.map_err(|hiba| hiba.to_string())?;
    let frissites = frissites.map_err(|hiba| hiba.to_string())?;
    assert_eq!(frissites.kepek, 2);
    assert_eq!(frissites.modosult, 1);

    let elso_kor = index
        .kepek_bongeszeshez(&album)
        .map_err(|hiba| hiba.to_string())?;
    let valtozo_elso = elso_kor
        .iter()
        .find(|kep| kep.ut == valtozo)
        .ok_or_else(|| "a változó kép kimaradt az első körből".to_string())?;
    let vart_elso = picasapy_meresi_sor("metaadat_utan", "elso")?;
    picasapy_kepet_ellenoriz(valtozo_elso, &vart_elso)?;
    assert!(elso_kor.iter().any(|kep| kep.ut == masik));
    let masik_kep = elso_kor
        .iter()
        .find(|kep| kep.ut == masik)
        .ok_or_else(|| "a másik kép kimaradt az első körből".to_string())?;
    assert_eq!(
        masik_kep.meret,
        vart_elso[7]
            .parse::<u64>()
            .map_err(|hiba| hiba.to_string())?
    );

    let masodik_frissites = index
        .frissit(&fa_beolvas(gyoker))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(masodik_frissites.modosult, 1);
    let masodik_kor = index
        .kepek_bongeszeshez(&album)
        .map_err(|hiba| hiba.to_string())?;
    let valtozo_masodik = masodik_kor
        .iter()
        .find(|kep| kep.ut == valtozo)
        .ok_or_else(|| "a változó kép kimaradt a következő körből".to_string())?;
    let vart_masodik = picasapy_meresi_sor("metaadat_utan", "kovetkezo")?;
    picasapy_kepet_ellenoriz(valtozo_masodik, &vart_masodik)?;
    Ok(())
}

#[test]
fn bejaras_es_metaadat_kozott_valtozo_kep_picasapy_szerint_frissul() -> Result<(), String> {
    let gy = TesztMappa::uj()?;
    let album = picasapy_album(&gy)?;
    let gyoker = album
        .parent()
        .ok_or_else(|| "hiányzik a képtár".to_string())?;
    let fajl = gy.join("index.sqlite");
    let valtozo = album.join("changed.jpg");
    let masik = album.join("other.jpg");
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(gyoker))
        .map_err(|hiba| hiba.to_string())?;

    indito_valtozas(&valtozo)?;
    let bejaras = fa_beolvas(gyoker);
    valtoztatott_tartalom(&valtozo)?;
    let frissites = index.frissit(&bejaras).map_err(|hiba| hiba.to_string())?;
    assert_eq!(frissites.modosult, 1);
    let elso_kor = index
        .kepek_bongeszeshez(&album)
        .map_err(|hiba| hiba.to_string())?;
    let kep = elso_kor
        .iter()
        .find(|kep| kep.ut == valtozo)
        .ok_or_else(|| "a változott kép kimaradt az első körből".to_string())?;
    let vart_elso = picasapy_meresi_sor("bejaras_metaadat_elott", "elso")?;
    picasapy_kepet_ellenoriz(kep, &vart_elso)?;
    assert!(elso_kor.iter().any(|kep| kep.ut == masik));

    let kovetkezo = index
        .frissit(&fa_beolvas(gyoker))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(kovetkezo.modosult, 1);
    let kovetkezo_kor = index
        .kepek_bongeszeshez(&album)
        .map_err(|hiba| hiba.to_string())?;
    let kep = kovetkezo_kor
        .iter()
        .find(|kep| kep.ut == valtozo)
        .ok_or_else(|| "a változott kép kimaradt a következő körből".to_string())?;
    let vart_kovetkezo = picasapy_meresi_sor("bejaras_metaadat_elott", "kovetkezo")?;
    picasapy_kepet_ellenoriz(kep, &vart_kovetkezo)?;
    Ok(())
}

#[test]
fn bombahatar_feletti_jpeg_ures_metaadatot_ad_az_indexben() -> Result<(), String> {
    let gy = TesztMappa::uj()?;
    let gyoker = gy.join("konyvtar");
    let album = gyoker.join("album");
    fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let bomba = album.join("bombahatar.jpg");
    fs::write(
        &bomba,
        [
            0xff, 0xd8, 0xff, 0xc0, 0x00, 0x0b, 0x08, 0x6a, 0xaa, 0x0c, 0xcd, 0x01, 0x01, 0x11,
            0x00, 0xff, 0xda, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3f, 0x00, 0x00, 0xff, 0xd9,
        ],
    )
    .map_err(|hiba| hiba.to_string())?;
    ido_beallit(&bomba, 1_700_000_000_000_000_000)?;
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&gyoker))
        .map_err(|hiba| hiba.to_string())?;

    let kepek = index
        .kepek_bongeszeshez(&album)
        .map_err(|hiba| hiba.to_string())?;
    let kep = kepek
        .iter()
        .find(|kep| kep.ut == bomba)
        .ok_or_else(|| "a képpontszám-határ fölötti kép kimaradt az indexből".to_string())?;
    let vart = picasapy_meresi_sor("pixelhatar_felett", "index")?;
    picasapy_kepet_ellenoriz(kep, &vart)?;
    assert_eq!(kep.orientation, 1);
    assert_eq!(kep.exif_lat, None);
    assert_eq!(kep.exif_lon, None);
    assert_eq!(
        kep.meret,
        fs::metadata(&bomba).map_err(|hiba| hiba.to_string())?.len()
    );
    Ok(())
}

#[test]
fn bombahatar_alatti_jpeg_meretet_es_metaadatot_ir_az_indexbe() -> Result<(), String> {
    let gy = TesztMappa::uj()?;
    let gyoker = gy.join("konyvtar");
    let album = gyoker.join("album");
    fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let kep_ut = album.join("hatar_alatti.jpg");
    let bajtok = [
        0xff, 0xd8, 0xff, 0xc0, 0x00, 0x0b, 0x08, 0x6a, 0xa9, 0x0c, 0xcd, 0x01, 0x01, 0x11, 0x00,
        0xff, 0xda, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3f, 0x00, 0x00, 0xff, 0xd9,
    ];
    fs::write(&kep_ut, bajtok).map_err(|hiba| hiba.to_string())?;
    ido_beallit(&kep_ut, 1_700_000_000_000_000_000)?;
    let vart_meret = fs::metadata(&kep_ut)
        .map_err(|hiba| hiba.to_string())?
        .len();
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&gyoker))
        .map_err(|hiba| hiba.to_string())?;

    let kepek = index
        .kepek_bongeszeshez(&album)
        .map_err(|hiba| hiba.to_string())?;
    let kep = kepek
        .iter()
        .find(|kep| kep.ut == kep_ut)
        .ok_or_else(|| "a képpontszám-határ alatti kép kimaradt az indexből".to_string())?;
    let vart = picasapy_meresi_sor("pixelhatar_alatt", "index")?;
    picasapy_kepet_ellenoriz(kep, &vart)?;
    assert_eq!(kep.meret, vart_meret);
    assert_eq!(kep.width, Some(3277));
    assert_eq!(kep.height, Some(27305));
    Ok(())
}

#[test]
fn bejaras_utan_torolt_kep_picasapy_szerint_megmarad_az_adott_korben() -> Result<(), String> {
    let gy = TesztMappa::uj()?;
    let album = picasapy_album(&gy)?;
    let gyoker = album
        .parent()
        .ok_or_else(|| "hiányzik a képtár".to_string())?;
    let fajl = gy.join("index.sqlite");
    let valtozo = album.join("changed.jpg");
    let masik = album.join("other.jpg");
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(gyoker))
        .map_err(|hiba| hiba.to_string())?;

    indito_valtozas(&valtozo)?;
    let bejaras = fa_beolvas(gyoker);
    fs::remove_file(&valtozo).map_err(|hiba| hiba.to_string())?;
    let frissites = index.frissit(&bejaras).map_err(|hiba| hiba.to_string())?;
    assert_eq!(frissites.modosult, 1);
    let elso_kor = index
        .kepek_bongeszeshez(&album)
        .map_err(|hiba| hiba.to_string())?;
    let kep = elso_kor
        .iter()
        .find(|kep| kep.ut == valtozo)
        .ok_or_else(|| "a bejárás után törölt kép kimaradt az adott körből".to_string())?;
    let vart_elso = picasapy_meresi_sor("bejaras_utan_torles", "elso")?;
    assert_eq!(
        kep.meret,
        vart_elso[2]
            .parse::<u64>()
            .map_err(|hiba| hiba.to_string())?
    );
    assert_eq!(
        kep.mtime_ns,
        vart_elso[3]
            .parse::<i128>()
            .map_err(|hiba| hiba.to_string())?
    );
    assert_eq!(kep.taken_at, None);
    assert_eq!(kep.width, None);
    assert_eq!(kep.height, None);
    assert!(elso_kor.iter().any(|kep| kep.ut == masik));

    let kovetkezo = index
        .frissit(&fa_beolvas(gyoker))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(kovetkezo.torolt, 1);
    let kovetkezo_kor = index
        .kepek_bongeszeshez(&album)
        .map_err(|hiba| hiba.to_string())?;
    assert!(!kovetkezo_kor.iter().any(|kep| kep.ut == valtozo));
    Ok(())
}
