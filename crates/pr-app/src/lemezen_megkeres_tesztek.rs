//! A lemezen keresés tiszta részének próbái: a három rendszer parancsa, a mappánkénti
//! csoportosítás, a kilépési kód szabálya és a hibák egymástól való függetlensége.

use super::*;
use std::ffi::OsString;
use std::sync::Mutex;

fn lista(elemek: &[&str]) -> Argumentumok {
    Argumentumok::Lista(elemek.iter().map(OsString::from).collect())
}

fn nyers(sor: &str) -> Argumentumok {
    Argumentumok::Nyers(OsString::from(sor))
}

fn kep(ut: &str) -> Celpont {
    Celpont::Kep(PathBuf::from(ut))
}

fn mappa(ut: &str) -> Celpont {
    Celpont::Mappa(PathBuf::from(ut))
}

fn sor(platform: Platform, cel: &Celpont) -> (&'static str, Argumentumok) {
    let parancs = parancssor(platform, cel);
    (parancs.program, parancs.argumentumok)
}

#[test]
fn linux_kepnel_a_mappat_nyitja_mappanal_magat() {
    assert_eq!(
        sor(Platform::Linux, &kep("/képek/nyári út/á b.jpg")),
        ("xdg-open", lista(&["/képek/nyári út"]))
    );
    assert_eq!(
        sor(Platform::Linux, &mappa("/képek/nyári út")),
        ("xdg-open", lista(&["/képek/nyári út"]))
    );
    assert_eq!(
        sor(Platform::Linux, &kep("kep.jpg")),
        ("xdg-open", lista(&["."]))
    );
}

#[test]
fn mac_kepet_kijelol_mappat_megnyit() {
    assert_eq!(
        sor(Platform::MacOs, &kep("/Képek/nyári út/á b.jpg")),
        ("open", lista(&["-R", "/Képek/nyári út/á b.jpg"]))
    );
    assert_eq!(
        sor(Platform::MacOs, &mappa("/Képek/nyári út")),
        ("open", lista(&["/Képek/nyári út"]))
    );
}

#[test]
fn windows_a_parancssort_karakterre_pontosan_adja() {
    assert_eq!(
        sor(Platform::Windows, &kep(r"C:\Képek\nyári út\á b.jpg")),
        ("explorer", nyers(r#"/select,"C:\Képek\nyári út\á b.jpg""#))
    );
    assert_eq!(
        sor(Platform::Windows, &mappa(r"C:\Képek\nyári út")),
        ("explorer", nyers(r#""C:\Képek\nyári út""#))
    );
}

#[test]
fn windows_a_perjelet_forditott_perjelre_csereli() {
    assert_eq!(
        sor(Platform::Windows, &kep("C:/Képek/a b.jpg")),
        ("explorer", nyers(r#"/select,"C:\Képek\a b.jpg""#))
    );
}

#[test]
fn mappankent_az_elso_kep_marad_a_kapott_sorrendben() {
    let kepek: Vec<PathBuf> = ["/k/b/2.jpg", "/k/a/1.jpg", "/k/b/3.jpg", "/k/a/4.jpg"]
        .iter()
        .map(PathBuf::from)
        .collect();
    assert_eq!(
        mappankent_az_elso(&kepek),
        vec![PathBuf::from("/k/b/2.jpg"), PathBuf::from("/k/a/1.jpg")]
    );
    assert!(mappankent_az_elso(&[]).is_empty());
}

#[test]
fn a_kilepesi_kod_csak_linuxon_es_macen_szamit() {
    for platform in [Platform::Linux, Platform::MacOs] {
        assert!(kilepes_hibas(platform, 1));
        assert!(kilepes_hibas(platform, -9));
        assert!(!kilepes_hibas(platform, 0));
    }
    assert!(!kilepes_hibas(Platform::Windows, 1));
}

/// Indító, amely a nevezett célnál indítási vagy kilépési hibát ad, a többinél sikert.
struct HibasIndito {
    nincs_program: &'static str,
    rossz_kod: &'static str,
    inditott: Mutex<Vec<String>>,
}

impl Indito for HibasIndito {
    fn indit(&self, parancs: &Parancssor) -> io::Result<Varakozas> {
        let szoveg = format!("{:?}", parancs.argumentumok);
        if let Ok(mut inditott) = self.inditott.lock() {
            inditott.push(szoveg.clone());
        }
        if szoveg.contains(self.nincs_program) {
            return Err(io::Error::from(io::ErrorKind::NotFound));
        }
        let kod = if szoveg.contains(self.rossz_kod) {
            3
        } else {
            0
        };
        Ok(Box::new(move || Ok(kod)))
    }
}

fn futtatas(platform: Platform, celok: &[Celpont]) -> (Vec<String>, usize) {
    let indito = HibasIndito {
        nincs_program: "egy",
        rossz_kod: "ketto",
        inditott: Mutex::new(Vec::new()),
    };
    let hibak = Mutex::new(Vec::new());
    futtat(platform, celok, false, &indito, &|uzenet| {
        if let Ok(mut hibak) = hibak.lock() {
            hibak.push(uzenet);
        }
    });
    let inditott = indito.inditott.lock().map(|i| i.len()).unwrap_or_default();
    (hibak.into_inner().unwrap_or_default(), inditott)
}

#[test]
fn egy_mappa_hibaja_nem_allitja_meg_a_tobbit() {
    let celok = [kep("/egy/a.jpg"), kep("/ketto/b.jpg"), kep("/harom/c.jpg")];
    let (hibak, inditott) = futtatas(Platform::MacOs, &celok);
    assert_eq!(inditott, 3, "mindhárom indítás megtörtént");
    assert_eq!(
        hibak,
        vec![
            "A fájlkezelő megnyitása sikertelen (open hiányzik?): /egy/a.jpg".to_string(),
            "A fájlkezelő megnyitása sikertelen (kilépési kód: 3): /ketto/b.jpg".to_string(),
        ]
    );
}

#[test]
fn linuxon_a_hibauzenet_a_megnyitott_mappat_nevezi_meg() {
    let (hibak, _) = futtatas(Platform::Linux, &[kep("/egy/a.jpg")]);
    assert_eq!(
        hibak,
        vec!["A fájlkezelő megnyitása sikertelen (xdg-open hiányzik?): /egy".to_string()]
    );
}

#[test]
fn windowson_a_kilepesi_kod_nem_hiba_de_a_hianyzo_program_igen() {
    let celok = [mappa("/ketto"), mappa("/egy")];
    let (hibak, inditott) = futtatas(Platform::Windows, &celok);
    assert_eq!(inditott, 2);
    assert_eq!(hibak.len(), 1, "{hibak:?}");
    assert!(hibak[0].contains("explorer hiányzik?"), "{hibak:?}");
}

#[test]
fn a_korabban_nyitott_menu_kesoi_valasza_nem_irja_felul_a_mostani_kepet() {
    let (regi, uj) = (Path::new("regi.jpg"), Path::new("uj.jpg"));
    let mut koveto = EredetiKoveto::default();
    assert!(koveto.celkep_valtozott(Some(regi)));
    assert!(koveto.celkep_valtozott(Some(uj)));
    // a két válasz fordított sorrendben érkezik: előbb a mostanié, utána a régié
    koveto.valasz(uj, false);
    koveto.valasz(regi, true);
    assert_eq!(koveto.ismert(), Some(false));
    assert!(
        !koveto.celkep_valtozott(Some(uj)),
        "ugyanarra a képre nem kell új próba"
    );

    // a régi válasz a mostanié előtt sem számít
    assert!(koveto.celkep_valtozott(Some(regi)));
    assert!(koveto.celkep_valtozott(Some(uj)));
    koveto.valasz(regi, true);
    assert_eq!(koveto.ismert(), None);
    koveto.valasz(uj, false);
    assert_eq!(koveto.ismert(), Some(false));

    // bezárt menünél a tudás elévül
    assert!(koveto.celkep_valtozott(None));
    koveto.valasz(uj, true);
    assert_eq!(koveto.ismert(), None);
}
