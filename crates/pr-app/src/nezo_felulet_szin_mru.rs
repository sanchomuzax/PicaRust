//! A színválasztók öt legutóbbi színének megjelenítése és mentése (#550).

use slint::{Color, ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::beallitas_tar::{BeallitasIro, KULCS_SZIN_MRU};
use crate::mappalista_nezet::TaroltErtek;
use crate::{AppWindow, EffektAllapot};

pub(super) fn szin_hexbol(hex: &str) -> Color {
    let hex = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if hex.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&hex[0..2], 16),
            u8::from_str_radix(&hex[2..4], 16),
            u8::from_str_radix(&hex[4..6], 16),
        ) {
            return Color::from_rgb_u8(r, g, b);
        }
    }
    Color::from_rgb_u8(255, 255, 255)
}

pub(super) fn frissit(app: &AppWindow, hex: &str, iro: Option<&BeallitasIro>) {
    let hex = hex
        .trim()
        .strip_prefix('#')
        .unwrap_or(hex.trim())
        .to_ascii_lowercase();
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return;
    }
    let global = app.global::<EffektAllapot>();
    let aktualis = format!("#{hex}");
    let mut hexek = vec![SharedString::from(aktualis.as_str())];
    let elozo_hexek = global.get_param_recent_hexek();
    for index in 0..elozo_hexek.row_count() {
        let Some(elozo) = elozo_hexek.row_data(index) else {
            continue;
        };
        let elozo = elozo.to_string();
        if elozo.len() == 7
            && elozo.starts_with('#')
            && elozo[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
            && !elozo.eq_ignore_ascii_case(&aktualis)
            && !hexek.iter().any(|szin| szin.as_str() == elozo)
            && hexek.len() < 5
        {
            hexek.push(elozo.into());
        }
    }
    hexek.resize_with(5, SharedString::default);
    let szinek: Vec<Color> = hexek
        .iter()
        .map(|szin| {
            if szin.is_empty() {
                Color::from_argb_u8(0, 0, 0, 0)
            } else {
                szin_hexbol(szin)
            }
        })
        .collect();
    global.set_param_recent_hexek(ModelRc::new(VecModel::from(hexek)));
    global.set_param_recent_szinek(ModelRc::new(VecModel::from(szinek)));
    if let Some(iro) = iro {
        let szinek = global.get_param_recent_hexek();
        let valtozasok = KULCS_SZIN_MRU
            .iter()
            .enumerate()
            .map(|(index, kulcs)| {
                let szin = szinek
                    .row_data(index)
                    .map_or_else(String::new, |szin| szin.to_string());
                (*kulcs, TaroltErtek::Szoveg(szin))
            })
            .collect();
        iro.ment(valtozasok);
    }
}

pub(super) fn betolt(app: &AppWindow, tarolt: &[Option<String>; 5]) {
    let mut hexek = Vec::with_capacity(5);
    for szin in tarolt.iter().flatten() {
        let normalizalt = szin.trim().to_ascii_lowercase();
        let ertek = normalizalt.strip_prefix('#').unwrap_or(&normalizalt);
        if ertek.len() == 6
            && ertek.bytes().all(|byte| byte.is_ascii_hexdigit())
            && !hexek
                .iter()
                .any(|elozo: &SharedString| elozo.as_str().eq_ignore_ascii_case(&normalizalt))
            && hexek.len() < 5
        {
            hexek.push(SharedString::from(format!("#{ertek}")));
        }
    }
    hexek.resize_with(5, SharedString::default);
    let szinek = hexek
        .iter()
        .map(|szin| {
            if szin.is_empty() {
                Color::from_argb_u8(0, 0, 0, 0)
            } else {
                szin_hexbol(szin)
            }
        })
        .collect::<Vec<_>>();
    let global = app.global::<EffektAllapot>();
    global.set_param_recent_hexek(ModelRc::new(VecModel::from(hexek)));
    global.set_param_recent_szinek(ModelRc::new(VecModel::from(szinek)));
}
