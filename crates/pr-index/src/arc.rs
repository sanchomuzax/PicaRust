//! Az arctáblák a PicasaPy indexének mintájára (#442): a szerkezet, az ellenőrzése, és a sorok
//! megőrzése a frissítésen át.
//!
//! A PicasaPy a képsort helyben frissíti, a PicaRust viszont frissítéskor minden képsort törölve ír
//! újra, ami a `face.photo_id` kaszkádján az arcokat is vinné. Ezért az arcok a kép útvonala szerint
//! félreállnak, és a megmaradó képekhez visszakerülnek.

use rusqlite::{Connection, Transaction};

use crate::{lekerdezesi_hiba, Hiba};

/// A `face_group` és a `face` tábla a PicasaPy végleges oszloprendjével, az indexeivel.
pub(crate) const ARC_TABLAK: &str = "
CREATE TABLE IF NOT EXISTS face_group (
    id INTEGER PRIMARY KEY,
    centroid BLOB NOT NULL,
    face_count INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS face (
    id INTEGER PRIMARY KEY,
    photo_id INTEGER NOT NULL REFERENCES kepek(id) ON DELETE CASCADE,
    rect_left REAL NOT NULL,
    rect_top REAL NOT NULL,
    rect_right REAL NOT NULL,
    rect_bottom REAL NOT NULL,
    det_conf REAL NOT NULL,
    right_eye_x REAL NOT NULL,
    right_eye_y REAL NOT NULL,
    left_eye_x REAL NOT NULL,
    left_eye_y REAL NOT NULL,
    nose_x REAL NOT NULL,
    nose_y REAL NOT NULL,
    mouth_right_x REAL NOT NULL,
    mouth_right_y REAL NOT NULL,
    mouth_left_x REAL NOT NULL,
    mouth_left_y REAL NOT NULL,
    state TEXT NOT NULL DEFAULT 'unnamed',
    embedding BLOB,
    group_id INTEGER REFERENCES face_group(id),
    person_name TEXT,
    suggested_name TEXT,
    source TEXT NOT NULL DEFAULT 'detector'
);
CREATE INDEX IF NOT EXISTS idx_face_photo ON face(photo_id);
CREATE INDEX IF NOT EXISTS idx_face_state ON face(state);
CREATE INDEX IF NOT EXISTS idx_face_group ON face(group_id);
CREATE INDEX IF NOT EXISTS idx_face_person ON face(person_name);
CREATE INDEX IF NOT EXISTS idx_face_source_photo ON face(source, photo_id);
";

/// Az arctáblák oszlopai, idegen kulcsai és saját indexei soronként.
const SZERKEZET: &str = "
SELECT 'oszlop|' || m.name || '|' || p.cid || '|' || p.name || '|' || p.type || '|'
    || p.\"notnull\" || '|' || COALESCE(p.dflt_value, '') || '|' || p.pk
FROM sqlite_master AS m, pragma_table_info(m.name) AS p
WHERE m.type = 'table' AND m.name IN ('face', 'face_group')
UNION ALL
SELECT 'kulcs|' || m.name || '|' || f.\"from\" || '|' || f.\"table\" || '|' || f.on_delete
FROM sqlite_master AS m, pragma_foreign_key_list(m.name) AS f
WHERE m.type = 'table' AND m.name IN ('face', 'face_group')
UNION ALL
SELECT 'index|' || sql FROM sqlite_master
WHERE type = 'index' AND tbl_name IN ('face', 'face_group') AND sql IS NOT NULL
ORDER BY 1";

fn szerkezet(kapcsolat: &Connection) -> Result<Vec<String>, rusqlite::Error> {
    let mut lekerdezes = kapcsolat.prepare(SZERKEZET)?;
    let sorok = lekerdezes.query_map([], |sor| sor.get::<_, String>(0))?;
    sorok.collect()
}

/// Egyeznek-e az arctáblák azzal, amit az `ARC_TABLAK` egy üres adatbázisban létrehoz.
pub(crate) fn sema_ervenyes(kapcsolat: &Connection) -> Result<bool, rusqlite::Error> {
    let minta = Connection::open_in_memory()?;
    minta.execute_batch(ARC_TABLAK)?;
    Ok(szerkezet(kapcsolat)? == szerkezet(&minta)?)
}

/// Az arcok és a képeik útvonalának félretétele a képsorok törlése előtt.
pub(crate) fn felretesz(tx: &Transaction<'_>) -> Result<(), Hiba> {
    tx.execute_batch(
        "CREATE TEMP TABLE arc_felreteve AS SELECT * FROM face;
         CREATE TEMP TABLE arc_utak AS
             SELECT id, ut FROM kepek WHERE id IN (SELECT photo_id FROM face);",
    )
    .map_err(lekerdezesi_hiba)
}

/// A félretett arcok visszaírása az újraírt képsorokhoz; az eltűnt kép arcai nem térnek vissza.
pub(crate) fn visszair(tx: &Transaction<'_>) -> Result<(), Hiba> {
    tx.execute_batch(
        "UPDATE arc_felreteve SET photo_id = (
             SELECT k.id FROM arc_utak AS u JOIN kepek AS k ON k.ut = u.ut
             WHERE u.id = arc_felreteve.photo_id
         );
         INSERT INTO face SELECT * FROM arc_felreteve WHERE photo_id IS NOT NULL;
         DROP TABLE arc_felreteve;
         DROP TABLE arc_utak;",
    )
    .map_err(lekerdezesi_hiba)
}
