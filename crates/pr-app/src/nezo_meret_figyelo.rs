//! A néző nagyobb képterületének figyelése, háttérdekódolása és a nagyobb forrás átvétele (#676).

use std::cell::RefCell;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use slint::ComponentHandle;

use crate::munkasok::kepterulet;
use crate::munkasok::Foto;
use crate::racsmodell::Allapot;
use crate::szerkeszto::{Elonezet, Szerkeszto};
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{naplo, AppWindow};

#[path = "nezo_forgatas_figyelo.rs"]
mod forgatas_figyelo;

use forgatas_figyelo::ForgatasFigyelo;

const ATMERETEZES_VARAKOZAS: Duration = Duration::from_millis(160);

/// A háttérszál válasza egy újradekódolási kérésre.
pub(super) struct Nagyobb {
    pub(super) id: usize,
    pub(super) megnyitas_sorszam: u64,
    pub(super) foto: Foto,
    pub(super) eredeti: Result<Elonezet, String>,
}

/// A néző ablakméretét figyeli, és csak megállt nagyítás után indít új dekódolást.
pub(in crate::felulet) struct NezoMeretFigyelo {
    kepterulet: (u32, u32),
    meret_valtozas: Option<Instant>,
    megnyitas_sorszam: Option<u64>,
    /// Ekkora képterületre már elég a forrás, vagy úton van a hozzá illő dekódolás.
    kezelt_meret: (u32, u32),
    /// Ehhez a vágott részhez már elég a forrás, vagy úton van a hozzá illő dekódolás.
    kezelt_crop: Option<String>,
    /// A legutóbb látott vágás; változása újraindítja a várakozást.
    latott_crop: Option<String>,
    ki: Sender<Nagyobb>,
    be: Receiver<Nagyobb>,
    /// A nézett kép `rotate=` sorának követése (#683).
    forgatas: ForgatasFigyelo,
}

impl Default for NezoMeretFigyelo {
    fn default() -> Self {
        let (ki, be) = mpsc::channel();
        Self {
            kepterulet: (0, 0),
            meret_valtozas: None,
            megnyitas_sorszam: None,
            kezelt_meret: (0, 0),
            kezelt_crop: None,
            latott_crop: None,
            ki,
            be,
            forgatas: ForgatasFigyelo::default(),
        }
    }
}

impl NezoMeretFigyelo {
    pub(in crate::felulet) fn ellenoriz(
        &mut self,
        app: &AppWindow,
        allapot: &RefCell<Allapot>,
        szerkeszto: &RefCell<Szerkeszto>,
        munkas: Option<&SzerkesztoMunkas>,
    ) {
        self.valaszok(app, allapot, szerkeszto, munkas);
        let betoltott = app
            .get_nezo_nyitva()
            .then(|| betoltott_forras(allapot, szerkeszto))
            .flatten();
        self.forgatas.kovet(
            app,
            betoltott.as_ref().map(|(_, foto, _, _)| foto.ut.clone()),
        );
        self.meretet_kovet(app, allapot.borrow().nagy_kep_sorszam());
        // Csak a már betöltött forrásról dönthető el, kell-e nagyobb: betöltés alatt várunk,
        // olvashatatlan fájlnak (videónak) nincs forrása, azt az átméretezés nem tölti újra.
        let Some((id, foto, eredeti, crop)) = betoltott else {
            return;
        };
        // a vágás önálló változása után is nagyobb forrás kell, méretváltozás
        // nélkül is; a várakozás a vágás végét is megvárja
        if crop != self.latott_crop {
            self.latott_crop = crop.clone();
            self.meret_valtozas = Some(Instant::now());
        }
        if !app.get_nezo_nyitva()
            || (!nagyobb_meret(self.kepterulet, self.kezelt_meret) && crop == self.kezelt_crop)
            || self
                .meret_valtozas
                .is_none_or(|valtozas| valtozas.elapsed() < ATMERETEZES_VARAKOZAS)
        {
            return;
        }
        self.kezelt_meret = self.kepterulet;
        self.kezelt_crop = crop.clone();
        if uj_felbontas_kell(
            eredeti.forras_meret,
            eredeti.kep.dimensions(),
            self.kepterulet,
            crop.as_deref(),
        ) {
            let sorszam = allapot.borrow_mut().nagy_kep_sorszam_novel();
            self.megnyitas_sorszam = Some(sorszam);
            dekodolas_hatterben(id, sorszam, foto, self.kepterulet, crop, self.ki.clone());
        }
    }

    /// A képterület és a megnyitott kép követése; a változás indítja a várakozást.
    fn meretet_kovet(&mut self, app: &AppWindow, sorszam: u64) {
        // a felület jelentett képterülete az egyetlen méret forrása (#627),
        // ugyanaz, amire a kirajzolás és az előnézet készül;
        // negyedfordulatnál a forráskép doboza cserélt oldalú, ezért a forgatás változása is
        // méretváltozás (#683)
        let forgatas = app.get_nezo_forgatas().rem_euclid(4) as u8;
        let kepterulet = crate::munkasok::forras_doboz(
            crate::nezo_kijelzo::fizikai_doboz(
                app.get_nezo_kepterulet_szel(),
                app.get_nezo_kepterulet_mag(),
                app.window().scale_factor(),
            ),
            forgatas,
        );
        let uj_megnyitas = self.megnyitas_sorszam != Some(sorszam);
        if uj_megnyitas {
            self.megnyitas_sorszam = Some(sorszam);
            self.kezelt_meret = (0, 0);
            self.kezelt_crop = None;
            self.latott_crop = None;
        }
        if uj_megnyitas || self.kepterulet != kepterulet {
            self.kepterulet = kepterulet;
            self.meret_valtozas = Some(Instant::now());
        }
    }

    fn valaszok(
        &mut self,
        app: &AppWindow,
        allapot: &RefCell<Allapot>,
        szerkeszto: &RefCell<Szerkeszto>,
        munkas: Option<&SzerkesztoMunkas>,
    ) {
        while let Ok(valasz) = self.be.try_recv() {
            let aktualis = super::nezett_megnyitas(
                &allapot.borrow(),
                &valasz.foto,
                valasz.megnyitas_sorszam,
                valasz.id,
            );
            match valasz.eredeti {
                Err(hiba) => {
                    naplo(&format!("nagyobb kép dekódolási hiba: {hiba}"));
                    if aktualis.is_some() {
                        // a kért méret visszaáll: a következő átméretezés újra próbálja
                        self.kezelt_meret = (0, 0);
                        self.meret_valtozas = None;
                    }
                }
                Ok(eredeti) => {
                    if let (Some(id), Some(munkas)) = (aktualis, munkas) {
                        atvesz(app, szerkeszto, munkas, id, &valasz.foto.ut, eredeti);
                    }
                }
            }
        }
    }

    /// Próbához: késve vagy eltolt sorszámmal érkező háttérválasz beadása.
    #[cfg(test)]
    pub(super) fn bead(&self, valasz: Nagyobb) -> Result<(), String> {
        self.ki.send(valasz).map_err(|hiba| hiba.to_string())
    }
}

/// A nézett kép a szerkesztő már betöltött forrásával.
fn betoltott_forras(
    allapot: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
) -> Option<(usize, Foto, Elonezet, Option<String>)> {
    let allapot = allapot.borrow();
    let id = allapot.nezett?;
    let foto = allapot.fotok.get(id)?;
    let szerkeszto = szerkeszto.borrow();
    if szerkeszto.kep_id() != Some(id) || szerkeszto.foto_ut() != Some(foto.ut.as_path()) {
        return None;
    }
    Some((
        id,
        foto.clone(),
        szerkeszto.elonezet()?,
        szerkeszto.crop().map(str::to_owned),
    ))
}

fn dekodolas_hatterben(
    id: usize,
    megnyitas_sorszam: u64,
    foto: Foto,
    cel: (u32, u32),
    crop: Option<String>,
    ki: Sender<Nagyobb>,
) {
    std::thread::spawn(move || {
        let eredeti = crate::munkasok::dekodolt_forras(&foto.ut, cel, crop.as_deref());
        // ha a program közben bezárult, nincs kinek küldeni
        let _ = ki.send(Nagyobb {
            id,
            megnyitas_sorszam,
            foto,
            eredeti,
        });
    });
}

/// A nagyobb forrást átadja a szerkesztőnek, és belőle újra kéri azt, ami a nézőben látszik.
fn atvesz(
    app: &AppWindow,
    szerkeszto: &RefCell<Szerkeszto>,
    munkas: &SzerkesztoMunkas,
    id: usize,
    foto: &Path,
    eredeti: Elonezet,
) {
    let mut szerkeszto = szerkeszto.borrow_mut();
    let Some(regi) = szerkeszto.eredeti() else {
        return;
    };
    // A legutóbb kért előnézet látszik (a nyitott Vágás vágatlan képe, egy el nem fogadott
    // piszkozat); ha ebből a forrásból még nem volt kérés, a betöltéskor rajzolt mentett lánc.
    let kert = munkas.utolso_elonezet.ebbol(&regi);
    let Some(verzio) = szerkeszto.nagyobb_felbontas_erkezett(id, foto, eredeti.clone()) else {
        return;
    };
    let (lanc, crop, kepernyomeretu) = kert.map_or_else(
        || {
            let crop = szerkeszto.crop().map(str::to_owned);
            (szerkeszto.lanc().to_owned(), crop, false)
        },
        |kert| (kert.lanc, kert.crop, kert.kepernyomeretu),
    );
    if kepernyomeretu {
        let meret = super::param_elonezet::meret(app);
        munkas.render_kepernyomerettel(id, verzio, eredeti, lanc, crop, meret);
    } else {
        munkas.render(id, verzio, eredeti, lanc, crop);
    }
}

fn nagyobb_meret(uj: (u32, u32), regi: (u32, u32)) -> bool {
    uj.0 > regi.0 || uj.1 > regi.1
}

/// A dekódolt kép kisebb-e a képterülethez várt méretnél. Egy képpont eltérés a két
/// kicsinyítés kerekítéséből adódhat, azért nem indul új dekódolás.
fn uj_felbontas_kell(
    forras_meret: (u32, u32),
    dekodolt: (u32, u32),
    cel: (u32, u32),
    crop: Option<&str>,
) -> bool {
    let doboz = kepterulet::vagott_cel(cel, forras_meret, crop);
    let vart = crate::nezo_kijelzo::illesztett(forras_meret, doboz);
    let vart = (vart.0.min(forras_meret.0), vart.1.min(forras_meret.1));
    vart.0 > dekodolt.0.saturating_add(1) || vart.1 > dekodolt.1.saturating_add(1)
}

#[cfg(test)]
mod tesztek {
    use super::uj_felbontas_kell;

    const CEL: (u32, u32) = (1640, 1034);

    #[test]
    fn kis_eredetihez_nem_ker_uj_dekodolast_nagy_ablakban() {
        assert!(!uj_felbontas_kell((320, 240), (320, 240), CEL, None));
    }

    #[test]
    fn nagy_eredetihez_kell_uj_dekodolas_amig_a_kepterulet_nem_teljes() {
        let teljes_meret = crate::nezo_kijelzo::illesztett((2400, 1600), CEL);
        assert!(uj_felbontas_kell((2400, 1600), (1024, 683), CEL, None));
        assert!(!uj_felbontas_kell((2400, 1600), teljes_meret, CEL, None));
    }

    #[test]
    fn vagott_kephez_nagyobb_forras_kell() {
        // a vágott rész kitöltése miatt a teljes kép nagyobb méretben kell,
        // ugyanaz a forrás vágás nélkül elég
        let crop = Some("rect64(20002000e000e000)");
        assert!(uj_felbontas_kell((2400, 1600), (1551, 1034), CEL, crop));
        assert!(!uj_felbontas_kell((2400, 1600), (1551, 1034), CEL, None));
    }

    #[test]
    fn egy_kepponttal_elteru_kerekites_nem_indit_uj_dekodolast() {
        let (szel, mag) = crate::nezo_kijelzo::illesztett((2400, 1600), CEL);
        assert!(!uj_felbontas_kell((2400, 1600), (szel - 1, mag), CEL, None));
    }
}
