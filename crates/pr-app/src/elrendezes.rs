//! A rács sorai: mappánként egy fejlécsor, utána a képsorok. Minden sor egyforma magas, ezért a
//! mappára ugrás helye pontosan kiszámolható.

const MARGO: f32 = 8.0;
// Forrás: PicasaPy `LightboxFeed.qml:131-133`, a névleges cellaszélesség és -magasság.
const CELLA_KOZ: f32 = 18.0;

pub fn cella_szelesseg(belyegmeret: f32) -> f32 {
    belyegmeret + CELLA_KOZ
}

pub fn sor_magassag(belyegmeret: f32) -> f32 {
    cella_szelesseg(belyegmeret)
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

pub fn oszlopok_merettel(szelesseg: f32, belyegmeret: f32) -> usize {
    (((szelesseg - MARGO) / cella_szelesseg(belyegmeret))
        .floor()
        .max(1.0)) as usize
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
