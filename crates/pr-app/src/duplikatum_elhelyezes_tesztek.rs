//! A Duplikátum-kereső kattintási helyei a próbákhoz (#630). A párbeszéd csak nyitva
//! létezik, ezért a helyeket nem az ablak tulajdonságai adják, hanem a `duplikatum.slint`
//! elrendezésének számai. Ha az elrendezés változik, ezt is követni kell, különben a
//! kattintó próbák elbuknak.

/// A párbeszéd törzsének (a címsor alatti résznek) a helye az ablakban.
pub(crate) struct Elhelyezes {
    x: f32,
    y: f32,
    szelesseg: f32,
    magassag: f32,
}

impl Elhelyezes {
    pub(crate) fn az_ablakban(szelesseg: u32, magassag: u32) -> Self {
        let panel_szel = szelesseg.saturating_sub(24).min(640);
        let panel_mag = magassag.saturating_sub(24).min(548);
        Self {
            x: ((szelesseg - panel_szel) / 2) as f32,
            y: ((magassag - panel_mag) / 2 + 28) as f32,
            szelesseg: panel_szel as f32,
            magassag: panel_mag.saturating_sub(28) as f32,
        }
    }

    pub(crate) fn tartalom(&self) -> (f32, f32) {
        (self.x, self.y)
    }

    /// A párbeszéd címsorának közepe.
    pub(crate) fn cimsor(&self) -> (f32, f32) {
        (self.x + self.szelesseg / 2.0, self.y - 14.0)
    }

    /// Egy pont a panel bal oldalán, a sötétített részen.
    pub(crate) fn panelen_kivul(&self) -> (f32, f32) {
        (self.x / 2.0, self.y)
    }

    /// A hatókör-választó közepe.
    pub(crate) fn hatokor(&self) -> (f32, f32) {
        (self.x + 228.0, self.y + 66.5)
    }

    /// A lenyíló hatókör-lista `index`. tétele.
    pub(crate) fn opcio(&self, index: i32) -> (f32, f32) {
        (self.x + 228.0, self.y + 89.0 + 20.0 * index as f32)
    }

    pub(crate) fn kereses_gomb(&self) -> (f32, f32) {
        (self.x + self.szelesseg - 86.0, self.y + 66.5)
    }

    /// A futó keresés Mégse gombja a folyamatsáv jobb szélén.
    pub(crate) fn megse_gomb(&self, hatokor_index: i32) -> (f32, f32) {
        let (_, fent) = self.lista(hatokor_index);
        (self.x + self.szelesseg - 38.5, fent + 14.5)
    }

    pub(crate) fn bezaras_gomb(&self) -> (f32, f32) {
        (
            self.x + self.szelesseg - 42.5,
            self.y + self.magassag - 24.5,
        )
    }

    /// A csoportlista bal felső sarka hibaüzenet nélkül, legalább egy csoporttal.
    /// A teljes könyvtár hatókörénél a figyelmeztető szöveg lejjebb tolja.
    pub(crate) fn lista(&self, hatokor_index: i32) -> (f32, f32) {
        let fent = if hatokor_index == 2 { 127.0 } else { 89.0 };
        (self.x + 10.0, self.y + fent)
    }
}
