//! Egy kép `.picasa.ini`-ből származó mezői (#1021).

use pr_ini::{mezok::photo_fields, IniDocument};

#[derive(Clone, Default, PartialEq)]
pub(super) struct IniMezok {
    pub(super) star: bool,
    pub(super) hidden: bool,
    pub(super) caption_ini: Option<String>,
    pub(super) keywords_ini: Option<String>,
    pub(super) rotate_steps: u32,
    pub(super) flip_flags: u8,
    pub(super) filters: Option<String>,
    pub(super) geotag_ini: Option<String>,
    /// Az `albums=` kulcs tokenjei.
    pub(super) albumok: Vec<String>,
    /// Az `albumorder=` kulcs nyers értéke, a kézi albumsorrend.
    pub(super) albumorder: Option<String>,
}

pub(super) fn ini_mezok(dokumentum: Option<&IniDocument>, nev: &str) -> IniMezok {
    let Some(dokumentum) = dokumentum else {
        return IniMezok::default();
    };
    let mezok = photo_fields(dokumentum, nev);
    let szakasz = dokumentum.section(nev);
    IniMezok {
        star: mezok.star,
        hidden: mezok.hidden,
        caption_ini: mezok.caption.map(str::to_owned),
        keywords_ini: szakasz
            .and_then(|szakasz| szakasz.get("keywords"))
            .map(str::to_owned),
        rotate_steps: mezok.rotate_steps,
        flip_flags: mezok.flip_flags,
        filters: mezok.filters.map(str::to_owned),
        geotag_ini: szakasz
            .and_then(|szakasz| szakasz.get("geotag"))
            .map(str::to_owned),
        albumok: mezok.album_refs.into_iter().map(str::to_owned).collect(),
        albumorder: szakasz
            .and_then(|szakasz| szakasz.get("albumorder"))
            .map(str::to_owned),
    }
}
