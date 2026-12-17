//! A Finomhangolás fül felületi bekötése (#551): a pipetta kattintása és a mintaválasz fogadása.
//! A `nezo_felulet` gyermekmodulja. A csúszkák és a pálcák eseményei a szerkesztő közös
//! eseménykezelőjén mennek át; a lemezt és a képet itt sem a felület szála számolja.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use slint::ComponentHandle;

use crate::racsmodell::Allapot;
use crate::szerkeszto::Szerkeszto;
use crate::szerkeszto_munkas::{MintaKeres, SzerkesztoMunkas};
use crate::{AppWindow, FinomAllapot};

/// A háttérszál mintaválasza, a kéréskori azonosítókkal.
pub(crate) struct MintaValasz {
    pub(crate) id: usize,
    pub(crate) foto: PathBuf,
    pub(crate) alap: String,
    pub(crate) minta: Option<[u8; 3]>,
}

/// A pipetta kattintása a nagy képre: háttérszálon mintát vesz a látogatás ELŐTTI lánc képéből.
/// Ugyanaz a kettős ellenőrzés védi, mint a szerkesztő többi eseményét: a sorszám és a fotó
/// útvonala is egyeznie kell.
pub(super) fn bekot_pipettat(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    szerkeszto: &Rc<RefCell<Szerkeszto>>,
    munkas: Option<SzerkesztoMunkas>,
) {
    let (allapot, szerkeszto) = (Rc::clone(allapot), Rc::clone(szerkeszto));
    app.global::<FinomAllapot>().on_minta(move |nx, ny| {
        let Some(munkas) = munkas.as_ref() else {
            return;
        };
        let Some(id) = allapot.borrow().nezett else {
            return;
        };
        let Some(foto) = allapot.borrow().fotok.get(id).cloned() else {
            return;
        };
        let szerkeszto = szerkeszto.borrow();
        if szerkeszto.kep_id() != Some(id) || szerkeszto.foto_ut() != Some(foto.ut.as_path()) {
            return;
        }
        let Some(eredeti) = szerkeszto.elonezet() else {
            return;
        };
        munkas.minta(MintaKeres {
            id,
            foto: foto.ut,
            alap: szerkeszto.finom_minta_alap().to_owned(),
            eredeti,
            crop: szerkeszto.crop().map(str::to_owned),
            nx: f64::from(nx),
            ny: f64::from(ny),
        });
    });
}

/// A mintaválasz feldolgozása. Csak akkor kerül a láncba, ha a nézett kép sorszáma, a szerkesztő
/// képe, a fotó útvonala és a látogatás előtti lánc is ugyanaz, mint a kéréskor volt: egy késő
/// válasz sem írhat másik képre, vagy olyan lánc mögé, amelyből a minta nem készült.
pub(crate) fn minta_erkezett(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
    munkas: Option<&SzerkesztoMunkas>,
    valasz: MintaValasz,
) {
    let (Some(rgb), Some(munkas)) = (valasz.minta, munkas) else {
        return;
    };
    let foto = {
        let allapot = allapot.borrow();
        if allapot.nezett != Some(valasz.id) {
            return;
        }
        let Some(foto) = allapot.fotok.get(valasz.id).cloned() else {
            return;
        };
        foto
    };
    if foto.ut != valasz.foto {
        return;
    }
    let eredeti = {
        let mut szerkeszto = szerkeszto.borrow_mut();
        if szerkeszto.kep_id() != Some(valasz.id)
            || szerkeszto.foto_ut() != Some(foto.ut.as_path())
            || szerkeszto.finom_minta_alap() != valasz.alap.as_str()
        {
            return;
        }
        let Some(eredeti) = szerkeszto.elonezet() else {
            return;
        };
        if !szerkeszto.finom_semleges_beallitasa(rgb) {
            app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
            return;
        }
        eredeti
    };
    super::mentes_kuldese(app, allapot, szerkeszto, munkas, valasz.id, &foto, eredeti);
}
