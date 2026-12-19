use super::*;

#[test]
fn a_kijelolt_sor_megmarad_ha_az_utvonal_tobbszor_all_az_oldalsavban() {
    let mut modell = OldalsavModell::uj(
        &TaroltBeallitas {
            fa_nezet: Some("true"),
            egyszerusitett: Some("true"),
            ..TaroltBeallitas::default()
        },
        RendszerMappak::default(),
        vec!["/watched".to_owned()],
    );
    modell.fa_rendszermappak = vec!["/watched/Photos".to_owned()];
    modell.fa_bemenet = vec![
        MappaBemenet {
            path: "/watched".to_owned(),
            count: 1,
        },
        MappaBemenet {
            path: "/watched/Photos".to_owned(),
            count: 1,
        },
    ];
    modell.reveal_path_belso("/watched/Photos");
    modell.ujraepit();

    let azonos_utvonal = modell
        .utolso_sorok
        .iter()
        .enumerate()
        .filter(|(_, sor)| sor.fajta == "folder" && sor.ut == "/watched/Photos")
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    assert_eq!(azonos_utvonal.len(), 2);
    assert!(
        modell.utolso_sorok[azonos_utvonal[0]].melyseg
            > modell.utolso_sorok[azonos_utvonal[1]].melyseg
    );
    let valasztott = azonos_utvonal[0];
    assert_eq!(
        modell.sor_kattintas(valasztott).as_deref(),
        Some("/watched/Photos")
    );

    modell.kijelol_utat("/watched/Photos");

    assert_eq!(modell.aktiv_sor_index(), valasztott as i32);
}
