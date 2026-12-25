use std::cell::Cell;
use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use pr_thumbs::dhash::compute_dhash;

use super::{
    athelyezes_duplikatumok_mappaba, duplikatumok_gyujtomappa_e, keres_duplikatumokat, sha256_fajl,
    KeresesFazis, ALAP_PHASH_KUSZOB, DUPLIKATUMOK_ALMAPPA, MAR_DUPLIKATUMOK_MAPPABAN_HIBA,
};
use crate::gyujtemeny_jelszo::md5;
use crate::munkasok::picasa_gyorskulcs;

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?;
        let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let ut = gyoker.join(".tmp").join(format!(
            "pr-duplikatum-{nev}-{}-{sorszam}",
            std::process::id()
        ));
        if ut.exists() {
            fs::remove_dir_all(&ut).map_err(|h| h.to_string())?;
        }
        fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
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

fn picasapy_minta_mappa() -> Result<PathBuf, String> {
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    Ok(gyoker.join("crates/pr-app/referencia/picasapy-dedup"))
}

fn nevek(utak: &[PathBuf]) -> String {
    utak.iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect::<Vec<_>>()
        .join(",")
}

#[test]
fn az_elvart_csoportok_es_tavolsagok_egyeznek_a_picasapy_meresevel() -> Result<(), String> {
    let _ = md5(b"");
    let alap = picasapy_minta_mappa()?;
    let meres = fs::read_to_string(alap.join("meres.txt")).map_err(|h| h.to_string())?;
    let mut vart_pontos = Vec::new();
    let mut vart_hasonlo = Vec::new();
    for sor in meres.lines() {
        let mezok: Vec<&str> = sor.split('\t').collect();
        if mezok.first() == Some(&"exact") && mezok.len() >= 3 {
            vart_pontos.push((mezok[1].to_string(), mezok[2].to_string()));
        } else if mezok.first() == Some(&"similar") && mezok.len() >= 3 {
            let tav: u32 = mezok[1]
                .parse()
                .map_err(|h: std::num::ParseIntError| h.to_string())?;
            vart_hasonlo.push((tav, mezok[2].to_string()));
        }
    }
    assert!(!vart_pontos.is_empty());
    assert!(!vart_hasonlo.is_empty());

    let minta = alap.join("minta");
    let mut utak = Vec::new();
    for bejegyzes in fs::read_dir(&minta).map_err(|h| h.to_string())? {
        let ut = bejegyzes.map_err(|h| h.to_string())?.path();
        if ut.is_file() {
            utak.push(ut);
        }
    }
    // Fordított sorrendben adjuk át: a kimenet determinisztikus marad.
    utak.sort();
    utak.reverse();

    let jelentes = keres_duplikatumokat(
        &utak,
        ALAP_PHASH_KUSZOB,
        |_, _, _| false,
        || false,
        compute_dhash,
        picasa_gyorskulcs,
    );
    assert!(!jelentes.megszakitva);

    let kapott_pontos: Vec<_> = jelentes
        .pontos_csoportok
        .iter()
        .map(|g| (g.tartalom_hash.clone(), nevek(&g.utak)))
        .collect();
    assert_eq!(kapott_pontos, vart_pontos);

    let kapott_hasonlo: Vec<_> = jelentes
        .hasonlo_csoportok
        .iter()
        .map(|g| (g.max_tavolsag, nevek(&g.utak)))
        .collect();
    assert_eq!(kapott_hasonlo, vart_hasonlo);
    Ok(())
}

#[test]
fn a_megszakitott_kereses_ures_csoportot_ad_es_a_gyorstar_folytatja() -> Result<(), String> {
    let minta = picasapy_minta_mappa()?.join("minta");
    let alak = [
        minta.join("a1.jpg"),
        minta.join("a2.jpg"),
        minta.join("c1.png"),
        minta.join("c2_mod.jpg"),
    ];
    let elemzett = Cell::new(0_usize);
    let mut cache = std::collections::HashMap::<PathBuf, u64>::new();
    let megall = Cell::new(false);

    let elso = keres_duplikatumokat(
        &alak,
        ALAP_PHASH_KUSZOB,
        |fazis, _kesz, _ossz| matches!(fazis, KeresesFazis::Phash),
        || megall.get(),
        |ut| {
            let ertek = compute_dhash(ut);
            if let Some(h) = ertek {
                cache.insert(ut.to_path_buf(), h);
                elemzett.set(elemzett.get() + 1);
                if elemzett.get() >= 2 {
                    megall.set(true);
                }
            }
            ertek
        },
        picasa_gyorskulcs,
    );
    assert!(elso.megszakitva);
    assert!(elso.pontos_csoportok.is_empty());
    assert!(elso.hasonlo_csoportok.is_empty());
    let elso_elemzes = elemzett.get();
    assert!(
        (2..4).contains(&elso_elemzes),
        "részleges elemzés várt: {elso_elemzes}"
    );

    let masodik_szamitas = Cell::new(0_usize);
    let masodik = keres_duplikatumokat(
        &alak,
        ALAP_PHASH_KUSZOB,
        |_, _, _| false,
        || false,
        |ut| {
            if let Some(&regi) = cache.get(ut) {
                return Some(regi);
            }
            masodik_szamitas.set(masodik_szamitas.get() + 1);
            compute_dhash(ut)
        },
        picasa_gyorskulcs,
    );
    assert!(!masodik.megszakitva);
    assert_eq!(masodik_szamitas.get(), alak.len() - cache.len());
    assert_eq!(masodik.pontos_csoportok.len(), 1);
    assert_eq!(masodik.hasonlo_csoportok.len(), 1);
    Ok(())
}

#[test]
fn a_duplikatumok_mappaba_athelyezes_nem_agyazodik_onmagaba_es_koveti_az_init() -> Result<(), String>
{
    let alap = TesztMappa::uj("athelyezes")?;
    let mappa = alap.join("Nyaralás");
    let orig = mappa.join("Originals");
    fs::create_dir_all(&orig).map_err(|h| h.to_string())?;
    let kep = mappa.join("kep.jpg");
    let kep_orig = orig.join("kep.jpg");
    fs::write(&kep, b"kep").map_err(|h| h.to_string())?;
    fs::write(&kep_orig, b"orig").map_err(|h| h.to_string())?;
    fs::write(mappa.join(".picasa.ini"), "[kep.jpg]\r\nstar=yes\r\n").map_err(|h| h.to_string())?;

    let cel = athelyezes_duplikatumok_mappaba(&kep)?;
    let vart_mappa = mappa.join("Duplikátumok");
    assert_eq!(cel, vart_mappa.join("kep.jpg"));
    assert!(cel.is_file());
    assert!(vart_mappa.join("Originals").join("kep.jpg").is_file());
    assert!(!kep.exists());
    let ini = fs::read_to_string(vart_mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
    assert!(ini.contains("[kep.jpg]"), "{ini}");
    assert!(ini.contains("star=yes"), "a csillag nem került át: {ini}");
    let forras_ini = fs::read_to_string(mappa.join(".picasa.ini")).unwrap_or_default();
    assert!(
        !forras_ini.contains("[kep.jpg]"),
        "a forrásban maradt: {forras_ini}"
    );

    assert!(duplikatumok_gyujtomappa_e(&vart_mappa));
    assert!(duplikatumok_gyujtomappa_e(&mappa.join("duplikátumok")));
    assert!(!duplikatumok_gyujtomappa_e(&mappa));

    let Err(hiba) = athelyezes_duplikatumok_mappaba(&cel) else {
        return Err("beágyazás tiltott".to_owned());
    };
    assert_eq!(hiba, MAR_DUPLIKATUMOK_MAPPABAN_HIBA);
    assert!(cel.is_file());
    assert!(!vart_mappa.join("Duplikátumok").exists());
    Ok(())
}

#[test]
fn a_kuszob_hatara_tiz_bit_meg_hasonlo_tizenegy_mar_nem() -> Result<(), String> {
    let alap = TesztMappa::uj("kuszob")?;
    let a = alap.join("a.jpg");
    let b = alap.join("b.jpg");
    // eltérő méret: pontos csoport nem keletkezhet, csak a lenyomat dönt
    fs::write(&a, b"a").map_err(|h| h.to_string())?;
    fs::write(&b, b"bb").map_err(|h| h.to_string())?;
    for (bitek, vart) in [(ALAP_PHASH_KUSZOB, 1_usize), (ALAP_PHASH_KUSZOB + 1, 0)] {
        let masik = (1_u64 << bitek) - 1;
        let jelentes = keres_duplikatumokat(
            &[a.clone(), b.clone()],
            ALAP_PHASH_KUSZOB,
            |_, _, _| false,
            || false,
            |ut| Some(if ut == a.as_path() { 0 } else { masik }),
            picasa_gyorskulcs,
        );
        assert_eq!(
            jelentes.hasonlo_csoportok.len(),
            vart,
            "{bitek} bit eltérés"
        );
    }
    Ok(())
}

#[test]
fn nevutkozesnel_a_fajl_helyben_marad_es_a_picasapy_hibajat_adja() -> Result<(), String> {
    let alap = TesztMappa::uj("utkozes")?;
    let gyujto = alap.join(DUPLIKATUMOK_ALMAPPA);
    fs::create_dir_all(&gyujto).map_err(|h| h.to_string())?;
    let kep = alap.join("kep.jpg");
    let foglalo = gyujto.join("kep.jpg");
    fs::write(&kep, b"uj").map_err(|h| h.to_string())?;
    fs::write(&foglalo, b"regi").map_err(|h| h.to_string())?;

    let Err(hiba) = athelyezes_duplikatumok_mappaba(&kep) else {
        return Err("a PicasaPy `move_photo` ütközésnél hibát ad".to_owned());
    };
    assert_eq!(
        hiba,
        format!("A célfájl már létezik: {}", foglalo.display())
    );
    assert_eq!(fs::read(&kep).map_err(|h| h.to_string())?, b"uj");
    assert_eq!(fs::read(&foglalo).map_err(|h| h.to_string())?, b"regi");
    assert!(!gyujto.join("kep-1.jpg").exists());
    Ok(())
}

/// 64 tag fölött a PicasaPy a legnagyobb távolságot a reprezentánshoz (az első taghoz) méri,
/// nem minden párhoz (`similar.py::_cluster_max_distance`).
#[test]
fn a_nagy_klaszter_tavolsaga_a_reprezentanshoz_mert_maximum() {
    let tavolsag = |darab: usize| {
        let utak: Vec<PathBuf> = (0..darab)
            .map(|i| PathBuf::from(format!("nincs/{i:03}.jpg")))
            .collect();
        let jelentes = keres_duplikatumokat(
            &utak,
            ALAP_PHASH_KUSZOB,
            |_, _, _| false,
            || false,
            |ut| {
                Some(match ut.file_name().and_then(|n| n.to_str()) {
                    Some("001.jpg") => 0b000_111,
                    Some("002.jpg") => 0b111_000,
                    _ => 0,
                })
            },
            picasa_gyorskulcs,
        );
        jelentes
            .hasonlo_csoportok
            .iter()
            .map(|csoport| (csoport.utak.len(), csoport.max_tavolsag))
            .collect::<Vec<_>>()
    };
    assert_eq!(tavolsag(64), vec![(64, 6)]);
    assert_eq!(tavolsag(65), vec![(65, 3)]);
}

/// Videónak nincs lenyomata: csak a bájtra azonos másolat kerül elő, hasonló csoportba nem jut.
#[test]
fn a_video_csak_bajtra_azonos_masolatkent_kerul_elo() -> Result<(), String> {
    let alap = TesztMappa::uj("video")?;
    let utak: Vec<PathBuf> = ["a.mp4", "b.mp4", "c.mp4"]
        .iter()
        .map(|nev| alap.join(nev))
        .collect();
    for (ut, bajt) in utak.iter().zip([7_u8, 7, 8]) {
        fs::write(ut, vec![bajt; 4096]).map_err(|h| h.to_string())?;
    }
    let jelentes = keres_duplikatumokat(
        &utak,
        ALAP_PHASH_KUSZOB,
        |_, _, _| false,
        || false,
        compute_dhash,
        picasa_gyorskulcs,
    );
    assert_eq!(jelentes.pontos_csoportok.len(), 1);
    assert_eq!(jelentes.pontos_csoportok[0].utak, utak[..2]);
    assert!(jelentes.hasonlo_csoportok.is_empty());
    Ok(())
}

/// A fájl tartalomkivonata a lemezről olvasva: a FIPS 180-4 mintái, egy több olvasási darabból
/// álló fájl (a várt érték a Python `hashlib.sha256` eredménye), és a nem olvasható fájl.
#[test]
fn a_fajl_sha256_kivonata_a_tartalombol_szamol() -> Result<(), String> {
    let mappa = TesztMappa::uj("sha256")?;
    let ures = mappa.join("ures.bin");
    let abc = mappa.join("abc.bin");
    let nagy = mappa.join("nagy.bin");
    let minta: Vec<u8> = (0..200_000_u32)
        .map(|i| u8::try_from(i % 251).unwrap_or_default())
        .collect();
    fs::write(&ures, b"").map_err(|h| h.to_string())?;
    fs::write(&abc, b"abc").map_err(|h| h.to_string())?;
    fs::write(&nagy, &minta).map_err(|h| h.to_string())?;

    assert_eq!(
        sha256_fajl(&ures).as_deref(),
        Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
    );
    assert_eq!(
        sha256_fajl(&abc).as_deref(),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    assert_eq!(
        sha256_fajl(&nagy).as_deref(),
        Some("e24bc62381f1224fbbb74688663f8f9743b9680b193edd666835e97b06e730eb")
    );
    assert_eq!(sha256_fajl(&mappa.join("nincs.bin")), None);
    Ok(())
}

#[cfg(unix)]
#[test]
fn az_athelyezes_megorzi_a_nem_utf8_fajlnevet() -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let alap = TesztMappa::uj("nem-utf8-nev")?;
    let nev = OsStr::from_bytes(b"k\xffp.jpg");
    let forras = alap.join(nev);
    fs::write(&forras, b"kep").map_err(|h| h.to_string())?;

    let cel = athelyezes_duplikatumok_mappaba(&forras)?;
    let vart = alap.join(DUPLIKATUMOK_ALMAPPA).join(nev);
    assert_eq!(cel, vart);
    assert!(vart.is_file());
    assert!(!forras.exists());
    Ok(())
}
