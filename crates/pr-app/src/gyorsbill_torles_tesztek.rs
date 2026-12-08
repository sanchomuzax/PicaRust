//! A spec szerinti törlésbillentyűk és a `Shift+Delete` többletkötés határa (#320).

use super::tesztek::{nezo, parancs, projektlap, racs};
use super::{Allapot, Nezettipus, KOTESEK};

/// A #320 által azonosított többletkötés: a spec 3.3 táblájában nincs ilyen rekord, az 5.
/// szakasz csak `Delete` és `Ctrl+Delete` bejegyzést ad meg.
#[test]
fn a_shift_delete_nem_gyorsbillentyu_a_spec_szerint() {
    let album = Allapot {
        nezettipus: Nezettipus::Album,
        ..racs()
    };
    let emberek_album = Allapot {
        nezettipus: Nezettipus::EmberekAlbum,
        ..racs()
    };
    let szovegmezoben = Allapot {
        szovegmezo_fokuszban: true,
        ..racs()
    };
    for allapot in [
        racs(),
        album,
        emberek_album,
        nezo(),
        projektlap(),
        szovegmezoben,
    ] {
        assert_eq!(
            parancs("Shift+Delete", allapot),
            None,
            "spec 3.3 és 5: {allapot:?}"
        );
    }
    assert!(KOTESEK
        .iter()
        .all(|kotes| kotes.billentyu != "Shift+Delete"));
}
