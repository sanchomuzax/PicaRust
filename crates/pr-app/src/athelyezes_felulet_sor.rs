//! A mappaáthelyezés alatt sorba álló képműveletek és mappaműveletek ütemezése (#1056, #1090).
//!
//! Amíg az áthelyezés, a háttérkép-írás vagy egy sorból indított `.picasa.ini`-írás vagy törlés
//! tart, a következő várakozó tétel nem indul el; a törölt vagy elveszett képekhez tartozó
//! tételek jelezve kimaradnak.

use std::path::PathBuf;

use slint::ComponentHandle;

use super::super::racs_felulet::vagolap::fajlmuvelet_keres;
use super::super::racs_felulet::FeluletiEsemeny;
use super::mappa_felulet::jelzi;
use super::Szakasz;
use crate::felulet_generalt::{
    BeallitasokAllapot, DuplikatumAllapot, EffektusVagolapAllapot, EszkozokAllapot,
    HatterkepAllapot, ImportalasAllapot, KeptalcaAllapot, KetkepAllapot, MappaMuveletAllapot,
    MappaParbeszedFajta, RejtettJelszoAllapot,
};
use crate::{
    AppWindow, AthelyezesAllapot, AthelyezesLap, ElsoInditasAllapot, FigyelmeztetoAllapot,
    GyujtemenyAllapot, GyujtemenyParbeszedFajta, HelyiMenuAllapot, IdobelyegAllapot,
    KepalairasAllapot, MentesAllapot, PoszterAllapot, SzovegAllapot, TarsitasAllapot, VagasAllapot,
    VorosszemAllapot,
};

fn panel_vagy_eszkoz(app: &AppWindow, effekt: &str) -> bool {
    // a vörösszem a nézőben csak a nyitott paraméterpanel miatt vár
    app.global::<crate::EffektAllapot>()
        .get_param_panel_nyitva()
        || effekt != "redeye" && !app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
}

fn megerosito_ablak_nyitva(app: &AppWindow) -> bool {
    app.global::<AthelyezesAllapot>().get_lap() != AthelyezesLap::Nincs
        || app.global::<AthelyezesAllapot>().get_nyitva()
        || app.global::<AthelyezesAllapot>().get_torles_azonnali()
        || app.global::<MappaMuveletAllapot>().get_parbeszed() != MappaParbeszedFajta::Nincs
        || app.global::<GyujtemenyAllapot>().get_parbeszed() != GyujtemenyParbeszedFajta::Nincs
        || app.global::<MentesAllapot>().get_parbeszed() != 0
        || app.global::<KeptalcaAllapot>().get_urites_kerdes()
        || app.global::<FigyelmeztetoAllapot>().get_ablak() != 0
        || app.global::<KetkepAllapot>().get_kerdes() != 0
        || app.global::<SzovegAllapot>().get_felirat_kerdes_nyitva()
        || app.global::<KepalairasAllapot>().get_kerdes_nyitva()
        || app.global::<EffektusVagolapAllapot>().get_nyitva()
        || app.global::<HatterkepAllapot>().get_nyitva()
        || app.global::<HelyiMenuAllapot>().get_album_kivetel_kerdes()
        || app.global::<TarsitasAllapot>().get_nyitva()
        || !app.global::<TarsitasAllapot>().get_hiba().is_empty()
        || app.global::<ImportalasAllapot>().get_nyitva()
        || app
            .global::<ImportalasAllapot>()
            .get_foablak_bezaras_kerdes()
        || app
            .global::<ImportalasAllapot>()
            .get_bezaras_elotti_kerdes()
        || app.global::<VagasAllapot>().get_parbeszed() != 0
        || app.global::<IdobelyegAllapot>().get_nyitva()
        || app.global::<IdobelyegAllapot>().get_halad()
        || app.global::<VorosszemAllapot>().get_figyelmeztetes()
        || app.global::<BeallitasokAllapot>().get_nyitva()
        || app.global::<DuplikatumAllapot>().get_nyitva()
        || app.global::<ElsoInditasAllapot>().get_nyitva()
        || app.global::<RejtettJelszoAllapot>().get_nyitva()
        || app.global::<PoszterAllapot>().get_nyitva()
        || app.global::<PoszterAllapot>().get_eredmeny_nyitva()
        || app.get_picasa_dialog_open()
        || app.global::<EszkozokAllapot>().get_kereses_mentes_kerdes()
        || app.get_mappakezelo_nyitva()
}

impl super::super::Kezelo {
    pub(in crate::felulet) fn varakozok_uteme(&mut self, app: &AppWindow) {
        // a keresés mentése is várakozási írás: amíg fut, a közvetlen műveletek
        // sorba állnak, nem indulnak el mellette (#1002)
        if super::super::eszkozok_felulet::sajat_iras_fut() {
            self.athelyezes.varakozo_iras_fut = true;
        }
        self.sor_jelzes(app);
        loop {
            if self.athelyezes.varakozo.is_empty() {
                if self.athelyezes.varakozo_latott {
                    self.athelyezes.varakozo_fut = false;
                    self.athelyezes.varakozo_latott = false;
                }
                return;
            }
            if self.varakozo_foglalt(app) {
                self.athelyezes.varakozo_latott |= self.athelyezes.varakozo_fut;
                return;
            }
            if self.athelyezes.varakozo_fut && !self.athelyezes.varakozo_latott {
                return;
            }
            self.athelyezes.varakozo_fut = false;
            self.athelyezes.varakozo_latott = false;
            let Some(esemeny) = self.athelyezes.varakozo.pop_front() else {
                return;
            };
            self.sor_jelzes(app);
            use crate::mappa_muveletek::MappaEsemeny as M;
            use FeluletiEsemeny as E;
            let torles = matches!(
                esemeny,
                E::TorlesKerelem(_) | E::Mappa(M::Torles(..) | M::Eltavolitas(_))
            );
            let indult = self.varakozo_indit(app, esemeny);
            self.athelyezes.varakozo_latott = self.varakozo_foglalt(app);
            self.athelyezes.varakozo_fut = true;
            if !indult || (!torles && !self.athelyezes.varakozo_latott) {
                self.athelyezes.varakozo_fut = false;
                continue;
            }
            return;
        }
    }

    fn varakozo_foglalt(&self, app: &AppWindow) -> bool {
        // a sor feje panel vagy eszköz mellett vár ugyanazon képen, különben köteg fut
        let nezo_var = matches!(self.athelyezes.varakozo.front(),
            Some(FeluletiEsemeny::NezoEffektKerelem(effekt, ut)) if panel_vagy_eszkoz(app, effekt)
                && app.get_nezo_nyitva()
                && self.allapot.borrow().nezo_celkep_ut()
                    .is_some_and(|cel| cel.as_path() == ut.as_path()));
        let racs = self.athelyezes.varakozo_racs.as_ref();
        let racs_var = racs.is_some_and(|(utak, hatar)| {
            let fotok = &self.allapot.borrow().fotok;
            std::time::Instant::now() < *hatar
                && utak
                    .iter()
                    .any(|ut| ut.starts_with(&self.gyoker) && !fotok.iter().any(|f| &f.ut == ut))
        });
        use crate::mappa_muveletek::MappaEsemeny as M;
        let elso_idegen = match self.athelyezes.varakozo.front() {
            Some(FeluletiEsemeny::Mappa(M::Torles(ut, _) | M::Eltavolitas(ut))) => {
                self.athelyezes.futo_mappa_torlesek.contains(ut)
            }
            _ => false,
        };
        self.athelyezes.varakozo_torles_fut
            || self.athelyezes.varakozo_torles_var
            || self.athelyezes.varakozo_iras_fut
            || super::super::eszkozok_felulet::sajat_iras_fut()
            || self.athelyezes.hatterkep_fut.is_some()
            || elso_idegen
            || racs_var
            || !self.athelyezes.kijeloles_celok.is_empty()
            || !matches!(self.athelyezes.szakasz, Szakasz::Nyugalom)
            || megerosito_ablak_nyitva(app)
            || nezo_var
    }

    pub(in crate::felulet) fn varakozo_indit(
        &mut self,
        app: &AppWindow,
        esemeny: FeluletiEsemeny,
    ) -> bool {
        use FeluletiEsemeny as E;
        let rogzitett: Option<&[PathBuf]> = match &esemeny {
            E::AthelyezesKerelemUtak(u, _)
            | E::ExportalasKerelemUtak(u)
            | E::AtnevezesKerelemUtak(u)
            | E::TorlesKerelem(u)
            | E::UjMappabaUtak(false, u, ..)
            | E::KepmenuUjAlbumUtak(u, ..)
            | E::CsillagozasKerelem(_, u)
            | E::CsoportosKerelem(_, u, _)
            | E::TalcaCsillagUtak(u)
            | E::AlbumhozAdUtak(_, u)
            | E::AlbumbolKivetelKerelem(_, u)
            | E::AlbumbolKivetelUtak(_, u) => Some(u.as_slice()),
            E::HatterkepKerelemUt(ut) | E::NezoEffektKerelem(_, ut) => {
                Some(std::slice::from_ref(ut))
            }
            _ => None,
        };
        if let Some(utak) = rogzitett {
            let teljes = self.teljes_konyvtar();
            let van = utak
                .iter()
                .any(|ut| teljes.iter().any(|m| m.fotok.iter().any(|f| &f.ut == ut)));
            if !utak.is_empty() && !van {
                jelzi(app, "A sorban álló kérés képei már nincsenek a képtárban.");
                return false;
            }
        }
        match esemeny {
            E::SorbanAlltMappaElmaradt => {
                jelzi(
                    app,
                    "A sorban álló kérés elmaradt, mert a mappa közben megváltozott.",
                );
                return false;
            }
            E::MappaAthelyezesKerelem(ut) => self.mappa_athelyezes_kerelem(app, ut, true),
            E::MappaTulajdonsagKerelem(ut) => self.mappa_tulajdonsag_nyitas(ut),
            E::AthelyezesKerelemUtak(utak, cel) => self.athelyezes.kerelem(utak, cel),
            E::ExportalasKerelemUtak(utak) => self.exportalas_nyitas_utak(app, utak),
            E::AtnevezesKerelemUtak(utak) => self.atnevezes_nyitas_utak(app, utak),
            E::UjMappabaUtak(album, utak, felvetel, celmappa, tartomany) => {
                self.uj_mappaba_utak(app, album, utak, felvetel, celmappa, tartomany)
            }
            E::ImportalasKerelem => self.importalas.nyitas(app),
            // a sorból induló beillesztés ugyanazt az utat járja, mint a közvetlen (#988)
            E::FajlmuveletKerelem(kod) => fajlmuvelet_keres(self, app, kod),
            E::TalcaUjAlbumUtak(kepek, cel) => {
                self.uj_mappaba_utak(app, true, Vec::new(), None, cel, None);
                self.athelyezes.uj_album_kepei(kepek);
            }
            E::KepmenuUjAlbumUtak(kepek, datum, cel) => {
                self.uj_mappaba_utak(app, true, Vec::new(), None, cel, None);
                self.athelyezes.uj_album_kepei(kepek);
                self.athelyezes.uj_album_datum(app, &datum);
            }
            E::CsillagozasKerelem(mod_ertek, utak) => {
                if crate::felulet::csoportos_szerkesztes_felulet::csillagozas_sorbol(
                    mod_ertek, utak,
                ) {
                    self.athelyezes.varakozo_iras_fut = true;
                }
            }
            E::CsoportosKerelem(parancs, utak, hibasav) => {
                if crate::felulet::csoportos_szerkesztes_felulet::csoportos_sorbol(
                    parancs, utak, hibasav,
                ) {
                    self.athelyezes.varakozo_iras_fut = true;
                }
            }
            E::NezoEffektKerelem(effekt, ut) => {
                // videón néma, a sort sem állítja meg; a vörösszem a köteg útján
                // üzenetet ad a kihagyott videóról, mint a PicasaPy
                if effekt != "redeye"
                    && pr_scan::fajltipusok::media_fajta(&ut)
                        == Some(pr_scan::fajltipusok::Fajta::Video)
                {
                    return false;
                }
                let cel = self.allapot.borrow().nezo_celkep_ut();
                let nezett =
                    app.get_nezo_nyitva() && cel.is_some_and(|c| c.as_path() == ut.as_path());
                if nezett && panel_vagy_eszkoz(app, effekt) {
                    self.athelyezes
                        .varakozo
                        .push_front(E::NezoEffektKerelem(effekt, ut));
                    return true;
                } else if nezett
                    && crate::felulet::csoportos_szerkesztes_felulet::jelek::nezoben(app, effekt)
                {
                } else if crate::felulet::csoportos_szerkesztes_felulet::csoportos_sorbol(
                    crate::felulet::csoportos_szerkesztes_felulet::CsoportosParancs::Effekt(effekt),
                    vec![ut],
                    true,
                ) {
                    self.athelyezes.varakozo_iras_fut = true;
                }
            }
            E::TalcaCsillagUtak(utak) => {
                if self.talca_csillag(app, utak) {
                    self.athelyezes.varakozo_iras_fut = true;
                }
            }
            E::AlbumhozAdUtak(token, utak) => {
                if self.talca_albumhoz(token, utak) {
                    self.athelyezes.varakozo_iras_fut = true;
                }
            }
            E::AlbumbolKivetelKerelem(token, utak) => {
                self.athelyezes.varakozo_iras_fut = true;
                if let Some((token, utak)) =
                    crate::felulet::albumtagsag_felulet::kivesz_sorbol(app, token, utak)
                {
                    if !self.albumbol(token, utak) {
                        self.athelyezes.varakozo_iras_fut = false;
                    }
                }
            }
            E::AlbumbolKivetelUtak(token, utak) => {
                if self.albumbol(token, utak) {
                    self.athelyezes.varakozo_iras_fut = true;
                }
            }
            E::HatterkepKerelemUt(ut) => self.hatterkep_keres_ut(app, ut),
            E::Mappa(e) => {
                use crate::mappa_muveletek::MappaEsemeny as M;
                let ut = match &e {
                    M::Torles(ut, _) => Some(ut.clone()),
                    M::Eltavolitas(ut) if self.gyorstar.is_some() => Some(ut.clone()),
                    _ => None,
                };
                self.athelyezes.varakozo_torles_fut = ut.is_some();
                self.athelyezes.varakozo_mappa_torles = ut;
                self.mappa_esemeny(app, e);
            }
            E::TorlesKerelem(utak) => {
                if self.athelyezes.varakozo_torles_fut {
                    self.athelyezes.varakozo_torles_fut = false;
                    self.athelyezes.varakozo_torles_var = true;
                    self.athelyezes.varakozo.push_front(E::TorlesKerelem(utak));
                    self.sor_jelzes(app);
                    return true;
                }
                self.athelyezes.varakozo_torles_fut = true;
                crate::lemezen_megkeres_felulet::rogzitett_torles(utak);
                app.global::<AthelyezesAllapot>().invoke_torles_kert();
                crate::lemezen_megkeres_felulet::rogzitett_torles(Vec::new());
            }
            _ => return false,
        }
        true
    }

    pub(in crate::felulet) fn varakozo_torles_kesz(&mut self) {
        self.athelyezes.varakozo_torles_fut = false;
        self.athelyezes.varakozo_mappa_torles = None;
        if self.athelyezes.varakozo_fut {
            self.athelyezes.varakozo_latott = true;
        }
    }

    pub(in crate::felulet) fn eszkozok_mentese_kesz(&mut self) {
        // másik saját mentés még fut: a jelző az ő végéig marad
        if super::super::eszkozok_felulet::sajat_iras_fut() {
            return;
        }
        self.athelyezes.varakozo_iras_fut = false;
        if self.athelyezes.varakozo_fut {
            self.athelyezes.varakozo_latott = true;
        }
    }

    #[cfg(test)]
    pub(in crate::felulet) fn varakozo_sorba_allit(&mut self, esemeny: FeluletiEsemeny) {
        self.athelyezes.varakozo.push_back(esemeny);
    }

    pub(in crate::felulet) fn varakozo_iras_kesz(&mut self) {
        // a keresés mentése még fut: a várakozási jelző marad, a számláló nem
        // csökken, azt csak a saját MentettKeresesKesz esemény csökkenti (#1002)
        if super::super::eszkozok_felulet::sajat_iras_fut() {
            return;
        }
        self.athelyezes.varakozo_iras_fut = false;
        if self.athelyezes.varakozo_fut {
            self.athelyezes.varakozo_latott = true;
        }
    }
}

impl super::super::Kezelo {
    /// A kész felosztás új mappájára lép, amint a mappa a rácsban megjelenik (#1000).
    pub(in super::super) fn felosztas_cel_utem(&mut self, app: &AppWindow) {
        let Some((cel, hatar)) = self.athelyezes.felosztas_cel.clone() else {
            return;
        };
        if std::time::Instant::now() > hatar {
            self.athelyezes.felosztas_cel = None;
            return;
        }
        let Some(mappa) = self.allapot.borrow().mappa_index_ut(&cel.to_string_lossy()) else {
            return;
        };
        self.athelyezes.felosztas_cel = None;
        self.kijeloles.mappa_valtas();
        self.kijeloles_frissites(app);
        self.valassz_mappat(app, mappa);
    }
}
