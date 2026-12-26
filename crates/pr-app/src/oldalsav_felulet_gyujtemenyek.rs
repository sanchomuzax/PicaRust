//! A saját gyűjtemények kezelése (#904): a helyi menük, a névkérő és a törlés kérdése, a
//! besorolás háttérben írása és a lista mentése. A felület csak a lemezre került besorolást
//! mutatja.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::Sender;

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use super::super::racs_felulet::FeluletiEsemeny;
use super::*;
use crate::beallitas_tar::{KULCS_GYUJTEMENY_TORLES, KULCS_GYUJTEMENY_ZARAS};
use crate::gyujtemeny_lista::{self, kulcs, MenuMuvelet, NevHiba};
use crate::mappapanel_megerosites::{
    modellez, Elokeszites, GombValasz, Kijeloles, MegerositoParbeszed, Muvelet,
};
use crate::{GyujtemenyAllapot, GyujtemenyParbeszedFajta, HelyiMenuAllapot, HibasavAllapot};

#[path = "gyujtemeny_iro.rs"]
pub(crate) mod iro;
use iro::{Besorolas, Besorolva, GyujtemenyIro, Utana};

/// A törléskor a mappák ide kerülnek (PicasaPy `deleteCollection`).
const MAPPAK_A_LEMEZEN: &str = pr_ini::folder_category::FOLDERS_ON_DISK_CATEGORY;

/// Ami a gyűjteményekről a rács eseménysorán érkezik.
pub(crate) enum GyujtemenyEsemeny {
    /// A háttérszál végzett egy besorolással.
    Besorolva(Besorolva),
    /// A bezárt gyűjtemények mappái: a képeik nem látszanak a rácsban.
    ZartMappak(HashSet<PathBuf>),
}

/// A kezelő gyűjteményekhez tartozó állapota.
#[derive(Default)]
pub(super) struct GyujtemenyKezeles {
    felulet_ki: Option<Sender<FeluletiEsemeny>>,
    /// Az első íráskor indul.
    iro: Option<GyujtemenyIro>,
    /// A nyitott párbeszéd tárgya: új gyűjteménynél a mappa, különben a gyűjtemény neve.
    cel: String,
    /// A beállításfájlba legutóbb írt alak.
    mentett: RefCell<String>,
    /// A nyitott törlési vagy bezárási kérdés; a döntés kimenetét adja.
    kerdes: Option<MegerositoParbeszed>,
    /// Az elhallgattatott kérdések beállításkulcsai.
    elhallgatva: Vec<String>,
    /// A rácsnak legutóbb elküldött bezárt mappák.
    zart: RefCell<HashSet<PathBuf>>,
}

pub(super) fn bekot(
    app: &AppWindow,
    kezelo: &Rc<RefCell<OldalsavKezelo>>,
    felulet_ki: &Sender<FeluletiEsemeny>,
) {
    kezelo.borrow_mut().gyujtemeny.felulet_ki = Some(felulet_ki.clone());
    let allapot = app.global::<GyujtemenyAllapot>();
    allapot.on_ures(|nev| nev.trim().is_empty());
    let (gyenge, ok) = (app.as_weak(), Rc::clone(kezelo));
    allapot.on_menu(move |azonosito| {
        let Some(app) = gyenge.upgrade() else { return };
        ok.borrow_mut().gyujtemeny_menu(&app, &azonosito);
    });
    let (gyenge, ok) = (app.as_weak(), Rc::clone(kezelo));
    allapot.on_elfogad(move || {
        let Some(app) = gyenge.upgrade() else { return };
        ok.borrow_mut().gyujtemeny_elfogad(&app);
    });
    let (gyenge, ok) = (app.as_weak(), Rc::clone(kezelo));
    allapot.on_zaras(move |nev| {
        let Some(app) = gyenge.upgrade() else { return };
        ok.borrow_mut().gyujtemeny_zarasa(&app, nev.into());
    });
}

impl super::super::Kezelo {
    pub(crate) fn gyujtemeny_esemeny(&mut self, app: &AppWindow, esemeny: GyujtemenyEsemeny) {
        match esemeny {
            GyujtemenyEsemeny::Besorolva(e) => {
                self.oldalsav_kezelo
                    .borrow_mut()
                    .gyujtemeny_besorolva(app, e);
            }
            GyujtemenyEsemeny::ZartMappak(mappak) => {
                if self.allapot.borrow_mut().zart_mappak_beallit(mappak) {
                    self.modell.ujraepit();
                    self.kijeloles_frissites(app);
                    super::super::nezo_felulet::filmszalag_frissites(app, &self.allapot);
                }
            }
        }
    }
}

impl OldalsavKezelo {
    /// A tárolt definíciók és az elhallgatott kérdések induláskor.
    pub(super) fn gyujtemenyeket_betolt(&mut self, tarolt: &str, elhallgatva: &[String]) {
        *self.gyujtemeny.mentett.borrow_mut() = tarolt.to_owned();
        self.gyujtemeny.elhallgatva = elhallgatva.to_vec();
        self.modell.gyujtemenyek_betoltese(tarolt);
    }

    /// A menü és a mentés a lista mostani alakját látja.
    pub(super) fn gyujtemenyeket_kozol(&self, app: &AppWindow) {
        let nevek: Vec<SharedString> = self
            .modell
            .gyujtemenyek()
            .iter()
            .map(|gy| gy.nev.as_str().into())
            .collect();
        let allapot = app.global::<GyujtemenyAllapot>();
        if !allapot.get_nevek().iter().eq(nevek.iter().cloned()) {
            allapot.set_nevek(ModelRc::new(VecModel::from(nevek)));
        }
        let zart = self.modell.zart_mappak();
        if let Some(felulet_ki) = &self.gyujtemeny.felulet_ki {
            if *self.gyujtemeny.zart.borrow() != zart {
                let esemeny = GyujtemenyEsemeny::ZartMappak(zart.clone());
                let _ = felulet_ki.send(FeluletiEsemeny::Gyujtemeny(esemeny));
                *self.gyujtemeny.zart.borrow_mut() = zart;
            }
        }
        let tarolando = gyujtemeny_lista::kodol(self.modell.gyujtemenyek());
        if *self.gyujtemeny.mentett.borrow() == tarolando {
            return;
        }
        self.gyujtemeny_beallitast_ment(KULCS_SAJAT_GYUJTEMENYEK, tarolando.clone());
        *self.gyujtemeny.mentett.borrow_mut() = tarolando;
    }

    fn gyujtemeny_beallitast_ment(&self, kulcs: &'static str, ertek: String) {
        if let Some(iro) = &self.iro {
            iro.ment(vec![(kulcs, TaroltErtek::Szoveg(ertek))]);
        }
    }

    fn gyujtemeny_menu(&mut self, app: &AppWindow, azonosito: &str) {
        let Some(muvelet) = gyujtemeny_lista::menu_muvelet(azonosito) else {
            return;
        };
        let helyi = app.global::<HelyiMenuAllapot>();
        let mappa = helyi.get_mappa_ut().to_string();
        let nev = helyi.get_mappa_kategoria().to_string();
        let allapot = app.global::<GyujtemenyAllapot>();
        allapot.set_hiba("".into());
        match muvelet {
            MenuMuvelet::Athelyezes(kategoria) => {
                self.besorolast_kuld(vec![mappa], kategoria, Utana::Semmi);
            }
            MenuMuvelet::Uj => {
                self.gyujtemeny.cel = mappa;
                allapot.set_nev("".into());
                allapot.set_kurzor(0);
                allapot.set_parbeszed(GyujtemenyParbeszedFajta::Uj);
            }
            MenuMuvelet::Atnevezes => {
                self.gyujtemeny.cel.clone_from(&nev);
                allapot.set_kurzor(i32::try_from(nev.len()).unwrap_or(0));
                allapot.set_nev(nev.into());
                allapot.set_parbeszed(GyujtemenyParbeszedFajta::Atnevezes);
            }
            MenuMuvelet::Torles => self.torlest_kerdez(app, nev),
        }
    }

    fn elhallgatott(&self, kulcs: &str) -> bool {
        self.gyujtemeny.elhallgatva.iter().any(|k| k == kulcs)
    }

    /// Megerősítendő műveletnél felteszi a kérdést; igaz, ha kérdés nélkül végre kell hajtani.
    fn kerdest_feltesz(
        &mut self,
        app: &AppWindow,
        nev: &str,
        muvelet: Muvelet,
        elhallgatott: &[&str],
        (szoveg, fajta): (String, GyujtemenyParbeszedFajta),
    ) -> bool {
        let kijeloles = Kijeloles::Gyujtemeny(nev.to_owned());
        let kerdes = match modellez(kijeloles, muvelet, elhallgatott) {
            Ok(Elokeszites::Azonnali(_)) => return true,
            Ok(Elokeszites::Megerosites(kerdes)) => kerdes,
            Ok(Elokeszites::MappaValaszto(_)) | Err(_) => return false,
        };
        let allapot = app.global::<GyujtemenyAllapot>();
        allapot.set_kerdes(szoveg.into());
        allapot.set_ne_kerdezzen(false);
        self.gyujtemeny.kerdes = Some(kerdes);
        self.gyujtemeny.cel = nev.to_owned();
        allapot.set_parbeszed(fajta);
        false
    }

    /// A törlés kérdése; elhallgatva rögtön töröl.
    fn torlest_kerdez(&mut self, app: &AppWindow, nev: String) {
        let elhallgatott: &[&str] = match self.elhallgatott(KULCS_GYUJTEMENY_TORLES) {
            true => &["removeCollection"],
            false => &[],
        };
        let szoveg = format!(
            "Biztosan eltávolítod a(z) „{nev}” gyűjteményt? A benne lévő mappák a(z) \
             „Mappák a lemezen” gyűjteménybe kerülnek."
        );
        let kerdes = (szoveg, GyujtemenyParbeszedFajta::Torles);
        let muvelet = Muvelet::GyujtemenyEltavolitasa;
        if self.kerdest_feltesz(app, &nev, muvelet, elhallgatott, kerdes) {
            self.gyujtemenyt_torol(app, nev);
        }
    }

    /// A név melletti jelző: a bezártat megnyitja; a nyitottat bezárja, az utolsó képes
    /// gyűjteménynél kérdés után.
    fn gyujtemeny_zarasa(&mut self, app: &AppWindow, nev: String) {
        if self.modell.gyujtemeny_bezart(&nev) {
            return self.zarast_valt(app, &nev);
        }
        let utolso = self.modell.zaras_mindent_elrejt(&nev);
        let elhallgatott: &[&str] = match self.elhallgatott(KULCS_GYUJTEMENY_ZARAS) {
            true => &[KULCS_GYUJTEMENY_ZARAS],
            false => &[],
        };
        // a bezárás kérdésének szövege állandó, a felületen van
        let kerdes = (String::new(), GyujtemenyParbeszedFajta::Bezaras);
        let muvelet = Muvelet::GyujtemenyBezarasa { utolso };
        if self.kerdest_feltesz(app, &nev, muvelet, elhallgatott, kerdes) {
            self.zarast_valt(app, &nev);
        }
    }

    fn zarast_valt(&mut self, app: &AppWindow, nev: &str) {
        let lista = gyujtemeny_lista::zaras_valt(self.modell.gyujtemenyek(), nev);
        self.modell.gyujtemenyek_beallit(lista);
        self.szinkronizal(app);
    }

    /// Az Igen a kérdésre; hamis, ha a döntés nem kér műveletet.
    fn kerdest_elfogad(&mut self, app: &AppWindow, kulcs: &'static str) -> bool {
        let Some(kerdes) = self.gyujtemeny.kerdes.take() else {
            return false;
        };
        let ne_kerdezzen = app.global::<GyujtemenyAllapot>().get_ne_kerdezzen();
        let kimenet = kerdes.valaszt(GombValasz::Igen, ne_kerdezzen);
        if kimenet.muvelet.is_none() {
            return false;
        }
        if kimenet.elhallgatas_kulcs.is_some() {
            self.gyujtemeny.elhallgatva.push(kulcs.to_owned());
            self.gyujtemeny_beallitast_ment(kulcs, "true".to_owned());
        }
        true
    }

    fn gyujtemeny_elfogad(&mut self, app: &AppWindow) {
        let allapot = app.global::<GyujtemenyAllapot>();
        let fajta = allapot.get_parbeszed();
        let cel = self.gyujtemeny.cel.clone();
        let nev = allapot.get_nev().to_string();
        match fajta {
            GyujtemenyParbeszedFajta::Nincs => return,
            GyujtemenyParbeszedFajta::Torles => {
                if self.kerdest_elfogad(app, KULCS_GYUJTEMENY_TORLES) {
                    self.gyujtemenyt_torol(app, cel);
                }
            }
            GyujtemenyParbeszedFajta::Bezaras => {
                if self.kerdest_elfogad(app, KULCS_GYUJTEMENY_ZARAS) {
                    self.zarast_valt(app, &cel);
                }
            }
            GyujtemenyParbeszedFajta::Uj | GyujtemenyParbeszedFajta::Atnevezes => {
                // az üres nevet az OK gomb tiltása és az Enter sem fogadja el
                if nev.trim().is_empty() {
                    return;
                }
                let atnevezett =
                    (fajta == GyujtemenyParbeszedFajta::Atnevezes).then_some(cel.as_str());
                match gyujtemeny_lista::nev_ellenorzes(self.modell.gyujtemenyek(), &nev, atnevezett)
                {
                    Err(hiba) => {
                        allapot.set_hiba(hibaszoveg(hiba, nev.trim()).into());
                        return;
                    }
                    Ok(uj) if atnevezett.is_some() => self.gyujtemenyt_atnevez(app, cel, uj),
                    Ok(uj) => self.uj_gyujtemeny(app, cel, uj),
                }
            }
        }
        allapot.set_parbeszed(GyujtemenyParbeszedFajta::Nincs);
    }

    fn uj_gyujtemeny(&mut self, app: &AppWindow, mappa: String, nev: String) {
        let lista = gyujtemeny_lista::hozzaad(self.modell.gyujtemenyek(), &nev);
        self.modell.gyujtemenyek_beallit(lista);
        self.szinkronizal(app);
        if !mappa.is_empty() {
            self.besorolast_kuld(vec![mappa], Some(nev), Utana::Semmi);
        }
    }

    fn gyujtemeny_mappai(&self, nev: &str) -> Vec<String> {
        self.nezet_sorok
            .iter()
            .filter(|sor| {
                sor.kategoria
                    .as_deref()
                    .is_some_and(|k| kulcs(k) == kulcs(nev))
            })
            .map(|sor| sor.ut.clone())
            .collect()
    }

    fn gyujtemenyt_atnevez(&mut self, app: &AppWindow, regi: String, uj: String) {
        if regi == uj {
            return;
        }
        let mappak = self.gyujtemeny_mappai(&regi);
        if mappak.is_empty() {
            let lista = gyujtemeny_lista::atnevez(self.modell.gyujtemenyek(), &regi, &uj);
            self.modell.gyujtemenyek_beallit(lista);
            self.szinkronizal(app);
            return;
        }
        self.besorolast_kuld(mappak, Some(uj.clone()), Utana::Atnevezes { regi, uj });
    }

    fn gyujtemenyt_torol(&mut self, app: &AppWindow, nev: String) {
        let mappak = self.gyujtemeny_mappai(&nev);
        if mappak.is_empty() {
            let lista = gyujtemeny_lista::torol(self.modell.gyujtemenyek(), &nev);
            self.modell.gyujtemenyek_beallit(lista);
            self.szinkronizal(app);
            return;
        }
        self.besorolast_kuld(
            mappak,
            Some(MAPPAK_A_LEMEZEN.to_owned()),
            Utana::Torles(nev),
        );
    }

    fn besorolast_kuld(&mut self, mappak: Vec<String>, kategoria: Option<String>, utana: Utana) {
        let Some(felulet_ki) = &self.gyujtemeny.felulet_ki else {
            return;
        };
        self.gyujtemeny
            .iro
            .get_or_insert_with(|| GyujtemenyIro::indit(felulet_ki.clone()))
            .kuld(Besorolas {
                mappak,
                kategoria,
                utana,
            });
    }

    /// A háttérszál végzett: csak a lemezre került mappák kapnak új besorolást.
    pub(crate) fn gyujtemeny_besorolva(&mut self, app: &AppWindow, eredmeny: Besorolva) {
        if let Some(hiba) = &eredmeny.hiba {
            crate::naplo(&format!("gyujtemeny-besorolasi hiba: {hiba}"));
            app.global::<HibasavAllapot>()
                .set_szoveg(hiba.as_str().into());
        }
        if eredmeny.sikeres.is_empty() {
            return;
        }
        self.nezet_sorok = self
            .nezet_sorok
            .iter()
            .map(|sor| match eredmeny.sikeres.contains(&sor.ut) {
                true => MappaRendezesiSor {
                    kategoria: eredmeny.kategoria.clone(),
                    ..sor.clone()
                },
                false => sor.clone(),
            })
            .collect();
        // a sikertelenül maradt mappák gyűjteményét a sorokból az egyesítés visszateszi
        let lista = match &eredmeny.utana {
            Utana::Semmi => self.modell.gyujtemenyek().to_vec(),
            Utana::Atnevezes { regi, uj } => {
                gyujtemeny_lista::atnevez(self.modell.gyujtemenyek(), regi, uj)
            }
            Utana::Torles(nev) => gyujtemeny_lista::torol(self.modell.gyujtemenyek(), nev),
        };
        self.frissit_adatok();
        self.modell.gyujtemenyek_beallit(lista);
        self.szinkronizal(app);
    }
}

fn hibaszoveg(hiba: NevHiba, nev: &str) -> String {
    match hiba {
        NevHiba::Ervenytelen => format!("A(z) „{nev}” nem érvényes gyűjteménynév"),
        NevHiba::Foglalt => format!("Már van „{nev}” nevű gyűjteményed."),
    }
}

/// A háttérben újraolvasott sorok nem hordoznak besorolást: a már ismert megmarad.
pub(super) fn besorolasokkal(
    regi: &[MappaRendezesiSor],
    uj: Vec<MappaRendezesiSor>,
) -> Vec<MappaRendezesiSor> {
    let ismert: HashMap<&str, &str> = regi
        .iter()
        .filter_map(|sor| Some((sor.ut.as_str(), sor.kategoria.as_deref()?)))
        .collect();
    uj.into_iter()
        .map(|sor| MappaRendezesiSor {
            kategoria: sor
                .kategoria
                .clone()
                .or_else(|| ismert.get(sor.ut.as_str()).map(|&k| k.to_owned())),
            ..sor
        })
        .collect()
}

#[cfg(test)]
#[path = "gyujtemeny_felulet_tesztek.rs"]
mod tesztek;
