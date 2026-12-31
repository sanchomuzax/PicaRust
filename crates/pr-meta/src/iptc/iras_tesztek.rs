//! A felirat-író bájtsorai a PicasaPy `write_iptc_caption` futásából valók (#610).

use super::{felirat_beirva, kulcsszavak_beirva};

fn bajtok(hexa: &str) -> Vec<u8> {
    (0..hexa.len() / 2)
        .map(|i| u8::from_str_radix(&hexa[i * 2..i * 2 + 2], 16).unwrap_or_default())
        .collect()
}

const ALAP: &str = "ffd8ffe000044142ffe100044344ffdb000351ffda00026b6570ffd9";
const FELIRATOS: &str = "ffd8ffe000044142ffe100044344ffed003650686f746f73686f7020332e30003842494d040400000000001a1c015a00031b25471c0278000dc3817276c3ad7a74c5b172c591ffdb000351ffda00026b6570ffd9";
const CIMKE_ES_REGI: &str = "ffd8ffe000044142ffe100044344ffed003850686f746f73686f7020332e30003842494d040400000000001c1c015a00031b25471c021900056e79c3a1721c0278000572c3a96769ffdb000351ffda00026b6570ffd9";
const CSERE: &str = "ffd8ffe000044142ffe100044344ffed003650686f746f73686f7020332e30003842494d040400000000001a1c015a00031b25471c021900056e79c3a1721c02780003c3ba6affdb000351ffda00026b6570ffd9";
const TOROLT: &str = "ffd8ffe000044142ffe100044344ffed002e50686f746f73686f7020332e30003842494d04040000000000121c015a00031b25471c021900056e79c3a172ffdb000351ffda00026b6570ffd9";
const MAS_BE: &str = "ffd8ffed002050686f746f73686f7020332e30003842494d042500000000000378797a00ffe000044142ffe100044344ffdb000351ffda00026b6570ffd9";
const MAS_KI: &str = "ffd8ffed003a50686f746f73686f7020332e30003842494d042500000000000378797a003842494d040400000000000e1c015a00031b25471c0278000178ffe000044142ffe100044344ffdb000351ffda00026b6570ffd9";

#[test]
fn kepalairas_iptc_a_picasapy_bajtjait_adja() {
    assert_eq!(
        felirat_beirva(&bajtok(ALAP), "Árvíztűrő"),
        Some(bajtok(FELIRATOS)),
        "új APP13 az APP-blokkok után"
    );
    assert_eq!(
        felirat_beirva(&bajtok(CIMKE_ES_REGI), "új"),
        Some(bajtok(CSERE)),
        "a régi felirat cseréje, a kulcsszó marad"
    );
    assert_eq!(
        felirat_beirva(&bajtok(CIMKE_ES_REGI), ""),
        Some(bajtok(TOROLT)),
        "üres szöveg törli a feliratot, a kulcsszó marad"
    );
    assert_eq!(
        felirat_beirva(&bajtok(FELIRATOS), ""),
        Some(bajtok(ALAP)),
        "az egyetlen adatmező törlése az egész APP13-at eltünteti"
    );
    assert_eq!(
        felirat_beirva(&bajtok(MAS_BE), "x"),
        Some(bajtok(MAS_KI)),
        "más 8BIM erőforrás megmarad, a meglévő APP13 helyén"
    );
}

#[test]
fn kepalairas_iptc_a_hosszu_szoveget_karakterhataron_vagja_2000_bajtra() -> Result<(), String> {
    let ki = felirat_beirva(&bajtok(ALAP), &"é".repeat(1500)).ok_or("a JPEG-be írás sikerül")?;
    assert_eq!(ki.len(), 2072, "a PicasaPy kimenete 2072 bájt");
    let hely = ki.windows(3).position(|w| w == [0x1c, 2, 120]);
    let hossz = hely.map(|h| u16::from_be_bytes([ki[h + 3], ki[h + 4]]));
    assert_eq!(hossz, Some(2000));
    Ok(())
}

#[test]
fn kepalairas_iptc_nem_jpegre_es_csonka_fejlecre_nem_ir() {
    assert_eq!(felirat_beirva(b"\x89PNG\r\n", "x"), None);
    assert_eq!(
        felirat_beirva(&[0xff, 0xd8, 0xff, 0xe0, 0x00, 0x99], "x"),
        None
    );
}

#[test]
fn cimkek_iptc_irasa_a_meglevo_feliratot_megorizve_csereli_a_kulcsszavakat() {
    let kep = bajtok(CIMKE_ES_REGI);
    let atirt = kulcsszavak_beirva(&kep, &["új címke".to_owned(), "második".to_owned()])
        .expect("ép JPEG");
    let olvasott = super::olvas(&atirt);
    assert_eq!(olvasott.felirat.as_deref(), Some("régi"));
    assert_eq!(olvasott.kulcsszavak, ["új címke", "második"]);
}
