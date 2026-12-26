//! Tiszta rendezés a mappalista soraihoz.

use crate::casefold::casefold;

/// A mappa rendezéséhez szükséges, indexfüggetlen adatok.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappaRendezesiSor {
    /// A mappa megjelenített neve.
    pub nev: String,
    /// A mappa teljes útvonala.
    pub ut: String,
    /// A `[Picasa]` `P2category` vagy régi `category` mezője.
    pub kategoria: Option<String>,
    /// A látható képek száma.
    pub kep_db: u64,
    /// A mappa dátuma, ha van.
    pub datum: Option<String>,
    /// A képek összmérete bájtban.
    pub osszmeret: u64,
    /// A legutóbbi képmódosítás nanomásodpercben, az Unix-korszakhoz képest.
    pub utolso_valtozas: i128,
}

/// A sorok rendezése PicasaPy sorrendben.
///
/// A módok: `date`, `changed`, `size` és `name`. Az ismeretlen mód a
/// PicasaPy szabálya szerint dátum szerint rendez. Azonos rendezőkulcs esetén
/// a bemeneti sorrend megmarad.
pub fn rendezett_mappa_sorok(
    sorok: &[MappaRendezesiSor],
    mod_nev: &str,
    forditva: bool,
) -> Vec<MappaRendezesiSor> {
    let csokkeno = mod_nev != "name";
    let megforditott_kulcs = csokkeno != forditva;
    let mut rendezett = sorok.to_vec();
    rendezett.sort_by(|bal, jobb| {
        let sorrend = match mod_nev {
            "name" => casefold(&bal.nev).cmp(&casefold(&jobb.nev)),
            "size" => bal.osszmeret.cmp(&jobb.osszmeret),
            "changed" => bal.utolso_valtozas.cmp(&jobb.utolso_valtozas),
            _ => datum_kulcs(bal).cmp(&datum_kulcs(jobb)),
        };
        if megforditott_kulcs {
            sorrend.reverse()
        } else {
            sorrend
        }
    });
    rendezett
}

fn datum_kulcs(sor: &MappaRendezesiSor) -> (bool, &str, &str) {
    (
        sor.datum.is_some(),
        sor.datum.as_deref().unwrap_or(""),
        &sor.ut,
    )
}
