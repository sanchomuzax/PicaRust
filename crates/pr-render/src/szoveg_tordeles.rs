//! A PicasaPy `Text.WordWrap` sortörése a beágyazott Open Sans Regularral (#931). A Slint saját
//! tördelése a Qt 17 képpontos sorköze helyett 16,3 képpontosat ad, ezért a felület a sorokat
//! egyenként rajzolja, és a törés helyét itt számoljuk.

use ab_glyph::{Font, FontRef};

use crate::szoveg_betu_ttf::GposKern;
use crate::szoveg_rajz::beepitett_bajtok;

/// Egy sor szélessége képpontban, a `GPOS` betűközeivel.
fn szelesseg(betu: &FontRef<'_>, gpos: Option<&GposKern<'_>>, px: f32, sor: &str) -> f32 {
    let egyseg = betu.units_per_em().unwrap_or(2048.0).max(1.0);
    let mut elozo = None;
    sor.chars()
        .map(|c| {
            let jel = betu.glyph_id(c);
            let koz = match (gpos, elozo.replace(jel)) {
                (Some(gpos), Some(elozo)) => gpos.igazitas(elozo.0, jel.0) as f32,
                _ => 0.0,
            };
            (betu.h_advance_unscaled(jel) + koz) * px / egyseg
        })
        .sum()
}

/// A törhető darabok: szóköz-sorozat, szavon belüli kötőjel és elérési út perjele után
/// lehet sort törni, hogy a teljes út kiférjen az ablakba (#931).
fn darabok(bekezdes: &str) -> Vec<&str> {
    let jelek: Vec<(usize, char)> = bekezdes.char_indices().collect();
    let mut kezdet = 0;
    let mut darabok = Vec::new();
    for (i, &(hely, c)) in jelek.iter().enumerate() {
        let elozo = i.checked_sub(1).map(|i| jelek[i].1);
        let kovetkezo = jelek.get(i + 1).map(|&(_, c)| c);
        let szokoz_vege = c == ' ' && kovetkezo != Some(' ');
        let kotojel = c == '-'
            && elozo.is_some_and(|c| c != ' ')
            && kovetkezo.is_some_and(char::is_alphabetic);
        let perjel = (c == '/' || c == '\\') && kovetkezo.is_some();
        if szokoz_vege || kotojel || perjel {
            let vege = hely + c.len_utf8();
            darabok.push(&bekezdes[kezdet..vege]);
            kezdet = vege;
        }
    }
    if kezdet < bekezdes.len() {
        darabok.push(&bekezdes[kezdet..]);
    }
    darabok
}

/// Egy sor tört szélessége képpontban a beépített Open Sans betűvel; 0, ha a betű nem olvasható.
pub fn sor_szelessege(sor: &str, px: f32) -> f32 {
    let bajtok = beepitett_bajtok("Open Sans", false, false);
    let Ok(betu) = FontRef::try_from_slice(bajtok) else {
        return 0.0;
    };
    szelesseg(&betu, GposKern::betolt(bajtok, 0).as_ref(), px, sor)
}

/// A bekezdés sorai legfeljebb `max` képpont szélesen, `px` betűmérettel. A sorvégi szóköz nem
/// számít; az egymagában is túl hosszú szó egy sorban marad.
pub fn sorokra(bekezdes: &str, px: f32, max: f32) -> Vec<String> {
    let bajtok = beepitett_bajtok("Open Sans", false, false);
    let Ok(betu) = FontRef::try_from_slice(bajtok) else {
        return vec![bekezdes.to_owned()];
    };
    let gpos = GposKern::betolt(bajtok, 0);
    let mut sorok = Vec::new();
    let mut sor = String::new();
    for darab in darabok(bekezdes) {
        let jelolt = format!("{sor}{darab}");
        let tul_hosszu = szelesseg(&betu, gpos.as_ref(), px, jelolt.trim_end()) > max;
        if tul_hosszu && !sor.trim().is_empty() {
            sorok.push(sor.trim_end().to_owned());
            sor = darab.to_owned();
        } else {
            sor = jelolt;
        }
    }
    sorok.push(sor.trim_end().to_owned());
    sorok
}

#[cfg(test)]
mod tesztek {
    use super::*;

    /// A futó PicasaPy párbeszédének betűmérete és üzenetszélessége (`ConfirmDialog.qml`).
    fn mert(bekezdes: &str) -> Vec<String> {
        sorokra(bekezdes, 12.0, 320.0)
    }

    #[test]
    fn a_hosszu_uzenet_a_picasapy_sorai_szerint_torik_931() {
        // a `picasapy-figyelmeztetes-lanc-hosszu.png` képről leolvasott sorok
        assert_eq!(
            mert(
                "A szerkesztés nem menthető ([kep.jpg]): olyan lépés került a szerkesztési sorba, \
                 amelyet az eredeti Picasa nem tud feldolgozni. A Picasa az ilyen lépésnél megáll, \
                 ezért nála az utána következő szerkesztések sem futnának le - a kép egészen \
                 máshogy nézne ki, mint itt."
            ),
            [
                "A szerkesztés nem menthető ([kep.jpg]): olyan lépés",
                "került a szerkesztési sorba, amelyet az eredeti Picasa",
                "nem tud feldolgozni. A Picasa az ilyen lépésnél megáll,",
                "ezért nála az utána következő szerkesztések sem",
                "futnának le - a kép egészen máshogy nézne ki, mint itt.",
            ]
        );
        assert_eq!(
            mert(
                "  • 1. lépés ('Nincsilyen=1'): ismeretlen szűrőnév - a(z) 'Nincsilyen' nevű \
                 szerkesztést az eredeti Picasa nem ismeri (nincs a kanonikus szűrőnév-táblában)"
            ),
            [
                "  • 1. lépés ('Nincsilyen=1'): ismeretlen szűrőnév - a(z)",
                "'Nincsilyen' nevű szerkesztést az eredeti Picasa nem",
                "ismeri (nincs a kanonikus szűrőnév-táblában)",
            ]
        );
    }

    #[test]
    fn a_rovid_es_az_ures_bekezdes_egy_sor_931() {
        for bekezdes in [
            "",
            "A lánc visszautasítva.",
            "Lemezhiba történt. A lemez megtelt, vagy csak olvasható.",
            "(Technikai részlet: filters='Nincsilyen=1;')",
        ] {
            assert_eq!(mert(bekezdes), [bekezdes]);
        }
    }

    #[test]
    fn a_szavon_beluli_kotojel_utan_torhet_a_tul_hosszu_szo_egyben_marad_931() {
        assert_eq!(
            sorokra("szűrőnév-táblában", 12.0, 70.0),
            ["szűrőnév-", "táblában"]
        );
        assert_eq!(
            sorokra("megszentségteleníthetetlen vége", 12.0, 40.0),
            ["megszentségteleníthetetlen", "vége"]
        );
    }
}
