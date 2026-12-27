//! A mappa áthelyezése közben kapott rendszerhiba oka magyarul (#937). A PicasaPy a Python
//! `OSError` szövegét mutatja, amely magyar rendszeren a glibc fordítása; a Rust a saját, angol
//! szövegét adná.

use std::io;

/// A hiba oka magyarul; a program saját, kód nélküli hibáinak szövege már magyar.
pub(super) fn ok_magyarul(hiba: &io::Error) -> String {
    if hiba.get_ref().is_some() {
        return hiba.to_string();
    }
    hiba.raw_os_error()
        .and_then(kod_szerint)
        .or_else(|| fajta_szerint(hiba.kind()))
        .unwrap_or("ismeretlen rendszerhiba")
        .to_owned()
}

/// A glibc magyar fordítása.
#[cfg(target_os = "linux")]
fn kod_szerint(kod: i32) -> Option<&'static str> {
    Some(match kod {
        1 => "A művelet nem engedélyezett",
        2 => "Nincs ilyen fájl vagy könyvtár",
        5 => "Kimeneti/bemeneti hiba",
        6 => "Nem létező eszköz vagy cím",
        12 => "Nem foglalható memória",
        13 => "Engedély megtagadva",
        16 => "Az eszköz vagy erőforrás foglalt",
        17 => "A fájl már létezik",
        18 => "Érvénytelen eszközközi link",
        19 => "Nincs ilyen eszköz",
        20 => "Nem könyvtár",
        21 => "Ez egy könyvtár",
        22 => "Érvénytelen argumentum",
        23 => "Túl sok nyitott fájl a rendszerben",
        24 => "Túl sok nyitott fájl",
        26 => "A szövegfájl foglalt",
        27 => "A fájl túl nagy",
        28 => "Nincs több hely a lemezen",
        30 => "Írásvédett fájlrendszer",
        31 => "Túl sok link",
        36 => "Túl hosszú fájlnév",
        39 => "A könyvtár nem üres",
        40 => "Túl sok szimbolikus link",
        75 => "Az érték túl nagy a megadott adattípushoz",
        95 => "A művelet nem támogatott",
        100 => "A hálózat nem működik",
        101 => "A hálózat elérhetetlen",
        107 => "A szállítási végpont nincs csatlakoztatva",
        110 => "Időtúllépés a kapcsolatban",
        112 => "A gép nem működik",
        113 => "Nincs útvonal a gép felé",
        116 => "Elavult fájlazonosító",
        121 => "Távoli ki-/bemeneti hiba",
        122 => "Lemezkvóta túllépve",
        123 => "Nem található adathordozó",
        _ => return None,
    })
}

/// Azok a Windows-kódok, amelyeket a szabványos könyvtár nem sorol fajtába.
#[cfg(windows)]
fn kod_szerint(kod: i32) -> Option<&'static str> {
    Some(match kod {
        21 => "Az eszköz nem áll készen",
        32 => "A fájlt egy másik folyamat használja",
        33 => "A fájl egy részét egy másik folyamat zárolta",
        53 => "A hálózati útvonal nem található",
        64 => "A hálózati név már nem elérhető",
        1167 => "Az eszköz nincs csatlakoztatva",
        1314 => "Nincs meg a szükséges jogosultság",
        1392 => "A fájl vagy a mappa sérült, nem olvasható",
        _ => return None,
    })
}

#[cfg(not(any(target_os = "linux", windows)))]
fn kod_szerint(_kod: i32) -> Option<&'static str> {
    None
}

fn fajta_szerint(fajta: io::ErrorKind) -> Option<&'static str> {
    use io::ErrorKind as F;
    Some(match fajta {
        F::NotFound => "Nincs ilyen fájl vagy könyvtár",
        F::PermissionDenied => "Engedély megtagadva",
        F::AlreadyExists => "A fájl már létezik",
        F::StorageFull => "Nincs több hely a lemezen",
        F::QuotaExceeded => "Lemezkvóta túllépve",
        F::ReadOnlyFilesystem => "Írásvédett fájlrendszer",
        F::ResourceBusy => "Az eszköz vagy erőforrás foglalt",
        F::ExecutableFileBusy => "A szövegfájl foglalt",
        F::DirectoryNotEmpty => "A könyvtár nem üres",
        F::NotADirectory => "Nem könyvtár",
        F::IsADirectory => "Ez egy könyvtár",
        F::InvalidFilename => "Érvénytelen vagy túl hosszú fájlnév",
        F::InvalidInput => "Érvénytelen argumentum",
        F::FileTooLarge => "A fájl túl nagy",
        F::TooManyLinks => "Túl sok link",
        F::CrossesDevices => "Érvénytelen eszközközi link",
        F::TimedOut => "Időtúllépés",
        F::Interrupted => "A művelet megszakadt",
        F::Unsupported => "A művelet nem támogatott",
        F::OutOfMemory => "Nem foglalható memória",
        F::NetworkDown => "A hálózat nem működik",
        F::NetworkUnreachable => "A hálózat elérhetetlen",
        F::HostUnreachable => "Nincs útvonal a gép felé",
        F::NotConnected => "A szállítási végpont nincs csatlakoztatva",
        F::StaleNetworkFileHandle => "Elavult fájlazonosító",
        F::UnexpectedEof => "A fájl váratlanul véget ért",
        F::WriteZero => "Nem sikerült a teljes adatot kiírni",
        _ => return None,
    })
}
