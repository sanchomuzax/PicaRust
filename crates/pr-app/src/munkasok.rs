//! Háttérszálak: bélyegképek (magonként egy), egy arckereső és egy mappafigyelő.

use crate::albumlista::AlbumLista;
use crate::albumok_olvasas::AlbumForras;
use crate::beallitas_tar::{self, TaroltMappalistaAdat};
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
#[path = "munkasok_figyelt_gyokerek.rs"]
pub(crate) mod figyelt_gyokerek;
#[path = "kereso_szal.rs"]
mod kereso_szal;
#[path = "konyvtar.rs"]
mod konyvtar;
pub use crate::tipusok::{Foto, Mappa};
pub use kereso_szal::{indit_kereso, KeresoKeres};
#[path = "munkasok_allapot.rs"]
mod allapot;
pub use allapot::AllapotAdatok;
use allapot::{allapot_adatok, allapot_adatok_indexbol};
use pr_faces::arc::Detektor;
use pr_faces::arcnaplo;
use pr_index::mappa_rendezes::MappaRendezesiSor;
use pr_scan::{Bejaras, Valtozasok};
use pr_thumbs::belyegkep::{self, Pixelek};

pub struct Munka {
    pub id: usize,
    pub foto: Foto,
    /// Igaz, ha a képpontok a felületre kellenek; hamis, ha csak a gyorstár készüljön.
    pub mutat: bool,
}

pub enum Eredmeny {
    Belyegkep {
        id: usize,
        foto: Foto,
        kep: Option<Pixelek>,
    },
    Nagy {
        id: usize,
        foto: Foto,
        kep: Option<Pixelek>,
    },
    Indulo(Result<InduloAdat, String>),
    InduloBeallitas(InduloBeallitas),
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
    /// Az albumlista; az induló üzenet hozza a mappafigyelőnek szánt forrást is.
    AlbumAdat(AlbumLista, Option<AlbumForras>),
    Valtozasok {
        valtozasok: Valtozasok,
        mappak: Vec<Mappa>,
    },
    /// A keresés válasza: a rácsban látszó képek útvonalai, `None` a teljes képtár.
    Kereses {
        sorszam: u64,
        talalat: Result<Option<HashSet<PathBuf>>, String>,
    },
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
    /// A Mappakezelőben kizárt mappák: az oldalsáv ezeket és az alfáikat nem mutatja.
    pub kizart_gyokerek: Vec<String>,
}

pub struct InduloAdat {
    pub mappak: Vec<Mappa>,
    pub arc_kesz_kulcsok: HashSet<String>,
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
    let beallitas_ki = ki.clone();
    indit_indulo_beolvasassal(ki, move || {
        let tarolt = beallitas_tar::beolvas(&gyorstar);
        let rendszer_mappak = beallitas_tar::rendszermappak_feloldasa();
        let figyelt_gyokerek = beallitas_tar::figyelt_gyokerek_beolvas(&gyorstar, &gyoker);
        let _ = beallitas_ki.send(Eredmeny::InduloBeallitas(InduloBeallitas {
            tarolt,
            rendszer_mappak,
            fa_rendszermappak: beallitas_tar::fa_rendszermappak(),
            figyelt_gyokerek: figyelt_gyokerek.clone(),
            kizart_gyokerek: beallitas_tar::scanlista_beolvas(&gyorstar).excluded,
        }));

        let mappak = figyelt_gyokerek::fa_beolvas_figyelt_gyokerekkel(&gyoker, &figyelt_gyokerek);
        naplo(&format!(
            "beolvasas: {} mappa, {} kep",
            mappak.len(),
            mappak.iter().map(|m| m.fotok.len()).sum::<usize>()
        ));
        let mut albumok = AlbumForras::uj(&gyorstar);
        let (rendezesi_sorok, albumlista, csillagos_kepek) = albumok.olvas(&mappak);
        let _ = beallitas_ki.send(Eredmeny::NezetAdat { rendezesi_sorok });
        // az induló mappák előtt megy, hogy a sáv már az első rajznál dátumot írjon
        let _ = beallitas_ki.send(Eredmeny::AllapotAdatok {
            adatok: Some(allapot_adatok_indexbol(&gyorstar)),
            kerelmek: 0,
        });
        let _ = beallitas_ki.send(Eredmeny::Csillagok {
            kepek: csillagos_kepek,
        });
        let _ = beallitas_ki.send(Eredmeny::AlbumAdat(albumlista, Some(albumok)));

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
    for _ in 0..db {
        let (munkak, ki, gyorstar) = (Arc::clone(munkak), ki.clone(), gyorstar.to_path_buf());
        std::thread::spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            loop {
                let Munka { id, foto, mutat } = munkak.kivesz();
                if !mutat
                    && belyegkep::gyorstar_ut(&gyorstar, &foto.ut, foto.meret, foto.mtime_ns)
                        .exists()
                {
                    continue;
                }
                let kep = belyegkep::betolt_vagy_keszit(
                    &foto.ut,
                    foto.meret,
                    foto.mtime_ns,
                    &gyorstar,
                    naplo,
                )
                .map_err(|e| naplo(&format!("belyegkep-hiba: {e}")))
                .ok();
                if mutat && ki.send(Eredmeny::Belyegkep { id, foto, kep }).is_err() {
                    break;
                }
            }
        });
    }
}

/// A megnyitott kép külön szálon dekódolódik, hogy ne várjon a háttérmunka mögött.
pub fn nagy_kep(id: usize, foto: Foto, ki: Sender<Eredmeny>) {
    std::thread::spawn(move || {
        let kep: Option<Pixelek> = belyegkep::dekodol(&foto.ut, 960)
            .map(|k| belyegkep::kicsinyit(k, 1024, 768).into())
            .map_err(|e| naplo(&format!("kepnyitasi hiba: {e}")))
            .ok();
        // ha a program közben bezárult, nincs kinek küldeni
        let _ = ki.send(Eredmeny::Nagy { id, foto, kep });
    });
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
            Mappa { fotok, ..mappa }
        })
        .collect()
}

/// A bejárásból kimaradt korábbi mappák közül az előző képtár-részlettel egészíti ki azokat,
/// amelyek nem olvasható részfában vannak, vagy most leválasztottnak látszanak, mint a PicasaPy
/// takarítása; a megtalált mappák hibás képeit a [`hibas_kepek_megtartasaval`] pótolja (#316).
fn mappak_egyesitese(elozo: &[Mappa], bejaras: Bejaras) -> Vec<Mappa> {
    let mut mappak = hibas_kepek_megtartasaval(bejaras.mappak, elozo, &bejaras.olvashatatlan_kepek);
    let megtartott = {
        let talalt: HashSet<&Path> = mappak.iter().map(|mappa| mappa.ut.as_path()).collect();
        elozo
            .iter()
            .filter(|regi| !talalt.contains(regi.ut.as_path()))
            .filter(|regi| {
                let ismeretlen_reszfa = bejaras
                    .olvashatatlan_mappak
                    .iter()
                    .any(|ismeretlen| regi.ut.starts_with(ismeretlen));
                ismeretlen_reszfa || pr_scan::levalasztottnak_latszik(&regi.ut)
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
    let mappak = mappak_egyesitese(elozo, pr_scan::fa_beolvas_hibaval(gyoker));
    let valtozasok = pr_scan::kulonbseg(elozo, &mappak);
    if valtozasok.ures() {
        return Some(false);
    }
    for al in konyvtar::almappak(gyoker) {
        if ismert.insert(al.clone()) {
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
/// ini-fájlok változására friss albumlistát is küld. A visszaadott jelző mutatja, ha éppen
/// olvas.
pub fn indit_mappafigyelo(
    gyoker: PathBuf,
    mut ismert: HashSet<PathBuf>,
    mut elozo: Vec<Mappa>,
    ki: Sender<Eredmeny>,
    mut albumok: Option<AlbumForras>,
) -> Arc<OlvasasJelzo> {
    indit_figyeloszalat(move || {
        let valtozott = mappafigyelo_lepes(&gyoker, &mut elozo, &mut ismert, &ki)?;
        let frissites = albumok.as_mut().and_then(|forras| {
            forras
                .frissites(&elozo, valtozott)
                .map(|lista| (lista, forras.csillagos_kepek()))
        });
        if let Some((lista, csillagos)) = frissites {
            ki.send(Eredmeny::Csillagok { kepek: csillagos }).ok()?;
            ki.send(Eredmeny::AlbumAdat(lista, None)).ok()?;
        }
        Some(valtozott)
    })
}

/// A figyelő szála: minden lépése alatt, az eredmény elküldéséig, olvasást jelez.
pub fn indit_figyeloszalat(
    mut lepes: impl FnMut() -> Option<bool> + Send + 'static,
) -> Arc<OlvasasJelzo> {
    let jelzo = Arc::new(OlvasasJelzo::default());
    let sajat = Arc::clone(&jelzo);
    std::thread::spawn(move || {
        mappafigyelo_futas(
            || prioritas::sajat_szal(prioritas::HATTER),
            std::thread::sleep,
            || {
                let _olvasas = sajat.indul(Instant::now());
                lepes()
            },
        );
        sajat.figyelo_leallit();
    });
    jelzo
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use image::{ImageFormat, Rgb, RgbImage};
    use std::path::Path;
    use std::time::Duration;

    struct ArcnaploTesztfajl(PathBuf);

    impl ArcnaploTesztfajl {
        fn uj(nev: &str) -> Result<Self, String> {
            let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .nth(2)
                .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?;
            let ut = munkafa.join(".tmp").join(format!(
                "picarust-arcnaplo-{nev}-{}.tsv",
                std::process::id()
            ));
            std::fs::create_dir_all(ut.parent().unwrap_or(munkafa))
                .map_err(|hiba| hiba.to_string())?;
            let _ = std::fs::remove_file(&ut);
            Ok(Self(ut))
        }
    }

    impl std::ops::Deref for ArcnaploTesztfajl {
        type Target = Path;

        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }

    impl Drop for ArcnaploTesztfajl {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    struct TesztMappa(PathBuf);

    impl TesztMappa {
        fn uj(nev: &str) -> Result<Self, String> {
            let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .nth(2)
                .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?
                .join(".tmp")
                .join(format!("picarust-{nev}-{}", std::process::id()));
            if gyoker.exists() {
                std::fs::remove_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
            }
            std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
            Ok(Self(gyoker))
        }
    }

    impl std::ops::Deref for TesztMappa {
        type Target = Path;

        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }

    impl Drop for TesztMappa {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn indulo_mappafa_es_arcnaplo_eredmenye_uzenetben_erkezik() -> Result<(), String> {
        let gyoker = TesztMappa::uj("indulo")?;
        let album = gyoker.join("album");
        std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
        std::fs::write(album.join("foto.jpg"), b"teszt").map_err(|hiba| hiba.to_string())?;
        let arcnaplo_ut = gyoker.join("arcok.tsv");
        std::fs::write(&arcnaplo_ut, "felismert\t0\n").map_err(|hiba| hiba.to_string())?;

        let (ki, be) = mpsc::channel();
        indit_indulo_beolvasas(gyoker.to_path_buf(), arcnaplo_ut, ki);
        let eredmeny = be
            .recv_timeout(Duration::from_secs(3))
            .map_err(|hiba| format!("nem erkezett meg az indulo eredmeny: {hiba}"))?;
        let Eredmeny::Indulo(Ok(InduloAdat {
            mappak,
            arc_kesz_kulcsok,
        })) = eredmeny
        else {
            return Err("nem az indulo mappak es arcnaplo erkezett meg".to_string());
        };

        assert_eq!(mappak.len(), 1);
        assert_eq!(mappak[0].nev, "album");
        assert!(arc_kesz_kulcsok.contains("felismert"));
        Ok(())
    }

    #[test]
    fn indulo_indexbetoltes_csillagot_es_albumot_is_tovabbit() -> Result<(), String> {
        let gyoker = TesztMappa::uj("csillag-album-indulo")?;
        let album_mappa = gyoker.join("album");
        std::fs::create_dir_all(&album_mappa).map_err(|hiba| hiba.to_string())?;
        let foto_ut = album_mappa.join("csillagos.png");
        RgbImage::from_pixel(8, 8, Rgb([120, 80, 40]))
            .save_with_format(&foto_ut, ImageFormat::Png)
            .map_err(|hiba| hiba.to_string())?;
        std::fs::write(
            album_mappa.join(".picasa.ini"),
            "[.album:teszt-album]\nname=Tesztalbum\ntoken=teszt-album\n\
             [csillagos.png]\nstar=yes\nalbums=teszt-album\n",
        )
        .map_err(|hiba| hiba.to_string())?;

        let gyorstar = gyoker.join("gyorstar");
        let (ki, be) = mpsc::channel();
        indit_indulo_beolvasas_nezetre(
            gyoker.to_path_buf(),
            gyorstar,
            gyoker.join("arcok.tsv"),
            ki,
        );

        let hatarido = Instant::now() + Duration::from_secs(3);
        let mut csillagok = None;
        let mut album_tagok = None;
        while (csillagok.is_none() || album_tagok.is_none()) && Instant::now() < hatarido {
            let maradek = hatarido.saturating_duration_since(Instant::now());
            let eredmeny = be
                .recv_timeout(maradek)
                .map_err(|hiba| format!("az induló indexadat nem érkezett meg: {hiba}"))?;
            match eredmeny {
                Eredmeny::Csillagok { kepek } => csillagok = Some(kepek),
                Eredmeny::AlbumAdat(lista, _) => {
                    album_tagok = Some(lista.lathato_tagok("]star"));
                }
                _ => {}
            }
        }

        assert_eq!(
            csillagok,
            Some(HashSet::from([foto_ut.clone()])),
            "a csillagútvonal az indexből jusson el a háttérüzenetbe"
        );
        assert_eq!(
            album_tagok,
            Some(vec![foto_ut]),
            "az albumforrás is maradjon bekötve az induló indexbetöltésbe"
        );
        Ok(())
    }

    #[test]
    fn arcnaplo_beolvas_hianyzo_fajlnal_ures_halmaz() -> Result<(), String> {
        let ut = ArcnaploTesztfajl::uj("hianyzik")?;

        assert!(!ut.exists());
        assert!(arcnaplo_beolvas(&ut).is_empty());
        Ok(())
    }

    #[test]
    fn arcnaplo_beolvas_kihagyja_a_tabulator_nelkuli_sort() -> Result<(), String> {
        let ut = ArcnaploTesztfajl::uj("sorok")?;
        let elso = arcnaplo::kulcs(Path::new("album/elso.jpg"), 12, 34);
        let masodik = arcnaplo::kulcs(Path::new("album/masodik.jpg"), 56, 78);
        std::fs::write(&*ut, format!("hibas sor\n{elso}\t2\n{masodik}\t0\n"))
            .map_err(|hiba| hiba.to_string())?;

        assert_eq!(arcnaplo_beolvas(&ut), HashSet::from([elso, masodik]));
        Ok(())
    }

    #[test]
    fn arcnaplo_hozzafuz_es_beolvas_korforgasa_megorizi_a_kulcsot() -> Result<(), String> {
        let ut = ArcnaploTesztfajl::uj("korforgas")?;
        let kep_ut = Path::new("album/foto.jpg");
        let vart = arcnaplo::kulcs(kep_ut, 123, 456);
        arcnaplo::hozzafuz(&ut, kep_ut, 123, 456, 3).map_err(|hiba| hiba.to_string())?;

        assert_eq!(arcnaplo_beolvas(&ut), HashSet::from([vart]));
        Ok(())
    }

    #[test]
    fn indulo_inditoja_visszater_a_beolvasas_befejezese_elott() -> Result<(), String> {
        let (elindult_ki, elindult_be) = mpsc::channel();
        let (folytatas_ki, folytatas_be) = mpsc::channel();
        let (indito_visszatert_ki, indito_visszatert_be) = mpsc::channel();
        let (eredmeny_ki, eredmeny_be) = mpsc::channel();

        let indito = std::thread::spawn(move || {
            indit_indulo_beolvasassal(eredmeny_ki, move || {
                let _ = elindult_ki.send(());
                let _ = folytatas_be.recv();
                Ok(InduloAdat {
                    mappak: Vec::new(),
                    arc_kesz_kulcsok: HashSet::new(),
                })
            });
            let _ = indito_visszatert_ki.send(());
        });

        elindult_be
            .recv_timeout(Duration::from_secs(3))
            .map_err(|hiba| format!("a cserelt beolvaso nem indult el: {hiba}"))?;
        let indito_visszatert = indito_visszatert_be
            .recv_timeout(Duration::from_secs(10))
            .is_ok();
        let _ = folytatas_ki.send(());
        indito
            .join()
            .map_err(|_| "az indito szal panikolt".to_string())?;
        assert!(
            indito_visszatert,
            "az indito hivas a beolvasas befejezese elott terjen vissza"
        );
        assert!(matches!(
            eredmeny_be.recv_timeout(Duration::from_secs(3)),
            Ok(Eredmeny::Indulo(Ok(_)))
        ));
        Ok(())
    }

    #[test]
    fn mar_feldolgozott_kep_kimarad_az_arckeresesbol() {
        let foto = Foto {
            ut: PathBuf::from("album/foto.jpg"),
            meret: 123,
            mtime_ns: 456,
        };
        let feldolgozott = HashSet::from([arcnaplo::kulcs(&foto.ut, foto.meret, foto.mtime_ns)]);

        assert!(arckeresesbol_kimarad(&foto, &feldolgozott));
        assert!(!arckeresesbol_kimarad(
            &Foto {
                ut: PathBuf::from("album/uj.jpg"),
                ..foto
            },
            &feldolgozott
        ));
    }

    #[test]
    fn indulo_hibanal_es_panikhataron_is_uzenetet_kuld() -> Result<(), String> {
        let (ki, be) = mpsc::channel();
        indit_indulo_beolvasassal(ki, || Err("teszt beolvasasi hiba".to_string()));
        assert!(matches!(
            be.recv_timeout(Duration::from_secs(3)),
            Ok(Eredmeny::Indulo(Err(hiba))) if hiba == "teszt beolvasasi hiba"
        ));

        let (ki, be) = mpsc::channel();
        indit_indulo_beolvasassal(ki, || -> Result<InduloAdat, String> {
            std::panic::resume_unwind(Box::new("tesztpanik"))
        });
        assert!(matches!(
            be.recv_timeout(Duration::from_secs(3)),
            Ok(Eredmeny::Indulo(Err(_)))
        ));
        Ok(())
    }

    #[test]
    fn hianyzo_modellnel_a_hattermunka_kereses_nelkul_folytatodik() -> Result<(), String> {
        let gyoker = TesztMappa::uj("arckereso")?;
        let kep_ut = gyoker.join("valodi-tesztkep.jpg");
        RgbImage::from_pixel(400, 300, Rgb([20, 40, 60]))
            .save_with_format(&kep_ut, ImageFormat::Jpeg)
            .map_err(|hiba| hiba.to_string())?;
        let foto = Foto {
            meret: std::fs::metadata(&kep_ut)
                .map_err(|hiba| hiba.to_string())?
                .len(),
            ut: kep_ut,
            mtime_ns: 0,
        };
        let gyorstar = gyoker.join("gyorstar");
        let belyeg_ut = belyegkep::gyorstar_ut(&gyorstar, &foto.ut, foto.meret, foto.mtime_ns);
        let azonosito = std::process::id();
        let naploja = gyoker.join(format!("arcok-{azonosito}.tsv"));

        let (belyeg_ki, belyeg_be) = mpsc::channel();
        let sor = Arc::new(Sorban::uj());
        sor.hatter([Munka {
            id: 41,
            foto: foto.clone(),
            mutat: true,
        }]);
        indit_belyegkep_szalak(1, &sor, &belyeg_ki, &gyorstar);

        let szamlalo = Arc::new(ArcSzamlalo::default());
        szamlalo.osszes.store(1, Ordering::SeqCst);
        let kuldo = indit_arckereso(
            gyoker.join(format!("nem-letezo-modell-{azonosito}.onnx")),
            naploja.clone(),
            Arc::clone(&szamlalo),
        );
        let vart_foto = foto.clone();
        kuldo.send(foto).map_err(|hiba| hiba.to_string())?;
        drop(kuldo);

        let belyeg = belyeg_be
            .recv_timeout(Duration::from_secs(3))
            .map_err(|hiba| format!("a belyegkep-munkas nem adott eredmenyt: {hiba}"))?;
        match belyeg {
            Eredmeny::Belyegkep {
                id: 41,
                foto: kapott,
                kep: Some(kep),
            } if kapott == vart_foto && (kep.szel, kep.mag) == (144, 108) => {}
            Eredmeny::Belyegkep { kep: None, .. } => {
                return Err("a belyegkep-munkas nem keszitett kepet".to_string())
            }
            Eredmeny::Belyegkep { kep: Some(kep), .. } => {
                return Err(format!("varatlan belyegkepmeret: {}x{}", kep.szel, kep.mag))
            }
            _ => return Err("a belyegkep-munkas varatlan eredmenyt adott".to_string()),
        }
        if !belyeg_ut.is_file() {
            return Err("a belyegkep-munkas nem mentette a gyorstarba a kepet".to_string());
        }

        let hatarido = Instant::now() + Duration::from_secs(3);
        while szamlalo.kesz.load(Ordering::SeqCst) == 0 && Instant::now() < hatarido {
            std::thread::sleep(Duration::from_millis(10));
        }
        if szamlalo.kesz.load(Ordering::SeqCst) != 1 {
            return Err("a hianyzo modell melletti munka nem fejezodott be".to_string());
        }
        assert!(
            !naploja.exists(),
            "a hianyzo modell mellett arckeresesi naplo keszult"
        );
        Ok(())
    }
}

#[cfg(test)]
#[path = "munkasok_valtozas_tesztek.rs"]
mod valtozas_tesztek;
