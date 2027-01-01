//! A windowsos MAPI-küldés (#983) próbái. A tényleges `MAPISendMailW` hívás sehol nem fut: a
//! windowsos próba csak a típusokat fordítja le és a levelet állítja össze.

use std::path::PathBuf;

use super::*;

#[test]
fn a_bemenet_tiszta_ascii_json_az_ekezet_es_az_idezojel_vedve() -> Result<(), String> {
    let ut = PathBuf::from("mappa").join("tó \"part\".jpg");
    let kesz = bemenet("Küldök egy képet", "Ön 1 képet kapott.\n\n", &[ut])?;
    assert!(kesz.is_ascii(), "{kesz}");
    assert!(
        kesz.starts_with("{\"targy\":\"K\\u00fcld\\u00f6k egy k\\u00e9pet\""),
        "{kesz}"
    );
    assert!(kesz.contains("kapott.\\u000a\\u000a\""), "{kesz}");
    assert!(
        kesz.contains("t\\u00f3 \\u0022part\\u0022.jpg\"]}"),
        "{kesz}"
    );
    Ok(())
}

#[test]
fn a_mapi_valaszkodjai_a_picasapy_uzeneteit_adjak() {
    let valasz = |szoveg: &str| eredmeny(Ok(szoveg.as_bytes().to_vec()));
    assert_eq!(valasz("0"), Ok(Atadas::Atveve));
    // a bezárt levélszerkesztő nem hiba, de a levél nem ment tovább
    assert_eq!(valasz("1\r\n"), Ok(Atadas::Bezarva));
    let hibak = [
        (
            "9",
            "Túl sok mellékletet tartalmaz, ezért nem lehet elküldeni.",
        ),
        ("11", "Nem található a melléklet"),
        ("12", "A mellékletet nem sikerült megnyitni."),
        ("14", "Ismeretlen címzett."),
        ("2", "Az e-mailt nem lehetett elküldeni."),
        ("", "Nem található levelezőprogram."),
    ];
    for (kod, uzenet) in hibak {
        assert_eq!(valasz(kod), Err(uzenet.to_owned()), "kód: {kod}");
    }
    assert_eq!(
        eredmeny(Err("exit code: 1".to_owned())),
        Err("Nem található levelezőprogram.".to_owned())
    );
}

#[test]
fn a_szkript_parbeszeddel_nyit_es_nem_hasznal_aposztrofot_a_c_reszben() {
    // a C# kód PowerShell aposztrófok közt áll: benne aposztróf nem lehet
    let c_resz = TIPUSOK
        .split_once("-TypeDefinition '")
        .and_then(|(_, utana)| utana.split_once("'; "))
        .map(|(c, _)| c);
    assert!(c_resz.is_some_and(|c| c.ends_with('}') && !c.contains('\'')));
    // MAPI_LOGON_UI (1) | MAPI_DIALOG (8)
    assert!(KULDES.contains("$level, 9, 0)"));
}

/// A típusok lefordulnak, és az elrendezés a `winmapi.h` 64 bites méreteit adja.
#[cfg(windows)]
#[test]
fn windowson_a_level_osszeall_a_winmapi_meretekkel() -> Result<(), String> {
    let zaras = "[Console]::Out.Write([string][System.Runtime.InteropServices.Marshal]::SizeOf(\
                 [type]'PicaMapi+Level') + ' ' + $meret + ' ' + $level.Darab) \
                 } catch { [Console]::Error.WriteLine($_); exit 1 }";
    let elso = PathBuf::from("C:\\").join("egy.jpg");
    let masodik = PathBuf::from("C:\\").join("kettő.jpg");
    let be = bemenet("t", "s", &[elso, masodik])?;
    let kimenet = crate::elso_inditas::meghajtok::powershell_kimenet_bemenettel(
        &[TIPUSOK, OSSZEALLITAS, zaras].concat(),
        be,
    )?;
    assert_eq!(String::from_utf8_lossy(&kimenet).trim(), "96 40 2");
    Ok(())
}
