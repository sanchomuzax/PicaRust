//! Az átnevezett kép ugyanaz a fotó (#718): a bejárás egy eltűnt és egy új útvonalat ad. Ez a
//! modul párosítja őket, hogy a néző ne „másik fotóként” bánjon a fájllal.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

use super::Allapot;
use crate::athelyezes::mappa::atirt_ut;
use crate::munkasok::Foto;

/// Az észlelt átnevezések (régi, új) sorban; a függő adatok ezeken követik az útvonalukat.
/// A megkezdett ini-írás szálát is őrzi: eldobáskor megvárja őket, ahogy a csoportos
/// szerkesztés őrzője, így a program bezárása írás közben nem vágja el a szálat (#922).
#[derive(Default)]
pub(super) struct Atnevezesek {
    parok: Vec<(PathBuf, PathBuf)>,
    ini_szalak: Vec<JoinHandle<()>>,
}

impl Drop for Atnevezesek {
    fn drop(&mut self) {
        for szal in self.ini_szalak.drain(..) {
            if szal.join().is_err() {
                crate::naplo("az ini-szakasz átvitelét végző szál hibával állt le");
            }
        }
    }
}

/// Az átnevezett képek (régi, új) párjai: egy eltűnt kép utódja ugyanabban a mappában az egyetlen
/// új, azonos méretű és idejű fájl. Több jelöltnél, vagy ha két eltűnt képnek ugyanaz volna az
/// utódja, nincs párosítás. A lista hosszával arányos idejű: tömeges átnevezés után is fut.
fn atnevezettek(regi_fotok: &[Foto], uj_fotok: &[Foto]) -> Vec<(PathBuf, PathBuf)> {
    fn utak(fotok: &[Foto]) -> HashSet<&Path> {
        fotok.iter().map(|foto| foto.ut.as_path()).collect()
    }
    fn kulcs(foto: &Foto) -> (Option<&Path>, u64, i128) {
        (foto.ut.parent(), foto.meret, foto.mtime_ns)
    }
    let (regi_utak, uj_utak) = (utak(regi_fotok), utak(uj_fotok));
    let mut ujak: HashMap<_, Vec<&Path>> = HashMap::new();
    for foto in uj_fotok {
        if !regi_utak.contains(foto.ut.as_path()) {
            ujak.entry(kulcs(foto)).or_default().push(&foto.ut);
        }
    }
    if ujak.is_empty() {
        return Vec::new();
    }
    let eltuntek: Vec<&Foto> = regi_fotok
        .iter()
        .filter(|foto| !uj_utak.contains(foto.ut.as_path()))
        .collect();
    let mut eltunt_db: HashMap<_, usize> = HashMap::new();
    for foto in &eltuntek {
        *eltunt_db.entry(kulcs(foto)).or_default() += 1;
    }
    eltuntek
        .into_iter()
        .filter(|foto| eltunt_db.get(&kulcs(foto)) == Some(&1))
        .filter_map(|foto| match ujak.get(&kulcs(foto))?.as_slice() {
            [uj] => Some((foto.ut.clone(), uj.to_path_buf())),
            _ => None,
        })
        .collect()
}

impl Allapot {
    /// A képlista cseréje után (`self.fotok` már az új) átvezeti az átnevezett fájlok
    /// adatait, és visszaadja a nézett és a horgonykép mai útvonalát.
    pub(super) fn atnevezeseket_kovet(
        &mut self,
        regi_fotok: &[Foto],
        utak: [Option<PathBuf>; 2],
    ) -> [Option<PathBuf>; 2] {
        let atnevezettek = atnevezettek(regi_fotok, &self.fotok);
        for (regi, uj) in &atnevezettek {
            self.utat_atir(regi, uj);
        }
        utak.map(|ut| {
            let regi = ut?;
            let uj = atnevezettek
                .iter()
                .find(|(r, _)| *r == regi)
                .map(|(_, u)| u.clone());
            Some(uj.unwrap_or(regi))
        })
    }

    /// Az áthelyezett mappa (#937) képei ugyanazok a fotók az új útvonalon: a betöltött
    /// bélyegkép, a kijelölés és az útvonalhoz kötött adatok megmaradnak.
    pub(crate) fn mappat_atir(&mut self, regi: &Path, uj: &Path) {
        let parok: Vec<(usize, PathBuf)> = self
            .fotok
            .iter()
            .enumerate()
            .filter_map(|(id, foto)| atirt_ut(&foto.ut, regi, uj).map(|cel| (id, cel)))
            .collect();
        for (id, cel) in parok {
            let Some(foto) = self.fotok.get_mut(id) else {
                continue;
            };
            let korabbi = std::mem::replace(&mut foto.ut, cel.clone());
            self.utat_atir(&korabbi, &cel);
        }
        // a mappafejlécek dátuma és leírása mappaútvonal szerint áll
        for terkep in [&mut self.datumok, &mut self.leirasok] {
            *terkep = std::mem::take(terkep)
                .into_iter()
                .map(|(ut, ertek)| (atirt_ut(&ut, regi, uj).unwrap_or(ut), ertek))
                .collect();
        }
    }

    /// Az útvonalhoz kötött adatokat a fájl új nevére írja át.
    fn utat_atir(&mut self, regi: &Path, uj: &Path) {
        let par = (regi.to_path_buf(), uj.to_path_buf());
        // a nézett kép és a horgony lehet ugyanaz: egy átnevezés egyszer kerül a sorba
        if self.atnevezesek.parok.last() != Some(&par) {
            self.atnevezesek.parok.push(par);
        }
        for halmaz in [&mut self.csillagos_kepek, &mut self.szerkesztett_kepek] {
            if halmaz.remove(regi) {
                halmaz.insert(uj.to_path_buf());
            }
        }
        if let Some(adat) = self.felirat_adatok.remove(regi.as_os_str()) {
            self.felirat_adatok.insert(uj.as_os_str().to_owned(), adat);
        }
        if let Some(mentes) = self.fuggoben_szerkesztesek.remove(regi) {
            self.fuggoben_szerkesztesek.insert(uj.to_path_buf(), mentes);
        }
        self.rejtett_utat_atir(regi, uj);
    }

    /// A lefutott mentés függő szerkesztését veszi ki. A képet közben átnevezhették, a régi néven
    /// pedig új kép állhat, ezért a sorszám azonosít, nem az útvonal.
    pub(crate) fn szerkesztes_mentese_befejezodott(&mut self, sorszam: u64, sikeres: bool) {
        if sikeres {
            self.fuggoben_szerkesztesek
                .retain(|_, (fuggo, _, _)| *fuggo != sorszam);
        }
    }

    /// Az eddig észlelt átnevezések száma; a függő adat ehhez viszonyítva kéri a mai útvonalát.
    pub(crate) fn atnevezesek_szama(&self) -> usize {
        self.atnevezesek.parok.len()
    }

    /// Az `ettol` sorszám óta történt átnevezések után érvényes útvonal.
    pub(crate) fn mai_ut(&self, ut: PathBuf, ettol: usize) -> PathBuf {
        self.atnevezesek
            .parok
            .iter()
            .skip(ettol)
            .fold(
                ut,
                |ut, (regi, uj)| {
                    if *regi == ut {
                        uj.clone()
                    } else {
                        ut
                    }
                },
            )
    }

    /// A felirat kiírása közben a program által átnevezett kép régi nevű ini-szakaszát az új
    /// névre viszi háttérszálon (#922). A felület szála lemezt nem érint, a szálat az őrző
    /// tartja, így a bezárás megvárja az írást. Más program átnevezésekor ez nem fut: a
    /// PicasaPy szinkronja az ilyen képet új képnek veszi, az ini-t nem írja át.
    pub(crate) fn ini_szakasz_atnevezese(&mut self, regi: PathBuf, uj: PathBuf) {
        let keszek: Vec<JoinHandle<()>> = {
            let szalak = &mut self.atnevezesek.ini_szalak;
            let mut keszek = Vec::new();
            let mut i = 0;
            while i < szalak.len() {
                if szalak[i].is_finished() {
                    keszek.push(szalak.swap_remove(i));
                } else {
                    i += 1;
                }
            }
            keszek
        };
        for szal in keszek {
            if szal.join().is_err() {
                crate::naplo("az ini-szakasz átvitelét végző szál hibával állt le");
            }
        }
        match std::thread::Builder::new()
            .name("ini-szakasz-atnevezes".to_owned())
            .spawn(move || ini_szakasz_atvitele(&regi, &uj))
        {
            Ok(szal) => self.atnevezesek.ini_szalak.push(szal),
            Err(hiba) => {
                crate::naplo(&format!(
                    "az ini-szakasz átvitelét végző szál nem indult el: {hiba}"
                ));
            }
        }
    }
}

/// Egy régi nevű ini-szakasz átvitele az új névre, háttérszálon. Ha az új néven már áll
/// szakasz, a PicasaPy átnevezése ütközést jelez és a beállítások a régi szakaszban
/// maradnak; itt csak a közben kiírt felirat kerül át az új szakaszba, hogy ne vesszen el,
/// a régi szakasz többi kulcsa a helyén marad (#922).
fn ini_szakasz_atvitele(regi: &Path, uj: &Path) {
    let (Some(mappa), Some(regi_nev), Some(uj_nev)) =
        (regi.parent(), regi.file_name(), uj.file_name())
    else {
        return;
    };
    if uj.parent() != Some(mappa) {
        return;
    }
    // a nem UTF-8 fájlnév szakasza nem alakítható át csendben: kimarad, és a naplóba kerül
    let (Some(regi_nev), Some(uj_nev)) = (regi_nev.to_str(), uj_nev.to_str()) else {
        crate::naplo("a nem UTF-8 nevű kép ini-szakasza nem került át");
        return;
    };
    let ini = mappa.join(".picasa.ini");
    let dokumentum = match pr_ini::iras::betolt_vagy_ures(&ini) {
        Ok(dokumentum) => dokumentum,
        Err(hiba) => {
            crate::naplo(&format!(
                "az átnevezett kép ini-szakasza nem került át: {hiba}"
            ));
            return;
        }
    };
    let foglalt_cel = match (dokumentum.section(regi_nev), dokumentum.section(uj_nev)) {
        (Some(regi_szakasz), Some(uj_szakasz)) => regi_szakasz.name() != uj_szakasz.name(),
        _ => false,
    };
    let eredmeny = if foglalt_cel {
        pr_ini::iras::dokumentum_frissit(&ini, true, |dokumentum| {
            let Some(regi_szakasz) = dokumentum.section(regi_nev) else {
                return Ok(dokumentum.clone());
            };
            let felirat = regi_szakasz.get("caption").map(str::to_owned);
            let jel = regi_szakasz.get("backuphash").map(str::to_owned);
            let mut uj_dokumentum = match felirat {
                Some(felirat) => dokumentum.ertek_beallitva(uj_nev, "caption", &felirat)?,
                // a felirat törlése is kiírás: az új szakasz régi felirata sem maradhat
                None => dokumentum.kulcs_torolve(uj_nev, "caption")?,
            };
            uj_dokumentum = uj_dokumentum.kulcs_torolve(regi_nev, "caption")?;
            if let Some(jel) = jel {
                uj_dokumentum = uj_dokumentum.ertek_beallitva(uj_nev, "backuphash", &jel)?;
                uj_dokumentum = uj_dokumentum.kulcs_torolve(regi_nev, "backuphash")?;
            }
            Ok(uj_dokumentum)
        })
        .map(|_| ())
        .map_err(|hiba| hiba.to_string())
    } else {
        pr_ini::iras::szakasz_atvitel(&ini, &ini, regi_nev, uj_nev)
            .map(|_| ())
            .map_err(|hiba| hiba.to_string())
    };
    if let Err(hiba) = eredmeny {
        crate::naplo(&format!(
            "az átnevezett kép ini-szakasza nem került át: {hiba}"
        ));
    }
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn foto(ut: &str, meret: u64, mtime_ns: i128) -> Foto {
        Foto {
            ut: PathBuf::from(ut),
            meret,
            mtime_ns,
        }
    }

    fn par(regi: &str, uj: &str) -> (PathBuf, PathBuf) {
        (PathBuf::from(regi), PathBuf::from(uj))
    }

    #[test]
    fn az_utod_ugyanabban_a_mappaban_az_egyetlen_azonos_meretu_uj_fajl() {
        let regi = [foto("/a/egy.jpg", 1, 5), foto("/a/ket.jpg", 1, 5)];
        let uj = [foto("/a/ket.jpg", 1, 5), foto("/a/uj.jpg", 1, 5)];
        let vart = [par("/a/egy.jpg", "/a/uj.jpg")];
        assert_eq!(atnevezettek(&regi, &uj), vart);
        // más mappa, más méret vagy más módosítási idő: törlés és független új fájl, nem átnevezés
        for masik in [
            foto("/b/uj.jpg", 1, 5),
            foto("/a/uj.jpg", 2, 5),
            foto("/a/uj.jpg", 1, 6),
        ] {
            let uj = [foto("/a/ket.jpg", 1, 5), masik];
            assert_eq!(atnevezettek(&regi, &uj), []);
        }
        // az eltérő módosítási idejű másik új fájl nem akadályozza a párosítást
        let vegyes = [
            foto("/a/ket.jpg", 1, 5),
            foto("/a/uj.jpg", 1, 5),
            foto("/a/mas.jpg", 1, 6),
        ];
        assert_eq!(atnevezettek(&regi, &vegyes), vart);
    }

    #[test]
    fn ket_eltunt_kep_nem_kaphatja_ugyanazt_az_uj_nevet() {
        let regi = [
            foto("/a/egy.jpg", 1, 5),
            foto("/a/ket.jpg", 1, 5),
            foto("/a/harom.jpg", 2, 5),
        ];
        let uj = [foto("/a/uj.jpg", 1, 5), foto("/a/masik.jpg", 2, 5)];
        let vart = [par("/a/harom.jpg", "/a/masik.jpg")];
        assert_eq!(atnevezettek(&regi, &uj), vart);
    }

    #[test]
    fn az_athelyezett_mappa_adatai_az_uj_utra_allnak() {
        let mut allapot = Allapot::uj(4, std::sync::Arc::new(crate::feladat::Sorban::uj()));
        let (regi, uj) = (Path::new("/a/nyar"), Path::new("/b/nyar"));
        allapot.fotok = vec![
            foto("/a/nyar/al/egy.jpg", 1, 5),
            foto("/a/nyar 2/ket.jpg", 1, 5),
        ];
        allapot.csillagos_kepek.insert("/a/nyar/al/egy.jpg".into());
        allapot.datumok.insert(regi.to_path_buf(), "2024".into());

        allapot.mappat_atir(regi, uj);

        assert_eq!(allapot.fotok[0].ut, Path::new("/b/nyar/al/egy.jpg"));
        assert_eq!(allapot.fotok[1].ut, Path::new("/a/nyar 2/ket.jpg"));
        assert!(allapot
            .csillagos_kepek
            .contains(Path::new("/b/nyar/al/egy.jpg")));
        assert_eq!(allapot.csillagos_kepek.len(), 1);
        assert!(allapot.datumok.contains_key(uj));
    }

    #[test]
    fn ket_jeloltnel_nincs_parositas() {
        let regi = [foto("/a/egy.jpg", 1, 5)];
        let uj = [foto("/a/uj.jpg", 1, 5), foto("/a/masolat.jpg", 1, 5)];
        assert_eq!(atnevezettek(&regi, &uj), []);
    }

    #[test]
    fn minden_atnevezett_kep_a_sajat_uj_nevet_kapja() {
        let lista = |elotag: &str| -> Vec<Foto> {
            (0..20_000)
                .map(|i| foto(&format!("/a/{elotag}{i}.jpg"), i, 5))
                .collect()
        };
        let parok = atnevezettek(&lista("regi"), &lista("uj"));
        assert_eq!(parok.len(), 20_000);
        for (i, kapott) in parok.iter().enumerate() {
            assert_eq!(
                *kapott,
                par(&format!("/a/regi{i}.jpg"), &format!("/a/uj{i}.jpg")),
                "a {i}. pár"
            );
        }
    }

    fn proba_mappa(nev: &str) -> PathBuf {
        let mappa = std::env::temp_dir().join(format!("922-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mappa);
        match std::fs::create_dir_all(&mappa) {
            Ok(()) => mappa,
            Err(hiba) => panic!("a próbamappa nem készült el: {hiba}"),
        }
    }

    fn ini_ir(mappa: &Path, szoveg: &str) {
        match std::fs::write(mappa.join(".picasa.ini"), szoveg) {
            Ok(()) => {}
            Err(hiba) => panic!("az ini nem íródott ki: {hiba}"),
        }
    }

    fn ini_olvas(mappa: &Path) -> String {
        match std::fs::read_to_string(mappa.join(".picasa.ini")) {
            Ok(szoveg) => szoveg,
            Err(hiba) => panic!("az ini nem olvasható: {hiba}"),
        }
    }

    #[test]
    fn foglalt_celszakasznal_a_felirat_atkerul_a_tobbi_kulcs_marad() {
        let mappa = proba_mappa("foglalt-cel");
        ini_ir(
            &mappa,
            "[regi.jpg]\ncaption=Új felirat\nbackuphash=jel\nrotate=rotate(1)\n[uj.jpg]\nstar=yes\ncaption=Régi felirat\n",
        );
        ini_szakasz_atvitele(&mappa.join("regi.jpg"), &mappa.join("uj.jpg"));
        let ini = ini_olvas(&mappa);
        assert!(ini.contains("[uj.jpg]"), "új szakasz: {ini}");
        assert!(ini.contains("star=yes"), "a csillag marad: {ini}");
        assert!(
            ini.contains("caption=Új felirat"),
            "a felirat átkerül: {ini}"
        );
        assert!(
            !ini.contains("Régi felirat"),
            "a régi felirat nem marad: {ini}"
        );
        assert!(ini.contains("backuphash=jel"), "a jel is átkerül: {ini}");
        assert!(
            ini.contains("rotate=rotate(1)"),
            "a többi kulcs a régi szakaszban marad: {ini}"
        );
    }

    #[test]
    fn az_orzo_eldobasa_megvarja_a_megkezdett_ini_irast() {
        let mappa = proba_mappa("orzo");
        let jel = mappa.join("kesz.txt");
        let mut orzo = Atnevezesek::default();
        let szal = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            let _ = std::fs::write(&jel, "kesz");
        });
        orzo.ini_szalak.push(szal);
        drop(orzo);
        assert!(
            mappa.join("kesz.txt").exists(),
            "a bezárás megvárta a megkezdett írást"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_nem_utf8_nevu_kep_szakasza_kimarad() {
        use std::os::unix::ffi::OsStrExt;
        let mappa = proba_mappa("nem-utf8");
        let eredeti = "[regi.jpg]\ncaption=Felirat\n";
        ini_ir(&mappa, eredeti);
        let rossz_nev = std::ffi::OsStr::from_bytes(b"rossz-\xff.jpg");
        ini_szakasz_atvitele(&mappa.join("regi.jpg"), &mappa.join(rossz_nev));
        assert_eq!(ini_olvas(&mappa), eredeti, "az ini változatlan marad");
    }
}
