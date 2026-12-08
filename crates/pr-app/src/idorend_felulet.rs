//! Az Időrend nézet bekötése (#375). A menüpont és a Ctrl+5 a menüsor parancsfeloldóján át
//! nyitja; minden bemenetről a kész modell (`idorend.rs`) dönt, ez a modul csak megjeleníti.
//! A mappák adatai a háttérben épült indexből, a borítók a meglévő bélyegképsorból jönnek:
//! a felület szála itt sem olvas lemezt.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use pr_index::mappa_rendezes::MappaRendezesiSor;
use slint::platform::Key;
use slint::{ComponentHandle, Image, ModelRc, SharedString, VecModel};

use crate::gyorsbill::{ParancsAzonosito, KOTESEK};
use crate::idorend::{
    Billentyu, Gomb, IdorendDatum, IdorendForras, IdorendKartya, IdorendModell, Szupercsoportok,
};
use crate::idorend_bemenet::{bemenet_osszeallit, IdorendMappaBemenet};
use crate::oldalsav::HONAPOK;
use crate::racsmodell::Allapot;
use crate::{AppWindow, IdorendAllapot, IdorendPont};

#[path = "idorend_geometria.rs"]
mod geometria;
#[path = "idorend_rajz.rs"]
mod rajz;

use geometria::{Pont, LAP_MAGAS};

/// A menüpont azonosítója a menüsor táblájában.
pub(crate) const MENUPONT: &str = "menuViewTimeline";
/// Az eredeti `IDS_MUST_SELECT` üzenete, a PicasaPy fordítása szerint.
const NINCS_KEP: &str = "A művelet elvégzéséhez a képtálcán elemeknek kell lenniük.";
const MAPPA_ELOTAG: &str = "folder:";
/// Ennyi kép alkot egy kártyaköteget.
const KOTEG: usize = 4;

/// Ahonnan a nézet a mappákat veszi, és ahova kilépéskor visszavisz.
pub(crate) trait Mappaforras {
    fn mappa_sorok(&self) -> &[MappaRendezesiSor];
    fn mappat_mutat(&mut self, app: &AppWindow, allapot: &Rc<RefCell<Allapot>>, ut: &str);
}

/// Az index `ÉÉÉÉ-HH-NN[TÓÓ:PP:MM]` alakú dátuma.
fn datum(szoveg: &str) -> Option<IdorendDatum> {
    let (nap, ido) = szoveg.split_once('T').unwrap_or((szoveg, ""));
    let mut reszek = nap.splitn(3, '-');
    let ev = reszek.next()?.parse().ok()?;
    let honap = reszek.next()?.parse().ok()?;
    let nap = reszek.next()?.parse().ok()?;
    let mut ido = ido.split([':', '.']).map(str::parse::<u8>);
    match (ido.next(), ido.next(), ido.next()) {
        (Some(Ok(ora)), Some(Ok(perc)), Some(Ok(mp))) => {
            IdorendDatum::uj_idovel(ev, honap, nap, ora, perc, mp, 0)
        }
        _ => IdorendDatum::uj(ev, honap, nap),
    }
}

/// A kártya dátumfelirata: hónap és év; dátum nélkül üres.
fn felirat(datum: Option<IdorendDatum>) -> SharedString {
    datum
        .and_then(|d| {
            let honap = HONAPOK.get(usize::from(d.ho()).checked_sub(1)?)?;
            Some(format!("{honap} {}", d.ev()))
        })
        .unwrap_or_default()
        .into()
}

/// A mappalista soraiból a modell bemenete.
pub(crate) fn forrasok(sorok: &[MappaRendezesiSor]) -> Vec<IdorendForras> {
    let mappak = sorok
        .iter()
        .map(|sor| {
            IdorendMappaBemenet::uj(
                format!("{MAPPA_ELOTAG}{}", sor.ut),
                sor.nev.clone(),
                sor.datum.as_deref().and_then(datum),
                usize::try_from(sor.kep_db).unwrap_or(usize::MAX),
                None,
            )
        })
        .collect();
    bemenet_osszeallit(mappak, Vec::new())
}

fn mappa_utja(kartya: &IdorendKartya) -> Option<&str> {
    kartya.azonosito().strip_prefix(MAPPA_ELOTAG)
}

/// A mappa képeinek helye a rácsmodellben: az első azonosítója és a darabszám.
fn kepek_helye(allapot: &Allapot, ut: &str) -> Option<(usize, usize)> {
    let mappa = allapot.mappak.get(allapot.mappa_index_ut(ut)?)?;
    Some((mappa.tartomany.elso, mappa.tartomany.db))
}

/// A kártyák kötegeinek bélyegképei. Ami még nincs a memóriában, a rács sürgős sorába kerül;
/// a sor a legutóbb kért képpel kezd, ezért a kijelölt kártya és az első képe jön utoljára.
fn boritok(
    allapot: &mut Allapot,
    kartyak: &[IdorendKartya],
    mut indexek: Vec<usize>,
    kijelolt: usize,
) -> HashMap<usize, Vec<Option<Image>>> {
    indexek.sort_by_key(|index| std::cmp::Reverse(index.abs_diff(kijelolt)));
    indexek
        .into_iter()
        .filter_map(|index| {
            let ut = mappa_utja(kartyak.get(index)?)?;
            let (elso, db) = kepek_helye(allapot, ut)?;
            let mut koteg: Vec<Option<Image>> = (elso..elso + db.min(KOTEG))
                .rev()
                .map(|id| {
                    let cella = allapot.cella(id);
                    cella.van.then_some(cella.kep)
                })
                .collect();
            koteg.reverse();
            Some((index, koteg))
        })
        .collect()
}

/// A nyitott nézet.
struct Nezet {
    modell: IdorendModell,
    volt_teljes_kepernyo: bool,
    /// A legutóbb kirajzolt kép kulcsa: méret, kijelölés és a megérkezett képek száma.
    rajzolt: Option<((u32, u32), usize, usize)>,
    /// A látható kártyák hátulról előre: index, hely, a köteg mérete (a kattintáshoz).
    lathato: Vec<(usize, Pont, usize)>,
}

impl Nezet {
    /// A kijelölést a modell gombjaival viszi a kért kártyára.
    fn ugras(&mut self, cel: usize) {
        for _ in 0..self.modell.kartyak().len() {
            match self.modell.kijelolt_index() {
                Some(most) if most < cel => self.modell.gomb(Gomb::Kovetkezo),
                Some(most) if most > cel => self.modell.gomb(Gomb::Elozo),
                _ => break,
            }
        }
    }

    /// A jelenet és a feliratok frissítése a modell állapota szerint.
    fn rajzol(&mut self, app: &AppWindow, allapot: &RefCell<Allapot>) {
        let kartyak = self.modell.kartyak();
        let kijelolt = self.modell.kijelolt_index().unwrap_or(0);
        let fokusz = geometria::fokusz_parameter();
        let helyek = geometria::lathato_kartyak(kartyak.len(), kijelolt, fokusz);
        let indexek = helyek.iter().map(|(index, _)| *index).collect();
        let Ok(mut allapot) = allapot.try_borrow_mut() else {
            return;
        };
        let mut kepek = boritok(&mut allapot, kartyak, indexek, kijelolt);
        drop(allapot);

        let megjott = kepek.values().flatten().flatten().count();
        let felulet = app.global::<IdorendAllapot>();
        felulet.set_hianyos(megjott < kepek.values().map(Vec::len).sum());
        let meret = app.window().size();
        let kulcs = ((meret.width, meret.height), kijelolt, megjott);
        if self.rajzolt == Some(kulcs) {
            return;
        }
        self.rajzolt = Some(kulcs);

        let jelenet: Vec<rajz::Kartya> = helyek
            .into_iter()
            .map(|(index, hely)| {
                let mut koteg: Vec<Option<rajz::Keppontok>> = kepek
                    .remove(&index)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|kep| kep.and_then(|kep| kep.to_rgb8()))
                    .collect();
                // a még be nem olvasott mappa is kap egy üres keretet
                if koteg.is_empty() {
                    koteg.push(None);
                }
                rajz::Kartya {
                    index,
                    hely,
                    kepek: koteg,
                }
            })
            .collect();
        let hatterkep = jelenet
            .iter()
            .find(|k| k.index == kijelolt)
            .and_then(|k| k.kepek.iter().flatten().next());
        felulet.set_jelenet(rajz::jelenet(
            (meret.width, meret.height),
            hatterkep,
            &jelenet,
            geometria::gorbe_pontja(fokusz),
        ));
        self.lathato = jelenet
            .iter()
            .map(|k| (k.index, k.hely, k.kepek.len()))
            .collect();

        if let Some(kartya) = kartyak.get(kijelolt) {
            felulet.set_nev(kartya.nev().into());
            felulet.set_datum(felirat(kartya.datum()));
            felulet.set_huvelyk(geometria::huvelyk_helye(kartya.sav_pont()));
        }
        felulet.set_kijelolt(i32::try_from(kijelolt).unwrap_or(i32::MAX));
    }
}

/// A nézet vezérlője; a `nezet` üres, amíg az Időrend zárva van.
struct Kezelo<F> {
    app: slint::Weak<AppWindow>,
    allapot: Rc<RefCell<Allapot>>,
    forras: Rc<RefCell<F>>,
    nezet: RefCell<Option<Nezet>>,
}

impl<F: Mappaforras> Kezelo<F> {
    fn kapcsol(&self) {
        let nyitva = self.nezet.borrow().is_some();
        if nyitva {
            self.zar();
        } else {
            self.nyit();
        }
    }

    fn nyit(&self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let felulet = app.global::<IdorendAllapot>();
        let (Ok(forras), Ok(kepek)) = (
            self.forras.try_borrow(),
            self.allapot.try_borrow().map(|a| a.fotok.len()),
        ) else {
            return;
        };
        let modell = IdorendModell::uj(
            kepek,
            forrasok(forras.mappa_sorok()),
            // a `repository.dat` szupercsoportjait a program még nem olvassa
            &Szupercsoportok::repository_bol([]),
        );
        drop(forras);
        let Ok(modell) = modell else {
            felulet.set_uzenet(NINCS_KEP.into());
            return;
        };

        let datumok = || modell.kartyak().iter().filter_map(IdorendKartya::datum);
        felulet.set_elso_datum(felirat(datumok().next()));
        felulet.set_utolso_datum(felirat(datumok().next_back()));
        let pontok: Vec<IdorendPont> = geometria::pontok_helye(modell.pontok())
            .into_iter()
            .map(|(x, y)| IdorendPont { x, y })
            .collect();
        felulet.set_pontok(ModelRc::new(VecModel::from(pontok)));
        felulet.set_uzenet(SharedString::default());

        let mut nezet = Nezet {
            modell,
            volt_teljes_kepernyo: app.window().is_fullscreen(),
            rajzolt: None,
            lathato: Vec::new(),
        };
        app.window().set_fullscreen(true);
        felulet.set_nyitva(true);
        nezet.rajzol(&app, &self.allapot);
        *self.nezet.borrow_mut() = Some(nezet);
    }

    /// Bezárás: vissza a könyvtárba, a kiválasztott kártya mappájára, az első képét kijelölve.
    fn zar(&self) {
        let nezet = self.nezet.borrow_mut().take();
        let (Some(nezet), Some(app)) = (nezet, self.app.upgrade()) else {
            return;
        };
        let felulet = app.global::<IdorendAllapot>();
        felulet.set_nyitva(false);
        felulet.set_hianyos(false);
        felulet.set_jelenet(Image::default());
        app.window().set_fullscreen(nezet.volt_teljes_kepernyo);

        let ut = nezet
            .modell
            .kijelolt_index()
            .and_then(|index| nezet.modell.kartyak().get(index))
            .and_then(mappa_utja);
        let Some(ut) = ut else {
            return;
        };
        if let Ok(mut forras) = self.forras.try_borrow_mut() {
            forras.mappat_mutat(&app, &self.allapot, ut);
        }
        let elso = self
            .allapot
            .try_borrow()
            .ok()
            .and_then(|allapot| kepek_helye(&allapot, ut))
            .filter(|(_, db)| *db > 0)
            .and_then(|(elso, _)| i32::try_from(elso).ok());
        if let Some(id) = elso {
            app.invoke_kep_kattintas(id, false, false);
        }
    }

    /// Egy bemenet a modellnek, utána a felület a modell új állapotát követi. Zárt nézetben
    /// nincs hatása.
    fn bemenet(&self, muvelet: impl FnOnce(&mut Nezet)) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let bezarult = {
            let Ok(mut hely) = self.nezet.try_borrow_mut() else {
                return;
            };
            let Some(nezet) = hely.as_mut() else {
                return;
            };
            muvelet(nezet);
            if nezet.modell.nyitva() {
                nezet.rajzol(&app, &self.allapot);
            }
            !nezet.modell.nyitva()
        };
        if bezarult {
            self.zar();
        }
    }

    /// Billentyű a nyitott nézetben. Ami itt nem jelent semmit, azt a nézet elnyeli.
    fn billentyu(&self, szoveg: &str, ctrl: bool, shift: bool, alt: bool) {
        // A szóköz a diavetítést indítaná, az még nincs a programban: a modellhez sem jut el,
        // különben a vetítés állapota elzárná a lapozást.
        let mozgas = [
            (Key::Escape, Billentyu::Escape),
            (Key::LeftArrow, Billentyu::Balra),
            (Key::UpArrow, Billentyu::Fel),
            (Key::RightArrow, Billentyu::Jobbra),
            (Key::DownArrow, Billentyu::Le),
        ]
        .into_iter()
        .find(|(gomb, _)| SharedString::from(*gomb).as_str() == szoveg);
        if let Some((_, billentyu)) = mozgas {
            self.bemenet(|nezet| {
                // vetítő híján a modell nem kérhet vetítéslépést
                let _ = nezet.modell.billentyu(billentyu, ctrl);
            });
            return;
        }
        let nev = crate::menusor_felulet::billentyu_neve(szoveg, ctrl, shift, alt);
        let kapcsolo = KOTESEK.iter().any(|kotes| {
            kotes.parancsazonosito == ParancsAzonosito::Idorend
                && nev.as_deref() == Some(kotes.billentyu)
        });
        if kapcsolo {
            self.zar();
        }
    }
}

/// A nézet visszahívásainak bekötése a főablakba.
pub(crate) fn bekot<F: Mappaforras + 'static>(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    forras: &Rc<RefCell<F>>,
) {
    let kezelo = Rc::new(Kezelo {
        app: app.as_weak(),
        allapot: Rc::clone(allapot),
        forras: Rc::clone(forras),
        nezet: RefCell::new(None),
    });
    let felulet = app.global::<IdorendAllapot>();
    let k = Rc::clone(&kezelo);
    felulet.on_kapcsol(move || k.kapcsol());
    let k = Rc::clone(&kezelo);
    felulet.on_billentyu(move |szoveg, ctrl, shift, alt| k.billentyu(&szoveg, ctrl, shift, alt));
    let k = Rc::clone(&kezelo);
    felulet.on_kilepes(move || k.bemenet(|nezet| nezet.modell.gomb(Gomb::Kilepes)));
    let k = Rc::clone(&kezelo);
    felulet.on_lapozas(move |irany| {
        let gomb = if irany < 0 {
            Gomb::Elozo
        } else {
            Gomb::Kovetkezo
        };
        k.bemenet(|nezet| nezet.modell.gomb(gomb));
    });
    let k = Rc::clone(&kezelo);
    felulet.on_kattintas(move |x, y| {
        let Some(app) = k.app.upgrade() else {
            return;
        };
        let meret = app.window().size();
        let lap_szel = meret.width as f32 * LAP_MAGAS as f32 / meret.height.max(1) as f32;
        k.bemenet(|nezet| {
            if let Some(cel) = rajz::talalat(&nezet.lathato, lap_szel, (x, y)) {
                nezet.ugras(cel);
            }
        });
    });
    let k = Rc::clone(&kezelo);
    felulet.on_huzas(move |arany| {
        k.bemenet(|nezet| {
            nezet.modell.huzas(f64::from(arany));
        });
    });
    let k = Rc::clone(&kezelo);
    felulet.on_felengedes(move || k.bemenet(|nezet| nezet.modell.felengedes()));
    felulet.on_frissites(move || kezelo.bemenet(|_| {}));
}
