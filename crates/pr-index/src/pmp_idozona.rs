//! A helyi időzóna átmeneteinek olvasása a történelmi időpontokhoz.

use std::env;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

const MAX_ZONAFAJL_MERET: u64 = 1_000_000;

#[derive(Clone, Copy)]
struct Szamlalok {
    utc_jelzok: usize,
    standard_jelzok: usize,
    szokomasodperc: usize,
    atmenetek: usize,
    tipusok: usize,
    roviditesek: usize,
}

struct Idotipus {
    eltolodas: i32,
    nyari: bool,
}

struct Időzona {
    atmeneti_idok: Vec<i64>,
    atmeneti_tipusok: Vec<usize>,
    tipusok: Vec<Idotipus>,
}

impl Időzona {
    fn beolvas(adat: &[u8]) -> Option<Self> {
        let (verzio, elso_szamlalok) = fejlec(adat, 0)?;
        let (kezdet, szelesseg, szamlalok) = if verzio == 0 {
            (44, 4, elso_szamlalok)
        } else {
            let masodik_fejlec = 44_usize.checked_add(blokk_meret(elso_szamlalok, 4)?)?;
            let (masodik_verzio, szamlalok) = fejlec(adat, masodik_fejlec)?;
            if masodik_verzio == 0 {
                return None;
            }
            (masodik_fejlec.checked_add(44)?, 8, szamlalok)
        };
        if szamlalok.tipusok == 0 {
            return None;
        }
        let blokk_vege = kezdet.checked_add(blokk_meret(szamlalok, szelesseg)?)?;
        adat.get(kezdet..blokk_vege)?;

        let ido_hossz = szamlalok.atmenetek.checked_mul(szelesseg)?;
        let ido_vege = kezdet.checked_add(ido_hossz)?;
        let mut atmeneti_idok = Vec::with_capacity(szamlalok.atmenetek);
        for nyers in adat.get(kezdet..ido_vege)?.chunks_exact(szelesseg) {
            let ido = match szelesseg {
                4 => i64::from(i32::from_be_bytes(nyers.try_into().ok()?)),
                8 => i64::from_be_bytes(nyers.try_into().ok()?),
                _ => return None,
            };
            atmeneti_idok.push(ido);
        }

        let tipus_vege = ido_vege.checked_add(szamlalok.atmenetek)?;
        let atmeneti_tipusok = adat
            .get(ido_vege..tipus_vege)?
            .iter()
            .map(|index| usize::from(*index))
            .collect::<Vec<_>>();
        let tipus_adat_hossz = szamlalok.tipusok.checked_mul(6)?;
        let tipus_adat_vege = tipus_vege.checked_add(tipus_adat_hossz)?;
        let mut tipusok = Vec::with_capacity(szamlalok.tipusok);
        for nyers in adat.get(tipus_vege..tipus_adat_vege)?.as_chunks::<6>().0 {
            let eltolodas = i32::from_be_bytes(nyers.get(..4)?.try_into().ok()?);
            tipusok.push(Idotipus {
                eltolodas,
                nyari: *nyers.get(4)? != 0,
            });
        }
        if atmeneti_tipusok.iter().any(|index| *index >= tipusok.len()) {
            return None;
        }
        Some(Self {
            atmeneti_idok,
            atmeneti_tipusok,
            tipusok,
        })
    }

    fn eltolodas(&self, masodperc: i64) -> Option<i32> {
        if self
            .atmeneti_idok
            .last()
            .is_some_and(|utolso| masodperc > *utolso)
        {
            return None;
        }
        let hely = self
            .atmeneti_idok
            .partition_point(|atmenet| *atmenet <= masodperc);
        let tipus = if hely == 0 {
            if self.tipusok.first().is_some_and(|tipus| tipus.nyari) {
                self.tipusok
                    .iter()
                    .position(|tipus| !tipus.nyari)
                    .unwrap_or(0)
            } else {
                0
            }
        } else {
            *self.atmeneti_tipusok.get(hely - 1)?
        };
        self.tipusok.get(tipus).map(|tipus| tipus.eltolodas)
    }
}

/// A zónafájl átmenete szerinti UTC-eltolás, vagy `None`, ha SQLite-ra kell hagyatkozni.
pub(crate) fn helyi_eltolas(masodperc: i64) -> Option<i32> {
    static IDOZONA: OnceLock<Option<Időzona>> = OnceLock::new();
    IDOZONA
        .get_or_init(|| zona_fajl_adat().and_then(|adat| Időzona::beolvas(&adat)))
        .as_ref()?
        .eltolodas(masodperc)
}

fn fejlec(adat: &[u8], kezdet: usize) -> Option<(u8, Szamlalok)> {
    let vege = kezdet.checked_add(44)?;
    let fejlec = adat.get(kezdet..vege)?;
    if fejlec.get(..4)? != b"TZif" {
        return None;
    }
    let u32_adat = |kezdet: usize| {
        usize::try_from(u32::from_be_bytes(
            fejlec
                .get(kezdet..kezdet.checked_add(4)?)?
                .try_into()
                .ok()?,
        ))
        .ok()
    };
    Some((
        *fejlec.get(4)?,
        Szamlalok {
            utc_jelzok: u32_adat(20)?,
            standard_jelzok: u32_adat(24)?,
            szokomasodperc: u32_adat(28)?,
            atmenetek: u32_adat(32)?,
            tipusok: u32_adat(36)?,
            roviditesek: u32_adat(40)?,
        },
    ))
}

fn blokk_meret(szamlalok: Szamlalok, idoszelesseg: usize) -> Option<usize> {
    szamlalok
        .atmenetek
        .checked_mul(idoszelesseg)?
        .checked_add(szamlalok.atmenetek)?
        .checked_add(szamlalok.tipusok.checked_mul(6)?)?
        .checked_add(szamlalok.roviditesek)?
        .checked_add(
            szamlalok
                .szokomasodperc
                .checked_mul(idoszelesseg.checked_add(4)?)?,
        )?
        .checked_add(szamlalok.standard_jelzok)?
        .checked_add(szamlalok.utc_jelzok)
}

fn zona_fajl_adat() -> Option<Vec<u8>> {
    let utak = if let Some(zona) = env::var_os("TZ") {
        let zona = zona.to_string_lossy();
        let zona = zona.strip_prefix(':').unwrap_or(zona.as_ref());
        if zona.is_empty() {
            return None;
        }
        let zona_ut = Path::new(zona);
        if zona_ut.is_absolute() {
            vec![zona_ut.to_path_buf()]
        } else if zona_ut
            .components()
            .all(|resz| matches!(resz, Component::Normal(_)))
        {
            vec![
                PathBuf::from("/usr/share/zoneinfo").join(zona_ut),
                PathBuf::from("/usr/lib/zoneinfo").join(zona_ut),
            ]
        } else {
            return None;
        }
    } else {
        vec![PathBuf::from("/etc/localtime")]
    };
    utak.iter().find_map(|ut| {
        let meret = std::fs::metadata(ut).ok()?.len();
        if meret > MAX_ZONAFAJL_MERET {
            return None;
        }
        std::fs::read(ut).ok()
    })
}
