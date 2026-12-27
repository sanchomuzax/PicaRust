//! A kétképes nézet nem kijelölt felének képe (#955): dekódolás, a mentett lánc, a feliratok és
//! a forgatás háttérszálon, a felület csak a kész képet veszi át. A szál a lemezt is figyeli,
//! ezért a máshol módosított (forgatott, átírt) kép sem marad régi.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, SystemTime};

use image::RgbImage;
use pr_render::lanc::szoveg::SzovegBlokk;
use pr_thumbs::belyegkep::Pixelek;
use slint::{ComponentHandle, Image};

use crate::belyeg_szerkesztes::{forgat_es_tukroz, Szerkesztesek};
use crate::felulet_generalt::KetkepAllapot;
use crate::munkasok::{dekodolt_forras, forras_doboz, kepterulet, szoveg_betoltes};
use crate::nezo_kijelzo::{elkeszit, fizikai_doboz};
use crate::racsmodell::kep_slintbe;
use crate::{naplo, AppWindow};

/// A nem kijelölt fél lánca és vágása; `None`, ha a háttérszál olvassa az ini-ből.
pub(super) type Valtozat = Option<(String, Option<String>)>;

/// A képek közti rés és a "Kijelölve" jelvény helye logikai képpontban (PicasaPy-mérés).
const RES: f32 = 8.0;
const JELVENY_HELY_FENT: f32 = 53.0;
const JELVENY_HELY_BALRA: f32 = 147.0;
/// Ennyi időnként nézi meg a háttérszál, hogy a lemezen változott-e a kirajzolt kép.
const FIGYELES: Duration = Duration::from_millis(400);

/// Egy fél kerete logikai képpontban, a méretaránnyal és az elrendezéssel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Keret {
    szel: f32,
    mag: f32,
    skala: f32,
    fuggoleges: bool,
}

impl Keret {
    pub(super) fn a_felulettol(app: &AppWindow) -> Self {
        Self::uj(
            (
                app.get_nezo_kepterulet_szel(),
                app.get_nezo_kepterulet_mag(),
            ),
            app.window().scale_factor(),
            app.global::<KetkepAllapot>().get_fuggoleges(),
        )
    }

    fn uj((szel, mag): (f32, f32), skala: f32, fuggoleges: bool) -> Self {
        let fel = |hossz: f32| ((hossz - RES) / 2.0).floor().max(1.0);
        let (szel, mag) = if fuggoleges {
            (szel, fel(mag))
        } else {
            (fel(szel), mag)
        };
        Self {
            szel,
            mag,
            skala,
            fuggoleges,
        }
    }

    /// A kép doboza: a jelvénynek hely marad, ha az arányos illesztés nem hagyja meg.
    fn doboz(self, arany: f32) -> (f32, f32) {
        let Self { szel, mag, .. } = self;
        if self.fuggoleges {
            if (szel - szel.min(mag * arany)) / 2.0 < JELVENY_HELY_BALRA {
                return ((szel - JELVENY_HELY_BALRA).max(1.0), mag);
            }
        } else if (mag - szel.min(mag * arany) / arany) / 2.0 < JELVENY_HELY_FENT {
            return (szel, (mag - JELVENY_HELY_FENT).max(1.0));
        }
        (szel, mag)
    }
}

#[derive(Clone, PartialEq)]
struct Kulcs {
    ut: PathBuf,
    lanc: Valtozat,
    keret: Keret,
}

struct Kesz {
    kulcs: Kulcs,
    pixelek: Option<Pixelek>,
}

/// A háttérszál kérése: rajzolja és figyelje a kulcs képét, vagy hagyja abba.
enum Keres {
    Rajzold(Kulcs),
    Allj,
}

struct Csatorna {
    kerek: Sender<Keres>,
    keszek: Receiver<Kesz>,
}

/// A háttérrajzok kérője és fogadója: csak a legutóbbi kérés válasza számít. A szál a kérő
/// megszűnésével leáll.
#[derive(Default)]
pub(super) struct Rajzolo {
    kert: Option<Kulcs>,
    csatorna: Option<Csatorna>,
}

impl Rajzolo {
    /// A következő ütem akkor is újrarajzol, ha a kérés nem változott.
    pub(super) fn felejt(&mut self) {
        if self.kert.take().is_some() {
            self.kuld(Keres::Allj);
        }
    }

    pub(super) fn kerd(&mut self, ut: PathBuf, lanc: Valtozat, keret: Keret) {
        let kulcs = Kulcs { ut, lanc, keret };
        if self.kert.as_ref() == Some(&kulcs) {
            return;
        }
        self.kert = Some(kulcs.clone());
        self.kuld(Keres::Rajzold(kulcs));
    }

    fn kuld(&mut self, keres: Keres) {
        let csatorna = self.csatorna.get_or_insert_with(|| {
            let (kerek, be) = mpsc::channel();
            let (ki, keszek) = mpsc::channel();
            std::thread::spawn(move || figyel(&be, &ki));
            Csatorna { kerek, keszek }
        });
        if csatorna.kerek.send(keres).is_err() {
            // a szál leállt: a következő kérés újat indít
            naplo("kétképes nézet: a háttérrajz szála leállt");
            self.csatorna = None;
            self.kert = None;
        }
    }

    /// A legutóbbi kérés elkészült képe; olvashatatlan fájlnál üres kép.
    pub(super) fn kesz(&mut self) -> Option<Image> {
        let csatorna = self.csatorna.as_ref()?;
        let kert = self.kert.as_ref();
        csatorna
            .keszek
            .try_iter()
            .filter(|kesz| Some(&kesz.kulcs) == kert)
            .last()
            .map(|kesz| {
                kesz.pixelek
                    .map(|pixelek| kep_slintbe(&pixelek))
                    .unwrap_or_default()
            })
    }
}

/// A háttérszál: a legutóbbi kérést kirajzolja, majd a lemezen változott tartalomnál újra.
fn figyel(be: &Receiver<Keres>, ki: &Sender<Kesz>) {
    let mut kulcs: Option<Kulcs> = None;
    let mut kirajzolt: Option<Tartalom> = None;
    loop {
        let uzenet = if kulcs.is_some() {
            be.recv_timeout(FIGYELES)
        } else {
            be.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match uzenet {
            Ok(keres) => {
                for keres in std::iter::once(keres).chain(be.try_iter()) {
                    kulcs = match keres {
                        Keres::Rajzold(uj) => Some(uj),
                        Keres::Allj => None,
                    };
                }
                kirajzolt = None;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let Some(kulcs) = &kulcs else {
            continue;
        };
        let tartalom = Tartalom::olvas(kulcs);
        if kirajzolt.as_ref() == Some(&tartalom) {
            continue;
        }
        let pixelek = rajzol(kulcs, &tartalom);
        let kesz = Kesz {
            kulcs: kulcs.clone(),
            pixelek,
        };
        // ha a néző közben bezárult, nincs kinek küldeni
        if ki.send(kesz).is_err() {
            return;
        }
        kirajzolt = Some(tartalom);
    }
}

/// Minden, amitől a kirajzolt kép függ; változásakor a kép újra készül.
#[derive(PartialEq)]
struct Tartalom {
    lanc: String,
    crop: Option<String>,
    forgatas: u8,
    feliratok: Vec<SzovegBlokk>,
    /// A képfájl hossza és módosítási ideje.
    forras: Option<(u64, SystemTime)>,
}

impl Tartalom {
    fn olvas(kulcs: &Kulcs) -> Self {
        let ut = &kulcs.ut;
        let (lanc, crop) = kulcs.lanc.clone().unwrap_or_else(|| ini_lanc(ut));
        let szoveg = szoveg_betoltes(ut);
        Self {
            lanc,
            crop,
            forgatas: Szerkesztesek::uj().olvas(ut).forgatas(),
            feliratok: if szoveg.aktiv && !szoveg.hibas {
                szoveg.blokkok
            } else {
                Vec::new()
            },
            forras: std::fs::metadata(ut)
                .ok()
                .and_then(|adat| Some((adat.len(), adat.modified().ok()?))),
        }
    }
}

/// A kép mentett lánca és vágása az ini-ből; olvasási hibánál szerkesztetlen.
fn ini_lanc(ut: &Path) -> (String, Option<String>) {
    let (Some(mappa), Some(nev)) = (ut.parent(), ut.file_name()) else {
        return Default::default();
    };
    let ini = mappa.join(".picasa.ini");
    let nev = nev.to_string_lossy();
    let olvasott = crate::szerkeszto::filters_olvasasa(&ini, &nev)
        .and_then(|lanc| Ok((lanc, crate::szerkeszto::crop_olvasasa(&ini, &nev)?)));
    olvasott.unwrap_or_else(|hiba| {
        naplo(&format!("kétképes nézet: a lánc nem olvasható: {hiba}"));
        Default::default()
    })
}

fn rajzol(kulcs: &Kulcs, tartalom: &Tartalom) -> Option<Pixelek> {
    let Kulcs { ut, keret, .. } = kulcs;
    let Tartalom {
        lanc,
        crop,
        forgatas,
        feliratok,
        ..
    } = tartalom;
    let fizikai = fizikai_doboz(keret.szel, keret.mag, keret.skala);
    let cel = kepterulet::vagott_doboz(forras_doboz(fizikai, *forgatas), lanc, crop.as_deref());
    let elonezet = dekodolt_forras(ut, cel)
        .map_err(|hiba| naplo(&format!("kétképes nézet: képnyitási hiba: {hiba}")))
        .ok()?;
    let (kep, _) = crate::szerkeszto_tar::megnyitott_kep(&elonezet, lanc, crop.as_deref());
    // a mentett felirat a forgatás előtti képre kerül, mint a nagy képen
    let kep = if feliratok.is_empty() {
        kep
    } else {
        crate::nezo_felirat::felirattal_dekodolt_kepre(
            kep,
            feliratok,
            elonezet.kep.dimensions(),
            elonezet.forras_meret,
        )
    };
    let allo = forgat_es_tukroz(Pixelek::from(kep), u32::from(*forgatas), 0);
    let forras = RgbImage::from_raw(allo.szel, allo.mag, allo.rgb)?;
    let arany = forras.width() as f32 / forras.height().max(1) as f32;
    let (szel, mag) = keret.doboz(arany);
    let doboz = fizikai_doboz(szel, mag, keret.skala);
    Some(Pixelek::from(elkeszit(&forras, doboz)))
}

#[cfg(test)]
mod tesztek {
    use super::Keret;

    #[test]
    fn a_fel_kerete_es_a_jelveny_helye_a_mert_meretet_adja() {
        // a PicasaPy 692 x 456 képterülete: két 342 széles fél, függőlegesen két 224 magas
        let vizszintes = Keret::uj((692.0, 456.0), 1.0, false);
        assert_eq!((vizszintes.szel, vizszintes.mag), (342.0, 456.0));
        let fuggoleges = Keret::uj((692.0, 456.0), 1.0, true);
        assert_eq!((fuggoleges.szel, fuggoleges.mag), (692.0, 224.0));
        // fekvő képnek marad hely a jelvénynek, állónak 53 képpont lemarad felülről
        assert_eq!(vizszintes.doboz(4.0 / 3.0), (342.0, 456.0));
        assert_eq!(vizszintes.doboz(3.0 / 4.0), (342.0, 403.0));
        // függőlegesben a fekvő 4:3 kép mellett marad hely, a nagyon széles mellől 147 lemarad
        assert_eq!(fuggoleges.doboz(4.0 / 3.0), (692.0, 224.0));
        assert_eq!(fuggoleges.doboz(3.0), (545.0, 224.0));
    }
}
