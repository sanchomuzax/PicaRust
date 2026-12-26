//! A mappák gyűjtemény-besorolásának írása háttérszálon (#904). A felület szála nem nyúl a
//! lemezhez, a `.picasa.ini`-t csak a `pr-ini` írja; a kérések sorban futnak, ezért két
//! művelet nem előzi meg egymást.

use std::path::Path;
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use pr_ini::folder_category::{
    clear_folder_category, set_folder_category, set_folder_category_keeping_hidden,
};

use super::{FeluletiEsemeny, GyujtemenyEsemeny};
use crate::gyujtemeny_lista::rejtett_besorolas;

/// Kilépéskor ennyit vár a még függő írásokra.
const LEZARASI_VARAKOZAS: Duration = Duration::from_millis(500);

/// A sikeres írások után a gyűjtemények listáján végrehajtandó változás.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Utana {
    Semmi,
    Atnevezes { regi: String, uj: String },
    Torles(String),
}

/// Mely mappák milyen besorolást kapjanak; `None` a besorolás törlése.
pub(crate) struct Besorolas {
    pub(crate) mappak: Vec<String>,
    pub(crate) kategoria: Option<String>,
    pub(crate) utana: Utana,
}

/// A lemezre került besorolás: csak a `sikeres` mappák változhatnak a felületen.
pub(crate) struct Besorolva {
    pub(crate) sikeres: Vec<String>,
    /// A közben más programból elrejtett mappák: rejtve maradtak.
    pub(crate) rejtve_maradt: Vec<String>,
    pub(crate) kategoria: Option<String>,
    pub(crate) utana: Utana,
    /// Az írások vége.
    pub(crate) kesz: Instant,
    /// Az első sikertelen írás üzenete.
    pub(crate) hiba: Option<String>,
}

enum Uzenet {
    Ir(Besorolas),
    Szinkron(Sender<()>),
}

pub(crate) struct GyujtemenyIro {
    ki: Sender<Uzenet>,
}

pub(super) fn ir(keres: Besorolas) -> Besorolva {
    let mut sikeres = Vec::new();
    let mut rejtve_maradt = Vec::new();
    let mut hiba = None;
    for mappa in keres.mappak {
        let ut = Path::new(&mappa);
        // a leválasztott mappát nem hozzuk létre újra
        let eredmeny = match (ut.is_dir(), keres.kategoria.as_deref()) {
            (false, _) => Err(std::io::Error::from(std::io::ErrorKind::NotFound)),
            (true, Some(kategoria)) if keres.utana == Utana::Semmi => {
                set_folder_category(ut, kategoria).map(|()| false)
            }
            // a gyűjtemény átnevezése és törlése a rejtett mappát nem hozza elő
            (true, Some(kategoria)) => set_folder_category_keeping_hidden(ut, kategoria)
                .map(|ervenyes| rejtett_besorolas(&ervenyes)),
            (true, None) => clear_folder_category(ut).map(|()| false),
        };
        match eredmeny {
            Ok(false) => sikeres.push(mappa),
            Ok(true) => rejtve_maradt.push(mappa),
            Err(e) => {
                hiba.get_or_insert_with(|| format!("{}: {e}", ut.join(".picasa.ini").display()));
            }
        }
    }
    Besorolva {
        sikeres,
        rejtve_maradt,
        kategoria: keres.kategoria,
        utana: keres.utana,
        kesz: Instant::now(),
        hiba,
    }
}

impl GyujtemenyIro {
    pub(crate) fn indit(eredmeny_ki: Sender<FeluletiEsemeny>) -> Self {
        let (ki, be) = mpsc::channel::<Uzenet>();
        std::thread::spawn(move || {
            crate::prioritas::sajat_szal(crate::prioritas::HATTER);
            for uzenet in be {
                match uzenet {
                    Uzenet::Ir(keres) => {
                        let esemeny = GyujtemenyEsemeny::Besorolva(ir(keres));
                        let _ = eredmeny_ki.send(FeluletiEsemeny::Gyujtemeny(esemeny));
                    }
                    Uzenet::Szinkron(nyugta) => {
                        let _ = nyugta.send(());
                    }
                }
            }
        });
        Self { ki }
    }

    pub(crate) fn kuld(&self, keres: Besorolas) {
        if self.ki.send(Uzenet::Ir(keres)).is_err() {
            crate::naplo("a gyűjtemény-író szál leállt");
        }
    }
}

impl Drop for GyujtemenyIro {
    fn drop(&mut self) {
        let (nyugta, varas) = mpsc::channel();
        if self.ki.send(Uzenet::Szinkron(nyugta)).is_ok() {
            let _ = varas.recv_timeout(LEZARASI_VARAKOZAS);
        }
    }
}
