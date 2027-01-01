//! A néző nagyobb képterületének figyelése, háttérdekódolása és a nagyobb forrás átvétele (#676).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use slint::ComponentHandle;

use crate::munkasok::kepterulet::{self, dekodolasi_cel};
use crate::munkasok::Foto;
use crate::racsmodell::Allapot;
use crate::szerkeszto::{Elonezet, Szerkeszto};
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{naplo, AppWindow, EffektAllapot};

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
        let forgathato = betoltott
            .as_ref()
            .map(|(_, foto, _)| foto.ut.clone())
            .or_else(|| nezett_video(app, &allapot.borrow()));
        self.forgatas.kovet(app, forgathato);
        self.meretet_kovet(
            app,
            allapot.borrow().nagy_kep_sorszam(),
            &szerkeszto.borrow(),
        );
        if !app.get_nezo_nyitva()
            || self.kepterulet == self.kezelt_meret
            || self
                .meret_valtozas
                .is_none_or(|valtozas| valtozas.elapsed() < ATMERETEZES_VARAKOZAS)
        {
            return;
        }
        // Csak a már betöltött forrásról dönthető el, kell-e nagyobb: betöltés alatt várunk,
        // olvashatatlan fájlnak (videónak) nincs forrása, azt az átméretezés nem tölti újra.
        let Some((id, foto, eredeti)) = betoltott else {
            return;
        };
        self.kezelt_meret = self.kepterulet;
        if uj_felbontas_kell(
            eredeti.forras_meret,
            eredeti.kep.dimensions(),
            self.kepterulet,
        ) {
            let sorszam = allapot.borrow_mut().nagy_kep.nagyobb_felbontas();
            self.megnyitas_sorszam = Some(sorszam);
            dekodolas_hatterben(id, sorszam, foto, self.kepterulet, self.ki.clone());
        } else if let Some(munkas) = munkas {
            // újradekódolás nélkül is az új képterületre készül a nyitott
            // effektpanel előnézete, például méretarány-váltás után (#694)
            let regi = szerkeszto.borrow().eredeti();
            if let Some(kert) = regi.and_then(|regi| munkas.utolso_elonezet.ebbol(&regi)) {
                // a nyitott panel számít, nem az, hogy a legutóbbi kérés
                // képernyőméretű volt-e: elengedett csúszkánál is az új
                // képterületre készül az előnézet
                let effekt = app.global::<EffektAllapot>();
                if effekt.get_param_panel_nyitva() {
                    let verzio = szerkeszto.borrow_mut().render_verzio_novelese();
                    let meret = super::param_elonezet::meret(app);
                    munkas
                        .render_kepernyomerettel(id, verzio, eredeti, kert.lanc, kert.crop, meret);
                } else if effekt.get_ful() == 1 && kert.lanc != szerkeszto.borrow().lanc() {
                    // csak az el nem fogadott Finomhangolás-piszkozat készül újra
                    // ablak nagyítás után, újradekódolás nélkül is, különben
                    // beragadhat; a mentett láncot nem rendereljük fölöslegesen (#951)
                    let verzio = szerkeszto.borrow_mut().render_verzio_novelese();
                    munkas.render(id, verzio, eredeti, kert.lanc, kert.crop);
                }
            }
        }
    }

    /// A képterület és a megnyitott kép követése; a változás indítja a várakozást.
    fn meretet_kovet(&mut self, app: &AppWindow, sorszam: u64, szerkeszto: &Szerkeszto) {
        let ablak = app.window();
        let meret = ablak.size().to_logical(ablak.scale_factor());
        // a közös `kepterulet` értéket a figyelő nem írja, a méretet a dekódolás kapja meg;
        // negyedfordulatnál a forráskép doboza cserélt oldalú, ezért a forgatás változása is
        // méretváltozás (#683)
        let forgatas = app.get_nezo_forgatas().rem_euclid(4) as u8;
        // a fiók kapcsolása is méretváltozás: a figyelő a valódi
        // a fiók szélességével számol, így a kép az új méretre dekódolódik (#1001)
        let kepterulet = crate::munkasok::forras_doboz(
            kepterulet::fizikai(
                meret.width,
                meret.height,
                ablak.scale_factor(),
                app.get_fiok_szel(),
            ),
            forgatas,
        );
        // az elfogadott vagy visszavont vágás is méretváltozás: szűkebb vágáshoz nagyobb forrás
        // kell (#627)
        let kepterulet = kepterulet::vagott_doboz(kepterulet, szerkeszto.lanc(), szerkeszto.crop());
        let uj_megnyitas = self.megnyitas_sorszam != Some(sorszam);
        if uj_megnyitas {
            self.megnyitas_sorszam = Some(sorszam);
            self.kezelt_meret = (0, 0);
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
            let aktualis = nezett_megnyitas(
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

std::thread_local! {
    /// A látszó videó-képkocka útvonala: a videónak nincs szerkeszthető forrása (#715).
    static VIDEO_LATVANY: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Új nagy kép látszik; a videó útvonalát a `rotate=` követéséhez jegyzi meg.
pub(super) fn video_latvany(ut: Option<PathBuf>) {
    VIDEO_LATVANY.with(|latvany| latvany.replace(ut));
}

/// A nézett videó útvonala, ha a képkockája már látszik.
fn nezett_video(app: &AppWindow, allapot: &Allapot) -> Option<PathBuf> {
    let foto = allapot.fotok.get(allapot.nezett?)?;
    let latszik = VIDEO_LATVANY.with(|latvany| latvany.borrow().as_ref() == Some(&foto.ut));
    (app.get_nezo_nyitva() && latszik).then(|| foto.ut.clone())
}

/// A nézett kép a szerkesztő már betöltött forrásával.
fn betoltott_forras(
    allapot: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
) -> Option<(usize, Foto, Elonezet)> {
    let allapot = allapot.borrow();
    let id = allapot.nezett?;
    let foto = allapot.fotok.get(id)?;
    let szerkeszto = szerkeszto.borrow();
    if szerkeszto.kep_id() != Some(id) || szerkeszto.foto_ut() != Some(foto.ut.as_path()) {
        return None;
    }
    Some((id, foto.clone(), szerkeszto.elonezet()?))
}

/// A főhurok üteme a képterület méretének követéséhez.
pub(in crate::felulet) fn meretfigyelo_utem(kezelo: &mut crate::felulet::Kezelo, app: &AppWindow) {
    kezelo.meretfigyelo.ellenoriz(
        app,
        &kezelo.allapot,
        &kezelo.szerkeszto,
        kezelo.szerkeszto_munkas.as_ref(),
    );
    let munkas = kezelo.szerkeszto_munkas.as_ref();
    super::ketkep_felulet::utem(app, &kezelo.allapot, &kezelo.szerkeszto, munkas);
}

/// A háttérválasz csak a még nézett kép legutóbbi megnyitásához tartozhat. Visszaadja a kép
/// mostani sorszámát, amely mappaváltozás után eltérhet a kéréskoritól.
pub(super) fn nezett_megnyitas(
    allapot: &Allapot,
    foto: &Foto,
    megnyitas_sorszam: u64,
    keres_id: usize,
) -> Option<usize> {
    let id = allapot.nezett.filter(|&id| {
        allapot.fotok.get(id) == Some(foto) && allapot.nagy_kep_sorszam() == megnyitas_sorszam
    })?;
    if id != keres_id {
        naplo(&format!(
            "nagy kép sorszáma mappaváltozás miatt eltolódott: {keres_id} -> {id}"
        ));
    }
    Some(id)
}

fn dekodolas_hatterben(
    id: usize,
    megnyitas_sorszam: u64,
    foto: Foto,
    cel: (u32, u32),
    ki: Sender<Nagyobb>,
) {
    std::thread::spawn(move || {
        let eredeti = crate::munkasok::dekodolt_forras(&foto.ut, cel);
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
    crate::nezo_felirat::forras_beallit(app, Some(&eredeti));
    let (lanc, crop, kepernyomeretu) = kert.map_or_else(
        || {
            let crop = szerkeszto.crop().map(str::to_owned);
            (szerkeszto.lanc().to_owned(), crop, false)
        },
        |kert| (kert.lanc, kert.crop, kert.kepernyomeretu),
    );
    if kepernyomeretu || app.global::<EffektAllapot>().get_param_panel_nyitva() {
        let meret = super::param_elonezet::meret(app);
        munkas.render_kepernyomerettel(id, verzio, eredeti, lanc, crop, meret);
    } else {
        munkas.render(id, verzio, eredeti, lanc, crop);
    }
}

/// A dekódolt kép kisebb-e a képterülethez várt méretnél. Egy képpont eltérés a két
/// kicsinyítés kerekítéséből adódhat, azért nem indul új dekódolás.
fn uj_felbontas_kell(forras_meret: (u32, u32), dekodolt: (u32, u32), cel: (u32, u32)) -> bool {
    let (_, szel, mag) = dekodolasi_cel(cel);
    let vart = crate::nezo_kijelzo::illesztett(forras_meret, (szel, mag));
    let vart = (vart.0.min(forras_meret.0), vart.1.min(forras_meret.1));
    vart.0 > dekodolt.0.saturating_add(1) || vart.1 > dekodolt.1.saturating_add(1)
}

#[cfg(test)]
mod tesztek {
    use super::uj_felbontas_kell;

    const CEL: (u32, u32) = (1640, 1034);

    #[test]
    fn kis_eredetihez_nem_ker_uj_dekodolast_nagy_ablakban() {
        assert!(!uj_felbontas_kell((320, 240), (320, 240), CEL));
    }

    #[test]
    fn nagy_eredetihez_kell_uj_dekodolas_amig_a_kepterulet_nem_teljes() {
        let teljes_meret = crate::nezo_kijelzo::illesztett((2400, 1600), CEL);
        assert!(uj_felbontas_kell((2400, 1600), (1024, 683), CEL));
        assert!(!uj_felbontas_kell((2400, 1600), teljes_meret, CEL));
    }

    #[test]
    fn egy_kepponttal_elteru_kerekites_nem_indit_uj_dekodolast() {
        let (szel, mag) = crate::nezo_kijelzo::illesztett((2400, 1600), CEL);
        assert!(!uj_felbontas_kell((2400, 1600), (szel - 1, mag), CEL));
    }
}
