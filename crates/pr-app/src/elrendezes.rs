//! A rács sorai: mappánként egy rögzített magasságú fejlécsor, utána a bélyegmérettől függő
//! képsorok. A sorok tényleges magasságával számolva a mappára ugrás pontos.

// Forrás: PicasaPy `LightboxFeed.qml:131-133`, a névleges cellaszélesség és -magasság.
const CELLA_KOZ: f32 = 18.0;
/// A PicasaPy `LightboxHeader` mért 131 px-es magassága és az utána álló 4 px-es hézag.
pub const FEJLEC_MAGASSAG: f32 = 135.0;
/// A PicasaPy `SearchGroupHeader` magassága aktív szöveges keresésnél.
pub const KERESESI_FEJLEC_MAGASSAG: f32 = 24.0;
/// A PicasaPy `LightboxFeed.spacing`: két mappacsoport közti térköz.
pub const CSOPORT_KOZ: f32 = 14.0;

pub fn cella_szelesseg(belyegmeret: f32) -> f32 {
    belyegmeret + CELLA_KOZ
}

pub fn sor_magassag(belyegmeret: f32) -> f32 {
    cella_szelesseg(belyegmeret)
}

/// A teljes rácsszélességen egyenletesen kiosztott cella szélessége.
#[cfg(test)]
pub fn cella_kiosztott_szelesseg(szelesseg: f32, belyegmeret: f32) -> f32 {
    let oszlop = oszlopok_merettel(szelesseg, belyegmeret);
    (szelesseg / oszlop as f32).floor()
}

/// Egy mappa képei a közös képlistában.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tartomany {
    pub elso: usize,
    pub db: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SorTipus {
    Fejlec { mappa: usize },
    Kepek { elso: usize, db: usize },
}

/// A lista adott sora a fejléc- vagy képsor magasságát kapja.
#[cfg(test)]
pub fn sor_magassag_tipus(sor: &SorTipus, kepsor_magassag: f32) -> f32 {
    sor_magassag_tipus_fejleccel(sor, kepsor_magassag, FEJLEC_MAGASSAG)
}

pub fn sor_magassag_tipus_fejleccel(
    sor: &SorTipus,
    kepsor_magassag: f32,
    fejlec_magassag: f32,
) -> f32 {
    match sor {
        SorTipus::Fejlec { .. } => fejlec_magassag,
        SorTipus::Kepek { .. } => kepsor_magassag,
    }
}

/// Igaz, ha a sor után a következő mappa fejléce jön: a csoportköz a felső csoport alja.
pub fn koz_utana(sorok: &[SorTipus], index: usize) -> bool {
    matches!(sorok.get(index + 1), Some(SorTipus::Fejlec { .. }))
}

/// A csoportok közti térköz az adott fejléc mellett: a kompakt keresési fejlécnél a PicasaPy
/// csoportlistája térköz nélküli (`MainLibraryCanvas.qml` `groupedSearchResults`, `spacing: 0`).
pub fn csoport_koz(fejlec_magassag: f32) -> f32 {
    if fejlec_magassag < FEJLEC_MAGASSAG {
        0.0
    } else {
        CSOPORT_KOZ
    }
}

/// A sor teljes magassága a listában, a csoportközzel együtt.
fn sor_magassag_helyen(
    sorok: &[SorTipus],
    index: usize,
    kepsor_magassag: f32,
    fejlec_magassag: f32,
) -> f32 {
    let koz = if koz_utana(sorok, index) {
        csoport_koz(fejlec_magassag)
    } else {
        0.0
    };
    sorok.get(index).map_or(0.0, |sor| {
        sor_magassag_tipus_fejleccel(sor, kepsor_magassag, fejlec_magassag) + koz
    })
}

/// A lista sorának függőleges kezdőpontja a lista tetejétől mérve.
#[cfg(test)]
pub fn sor_teteje(sorok: &[SorTipus], keresett: usize, kepsor_magassag: f32) -> f32 {
    sor_teteje_fejleccel(sorok, keresett, kepsor_magassag, FEJLEC_MAGASSAG)
}

pub fn sor_teteje_fejleccel(
    sorok: &[SorTipus],
    keresett: usize,
    kepsor_magassag: f32,
    fejlec_magassag: f32,
) -> f32 {
    (0..keresett.min(sorok.len()))
        .map(|index| sor_magassag_helyen(sorok, index, kepsor_magassag, fejlec_magassag))
        .sum()
}

/// A görgetősáv album-ugrásának célsora (PicasaPy `LightboxFeed.ugrasAlbumra`): lefelé a
/// következő mappa fejléce, felfelé előbb a mostani mappa teteje, és csak onnan az előző.
#[cfg(test)]
pub fn album_ugras_sora(
    sorok: &[SorTipus],
    gorgetes: f32,
    kepsor_magassag: f32,
    lefele: bool,
) -> Option<usize> {
    album_ugras_sora_fejleccel(sorok, gorgetes, kepsor_magassag, FEJLEC_MAGASSAG, lefele)
}

pub fn album_ugras_sora_fejleccel(
    sorok: &[SorTipus],
    gorgetes: f32,
    kepsor_magassag: f32,
    fejlec_magassag: f32,
    lefele: bool,
) -> Option<usize> {
    let felso = elso_lathato_sor_fejleccel(gorgetes, sorok, kepsor_magassag, fejlec_magassag);
    let fejlec = |index: &usize| matches!(sorok.get(*index), Some(SorTipus::Fejlec { .. }));
    let most = (0..=felso).rev().find(fejlec)?;
    if lefele {
        return (most + 1..sorok.len()).find(fejlec).or(Some(most));
    }
    let tetejen = (sor_teteje_fejleccel(sorok, most, kepsor_magassag, fejlec_magassag) + gorgetes)
        .abs()
        <= 1.0;
    if tetejen {
        (0..most).rev().find(fejlec).or(Some(most))
    } else {
        Some(most)
    }
}

/// A rácsot a sor tetejéhez görgeti, a lista végén a látható magassággal visszafogva.
#[cfg(test)]
pub fn gorgetes_sorhoz(
    sorok: &[SorTipus],
    keresett: usize,
    lathato: f32,
    kepsor_magassag: f32,
) -> f32 {
    gorgetes_sorhoz_fejleccel(sorok, keresett, lathato, kepsor_magassag, FEJLEC_MAGASSAG)
}

pub fn gorgetes_sorhoz_fejleccel(
    sorok: &[SorTipus],
    keresett: usize,
    lathato: f32,
    kepsor_magassag: f32,
    fejlec_magassag: f32,
) -> f32 {
    if sorok
        .iter()
        .all(|sor| matches!(sor, SorTipus::Kepek { .. }))
    {
        return gorgetes_sorhoz_magassag(keresett, sorok.len(), lathato, kepsor_magassag);
    }
    let teljes = sor_teteje_fejleccel(sorok, sorok.len(), kepsor_magassag, fejlec_magassag);
    let legtobb = (teljes - lathato).max(0.0);
    -sor_teteje_fejleccel(sorok, keresett, kepsor_magassag, fejlec_magassag).min(legtobb)
}

/// A görgetésnél látható első sort adja vissza.
pub fn elso_lathato_sor_fejleccel(
    gorgetes: f32,
    sorok: &[SorTipus],
    kepsor_magassag: f32,
    fejlec_magassag: f32,
) -> usize {
    if sorok
        .iter()
        .all(|sor| matches!(sor, SorTipus::Kepek { .. }))
    {
        return felso_sor_magassag(gorgetes, kepsor_magassag).min(sorok.len().saturating_sub(1));
    }
    let felso = (-gorgetes).max(0.0);
    let mut teteje = 0.0;
    for index in 0..sorok.len() {
        teteje += sor_magassag_helyen(sorok, index, kepsor_magassag, fejlec_magassag);
        if teteje > felso {
            return index;
        }
    }
    sorok.len().saturating_sub(1)
}

pub fn oszlopok_merettel(szelesseg: f32, belyegmeret: f32) -> usize {
    ((szelesseg / cella_szelesseg(belyegmeret)).floor().max(1.0)) as usize
}

pub fn sorok(mappak: &[Tartomany], oszlop: usize) -> Vec<SorTipus> {
    let oszlop = oszlop.max(1);
    let mut ki = Vec::new();
    for (mappa, t) in mappak.iter().enumerate() {
        ki.push(SorTipus::Fejlec { mappa });
        for eltolas in (0..t.db).step_by(oszlop) {
            ki.push(SorTipus::Kepek {
                elso: t.elso + eltolas,
                db: oszlop.min(t.db - eltolas),
            });
        }
    }
    ki
}

pub fn mappa_sora(sorok: &[SorTipus], keresett: usize) -> Option<usize> {
    sorok
        .iter()
        .position(|s| matches!(s, SorTipus::Fejlec { mappa } if *mappa == keresett))
}

/// Az utolsó látszó mappa: szűrés közben a találat nélküli mappának nincs fejlécsora.
pub fn utolso_mappa(sorok: &[SorTipus]) -> Option<usize> {
    sorok.iter().rev().find_map(|sor| match sor {
        SorTipus::Fejlec { mappa } => Some(*mappa),
        SorTipus::Kepek { .. } => None,
    })
}

pub fn foto_sora(sorok: &[SorTipus], foto: usize) -> Option<usize> {
    sorok.iter().position(|s| match s {
        SorTipus::Kepek { elso, db } => foto >= *elso && foto < *elso + *db,
        SorTipus::Fejlec { .. } => false,
    })
}

/// A ListView `viewport-y` értéke, amellyel a `sor` kerül felülre (a lista végén visszafogva).
pub fn gorgetes_sorhoz_magassag(sor: usize, sor_db: usize, lathato: f32, magassag: f32) -> f32 {
    let legtobb = (sor_db as f32 * magassag - lathato).max(0.0);
    -((sor as f32 * magassag).min(legtobb))
}

pub fn felso_sor_magassag(viewport_y: f32, magassag: f32) -> usize {
    ((-viewport_y).max(0.0) / magassag).floor() as usize
}

/// Átrendezéskor (más oszlopszám) ugyanaz a tartalom maradjon felül.
pub fn horgony(regi: &[SorTipus], uj: &[SorTipus], felso: usize) -> usize {
    let cel = match regi.get(felso) {
        Some(SorTipus::Fejlec { mappa }) => mappa_sora(uj, *mappa),
        Some(SorTipus::Kepek { elso, .. }) => foto_sora(uj, *elso),
        None => None,
    };
    cel.unwrap_or(0)
}

#[cfg(test)]
mod tesztek {
    use super::*;

    const KET_MAPPA: [Tartomany; 2] = [Tartomany { elso: 0, db: 5 }, Tartomany { elso: 5, db: 2 }];

    #[test]
    fn a_sorok_fejlecbol_es_csonka_utolso_sorbol_allnak() {
        let s = sorok(&KET_MAPPA, 4);
        assert_eq!(
            s,
            vec![
                SorTipus::Fejlec { mappa: 0 },
                SorTipus::Kepek { elso: 0, db: 4 },
                SorTipus::Kepek { elso: 4, db: 1 },
                SorTipus::Fejlec { mappa: 1 },
                SorTipus::Kepek { elso: 5, db: 2 },
            ]
        );
        assert_eq!(mappa_sora(&s, 1), Some(3));
        assert_eq!(foto_sora(&s, 4), Some(2));
        assert_eq!(foto_sora(&s, 7), None);
        assert_eq!(utolso_mappa(&s), Some(1));
        assert_eq!(utolso_mappa(&[]), None);
    }

    #[test]
    fn oszlopszam_a_szelessegbol() {
        assert_eq!(oszlopok_merettel(794.0, 142.0), 4);
        assert_eq!(oszlopok_merettel(0.0, 142.0), 1);
        assert_eq!(oszlopok_merettel(1000.0, 142.0), 6);
    }

    #[test]
    fn a_fejlec_rogzitett_es_a_cella_a_teljes_szelesseget_kitolti() {
        let sorok = [
            SorTipus::Fejlec { mappa: 0 },
            SorTipus::Kepek { elso: 0, db: 4 },
            SorTipus::Fejlec { mappa: 1 },
            SorTipus::Kepek { elso: 4, db: 4 },
        ];

        assert_eq!(oszlopok_merettel(722.0, 144.0), 4);
        assert_eq!(cella_kiosztott_szelesseg(722.0, 144.0), 180.0);
        // PicasaPy: 131 px fejléc és 4 px hézag, a csoportok közt 14 px
        assert_eq!(sor_magassag_tipus(&sorok[0], 162.0), 135.0);
        assert_eq!(sor_magassag_tipus(&sorok[0], 178.0), 135.0);
        assert_eq!(sor_teteje(&sorok, 1, 162.0), 135.0);
        assert_eq!(sor_teteje(&sorok, 2, 162.0), 311.0);
        assert_eq!(sor_teteje(&sorok, 2, 178.0), 327.0);
        assert_eq!(sor_teteje(&sorok, 4, 178.0), 640.0);
        assert!(koz_utana(&sorok, 1));
        assert!(!koz_utana(&sorok, 0));
        assert!(!koz_utana(&sorok, 3));
    }

    #[test]
    fn az_album_ugras_a_picasapy_szerint_lep_mappat() {
        let s = sorok(&KET_MAPPA, 4);
        // sorok: fejléc, 2 képsor, fejléc (a 3. sor), képsor
        let masodik = -sor_teteje(&s, 3, 178.0);
        assert_eq!(album_ugras_sora(&s, 0.0, 178.0, true), Some(3));
        assert_eq!(album_ugras_sora(&s, masodik, 178.0, true), Some(3));
        // felfelé: a mappa közepéről a saját tetejére, a tetejéről az előzőre
        assert_eq!(album_ugras_sora(&s, masodik - 20.0, 178.0, false), Some(3));
        assert_eq!(album_ugras_sora(&s, masodik, 178.0, false), Some(0));
        assert_eq!(album_ugras_sora(&s, 0.0, 178.0, false), Some(0));
        assert_eq!(album_ugras_sora(&[], 0.0, 178.0, true), None);
    }

    #[test]
    fn a_belyegmeret_szerint_valtozik_az_oszlop_es_a_gorgetes() {
        assert_eq!(cella_szelesseg(144.0), 162.0);
        assert_eq!(oszlopok_merettel(770.0, 72.0), 8);
        assert_eq!(oszlopok_merettel(770.0, 256.0), 2);
        assert_eq!(sor_magassag(256.0), 274.0);
        assert_eq!(gorgetes_sorhoz_magassag(2, 10, 640.0, 274.0), -548.0);
        assert_eq!(felso_sor_magassag(-550.0, 274.0), 2);
    }

    #[test]
    fn a_gorgetes_a_lista_vegen_megall() {
        assert_eq!(gorgetes_sorhoz_magassag(1, 10, 640.0, 160.0), -160.0);
        assert_eq!(gorgetes_sorhoz_magassag(9, 10, 640.0, 160.0), -960.0);
        assert_eq!(gorgetes_sorhoz_magassag(1, 2, 640.0, 160.0), 0.0);
        assert_eq!(felso_sor_magassag(-330.0, 160.0), 2);
        assert_eq!(felso_sor_magassag(5.0, 160.0), 0);
    }

    #[test]
    fn atrendezeskor_a_tartalom_marad_felul() {
        let regi = sorok(&KET_MAPPA, 4);
        let uj = sorok(&KET_MAPPA, 2);
        // a régi 2. sor a 4. képpel kezdődik, az újban az a 3. sorban van
        assert_eq!(horgony(&regi, &uj, 2), 3);
        assert_eq!(horgony(&regi, &uj, 3), 4);
    }
}
