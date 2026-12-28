//! A folyamatjelző ablak feliratai művelet szerint (PicasaPy `batchProgressDialog`, #988).

use std::path::Path;

use slint::SharedString;

use crate::fajlmuveletek::MuveletFajta;

/// Az ablak címe és a célsor.
pub(super) fn halad_feliratok(muvelet: MuveletFajta, cel: &Path) -> (&'static str, String) {
    match muvelet {
        MuveletFajta::Masolas => (
            "Fájlok másolása",
            format!("Fájlok másolása ide: {}", cel.display()),
        ),
        MuveletFajta::Athelyezes => (
            "Fájlok áthelyezése",
            format!("Fájlok áthelyezése ide: {}", cel.display()),
        ),
    }
}

/// A PicasaPy magyar fordítása: „%2 / %1 fájl másolása” vagy „áthelyezése”, utána a sebesség,
/// ha ismert.
pub(super) fn szamlalo(
    muvelet: MuveletFajta,
    kesz: usize,
    osszes: usize,
    bajt_per_mp: f64,
) -> SharedString {
    let mit = match muvelet {
        MuveletFajta::Masolas => "másolása",
        MuveletFajta::Athelyezes => "áthelyezése",
    };
    let alap = format!("{osszes} / {kesz} fájl {mit}");
    if bajt_per_mp > 0.0 {
        format!("{alap}  ({:.1} MB/s)", bajt_per_mp / (1024.0 * 1024.0)).into()
    } else {
        alap.into()
    }
}

/// A váratlanul megszakadt köteg üzenete.
pub(super) fn megszakadt(muvelet: MuveletFajta) -> &'static str {
    match muvelet {
        MuveletFajta::Masolas => "a másolás váratlanul megszakadt",
        MuveletFajta::Athelyezes => "az áthelyezés váratlanul megszakadt",
    }
}
