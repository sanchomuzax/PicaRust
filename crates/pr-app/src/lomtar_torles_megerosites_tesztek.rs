use std::fs;

use super::TesztMappa;
use crate::lomtar::{kep_kukaba_windows_kerdezett, KukabaHiba};

#[test]
fn lomtar_nelkuli_megse_utan_a_kep_es_a_kiserok_a_helyukon_maradnak() -> Result<(), String> {
    let alap = TesztMappa::uj("azonnali-megse")?;
    let kep = alap.join("kep.jpg");
    let kiserok = [alap.join("Originals/kep.jpg")];
    fs::create_dir_all(kiserok[0].parent().ok_or("hiányzó kísérőmappa")?)
        .map_err(|h| h.to_string())?;
    fs::write(&kep, b"kep").map_err(|h| h.to_string())?;
    fs::write(&kiserok[0], b"eredeti").map_err(|h| h.to_string())?;
    let mut kerdezett = Vec::new();

    let eredmeny = kep_kukaba_windows_kerdezett(
        &kep,
        &kiserok,
        |_| Err(KukabaHiba::Azonnali),
        |ut| {
            kerdezett.push(ut.to_path_buf());
            false
        },
    )?;

    assert!(eredmeny.is_none(), "a Mégse nem törölt");
    assert_eq!(kerdezett, vec![kep.clone()]);
    assert!(kep.is_file(), "a kép érintetlen maradt");
    assert!(kiserok[0].is_file(), "a kísérő érintetlen maradt");
    Ok(())
}

#[test]
fn lomtar_nelkuli_jovahagyas_torli_a_kepet_es_kiserot_de_meghagyja_a_sajat_ini_szakaszt(
) -> Result<(), String> {
    let alap = TesztMappa::uj("azonnali-jovahagy")?;
    let kep = alap.join("kep.jpg");
    let kiserok = [alap.join("Originals/kep.jpg")];
    fs::create_dir_all(kiserok[0].parent().ok_or("hiányzó kísérőmappa")?)
        .map_err(|h| h.to_string())?;
    fs::write(&kep, b"kep").map_err(|h| h.to_string())?;
    fs::write(&kiserok[0], b"eredeti").map_err(|h| h.to_string())?;
    fs::write(
        alap.join(".picasa.ini"),
        "[kep.jpg]\nstar=yes\n[marado.jpg]\nstar=no\n",
    )
    .map_err(|h| h.to_string())?;
    fs::write(
        kiserok[0]
            .parent()
            .ok_or("hiányzó kísérőmappa")?
            .join(".picasa.ini"),
        "[kep.jpg]\nstar=yes\n[masik.jpg]\nstar=no\n",
    )
    .map_err(|h| h.to_string())?;
    let mut kerdezett = Vec::new();

    let eredmeny = kep_kukaba_windows_kerdezett(
        &kep,
        &kiserok,
        |_| Err(KukabaHiba::Azonnali),
        |ut| {
            kerdezett.push(ut.to_path_buf());
            true
        },
    )?;

    let eredmeny = eredmeny.ok_or("a jóváhagyás megszakadt")?;
    assert_eq!(kerdezett, vec![kep.clone()]);
    assert!(eredmeny.kuka_ut.is_none());
    assert!(!kep.exists());
    assert!(!kiserok[0].exists());
    let ini = fs::read_to_string(alap.join(".picasa.ini")).map_err(|h| h.to_string())?;
    assert!(ini.contains("[kep.jpg]\nstar=yes"), "{ini}");
    assert!(ini.contains("[marado.jpg]"), "{ini}");
    let kiseroini = fs::read_to_string(
        kiserok[0]
            .parent()
            .ok_or("hiányzó kísérőmappa")?
            .join(".picasa.ini"),
    )
    .map_err(|h| h.to_string())?;
    assert!(!kiseroini.contains("[kep.jpg]"), "{kiseroini}");
    assert!(kiseroini.contains("[masik.jpg]"), "{kiseroini}");
    Ok(())
}

#[test]
fn mas_rendszerhiba_nem_kerdez_es_mindent_a_helyen_hagy() -> Result<(), String> {
    let alap = TesztMappa::uj("rendszerhiba")?;
    let kep = alap.join("kep.jpg");
    let kiserok = [alap.join("Originals/kep.jpg")];
    fs::create_dir_all(kiserok[0].parent().ok_or("hiányzó kísérőmappa")?)
        .map_err(|h| h.to_string())?;
    fs::write(&kep, b"kep").map_err(|h| h.to_string())?;
    fs::write(&kiserok[0], b"eredeti").map_err(|h| h.to_string())?;
    let mut kerdezett = false;

    let eredmeny = kep_kukaba_windows_kerdezett(
        &kep,
        &kiserok,
        |_| Err(KukabaHiba::Uzenet("meghajtóhiba".to_owned())),
        |_| {
            kerdezett = true;
            false
        },
    );

    assert!(eredmeny.is_err());
    assert!(
        !kerdezett,
        "más hibánál nem jelenik meg a végleges törlés kérdése"
    );
    assert!(kep.is_file());
    assert!(kiserok[0].is_file());
    Ok(())
}
