//! A Címkék panel tíz gyorscímkéjének állapota, 2-3-2-3 elrendezése és Autofill-modellje (#311).

use std::array;
use std::collections::HashSet;

use super::{
    beirt_cimkek_bontasa, cimke_tisztitas, cimkek_azonosak, cimkek_szetvalasztasa, hozzaadas_terve,
    kijeloles_csak_olvashato, python_strip, qml_trim, KepCimkeAdat, KepCimkeValtozas, MuveletTerv,
    GYORSCIMKE_AUTOFILL_KORLAT, GYORSCIMKE_HELYEK, GYORSCIMKE_LEGUTOBBI_HELYEK,
    GYORSCIMKE_URES_FELIRAT, GYORSCIMKE_URES_SUGO, TOMEGES_MEGEROSITES_KUSZOB,
};

/// Egy gyorscímke-gomb mérete és függőleges helye a `tagpanel` vásznán.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GyorscimkeGombGeometria {
    /// A gomb indexe (`0..10`).
    pub szlot: usize,
    /// A gomb szélessége képpontban (`128`/`129` a kettes, `85` a hármas sorokban).
    pub szelesseg: u16,
    /// A gomb magassága képpontban (`21`).
    pub magassag: u16,
    /// A sor függőleges pozíciója a `tagpanel` vásznán.
    pub y: u16,
}

/// A gyorscímkék 1. és 2. sora közti elválasztóvonal mérete és helye.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GyorscimkeElvalaszto {
    /// Az elválasztó szélessége képpontban (`242`).
    pub szelesseg: u16,
    /// Az elválasztó magassága képpontban (`3`).
    pub magassag: u16,
    /// Az elválasztó függőleges helye képpontban (`286`).
    pub y: u16,
}

/// A tíz gyorscímke-gomb 2-3-2-3 elrendezése (`docs/specs/jobb-fiok-meretek.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GyorscimkeElrendezes {
    /// A négy gombsor (soronként 2, 3, 2, 3 gomb).
    pub sorok: [Vec<GyorscimkeGombGeometria>; 4],
    /// Az első és második gombsor közötti elválasztó.
    pub elvalaszto_elso_sor_utan: GyorscimkeElvalaszto,
    /// A `quicktag_group` szélessége (`266`).
    pub csoport_szelesseg: u16,
    /// A `quicktag_group` magassága (`98`).
    pub csoport_magassag: u16,
    /// A gombok közötti vízszintes hézag (`2`).
    pub gomb_kozep_hezag: u16,
}

/// Mit tesz egy gyorscímke-gomb kattintásra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GyorscimkeKattintasMuvelet {
    /// A nem üres gomb címkéjét adja a kijelöléshez.
    Hozzaadas(String),
    /// Az üres (`?`) gomb a gyorscímkék beállító ablakát nyitja.
    KonfiguracioMegnyitasa,
}

/// Egy gyorscímke-gomb megjelenített állapota.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GyorscimkeGomb {
    /// A gomb indexe (`0..10`).
    pub szlot: usize,
    /// A gombra eső tisztított címke, vagy üres szöveg, ha nincs kitöltve.
    pub nyers_cimke: String,
    /// A gomb látható felirata (`?`, ha üres).
    pub felirat: String,
    /// A gomb buboréksúgója.
    pub sugo: String,
    /// Engedélyezett-e a gomb a jelenlegi kijelölésen.
    pub engedelyezett: bool,
    /// A kattintáskor végrehajtandó művelet.
    pub muvelet: GyorscimkeKattintasMuvelet,
}

/// Egy begépelt token végrehajtási állapota a 30 fölötti megerősítés után.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenVegrehajtasAllapot {
    /// A token alkalmazva lett (és aktív fenntartásnál frissítette a Legutóbbiakat).
    Alkalmazva,
    /// A felhasználó 30 fölötti kijelölésnél elutasította ezt a tokent.
    MegerositesselElutasitva,
}

/// Egyetlen begépelt token tervezett eredménye.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenVegrehajtas {
    /// A tisztított token szövege.
    pub cimke: String,
    /// A token sorsa a megerősítés alapján.
    pub allapot: TokenVegrehajtasAllapot,
    /// Az adott tokenhez tartozó képenkénti változásterv.
    pub terv: MuveletTerv,
}

/// A begépelt bevitel tokenenkénti hozzáadási eredménye (`0x0063bb30` -> `0x0063bed0`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BeirtHozzaadasEredmeny {
    /// A végigvitt tokenek sorrendben.
    pub lepesek: Vec<TokenVegrehajtas>,
    /// Az elfogadott tokenek összesített képenkénti változása.
    pub osszesitett_terv: MuveletTerv,
}

/// Az Autofill jelöltforrásának tokenbontása a specifikáció szerint (`0x00437380`, `0x009881d0`):
/// vesszőnél bont, az üres (`""`) részeket kihagyja, de nem vágja le a szóközöket.
fn autofill_tokenek(nyers: Option<&str>) -> impl Iterator<Item = &str> {
    nyers
        .unwrap_or("")
        .split(',')
        .filter(|resz| !resz.is_empty())
}

/// Egy gyorscímke-gombra kattintás tervezett eredménye.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GyorscimkeKattintasTerv {
    /// A kijelölés üres vagy írásvédett, vagy a szlot érvénytelen.
    Tiltva,
    /// Üres gomb: a konfigurációs párbeszéd nyílik, lemezírás és előzményfrissítés nélkül.
    KonfiguracioMegnyitasa,
    /// Nem üres gomb: a hozzáadás terve és a tömeges megerősítés igénye.
    Hozzaadas {
        /// A képenkénti hozzáadási terv.
        terv: MuveletTerv,
        /// Igaz, ha a kijelölés meghaladja a 30 elemet.
        tomeges_megerosites_kell: bool,
    },
}

/// A tíz gyorscímke állapota: kézi szlotok, a legutóbbi-kapcsoló és a két legutóbbi előzmény.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gyorscimkek {
    kezi: [String; GYORSCIMKE_HELYEK],
    legutobbiak_fenntartva: bool,
    legutobbiak: Vec<String>,
}

impl Default for Gyorscimkek {
    fn default() -> Self {
        Self::uj()
    }
}

impl Gyorscimkek {
    /// Alapértelmezett gyorscímke-állapot: tíz üres szlot, bekapcsolt Legutóbbiak-fenntartás.
    #[must_use]
    pub fn uj() -> Self {
        Self {
            kezi: array::from_fn(|_| String::new()),
            legutobbiak_fenntartva: true,
            legutobbiak: Vec::new(),
        }
    }

    /// Beállított értékekből hoz létre normalizált gyorscímke-állapotot.
    #[must_use]
    pub fn betolt(kezi: &[&str], legutobbiak_fenntartva: bool, legutobbiak: &[&str]) -> Self {
        let normalizalt_kezi = array::from_fn(|szlot| {
            kezi.get(szlot)
                .map_or_else(String::new, |szoveg| cimke_tisztitas(szoveg))
        });
        let normalizalt_legutobbiak = legutobbiak
            .iter()
            .take(GYORSCIMKE_LEGUTOBBI_HELYEK)
            .map(|szoveg| (*szoveg).to_owned())
            .collect();
        Self {
            kezi: normalizalt_kezi,
            legutobbiak_fenntartva,
            legutobbiak: normalizalt_legutobbiak,
        }
    }

    /// A tíz kézzel szerkeszthető szlot (`quickTagConfigLabels`).
    #[must_use]
    pub fn kezi_cimkek(&self) -> &[String; GYORSCIMKE_HELYEK] {
        &self.kezi
    }

    /// Be van-e kapcsolva a felső két hely fenntartása a legutóbbi címkéknek.
    #[must_use]
    pub fn legutobbiak_fenntartva(&self) -> bool {
        self.legutobbiak_fenntartva
    }

    /// A legfeljebb két legutóbb használt címke, legfrissebb elöl.
    #[must_use]
    pub fn legutobbiak(&self) -> &[String] {
        &self.legutobbiak
    }

    /// Egy kézi szlot (`0..10`) beállítása tisztított címkével.
    pub fn beallit_szlot(&mut self, szlot: usize, szoveg: &str) {
        if szlot < GYORSCIMKE_HELYEK {
            self.kezi[szlot] = cimke_tisztitas(szoveg);
        }
    }

    /// A felső két hely fenntartásának kapcsolása.
    pub fn beallit_legutobbiak_fenntartva(&mut self, ertek: bool) {
        self.legutobbiak_fenntartva = ertek;
    }

    /// A legutóbbi előzmény frissítése pontos, kis- és nagybetűre érzékeny egyezéssel.
    ///
    /// Ha a tisztított címke üres, a kapcsoló ki van kapcsolva, vagy a címke pontos egyezéssel
    /// már szerepel a két legutóbbi hely egyikén, az előzmény nem változik és `false`-t ad.
    pub fn legutobbi_rogzites(&mut self, cimke: &str) -> bool {
        let tiszta = cimke_tisztitas(cimke);
        if tiszta.is_empty() || !self.legutobbiak_fenntartva {
            return false;
        }
        if self.legutobbiak.len() > GYORSCIMKE_LEGUTOBBI_HELYEK {
            self.legutobbiak.truncate(GYORSCIMKE_LEGUTOBBI_HELYEK);
        }
        if self.legutobbiak.iter().any(|meglevo| meglevo == &tiszta) {
            return false;
        }
        self.legutobbiak.insert(0, tiszta);
        self.legutobbiak.truncate(GYORSCIMKE_LEGUTOBBI_HELYEK);
        true
    }

    /// A tíz gombra kerülő címke (`quickTagButtons`): aktív fenntartásnál a meglévő
    /// legutóbbiak felülírják a felső két helyet, üres előzménynél a kézi szlot látszik alatta.
    #[must_use]
    pub fn gomb_cimkek(&self) -> [String; GYORSCIMKE_HELYEK] {
        let mut gombok = self.kezi.clone();
        if self.legutobbiak_fenntartva {
            for (index, cimke) in self
                .legutobbiak
                .iter()
                .take(GYORSCIMKE_LEGUTOBBI_HELYEK)
                .enumerate()
            {
                gombok[index].clone_from(cimke);
            }
        }
        gombok
    }

    /// A tíz gyorscímke-gomb teljes megjelenítési és műveleti állapota.
    #[must_use]
    pub fn gombok(&self, cimkezheto: bool) -> [GyorscimkeGomb; GYORSCIMKE_HELYEK] {
        let cimkek = self.gomb_cimkek();
        array::from_fn(|szlot| {
            let nyers_cimke = cimkek[szlot].clone();
            if nyers_cimke.is_empty() {
                GyorscimkeGomb {
                    szlot,
                    nyers_cimke,
                    felirat: GYORSCIMKE_URES_FELIRAT.to_owned(),
                    sugo: GYORSCIMKE_URES_SUGO.to_owned(),
                    engedelyezett: cimkezheto,
                    muvelet: GyorscimkeKattintasMuvelet::KonfiguracioMegnyitasa,
                }
            } else {
                let sugo = format!("Add tag: {nyers_cimke}");
                GyorscimkeGomb {
                    szlot,
                    felirat: nyers_cimke.clone(),
                    sugo,
                    engedelyezett: cimkezheto,
                    muvelet: GyorscimkeKattintasMuvelet::Hozzaadas(nyers_cimke.clone()),
                    nyers_cimke,
                }
            }
        })
    }

    /// Kattintás tervezése a megadott gyorscímke-gombra.
    ///
    /// A 30 elem fölötti kijelölésnél előzetes megerősítést kér, ezért ilyenkor még nem ír a
    /// legutóbbi előzménybe (`paritas-ellenorzes.md` A3).
    pub fn kattintas_terve(
        &mut self,
        szlot: usize,
        kepek: &[KepCimkeAdat],
    ) -> GyorscimkeKattintasTerv {
        if szlot >= GYORSCIMKE_HELYEK || kepek.is_empty() || kijeloles_csak_olvashato(kepek) {
            return GyorscimkeKattintasTerv::Tiltva;
        }
        let cimke = self.gomb_cimkek()[szlot].clone();
        if cimke.is_empty() {
            return GyorscimkeKattintasTerv::KonfiguracioMegnyitasa;
        }
        let tomeges = kepek.len() > TOMEGES_MEGEROSITES_KUSZOB;
        if !tomeges {
            self.legutobbi_rogzites(&cimke);
        }
        GyorscimkeKattintasTerv::Hozzaadas {
            terv: hozzaadas_terve(kepek, &cimke),
            tomeges_megerosites_kell: tomeges,
        }
    }

    /// Tömeges (> 30 kép) kijelölésnél a gyorscímke-kattintás lezárása a felhasználó döntésével.
    pub fn kattintas_megerositese(
        &mut self,
        szlot: usize,
        kepek: &[KepCimkeAdat],
        megerositve: bool,
    ) -> GyorscimkeKattintasTerv {
        if szlot >= GYORSCIMKE_HELYEK || kepek.is_empty() || kijeloles_csak_olvashato(kepek) {
            return GyorscimkeKattintasTerv::Tiltva;
        }
        let cimke = self.gomb_cimkek()[szlot].clone();
        if cimke.is_empty() {
            return GyorscimkeKattintasTerv::KonfiguracioMegnyitasa;
        }
        if kepek.len() > TOMEGES_MEGEROSITES_KUSZOB && !megerositve {
            return GyorscimkeKattintasTerv::Tiltva;
        }
        self.legutobbi_rogzites(&cimke);
        GyorscimkeKattintasTerv::Hozzaadas {
            terv: hozzaadas_terve(kepek, &cimke),
            tomeges_megerosites_kell: false,
        }
    }

    /// Begépelt szöveg tokenenkénti hozzáadása az `addKeywordToRows` és a spec (`0x0063bb30` ->
    /// `0x0063bed0`) szabályai szerint.
    ///
    /// Minden elfogadott token frissíti a Legutóbbiakat, ha `legutobbiak_fenntartva` igaz. 30 fölötti
    /// kijelölésnél a `megerositesek` szelet tokenenként adja a megerősítő választ (hiányzó elem =
    /// `false`); elutasított token csak saját magát hagyja ki.
    pub fn beirt_hozzaadasa(
        &mut self,
        kepek: &[KepCimkeAdat],
        beirt: &str,
        megerositesek: &[bool],
    ) -> BeirtHozzaadasEredmeny {
        if kepek.is_empty() || kijeloles_csak_olvashato(kepek) || qml_trim(beirt).is_empty() {
            return BeirtHozzaadasEredmeny::default();
        }
        let tokenek = beirt_cimkek_bontasa(beirt);
        if tokenek.is_empty() {
            return BeirtHozzaadasEredmeny::default();
        }

        let tomeges = kepek.len() > TOMEGES_MEGEROSITES_KUSZOB;
        let kezdo_cimkek: Vec<Vec<String>> = kepek
            .iter()
            .map(|k| cimkek_szetvalasztasa(k.cimkek.as_deref()))
            .collect();
        let mut aktualis_cimkek = kezdo_cimkek.clone();
        let mut lepesek = Vec::with_capacity(tokenek.len());
        let mut elfogadott_cimkek = Vec::new();

        for (idx, token) in tokenek.into_iter().enumerate() {
            if tomeges && !megerositesek.get(idx).copied().unwrap_or(false) {
                lepesek.push(TokenVegrehajtas {
                    cimke: token,
                    allapot: TokenVegrehajtasAllapot::MegerositesselElutasitva,
                    terv: MuveletTerv::default(),
                });
                continue;
            }
            self.legutobbi_rogzites(&token);
            let mut lepes_valtozasok = Vec::new();
            for (kep, futocimkek) in kepek.iter().zip(aktualis_cimkek.iter_mut()) {
                if futocimkek.iter().any(|m| cimkek_azonosak(m, &token)) {
                    continue;
                }
                let elotte = futocimkek.clone();
                futocimkek.push(token.clone());
                lepes_valtozasok.push(KepCimkeValtozas::uj(
                    kep.sor,
                    &kep.nev,
                    elotte,
                    futocimkek.clone(),
                ));
            }
            elfogadott_cimkek.push(token.clone());
            lepesek.push(TokenVegrehajtas {
                cimke: token.clone(),
                allapot: TokenVegrehajtasAllapot::Alkalmazva,
                terv: MuveletTerv {
                    cimkek: vec![token],
                    valtozasok: lepes_valtozasok,
                },
            });
        }

        let osszesitett_valtozasok = kepek
            .iter()
            .zip(kezdo_cimkek.into_iter().zip(aktualis_cimkek))
            .filter_map(|(kep, (elotte, utana))| {
                (utana != elotte).then(|| KepCimkeValtozas::uj(kep.sor, &kep.nev, elotte, utana))
            })
            .collect();

        BeirtHozzaadasEredmeny {
            lepesek,
            osszesitett_terv: MuveletTerv {
                cimkek: elfogadott_cimkek,
                valtozasok: osszesitett_valtozasok,
            },
        }
    }

    /// Az Autofill jelöltlistája a könyvtár képeiből: az első 100 egyedi címke (pontos,
    /// kis- és nagybetűre érzékeny egyedítéssel, szóközlevágás nélkül a `0x00437380` /
    /// `0x009881d0` szerint, első előfordulási sorrendben), majd bekapcsolt
    /// `legutobbiak_fenntartva` mellett a két legutóbbi érték kiszűrése (`0x0063d550`).
    #[must_use]
    pub fn autofill_jeloltek(&self, konyvtar_kepek: &[KepCimkeAdat]) -> Vec<String> {
        let mut latott: HashSet<String> = HashSet::new();
        let mut jeloltek: Vec<String> = Vec::new();
        let kizart: HashSet<&str> = if self.legutobbiak_fenntartva {
            self.legutobbiak
                .iter()
                .take(GYORSCIMKE_LEGUTOBBI_HELYEK)
                .map(String::as_str)
                .collect()
        } else {
            HashSet::new()
        };

        for kep in konyvtar_kepek {
            for cimke in autofill_tokenek(kep.cimkek.as_deref()) {
                let cimke_szoveg = cimke.to_owned();
                if !latott.insert(cimke_szoveg.clone()) {
                    continue;
                }
                if !kizart.contains(cimke) {
                    jeloltek.push(cimke_szoveg);
                }
                if latott.len() == GYORSCIMKE_AUTOFILL_KORLAT {
                    return jeloltek;
                }
            }
        }
        jeloltek
    }

    /// Engedélyezett-e az Autofill gomb a megadott könyvtári jelöltekkel.
    #[must_use]
    pub fn autofill_elerheto(&self, konyvtar_kepek: &[KepCimkeAdat]) -> bool {
        !self.autofill_jeloltek(konyvtar_kepek).is_empty()
    }

    /// Egyszeri Autofill az üres kézi szlotokra (`S..10`, ahol `S = 2` bekapcsolt fenntartásnál,
    /// egyébként `0`). A nem üres mezők változatlanok maradnak és nem fogyasztanak jelöltet; a
    /// `0x0083f8f0` szerint csak a vizsgált `S..10` tartomány nyers szövegei és az ablakban
    /// korábban betöltött jelöltek zárnak ki jelöltet.
    pub fn autofill_alkalmaz(
        &mut self,
        konyvtar_kepek: &[KepCimkeAdat],
        mar_betoltott: &mut Vec<String>,
    ) -> [String; GYORSCIMKE_HELYEK] {
        let kezdo_szlot = if self.legutobbiak_fenntartva {
            GYORSCIMKE_LEGUTOBBI_HELYEK
        } else {
            0
        };
        let jeloltek = self.autofill_jeloltek(konyvtar_kepek);
        let mut meglevo: HashSet<String> = self.kezi[kezdo_szlot..]
            .iter()
            .filter(|szoveg| !szoveg.is_empty())
            .cloned()
            .collect();
        let mut mar_betoltott_tisztitva: HashSet<String> = mar_betoltott
            .iter()
            .map(|szoveg| cimke_tisztitas(szoveg))
            .collect();

        for mezo in &mut self.kezi[kezdo_szlot..] {
            if !python_strip(mezo).is_empty() {
                continue;
            }
            let kovetkezo = jeloltek.iter().find_map(|jelolt| {
                let tiszta = cimke_tisztitas(jelolt);
                (!tiszta.is_empty()
                    && !meglevo.contains(&tiszta)
                    && !mar_betoltott_tisztitva.contains(&tiszta))
                .then_some(tiszta)
            });
            let Some(talalat) = kovetkezo else {
                break;
            };
            *mezo = talalat.clone();
            meglevo.insert(talalat.clone());
            mar_betoltott.push(talalat.clone());
            mar_betoltott_tisztitva.insert(talalat);
        }

        self.kezi.clone()
    }
}

/// A tíz gyorscímke-gomb 2-3-2-3 elrendezése (`docs/specs/jobb-fiok-meretek.md` 3. szakasz).
#[must_use]
pub fn gyorscimke_elrendezes() -> GyorscimkeElrendezes {
    const MAGASSAG: u16 = 21;
    let gomb = |szlot, szelesseg, y| GyorscimkeGombGeometria {
        szlot,
        szelesseg,
        magassag: MAGASSAG,
        y,
    };
    GyorscimkeElrendezes {
        sorok: [
            vec![gomb(0, 128, 262), gomb(1, 129, 262)],
            vec![gomb(2, 85, 292), gomb(3, 85, 292), gomb(4, 85, 292)],
            vec![gomb(5, 128, 315), gomb(6, 129, 315)],
            vec![gomb(7, 85, 338), gomb(8, 85, 338), gomb(9, 85, 338)],
        ],
        elvalaszto_elso_sor_utan: GyorscimkeElvalaszto {
            szelesseg: 242,
            magassag: 3,
            y: 286,
        },
        csoport_szelesseg: 266,
        csoport_magassag: 98,
        gomb_kozep_hezag: 2,
    }
}
