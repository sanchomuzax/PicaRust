//! A gyűjtemény induló betöltésének ütemezési és hibakezelési állapota.

use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};

use crate::munkasok::{self, Foto, InduloAdat, Mappa};
use crate::racsmodell::Allapot;

use super::{konyvtar_valtozas, MAX_KEPENKENTI_UTEM, MAX_MAPPANKENTI_UTEM};

#[derive(Default)]
pub(crate) struct InduloAllapot {
    pub(crate) kesz: bool,
    pub(super) hiba: Option<String>,
    pub(super) arc_kesz_kulcsok: HashSet<String>,
}

pub(super) struct InduloMuvelet {
    pub(super) mappak: Vec<Mappa>,
    pub(super) ismert_almappak: HashSet<PathBuf>,
    pub(super) figyelot_indit: bool,
}

impl InduloAllapot {
    /// A háttérből kapott induló üzenetből kiszámítja a felület teendőit.
    pub(super) fn kezeld(
        &mut self,
        gyoker: &Path,
        eredmeny: Result<InduloAdat, String>,
    ) -> InduloMuvelet {
        let (mappak, arc_kesz_kulcsok, hiba) = match eredmeny {
            Ok(adat) => (adat.mappak, adat.arc_kesz_kulcsok, None),
            Err(hiba) => (Vec::new(), HashSet::new(), Some(hiba)),
        };
        self.kesz = true;
        self.hiba = hiba;
        self.arc_kesz_kulcsok = arc_kesz_kulcsok;
        let ismert_almappak = konyvtar_valtozas::ismert_almappak(gyoker, &mappak);
        InduloMuvelet {
            mappak,
            ismert_almappak,
            figyelot_indit: true,
        }
    }

    pub(super) fn allapotszoveg(&self) -> Option<String> {
        self.hiba
            .as_ref()
            .map(|hiba| format!("A képtár betöltése nem sikerült: {hiba}"))
    }

    pub(super) fn sikeres_mappabetoltes(&mut self) {
        self.hiba = None;
    }
}

pub(super) struct UtemezettMappa {
    pub(super) mappa: Mappa,
    pub(super) teljes_kep_db: usize,
}

impl UtemezettMappa {
    pub(super) fn uj(mappa: Mappa) -> Self {
        let teljes_kep_db = mappa.fotok.len();
        Self {
            mappa,
            teljes_kep_db,
        }
    }
}

#[derive(Default)]
pub(super) struct NyilvantartasEredmeny {
    pub(super) uj_fejlecek: Vec<(String, usize)>,
    pub(super) uj_munkak: Vec<(usize, Foto)>,
    pub(super) arcra_kuldo: Vec<Foto>,
    pub(super) regi_sor_db: usize,
    pub(super) uj_sorok: Option<(usize, usize)>,
}

impl InduloAllapot {
    pub(super) fn regisztral_mappakat(
        &mut self,
        allapot: &mut Allapot,
        mappak: Vec<UtemezettMappa>,
    ) -> NyilvantartasEredmeny {
        let regi_sorok = allapot.sorok.len();
        let regi_utolso_sor = allapot.sorok.last().cloned();
        let volt_mappa = !mappak.is_empty();
        let mut eredmeny = NyilvantartasEredmeny {
            regi_sor_db: regi_sorok,
            ..NyilvantartasEredmeny::default()
        };
        for utemezett in mappak {
            let UtemezettMappa {
                mappa,
                teljes_kep_db,
            } = utemezett;
            let nev = mappa.nev.clone();
            let (uj_mappa, ujak) = allapot.hozzaad(mappa, teljes_kep_db);
            if uj_mappa {
                eredmeny.uj_fejlecek.push((nev, teljes_kep_db));
            }
            eredmeny.arcra_kuldo.extend(
                ujak.iter()
                    .filter(|(_, foto)| {
                        !munkasok::arckeresesbol_kimarad(foto, &self.arc_kesz_kulcsok)
                    })
                    .map(|(_, foto)| foto.clone()),
            );
            eredmeny.uj_munkak.extend(ujak);
        }
        if volt_mappa {
            self.sikeres_mappabetoltes();
        }
        // a régi utolsó sor akkor is változik, ha új mappa került alá: csoportközt kap
        let megvaltozott_regi_sor = regi_sorok.checked_sub(1).filter(|sor| {
            allapot.sorok.get(*sor) != regi_utolso_sor.as_ref()
                || crate::elrendezes::koz_utana(&allapot.sorok, *sor)
        });
        let elso_erintett_sor = megvaltozott_regi_sor.unwrap_or(regi_sorok);
        let sor_db = allapot.sorok.len();
        if sor_db > elso_erintett_sor {
            eredmeny.uj_sorok = Some((elso_erintett_sor, sor_db - elso_erintett_sor));
        }
        eredmeny
    }
}

/// A következő időzítőütem mappái: legfeljebb a mappa- és képkorlát, a nagy mappa felosztva.
pub(super) fn kovetkezo_mappa_utem(mappak: &mut VecDeque<UtemezettMappa>) -> Vec<UtemezettMappa> {
    let mut utem = Vec::new();
    let mut kep_db = 0;
    while utem.len() < MAX_MAPPANKENTI_UTEM {
        let Some(mut kovetkezo) = mappak.pop_front() else {
            break;
        };
        let hatralevo = kovetkezo.mappa.fotok.len();
        let szabad = MAX_KEPENKENTI_UTEM.saturating_sub(kep_db);
        if hatralevo > szabad && szabad > 0 {
            let folytatas = kovetkezo.mappa.fotok.split_off(szabad);
            mappak.push_front(UtemezettMappa {
                mappa: Mappa {
                    ut: kovetkezo.mappa.ut.clone(),
                    nev: kovetkezo.mappa.nev.clone(),
                    fotok: folytatas,
                },
                teljes_kep_db: kovetkezo.teljes_kep_db,
            });
            utem.push(kovetkezo);
            break;
        }
        kep_db += hatralevo;
        utem.push(kovetkezo);
        if kep_db >= MAX_KEPENKENTI_UTEM {
            break;
        }
    }
    utem
}
