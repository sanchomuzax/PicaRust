//! Az alsó állapotsor képenkénti adatai (#377). Az idők `ÉÉÉÉ-HH-NNTóó:pp:mm` alakúak; hogy a
//! kettő közül melyik számít, azt a hívó dönti el (PicasaPy `photo_dates` és `_info_datum`).

use std::path::PathBuf;

use crate::{lekerdezesi_hiba, ut_betoltes, Hiba, Index};

/// Egy indexelt kép adatai az állapotsorhoz.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AllapotAdat {
    /// A fájl mérete bájtban.
    pub meret: u64,
    /// A kézi képdátum, ennek híján az EXIF-felvételi idő.
    pub felveteli_ido: Option<String>,
    /// Az első látáskor befagyasztott fájlidő (annak híján az élő fájlidő) helyi időben.
    pub fajl_ido: Option<String>,
    /// Hamis, ha a fájlidő a korszak kezdete vagy korábbi: abból egy képre nem írunk dátumot.
    pub fajl_ido_pozitiv: bool,
    /// A tárolt képméret, a tájolás alkalmazása előtt.
    pub szelesseg: Option<u32>,
    pub magassag: Option<u32>,
    /// A `.picasa.ini` kulcsszavai.
    pub kulcsszavak: Option<String>,
}

impl Index {
    /// Minden indexelt kép állapotsori adata, sorrend nélkül.
    pub fn allapot_adatok(&self) -> Result<Vec<(PathBuf, AllapotAdat)>, Hiba> {
        let mut statement = self
            .kapcsolat
            .prepare(
                "SELECT ut, meret,
                        NULLIF(COALESCE(taken_at_override, taken_at), ''),
                        strftime('%Y-%m-%dT%H:%M:%S',
                                 COALESCE(first_seen_mtime_ns, mtime_ns) / 1000000000,
                                 'unixepoch', 'localtime'),
                        COALESCE(first_seen_mtime_ns, mtime_ns) > 0,
                        width, height, keywords_ini
                 FROM kepek",
            )
            .map_err(lekerdezesi_hiba)?;
        let sorok = statement
            .query_map([], |sor| {
                Ok((
                    sor.get::<_, Vec<u8>>(0)?,
                    sor.get::<_, i64>(1)?,
                    AllapotAdat {
                        meret: 0,
                        felveteli_ido: sor.get(2)?,
                        fajl_ido: sor.get(3)?,
                        fajl_ido_pozitiv: sor.get(4)?,
                        szelesseg: sor.get(5)?,
                        magassag: sor.get(6)?,
                        kulcsszavak: sor.get(7)?,
                    },
                ))
            })
            .map_err(lekerdezesi_hiba)?;
        sorok
            .map(|sor| {
                let (ut, meret, adat) = sor.map_err(lekerdezesi_hiba)?;
                let meret = u64::try_from(meret).map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
                Ok((ut_betoltes(&ut)?, AllapotAdat { meret, ..adat }))
            })
            .collect()
    }
}
