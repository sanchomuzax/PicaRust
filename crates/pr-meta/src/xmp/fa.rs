//! Az elemzett XML-fa és a lekérdezései, a Python `ElementTree` megfelelő műveletei szerint.

/// Egy elem- vagy attribútumnév: névtér (az `Fa` URI-táblájának indexe) és helyi név.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Nev {
    pub(super) uri: Option<usize>,
    pub(super) helyi: String,
}

#[derive(Debug)]
pub(super) struct Elem {
    pub(super) nev: Nev,
    pub(super) attributumok: Vec<(Nev, String)>,
    /// Az első gyerekelem előtti szöveg; `None`, ha nincs szöveg (az `ElementTree` `.text` mezője).
    pub(super) szoveg: Option<String>,
    pub(super) gyerekek: Vec<usize>,
}

/// Az elemek tömbje (a gyökér a 0. elem) és a névtér-URI-k táblája.
#[derive(Debug, Default)]
pub(super) struct Fa {
    pub(super) elemek: Vec<Elem>,
    pub(super) uri_k: Vec<String>,
}

impl Fa {
    fn egyezik(&self, nev: &Nev, uri: &str, helyi: &str) -> bool {
        nev.helyi == helyi
            && nev
                .uri
                .and_then(|index| self.uri_k.get(index))
                .is_some_and(|ertek| ertek == uri)
    }

    /// Az elem és leszármazottai dokumentum-sorrendben (az `Element.iter(tag)` megfelelője).
    ///
    /// Minden bejárt elem levon egyet a `keret`-ből; ha elfogy, az eredmény `None` (a beágyazott
    /// listák ismétlődő bejárása így nem növekedhet korlátlanul).
    pub(super) fn bejar(
        &self,
        kezdo: usize,
        uri: &str,
        helyi: &str,
        keret: &mut usize,
    ) -> Option<Vec<usize>> {
        let mut talalatok = Vec::new();
        let mut verem = vec![kezdo];
        while let Some(index) = verem.pop() {
            *keret = keret.checked_sub(1)?;
            let Some(elem) = self.elemek.get(index) else {
                continue;
            };
            if self.egyezik(&elem.nev, uri, helyi) {
                talalatok.push(index);
            }
            verem.extend(elem.gyerekek.iter().rev());
        }
        Some(talalatok)
    }

    /// Az első közvetlen gyerek a névvel (az `Element.find(tag)` egyszerű alakja).
    pub(super) fn gyerek(&self, elem: usize, uri: &str, helyi: &str) -> Option<usize> {
        self.elemek
            .get(elem)?
            .gyerekek
            .iter()
            .copied()
            .find(|&gyerek| {
                self.elemek
                    .get(gyerek)
                    .is_some_and(|ertek| self.egyezik(&ertek.nev, uri, helyi))
            })
    }

    /// A gyerekelemek száma és, ha pontosan egy van, az indexe.
    pub(super) fn egyetlen_gyerek(&self, elem: usize) -> Option<usize> {
        match self.elemek.get(elem)?.gyerekek.as_slice() {
            [egy] => Some(*egy),
            _ => None,
        }
    }

    pub(super) fn attributum(&self, elem: usize, uri: &str, helyi: &str) -> Option<&str> {
        self.elemek
            .get(elem)?
            .attributumok
            .iter()
            .find(|(nev, _)| self.egyezik(nev, uri, helyi))
            .map(|(_, ertek)| ertek.as_str())
    }

    pub(super) fn egyezo_elem(&self, elem: usize, uri: &str, helyi: &str) -> bool {
        self.elemek
            .get(elem)
            .is_some_and(|ertek| self.egyezik(&ertek.nev, uri, helyi))
    }

    pub(super) fn szoveg(&self, elem: usize) -> Option<&str> {
        self.elemek.get(elem)?.szoveg.as_deref()
    }
}
