//! Az „Áthelyezés új mappába” ablak (#548): megnyitás, válasz, majd a mappa létrehozása és a
//! kötegelt áthelyezés háttérszálon. Mérce: PicasaPy `moveSelectionToNewFolder`: az OK után nincs
//! külön megerősítés, névütközésnél átnevezés.

use std::path::PathBuf;
use std::sync::mpsc;

use pr_ini::tulajdonsag::MappaTulajdonsagok;
use slint::ComponentHandle;

use super::{bezar, AthelyezesKezelo, Szakasz};
use crate::athelyezes::{self, uj_mappa};
use crate::{AppWindow, AthelyezesAllapot, AthelyezesLap, UjMappaAllapot};

/// A PicasaPy `untitledFolderName`.
const NEVTELEN: &str = "Névtelen";

impl AthelyezesKezelo {
    /// Az ablak a PicasaPy `openFor` kezdőértékeivel; kijelölés nélkül nem nyílik. A `felvetel` a
    /// fókuszban lévő kép ideje, a `ma` a mai nap ISO alakban.
    pub(in super::super) fn uj_mappa_nyitas(
        &mut self,
        app: &AppWindow,
        utak: Vec<PathBuf>,
        felvetel: Option<&str>,
        ma: &str,
    ) {
        if !matches!(self.szakasz, Szakasz::Nyugalom) || utak.is_empty() {
            return;
        }
        let mezok = app.global::<UjMappaAllapot>();
        mezok.set_nev(NEVTELEN.into());
        mezok.set_datum(uj_mappa::datum_mezo(&uj_mappa::kezdo_datum(felvetel, ma)).into());
        mezok.set_zene_be(false);
        mezok.set_zene(Default::default());
        mezok.set_hely(Default::default());
        mezok.set_leiras(Default::default());
        app.global::<AthelyezesAllapot>()
            .set_lap(AthelyezesLap::UjMappa);
        self.szakasz = Szakasz::UjMappa(utak);
    }

    /// OK vagy Enter: a mappa az első kép mappájában jön létre, a képek oda kerülnek.
    pub(super) fn uj_mappa_valasz(&mut self, app: &AppWindow, utak: Vec<PathBuf>, kod: i32) {
        bezar(app);
        if kod == 0 {
            return;
        }
        let mezok = app.global::<UjMappaAllapot>();
        let nev = mezok.get_nev().to_string();
        let Some(datum) = uj_mappa::datum_iso(&mezok.get_datum()) else {
            return;
        };
        let tulajdonsagok = MappaTulajdonsagok {
            datum,
            zene_be: mezok.get_zene_be(),
            zene: mezok.get_zene().into(),
            hely: mezok.get_hely().into(),
            leiras: mezok.get_leiras().into(),
        };
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let eredmeny = utak
                .first()
                .and_then(|ut| ut.parent())
                .ok_or_else(|| "a kép mappája ismeretlen".to_owned())
                .and_then(|szulo| uj_mappa::letrehoz(szulo, &nev, &tulajdonsagok))
                .and_then(|cel| {
                    athelyezes::bemenet_beolvas(utak, &cel)
                        .map_err(|hiba| format!("{}: {hiba}", cel.display()))
                });
            let _ = ki.send(eredmeny);
        });
        self.szakasz = Szakasz::UjMappaElokeszites(be);
    }
}
