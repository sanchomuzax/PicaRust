//! A Picasa képhez tartozó, 16 bites `backuphash` képlete.
//!
//! A képlet a helyi idő OLE DATE alakjának négy 16 bites szavát XOR-olja.
//! Az idő másodperc pontosságú: a másodperc alatti
//! rész nem számít.

/// A helyi dátum és idő `backuphash` értéke, ahogy a Picasa számolja.
///
/// Az OLE DATE napja 1899-12-30-tól számol, a nap törtrésze az idő.
pub fn backuphash_helyi_idobol(
    ev: u32,
    ho: u32,
    nap: u32,
    ora: u32,
    perc: u32,
    masodperc: u32,
) -> u16 {
    let ole_napok = napok_szama(ev, ho, nap) + 25_569;
    let ido_mp = u64::from(ora) * 3_600 + u64::from(perc) * 60 + u64::from(masodperc);
    let ole_datum = ole_napok as f64 + ido_mp as f64 / 86_400.0;
    ole_datum
        .to_le_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .fold(0_u16, |hash, szo| hash ^ u16::from_le_bytes(*szo))
}

/// Napok száma 1970-01-01 óta, a polgári naptár szerint.
fn napok_szama(ev: u32, ho: u32, nap: u32) -> i64 {
    let ev = i64::from(ev) - if ho <= 2 { 1 } else { 0 };
    let era = if ev >= 0 { ev } else { ev - 399 } / 400;
    let ev_ciklusban = ev - era * 400;
    let honap = i64::from(ho);
    let honap_ciklusban = if ho > 2 { honap - 3 } else { honap + 9 };
    let ev_napja = (153 * honap_ciklusban + 2) / 5 + i64::from(nap) - 1;
    let era_napja = ev_ciklusban * 365 + ev_ciklusban / 4 - ev_ciklusban / 100 + ev_napja;
    era * 146_097 + era_napja - 719_468
}

#[cfg(test)]
mod tesztek {
    use super::backuphash_helyi_idobol;
    use crate::IniDocument;

    #[test]
    fn a_backuphash_a_helyi_ole_date_negy_szavanak_xorja() {
        // A PicasaPy próbáinak mérési pontjai, köztük a szökőnap és az OLE
        // DATE első napja.
        assert_eq!(backuphash_helyi_idobol(1899, 12, 30, 0, 0, 0), 0);
        assert_eq!(backuphash_helyi_idobol(1899, 12, 30, 12, 0, 0), 16_352);
        assert_eq!(backuphash_helyi_idobol(2024, 2, 29, 12, 34, 56), 63_496);
        assert_eq!(backuphash_helyi_idobol(2026, 10, 25, 12, 34, 56), 17_128);
        // hétköznapi időpontban is lehet nulla
        assert_eq!(backuphash_helyi_idobol(2026, 12, 30, 19, 17, 33), 0);
    }

    #[test]
    fn a_backuphash_az_ini_szakaszban_megoriz_minden_mas_kulcsot() -> Result<(), String> {
        let dokumentum = IniDocument::parse(
            b"[A.JPG]\r\ncaption=felirat\r\nbackuphash=12\r\nuntouched=keep\r\n",
        )
        .map_err(|hiba| hiba.to_string())?;

        let ertek = backuphash_helyi_idobol(2024, 2, 29, 12, 34, 56).to_string();
        let friss = dokumentum
            .ertek_beallitva("a.jpg", "backuphash", &ertek)
            .map_err(|hiba| hiba.to_string())?;

        let szakasz = friss
            .section("A.JPG")
            .ok_or_else(|| "a szakasz eltűnt".to_owned())?;
        assert_eq!(
            szakasz.items().collect::<Vec<_>>(),
            vec![
                ("caption", "felirat"),
                ("backuphash", "63496"),
                ("untouched", "keep"),
            ]
        );
        Ok(())
    }
}
