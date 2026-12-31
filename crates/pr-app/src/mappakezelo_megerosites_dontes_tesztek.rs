//! Az egyszeri keresés döntéseinek próbái (#1213, #1116).

use super::*;

/// Az egyszeri keresés nem utasít el némán: üres és nem mappa jelzést kap, a már
/// figyelt gyökér néma kihagyás, a létező mappa elfogadva.
#[test]
fn az_egyszeri_kereses_dontesei_1213() {
    let teny = |mar_figyelt, mappa| MappaTeny {
        mar_figyelt,
        mappa,
        ..MappaTeny::default()
    };
    let dont = |ut, t| beadas_dontes(Kerelem::EgyszeriKereses, ut, t);
    assert_eq!(
        dont("", teny(false, false)),
        Dontes::Elutasit(Elutasitas::uj("", ElutasitasOk::NemVeheto))
    );
    assert_eq!(
        dont("/nincs", teny(false, false)),
        Dontes::Elutasit(Elutasitas::uj("/nincs", ElutasitasOk::NemMappa))
    );
    assert_eq!(dont("/kepek", teny(true, true)), Dontes::Kihagy);
    assert_eq!(dont("/kulso", teny(false, true)), Dontes::Elfogad);
}
