//! A Mappa áthelyezése a felületen (#937), háttérszálon, a bélyegkép-gyorstár átírása mellett.
use super::{AthelyezesKezelo, Szakasz};
use crate::athelyezes::mappa::vedett::{self, Vedett};
use crate::athelyezes::mappa::{atirt_ut, mappat_athelyez, MappaMuveletek};
use crate::beallitas_tar::{self, SCANLIST_FAJL};
use crate::belyeg_szerkesztes::{self, gyorstar_ut, Szerkesztesek};
use crate::felulet::oldalsav_felulet::utvonal_kodol;
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::felulet::Kezelo;
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::figyelt_gyokerek::{feloldott_gyoker, feloldott_utvonal};
use crate::munkasok::{Foto, Mappa, INDEX_FAJL};
use crate::picasa_atvetel_felulet::MappaValaszto;
use crate::szerkeszto_munkas::{MentesKapu, SzerkesztoMunkas};
use crate::ures_allapot::OlvasasJelzo;
use crate::{naplo, AppWindow, AthelyezesAllapot, HibasavAllapot};
use pr_index::Index;
use pr_thumbs::belyegkep;
use slint::ComponentHandle;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender, TryRecvError};
use std::sync::Arc;
use std::time::Duration;
pub(super) const KULCS_UTOLSO_CEL: &str = "Preferences/MoveFolderLastPath";
const VALASZTO_CIM: &str = "Mappa tallózása";
const NYUGTA_VARAKOZAS: Duration = Duration::from_secs(30);
/// A PicasaPy a mozgatás alatt nem vesz át új kérést (modális választó, a felület szálán futó
/// művelet); itt a felület él, ezért az elutasított kérés a hibasávon szól.
const UZENET_FOGLALT: &str = "Egy másik fájlművelet még tart. Próbáld újra, ha befejeződött.";
pub(super) const UZENET_BEOLVASAS: &str =
    "A képtár beolvasása még tart. Próbáld újra, ha befejeződött.";
pub(super) enum Uzenet {
    Valasztott(PathBuf),
    Semmi,
    Hiba(String),
    Kesz(Box<Kesz>),
}
pub(crate) struct Kesz {
    regi: PathBuf,
    uj: PathBuf,
    kivul: bool,
    horgony_marad: bool,
    maradek: Option<PathBuf>,
    /// Az index átírása után kell jelezni, addig a mappafigyelő áll.
    nyugta: Sender<()>,
}
struct Keres {
    forras: PathBuf,
    gyorstar: Option<PathBuf>,
    gyoker: PathBuf,
    figyelo: Arc<OlvasasJelzo>,
    valaszto: MappaValaszto,
    /// A választó után áll igazra: a kilépés ettől kezdve megvárja az áthelyezést.
    mozgat: Arc<AtomicBool>,
    irok: crate::mappa_muveletek::IroSzalak,
    csoportos_kesz: mpsc::Receiver<()>,
    /// A mentő szál kapuja: a tényleges mozgatás idejére zárva (#1135).
    kapu: MentesKapu,
}
/// A rendszer mappaválasztója; a záró elválasztó nélkül a `zenity` a szülőben nyílna.
fn rendszer_valaszto() -> MappaValaszto {
    Arc::new(|kiindulo: &str, cim: &str| {
        let elvalaszto = std::path::MAIN_SEPARATOR;
        let kiindulo = if kiindulo.ends_with(elvalaszto) {
            kiindulo.to_owned()
        } else {
            format!("{kiindulo}{elvalaszto}")
        };
        crate::picasa_atvetel_felulet::konyvtarvalaszto(&kiindulo, cim)
    })
}
fn szal(keres: Keres, ki: &Sender<Uzenet>) -> Uzenet {
    // a kezdőhely a megjegyzett cél, ha még mappa, különben maga az áthelyezendő mappa
    let kiindulo = keres
        .gyorstar
        .as_deref()
        .and_then(|gyorstar| beallitas_tar::ertek(gyorstar, KULCS_UTOLSO_CEL))
        .map(|tarolt| beallitas_tar::utvonal_dekodol(&tarolt))
        .filter(|tarolt| Path::new(tarolt).is_dir())
        .unwrap_or_else(|| keres.forras.to_string_lossy().into_owned());
    let cel = match (keres.valaszto)(&kiindulo, VALASZTO_CIM) {
        Ok(Some(cel)) => cel,
        Ok(None) => return Uzenet::Semmi,
        Err(hiba) => return Uzenet::Hiba(format!("A mappa tallózása nem sikerült: {hiba}")),
    };
    // a jelzés a küldés előtt áll be, így a kilépés vagy megvárja a szálat, vagy a küldés hibázik
    keres.mozgat.store(true, Ordering::SeqCst);
    if ki.send(Uzenet::Valasztott(cel.clone())).is_err() {
        // a program a nyitott választó alatt bezárult: már nincs, aki az indexet átírja
        return Uzenet::Semmi;
    }
    if cel == keres.forras {
        return Uzenet::Semmi;
    }
    keres.irok.bevar();
    let _ = keres.csoportos_kesz.recv();
    let cel_szulo = bejarasi_alak(&cel, &keres.gyoker);
    let vedettek = Vedett::rendszer();
    let mut athelyezesek = keres.figyelo.athelyezes_zar();
    // a mentő szál a kísérőadatok átírásáig vár; hiba, pánik és kilépés is nyit (#1135)
    let mut kapuorzo = keres.kapu.zar(&keres.forras);
    let kesz = match mappat_athelyez(
        &keres.forras,
        &cel_szulo,
        &vedettek,
        &MappaMuveletek::valodi(),
    ) {
        Ok(kesz) => kesz,
        Err(hiba) => return Uzenet::Hiba(hiba),
    };
    kapuorzo.sikerult(&kesz.uj);
    let (kesz, atvetel) = kiserok_atirasa(
        keres.gyorstar.as_deref(),
        &keres.gyoker,
        &mut athelyezesek,
        keres.forras,
        kesz.uj,
        kesz.maradek,
    );
    // nyitás a felület átvétele előtt: kilépéskor a felület a mentésre vár, nem fordítva
    drop(kapuorzo);
    let elkuldve = ki.send(Uzenet::Kesz(kesz)).is_ok();
    atvetelre_var(atvetel, elkuldve, keres.gyorstar.as_deref());
    Uzenet::Semmi
}
pub(crate) struct Atvetel {
    nyugta: mpsc::Receiver<()>,
    regi: PathBuf,
    uj: PathBuf,
    horgony_marad: bool,
}
/// Az áthelyezett vagy átnevezett (#968) mappa kísérőadatai: szerkesztések, bélyegképek, a figyelt
/// és kizárt mappák listái, és a mappafigyelő átírási sora. A `Kesz` a felületé, az `Atvetel`
/// pedig az [`atvetelre_var`]-é.
pub(crate) fn kiserok_atirasa(
    gyorstar: Option<&Path>,
    gyoker: &Path,
    athelyezesek: &mut Vec<(PathBuf, PathBuf)>,
    regi: PathBuf,
    uj: PathBuf,
    maradek: Option<PathBuf>,
) -> (Box<Kesz>, Atvetel) {
    belyeg_szerkesztes::mappat_atir(&regi, &uj);
    let (kivul, horgony_marad) = match gyorstar {
        Some(g) => {
            belyegeket_athelyez(g, &regi, &uj);
            listakat_atir(g, gyoker, &regi, &uj)
        }
        None => (
            !feloldott_utvonal(&uj).starts_with(feloldott_utvonal(gyoker)),
            false,
        ),
    };
    // a figyelő is a régi úton marad, ha a horgony nem követi az áthelyezést (#937)
    if !horgony_marad {
        athelyezesek.push((regi.clone(), uj.clone()));
    }
    let (nyugta, nyugta_be) = mpsc::channel();
    let atvetel = Atvetel {
        nyugta: nyugta_be,
        regi: regi.clone(),
        uj: uj.clone(),
        horgony_marad,
    };
    let kesz = Box::new(Kesz {
        regi,
        uj,
        kivul,
        horgony_marad,
        maradek,
        nyugta,
    });
    (kesz, atvetel)
}
/// Megvárja, hogy a felület átvegye az áthelyezést. A nyugta nélkül eldobott üzenet azt jelenti,
/// hogy a program közben kilépett vagy nincs kereső: ilyenkor itt íródik át az index, különben a
/// mappa a csak ott élő adatait elvesztené.
pub(crate) fn atvetelre_var(atvetel: Atvetel, elkuldve: bool, gyorstar: Option<&Path>) {
    let atvette = elkuldve
        && !matches!(
            atvetel.nyugta.recv_timeout(NYUGTA_VARAKOZAS),
            Err(RecvTimeoutError::Disconnected)
        );
    if let (false, false, Some(gyorstar)) = (atvette, atvetel.horgony_marad, gyorstar) {
        indexet_atir(&gyorstar.join(INDEX_FAJL), &atvetel.regi, &atvetel.uj);
    }
}
/// A választott célmappa a bejárás útalakjában (a PicasaPy `normalize_path`-a): a jelképes link
/// feloldva, a képtáron belül pedig a gyökér alakjában, hogy a mappafigyelő ne törlésnek és új
/// mappának lássa.
fn bejarasi_alak(cel: &Path, gyoker: &Path) -> PathBuf {
    let cel = feloldott_utvonal(cel);
    let gyoker = feloldott_gyoker(gyoker);
    atirt_ut(&cel, &feloldott_utvonal(&gyoker), &gyoker).unwrap_or(cel)
}
pub(super) fn jelzi(app: &AppWindow, uzenet: &str) {
    app.global::<HibasavAllapot>().set_szoveg(uzenet.into());
}
/// Igaz, ha a törlés egy futó mappaáthelyezés miatt nem indulhat; ilyenkor a hibasáv szól.
pub(crate) fn mappa_mozog(app: &AppWindow) -> bool {
    app.global::<AthelyezesAllapot>().get_mappa_mozog()
}
fn indexet_atir(index_ut: &Path, regi: &Path, uj: &Path) {
    if !index_ut.is_file() {
        return;
    }
    let _sor = crate::index_sor::sorra_var(index_ut);
    let atirt = Index::megnyit(index_ut).and_then(|mut index| index.mappat_athelyez(regi, uj));
    if let Err(hiba) = atirt {
        naplo(&format!(
            "az index átírása az áthelyezés után nem sikerült: {hiba}"
        ));
    }
}
/// A gyorstár kulcsa az útvonalból is adódik: az áthelyezett képek bélyegképei az új kulcsra
/// kerülnek, ezért nem készülnek újra.
fn belyegeket_athelyez(gyorstar: &Path, regi: &Path, uj: &Path) {
    let szerkesztesek = Szerkesztesek::uj();
    let mut mappak = vec![uj.to_path_buf()];
    while let Some(mappa) = mappak.pop() {
        let Ok(elemek) = fs::read_dir(&mappa) else {
            continue;
        };
        for elem in elemek.flatten() {
            let ut = elem.path();
            if elem.file_type().is_ok_and(|tipus| tipus.is_dir()) {
                mappak.push(ut);
                continue;
            }
            let (Ok(adat), Ok(relativ)) = (fs::metadata(&ut), ut.strip_prefix(uj)) else {
                continue;
            };
            let regi_foto = Foto {
                ut: regi.join(relativ),
                meret: adat.len(),
                mtime_ns: pr_scan::modositasi_ido_ns(&adat),
            };
            let uj_foto = Foto {
                ut,
                ..regi_foto.clone()
            };
            let szerkesztes = szerkesztesek.olvas(&uj_foto.ut);
            let kulcs = |foto: &Foto| {
                let sima = belyegkep::gyorstar_ut(gyorstar, &foto.ut, foto.meret, foto.mtime_ns);
                let szerkesztett = gyorstar_ut(foto, gyorstar, &szerkesztes);
                // a 256-os szint fájljai is átkerülnek, nem készülnek újra
                [
                    pr_thumbs::szintek::nagy_szint_utja(&sima),
                    pr_thumbs::szintek::nagy_szint_utja(&szerkesztett),
                    sima,
                    szerkesztett,
                ]
            };
            for (honnan, hova) in kulcs(&regi_foto).into_iter().zip(kulcs(&uj_foto)) {
                if let Some(szulo) = hova.parent() {
                    let _ = fs::create_dir_all(szulo);
                }
                // a még el nem készült bélyegkép hiánya nem hiba
                let _ = fs::rename(honnan, hova);
            }
        }
    }
}
/// Az útvonallista átírása; `None`, ha egyik eleme sem az áthelyezett mappa alatti.
fn listat_atir(lista: &[String], regi: &Path, uj: &Path) -> Option<Vec<String>> {
    let atirt: Vec<String> = lista
        .iter()
        .map(|elem| match atirt_ut(Path::new(elem), regi, uj) {
            Some(cel) => cel.to_string_lossy().into_owned(),
            None => elem.clone(),
        })
        .collect();
    (atirt != lista).then_some(atirt)
}
/// Átmeneti fájlon át cseréli a listát, hogy félbeszakadva se vesszen el.
fn listat_ir(fajl: &Path, bajtok: &[u8]) {
    let ideiglenes = fajl.with_extension("athelyezes-tmp");
    if let Err(hiba) = fs::write(&ideiglenes, bajtok).and_then(|()| fs::rename(&ideiglenes, fajl)) {
        naplo(&format!(
            "a figyelt mappák listája az áthelyezés után nem írható: {hiba}"
        ));
    }
}
/// A figyelt és a kizárt mappák listáiban átírja az áthelyezett mappát. Az első érték igaz, ha
/// az új hely a képtáron kívülre került, a második, ha a horgony a régi úton marad.
fn listakat_atir(gyorstar: &Path, gyoker: &Path, regi: &Path, uj: &Path) -> (bool, bool) {
    let _scanlista_zar = beallitas_tar::scanlista_iras_zar();
    let figyelt_fajl = gyorstar.join("watchedfolders.txt");
    let figyelt = fs::read(&figyelt_fajl)
        .ok()
        .and_then(|bajtok| pr_scan::watched::read_watched_folders(&bajtok).ok())
        .unwrap_or_default();
    // a horgony csak akkor marad, ha maga a figyelt gyökér mozdult, ahogy a PicasaPy pontos
    // egyezéssel keresi; almappa áthelyezéskor a listák akkor is átíródnak, ha a régi név áll
    let gyoker_mozdult = gyoker == regi || figyelt.iter().any(|elem| Path::new(elem) == regi);
    let horgony_marad =
        gyoker_mozdult && regi.exists() && fs::canonicalize(regi).ok() != fs::canonicalize(uj).ok();
    let figyelt = match listat_atir(&figyelt, regi, uj).filter(|_| !horgony_marad) {
        Some(atirt) => {
            listat_ir(
                &figyelt_fajl,
                &pr_scan::watched::write_watched_folders(&atirt),
            );
            atirt
        }
        None => figyelt,
    };
    let mut lista = beallitas_tar::scanlista_beolvas(gyorstar);
    let mut valtozott = false;
    for resz in [&mut lista.scanned, &mut lista.excluded, &mut lista.included] {
        if let Some(atirt) = listat_atir(resz, regi, uj).filter(|_| !horgony_marad) {
            *resz = atirt;
            valtozott = true;
        }
    }
    // a sírkő is átíródik az új útra, különben a kivett almappa visszajönne (#1083)
    if !horgony_marad {
        crate::munkasok::figyelt_gyokerek::sirkovek_atirasa(gyorstar, regi, uj);
    }
    if valtozott {
        listat_ir(
            &gyorstar.join(SCANLIST_FAJL),
            &pr_scan::scanlist::write_scan_list(&lista.scanned, &lista.excluded, &lista.included),
        );
    }
    let uj = feloldott_utvonal(uj);
    let gyoker = if horgony_marad {
        gyoker.to_path_buf()
    } else {
        atirt_ut(gyoker, regi, &uj).unwrap_or_else(|| gyoker.to_path_buf())
    };
    let kivul = !std::iter::once(gyoker)
        .chain(figyelt.iter().chain(&lista.scanned).map(PathBuf::from))
        .filter(|ut| !ut.as_os_str().is_empty())
        .any(|ut| uj.starts_with(feloldott_utvonal(&ut)));
    (kivul, horgony_marad)
}
impl Kesz {
    /// Az áthelyezett mappa új útja.
    pub(super) fn uj(&self) -> &Path {
        &self.uj
    }
}
impl AthelyezesKezelo {
    /// Az ismert mappákat háttérszálon kéri le; addig csak a rendszerutak védettek.
    pub(super) fn vedettek_betoltese(&mut self) {
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = ki.send(Vedett::rendszer());
        });
        self.vedett_betoltes = Some(be);
    }
    fn vedettek_atvetele(&mut self) {
        let Some(be) = &self.vedett_betoltes else {
            return;
        };
        match be.try_recv() {
            Ok(vedettek) => vedett::feluleti_beallit(vedettek),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {}
        }
        self.vedett_betoltes = None;
    }
    pub(super) fn kilepeskor_bevar(&mut self) {
        let uzenetek = self.mappa_uzenetek.take();
        if uzenetek.is_some() && !self.mappa_mozgat.load(Ordering::SeqCst) {
            self.varakozok_kilepeskor();
            return;
        }
        if let Some(be) = &uzenetek {
            while let Ok(uzenet) = be.recv() {
                match uzenet {
                    Uzenet::Kesz(kesz) => {
                        self.varakozokat_atir(&kesz.regi, &kesz.uj);
                        // nyugta nélkül eldobva az áthelyező szál írja át az indexet (#1007)
                        break;
                    }
                    Uzenet::Valasztott(_) => {}
                    Uzenet::Semmi | Uzenet::Hiba(_) => break,
                }
            }
        }
        self.szakasz = Szakasz::default();
        if let Some(szal) = self.szal.take() {
            let _ = szal.join();
        }
        self.varakozok_kilepeskor();
    }
    fn varakozok_kilepeskor(&mut self) {
        use crate::felulet::csoportos_szerkesztes_felulet::{kilepeskor_futtat, CsoportosParancs};
        let gyorstar = self.export_gyorstar.clone().unwrap_or_default();
        for esemeny in std::mem::take(&mut self.varakozo) {
            let munka = match esemeny {
                FeluletiEsemeny::CsillagozasKerelem(m, utak) => {
                    Some((CsoportosParancs::Csillag(m), utak))
                }
                FeluletiEsemeny::CsoportosKerelem(parancs, utak, _) => Some((parancs, utak)),
                FeluletiEsemeny::NezoEffektKerelem(e, ut) => {
                    Some((CsoportosParancs::Effekt(e), vec![ut]))
                }
                _ => None,
            };
            if let Some((parancs, utak)) = munka {
                if let Some(hiba) = kilepeskor_futtat(parancs, utak, &gyorstar) {
                    naplo(&format!("sorban álló írás kilépéskor: {hiba}"));
                }
            }
        }
    }
    pub(super) fn varakozokat_atir(&mut self, regi: &Path, uj: &Path) {
        use crate::mappa_muveletek::MappaEsemeny as M;
        use FeluletiEsemeny as E;
        for esemeny in &mut self.varakozo {
            // a sorban álló mappatörlés és eltávolítás a régi útra szól, nem követi a mappát; ha
            // az áthelyezés új tartalmat vitt a célmappába, a megerősítés arra nem szólt, ezért
            // a kérés elmarad, és a bevitt mappa nem kerül a lomtárba
            if let E::Mappa(M::Torles(ut, _) | M::Eltavolitas(ut)) = esemeny {
                if atirt_ut(ut, regi, uj).is_some()
                    || (uj.starts_with(&*ut) && !regi.starts_with(&*ut))
                {
                    *esemeny = E::SorbanAlltMappaElmaradt;
                }
                continue;
            }
            let mut utak: Vec<&mut PathBuf> = match esemeny {
                E::MappaAthelyezesKerelem(ut)
                | E::MappaTulajdonsagKerelem(ut)
                | E::HatterkepKerelemUt(ut)
                | E::NezoEffektKerelem(_, ut) => vec![ut],
                E::AthelyezesKerelemUtak(utak, cel) => {
                    utak.iter_mut().chain(std::iter::once(cel)).collect()
                }
                E::UjMappabaUtak(_, utak, _, cel)
                | E::TalcaUjAlbumUtak(utak, cel)
                | E::KepmenuUjAlbumUtak(utak, _, cel) => utak.iter_mut().chain(cel).collect(),
                E::TorlesKerelem(utak)
                | E::AtnevezesKerelemUtak(utak)
                | E::ExportalasKerelemUtak(utak)
                | E::CsillagozasKerelem(_, utak)
                | E::CsoportosKerelem(_, utak, _)
                | E::TalcaCsillagUtak(utak)
                | E::AlbumhozAdUtak(_, utak)
                | E::AlbumbolKivetelKerelem(_, utak)
                | E::AlbumbolKivetelUtak(_, utak) => utak.iter_mut().collect(),
                _ => Vec::new(),
            };
            for ut in &mut utak {
                if let Some(cel) = atirt_ut(ut, regi, uj) {
                    **ut = cel;
                }
            }
        }
    }
}
impl Kezelo {
    /// A szerkesztő mentő szálának kapuja; mentő szál nélkül egy senkit sem várató kapu.
    pub(super) fn mentes_kapu(&self) -> MentesKapu {
        self.szerkeszto_munkas
            .as_ref()
            .map(SzerkesztoMunkas::kapu)
            .unwrap_or_default()
    }
    /// Igaz, ha a fájlművelet egy futó mappaáthelyezés (a nyitott választót is beleértve) miatt
    /// nem indulhat; ilyenkor a hibasáv szól.
    pub(in crate::felulet) fn mappa_mozgas_elutasit(
        &mut self,
        app: &AppWindow,
        esemeny: &FeluletiEsemeny,
    ) -> bool {
        use crate::mappa_muveletek::MappaEsemeny as M;
        use FeluletiEsemeny as E;
        let mozog = matches!(self.athelyezes.szakasz, Szakasz::MappaAthelyezes);
        if !mozog && self.athelyezes.varakozo.is_empty() && !self.athelyezes.varakozo_iras_fut {
            if let E::NezoEffektKerelem(effekt, ut) = esemeny {
                self.varakozo_indit(app, E::NezoEffektKerelem(effekt, ut.clone()));
                return true;
            }
            return false;
        }
        let rogzites = |kezelo: &Self| -> Vec<PathBuf> {
            let allapot = kezelo.allapot.borrow();
            match app.get_nezo_nyitva() {
                true => allapot.nezo_celkep_ut().into_iter().collect(),
                false => allapot.kijelolt_utak(),
            }
        };
        let sorba = match esemeny {
            E::AthelyezesKerelem(id, cel) => {
                Some(E::AthelyezesKerelemUtak(self.huzott_utak(*id), cel.clone()))
            }
            E::AthelyezesUjMappaba(album) => {
                let (utak, felvetel, celmappa) = self.uj_mappaba_rogzites(app);
                Some(E::UjMappabaUtak(*album, utak, felvetel, celmappa))
            }
            E::ImportalasKerelem => Some(E::ImportalasKerelem),
            E::FajlmuveletKerelem(0) => Some(E::FajlmuveletKerelem(0)),
            E::Talca(crate::keptalca::felulet::TalcaEsemeny::Athelyezes(utak, cel)) => {
                Some(E::AthelyezesKerelemUtak(utak.clone(), cel.clone()))
            }
            E::Talca(crate::keptalca::felulet::TalcaEsemeny::UjAlbum) => {
                let (_, _, cel) = self.uj_mappaba_rogzites(app);
                Some(E::TalcaUjAlbumUtak(rogzites(self), cel))
            }
            E::Talca(crate::keptalca::felulet::TalcaEsemeny::KepmenuUjAlbum) => {
                let (kepek, datum, cel) = self.kepmenu_uj_album_rogzites(app);
                Some(E::KepmenuUjAlbumUtak(kepek, datum, cel))
            }
            E::Talca(crate::keptalca::felulet::TalcaEsemeny::Csillag) => {
                Some(E::TalcaCsillagUtak(self.talca_celkepek(app)))
            }
            E::Talca(crate::keptalca::felulet::TalcaEsemeny::CsillagGomb) => {
                Some(E::TalcaCsillagUtak(self.csillaggomb_kepei(app)))
            }
            E::Talca(crate::keptalca::felulet::TalcaEsemeny::AlbumhozAd(token, utak)) => {
                Some(E::AlbumhozAdUtak(token.clone(), utak.clone()))
            }
            E::Talca(crate::keptalca::felulet::TalcaEsemeny::AlbumbolKivesz(token, utak)) => {
                Some(E::AlbumbolKivetelUtak(token.clone(), utak.clone()))
            }
            E::AlbumbolKivetelKerelem(token, utak) => {
                Some(E::AlbumbolKivetelKerelem(token.clone(), utak.clone()))
            }
            E::CsillagozasKerelem(mod_ertek, utak) => {
                Some(E::CsillagozasKerelem(*mod_ertek, utak.clone()))
            }
            E::CsoportosKerelem(parancs, utak, hibasav) => {
                Some(E::CsoportosKerelem(*parancs, utak.clone(), *hibasav))
            }
            E::NezoEffektKerelem(effekt, ut) => Some(E::NezoEffektKerelem(effekt, ut.clone())),
            E::HatterkepKerelem => Some(E::HatterkepKerelemUt(
                self.hatterkep_rogzites(app).unwrap_or_default(),
            )),
            E::Mappa(M::Torles(ut, kuka)) => Some(E::Mappa(M::Torles(ut.clone(), kuka.clone()))),
            E::Mappa(M::Eltavolitas(ut)) => Some(E::Mappa(M::Eltavolitas(ut.clone()))),
            E::AtnevezesKerelem => Some(E::AtnevezesKerelemUtak(rogzites(self))),
            E::ExportalasKerelem => {
                let talca = crate::keptalca::felulet::talca_utak();
                let utak = if talca.is_empty() || app.get_nezo_nyitva() {
                    if app.get_nezo_nyitva() {
                        rogzites(self)
                    } else {
                        self.allapot.borrow().kijelolt_utak()
                    }
                } else {
                    talca
                };
                Some(E::ExportalasKerelemUtak(utak))
            }
            E::TorlesKerelem(utak) => Some(E::TorlesKerelem(utak.clone())),
            E::MappaTulajdonsagKerelem(ut) => Some(E::MappaTulajdonsagKerelem(ut.clone())),
            _ => None,
        };
        let Some(sorba) = sorba else { return false };
        if matches!(sorba, E::TorlesKerelem(_))
            && (self.athelyezes.varakozo_torles_fut || self.athelyezes.varakozo_torles_var)
        {
            return true;
        }
        if mozog
            && !self.athelyezes.mappa_mozgat.load(Ordering::SeqCst)
            && self.athelyezes.varakozo.is_empty()
        {
            jelzi(app, UZENET_FOGLALT);
            return true;
        }
        let ures = match &sorba {
            E::UjMappabaUtak(true, ..) => false,
            E::AthelyezesKerelemUtak(utak, _)
            | E::UjMappabaUtak(false, utak, ..)
            | E::AtnevezesKerelemUtak(utak)
            | E::ExportalasKerelemUtak(utak)
            | E::TorlesKerelem(utak)
            | E::TalcaUjAlbumUtak(utak, _)
            | E::KepmenuUjAlbumUtak(utak, ..)
            | E::CsillagozasKerelem(_, utak)
            | E::TalcaCsillagUtak(utak) => utak.is_empty(),
            E::CsoportosKerelem(parancs, utak, _) => {
                !matches!(
                    parancs,
                    crate::felulet::csoportos_szerkesztes_felulet::CsoportosParancs::Visszavonas
                ) && utak.is_empty()
            }
            E::AlbumhozAdUtak(token, utak)
            | E::AlbumbolKivetelKerelem(token, utak)
            | E::AlbumbolKivetelUtak(token, utak) => token.is_empty() || utak.is_empty(),
            E::HatterkepKerelemUt(ut) => ut.as_os_str().is_empty(),
            _ => false,
        };
        if !ures {
            self.athelyezes.varakozo.push_back(sorba);
            self.sor_jelzes(app);
        }
        true
    }
    /// A menüpont választása: egyszerre egy fájlművelet fut.
    pub(in crate::felulet) fn mappa_athelyezes_kerelem(
        &mut self,
        app: &AppWindow,
        forras: PathBuf,
        sorbol: bool,
    ) {
        if !self.kesz_az_indulas() {
            jelzi(app, UZENET_BEOLVASAS);
            return;
        }
        if matches!(self.athelyezes.szakasz, Szakasz::MappaAthelyezes)
            || (!sorbol && !self.athelyezes.varakozo.is_empty())
        {
            if self.athelyezes.mappa_mozgat.load(Ordering::SeqCst)
                || !self.athelyezes.varakozo.is_empty()
            {
                self.athelyezes
                    .varakozo
                    .push_back(FeluletiEsemeny::MappaAthelyezesKerelem(forras));
            } else {
                jelzi(app, UZENET_FOGLALT);
            }
            return;
        }
        if !matches!(self.athelyezes.szakasz, Szakasz::Nyugalom) {
            jelzi(app, UZENET_FOGLALT);
            return;
        }
        // Windowson a mappafa köztes sora `/` jellel tagolt, a bélyegképek kulcsa viszont a
        // rendszer elválasztójával készül
        let forras = forras.components().collect();
        let (csoportos_ki, csoportos_kesz) = mpsc::channel();
        crate::felulet::csoportos_szerkesztes_felulet::jelzes_ha_kesz(csoportos_ki);
        let keres = Keres {
            forras,
            gyorstar: self.gyorstar.clone(),
            gyoker: self.gyoker.clone(),
            figyelo: Arc::clone(&self.figyelo_olvasas),
            valaszto: self
                .athelyezes
                .mappa_valaszto
                .get_or_insert_with(rendszer_valaszto)
                .clone(),
            mozgat: Arc::default(),
            irok: self.athelyezes.irok.clone(),
            csoportos_kesz,
            kapu: self.mentes_kapu(),
        };
        self.athelyezes.mappa_mozgat = Arc::clone(&keres.mozgat);
        let (ki, be) = mpsc::channel();
        self.athelyezes.szal = Some(std::thread::spawn(move || {
            let vege = szal(keres, &ki);
            let _ = ki.send(vege);
        }));
        self.athelyezes.szakasz = Szakasz::MappaAthelyezes;
        crate::felulet::importalas_felulet::kezelok::mappa_valasztas_allit(true);
        app.global::<AthelyezesAllapot>().set_mappa_mozog(true);
        self.athelyezes.mappa_uzenetek = Some(be);
    }
    pub(in crate::felulet) fn mappa_athelyezes_utem(&mut self, app: &AppWindow) {
        self.athelyezes.vedettek_atvetele();
        while let Some(be) = &self.athelyezes.mappa_uzenetek {
            match be.try_recv() {
                Ok(Uzenet::Valasztott(cel)) => {
                    crate::felulet::importalas_felulet::kezelok::mappa_valasztas_allit(false);
                    self.utolso_celt_ment(&cel);
                }
                Ok(Uzenet::Kesz(kesz)) => {
                    self.mappa_athelyezve(app, *kesz);
                    self.mappa_vege(app);
                }
                Ok(Uzenet::Hiba(hiba)) => {
                    self.athelyezes.hiba(app, hiba);
                    self.mappa_vege(app);
                }
                Ok(Uzenet::Semmi) | Err(TryRecvError::Disconnected) => self.mappa_vege(app),
                Err(TryRecvError::Empty) => break,
            }
        }
    }
    fn mappa_vege(&mut self, app: &AppWindow) {
        crate::felulet::importalas_felulet::kezelok::mappa_valasztas_allit(false);
        app.global::<AthelyezesAllapot>().set_mappa_mozog(false);
        self.athelyezes.mappa_uzenetek = None;
        if matches!(self.athelyezes.szakasz, Szakasz::MappaAthelyezes) {
            self.athelyezes.szakasz = Szakasz::Nyugalom;
        }
        self.varakozok_uteme(app);
    }
    fn utolso_celt_ment(&self, cel: &Path) {
        if let Some(iro) = &self.oldalsav_kezelo.borrow().iro {
            iro.ment(vec![(
                KULCS_UTOLSO_CEL,
                TaroltErtek::Szoveg(utvonal_kodol(&cel.to_string_lossy())),
            )]);
        }
    }
    /// Az áthelyezett, kijelölt maradt mappa ága kinyílik, és mentődik utolsóként látottnak.
    fn athelyezett_mappa_latszik(&mut self, app: &AppWindow, uj: &Path) {
        let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
        let Some(aktiv) = oldalsav
            .modell
            .aktiv_ut()
            .filter(|ut| Path::new(ut).starts_with(uj))
            .map(str::to_owned)
        else {
            return;
        };
        oldalsav.modell.reveal_path_belso(&aktiv);
        oldalsav.utolso_mappat_ment(&aktiv);
        oldalsav.szinkronizal(app);
    }
    /// A mappa az új helyén jelenik meg: a kijelölés rajta marad, a betöltött bélyegképek és az
    /// útvonalhoz kötött adatok vele mennek.
    pub(super) fn mappa_athelyezve(&mut self, app: &AppWindow, kesz: Kesz) {
        // a figyelőnek az áthelyezés előtt elküldött eredményei még a régi utakról szólnak
        self.eredmenyek(app);
        let regiek = self.teljes_konyvtar();
        let Kesz {
            regi,
            uj,
            kivul,
            horgony_marad,
            maradek,
            nyugta,
        } = kesz;
        if horgony_marad {
            // a futó program sem vált (#937): a sorok, az index és a gyökér a régi úton marad, a
            // mentő szál a régi útra kért írást az új helyre viszi; a sorban álló kérésekre viszont
            // itt is ugyanaz vonatkozik, mint a másik ágon, különben a célmappa sorban álló
            // törlése a bevitt mappát is viheti
            self.athelyezes.varakozokat_atir(&regi, &uj);
            self.mentes_kapu().regi_uton_marad();
            let _ = nyugta.send(());
            return self.maradek_hibaja(app, maradek);
        }
        // az indexet a keresőszál írja át, a korábban küldött állapotok után
        self.kereses
            .borrow()
            .mappa_athelyezve(regi.clone(), uj.clone(), nyugta);
        if let Some(gyoker) = atirt_ut(&self.gyoker, &regi, &uj) {
            self.gyoker = gyoker;
        }
        self.allapot.borrow_mut().mappat_atir(&regi, &uj);
        // innentől a felület az új utakat adja a mentő szálnak, azokat már nem kell átírni
        self.mentes_kapu().atveve();
        let mut atirt: Vec<Mappa> = regiek
            .into_iter()
            .map(|mappa| Mappa {
                // az átnevezett mappa neve az új névre vált, az áthelyezetté nem változik
                nev: match uj.file_name() {
                    Some(nev) if mappa.ut == regi => nev.to_string_lossy().into_owned(),
                    _ => mappa.nev,
                },
                ut: atirt_ut(&mappa.ut, &regi, &uj).unwrap_or(mappa.ut),
                fotok: mappa
                    .fotok
                    .into_iter()
                    .map(|foto| Foto {
                        ut: atirt_ut(&foto.ut, &regi, &uj).unwrap_or(foto.ut),
                        ..foto
                    })
                    .collect(),
            })
            .collect();
        atirt.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
        let megmarado: Vec<Mappa> = atirt
            .iter()
            .filter(|mappa| !(kivul && mappa.ut.starts_with(&uj)))
            .cloned()
            .collect();
        let valtozasok = pr_scan::kulonbseg(&atirt, &megmarado);
        self.oldalsav_kezelo.borrow_mut().mappat_atir(&regi, &uj);
        // a másolás közben megnyitott, más mappában lévő kép nézője nyitva marad
        let mas_kepet_nez = {
            let allapot = self.allapot.borrow();
            allapot
                .nezo_horgony()
                .and_then(|id| allapot.fotok.get(id))
                .is_some_and(|foto| !foto.ut.starts_with(&uj))
        };
        if app.get_nezo_nyitva() && !mas_kepet_nez {
            app.invoke_vissza();
        }
        self.valtozasok_erkeztek(app, valtozasok, megmarado);
        self.athelyezes.varakozokat_atir(&regi, &uj);
        crate::felulet::csoportos_szerkesztes_felulet::mappat_atir(&regi, &uj);
        self.athelyezett_mappa_latszik(app, &uj);
        self.maradek_hibaja(app, maradek);
    }
}
#[cfg(test)]
#[path = "athelyezes_felulet_mappa_allapot_tesztek.rs"]
mod allapot_tesztek;
#[cfg(test)]
#[path = "athelyezes_felulet_mappa_1104_tesztek.rs"]
mod proba_1104_tesztek;
#[cfg(test)]
#[path = "athelyezes_felulet_mappa_tesztek.rs"]
pub(super) mod tesztek;
#[cfg(test)]
#[path = "athelyezes_felulet_mappa_zaro_tesztek.rs"]
mod zaro_tesztek;
