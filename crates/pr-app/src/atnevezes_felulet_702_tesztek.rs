//! A 702-es Windows formátum- és nézőkijelölési maradékpróbái.

use super::*;

#[test]
fn windows_minta_megtartja_a_neveket_es_a_picasapy_masodperc_szabalyt() {
    for (minta, datum, vart) in [
        ("dd-MMM-yy", true, "dd-MMM-yyyy"),
        ("ddd, MMMM d, yy", true, "ddd, MMMM d, yyyy"),
        ("H'h'mm", false, "H'h'mm'ss"),
        ("H:mm", false, "H:mm:ss"),
    ] {
        assert_eq!(
            datum::windows_minta(minta, datum, ".", ":").as_deref(),
            Some(vart),
            "{minta}"
        );
    }
}

#[test]
fn windows_minta_kezel_aposztrofokat_es_elutasitja_a_hibasat() {
    for (minta, vart) in [
        (r"H\'h\'mm", "H''h''mm'ss"),
        ("H''mm", "H''mm'ss"),
        ("H' \" 'mm", "H' \" 'mm'ss"),
    ] {
        assert_eq!(
            datum::windows_minta(minta, false, ".", ":").as_deref(),
            Some(vart),
            "{minta}"
        );
    }
    for (minta, datum) in [("dd-QQQ-yyyy", true), ("H'mm", false), ("H\\", false)] {
        assert_eq!(
            datum::windows_minta(minta, datum, ".", ":"),
            None,
            "{minta}"
        );
    }
}

#[test]
fn windows_rovid_neves_mintaja_helyi_neveket_ir_ki() -> Result<(), String> {
    let honap_rovid = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov",
        "Dec",
    ]
    .map(str::to_owned)
    .to_vec();
    let honap_hosszu = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ]
    .map(str::to_owned)
    .to_vec();
    let hetnap_rovid = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
        .map(str::to_owned)
        .to_vec();
    let hetnap_hosszu = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ]
    .map(str::to_owned)
    .to_vec();
    let beallitas = |datum: &str| {
        datum::windows_beallitas(datum::WindowsMinta {
            datum: datum.to_owned(),
            ido: "H:mm".to_owned(),
            datum_elvalaszto: "-".to_owned(),
            ido_elvalaszto: ".".to_owned(),
            delelott: "AM".to_owned(),
            delutan: "PM".to_owned(),
            honap_rovid: honap_rovid.clone(),
            honap_hosszu: honap_hosszu.clone(),
            hetnap_rovid: hetnap_rovid.clone(),
            hetnap_hosszu: hetnap_hosszu.clone(),
        })
        .ok_or_else(|| "a dátum- és időminta olvashatatlan".to_owned())
    };
    assert_eq!(
        datum::datum_utotag_beallitassal(
            "2004-08-01T14:30:45",
            &beallitas("dd-MMM-yy")?
        ),
        "01-Aug-2004 14.30.45"
    );
    assert_eq!(
        datum::datum_utotag_beallitassal(
            "2004-08-01T14:30:45",
            &beallitas("ddd, MMMM d, yy")?
        ),
        "Sun, August 1, 2004 14.30.45"
    );
    Ok(())
}

#[test]
fn hibas_ido_csak_a_ervenyes_datumot_adja_vissza() {
    let minta = datum::beallitas("en_US");
    for iso in [
        "2004-08-01T25:30:45",
        "2004-08-01T14:30:45+24:00",
        "2004-08-01T14:30:",
    ] {
        assert_eq!(
            datum::datum_utotag_beallitassal(iso, &minta),
            "8-1-2004",
            "{iso}"
        );
    }
    assert_eq!(datum::datum_utotag("2004-02-30", "en_US"), "2004-02-30");
}

