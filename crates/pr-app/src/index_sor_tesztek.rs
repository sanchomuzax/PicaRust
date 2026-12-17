//! A közös indexsor tesztjei (#362): a keresés és az albumfrissítés egyszerre is eredményt ad.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use super::{sorra_var, sorra_var_varakozas_jelzovel};
use crate::albumlista::AlbumLista;
use crate::albumok_olvasas::AlbumForras;
use crate::munkasok::{indit_kereso, Eredmeny, KeresoKeres, Mappa, INDEX_FAJL};
use crate::szurogombok::SzuroAllapot;

/// Ennyi idő alatt a próbaképtáron mindkét szál bőven végezne, ha nem állna sorban.
const VARAKOZAS: Duration = Duration::from_millis(500);
const HATARIDO: Duration = Duration::from_secs(10);
const KOROK: u64 = 20;

struct Gyoker(PathBuf);

impl Drop for Gyoker {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Kétképes mappa egy albummal, elindított keresőszállal és egyszer már olvasott forrással.
struct Proba {
    mappak: Vec<Mappa>,
    kereso: Sender<KeresoKeres>,
    valaszok: Receiver<Eredmeny>,
    forras: AlbumForras,
    tenger: PathBuf,
    index_ut: PathBuf,
    _gyoker: Gyoker,
}

impl Proba {
    fn uj(nev: &str) -> Result<Self, String> {
        let gyoker = Gyoker(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../.tmp")
                .join(format!("pr-362-sor-{nev}-{}", std::process::id())),
        );
        let mappa = gyoker.0.join("keptar").join("a");
        std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
        for fajl in ["tenger.jpg", "hegy.jpg"] {
            std::fs::write(mappa.join(fajl), b"teszt").map_err(|h| h.to_string())?;
        }
        std::fs::write(
            mappa.join(".picasa.ini"),
            "[.album:uj]\nname=Uj\ntoken=uj\n[hegy.jpg]\nalbums=uj\n",
        )
        .map_err(|h| h.to_string())?;
        let mappak = pr_scan::fa_beolvas(&gyoker.0.join("keptar"));
        let gyorstar = gyoker.0.join("gyorstar");
        let mut forras = AlbumForras::uj(&gyorstar);
        forras.olvas(&mappak);
        let (ki, valaszok) = mpsc::channel();
        let index_ut = gyorstar.join(INDEX_FAJL);
        Ok(Self {
            mappak,
            kereso: indit_kereso(index_ut.clone(), ki),
            valaszok,
            forras,
            tenger: mappa.join("tenger.jpg"),
            index_ut,
            _gyoker: gyoker,
        })
    }
}

/// A keresés új mappaállapottal, tehát az indexet írja is, majd kérdezi.
fn keresest_kuld(
    kereso: &Sender<KeresoKeres>,
    mappak: &[Mappa],
    sorszam: u64,
) -> Result<(), String> {
    for keres in [
        KeresoKeres::Mappak(mappak.to_vec()),
        KeresoKeres::Szures {
            sorszam,
            szuro: SzuroAllapot::default().kereses("tenger"),
            rejtettek_latszanak: false,
        },
    ] {
        kereso.send(keres).map_err(|h| h.to_string())?;
    }
    Ok(())
}

fn talalat(valaszok: &Receiver<Eredmeny>) -> Result<HashSet<PathBuf>, String> {
    match valaszok.recv_timeout(HATARIDO).map_err(|h| h.to_string())? {
        Eredmeny::Kereses { talalat, .. } => talalat?.ok_or_else(|| "nincs szűrés".to_string()),
        _ => Err("nem keresési válasz érkezett".to_string()),
    }
}

fn uj_album_kepszama(lista: Option<AlbumLista>) -> Option<usize> {
    lista?
        .albumok()
        .iter()
        .find(|sor| sor.token() == "uj")
        .map(|sor| sor.kepszam())
}

#[test]
fn a_kereses_es_az_albumfrissites_a_kozos_sorban_varja_meg_egymast() -> Result<(), String> {
    let Proba {
        mappak,
        kereso,
        valaszok,
        mut forras,
        tenger,
        index_ut,
        _gyoker,
    } = Proba::uj("sorban")?;
    // egy hosszú indexművelet helyett a teszt tartja a sort
    let sor = sorra_var(&index_ut);
    keresest_kuld(&kereso, &mappak, 1)?;
    let (album_ki, album_be) = mpsc::channel();
    let album = std::thread::spawn(move || {
        let _ = album_ki.send(forras.frissites(&mappak, true));
    });
    assert!(
        valaszok.recv_timeout(VARAKOZAS).is_err(),
        "a keresés nem várta meg a sorát"
    );
    assert!(
        album_be.try_recv().is_err(),
        "az albumfrissítés nem várta meg a sorát"
    );
    drop(sor);

    assert_eq!(talalat(&valaszok)?, HashSet::from([tenger]));
    let lista = album_be.recv_timeout(HATARIDO).map_err(|h| h.to_string())?;
    assert_eq!(uj_album_kepszama(lista), Some(1));
    let _ = album.join();
    Ok(())
}

#[test]
fn egyideju_kereses_es_albumfrissites_mellett_mindketto_eredmenyt_ad() -> Result<(), String> {
    let Proba {
        mappak,
        kereso,
        valaszok,
        mut forras,
        tenger,
        _gyoker,
        ..
    } = Proba::uj("egyideju")?;
    let album_mappak = mappak.clone();
    let album = std::thread::spawn(move || -> Vec<Option<usize>> {
        (0..KOROK)
            .map(|_| uj_album_kepszama(forras.frissites(&album_mappak, true)))
            .collect()
    });
    let vart = HashSet::from([tenger]);
    for kor in 1..=KOROK {
        keresest_kuld(&kereso, &mappak, kor)?;
        assert_eq!(talalat(&valaszok)?, vart, "{kor}. keresés");
    }
    let kepszamok = album.join().map_err(|_| "az albumszál pánikolt")?;
    assert!(
        kepszamok.iter().all(|db| *db == Some(1)),
        "hiányos albumfrissítés: {kepszamok:?}"
    );
    Ok(())
}

#[test]
fn a_kulon_indexek_sora_nem_tartja_fel_egymast() -> Result<(), String> {
    #[derive(Debug, PartialEq, Eq)]
    enum Esemeny {
        Varakozik,
        Megszerezte,
    }

    let elso = PathBuf::from("elso/index.sqlite");
    let masodik = PathBuf::from("masodik/index.sqlite");
    let elso_sor = sorra_var(&elso);
    let (esemeny_ki, esemeny_be) = mpsc::channel();
    let masodik_szal = std::thread::spawn(move || -> Result<(), String> {
        let _sor = sorra_var_varakozas_jelzovel(&masodik, || {
            let _ = esemeny_ki.send(Esemeny::Varakozik);
        });
        esemeny_ki
            .send(Esemeny::Megszerezte)
            .map_err(|hiba| hiba.to_string())?;
        Ok(())
    });

    let kulon_index_esemeny = esemeny_be
        .recv_timeout(HATARIDO)
        .map_err(|hiba| format!("a külön index nem kapott eseményt: {hiba}"))?;
    assert_eq!(
        kulon_index_esemeny,
        Esemeny::Megszerezte,
        "a külön index sora az első foglaltsága miatt várakozott"
    );
    masodik_szal
        .join()
        .map_err(|_| "a második index szála pánikolt".to_owned())??;
    drop(elso_sor);

    let ugyanaz = PathBuf::from("azonos/index.sqlite");
    let elso_sor = sorra_var(&ugyanaz);
    let (esemeny_ki, esemeny_be) = mpsc::channel();
    let masodik_szal = std::thread::spawn(move || -> Result<(), String> {
        let _sor = sorra_var_varakozas_jelzovel(&ugyanaz, || {
            let _ = esemeny_ki.send(Esemeny::Varakozik);
        });
        esemeny_ki
            .send(Esemeny::Megszerezte)
            .map_err(|hiba| hiba.to_string())?;
        Ok(())
    });

    let elso_esemeny = esemeny_be
        .recv_timeout(HATARIDO)
        .map_err(|hiba| format!("az azonos index nem küldött első eseményt: {hiba}"))?;
    assert_eq!(
        elso_esemeny,
        Esemeny::Varakozik,
        "a második szál nem várt az azonos index során"
    );
    drop(elso_sor);
    let hatarido = Instant::now() + HATARIDO;
    loop {
        let hatralevo = hatarido.saturating_duration_since(Instant::now());
        if hatralevo.is_zero() {
            return Err("az azonos index sora nem szabadult fel határidőn belül".into());
        }
        match esemeny_be
            .recv_timeout(hatralevo)
            .map_err(|hiba| format!("az azonos index nem küldött további eseményt: {hiba}"))?
        {
            Esemeny::Varakozik => continue,
            Esemeny::Megszerezte => break,
        }
    }
    masodik_szal
        .join()
        .map_err(|_| "az azonos index szála pánikolt".to_owned())??;
    Ok(())
}

#[test]
fn azonos_index_ut_kulonbozo_irasmodban_is_egy_sort_hasznal() -> Result<(), String> {
    let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("index-sor-utnormalizalas-{}", std::process::id()));
    std::fs::create_dir_all(gyoker.join("belso")).map_err(|hiba| hiba.to_string())?;
    let _gyoker = Gyoker(gyoker.clone());
    let elso_ut = gyoker.join("index.sqlite");
    let masodik_ut = gyoker.join("belso/../index.sqlite");

    let elso_sor = sorra_var(&elso_ut);
    let (esemeny_ki, esemeny_be) = mpsc::channel();
    let masodik_szal = std::thread::spawn(move || -> Result<(), String> {
        let _sor = sorra_var_varakozas_jelzovel(&masodik_ut, || {
            let _ = esemeny_ki.send("Varakozik");
        });
        esemeny_ki
            .send("Megszerezte")
            .map_err(|hiba| hiba.to_string())?;
        Ok(())
    });

    let elso_esemeny = esemeny_be
        .recv_timeout(HATARIDO)
        .map_err(|hiba| format!("az alternatív indexút nem küldött eseményt: {hiba}"))?;
    assert_eq!(
        elso_esemeny, "Varakozik",
        "ugyanaz az adatbázis két írásmóddal külön sort kapott"
    );
    drop(elso_sor);
    let hatarido = Instant::now() + HATARIDO;
    loop {
        let hatralevo = hatarido.saturating_duration_since(Instant::now());
        if hatralevo.is_zero() {
            return Err("a normalizált indexsor nem szabadult fel határidőn belül".into());
        }
        match esemeny_be
            .recv_timeout(hatralevo)
            .map_err(|hiba| format!("az alternatív indexút nem küldött további eseményt: {hiba}"))?
        {
            "Varakozik" => continue,
            "Megszerezte" => break,
            mas => return Err(format!("ismeretlen indexsor-esemény: {mas}")),
        }
    }
    masodik_szal
        .join()
        .map_err(|_| "az alternatív indexút szála pánikolt".to_owned())??;
    Ok(())
}
