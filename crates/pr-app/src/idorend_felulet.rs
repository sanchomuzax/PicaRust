//! Az Időrend nézet bekötése (#375). A menüpont és a Ctrl+5 a menüsor parancsfeloldóján át
//! nyitja; a kártyákról a kész modell (`idorend.rs`), a körhinta mozgásáról az
//! `idorend_mozgas.rs` dönt, ez a modul a bemeneteket adja át nekik és megjeleníti.
//! A mappák adatai a háttérben épült indexből, a borítók a meglévő bélyegképsorból jönnek:
//! a felület szála itt sem olvas lemezt.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use pr_index::mappa_rendezes::MappaRendezesiSor;
use slint::platform::Key;
use slint::{ComponentHandle, Image, ModelRc, SharedString, VecModel};

use crate::albumlista::AlbumLista;
use crate::gyorsbill::{ParancsAzonosito, KOTESEK};
use crate::idorend::{Gomb, IdorendDatum, IdorendKartya, IdorendModell, Szupercsoportok};
use crate::idorend_kartyak::{self, ALBUM_ELOTAG, FRISS_TOKEN, MAPPA_ELOTAG};
use crate::oldalsav::HONAPOK;
use crate::racsmodell::Allapot;
use crate::{AppWindow, DiavetitesAllapot, IdorendAllapot, IdorendPont};

#[path = "idorend_geometria.rs"]
mod geometria;
#[path = "idorend_mozgas.rs"]
mod mozgas;
#[path = "idorend_ora.rs"]
pub(crate) mod ora;
#[path = "idorend_rajz.rs"]
mod rajz;

use geometria::{Pont, LAP_MAGAS};
use mozgas::Mozgas;

/// A menüpont azonosítója a menüsor táblájában.
pub(crate) const MENUPONT: &str = "menuViewTimeline";
/// Az eredeti `IDS_MUST_SELECT` üzenete, a PicasaPy fordítása szerint.
const NINCS_KEP: &str = "A művelet elvégzéséhez a képtálcán elemeknek kell lenniük.";
/// Ennyi kép alkot egy kártyaköteget.
const KOTEG: usize = 4;

/// Ahonnan a nézet a mappákat veszi, és ahova kilépéskor visszavisz.
pub(crate) trait Mappaforras {
    fn mappa_sorok(&self) -> &[MappaRendezesiSor];
    fn albumlista(&self) -> &AlbumLista;
    /// A bezárt gyűjtemények mappái: az Időrendben sem jelennek meg.
    fn zart_mappak(&self) -> std::collections::HashSet<std::path::PathBuf> {
        Default::default()
    }
    /// Igaz, ha a rács most egy albumot mutat.
    fn albumban(&self) -> bool {
        false
    }
    /// Igaz, ha a Nézet > Rejtett képek kapcsoló be van kapcsolva.
    fn rejtettek_latszanak(&self) -> bool {
        false
    }
    /// A megnyitás helyi ideje, a „Legutóbb frissítve” kártya dátuma.
    fn most(&self) -> Option<IdorendDatum> {
        idorend_kartyak::helyi_most(SystemTime::now(), self.albumlista().helyi_eltolas_mp())
    }
    /// Az Időrendből megnyitott mappa olvasottnak számít (PicasaPy `MainTimeline.qml`
    /// `selectFolder`), az albumnézetből visszalépő ággal együtt.
    fn mappa_megnyitva(&mut self, app: &AppWindow, ut: &str);
    fn mappat_mutat(&mut self, app: &AppWindow, allapot: &Rc<RefCell<Allapot>>, ut: &str);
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

fn mappa_utja(kartya: &IdorendKartya) -> Option<&str> {
    kartya.azonosito().strip_prefix(MAPPA_ELOTAG)
}

/// Amiből a kártyák kötege összeáll.
struct Kotegforras {
    /// Az albumkártyák látható képei, kártyaazonosító szerint.
    albumok: HashMap<String, Vec<PathBuf>>,
    /// A rejtett képek; a mappakártya kötege is kihagyja őket.
    rejtettek: HashSet<PathBuf>,
}

/// A mappa képeinek helye a rácsmodellben: az első azonosítója és a darabszám.
fn kepek_helye(allapot: &Allapot, ut: &str) -> Option<(usize, usize)> {
    let mappa = allapot.mappak.get(allapot.mappa_index_ut(ut)?)?;
    Some((mappa.tartomany.elso, mappa.tartomany.db))
}

/// Egy kép azonosítója a rácsmodellben; csak a saját mappájának képei között keres.
fn kep_helye(allapot: &Allapot, ut: &Path) -> Option<usize> {
    let (elso, db) = kepek_helye(allapot, ut.parent()?.to_str()?)?;
    (elso..elso + db).find(|id| allapot.fotok.get(*id).is_some_and(|f| f.ut == ut))
}

/// A kártya kötegének képei a rácsmodellben, elöl az elsővel.
fn koteg_idk(allapot: &Allapot, forras: &Kotegforras, kartya: &IdorendKartya) -> Vec<usize> {
    if let Some(kepek) = forras.albumok.get(kartya.azonosito()) {
        return kepek
            .iter()
            .filter_map(|ut| kep_helye(allapot, ut))
            .take(KOTEG)
            .collect();
    }
    let lathato = |id: &usize| {
        let foto = allapot.fotok.get(*id);
        foto.is_some_and(|f| !forras.rejtettek.contains(&f.ut))
    };
    mappa_utja(kartya)
        .and_then(|ut| kepek_helye(allapot, ut))
        .map(|(elso, db)| (elso..elso + db).filter(lathato).take(KOTEG).collect())
        .unwrap_or_default()
}

/// A kártyák kötegeinek bélyegképei. Ami még nincs a memóriában, a rács sürgős sorába kerül;
/// a sor a legutóbb kért képpel kezd, ezért a kijelölt kártya és az első képe jön utoljára.
fn boritok(
    allapot: &mut Allapot,
    forras: &Kotegforras,
    kartyak: &[IdorendKartya],
    mut indexek: Vec<usize>,
    kijelolt: usize,
) -> HashMap<usize, Vec<Option<Image>>> {
    indexek.sort_by_key(|index| std::cmp::Reverse(index.abs_diff(kijelolt)));
    indexek
        .into_iter()
        .filter_map(|index| {
            let idk = koteg_idk(allapot, forras, kartyak.get(index)?);
            let mut koteg: Vec<Option<Image>> = idk
                .into_iter()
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

/// Amitől a jelenet képe függ: méret, eltolás, alfa, az átúszás két kártyája és a
/// megérkezett képek száma.
type Rajzkulcs = ((u32, u32), u64, u16, (usize, usize), usize);

/// A nyitott nézet.
struct Nezet {
    modell: IdorendModell,
    /// A körhinta; a modell kijelölése a megállásakor követi.
    mozgas: Mozgas,
    kotegforras: Kotegforras,
    /// A dátumsávot húzó egér helye aránnyal; felengedésig a hüvelyk ezt követi.
    huzas: Option<f64>,
    /// A húzott sáv célja (PicasaPy `pendingSliderIndex`): a megállásig a fejléc mutatja.
    fuggo: Option<usize>,
    volt_teljes_kepernyo: bool,
    /// A legutóbb kirajzolt kép kulcsa.
    rajzolt: Option<Rajzkulcs>,
    hatterek: rajz::Hatterek,
    /// A látható kártyák hátulról előre: index, hely, a köteg mérete (a kattintáshoz).
    lathato: Vec<(usize, Pont, usize)>,
}

impl Nezet {
    /// A húzás helyéhez tartozó kártya; pont nélküli sávon az első (PicasaPy `slider_index`).
    fn huz(&mut self, arany: f64) {
        self.huzas = Some(arany.clamp(0.0, 1.0));
        self.fuggo = Some(self.modell.legkozelebbi_pont(arany).unwrap_or(0));
    }

    /// Elengedéskor a körhinta elindul a függő kártyára, ha közben nem dobta el lapozás.
    fn felenged(&mut self, most: f64) {
        if self.huzas.take().is_none() {
            return;
        }
        if let Some(cel) = self.fuggo {
            if !self.mozgas.ide(cel, most) {
                self.fuggo = None;
            }
        }
    }

    /// Nyíl, lapozógomb, görgő: a PicasaPy `step` eldobja a függő kijelölést.
    fn lapoz(&mut self, irany: isize, most: f64) {
        self.fuggo = None;
        self.mozgas.lep(irany, most);
    }

    /// Kattintás a körhintán: a mozgás megáll, a talált kártyára pedig elindul.
    fn kattintas(&mut self, talalat: Option<usize>, most: f64) {
        self.fuggo = None;
        let kijelolt = self.mozgas.megall(most);
        self.modell.kijelol(kijelolt);
        if let Some(cel) = talalat {
            self.mozgas.ide(cel, most);
        }
    }

    /// Egy képkocka; megálláskor a kijelölés átvált.
    fn utem(&mut self, most: f64) {
        if let Some(kijelolt) = self.mozgas.utem(most) {
            self.fuggo = None;
            self.modell.kijelol(kijelolt);
        }
    }

    /// A fejléc és a hüvelyk. Húzás közben a függő kártyáé és az egéré.
    fn feliratok(&self, felulet: &IdorendAllapot) {
        let kijelolt = self.mozgas.kijelolt();
        let kartyak = self.modell.kartyak();
        if let Some(kartya) = kartyak.get(self.fuggo.unwrap_or(kijelolt)) {
            felulet.set_nev(kartya.nev().into());
            felulet.set_datum(felirat(kartya.datum()));
        }
        let hely = self
            .huzas
            .or_else(|| kartyak.get(kijelolt).map(IdorendKartya::sav_pont));
        felulet.set_huvelyk(geometria::huvelyk_helye(hely.unwrap_or(0.0)));
        felulet.set_felirat_alfa(mozgas::felirat_alfa(self.mozgas.alfa()));
        felulet.set_kijelolt(i32::try_from(kijelolt).unwrap_or(i32::MAX));
        felulet.set_mozog(self.mozgas.mozog());
    }

    /// A jelenet és a feliratok frissítése a mozgás állapota szerint.
    fn rajzol(&mut self, app: &AppWindow, allapot: &RefCell<Allapot>) {
        let kartyak = self.modell.kartyak();
        let (elozo, kijelolt) = (self.mozgas.elozo(), self.mozgas.kijelolt());
        let helyek = geometria::lathato_kartyak(kartyak.len(), self.mozgas.eltolas());
        let mut indexek: Vec<usize> = helyek.iter().map(|(index, _)| *index).collect();
        for hatter in [elozo, kijelolt] {
            if !indexek.contains(&hatter) {
                indexek.push(hatter);
            }
        }
        let Ok(mut allapot) = allapot.try_borrow_mut() else {
            return;
        };
        let kepek = boritok(&mut allapot, &self.kotegforras, kartyak, indexek, kijelolt);
        drop(allapot);

        let megjott = kepek.values().flatten().flatten().count();
        let felulet = app.global::<IdorendAllapot>();
        self.feliratok(&felulet);
        felulet.set_hianyos(megjott < kepek.values().map(Vec::len).sum());
        let meret = app.window().size();
        let meret = (meret.width, meret.height);
        let alfa = self.mozgas.alfa();
        let eltolas = self.mozgas.eltolas().to_bits();
        let kulcs = (meret, eltolas, alfa, (elozo, kijelolt), megjott);
        if self.rajzolt == Some(kulcs) {
            return;
        }
        self.rajzolt = Some(kulcs);

        let jelenet: Vec<rajz::Kartya> = helyek
            .into_iter()
            .map(|(index, hely)| rajz::Kartya {
                index,
                hely,
                kepek: keppontok(kepek.get(&index)),
            })
            .collect();
        let mut hatter = |index: usize| {
            let koteg = keppontok(kepek.get(&index));
            let foto = koteg.iter().flatten().next();
            self.hatterek.kep(meret, index, foto)
        };
        let uj = hatter(kijelolt);
        let alap = if self.mozgas.mozog() {
            rajz::athatas(&hatter(elozo), &uj, alfa)
        } else {
            uj
        };
        felulet.set_jelenet(rajz::jelenet(
            alap,
            &jelenet,
            geometria::gorbe_pontja(geometria::fokusz_parameter()),
        ));
        self.lathato = jelenet
            .iter()
            .map(|k| (k.index, k.hely, k.kepek.len()))
            .collect();
    }
}

/// A köteg képpontjai; a még be nem olvasott mappa is kap egy üres keretet.
fn keppontok(koteg: Option<&Vec<Option<Image>>>) -> Vec<Option<rajz::Keppontok>> {
    let mut kepek: Vec<Option<rajz::Keppontok>> = koteg
        .into_iter()
        .flatten()
        .map(|kep| kep.as_ref().and_then(Image::to_rgb8))
        .collect();
    if kepek.is_empty() {
        kepek.push(None);
    }
    kepek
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
        let Ok(forras) = self.forras.try_borrow() else {
            return;
        };
        let zart = forras.zart_mappak();
        let sorok: Vec<_> = forras
            .mappa_sorok()
            .iter()
            .filter(|sor| !zart.contains(std::path::Path::new(&sor.ut)))
            .cloned()
            .collect();
        let tartalom = idorend_kartyak::tartalom_lathatosaggal(
            &sorok,
            forras.albumlista(),
            forras.most(),
            forras.rejtettek_latszanak(),
        );
        drop(forras);
        // A PicasaPy akkor nem nyit, ha nincs egyetlen kártya sem; a darabszámról a modell
        // a kártyajelöltekből dönt.
        let modell = IdorendModell::uj(
            usize::from(!tartalom.forrasok.is_empty()),
            tartalom.forrasok,
            // a `repository.dat` szupercsoportjait a program még nem olvassa
            &Szupercsoportok::repository_bol([]),
        );
        let Ok(modell) = modell else {
            felulet.set_uzenet(NINCS_KEP.into());
            return;
        };

        felulet.set_elso_datum(felirat(tartalom.elso));
        felulet.set_utolso_datum(felirat(tartalom.utolso));
        let pontok: Vec<IdorendPont> = geometria::pontok_helye(modell.pontok())
            .into_iter()
            .map(|(x, y)| IdorendPont { x, y })
            .collect();
        felulet.set_pontok(ModelRc::new(VecModel::from(pontok)));
        felulet.set_uzenet(SharedString::default());
        felulet.set_zarodik(false);

        let mut nezet = Nezet {
            mozgas: Mozgas::uj(modell.kartyak().len()),
            modell,
            kotegforras: Kotegforras {
                albumok: tartalom.album_kepek,
                rejtettek: tartalom.rejtettek,
            },
            huzas: None,
            fuggo: None,
            volt_teljes_kepernyo: app.window().is_fullscreen(),
            rajzolt: None,
            hatterek: rajz::Hatterek::default(),
            lathato: Vec::new(),
        };
        app.window().set_fullscreen(true);
        felulet.set_nyitva(true);
        nezet.rajzol(&app, &self.allapot);
        *self.nezet.borrow_mut() = Some(nezet);
    }

    /// Bezárás: vissza a könyvtárba, a kiválasztott kártya mappájára vagy albumára, az első
    /// képét kijelölve. A virtuális friss album nem váltja át a főnézetet.
    fn zar(&self) {
        let nezet = self.nezet.borrow_mut().take();
        let (Some(nezet), Some(app)) = (nezet, self.app.upgrade()) else {
            return;
        };
        let felulet = app.global::<IdorendAllapot>();
        felulet.set_nyitva(false);
        felulet.set_zarodik(false);
        felulet.set_hianyos(false);
        felulet.set_mozog(false);
        felulet.set_jelenet(Image::default());
        app.window().set_fullscreen(nezet.volt_teljes_kepernyo);

        let Some(kartya) = nezet
            .modell
            .kijelolt_index()
            .and_then(|index| nezet.modell.kartyak().get(index))
        else {
            return;
        };
        if let Some(token) = kartya.azonosito().strip_prefix(ALBUM_ELOTAG) {
            let elso = nezet
                .kotegforras
                .albumok
                .get(kartya.azonosito())
                .and_then(|kepek| kepek.first())
                .and_then(|ut| ut.to_str());
            if let (Some(elso), false) = (elso, token == FRISS_TOKEN) {
                felulet.invoke_album_mutatas(token.into(), elso.into());
            }
        } else if let Some(ut) = mappa_utja(kartya) {
            self.mappara_lep(&app, ut);
        }
    }

    fn mappara_lep(&self, app: &AppWindow, ut: &str) {
        let Ok(mut forras) = self.forras.try_borrow_mut() else {
            return;
        };
        forras.mappa_megnyitva(app, ut);
        if forras.albumban() {
            // az album-nézet rácsában a mappa csak a visszaváltás után található meg
            drop(forras);
            app.global::<IdorendAllapot>()
                .invoke_mappa_albumbol(ut.into());
            return;
        }
        forras.mappat_mutat(app, &self.allapot, ut);
        drop(forras);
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

    /// A kijelölt kártya diavetítésének indítása (`MainTimeline.qml:131`).
    fn indits_vetitest(&self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let cel = {
            let Ok(hely) = self.nezet.try_borrow() else {
                return;
            };
            let Some(nezet) = hely.as_ref() else {
                return;
            };
            let Some(kartya) = nezet
                .modell
                .kijelolt_index()
                .and_then(|index| nezet.modell.kartyak().get(index))
            else {
                return;
            };
            let azonosito = kartya.azonosito().to_string();
            let nev = kartya.nev().to_string();
            let Ok(forras) = self.forras.try_borrow() else {
                return;
            };
            let Ok(allapot) = self.allapot.try_borrow() else {
                return;
            };
            if let Some(token) = azonosito.strip_prefix(ALBUM_ELOTAG).map(str::to_owned) {
                let Some(kepek) = nezet.kotegforras.albumok.get(&azonosito) else {
                    return;
                };
                if kepek.is_empty() {
                    return;
                }
                let elso_ut = kepek.first().and_then(|ut| ut.to_str()).map(str::to_owned);
                (
                    azonosito,
                    nev,
                    None,
                    Some((token, elso_ut)),
                    nezet.volt_teljes_kepernyo,
                )
            } else if let Some(ut) = mappa_utja(kartya) {
                let van_kep = if forras.albumban() {
                    forras
                        .mappa_sorok()
                        .iter()
                        .find(|sor| sor.ut == ut)
                        .is_some_and(|sor| sor.kep_db > 0)
                } else {
                    kepek_helye(&allapot, ut).is_some_and(|(elso, db)| {
                        (elso..elso + db).any(|id| {
                            allapot
                                .fotok
                                .get(id)
                                .is_some_and(|f| !nezet.kotegforras.rejtettek.contains(&f.ut))
                        })
                    })
                };
                if !van_kep {
                    return;
                }
                (
                    azonosito.clone(),
                    nev,
                    Some(ut.to_owned()),
                    None,
                    nezet.volt_teljes_kepernyo,
                )
            } else {
                return;
            }
        };

        let (azonosito, nev, mappa_ut, album_cel, volt_teljes_kepernyo) = cel;
        if let Some(ut) = mappa_ut.as_deref() {
            self.mappara_lep(&app, ut);
            app.invoke_kijeloles_torles();
        } else if let Some((token, Some(elso))) = album_cel {
            // `startTimelineSlideshow` minden albumra `showAlbum`-ot hív, a frissre is.
            app.global::<IdorendAllapot>()
                .invoke_album_mutatas(token.into(), elso.into());
        }

        // Az Időrend 1 s alatt záródik feketére, miközben a diavetítés már mögötte teljes képernyőre áll.
        let _ = self.nezet.borrow_mut().take();
        let felulet = app.global::<IdorendAllapot>();
        felulet.set_nyitva(false);
        felulet.set_hianyos(false);
        felulet.set_mozog(false);
        felulet.set_zarodik(true);

        let vetito = app.global::<DiavetitesAllapot>();
        vetito.invoke_idorend_indits(azonosito.into(), nev.into(), volt_teljes_kepernyo);
        if !vetito.get_nyitva() {
            felulet.set_zarodik(false);
            felulet.set_jelenet(Image::default());
            app.window().set_fullscreen(volt_teljes_kepernyo);
        }
    }

    /// Billentyű a nyitott nézetben. Ami itt nem jelent semmit, azt a nézet elnyeli.
    fn billentyu(&self, szoveg: &str, ctrl: bool, shift: bool, alt: bool) {
        if szoveg == " " {
            if !ctrl {
                self.indits_vetitest();
            }
            return;
        }
        let lenyomott = |gomb: Key| SharedString::from(gomb).as_str() == szoveg;
        if lenyomott(Key::Escape) {
            self.bemenet(|nezet| nezet.modell.gomb(Gomb::Kilepes));
            return;
        }
        let irany = [
            (Key::LeftArrow, -1),
            (Key::UpArrow, -1),
            (Key::RightArrow, 1),
            (Key::DownArrow, 1),
        ]
        .into_iter()
        .find(|(gomb, _)| lenyomott(*gomb));
        if let Some((_, irany)) = irany {
            self.bemenet(|nezet| nezet.lapoz(irany, ora::most()));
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
        let irany = if irany < 0 { -1 } else { 1 };
        k.bemenet(|nezet| nezet.lapoz(irany, ora::most()));
    });
    let k = Rc::clone(&kezelo);
    felulet.on_kattintas(move |x, y| {
        let Some(app) = k.app.upgrade() else {
            return;
        };
        let meret = app.window().size();
        let lap_szel = meret.width as f32 * LAP_MAGAS as f32 / meret.height.max(1) as f32;
        k.bemenet(|nezet| {
            let talalat = rajz::talalat(&nezet.lathato, lap_szel, (x, y));
            nezet.kattintas(talalat, ora::most());
        });
    });
    let k = Rc::clone(&kezelo);
    felulet.on_huzas(move |arany| k.bemenet(|nezet| nezet.huz(f64::from(arany))));
    let k = Rc::clone(&kezelo);
    felulet.on_felengedes(move || k.bemenet(|nezet| nezet.felenged(ora::most())));
    let k = Rc::clone(&kezelo);
    felulet.on_utem(move || k.bemenet(|nezet| nezet.utem(ora::most())));
    let k = Rc::clone(&kezelo);
    felulet.on_lejatszas(move || k.indits_vetitest());
    let gyenge = app.as_weak();
    felulet.on_zaras_vege(move || {
        if let Some(app) = gyenge.upgrade() {
            let felulet = app.global::<IdorendAllapot>();
            felulet.set_zarodik(false);
            felulet.set_jelenet(Image::default());
        }
    });
    felulet.on_frissites(move || kezelo.bemenet(|_| {}));
}
