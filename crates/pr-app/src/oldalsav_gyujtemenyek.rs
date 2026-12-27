//! A saját gyűjtemények sorainak előállítása az oldalsávhoz.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use pr_index::mappa_rendezes::MappaRendezesiSor;
use pr_ini::folder_category::{OTHER_STUFF_CATEGORY, PROJECTS_CATEGORY};

use super::elvalasztok::lapos_mappa_sor;
use super::{Csoport, OldalsavSor};
use crate::gyujtemeny_lista::{self, kulcs, Gyujtemeny};

/// A felhasználó egy változtatása a gyűjtemények listáján.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Valtas {
    Uj(String),
    Atnevezes {
        regi: String,
        uj: String,
    },
    Torol(String),
    /// A fejléc becsukva (igaz) vagy kinyitva.
    Csukott(String, bool),
    /// A gyűjtemény bezárva (igaz) vagy megnyitva.
    Bezart(String, bool),
    /// Mappa került a menüből más gyűjteménybe: a neve megmarad annak is, amelyikből kikerült.
    Rogzites,
}

/// Egy mappa sora a Projektek vagy az Egyebek szakaszban.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BeepitettSor {
    pub(crate) nev: String,
    pub(crate) db: i32,
    pub(crate) ut: String,
}

fn alkalmaz(lista: &[Gyujtemeny], valtas: &Valtas) -> Vec<Gyujtemeny> {
    // a becsukás nem a tárolt lista művelete, a többi a talált neveket is elmenti
    if let Valtas::Csukott(nev, csukott) = valtas {
        return gyujtemeny_lista::csukott_beallit(lista, nev, *csukott);
    }
    let lista = &gyujtemeny_lista::rogzitve(lista);
    match valtas {
        Valtas::Uj(nev) => gyujtemeny_lista::hozzaad(lista, nev),
        Valtas::Atnevezes { regi, uj } => gyujtemeny_lista::atnevez(lista, regi, uj),
        Valtas::Torol(nev) => gyujtemeny_lista::torol(lista, nev),
        Valtas::Bezart(nev, bezart) => gyujtemeny_lista::bezart_beallit(lista, nev, *bezart),
        Valtas::Rogzites | Valtas::Csukott(..) => lista.clone(),
    }
}

/// A Projektek és az Egyebek mappái a saját szakaszukban állnak, nem a Mappák listáján.
pub(super) fn kulon_szakaszban(kategoria: Option<&str>) -> bool {
    [PROJECTS_CATEGORY, OTHER_STUFF_CATEGORY]
        .iter()
        .any(|beepitett| ilyen(kategoria, beepitett))
}

fn ilyen(kategoria: Option<&str>, beepitett: &str) -> bool {
    kategoria.is_some_and(|k| k.trim().eq_ignore_ascii_case(beepitett))
}

impl super::OldalsavModell {
    /// A tárolt gyűjtemény-definíciók átvétele; a mappákban talált újak a végükre kerülnek. A
    /// beállítás megérkezése előtt végzett változtatások a tárolt listára is érvényesek.
    pub(crate) fn gyujtemenyek_betoltese(&mut self, adat: &str) {
        let lista = self
            .koztes_valtasok
            .iter()
            .fold(gyujtemeny_lista::dekodol(adat), |lista, valtas| {
                alkalmaz(&lista, valtas)
            });
        self.koztes_valtasok = Vec::new();
        self.gyujtemenyek_betoltve = true;
        self.gyujtemenyek_beallit(lista);
    }

    /// Igaz, ha a tárolt definíciók már megérkeztek; addig nem szabad menteni.
    pub(crate) fn gyujtemenyek_betoltve(&self) -> bool {
        self.gyujtemenyek_betoltve
    }

    /// A felhasználó változtatása; a betöltés előtt a tárolt listára is feljegyzi.
    pub(crate) fn gyujtemeny_valtas(&mut self, valtas: Valtas) {
        if let Valtas::Csukott(nev, csukott) = &valtas {
            let (nev, csukott) = (nev.clone(), *csukott);
            // a talált név becsukása csak ebben a munkamenetben él, a tárolt listába nem kerül:
            // ha az utolsó mappája eltűnik, a név is eltűnik; a kulcs a pontos név, mint a PicasaPy-ban
            match csukott {
                true => self.talalt_csukott.insert(nev.clone()),
                false => self.talalt_csukott.remove(&nev),
            };
            if !self.gyujtemenyek_betoltve {
                self.koztes_valtasok.push(valtas);
            }
            let definiciok = gyujtemeny_lista::csukott_beallit(&self.definiciok, &nev, csukott);
            self.gyujtemenyek_beallit(definiciok);
            return;
        }
        // a többi változtatás a talált neveket is definícióvá teszi, a becsukott állapottal együtt;
        // az éppen nem látszó talált név csukottsága megmarad, mint a PicasaPy-ban
        let lista = alkalmaz(&self.gyujtemenyek, &valtas);
        if !self.gyujtemenyek_betoltve {
            self.koztes_valtasok.push(valtas);
        }
        self.gyujtemenyek_beallit(lista);
    }

    /// A látszó gyűjtemények újraszámolása, a talált fejlécek becsukott állapotával.
    pub(super) fn gyujtemenyek_ujraszamol(&mut self) {
        self.gyujtemenyek =
            self.talalt_csukottakkal(talaltakkal(&self.definiciok, &self.lapos_sorok));
    }

    fn talalt_csukottakkal(&self, lista: Vec<Gyujtemeny>) -> Vec<Gyujtemeny> {
        lista
            .into_iter()
            .map(
                |gy| match gy.talalt && self.talalt_csukott.contains(&gy.nev) {
                    true => Gyujtemeny {
                        csukott: true,
                        ..gy
                    },
                    false => gy,
                },
            )
            .collect()
    }

    /// A gyűjtemények mostani listája, a fejlécek sorrendjében.
    pub(crate) fn gyujtemenyek(&self) -> &[Gyujtemeny] {
        &self.gyujtemenyek
    }

    /// A beállításban tárolandó lista.
    pub(crate) fn gyujtemeny_definiciok(&self) -> &[Gyujtemeny] {
        &self.definiciok
    }

    fn gyujtemenyek_beallit(&mut self, lista: Vec<Gyujtemeny>) {
        self.definiciok = lista;
        self.gyujtemenyek_ujraszamol();
        self.ujraepit();
    }

    /// Minden besorolt mappa útvonala és besorolása: az „Exportált képek” sora is a mappa
    /// tényleges gyűjteményét pipálja a menüben.
    pub(crate) fn besorolt_sorok(&self) -> Vec<(String, String)> {
        self.lapos_sorok
            .iter()
            .filter_map(|sor| Some((sor.ut.clone(), sor.kategoria.clone()?)))
            .collect()
    }

    /// A Projektek szakasz mappái név szerint; a rejtettek a rejtett csoportban állnak.
    pub(crate) fn projekt_sorok(&self) -> Vec<BeepitettSor> {
        self.beepitett_sorok(PROJECTS_CATEGORY)
    }

    /// Az Egyebek szakasz mappái név szerint.
    pub(crate) fn egyeb_sorok(&self) -> Vec<BeepitettSor> {
        self.beepitett_sorok(OTHER_STUFF_CATEGORY)
    }

    fn beepitett_sorok(&self, beepitett: &str) -> Vec<BeepitettSor> {
        let mut sorok: Vec<BeepitettSor> = self
            .lapos_sorok
            .iter()
            .filter(|sor| !self.rejtett_lapos_utak.contains(&sor.ut))
            .filter(|sor| ilyen(sor.kategoria.as_deref(), beepitett))
            .map(|sor| BeepitettSor {
                nev: sor.nev.clone(),
                db: i32::try_from(sor.kep_db).unwrap_or(i32::MAX),
                ut: sor.ut.clone(),
            })
            .collect();
        sorok.sort_by_key(|sor| kulcs(&sor.nev));
        sorok
    }

    pub(crate) fn gyujtemeny_bezart(&self, nev: &str) -> bool {
        self.gyujtemenyek
            .iter()
            .any(|gy| gy.bezart && kulcs(&gy.nev) == kulcs(nev))
    }

    /// A bezárt gyűjtemények mappái: a képeik nem látszanak a rácsban.
    pub(crate) fn zart_mappak(&self) -> HashSet<PathBuf> {
        zartak(&self.gyujtemenyek, &self.lapos_sorok)
    }

    /// Igaz, ha a gyűjtemény bezárása után egyetlen látható kép sem maradna (PicasaPy
    /// `closingHidesEverything`): a rejtett kép nem számít láthatónak.
    pub(crate) fn zaras_mindent_elrejt(&self, nev: &str) -> bool {
        let utana = zartak(
            &gyujtemeny_lista::bezart_beallit(&self.gyujtemenyek, nev, true),
            &self.lapos_sorok,
        );
        let mut kepesek = self
            .lapos_sorok
            .iter()
            .filter(|sor| sor.kep_db > 0)
            .peekable();
        kepesek.peek().is_some() && kepesek.all(|sor| utana.contains(Path::new(&sor.ut)))
    }
}

fn zartak(lista: &[Gyujtemeny], sorok: &[MappaRendezesiSor]) -> HashSet<PathBuf> {
    let zart: Vec<&Gyujtemeny> = lista.iter().filter(|gy| gy.bezart).collect();
    sorok
        .iter()
        .filter(|sor| {
            zart.iter()
                .any(|gy| gyujtemeny_lista::tagja(sor.kategoria.as_deref(), &gy.nev))
        })
        .map(|sor| PathBuf::from(&sor.ut))
        .collect()
}

/// A lista a mappasorokban talált gyűjteményekkel kiegészítve. A csak talált név mappa nélkül
/// nem marad meg üres fejlécnek.
pub(super) fn talaltakkal(lista: &[Gyujtemeny], sorok: &[MappaRendezesiSor]) -> Vec<Gyujtemeny> {
    let kategoriak = || sorok.iter().filter_map(|sor| sor.kategoria.as_deref());
    let hasznalt: HashSet<String> = kategoriak().map(kulcs).collect();
    gyujtemeny_lista::egyesit(lista, kategoriak())
        .into_iter()
        .filter(|gy| !gy.talalt || hasznalt.contains(&kulcs(&gy.nev)))
        .collect()
}

/// Gyűjteményenként a fejléc a mappák számával, alatta a mappasorok az útvonaluk szerint
/// (PicasaPy `merge_custom_collections`). Az üres gyűjtemény fejléce is látszik; a becsukott és a
/// bezárt gyűjtemény sorai nem.
pub(super) fn sorok(lista: &[Gyujtemeny], mappak: &[MappaRendezesiSor]) -> Vec<OldalsavSor> {
    let mut kimenet = Vec::new();
    for gyujtemeny in lista {
        let mut sajat: Vec<_> = mappak
            .iter()
            .filter(|sor| gyujtemeny_lista::tagja(sor.kategoria.as_deref(), &gyujtemeny.nev))
            .collect();
        sajat.sort_by_key(|sor| kulcs(&sor.ut));
        kimenet.push(OldalsavSor {
            fajta: "collection",
            nev: gyujtemeny.nev.clone(),
            ut: format!("collection:{}", gyujtemeny.nev),
            db: i32::try_from(sajat.len()).unwrap_or(i32::MAX),
            melyseg: 0,
            van_gyerek: true,
            kibontva: !gyujtemeny.csukott,
            ..OldalsavSor::default()
        });
        if !gyujtemeny.csukott && !gyujtemeny.bezart {
            kimenet.extend(sajat.into_iter().map(|sor| OldalsavSor {
                csoport: Csoport::Gyujtemeny,
                ..lapos_mappa_sor(sor)
            }));
        }
    }
    kimenet
}
