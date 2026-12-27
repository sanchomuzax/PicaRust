//! A nevek középen rövidítése a Qt `Text.ElideMiddle` szabálya szerint (#630,
//! `DedupDialog.qml`): a név eleje és vége marad, mert másodpéldányoknál épp a vége
//! különböztet (sorszám, "(1)", kiterjesztés). A csoportos szerkesztés mappaneve is így
//! rövidül (#944).

use std::collections::HashMap;

use slint::SharedString;

use crate::AppWindow;

/// A névmező szélessége képpontban (`DedupDialog.qml`, a bélyegkép alatti `Text`).
pub(super) const NEV_HELY: f32 = 72.0;

/// A Qt a betűkészlet három pont jelét teszi a kihagyott rész helyére.
const HAROMPONT: &str = "…";

/// A névmező szélességébe férő alak; a mérőt a megjelenített betű adja. A Qt szabálya: a név
/// két végéről ugyanannyi jel marad, amíg a kettő együtt a három pont melletti helynél
/// keskenyebb.
pub(crate) fn nev_kozepen_roviditve(
    nev: &str,
    hely: f32,
    mut szelesseg: impl FnMut(&str) -> f32,
) -> String {
    if szelesseg(nev) <= hely {
        return nev.to_owned();
    }
    let jelek: Vec<char> = nev.chars().collect();
    let szabad = hely - szelesseg(HAROMPONT);
    let resz = |kezdet: usize, veg: usize| -> String { jelek[kezdet..veg].iter().collect() };
    let mut darab = 0;
    while 2 * (darab + 1) <= jelek.len() {
        let fej = resz(0, darab + 1);
        let far = resz(jelek.len() - darab - 1, jelek.len());
        if szelesseg(&fej) + szelesseg(&far) >= szabad {
            break;
        }
        darab += 1;
    }
    format!(
        "{}{HAROMPONT}{}",
        resz(0, darab),
        resz(jelek.len() - darab, jelek.len())
    )
}

/// A már kiszámolt rövid alakok. A megtartandó kép kiválasztása minden nevet újra kiír, a
/// mérés viszont nevenként csak egyszer kell.
#[derive(Default)]
pub(super) struct RovidNevek(HashMap<String, String>);

impl RovidNevek {
    /// A név a párbeszéd névmezőjébe férő alakja, az ablak rejtett mérőszövegével mérve.
    pub(super) fn rovid(&mut self, app: &AppWindow, nev: &str) -> String {
        if let Some(kesz) = self.0.get(nev) {
            return kesz.clone();
        }
        let rovid = nev_kozepen_roviditve(nev, NEV_HELY, |jelolt| {
            app.set_duplikatum_nev_minta(jelolt.into());
            app.get_duplikatum_nev_szelesseg()
        });
        app.set_duplikatum_nev_minta(SharedString::default());
        self.0.insert(nev.to_owned(), rovid.clone());
        rovid
    }

    pub(super) fn urit(&mut self) {
        self.0.clear();
    }
}
