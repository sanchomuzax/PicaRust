//! A tétlen indítás sora támogatás nélkül (#996): a PicasaPy `screensaver_idle.py`
//! `detect_support` logikája és magyar üzenetei. A PicaRust még nem telepít tétlenségi
//! figyelőt, ezért a sor mindig szürke; ahol a PicasaPy támogatná, nincs üzenet.

use std::path::Path;

/// Az üzenet és a sorainak száma az 488 képpontos sávban, 11 képpontos betűvel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tetlen {
    pub(crate) uzenet: String,
    pub(crate) sorok: i32,
}

const WLROOTS: [&str; 7] = [
    "labwc", "sway", "wayfire", "river", "hyprland", "niri", "wlroots",
];

fn egysoros(uzenet: &str) -> Tetlen {
    Tetlen {
        uzenet: uzenet.to_owned(),
        sorok: 1,
    }
}

pub(crate) fn tetlen_allapot(
    linux: bool,
    kornyezet: &dyn Fn(&str) -> Option<String>,
    van_swayidle: &dyn Fn() -> bool,
) -> Tetlen {
    if !linux {
        return egysoros("A gép tétlenségekor való indítás csak Linuxon érhető el.");
    }
    let ertek = |nev: &str| kornyezet(nev).filter(|ertek| !ertek.is_empty());
    let asztal = ertek("XDG_CURRENT_DESKTOP")
        .or_else(|| ertek("XDG_SESSION_DESKTOP"))
        .or_else(|| ertek("DESKTOP_SESSION"))
        .unwrap_or_default();
    let wayland = ertek("WAYLAND_DISPLAY").is_some()
        || ertek("XDG_SESSION_TYPE").is_some_and(|fajta| fajta.eq_ignore_ascii_case("wayland"));
    let wlroots = asztal
        .split(':')
        .map(|resz| resz.trim().to_lowercase())
        .any(|resz| WLROOTS.contains(&resz.as_str()));
    if !wayland || !wlroots {
        let cimke = if !asztal.is_empty() {
            asztal
        } else if wayland {
            "Wayland".to_owned()
        } else if ertek("DISPLAY").is_some() {
            "X11".to_owned()
        } else {
            "ismeretlen".to_owned()
        };
        return Tetlen {
            uzenet: format!(
                "Ezen az asztali környezeten ({cimke}) nem támogatott. A wlroots-alapú \
                 Wayland-asztalokon (labwc, sway, Wayfire) működik, a swayidle programmal."
            ),
            sorok: 2,
        };
    }
    if !van_swayidle() {
        return egysoros("A beállításhoz telepítse a swayidle csomagot.");
    }
    Tetlen::default()
}

/// A valódi környezet szerinti állapot; lemezt olvas, háttérszálon hívandó.
pub(crate) fn jelenlegi() -> Tetlen {
    tetlen_allapot(
        cfg!(target_os = "linux"),
        &|nev| std::env::var(nev).ok(),
        &|| {
            std::env::var_os("PATH").is_some_and(|utak| {
                std::env::split_paths(&utak)
                    .any(|mappa| Path::new(&mappa).join("swayidle").is_file())
            })
        },
    )
}
