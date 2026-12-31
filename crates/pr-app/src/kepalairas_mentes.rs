//! A képaláírás lemezre írása (#610), a PicasaPy `setCaption` szabálya szerint: JPEG-nél az
//! IPTC-be (a képfájlba), minden más formátumnál a `.picasa.ini` `caption=` kulcsába. Ha a JPEG
//! írásvédett, vagy a fejléce nem ép, akkor is az ini az út. Háttérszálon hívandó; a
//! mappamozgatás kapuja mögött az új útra ír (#1135).

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::athelyezes::atmeneti_hiba;
use crate::munkasok::Eredmeny;
use crate::szerkeszto_munkas::MentesKapu;

#[path = "kepalairas_atvitel.rs"]
pub(crate) mod atvitel;

static ATMENETI_SZAMLALO: AtomicU64 = AtomicU64::new(0);

const CSERE_UJRAPROBAK: u32 = 4;
const CSERE_VARAKOZAS: Duration = Duration::from_millis(50);

/// Elmenti a kép feliratát; az üres szöveg törli, a sorvégek szóközzé válnak. A mai
/// felirattal egyező szöveg nem ír fájlt, a PicasaPy `setCaption` szabálya szerint.
pub(crate) fn felirat_mentese(foto: &Path, szoveg: &str) -> io::Result<()> {
    felirat_mentese_maijal(foto, szoveg, mai_felirat)
}

/// A mentés megadott mai felirattal, az átmeneti olvasási hiba próbájához.
fn felirat_mentese_maijal(
    foto: &Path,
    szoveg: &str,
    mai: impl FnOnce(&Path, &Path, &str) -> Option<String>,
) -> io::Result<()> {
    let szoveg = egy_sorban(szoveg);
    let (Some(mappa), Some(nev)) = (foto.parent(), foto.file_name()) else {
        return Err(io::Error::other(
            "a kép elérési útjából nem állítható elő az ini-szakasz",
        ));
    };
    let nev = nev.to_string_lossy();
    let ini = mappa.join(".picasa.ini");
    if mai(foto, &ini, &nev).is_some_and(|mai| mai == szoveg) {
        return Ok(());
    }
    let backuphash = crate::szerkeszto::aktualis_backuphash()?;
    let iptcbe_irt = jpeg_e(foto) && !irasvedett(foto) && iptc_irasa(foto, &szoveg)?;
    pr_ini::iras::dokumentum_frissit(&ini, true, |dokumentum| {
        let dokumentum = if iptcbe_irt {
            dokumentum.clone()
        } else if szoveg.is_empty() {
            dokumentum.kulcs_torolve(&nev, "caption")?
        } else {
            dokumentum.ertek_beallitva(&nev, "caption", &szoveg)?
        };
        dokumentum.ertek_beallitva(&nev, "backuphash", &backuphash)
    })?;
    Ok(())
}

/// A mai felirat ott, ahová a mentés ír: írható, ép JPEG-nél az IPTC, máskor az ini
/// `caption=` kulcsa. Teljes fájl csak írható JPEG-nél olvasódik be, ismeretlen mai
/// feliratnál `None` jön vissza, hogy a mentés lefusson.
fn mai_felirat(foto: &Path, ini: &Path, nev: &str) -> Option<String> {
    if jpeg_e(foto) && !irasvedett(foto) {
        let bajtok = fs::read(foto).ok()?;
        if let Some(felirat_nelkul) = pr_index::iptc::felirat_beirva(&bajtok, "") {
            let felirat = egy_sorban(&pr_index::iptc::olvas(&bajtok).felirat.unwrap_or_default());
            // az olvasó szigorúbb az írónál: ha nem lát feliratot, de a törlés változtatna a
            // fájlon, a mai felirat ismeretlen, különben a törlés csendben elmaradna
            return (!felirat.is_empty() || felirat_nelkul == bajtok).then_some(felirat);
        }
    }
    let dokumentum = pr_ini::iras::betolt_vagy_ures(ini).ok()?;
    let felirat = dokumentum
        .section(nev)
        .and_then(|szakasz| szakasz.get("caption"))
        .unwrap_or_default();
    Some(egy_sorban(felirat))
}

/// A mentett alak: sorvégek nélkül, a szélső szóközök levágva.
pub(crate) fn egy_sorban(szoveg: &str) -> String {
    szoveg
        .split(['\r', '\n'])
        .filter(|sor| !sor.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_owned()
}

fn jpeg_e(foto: &Path) -> bool {
    foto.extension().is_some_and(|kiterjesztes| {
        kiterjesztes.eq_ignore_ascii_case("jpg") || kiterjesztes.eq_ignore_ascii_case("jpeg")
    })
}

/// Írásvédett-e a fájl: a jogbitek vagy a tényleges hozzáférés szerint. Az atomikus csere a
/// mappa jogán futna, ezért az írásvédett fájlt enélkül némán lecserélné.
fn irasvedett(foto: &Path) -> bool {
    fs::metadata(foto).is_ok_and(|adat| adat.permissions().readonly())
        || OpenOptions::new().write(true).open(foto).is_err()
}

/// Hamis, ha a fájl nem olvasható vagy nem ép JPEG; az írás hibája visszajön a hívóhoz.
fn iptc_irasa(foto: &Path, szoveg: &str) -> io::Result<bool> {
    let Ok(bajtok) = fs::read(foto) else {
        return Ok(false);
    };
    let Some(uj) = pr_index::iptc::felirat_beirva(&bajtok, szoveg) else {
        return Ok(false);
    };
    atomikus_csere(foto, &uj)?;
    Ok(true)
}

/// JPEG-be írja a teljes IPTC Keywords listát; nem JPEG-nél a hívó az INI-tartalékot használja.
pub(crate) fn cimkek_iptcbe_mentese(foto: &Path, cimkek: &[String]) -> io::Result<bool> {
    if !jpeg_e(foto) {
        return Ok(false);
    }
    let Ok(bajtok) = fs::read(foto) else {
        return Ok(false);
    };
    let Some(uj) = pr_index::iptc::kulcsszavak_beirva(&bajtok, cimkek) else {
        return Ok(false);
    };
    atomikus_csere(foto, &uj)?;
    Ok(true)
}

/// A cél mellé írt átmeneti fájlon át cserél, az eredeti jogait megtartva.
fn atomikus_csere(cel: &Path, bajtok: &[u8]) -> io::Result<()> {
    let jogok = fs::metadata(cel)?.permissions();
    let sorszam = ATMENETI_SZAMLALO.fetch_add(1, Ordering::Relaxed);
    let mut nev = cel.as_os_str().to_owned();
    nev.push(format!(".{}.{sorszam}.jpgtmp", std::process::id()));
    let atmeneti = PathBuf::from(nev);
    let eredmeny = (|| -> io::Result<()> {
        let mut fajl = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&atmeneti)?;
        fajl.write_all(bajtok)?;
        fajl.set_permissions(jogok)?;
        fajl.sync_all()?;
        drop(fajl);
        csere_ujraprobalva(|| fs::rename(&atmeneti, cel), std::thread::sleep)
    })();
    if eredmeny.is_err() {
        let _ = fs::remove_file(&atmeneti);
    }
    eredmeny
}

/// A zárolt cél cseréje a PicasaPy `_replace_temp` szerint: a megnyitott kép vagy egy víruskereső
/// rövid zárolásánál még négyszer próbál, 50, 100, 150 és 200 ms várakozással.
fn csere_ujraprobalva(
    mut csere: impl FnMut() -> io::Result<()>,
    mut varakozas: impl FnMut(Duration),
) -> io::Result<()> {
    for probalkozas in 1..=CSERE_UJRAPROBAK {
        match csere() {
            Err(hiba) if atmeneti_hiba(&hiba) => varakozas(CSERE_VARAKOZAS * probalkozas),
            eredmeny => return eredmeny,
        }
    }
    csere()
}

/// Egy elintézendő felirat-mentés; a sorszám 1-től nő.
pub struct Keres {
    pub(crate) sorszam: i32,
    pub(crate) ut: PathBuf,
    /// A kérés pillanatában észlelt átnevezések száma: a későbbiek vezetnek a mai névhez.
    pub(crate) ettol: usize,
    pub(crate) szoveg: String,
}

/// Egy lefutott mentés: a kérés és a kimenete.
pub struct Mentve {
    pub(crate) keres: Keres,
    pub(crate) eredmeny: Result<(), String>,
    /// Az írás idején a fájl már nem állt a helyén: a felirat a régi néven köthetett ki.
    pub(crate) eltunt: bool,
}

/// Az író szál teendője. Egy sorban futnak, ezért egy átvitel nem előz meg frissebb mentést.
enum Teendo {
    Mentes(Keres),
    Atvitel {
        regi: PathBuf,
        uj: PathBuf,
        szoveg: String,
    },
}

/// A teendő elvégzése; a visszaadott eredmény a felület szálának szól. A kép feletti mappa
/// mozgatását a kapun várja ki, és a kérés (`ettol`) óta lezárultak szerinti útra ír.
fn elvegez(teendo: Teendo, kapu: &MentesKapu, ettol: usize) -> Option<Mentve> {
    match teendo {
        Teendo::Mentes(keres) => {
            let jog = kapu.iras_kezd(&keres.ut, ettol);
            let eredmeny =
                felirat_mentese(jog.ut(), &keres.szoveg).map_err(|hiba| hiba.to_string());
            let eltunt = !jog.ut().exists();
            Some(Mentve {
                keres,
                eredmeny,
                eltunt,
            })
        }
        // csak a hiba megy vissza, a hibasávba; a 0 sorszámhoz nem tartozik függő mentés
        Teendo::Atvitel { regi, uj, szoveg } => {
            let jog = kapu.iras_kezd_tobb(&[regi, uj.clone()], ettol);
            let utak = jog.utak();
            let hiba = atvitel::felirat_atvitele(&utak[0], &utak[1], &szoveg).err()?;
            Some(Mentve {
                keres: Keres {
                    sorszam: 0,
                    ut: uj,
                    ettol: 0,
                    szoveg,
                },
                eredmeny: Err(hiba.to_string()),
                eltunt: false,
            })
        }
    }
}

/// A feliratokat a kérés sorrendjében író háttérszál. Eldobáskor megvárja a sorban álló
/// írásokat, ezért a kilépéskor begépelt szöveg sem vész el.
pub(crate) struct FeliratIro {
    /// A teendő és a kérésekor átvett mozgatások száma.
    keresek: Option<Sender<(Teendo, usize)>>,
    szal: Option<JoinHandle<()>>,
    kapu: MentesKapu,
}

impl FeliratIro {
    /// Saját kapuval: ebben a sorban mozgatás nem várakoztat.
    #[cfg(test)]
    pub(crate) fn indit(eredmeny_ki: Sender<Eredmeny>) -> Self {
        Self::indit_kapuval(eredmeny_ki, MentesKapu::default())
    }

    /// A mappát mozgató szálak a `kapu`-n várakoztatják az írást.
    pub(crate) fn indit_kapuval(eredmeny_ki: Sender<Eredmeny>, kapu: MentesKapu) -> Self {
        let (keresek, be) = mpsc::channel::<(Teendo, usize)>();
        let szalu_kapu = kapu.clone();
        let szal = std::thread::Builder::new()
            .name("felirat-iro".to_owned())
            .spawn(move || {
                for (teendo, ettol) in be {
                    if let Some(mentve) = elvegez(teendo, &szalu_kapu, ettol) {
                        let _ = eredmeny_ki.send(Eredmeny::FeliratMentes(mentve));
                    }
                }
            });
        let (keresek, szal) = match szal {
            Ok(szal) => (Some(keresek), Some(szal)),
            Err(hiba) => {
                crate::naplo(&format!("a feliratíró szál nem indult el: {hiba}"));
                (None, None)
            }
        };
        Self {
            keresek,
            szal,
            kapu,
        }
    }

    /// Hamis, ha az író nem fut, tehát a felirat nem kerül lemezre.
    pub(crate) fn ment(&self, keres: Keres) -> bool {
        self.sorba(Teendo::Mentes(keres))
    }

    /// A saját átnevezés után a régi néven kikötött felirat átvitele; hamis, ha az író nem fut.
    fn atvisz(&self, regi: PathBuf, uj: PathBuf, szoveg: String) -> bool {
        self.sorba(Teendo::Atvitel { regi, uj, szoveg })
    }

    fn sorba(&self, teendo: Teendo) -> bool {
        let ettol = self.kapu.atvett();
        self.keresek
            .as_ref()
            .is_some_and(|keresek| keresek.send((teendo, ettol)).is_ok())
    }
}

impl Drop for FeliratIro {
    fn drop(&mut self) {
        drop(self.keresek.take());
        if let Some(szal) = self.szal.take() {
            if szal.join().is_err() {
                crate::naplo("a feliratíró szál hibával állt le");
            }
        }
    }
}

#[cfg(test)]
#[path = "kepalairas_mentes_tesztek.rs"]
mod tesztek;
