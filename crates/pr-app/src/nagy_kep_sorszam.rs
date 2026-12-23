//! A néző nagy képéhez tartozó háttérmunkák sorszámai (#611).

/// A `legutobbi` minden új dekódolással nő, a `megnyitas` csak új kép nyitásakor. Az ablak
/// átméretezése után kért nagyobb forrás ugyanannak a megnyitásnak a része: a még úton lévő
/// kameraadat és nyitási görbe addig is érvényes marad.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct NagyKepSorszam {
    legutobbi: u64,
    megnyitas: u64,
}

impl NagyKepSorszam {
    pub(crate) fn uj_megnyitas(&mut self) -> u64 {
        self.megnyitas = self.nagyobb_felbontas();
        self.megnyitas
    }

    pub(crate) fn nagyobb_felbontas(&mut self) -> u64 {
        self.legutobbi = self.legutobbi.wrapping_add(1);
        self.legutobbi
    }

    pub(crate) fn legutobbi(self) -> u64 {
        self.legutobbi
    }

    pub(crate) fn megnyitas(self) -> u64 {
        self.megnyitas
    }
}
