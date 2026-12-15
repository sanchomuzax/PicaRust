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
    /// A JPEG IPTC képaláírása, ennek híján a `.picasa.ini` felirata.
    pub felirat: Option<String>,
    /// Az IPTC kulcsszavak, ennek híján a nyers `.picasa.ini` lista vessző menti darabjai.
    pub cimkek: Vec<String>,
    /// Az EXIF-tájolás a felbontás megjelenítéséhez.
    pub tajolas: u8,
    /// Az IPTC kulcsszavak vesszővel elválasztva, ennek híján a `.picasa.ini` kulcsszavai.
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
                        width, height, keywords_ini, caption_ini, caption_iptc,
                        keywords_iptc, orientation
                 FROM kepek",
            )
            .map_err(lekerdezesi_hiba)?;
        let sorok = statement
            .query_map([], |sor| {
                Ok((
                    sor.get::<_, Vec<u8>>(0)?,
                    sor.get::<_, i64>(1)?,
                    sor.get::<_, Option<String>>(2)?,
                    sor.get::<_, Option<String>>(3)?,
                    sor.get::<_, bool>(4)?,
                    sor.get::<_, Option<u32>>(5)?,
                    sor.get::<_, Option<u32>>(6)?,
                    sor.get::<_, Option<String>>(7)?,
                    sor.get::<_, Option<String>>(8)?,
                    sor.get::<_, Option<String>>(9)?,
                    sor.get::<_, Option<String>>(10)?,
                    sor.get::<_, i64>(11)?,
                ))
            })
            .map_err(lekerdezesi_hiba)?;
        sorok
            .map(|sor| {
                let (
                    ut,
                    meret,
                    felveteli_ido,
                    fajl_ido,
                    fajl_ido_pozitiv,
                    szelesseg,
                    magassag,
                    kulcsszavak_ini,
                    caption_ini,
                    caption_iptc,
                    keywords_iptc,
                    tajolas,
                ) = sor.map_err(lekerdezesi_hiba)?;
                let meret = u64::try_from(meret).map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
                let iptc_cimkek = keywords_iptc
                    .as_deref()
                    .and_then(|json| serde_json::from_str::<Vec<String>>(json).ok())
                    .filter(|cimkek| cimkek.iter().any(|cimke| !cimke.trim().is_empty()));
                let iptc_kulcsszavak = iptc_cimkek.as_ref().map(|cimkek| cimkek.join(","));
                let cimkek = iptc_cimkek.unwrap_or_else(|| {
                    kulcsszavak_ini
                        .as_deref()
                        .map(|lista| lista.split(',').map(str::to_owned).collect())
                        .unwrap_or_default()
                });
                Ok((
                    ut_betoltes(&ut)?,
                    AllapotAdat {
                        meret,
                        felveteli_ido,
                        fajl_ido,
                        fajl_ido_pozitiv,
                        szelesseg,
                        magassag,
                        felirat: caption_iptc.or(caption_ini),
                        cimkek,
                        tajolas: u8::try_from(tajolas).unwrap_or(1),
                        kulcsszavak: iptc_kulcsszavak.or(kulcsszavak_ini),
                    },
                ))
            })
            .collect()
    }
}
