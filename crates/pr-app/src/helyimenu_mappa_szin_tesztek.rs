//! A mappa helyi menüjének almenüje a főmenüsor kiemelőszínét kapja (#490), nem a kép menüjének
//! rendszerszínét.

use slint::{ComponentHandle, Model};

use super::{Helyi, MAGAS, SZELES};
use crate::MenuAllapot;

#[test]
fn a_mappa_almenuje_a_fomenusor_kijelolesi_szinere_marad() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    for magassag in [MAGAS as u32 - 5, MAGAS as u32, MAGAS as u32 + 5] {
        helyi
            .proba
            .ablak
            .set_size(slint::PhysicalSize::new(SZELES as u32, magassag));
        let allapot = helyi.proba.app.global::<MenuAllapot>();
        allapot.invoke_zarj();
        helyi.proba.rajz();
        let sorok = helyi.menut_nyit(helyi.mappasor_kozepe(1))?;
        let nyito = sorok
            .iter()
            .find(|sor| sor.felirat == "Áthelyezés gyűjteménybe")
            .ok_or("nincs Áthelyezés gyűjteménybe sor")?;
        helyi.proba.sorra_kattint(nyito);

        let panel = allapot.get_al1();
        assert!(panel >= 0, "nem nyílt ki a mappa almenüje");
        let almenusorok = helyi.proba.panel_sorai(panel);
        let elso = almenusorok.first().ok_or("üres a mappa almenüje")?;

        let elso_tetel = allapot
            .get_panelek()
            .row_data(usize::try_from(panel).map_err(|hiba| hiba.to_string())?)
            .and_then(|menu| menu.tetelek.row_data(0))
            .ok_or("üres a mappa-almenü modellje")?;
        assert!(
            !elso_tetel.tiltott,
            "az Exportált képek célpont kattintható"
        );

        helyi.proba.mutat(elso.x + 3.0, elso.y + 3.0);
        let puffer = helyi.proba.rajz();
        let szin = [0x83, 0xa7, 0xbd];

        // A PicasaPy mappa menüje az ablak palettáján rajzolódik. Csak a szöveg nélküli
        // háttérsávot mérjük, hogy a gépenként eltérő betűrajz ne befolyásolja a próbát.
        for y in 1..5 {
            for x in 1..5 {
                let pixel = puffer[(elso.y as usize + y) * SZELES + elso.x as usize + x];
                assert_eq!(
                    [pixel.r, pixel.g, pixel.b],
                    szin,
                    "a mappa almenü kiemelőszíne eltér a főmenüsorétól; magasság={magassag}, sor={elso:?}"
                );
            }
        }
    }
    Ok(())
}
