//! Az „Áthelyezés új mappába” ablak (#548): megnyitás, válasz, majd a mappa létrehozása és a
//! kötegelt áthelyezés háttérszálon. Mérce: PicasaPy `moveSelectionToNewFolder`: az OK után nincs
//! külön megerősítés, névütközésnél átnevezés. A zene `Tallózás…` gombja (#562) a fájlválasztót
//! szintén háttérszálon nyitja, hogy a felület közben éljen.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;

use pr_ini::tulajdonsag::MappaTulajdonsagok;
use slint::{ComponentHandle, ModelRc, VecModel};

use super::super::racs_felulet::FeluletiEsemeny;
use super::{bezar, AthelyezesKezelo, Szakasz};
use crate::athelyezes::{self, naptar, uj_mappa};
use crate::fajlvalaszto::{self, FajlValaszto};
use crate::{AppWindow, AthelyezesAllapot, AthelyezesLap, NaptarNap, UjMappaAllapot};

/// A PicasaPy `untitledFolderName`.
const NEVTELEN: &str = "Névtelen";

/// A zenefájl választása: a cserélhető választó és a nyitva lévő ablak eredménye.
pub(super) struct ZeneValasztas {
    pub(super) valaszto: FajlValaszto,
    pub(super) fut: Option<Receiver<Result<Option<PathBuf>, String>>>,
}

impl Default for ZeneValasztas {
    fn default() -> Self {
        Self {
            valaszto: fajlvalaszto::rendszer_valaszto(),
            fut: None,
        }
    }
}

/// Az ablak visszahívásai: a zene gombja, a dátum ellenőrzése és a lenyíló naptár.
pub(super) fn bekot(app: &AppWindow, felulet_ki: &Sender<FeluletiEsemeny>) {
    let mezok = app.global::<UjMappaAllapot>();
    let ki = felulet_ki.clone();
    mezok.on_zene_tallozas(move || {
        let _ = ki.send(FeluletiEsemeny::AthelyezesZeneTallozas);
    });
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
        mezok.set_zene_hiba(Default::default());
        // egy korábbi, még nyitott választó eredménye nem ide tartozik
        self.zene.fut = None;
        mezok.set_hely(Default::default());
        mezok.set_leiras(Default::default());
        mezok.set_naptar_nyitva(false);
        mezok.set_ma(ma.into());
        app.global::<AthelyezesAllapot>()
            .set_lap(AthelyezesLap::UjMappa);
        self.szakasz = Szakasz::UjMappa(utak);
    }

    /// A `Tallózás…`: csak bejelölt zenénél, egyszerre egy választóval, külön szálon.
    pub(in super::super) fn zene_tallozas(&mut self, app: &AppWindow) {
        let mezok = app.global::<UjMappaAllapot>();
        let nyitva = matches!(self.szakasz, Szakasz::UjMappa(_));
        if !nyitva || !mezok.get_zene_be() || self.zene.fut.is_some() {
            return;
        }
        mezok.set_zene_hiba(Default::default());
        let valaszto = Arc::clone(&self.zene.valaszto);
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = ki.send(valaszto(&fajlvalaszto::zene_szuro()));
        });
        self.zene.fut = Some(be);
    }

    /// Az időzítőütemben: a választott útvonal a mezőbe kerül, Mégse után a mező marad.
    pub(super) fn zene_utem(&mut self, app: &AppWindow) {
        let Some(be) = &self.zene.fut else { return };
        let eredmeny = match be.try_recv() {
            Ok(eredmeny) => eredmeny,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("a választó megszakadt".to_owned()),
        };
        self.zene.fut = None;
        let mezok = app.global::<UjMappaAllapot>();
        match eredmeny {
            Ok(Some(ut)) => mezok.set_zene(ut.to_string_lossy().as_ref().into()),
            Ok(None) => {}
            Err(hiba) => {
                crate::naplo(&format!("zene tallozas: {hiba}"));
                mezok.set_zene_hiba(format!("A fájlválasztó nem indult el: {hiba}").into());
            }
        }
    }

    /// OK vagy Enter: a mappa az első kép mappájában jön létre, a képek oda kerülnek.
    pub(super) fn uj_mappa_valasz(&mut self, app: &AppWindow, utak: Vec<PathBuf>, kod: i32) {
        bezar(app);
        self.zene.fut = None;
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
