//! A Szöveg eszköz piszkozata (#597, #751): a blokkból betöltött beállítások,
//! a szerkesztett blokk megkeresése a listában, és az Alkalmaz ini-írása.

use pr_render::lanc::szoveg::{sorosit, SzovegBlokk, SzovegErtek, VALASZTHATO_BETUTIPUSOK};
use std::path::Path;

/// A PicasaPy 16 választható betűmérete.
const MERETEK: [f64; 16] = [
    8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 26.0, 30.0, 36.0, 48.0, 60.0, 72.0, 84.0, 96.0,
];

/// A méretlistában a kért mérethez legközelebbi érték; egyenlő távolságnál a kisebb.
pub(super) fn legkozelebbi_meret(meret: f64) -> f64 {
    MERETEK
        .iter()
        .min_by(|x, y| (*x - meret).abs().total_cmp(&(*y - meret).abs()))
        .copied()
        .unwrap_or(12.0)
}

#[derive(Clone, PartialEq)]
pub(super) struct Piszkozat {
    pub(super) tartalom: String,
    pub(super) betutipus: String,
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) meret: f64,
    pub(super) forgatas: f64,
    pub(super) felkover: bool,
    pub(super) dolt: bool,
    pub(super) alahuzott: bool,
    pub(super) igazitas: u32,
    pub(super) kitolto_rgb: u32,
    pub(super) korvonal_rgb: u32,
    pub(super) korvonal_vastagsag: f64,
    pub(super) csak_korvonal: bool,
    pub(super) atlatszosag: f64,
    pub(super) kijelolt: Option<usize>,
    pub(super) van_hely: bool,
    pub(super) torolve: bool,
    pub(super) regiek_torolve: bool,
    pub(super) betutipus_valtozott: bool,
    pub(super) meret_valtozott: bool,
    /// A betöltött blokk, amelyet a piszkozat szerkeszt: ebből derül ki, hogy
    /// a sorszám még ugyanarra a blokkra mutat-e.
    pub(super) eredeti: Option<SzovegBlokk>,
    /// Az eredeti blokk azonos tartalmú példányai közül a helye.
    pub(super) eredeti_azonos_sorszam: Option<usize>,
}

impl Default for Piszkozat {
    fn default() -> Self {
        Self {
            tartalom: String::new(),
            betutipus: VALASZTHATO_BETUTIPUSOK[0].to_owned(),
            x: 0.3,
            y: 0.6,
            meret: 12.0,
            forgatas: 0.0,
            felkover: false,
            dolt: false,
            alahuzott: false,
            igazitas: 0,
            kitolto_rgb: 0xff_ffff,
            korvonal_rgb: 0,
            korvonal_vastagsag: 0.0,
            csak_korvonal: false,
            atlatszosag: 1.0,
            kijelolt: None,
            van_hely: false,
            torolve: false,
            regiek_torolve: false,
            betutipus_valtozott: false,
            meret_valtozott: false,
            eredeti: None,
            eredeti_azonos_sorszam: None,
        }
    }
}

impl Piszkozat {
    pub(super) fn blokkbol(blokk: &SzovegBlokk, index: usize, azonos_sorszam: usize) -> Self {
        Self {
            tartalom: blokk.tartalom.clone(),
            betutipus: blokk.betutipus.clone(),
            x: blokk.x,
            y: blokk.y,
            meret: legkozelebbi_meret(blokk.meret * 360.0),
            forgatas: blokk.forgatas,
            felkover: blokk.felkover(),
            dolt: blokk.dolt(),
            alahuzott: blokk.alahuzott(),
            igazitas: blokk.igazitas(),
            kitolto_rgb: blokk.kitolto_argb & 0xff_ffff,
            korvonal_rgb: blokk.korvonal_argb & 0xff_ffff,
            korvonal_vastagsag: blokk.korvonal_vastagsag,
            csak_korvonal: blokk.elrendezes & 0xff == 1,
            atlatszosag: blokk.atlatszosag,
            kijelolt: Some(index),
            van_hely: true,
            torolve: false,
            regiek_torolve: false,
            betutipus_valtozott: false,
            meret_valtozott: false,
            eredeti: Some(blokk.clone()),
            eredeti_azonos_sorszam: Some(azonos_sorszam),
        }
    }

    /// A piszkozat blokkja; kijelölt blokknál a régi blokk ismeretlen
    /// mezői és bitjei megmaradnak.
    fn blokk(&self, regi: Option<&SzovegBlokk>) -> SzovegBlokk {
        let mut blokk = regi
            .cloned()
            .unwrap_or_else(|| SzovegBlokk::uj(self.tartalom.clone(), self.x, self.y));
        blokk.tartalom = self.tartalom.clone();
        if self.betutipus_valtozott || regi.is_none() {
            blokk.betutipus = self.betutipus.clone();
        }
        blokk.x = self.x;
        blokk.y = self.y;
        if self.meret_valtozott || regi.is_none() {
            blokk.meret = self.meret / 360.0;
        }
        blokk.forgatas = self.forgatas;
        blokk.kitolto_argb = (blokk.kitolto_argb & 0xff00_0000) | self.kitolto_rgb;
        blokk.korvonal_argb = (blokk.korvonal_argb & 0xff00_0000) | self.korvonal_rgb;
        blokk.korvonal_vastagsag = self.korvonal_vastagsag;
        // Az átlátszóság csak a szerkesztő előnézete; a PicasaPy Alkalmaz
        // után tömören jeleníti meg és menti a feliratot.
        blokk.atlatszosag = 1.0;
        blokk.stilus_beallitasa(
            self.felkover,
            self.dolt,
            self.alahuzott,
            self.igazitas,
            self.csak_korvonal,
        );
        blokk
    }

    pub(super) fn alkalmazhato(&self) -> bool {
        self.van_hely && !self.tartalom.trim().is_empty()
    }

    /// A lista első nem üres blokkjából induló piszkozat.
    pub(super) fn elso_blokkbol(blokkok: &[SzovegBlokk]) -> Self {
        blokkok
            .first()
            .filter(|blokk| !blokk.tartalom.is_empty())
            .map_or_else(Self::default, |blokk| Self::blokkbol(blokk, 0, 0))
    }

    /// A szerkesztett blokk helye az azonos mentett alakú példányok között; ha közülük
    /// kívülről töröltek, az utolsó megmaradt, hogy a módosítás ne vesszen el.
    fn helye(&self, blokkok: &[SzovegBlokk]) -> Option<usize> {
        self.kijelolt?;
        let eredeti = self.eredeti.as_ref()?;
        let sorszam = self.eredeti_azonos_sorszam?;
        blokkok
            .iter()
            .enumerate()
            .filter(|(_, blokk)| azonos(blokk, eredeti))
            .take(sorszam + 1)
            .last()
            .map(|(index, _)| index)
    }

    /// Ehhez a blokkhoz tartozik-e: a sorszám és a mentett alak együtt, mert
    /// két felirat teljesen azonos is lehet.
    fn ehhez(&self, blokk: &SzovegBlokk, index: usize, azonos_sorszam: usize) -> bool {
        self.kijelolt == Some(index)
            && self.eredeti_azonos_sorszam == Some(azonos_sorszam)
            && self.eredeti.as_ref().is_some_and(|e| azonos(e, blokk))
    }

    /// A piszkozat a kívülről újraolvasott lista mellett: a kijelölés a saját
    /// blokkját követi. Ha az nem azonosítható, a kijelölés megszűnik; a még
    /// nem módosított piszkozat üres lesz, a módosított új blokként menthető.
    pub(super) fn ujratoltve(&self, blokkok: &[SzovegBlokk]) -> Self {
        let Some(index) = self.kijelolt else {
            return self.clone();
        };
        if let Some(hely) = self.helye(blokkok) {
            return Self {
                kijelolt: Some(hely),
                eredeti_azonos_sorszam: Some(azonos_sorszam(blokkok, hely)),
                ..self.clone()
            };
        }
        // az átlátszóság az eszközé, nem a feliraté: attól még érintetlen a piszkozat (#751)
        let atlatszosag = self.atlatszosag;
        let erintetlen = self.eredeti.as_ref().is_some_and(|eredeti| {
            *self
                == Self {
                    atlatszosag,
                    ..Self::blokkbol(
                        eredeti,
                        index,
                        self.eredeti_azonos_sorszam.unwrap_or_default(),
                    )
                }
        });
        if erintetlen {
            Self {
                atlatszosag,
                ..Self::default()
            }
        } else {
            Self {
                kijelolt: None,
                ..self.clone()
            }
        }
    }

    /// Az Alkalmaz blokklistája a mostani listából: a saját blokk helyén ír,
    /// különben a lista végére tesz, más blokkot soha nem ír felül.
    #[cfg(test)]
    pub(super) fn alkalmazva(&self, mostani: &[SzovegBlokk]) -> Vec<SzovegBlokk> {
        self.alkalmazva_modositasokkal(mostani, &[])
    }

    /// Ugyanez a félretett módosításokkal együtt; a saját blokk helye a módosítatlan listából
    /// derül ki.
    pub(super) fn alkalmazva_modositasokkal(
        &self,
        mostani: &[SzovegBlokk],
        modositott: &[Piszkozat],
    ) -> Vec<SzovegBlokk> {
        if self.torolve {
            return Vec::new();
        }
        if self.regiek_torolve {
            return vec![self.blokk(None)];
        }
        let mut blokkok = modositasokkal(mostani, modositott);
        match self.helye(mostani) {
            Some(hely) => blokkok[hely] = self.blokk(mostani.get(hely)),
            None => blokkok.push(self.blokk(self.eredeti.as_ref())),
        }
        blokkok
    }
}

/// A kijelölés elhagyásakor a mozgatás és a forgatás a saját blokkjához kötve
/// megmarad (a PicasaPy a forgatást azonnal a blokklistába írja). A betű és a
/// stílus módosítása nem: azt váltáskor a PicasaPy is elveti.
pub(super) fn felretesz(modositott: &[Piszkozat], p: &Piszkozat) -> Vec<Piszkozat> {
    let (Some(index), Some(eredeti)) = (p.kijelolt, p.eredeti.as_ref()) else {
        return modositott.to_vec();
    };
    let azonos_sorszam = p.eredeti_azonos_sorszam.unwrap_or_default();
    let mut uj = nelkule(modositott, eredeti, index, azonos_sorszam);
    if (p.x, p.y, p.forgatas) != (eredeti.x, eredeti.y, eredeti.forgatas) {
        uj.push(Piszkozat {
            x: p.x,
            y: p.y,
            forgatas: p.forgatas,
            ..Piszkozat::blokkbol(eredeti, index, azonos_sorszam)
        });
    }
    uj
}

/// A félretett módosítások az `index` helyű `blokk` nélkül.
pub(super) fn nelkule(
    modositott: &[Piszkozat],
    blokk: &SzovegBlokk,
    index: usize,
    azonos_sorszam: usize,
) -> Vec<Piszkozat> {
    modositott
        .iter()
        .filter(|m| !m.ehhez(blokk, index, azonos_sorszam))
        .cloned()
        .collect()
}

/// A félretett módosítások az újraolvasott lista sorszámaival; az eltűnt
/// blokké kimarad.
pub(super) fn athelyezve(modositott: &[Piszkozat], blokkok: &[SzovegBlokk]) -> Vec<Piszkozat> {
    modositott
        .iter()
        .filter_map(|m| {
            m.helye(blokkok).map(|hely| Piszkozat {
                kijelolt: Some(hely),
                eredeti_azonos_sorszam: Some(azonos_sorszam(blokkok, hely)),
                ..m.clone()
            })
        })
        .collect()
}

/// A kijelölt blokk piszkozata a korábban félretett helyével és szögével.
pub(super) fn visszahoz(
    modositott: &[Piszkozat],
    blokk: &SzovegBlokk,
    index: usize,
    azonos_sorszam: usize,
) -> Piszkozat {
    let alap = Piszkozat::blokkbol(blokk, index, azonos_sorszam);
    modositott
        .iter()
        .find(|m| m.ehhez(blokk, index, azonos_sorszam))
        .map_or_else(
            || alap.clone(),
            |m| Piszkozat {
                x: m.x,
                y: m.y,
                forgatas: m.forgatas,
                ..alap.clone()
            },
        )
}

/// A blokklista a félretett módosításokkal; eltűnt blokké kimarad.
pub(super) fn modositasokkal(
    blokkok: &[SzovegBlokk],
    modositott: &[Piszkozat],
) -> Vec<SzovegBlokk> {
    // a helyek az eredeti listából: egy módosítás után a többi azonos blokk sorszáma elcsúszna
    let helyek: Vec<_> = modositott.iter().map(|m| m.helye(blokkok)).collect();
    blokkok
        .iter()
        .enumerate()
        .map(|(index, blokk)| {
            helyek
                .iter()
                .position(|hely| *hely == Some(index))
                .map_or_else(|| blokk.clone(), |m| modositott[m].blokk(Some(blokk)))
        })
        .collect()
}

/// Azonos-e két blokk a mentett alakjában.
fn azonos(a: &SzovegBlokk, b: &SzovegBlokk) -> bool {
    sorosit(std::slice::from_ref(a)) == sorosit(std::slice::from_ref(b))
}

/// A blokk előtti, mentett alakjában azonos példányok száma.
pub(super) fn azonos_sorszam(blokkok: &[SzovegBlokk], index: usize) -> usize {
    let Some(blokk) = blokkok.get(index) else {
        return 0;
    };
    blokkok[..index]
        .iter()
        .filter(|elozo| azonos(elozo, blokk))
        .count()
}

/// Az Alkalmaz ini-írása: csak a text és textactive kulcs változik, a
/// blokklista a záráson belül frissen olvasott értékből készül, így a
/// többi blokk és az ismeretlen mezők megmaradnak.
pub(super) fn szoveg_mentese(
    ini: &Path,
    szakasz: &str,
    p: &Piszkozat,
    modositott: &[Piszkozat],
) -> std::io::Result<()> {
    let hibas = std::cell::Cell::new(false);
    let eredmeny = pr_ini::iras::dokumentum_frissit(ini, true, |dokumentum| {
        let regi = dokumentum
            .section(szakasz)
            .and_then(|s| s.get("text"))
            .map(SzovegErtek::ertelmez);
        let blokkok = match regi {
            Some(SzovegErtek::Blokkok(blokkok)) => blokkok,
            Some(SzovegErtek::Hibas(_)) => {
                hibas.set(true);
                return Ok(dokumentum.clone());
            }
            None => Vec::new(),
        };
        let blokkok = p.alkalmazva_modositasokkal(&blokkok, modositott);
        if blokkok.is_empty() {
            dokumentum
                .kulcs_torolve(szakasz, "text")?
                .kulcs_torolve(szakasz, "textactive")
        } else {
            dokumentum
                .ertek_beallitva(szakasz, "text", &sorosit(&blokkok))?
                .ertek_beallitva(szakasz, "textactive", "1")
        }
    });
    if hibas.get() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "a mentett text érték hibás, nem írtam felül",
        ));
    }
    eredmeny.map(|_| ())
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn blokkok(nevek: &[&str]) -> Vec<SzovegBlokk> {
        nevek
            .iter()
            .map(|nev| SzovegBlokk::uj((*nev).to_owned(), 0.2, 0.2))
            .collect()
    }

    fn tartalmak(blokkok: &[SzovegBlokk]) -> Vec<&str> {
        blokkok.iter().map(|b| b.tartalom.as_str()).collect()
    }

    #[test]
    fn tdd751_az_alkalmaz_csak_a_sajat_blokkjat_irja_felul() {
        let eredeti = blokkok(&["Elso", "Masodik"]);
        let mut p = Piszkozat::elso_blokkbol(&eredeti);
        p.tartalom = "Uj".to_owned();
        for (lista, vart) in [
            (&["Elso", "Masodik"][..], &["Uj", "Masodik"][..]),
            (&["Harmadik", "Elso"], &["Harmadik", "Uj"]),
            (&["Harmadik", "Masodik"], &["Harmadik", "Masodik", "Uj"]),
            (&[], &["Uj"]),
        ] {
            assert_eq!(tartalmak(&p.alkalmazva(&blokkok(lista))), vart, "{lista:?}");
        }
    }

    /// A csúszkán állított, feliratváltáskor megőrzött átlátszóság mellett is érintetlen a
    /// piszkozat: a kívülről törölt felirat nem kerül vissza új blokként.
    #[test]
    fn tdd751_atlatszosag_mellett_a_kivulrol_torolt_felirat_nem_ter_vissza() {
        let regiek = blokkok(&["Elso", "Masodik"]);
        let p = Piszkozat {
            atlatszosag: 0.25,
            ..Piszkozat::blokkbol(&regiek[1], 1, 0)
        };
        let uj = p.ujratoltve(&blokkok(&["Elso"]));
        assert_eq!(uj.kijelolt, None);
        assert!(uj.tartalom.is_empty(), "a törölt felirat szövege megmaradt");
        assert!((uj.atlatszosag - 0.25).abs() < 1e-9);
    }

    #[test]
    fn tdd751_az_erintetlen_piszkozat_eltunt_blokknal_kiurul() {
        let p = Piszkozat::elso_blokkbol(&blokkok(&["Elso"]));
        let uj = p.ujratoltve(&blokkok(&["Harmadik"]));
        assert!(uj.tartalom.is_empty() && uj.kijelolt.is_none());
        let kovet = p.ujratoltve(&blokkok(&["Harmadik", "Elso"]));
        assert_eq!(kovet.kijelolt, Some(1));
    }

    /// A két félretett iker az eléjük kerülő új blokk mellett külön marad, és ha az elsőt
    /// kívülről törlik, a második mozgatása nem vész el.
    #[test]
    fn tdd725_az_ikrek_felretett_mozgatasa_kulso_modositas_utan_is_megmarad() {
        let ikrek = blokkok(&["Iker", "Iker"]);
        let felre = (0..2).fold(Vec::new(), |felre, index| {
            let p = Piszkozat::blokkbol(&ikrek[index], index, index);
            let x = 0.4 + index as f64 / 10.0;
            felretesz(&felre, &Piszkozat { x, ..p })
        });
        let hovak = |felre: &[Piszkozat], lista: &[&str]| -> Vec<f64> {
            let lista = blokkok(lista);
            modositasokkal(&lista, &athelyezve(felre, &lista))
                .iter()
                .map(|b| b.x)
                .collect()
        };
        assert_eq!(hovak(&felre, &["X", "Iker", "Iker"]), [0.2, 0.4, 0.5]);
        assert_eq!(hovak(&felre[1..], &["Iker"]), [0.5]);
        assert_eq!(hovak(&felre, &["X"]), [0.2]);
    }

    /// Három azonos feliratnál a félretett első és a kijelölt második mozgatása a saját helyén
    /// marad, a harmadik érintetlen.
    #[test]
    fn tdd725_harom_ikernel_a_mozgatas_a_sajat_peldanyra_kerul() {
        let ikrek = blokkok(&["Iker", "Iker", "Iker"]);
        let mozgatott = |index: usize, x: f64| Piszkozat {
            x,
            ..Piszkozat::blokkbol(&ikrek[index], index, index)
        };
        let xek = |blokkok: &[SzovegBlokk]| blokkok.iter().map(|b| b.x).collect::<Vec<_>>();
        let felre = [mozgatott(0, 0.4), mozgatott(1, 0.5)];
        assert_eq!(xek(&modositasokkal(&ikrek, &felre)), [0.4, 0.5, 0.2]);
        let uj = mozgatott(1, 0.6).alkalmazva_modositasokkal(&ikrek, &felre[..1]);
        assert_eq!(xek(&uj), [0.4, 0.6, 0.2]);
    }

    /// A listán kívüli méret a lista legközelebbi értékével látszik, de az Alkalmaz csak
    /// választás után írja át.
    #[test]
    fn tdd751_a_listan_kivuli_meret_mozgataskor_megmarad() {
        let mut eredeti = blokkok(&["Elso"]);
        eredeti[0].meret = 40.0 / 360.0;
        let mut p = Piszkozat::elso_blokkbol(&eredeti);
        assert_eq!(p.meret, 36.0);
        p.x = 0.4;
        assert_eq!(p.alkalmazva(&eredeti)[0].meret, 40.0 / 360.0);
        (p.meret, p.meret_valtozott) = (48.0, true);
        assert_eq!(p.alkalmazva(&eredeti)[0].meret, 48.0 / 360.0);
    }
}
