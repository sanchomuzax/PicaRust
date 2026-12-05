//! A mappa kötetkulcsa ott, ahol a stabil `std` nem adja a kötet azonosítóját: Windowson (#316).
//!
//! A PicasaPy `_csatolasi_hataron_ul` függvénye a mappa és a szülője `st_dev` értékét
//! hasonlítja, ami Windowson a kötet sorozatszáma. Itt a kulcs a feloldott (a linkeket követő)
//! útvonal kötetgyökere: meghajtóbetű (`c:`), UNC megosztás (`\\szerver\megosztás`) vagy
//! kötetnév (`volume{...}`), kis- és nagybetű nélkül.
//!
//! Miben tér el a `st_dev`-től (Windowson nem mérve):
//!
//! - csatolási pont: a mappába csatolt kötet útvonala a befogadó meghajtó betűje alatt marad,
//!   ezért a kulcsa a szülőjéével azonos, és a határ nem ismerhető fel;
//! - `subst`: a helyettesítő betű ugyanannak a kötetnek második neve; ha a feloldás nem vezeti
//!   vissza a mögöttes meghajtóra, azonos köteten is eltér a kulcs, és az üres mappa megmarad;
//! - ugyanaz a megosztás két szervernéven (név, IP-cím) két kulcs.

use std::path::Path;

/// A mappa kötetkulcsa. Hiba, ha a mappa nem oldható fel, vagy a feloldott útvonalnak nincs
/// kötetgyökere.
pub(crate) fn kotetkulcs(mappa: &Path) -> std::io::Result<String> {
    let feloldott = std::fs::canonicalize(mappa)?;
    kotetgyoker(&feloldott.to_string_lossy())
        .ok_or_else(|| std::io::Error::other("az útvonalnak nincs kötetgyökere"))
}

/// A Windows-útvonal kötetgyökere kisbetűsítve; a `\\?\` előtagú alak ugyanazt adja, mint a
/// rövid. `None`, ha az útvonalban nincs kötet (relatív vagy meghajtó nélküli útvonal, megosztás
/// nélküli szervernév).
fn kotetgyoker(ut: &str) -> Option<String> {
    let ut = ut.replace('/', "\\");
    let megosztas_utja = ut.strip_prefix(r"\\?\UNC\").or_else(|| {
        ut.strip_prefix(r"\\")
            .filter(|maradek| !maradek.starts_with(r"?\"))
    });
    if let Some(maradek) = megosztas_utja {
        let mut reszek = maradek.split('\\');
        let szerver = reszek.next().filter(|resz| !resz.is_empty())?;
        let megosztas = reszek.next().filter(|resz| !resz.is_empty())?;
        return Some(format!(r"\\{szerver}\{megosztas}").to_lowercase());
    }
    let hosszu = ut.strip_prefix(r"\\?\");
    let elso = hosszu.unwrap_or(&ut).split('\\').next()?;
    match elso.as_bytes() {
        [betu, b':', ..] if betu.is_ascii_alphabetic() => {
            Some(format!("{}:", char::from(betu.to_ascii_lowercase())))
        }
        _ => (hosszu.is_some() && !elso.is_empty()).then(|| elso.to_lowercase()),
    }
}

#[cfg(test)]
#[path = "kotetkulcs_tesztek.rs"]
mod tesztek;
