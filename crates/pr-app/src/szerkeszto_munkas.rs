//! A szerkesztő kép-renderelő és INI-író háttérszála (#546).

use crate::munkasok::{Eredmeny, Foto};
use pr_thumbs::belyegkep::Pixelek;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;

struct RenderMunka {
    id: usize,
    verzio: u64,
    eredeti: Arc<image::RgbImage>,
    lanc: String,
    crop: Option<String>,
}

struct MentesMunka {
    id: usize,
    foto: PathBuf,
    lanc: String,
    crop: Option<String>,
}

/// A mozgó csúszka renderelési kérései egy háttérszálon, mentések külön sorban futnak.
#[derive(Clone)]
pub(crate) struct SzerkesztoMunkas {
    render: Sender<RenderMunka>,
    mentes: Sender<MentesMunka>,
}

impl SzerkesztoMunkas {
    pub(crate) fn indit(eredmeny_ki: Sender<Eredmeny>) -> Self {
        let (render_ki, render_be) = mpsc::channel::<RenderMunka>();
        let (mentes_ki, mentes_be) = mpsc::channel::<MentesMunka>();
        let render_eredmeny = eredmeny_ki.clone();
        std::thread::spawn(move || {
            crate::prioritas::sajat_szal(crate::prioritas::HATTER);
            while let Ok(mut munka) = render_be.recv() {
                while let Ok(uj) = render_be.try_recv() {
                    munka = uj;
                }
                let kep = crate::szerkeszto::render_vagassal(
                    &munka.eredeti,
                    &munka.lanc,
                    munka.crop.as_deref(),
                )
                .map(Pixelek::from);
                if render_eredmeny
                    .send(Eredmeny::SzerkesztoKep {
                        id: munka.id,
                        verzio: munka.verzio,
                        kep,
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        std::thread::spawn(move || {
            crate::prioritas::sajat_szal(crate::prioritas::HATTER);
            while let Ok(munka) = mentes_be.recv() {
                let ini = munka.foto.parent().map(|mappa| mappa.join(".picasa.ini"));
                let szakasz = munka
                    .foto
                    .file_name()
                    .map(|nev| nev.to_string_lossy().into_owned());
                let eredmeny = match (ini, szakasz) {
                    (Some(ini), Some(szakasz)) => crate::szerkeszto::filters_mentese(
                        &ini,
                        &szakasz,
                        &munka.lanc,
                        munka.crop.as_deref(),
                    )
                    .map_err(|hiba| hiba.to_string()),
                    _ => Err("a kép elérési útjából nem állítható elő az ini-szakasz".to_owned()),
                };
                let ini = munka.foto.parent().map_or_else(
                    || PathBuf::from(".picasa.ini"),
                    |mappa| mappa.join(".picasa.ini"),
                );
                if eredmeny_ki
                    .send(Eredmeny::SzerkesztoMentes {
                        id: munka.id,
                        ini,
                        eredmeny,
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self {
            render: render_ki,
            mentes: mentes_ki,
        }
    }

    pub(crate) fn render(
        &self,
        id: usize,
        verzio: u64,
        eredeti: Arc<image::RgbImage>,
        lanc: String,
        crop: Option<String>,
    ) {
        let _ = self.render.send(RenderMunka {
            id,
            verzio,
            eredeti,
            lanc,
            crop,
        });
    }

    pub(crate) fn mentes(&self, id: usize, foto: &Foto, lanc: String, crop: Option<String>) {
        let _ = self.mentes.send(MentesMunka {
            id,
            foto: foto.ut.clone(),
            lanc,
            crop,
        });
    }
}
