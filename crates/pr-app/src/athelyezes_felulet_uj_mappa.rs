//! Az „Áthelyezés új mappába” ablak (#548): megnyitás, válasz, majd a mappa létrehozása és a
//! kötegelt áthelyezés háttérszálon. Mérce: PicasaPy `moveSelectionToNewFolder`: az OK után nincs
//! külön megerősítés, névütközésnél átnevezés.

use std::path::PathBuf;
use std::sync::mpsc;

use pr_ini::tulajdonsag::MappaTulajdonsagok;
use slint::{ComponentHandle, ModelRc, VecModel};

use super::{bezar, AthelyezesKezelo, Szakasz};
use crate::athelyezes::{self, naptar, uj_mappa};
use crate::{AppWindow, AthelyezesAllapot, AthelyezesLap, NaptarNap, UjMappaAllapot};

/// A PicasaPy `untitledFolderName`.
const NEVTELEN: &str = "Névtelen";

/// Az ablak visszahívásai: a dátum ellenőrzése és a lenyíló naptár.
pub(super) fn bekot(app: &AppWindow) {
    let mezok = app.global::<UjMappaAllapot>();
    mezok.on_datum_jo(|szoveg| uj_mappa::datum_iso(&szoveg).is_some());
    let gyenge = app.as_weak();
    mezok.on_naptar_nyit(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let mezok = app.global::<UjMappaAllapot>();
        let datum = mezok.get_datum();
        mezok.set_naptar_honap(naptar::mutatott_honap(&datum, &mezok.get_ma()));
        mezok.set_naptar_valasztott(datum);
        mezok.set_naptar_nyitva(true);
    });
    mezok.on_naptar_cim(|honap| naptar::cim(honap).into());
    mezok.on_naptar_napok(|honap, valasztott| {
        let valasztott = uj_mappa::datum_iso(&valasztott);
        let napok: Vec<NaptarNap> = naptar::racs(honap)
            .into_iter()
            .map(|nap| NaptarNap {
                szam: nap.nap.to_string().into(),
                mezo: uj_mappa::datum_mezo(&nap.iso).into(),
                sajat: nap.sajat_honap,
                valasztott: valasztott.as_deref() == Some(nap.iso.as_str()),
            })
            .collect();
        ModelRc::new(VecModel::from(napok))
    });
}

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
        mezok.set_naptar_nyitva(false);
        mezok.set_ma(ma.into());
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
