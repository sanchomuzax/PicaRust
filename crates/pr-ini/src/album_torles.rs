//! Az album törlése egy `.picasa.ini`-ben (PicasaPy `without_album_everywhere`, #7208, #971).

use crate::iras::{dokumentum_ujraepit, szakaszok_gyujtese, SorElem};
use crate::{IniDocument, IniError, LineEnding};

/// Az albumdefiníció szakaszának előtagja.
const ALBUM_ELOTAG: &str = ".album:";

impl IniDocument {
    /// Az album törlése ebben a mappában: minden képszakaszból kikerül a tagság és a kézi hely,
    /// az album szakaszában csak a `token=` sor marad. A szakasz nélküli dokumentum nem kap újat.
    pub fn album_mindenhol_torolve(&self, token: &str) -> Result<Self, IniError> {
        let nevek: Vec<String> = self.sections().map(|s| s.name().to_owned()).collect();
        let mut dokumentum = self.clone();
        for nev in nevek {
            dokumentum = dokumentum.albumbol_kiveve(&nev, token)?;
        }
        dokumentum.szakasz_csak_tokennel(&format!("{ALBUM_ELOTAG}{token}"), token)
    }

    fn szakasz_csak_tokennel(&self, szakasz_neve: &str, token: &str) -> Result<Self, IniError> {
        let Some(index) = self.szakasz_indexe(szakasz_neve) else {
            return Ok(self.clone());
        };
        let bevezeto = self.bevezeto_sorok();
        let mut szakaszok = szakaszok_gyujtese(self);
        let szakasz = &mut szakaszok[index];
        if szakasz.fejlec_sorveg == LineEnding::None {
            szakasz.fejlec_sorveg = self.sorveg();
        }
        szakasz.sorok = vec![SorElem {
            szoveg: format!("token={token}"),
            sorveg: szakasz.fejlec_sorveg,
            kulcs: Some("token".to_owned()),
        }];
        dokumentum_ujraepit(self.encoding, self.bom, bevezeto, szakaszok)
    }
}

#[cfg(test)]
mod tesztek {
    use crate::IniDocument;

    fn torolve(bemenet: &str) -> Result<String, String> {
        let hiba = |hiba: crate::IniError| hiba.to_string();
        let dokumentum = IniDocument::parse(bemenet.as_bytes()).map_err(hiba)?;
        let uj = dokumentum.album_mindenhol_torolve("uj").map_err(hiba)?;
        String::from_utf8(uj.serialize().map_err(hiba)?).map_err(|hiba| hiba.to_string())
    }

    /// A várt kimenet a PicasaPy `without_album_everywhere` futásának eredménye ugyanerre.
    #[test]
    fn a_torles_a_tagsagokat_kiveszi_es_a_szakaszban_csak_a_tokent_hagyja() -> Result<(), String> {
        let bemenet = "[.album:uj]\r\ntoken=uj\r\nname=Nyar\r\ndate=2026-01-02\r\n\
                       [a.jpg]\r\nalbums=regi,uj\r\nalbumorder=uj:1.0,regi:2.0\r\nstar=yes\r\n\
                       [b.jpg]\r\nalbums=uj\r\n[c.jpg]\r\nalbums=regi\r\n\
                       [.album:regi]\r\ntoken=regi\r\nname=Regi\r\n";
        let vart = "[.album:uj]\r\ntoken=uj\r\n\
                    [a.jpg]\r\nalbums=regi\r\nalbumorder=regi:2.0\r\nstar=yes\r\n\
                    [c.jpg]\r\nalbums=regi\r\n[.album:regi]\r\ntoken=regi\r\nname=Regi\r\n";
        assert_eq!(torolve(bemenet)?, vart);
        Ok(())
    }

    /// A törlés után maradó, csak tokenes szakaszt az olvasó nem mutatja
    /// albumként, az érvényes album megmarad (PicasaPy #7208).
    #[test]
    fn a_csak_tokenes_szakaszt_az_olvaso_nem_adja_vissza() -> Result<(), String> {
        let hiba = |hiba: crate::IniError| hiba.to_string();
        let dokumentum = IniDocument::parse(
            "[.album:torolt]\ntoken=torolt\n[.album:ervenyes]\ntoken=ervenyes\nname=Érvényes album\n".as_bytes(),
        )
        .map_err(hiba)?;
        let tokenek: Vec<&str> = crate::mezok::albums(&dokumentum)
            .map(|album| album.token)
            .collect();
        assert_eq!(tokenek, ["ervenyes"]);
        Ok(())
    }

    #[test]
    fn album_szakasz_nelkul_csak_a_tagsagok_mennek() -> Result<(), String> {
        assert_eq!(
            torolve("[b.jpg]\nalbums=uj\nstar=yes\n")?,
            "[b.jpg]\nstar=yes\n"
        );
        Ok(())
    }
}
