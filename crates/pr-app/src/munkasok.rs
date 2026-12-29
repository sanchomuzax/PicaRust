//! Háttérszálak: bélyegképek (magonként egy), egy arckereső és egy mappafigyelő.

use crate::albumlista::AlbumLista;
use crate::albumok_olvasas::AlbumForras;
use crate::athelyezes::mappa::figyelo_atirasa;
use crate::beallitas_tar::{self, TaroltMappalistaAdat};
use crate::belyeg_szerkesztes::{self, Szerkesztesek};
use crate::feladat::Sorban;
use crate::mappalista_nezet::RendszerMappak;
use crate::ures_allapot::OlvasasJelzo;
use crate::{naplo, prioritas};
use std::collections::{HashMap, HashSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
#[path = "munkasok_dia.rs"]
mod dia;
#[path = "munkasok_egyszeri.rs"]
pub(crate) mod egyszeri;
#[path = "munkasok_figyelt_gyokerek.rs"]
pub(crate) mod figyelt_gyokerek;
#[path = "kepterulet.rs"]
pub(crate) mod kepterulet;
#[path = "kereso_szal.rs"]
pub(crate) mod kereso_szal;
#[path = "konyvtar.rs"]
mod konyvtar;
#[path = "munkasok_nagy_kep.rs"]
mod nagy_kep_munkas;
#[path = "munkasok_picasa.rs"]
pub mod picasa;
#[path = "munkasok_szinindex.rs"]
pub(crate) mod szinindex;
pub use crate::tipusok::{Foto, Mappa};
pub use dia::diavetites_kep;
pub(crate) use dia::{teljes_forras, teljes_kep_tartalommal, teljes_mentett_kep};
pub(crate) use kereso_szal::picasa_gyorskulcs;
pub use kereso_szal::{indit_kereso, KeresoKeres};
pub use nagy_kep_munkas::nagy_kep;
pub(crate) use nagy_kep_munkas::{dekodolt_forras, forras_doboz, gorbe_doboz, szoveg_betoltes};
pub use szinindex::{fajl_besorolo, indit_szinindex, Besorolo, SzinindexJel, SzinindexMunkas};
#[path = "munkasok_allapot.rs"]
mod allapot;
pub use allapot::AllapotAdatok;
use allapot::{allapot_adatok, allapot_adatok_indexbol};
#[path = "munkasok_leiras.rs"]
mod leiras;
pub(crate) use leiras::LeirasIro;
use leiras::{albumfrissites_kuldese, atnevezett_testver_miatt_kikerul, mappa_leirasok_olvas};
pub(crate) use leiras::{elerhetetlen_mappak, indexbol_megtartott_mappak, ElerhetetlenFigyelo};
use pr_faces::{arc::Detektor, arcnaplo};
use pr_index::mappa_rendezes::MappaRendezesiSor;
use pr_scan::{Bejaras, Valtozasok};
use pr_thumbs::belyegkep::{self, Pixelek};

pub struct Munka {
    pub id: usize,
    pub foto: Foto,
    /// Igaz, ha a képpontok a felületre kellenek; hamis, ha csak a gyorstár készüljön.
    pub mutat: bool,
}

/// A megnyitott kép mentett szövegblokkjai és képaláírása (#597).
pub struct SzovegBetoltes {
    pub blokkok: Vec<pr_render::lanc::szoveg::SzovegBlokk>,
    pub aktiv: bool,
    pub hibas: bool,
    pub felirat: String,
}

pub enum Eredmeny {
    Belyegkep {
        id: usize,
        foto: Foto,
        kep: Option<Pixelek>,
        szerkesztett: bool,
    },
    Nagy {
        id: usize,
        megnyitas_sorszam: u64,
        foto: Foto,
        kep: Option<Pixelek>,
        lanc: String,
        crop: Option<String>,
        filters_hiba: Option<String>,
        /// A `rotate=` sor negyedfordulatai; a `kep` a forgatás előtti kép (#683).
        forgatas: u8,
        /// A mentett lánc képre nem került lépései; nem olvasási hiba (#658).
        figyelmeztetes: Option<String>,
        eredeti: Option<crate::szerkeszto::Elonezet>,
    },
    /// A megnyitott kép szövegblokkjai a háttérszálról (#597).
    SzovegBetoltes {
        foto: PathBuf,
        betoltes: SzovegBetoltes,
    },
    /// A szerkesztési lánc új előnézete; a felület az id és a verzió alapján szűri. A
    /// `figyelmeztetes` a kész kép képre nem került lépéseit nevezi meg (#658).
    SzerkesztoKep {
        id: usize,
        verzio: u64,
        kep: Result<Pixelek, String>,
        figyelmeztetes: Option<String>,
        /// A képpel együtt érkező görbe. A render szál mindig külön küldi (#716), ezt ma csak
        /// próbák töltik ki.
        hisztogram: Option<Pixelek>,
    },
    /// A szerkesztett kép görbéje a kép után (#716); az azonosító és a kirajzolt verzió dönt.
    SzerkesztettGorbe {
        id: usize,
        verzio: u64,
        gorbe: Pixelek,
    },
    /// A megnyitott kép hisztogramja.
    NagyHisztogram {
        megnyitas_sorszam: u64,
        foto: Foto,
        kep: Pixelek,
    },
    /// A megnyitott kép EXIF-összefoglalójának két oszlopa; a képdekódolástól függetlenül érkezik.
    KameraAdat {
        megnyitas_sorszam: u64,
        foto: Foto,
        bal: String,
        jobb: String,
    },
    /// A Tulajdonságok panelhez olvasott sorok a háttérszálról (#905).
    Tulajdonsagok {
        keres_id: u64,
        foto_ut: PathBuf,
        sorok: Vec<(String, String)>,
    },
    /// A szerkesztési lánc ini-mentésének eredménye.
    SzerkesztoMentes {
        id: usize,
        foto: PathBuf,
        mentes_sorszam: u64,
        ini: PathBuf,
        eredmeny: Result<(), String>,
        /// Hiba esetén ebből dől el, melyik ablak nyílik (#931).
        faja: crate::mentesi_ellenorzes::MentesHibaFaja,
    },
    /// Egy effektcsempe elkészült előnézete (#547).
    EffektCsempe(crate::effekt_csempek::Csempekep),
    /// A Finomhangolás pipettájának színmintája (#551). A felület csak akkor fogadja el, ha a kép
    /// sorszáma, az útvonala, a látogatás előtti lánc és a szerkesztő mintagenerációja is ugyanaz,
    /// mint a kéréskor (egy Undo, fülváltás vagy új művelet a generációt lépteti).
    SzerkesztoMinta {
        id: usize,
        foto: PathBuf,
        alap: String,
        generacio: u64,
        minta: Option<[u8; 3]>,
        param_index: Option<usize>,
    },
    /// A Vágás panel három javaslata a háttérszálról (#552). A felület csak akkor fogadja el, ha a
    /// kép, az útvonal és a szerkesztő javaslat-sorszáma is ugyanaz, mint a kéréskor.
    VagasJavaslatok {
        id: usize,
        foto: PathBuf,
        sorszam: u64,
        javaslatok: Vec<crate::szerkeszto_vagas::VagasKeret>,
    },
    /// A vörösszem-automatika eredménye a háttérszálról (#598). A felület csak akkor fogadja el,
    /// ha a kép, az útvonal és a keresési sorszám is ugyanaz, mint a kéréskor, és az eszköz
    /// még nyitva van.
    VorosszemAuto {
        id: usize,
        foto: PathBuf,
        sorszam: u64,
        eredmeny: crate::szerkeszto_munkas::VorosszemAutoEredmeny,
    },
    /// A beállításfájlból háttérben beolvasott egyéni vágási képarányok (#552).
    VagasEgyeniAranyok {
        lista: Vec<crate::vagas_arany::EgyeniArany>,
        torles_kihagyva: bool,
        last_ratio_key: String,
    },
    DiavetitesKep {
        ut: PathBuf,
        generacio: u64,
        kep: Option<Pixelek>,
    },
    /// A diavetítés alatti csillag és forgatás eseményei (#987).
    DiavetitesIras(crate::diavetites_felulet::IrasEredmeny),
    /// A sérült kép észlelése és elrejtésének eredménye (#987).
    Serult(crate::serult_kep::SerultUzenet),
    Indulo(Result<InduloAdat, String>),
    InduloBeallitas(InduloBeallitas),
    RejtettJelszo(crate::gyujtemeny_jelszo::Valasz),
    RejtettJelszoCsere(crate::gyujtemeny_jelszo::JelszoParbeszed),
    NezetAdat {
        rendezesi_sorok: Vec<MappaRendezesiSor>,
    },
    /// Az állapotsor képenkénti adatai a friss indexből.
    AllapotAdatok {
        /// `None`, ha az index nem volt olvasható: a felület a korábbi adatokkal marad.
        adatok: Option<AllapotAdatok>,
        /// Hány adatkérésre felel ez a válasz; az induló beolvasásé nulla.
        kerelmek: usize,
    },
    Csillagok {
        kepek: HashSet<PathBuf>,
    },
    /// A mappák `[Picasa]/description` leírásai és gyűjtemény-besorolásai, mappaútvonal szerint.
    MappaLeirasok {
        leirasok: HashMap<PathBuf, String>,
        kategoriak: crate::felulet::oldalsav_felulet::gyujtemenyek::kovetes::MappaKategoriak,
    },
    /// A mappaleírás háttérbeli mentésének eredménye.
    MappaLeirasMentve {
        mappa: PathBuf,
        eredmeny: Result<String, String>,
    },
    /// A képaláírás háttérbeli mentésének eredménye (#610).
    FeliratMentes(crate::kepalairas_mentes::Mentve),
    /// Az albumlista; az induló üzenet hozza a mappafigyelőnek szánt forrást is.
    AlbumAdat(AlbumLista, Option<AlbumForras>),
    /// Három egymás utáni indexhiba után, az index frissítése nélkül összeállított albumlista.
    AlbumAdatIndexNelkul(AlbumLista),
    /// A háttérből újraolvasott rejtettmappa- és rejtettkép-útvonalak.
    RejtettMappak(Result<crate::albumok_olvasas::RejtettAdatok, String>),
    Valtozasok {
        valtozasok: Valtozasok,
        mappak: Vec<Mappa>,
    },
    AktivMappaEltunt(PathBuf),
    MappakUjratoltes(Vec<Mappa>),
    MappaDatumok(Vec<MappaRendezesiSor>), // a figyelő friss indexének mappadátumai (#1112)
    /// A Mappakezelőben mentett kizárás feloldott mappái (#535).
    Kizaras(picasa::KizartMappak),
    /// Az olvasatlan jelölés háttérbeli törlésének eredménye az indexben (#502).
    OlvasottraAllitva(Result<bool, String>),
    /// A sikeres indexfrissítés után olvasatlan mappák listája.
    OlvasatlanMappak(HashSet<PathBuf>),
    ElerhetetlenMappak(HashSet<PathBuf>),
    /// A keresés válasza: a rácsban látszó képek útvonalai, `None` a teljes képtár.
    Kereses {
        sorszam: u64,
        talalat: Result<Option<HashSet<PathBuf>>, String>,
    },
    /// A színbesorolás haladása (#455).
    Szinindex(SzinindexJel),
}

/// Az index fájlneve a gyorstárban.
pub const INDEX_FAJL: &str = "index.sqlite";

/// A bal oldalsáv induló környezete, háttérszálon összegyűjtve.
#[derive(Default)]
pub struct InduloBeallitas {
    pub tarolt: TaroltMappalistaAdat,
    pub rendszer_mappak: RendszerMappak,
    /// Az egyszerűsített fa rendszermappái a spec sorrendjében.
    pub fa_rendszermappak: Vec<String>,
    pub figyelt_gyokerek: Vec<String>,
    /// A Mappakezelőben kizárt mappák: az oldalsáv ezeket és az alfáikat nem mutatja, hacsak
    /// nincs alattuk közelebbi befoglaló bejegyzés (#662).
    pub kizart_gyokerek: Vec<String>,
    /// A láthatóság befoglaló bejegyzései feloldva: a képtár gyökere, a figyelt mappák és a
    /// scanlist "Keresés mindig" és "Keresés egyszer" mappái (#662).
    pub befoglalo_gyokerek: Vec<String>,
    /// A rendszer dupla kattintási ideje a néző egykattintásos kilépéséhez (#874).
    pub dupla_kattintas_ms: Option<i64>,
    /// A rendszer dupla kattintási távolsága képpontban a videó kilépéséhez (#1099).
    pub dupla_kattintas_tavolsag: Option<i64>,
}

pub struct InduloAdat {
    pub mappak: Vec<Mappa>,
    pub arc_kesz_kulcsok: HashSet<String>,
}

/// A rejtett mappák listáját az indexből és a könyvtár ini-fájljaiból frissíti.
pub(crate) fn indit_rejtett_mappak_ujraolvasast_mappakkal(
    gyorstar: PathBuf,
    mappak: Vec<Mappa>,
    ki: Sender<Eredmeny>,
) {
    std::thread::spawn(move || {
        prioritas::sajat_szal(prioritas::HATTER);
        let adatok =
            crate::albumok_olvasas::rejtett_adatok_ujraolvasasa_mappakkal(&gyorstar, &mappak);
        let _ = ki.send(Eredmeny::RejtettMappak(adatok));
    });
}

#[derive(Default)]
pub struct ArcSzamlalo {
    pub kesz: AtomicUsize,
    pub osszes: AtomicUsize,
}

/// A mappafa és az arcnapló lemezolvasását háttérszálon végzi.
#[cfg(test)]
pub fn indit_indulo_beolvasas(gyoker: PathBuf, arcnaplo_ut: PathBuf, ki: Sender<Eredmeny>) {
    indit_indulo_beolvasassal(ki, move || {
        let mappak = konyvtar::fa_beolvas(&gyoker);
        naplo(&format!(
            "beolvasas: {} mappa, {} kep",
            mappak.len(),
            mappak.iter().map(|m| m.fotok.len()).sum::<usize>()
        ));
        let arc_kesz_kulcsok = arcnaplo_beolvas(&arcnaplo_ut);
        Ok(InduloAdat {
            mappak,
            arc_kesz_kulcsok,
        })
    });
}

/// Az induló beolvasást a nézetbeállításokkal, rendszermappákkal és indexadatokkal együtt indítja.
pub fn indit_indulo_beolvasas_nezetre(
    gyoker: PathBuf,
    gyorstar: PathBuf,
    arcnaplo_ut: PathBuf,
    ki: Sender<Eredmeny>,
) {
    indit_indulo_beolvasas_csak_gyokerrel(gyoker, gyorstar, arcnaplo_ut, ki, false);
}

/// Mint az előző; `csak_gyoker` esetén (parancssori gyökér, PicasaPy `_resolve_roots`) a mentett
/// figyelt mappák nem olvasódnak a gyökér mellett.
pub fn indit_indulo_beolvasas_csak_gyokerrel(
    gyoker: PathBuf,
    gyorstar: PathBuf,
    arcnaplo_ut: PathBuf,
    ki: Sender<Eredmeny>,
    csak_gyoker: bool,
) {
    let beallitas_ki = ki.clone();
    indit_indulo_beolvasassal(ki, move || {
        let beallitas = figyelt_gyokerek::indulo_beallitas(&gyorstar, &gyoker);
        let beallitas = if csak_gyoker {
            figyelt_gyokerek::csak_a_gyokerre(beallitas, &gyoker)
        } else {
            beallitas
        };
        // a gyökérjelöltek a befoglaló bejegyzések: a figyelt és a scanlistben befoglalt mappák
        let (jeloltek, kizart) = (
            beallitas.befoglalo_gyokerek.clone(),
            beallitas.kizart_gyokerek.clone(),
        );
        let _ = beallitas_ki.send(Eredmeny::InduloBeallitas(beallitas));

        let kizart = figyelt_gyokerek::kizart_a_sajat_adatmappaval(&kizart, &gyorstar);
        let mut mappak =
            figyelt_gyokerek::fa_beolvas_figyelt_gyokerekkel(&gyoker, &jeloltek, &kizart);
        mappak.extend(indexbol_megtartott_mappak(&gyorstar, &jeloltek, &kizart, &mappak));
        mappak.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
        naplo(&format!(
            "beolvasas: {} mappa, {} kep",
            mappak.len(),
            mappak.iter().map(|m| m.fotok.len()).sum::<usize>()
        ));
        let mut albumok = AlbumForras::uj_gyokerrel(&gyorstar, &gyoker);
        let (rendezesi_sorok, albumlista, csillagos_kepek) = albumok.olvas(&mappak);
        // az induló mappák előtt megy, hogy a sáv már az első rajznál dátumot írjon
        let _ = beallitas_ki.send(Eredmeny::AllapotAdatok {
            adatok: Some(allapot_adatok_indexbol(&gyorstar)),
            kerelmek: 0,
        });
        let _ = beallitas_ki.send(Eredmeny::Csillagok {
            kepek: csillagos_kepek,
        });
        let _ = beallitas_ki.send(mappa_leirasok_olvas(&mappak, Some(&gyorstar.join(INDEX_FAJL))));
        let _ = beallitas_ki.send(Eredmeny::AlbumAdat(albumlista, Some(albumok)));
        let _ = beallitas_ki.send(Eredmeny::NezetAdat { rendezesi_sorok });
        let _ = beallitas_ki.send(Eredmeny::ElerhetetlenMappak(elerhetetlen_mappak(&mappak)));

        let arc_kesz_kulcsok = arcnaplo_beolvas(&arcnaplo_ut);
        Ok(InduloAdat {
            mappak,
            arc_kesz_kulcsok,
        })
    });
}

fn arcnaplo_beolvas(ut: &Path) -> HashSet<String> {
    std::fs::read_to_string(ut)
        .map(|tartalom| {
            tartalom
                .lines()
                .filter_map(|sor| sor.rsplit_once('\t').map(|(kulcs, _)| kulcs.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn arckeresesbol_kimarad(foto: &Foto, feldolgozott: &HashSet<String>) -> bool {
    feldolgozott.contains(&arcnaplo::kulcs(&foto.ut, foto.meret, foto.mtime_ns))
}

fn indit_indulo_beolvasassal<F>(ki: Sender<Eredmeny>, olvaso: F)
where
    F: FnOnce() -> Result<InduloAdat, String> + Send + 'static,
{
    std::thread::spawn(move || {
        let eredmeny = catch_unwind(AssertUnwindSafe(|| {
            prioritas::sajat_szal(prioritas::HATTER);
            olvaso()
        }))
        .unwrap_or_else(|_| Err("Az induló képtár beolvasása váratlanul leállt.".to_string()));
        let _ = ki.send(Eredmeny::Indulo(eredmeny));
    });
}

pub fn indit_belyegkep_szalak(
    db: usize,
    munkak: &Arc<Sorban<Munka>>,
    ki: &Sender<Eredmeny>,
    gyorstar: &std::path::Path,
) {
    let szerkesztesek = Arc::new(Szerkesztesek::uj());
    belyeg_szerkesztes::indit_figyelo(Arc::downgrade(&szerkesztesek), Arc::clone(munkak));
    for _ in 0..db {
        let (munkak, ki, gyorstar) = (Arc::clone(munkak), ki.clone(), gyorstar.to_path_buf());
        let szerkesztesek = Arc::clone(&szerkesztesek);
        std::thread::spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            loop {
                let Munka { id, foto, mutat } = munkak.kivesz();
                let szerkesztes = szerkesztesek.olvas(&foto.ut);
                if mutat {
                    szerkesztesek.figyel(id, &foto, &szerkesztes);
                } else if belyeg_szerkesztes::gyorstar_ut(&foto, &gyorstar, &szerkesztes).exists() {
                    continue;
                }
                let kep = belyeg_szerkesztes::belyegkep_szerkesztve(
                    &foto,
                    &gyorstar,
                    &szerkesztes,
                    naplo,
                )
                .map_err(|e| naplo(&format!("belyegkep-hiba: {e}")))
                .ok();
                if !mutat {
                    continue;
                }
                let ut = foto.ut.clone();
                let szerkesztett = szerkesztes.van_szerkesztese();
                let serult = kep.is_none() && crate::serult_kep::forras_serult(&ut);
                let elkuldve =
                    szerkesztesek.ha_ervenyes(&ut, szerkesztes.kulcs(), szerkesztett, || {
                        ki.send(Eredmeny::Belyegkep {
                            id,
                            foto,
                            kep,
                            szerkesztett,
                        })
                        .is_ok()
                    });
                crate::serult_kep::jelent(&ki, serult && elkuldve == Some(true), ut);
                // a felület bezárult
                if elkuldve == Some(false) {
                    break;
                }
            }
        });
    }
}

fn betolt_naplozva(modell: &std::path::Path) -> Result<Detektor, String> {
    match Detektor::betolt(modell) {
        Ok(detektor) => {
            naplo("arckereses: YuNet (ONNX Runtime, 1 szal)");
            Ok(detektor)
        }
        Err(hiba) => {
            naplo(&format!("arckereses kikapcsolva: {hiba}"));
            Err(hiba)
        }
    }
}

/// Egy szál a legalacsonyabb prioritással; a modellt az első képnél tölti be.
pub fn indit_arckereso(
    modell: PathBuf,
    naploja: PathBuf,
    szamlalo: Arc<ArcSzamlalo>,
) -> Sender<Foto> {
    let (ki, be) = mpsc::channel::<Foto>();
    std::thread::spawn(move || {
        prioritas::sajat_szal(prioritas::LEGALACSONYABB);
        let mut detektor: Option<Result<Detektor, String>> = None;
        let mut arcok = 0;
        let mut kezdet = Instant::now();
        for foto in be {
            let d = detektor.get_or_insert_with(|| {
                kezdet = Instant::now();
                betolt_naplozva(&modell)
            });
            if let Ok(d) = d {
                match d.arcok_szama(&foto.ut) {
                    Ok(n) => {
                        arcok += n;
                        if let Err(e) =
                            arcnaplo::hozzafuz(&naploja, &foto.ut, foto.meret, foto.mtime_ns, n)
                        {
                            naplo(&format!("arcnaplo-hiba: {e}"));
                        }
                    }
                    Err(e) => naplo(&format!("arckeresesi hiba: {e}")),
                }
            }
            let kesz = szamlalo.kesz.fetch_add(1, Ordering::SeqCst) + 1;
            if kesz == szamlalo.osszes.load(Ordering::SeqCst) {
                naplo(&format!(
                    "arckereses utolerte: {kesz} kep, {arcok} arc, {:.1} s ota",
                    kezdet.elapsed().as_secs_f64()
                ));
            }
        }
    });
    ki
}

const MAPPAFIGYELO_UTEM: Duration = Duration::from_secs(1);

/// A megtalált mappákat kiegészíti az olvashatatlan adatú képeik előző rekordjával, mint a
/// PicasaPy fotótakarítása; az előzőleg nem látott hibás kép nem jelenik meg (#316).
fn hibas_kepek_megtartasaval(
    mappak: Vec<Mappa>,
    elozo: &[Mappa],
    hibas_kepek: &[PathBuf],
) -> Vec<Mappa> {
    if hibas_kepek.is_empty() {
        return mappak;
    }
    let hibas: HashSet<&Path> = hibas_kepek.iter().map(PathBuf::as_path).collect();
    let mut potlando: HashMap<&Path, Vec<Foto>> = HashMap::new();
    for foto in elozo.iter().flat_map(|mappa| &mappa.fotok) {
        if let Some(szulo) = foto
            .ut
            .parent()
            .filter(|_| hibas.contains(foto.ut.as_path()))
        {
            potlando.entry(szulo).or_default().push(foto.clone());
        }
    }
    mappak
        .into_iter()
        .map(|mappa| {
            let Some(regiek) = potlando.remove(mappa.ut.as_path()) else {
                return mappa;
            };
            let mut fotok = mappa.fotok;
            fotok.extend(regiek);
            fotok.sort_by(|a, b| a.ut.cmp(&b.ut));
            // a pótlás után is a tárolt kézi sorrend áll (#935)
            pr_scan::kezi_sorrend(&mappa.ut, &mut fotok);
            Mappa { fotok, ..mappa }
        })
        .collect()
}

/// A bejárásból kimaradt korábbi mappák közül az előző képtár-részlettel egészíti ki azokat,
/// amelyek nem olvasható részfában vannak, vagy most leválasztottnak látszanak, mint a PicasaPy
/// takarítása; a megtalált mappák hibás képeit a [`hibas_kepek_megtartasaval`] pótolja (#316).
pub(super) fn mappak_egyesitese(elozo: &[Mappa], bejaras: Bejaras) -> Vec<Mappa> {
    let mut mappak = hibas_kepek_megtartasaval(bejaras.mappak, elozo, &bejaras.olvashatatlan_kepek);
    let megtartott = {
        let talalt: HashSet<&Path> = mappak.iter().map(|mappa| mappa.ut.as_path()).collect();
        elozo
            .iter()
            .filter(|regi| !talalt.contains(regi.ut.as_path()))
            .filter(|regi| {
                let ismeretlen = bejaras.olvashatatlan_mappak.iter()
                    .any(|ut| regi.ut.starts_with(ut));
                (ismeretlen
                    || pr_scan::levalasztottnak_latszik(&regi.ut)
                    || regi.ut.ancestors().skip(1).any(pr_scan::ures_csatolasi_pont))
                    && !atnevezett_testver_miatt_kikerul(regi)
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    mappak.extend(megtartott);
    mappak.sort_by(|a, b| a.ut.cmp(&b.ut));
    mappak
}

/// Egy watcher-pollt futtat; üres változásnál nem küld eredményt.
fn mappafigyelo_lepes(
    gyoker: &std::path::Path,
    elozo: &mut Vec<Mappa>,
    ismert: &mut HashSet<PathBuf>,
    ki: &Sender<Eredmeny>,
) -> Option<bool> {
    let mut emlek = egyszeri::FigyeloEmlek::uj(std::mem::take(ismert));
    let eredmeny = mappafigyelo_lepes_kizarasokkal(gyoker, &[], &[], elozo, &mut emlek, ki);
    *ismert = emlek.ismert;
    eredmeny
}

/// A gyökéren kívüli, még be nem olvasott `egyszeriek` beolvasódnak, a már beolvasottak korábbi
/// állapota marad a törölt képek és mappák nélkül, a leválasztott köteté változatlanul; változáskor
/// a beolvasottak is újra olvasódnak (#747).
fn mappafigyelo_lepes_kizarasokkal(
    gyoker: &std::path::Path,
    kizart: &[PathBuf],
    egyszeriek: &[PathBuf],
    elozo: &mut Vec<Mappa>,
    emlek: &mut egyszeri::FigyeloEmlek,
    ki: &Sender<Eredmeny>,
) -> Option<bool> {
    let gyoker = figyelt_gyokerek::feloldott_gyoker(gyoker);
    let kizart = kizart
        .iter()
        .map(|ut| figyelt_gyokerek::feloldott_utvonal(ut))
        .collect::<Vec<_>>();
    let feloldott = figyelt_gyokerek::feloldott_utvonal(&gyoker);
    // a még be nem olvasott egyszeri mappa beolvasódik, a már beolvasott korábbi állapota marad;
    // változáskor az utóbbi is újraolvasódik, hogy a közben mentett kép megjelenjen (#747)
    let regiek = emlek.parancssori_regiek(egyszeriek);
    let kor = |ujraolvas: bool| {
        let bejaras = pr_scan::fa_beolvas_hibaval_kizarasokkal(&gyoker, &kizart);
        let mut mappak = mappak_egyesitese(elozo, bejaras);
        let (reszlet, kihagyva) = egyszeri::egyszeri_reszlet(
            emlek, egyszeriek, &regiek, elozo, ujraolvas, &feloldott, &kizart,
        );
        let talalt: HashSet<PathBuf> = mappak.iter().map(|mappa| mappa.ut.clone()).collect();
        mappak.extend(
            reszlet
                .into_iter()
                .filter(|mappa| !talalt.contains(&mappa.ut)),
        );
        mappak.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
        mappak.dedup_by(|bal, jobb| bal.ut == jobb.ut);
        emlek.torolteket_elhagy(&mut mappak);
        (mappak, kihagyva)
    };
    let (mut mappak, kihagyva) = kor(false);
    let szabaly = pr_scan::Lathatosag::uj([feloldott.clone()], kizart.clone());
    if figyelt_gyokerek::kizaras_kiuritene(elozo, &mappak, &szabaly) {
        emlek.feljegyez(egyszeriek, elozo, &mappak);
        return Some(false);
    }
    if kihagyva && !pr_scan::kulonbseg(elozo, &mappak).ures() {
        mappak = kor(true).0;
        if figyelt_gyokerek::kizaras_kiuritene(elozo, &mappak, &szabaly) {
            emlek.feljegyez(egyszeriek, elozo, &mappak);
            return Some(false);
        }
    }
    emlek.feljegyez(egyszeriek, elozo, &mappak);
    let valtozasok = pr_scan::kulonbseg(elozo, &mappak).meglet_ellenorzessel();
    if valtozasok.ures() {
        return Some(false);
    }
    for al in konyvtar::almappak(&gyoker) {
        if emlek.ismert.insert(al.clone()) {
            let kep_db = mappak
                .iter()
                .filter(|mappa| mappa.ut.starts_with(&al))
                .map(|mappa| mappa.fotok.len())
                .sum::<usize>();
            naplo(&format!("uj mappa: {} ({kep_db} kep)", al.display()));
        }
    }
    naplo(&format!(
        "mappavaltozas: +{} mappa, -{} mappa, +{} kep, -{} kep, {} modosult",
        valtozasok.uj_mappak.len(),
        valtozasok.megszunt_mappak.len(),
        valtozasok.uj_kepek.len(),
        valtozasok.megszunt_kepek.len(),
        valtozasok.modosult_kepek.len()
    ));
    let kovetkezo = mappak.clone();
    ki.send(Eredmeny::Valtozasok { valtozasok, mappak }).ok()?;
    *elozo = kovetkezo;
    Some(true)
}

pub(crate) fn mappafigyelo_lepes_gyorstarral(
    gyoker: &std::path::Path,
    gyorstar: &std::path::Path,
    elozo: &mut Vec<Mappa>,
    emlek: &mut egyszeri::FigyeloEmlek,
    ki: &Sender<Eredmeny>,
) -> Option<bool> {
    let scanlista = beallitas_tar::scanlista_beolvas(gyorstar);
    let kizart = figyelt_gyokerek::kizart_a_sajat_adatmappaval(&scanlista.excluded, gyorstar);
    let kizart = kizart.into_iter().map(PathBuf::from).collect::<Vec<_>>();
    let egyszeriek = figyelt_gyokerek::kulso_egyszeriek(
        &figyelt_gyokerek::feloldott_gyoker(gyoker),
        &[],
        &scanlista.scanned,
        &kizart
            .iter()
            .map(|ut| figyelt_gyokerek::feloldott_utvonal(ut))
            .collect::<Vec<_>>(),
    );
    mappafigyelo_lepes_kizarasokkal(gyoker, &kizart, &egyszeriek, elozo, emlek, ki)
}

fn mappafigyelo_futas(
    prioritas: impl FnOnce(),
    mut varakozas: impl FnMut(Duration),
    mut lepes: impl FnMut() -> Option<bool>,
) {
    prioritas();
    loop {
        varakozas(MAPPAFIGYELO_UTEM);
        if lepes().is_none() {
            return;
        }
    }
}

/// Másodpercenként teljes bejárást hasonlít össze a legutóbbi állapottal, és a képek vagy az
/// ini-fájlok változására friss albumlistát is küld; a visszaadott jelző mutatja, ha éppen olvas.
pub fn indit_mappafigyelo(
    gyoker: PathBuf,
    ismert: HashSet<PathBuf>,
    elozo: Vec<Mappa>,
    ki: Sender<Eredmeny>,
    albumok: Option<AlbumForras>,
) -> Arc<OlvasasJelzo> {
    indit_mappafigyelot(gyoker, None, ismert, elozo, ki, albumok)
}

/// A parancssori gyökér figyelője a mentett scanlistet is érvényesíti.
pub(crate) fn indit_mappafigyelot_gyorstarral(
    gyoker: PathBuf,
    gyorstar: PathBuf,
    ismert: HashSet<PathBuf>,
    elozo: Vec<Mappa>,
    ki: Sender<Eredmeny>,
    albumok: Option<AlbumForras>,
) -> Arc<OlvasasJelzo> {
    indit_mappafigyelot(gyoker, Some(gyorstar), ismert, elozo, ki, albumok)
}

fn indit_mappafigyelot(
    mut gyoker: PathBuf,
    gyorstar: Option<PathBuf>,
    ismert: HashSet<PathBuf>,
    mut elozo: Vec<Mappa>,
    ki: Sender<Eredmeny>,
    mut albumok: Option<AlbumForras>,
) -> Arc<OlvasasJelzo> {
    let mut emlek = egyszeri::FigyeloEmlek::uj(ismert);
    let mut elerhetetlen = ElerhetetlenFigyelo::uj();
    indit_figyeloszalat_jelzovel(move |jelzo| {
        // a zár a lépés végéig él: mappaáthelyezés közben a figyelő nem lép (#937)
        let mut athelyezesek = jelzo.athelyezes_zar();
        figyelo_atirasa(
            &mut athelyezesek,
            &mut gyoker,
            &mut elozo,
            &mut emlek.ismert,
        );
        let volt_aktiv = jelzo
            .aktiv_mappa()
            .is_some_and(|ut| elozo.iter().any(|m| m.ut.starts_with(&ut)));
        emlek.torolt = jelzo.torolt_mappak();
        emlek.kert_atvetele(jelzo.ujraolvasando_elvesz());
        let valtozott = match gyorstar.as_deref() {
            Some(gyorstar) => {
                mappafigyelo_lepes_gyorstarral(&gyoker, gyorstar, &mut elozo, &mut emlek, &ki)?
            }
            None => mappafigyelo_lepes(&gyoker, &mut elozo, &mut emlek.ismert, &ki)?,
        };
        picasa::ures_aktiv_ellenorzese(jelzo, volt_aktiv, &elozo, &ki)?;
        albumfrissites_kuldese(albumok.as_mut(), &mut elerhetetlen, &elozo, valtozott, &ki)?;
        Some(valtozott)
    })
}

/// A figyelő szála: minden lépése alatt, az eredmény elküldéséig, olvasást jelez.
#[cfg(test)]
pub fn indit_figyeloszalat(
    mut lepes: impl FnMut() -> Option<bool> + Send + 'static,
) -> Arc<OlvasasJelzo> {
    indit_figyeloszalat_jelzovel(move |_| lepes())
}

/// A lépés paraméterként kapja a jelzőt, így arra csak a hívó és a szál hivatkozik.
pub(crate) fn indit_figyeloszalat_jelzovel(
    mut lepes: impl FnMut(&OlvasasJelzo) -> Option<bool> + Send + 'static,
) -> Arc<OlvasasJelzo> {
    let jelzo = Arc::new(OlvasasJelzo::default());
    let sajat = Arc::clone(&jelzo);
    std::thread::spawn(move || {
        mappafigyelo_futas(
            || prioritas::sajat_szal(prioritas::HATTER),
            std::thread::sleep,
            || {
                let _olvasas = sajat.indul(Instant::now());
                lepes(&sajat)
            },
        );
        sajat.figyelo_leallit();
    });
    jelzo
}

#[cfg(test)]
#[path = "munkasok_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "munkasok_valtozas_tesztek.rs"]
mod valtozas_tesztek;
