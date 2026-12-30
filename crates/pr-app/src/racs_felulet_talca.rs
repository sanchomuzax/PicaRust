//! A képtálca (#967) azon műveletei, amelyekhez a rács kezelője kell: a rács kijelölése, a
//! gyorstár és a figyelő.

use std::collections::BTreeSet;
use std::path::PathBuf;

use slint::ComponentHandle;

use super::{FeluletiEsemeny, Kezelo};
use crate::keptalca::felulet::{album, TalcaEsemeny};
use crate::{AppWindow, HibasavAllapot};

impl Kezelo {
    pub(super) fn talca_esemeny(&mut self, app: &AppWindow, esemeny: TalcaEsemeny) {
        match esemeny {
            TalcaEsemeny::Megjelenites => self.talca_megjelenites(app),
            TalcaEsemeny::Csillag => {
                let utak = self.talca_celkepek(app);
                self.talca_csillag(app, utak);
            }
            TalcaEsemeny::CsillagGomb => {
                let utak = self.csillaggomb_kepei(app);
                self.talca_csillag(app, utak);
            }
            TalcaEsemeny::AlbumhozAd(token, utak) => {
                self.talca_albumhoz(token, utak);
            }
            TalcaEsemeny::AlbumbolKivesz(token, utak) => {
                self.albumbol(token, utak);
            }
            TalcaEsemeny::UjAlbum => self.talca_uj_album(app),
            // az üres albumsorra ejtett képek (PicasaPy `createAlbumFromDrop`)
            TalcaEsemeny::UjAlbumKepekkel(utak) if utak.is_empty() => {}
            TalcaEsemeny::UjAlbumKepekkel(utak) => self.talca_uj_album_kepekkel(app, utak),
            TalcaEsemeny::KepmenuUjAlbum => self.kepmenu_uj_album(app),
            TalcaEsemeny::Athelyezes(utak, cel) => self.athelyezes.kerelem(utak, cel),
            TalcaEsemeny::AlbumKesz(token, utak, eredmeny, vagolaprol) => {
                self.varakozo_iras_kesz();
                if let Err(hiba) = eredmeny {
                    talca_hiba(app, "Albumhoz adás sikertelen", &hiba);
                    // a hiba előtt kiírt mappák tagsága már a lemezen van
                    self.talca_mappak_ujraolvasasa(&utak);
                    return;
                }
                let nezet = {
                    let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
                    oldalsav.albumok.albumlista.tagokat_felvesz(&token, &utak);
                    oldalsav.szinkronizal(app);
                    oldalsav.albumok.nezet()
                };
                if let Some(nezet) = nezet {
                    if app.get_aktiv_album().as_str() == token {
                        self.album_nezetet_frissit(app, &nezet);
                    }
                }
                if vagolaprol {
                    self.athelyezes
                        .urites_sikeres_album_beillesztes_utan(app, &utak);
                }
                self.talca_mappak_ujraolvasasa(&utak);
            }
            TalcaEsemeny::AlbumbolKiveve(token, utak, eredmeny) => {
                self.varakozo_iras_kesz();
                match eredmeny {
                    Ok(()) => self.albumbol_kiveve(app, &token, &utak),
                    Err(hiba) => talca_hiba(app, "Az eltávolítás az albumból sikertelen", &hiba),
                }
                self.talca_mappak_ujraolvasasa(&utak);
            }
            TalcaEsemeny::CsillagKesz(utak, kiirt, eredmeny) => {
                self.varakozo_iras_kesz();
                let mut sorok = Vec::new();
                let mut valtozas = std::collections::HashMap::new();
                {
                    let mut allapot = self.allapot.borrow_mut();
                    for (ut, csillag) in &kiirt {
                        if allapot.csillag_e(ut) != *csillag {
                            sorok.extend(allapot.csillag_kapcsol(ut));
                            valtozas.insert(ut.clone(), *csillag);
                        }
                    }
                }
                if !sorok.is_empty() {
                    let _ = self.felulet_ki.send(FeluletiEsemeny::SorokValtoztak(sorok));
                }
                if !valtozas.is_empty() {
                    self.csillag_valtozott(app, &valtozas);
                }
                if !kiirt.is_empty() {
                    crate::keptalca::felulet::adatok_frissultek(app);
                }
                if let Err(hiba) = eredmeny {
                    talca_hiba(app, "A csillagozás nem menthető", &hiba);
                }
                self.talca_mappak_ujraolvasasa(&utak);
            }
            TalcaEsemeny::Level => self.talca_level(app),
            TalcaEsemeny::LevelKesz(eredmeny) => {
                let sav = app.global::<HibasavAllapot>();
                if sav.get_ertesites_szoveg().as_str() == LEVEL_ELKESZITES {
                    sav.set_ertesites_szoveg("".into());
                }
                if let Err(hiba) = eredmeny {
                    sav.set_szoveg(hiba.into());
                }
            }
        }
    }

    /// A tálca E-mail gombja (#983), a PicasaPy `sendSelectionByEmail` útja: a tálca
    /// tartalma nyer, ha nem üres, különben a kijelölés, nézőben a látott kép. A
    /// küldés indítása háttérszálon fut, a felület szála lemezt nem érint.
    fn talca_level(&mut self, app: &AppWindow) {
        let talca = crate::keptalca::felulet::talca_utak();
        let utak = if talca.is_empty() {
            self.talca_celkepek(app)
        } else {
            talca
        };
        if utak.is_empty() {
            return;
        }
        app.global::<HibasavAllapot>()
            .set_ertesites_szoveg(LEVEL_ELKESZITES.into());
        let ki = self.felulet_ki.clone();
        std::thread::spawn(move || {
            let eredmeny = level_inditas(&utak);
            let _ = ki.send(FeluletiEsemeny::Talca(TalcaEsemeny::LevelKesz(eredmeny)));
        });
    }

    /// A nézőben a látott kép, rácsban a kijelölt képek (PicasaPy `photoActionRows`).
    pub(in crate::felulet) fn talca_celkepek(&self, app: &AppWindow) -> Vec<PathBuf> {
        if app.get_nezo_nyitva() {
            self.allapot.borrow().nezo_celkep_ut().into_iter().collect()
        } else {
            self.allapot.borrow().kijelolt_utak()
        }
    }

    /// PicasaPy `nezdEsSzerkeszd`: a rács első kijelölt képe, kijelölés nélkül az első kép.
    fn talca_megjelenites(&mut self, app: &AppWindow) {
        if app.get_nezo_nyitva() || self.allapot.borrow().fotok.is_empty() {
            return;
        }
        let id = self.allapot.borrow().kijelolt_elso().unwrap_or(0);
        app.invoke_kep_megnyitva(i32::try_from(id).unwrap_or(-1));
    }

    /// PicasaPy `trayStarButton`: a nézőben a látott, egynél több kijelöltnél a kijelölt képek,
    /// különben a fókuszkép, akkor is, ha a kijelölését Ctrl-lel visszavonták.
    pub(in crate::felulet) fn csillaggomb_kepei(&self, app: &AppWindow) -> Vec<PathBuf> {
        let kepek = self.talca_celkepek(app);
        if app.get_nezo_nyitva() || kepek.len() > 1 {
            return kepek;
        }
        let fokusz = usize::try_from(app.get_fokuszalt_kep()).ok();
        let allapot = self.allapot.borrow();
        fokusz
            .and_then(|id| allapot.fotok.get(id))
            .map(|foto| foto.ut.clone())
            .into_iter()
            .collect()
    }

    pub(in crate::felulet) fn talca_csillag(
        &mut self,
        app: &AppWindow,
        utak: Vec<PathBuf>,
    ) -> bool {
        let mut sorok = Vec::new();
        let celok: Vec<(PathBuf, Option<bool>)> = {
            let mut allapot = self.allapot.borrow_mut();
            utak.into_iter()
                .map(|ut| {
                    let nezetben = allapot.foto_id_ut(&ut).is_some();
                    if nezetben || allapot.csillag_e(&ut) {
                        sorok.extend(allapot.csillag_kapcsol(&ut));
                        let csillag = allapot.csillag_e(&ut);
                        (ut, Some(csillag))
                    } else {
                        (ut, None)
                    }
                })
                .collect()
        };
        if celok.is_empty() {
            return false;
        }
        crate::keptalca::felulet::adatok_frissultek(app);
        if !sorok.is_empty() {
            let _ = self.felulet_ki.send(FeluletiEsemeny::SorokValtoztak(sorok));
        }
        let ki = self.felulet_ki.clone();
        // két gyors váltás a kattintás sorrendjében íródik ki
        self.athelyezes.irok.sorban(move || {
            let (kiirt, eredmeny) = album::csillagot_valt_vagy_ir(&celok);
            let utak = celok.into_iter().map(|(ut, _)| ut).collect();
            let _ = ki.send(FeluletiEsemeny::Talca(TalcaEsemeny::CsillagKesz(
                utak, kiirt, eredmeny,
            )));
        });
        true
    }

    /// „Albumhoz adás” és az albumsorra ejtés: a képek a megadott albumba, háttérszálon.
    pub(in crate::felulet) fn talca_albumhoz(&mut self, token: String, utak: Vec<PathBuf>) -> bool {
        self.talca_albumhoz_belso(token, utak, false)
    }

    /// Beillesztés saját albumba a vágólapról (#988).
    pub(crate) fn talca_albumhoz_vagolapbol(&mut self, token: String, utak: Vec<PathBuf>) {
        self.talca_albumhoz_belso(token, utak, true);
    }

    /// Igaz, ha az írás elindult.
    fn talca_albumhoz_belso(
        &mut self,
        token: String,
        utak: Vec<PathBuf>,
        vagolaprol: bool,
    ) -> bool {
        if utak.is_empty() {
            return false;
        }
        let index_ut = self
            .gyorstar
            .as_deref()
            .map(|gyorstar| gyorstar.join(crate::munkasok::INDEX_FAJL));
        let tag_mappak: Vec<PathBuf> = self
            .oldalsav_kezelo
            .borrow()
            .albumok
            .albumlista
            .albumok()
            .iter()
            .filter(|sor| sor.token() == token)
            .flat_map(|sor| sor.tagok())
            .filter_map(|ut| ut.parent().map(PathBuf::from))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let ki = self.felulet_ki.clone();
        self.athelyezes.irok.sorban(move || {
            let eredmeny = album::albumhoz_ad(&utak, &token, index_ut.as_deref(), &tag_mappak);
            let _ = ki.send(FeluletiEsemeny::Talca(TalcaEsemeny::AlbumKesz(
                token, utak, eredmeny, vagolaprol,
            )));
        });
        true
    }

    /// „Eltávolítás az albumból” (#990): a hozzáadással közös sorban, így két gyors művelet a
    /// kérés sorrendjében íródik ki.
    pub(in crate::felulet) fn albumbol(&mut self, token: String, utak: Vec<PathBuf>) -> bool {
        if utak.is_empty() || token.is_empty() {
            return false;
        }
        let ki = self.felulet_ki.clone();
        self.athelyezes.irok.sorban(move || {
            let eredmeny = album::albumbol_kivesz(&utak, &token);
            let _ = ki.send(FeluletiEsemeny::Talca(TalcaEsemeny::AlbumbolKiveve(
                token, utak, eredmeny,
            )));
        });
        true
    }

    /// A kivett képek azonnal eltűnnek az album sorából és a nyitott album rácsából.
    fn albumbol_kiveve(&mut self, app: &AppWindow, token: &str, utak: &[PathBuf]) {
        if token == "]star" {
            // a rács csillagjele is azonnal lekerül, nem csak a csillagozottak sora fogy
            let mut sorok = Vec::new();
            {
                let mut allapot = self.allapot.borrow_mut();
                for ut in utak {
                    if allapot.csillag_e(ut) {
                        sorok.extend(allapot.csillag_kapcsol(ut));
                    }
                }
            }
            let _ = self.felulet_ki.send(FeluletiEsemeny::SorokValtoztak(sorok));
            let levett = utak.iter().map(|ut| (ut.clone(), false)).collect();
            self.csillag_valtozott(app, &levett);
            return;
        }
        let nezet = {
            let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
            oldalsav.albumok.albumlista.tagokat_levesz(token, utak);
            oldalsav.szinkronizal(app);
            oldalsav.albumok.nezet()
        };
        if let Some(nezet) = nezet {
            self.album_nezetet_frissit(app, &nezet);
        }
    }

    /// PicasaPy `openNewAlbumProperties(currentFolder, photoActionRows(), ...)`: az „Album
    /// tulajdonságai” ablak a kijelölt képekkel.
    fn talca_uj_album(&mut self, app: &AppWindow) {
        let kepek = self.talca_celkepek(app);
        self.talca_uj_album_kepekkel(app, kepek);
    }

    /// PicasaPy `openNewAlbumProperties`: a menüből kijelölés nélkül is megnyílik, üres albumhoz.
    fn talca_uj_album_kepekkel(&mut self, app: &AppWindow, kepek: Vec<PathBuf>) {
        self.uj_mappaba(app, true);
        self.athelyezes.uj_album_kepei(kepek);
    }

    /// A kép helyi menüjének „Új album…” sora (PicasaPy `openAddToNewAlbum`, #990): a kijelölt,
    /// nézőben a látott képpel; a dátum az elsőként kijelölt kép ideje mínusz egy másodperc
    /// (PicasaPy `rows[0]`: a kijelölés, nem a rács sorrendje).
    pub(in crate::felulet) fn kepmenu_uj_album_rogzites(
        &self,
        app: &AppWindow,
    ) -> (Vec<PathBuf>, String, Option<PathBuf>) {
        let kepek = if app.get_nezo_nyitva() {
            self.talca_celkepek(app)
        } else {
            self.allapot.borrow().kijelolt_utak_valasztas_szerint()
        };
        let felvetel = kepek.first().and_then(|elso| {
            self.allapot
                .borrow()
                .felirat_adatok()
                .get(elso.as_os_str())
                .and_then(|adat| adat.felveteli_ido.clone())
        });
        let datum = crate::athelyezes::uj_mappa::album_kezdo_datum(felvetel.as_deref());
        let (_, _, cel) = self.uj_mappaba_rogzites(app);
        (kepek, datum, cel)
    }

    fn kepmenu_uj_album(&mut self, app: &AppWindow) {
        let (kepek, datum, cel) = self.kepmenu_uj_album_rogzites(app);
        if kepek.is_empty() {
            return;
        }
        self.uj_mappaba_utak(app, true, Vec::new(), None, cel);
        self.athelyezes.uj_album_kepei(kepek);
        self.athelyezes.uj_album_datum(app, &datum);
    }

    /// A megírt mappák újraolvasása: az albumlista és a csillagok a lemez szerint frissülnek.
    pub(in super::super) fn talca_mappak_ujraolvasasa(&self, utak: &[PathBuf]) {
        let mappak: BTreeSet<PathBuf> = utak
            .iter()
            .filter_map(|ut| ut.parent().map(PathBuf::from))
            .collect();
        for mappa in mappak {
            self.figyelo_olvasas.ujraolvasast_ker(mappa);
        }
    }
}

fn talca_hiba(app: &AppWindow, mi: &str, hiba: &str) {
    app.global::<HibasavAllapot>()
        .set_szoveg(format!("{mi}: {hiba}").into());
}

/// A PicasaPy előkészítés jelzése a közös sávban, amíg a küldés elindul.
const LEVEL_ELKESZITES: &str = "Mellékletek előkészítése…";

/// A levél tárgya a képszám szerint, a PicasaPy szövegének magyar alakja.
fn level_targy(darab: usize) -> String {
    if darab == 1 {
        "Küldök egy képet".to_owned()
    } else {
        format!("Küldök {darab} képet")
    }
}

/// A levél törzse a képszám szerint, a PicasaPy szövegének magyar alakja.
fn level_torzs(darab: usize) -> String {
    format!("Ön {darab} képet kapott.\n\n")
}

/// Az `xdg-email` parancssora: tárgy, törzs és képenként egy csatolt kép. Lista, nem
/// egyetlen sor, ezért a fájlnevek idézés nélkül is átmennek.
fn level_parancssor(utak: &[PathBuf]) -> Vec<std::ffi::OsString> {
    let mut sor: Vec<std::ffi::OsString> = vec![
        "--utf8".into(),
        "--subject".into(),
        level_targy(utak.len()).into(),
        "--body".into(),
        level_torzs(utak.len()).into(),
    ];
    for ut in utak {
        sor.push("--attach".into());
        sor.push(ut.clone().into_os_string());
    }
    sor
}

/// A `mailto:` cím csatolt kép nélkül, a tárgy és a törzs százalékjellel kódolva.
fn level_cim(darab: usize) -> String {
    format!(
        "mailto:?subject={}&body={}",
        szazalek_kodolas(&level_targy(darab)),
        szazalek_kodolas(&level_torzs(darab))
    )
}

fn szazalek_kodolas(szoveg: &str) -> String {
    let mut kodolt = String::new();
    for bajt in szoveg.bytes() {
        match bajt {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                kodolt.push(char::from(bajt));
            }
            _ => kodolt.push_str(&format!("%{bajt:02X}")),
        }
    }
    kodolt
}

/// A rendszer e-mail programjának indítása háttérszálon. Linuxon az `xdg-email` viszi a
/// csatolt képeket, a kilépési kódját legfeljebb öt másodpercig várjuk, ahogy a
/// PicasaPy. Ennek híján üres levél nyílik, és a figyelmeztetés a hibasávba kerül.
fn level_inditas(utak: &[PathBuf]) -> Result<(), String> {
    #[cfg(test)]
    {
        if let Ok(mut rogzitett) = crate::keptalca::felulet::LEVEL_ROGZITES.lock() {
            rogzitett.push(utak.to_vec());
        }
        return Ok(());
    }
    #[cfg(not(test))]
    {
        use std::process::Command;
        match Command::new("xdg-email")
            .args(level_parancssor(utak))
            .spawn()
        {
            Ok(mut folyamat) => {
                for _ in 0..50 {
                    match folyamat.try_wait() {
                        Ok(Some(allapot)) if allapot.success() => return Ok(()),
                        Ok(Some(_)) => break,
                        Ok(None) => std::thread::sleep(std::time::Duration::from_millis(100)),
                        Err(_) => break,
                    }
                }
                // ha a program nyitva tartja a folyamatot, az indítás elindultnak számít
                if matches!(folyamat.try_wait(), Ok(None)) {
                    return Ok(());
                }
                Err("Nem található levelezőprogram.".to_owned())
            }
            Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => {
                level_ures_nyitas(utak.len())
            }
            Err(hiba) => Err(hiba.to_string()),
        }
    }
}

/// Üres levél nyitása csatolt kép nélkül, a PicasaPy figyelmeztetésével.
#[cfg(not(test))]
fn level_ures_nyitas(darab: usize) -> Result<(), String> {
    use std::process::Command;
    let cim = level_cim(darab);
    let nyitva = if cfg!(windows) {
        Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &cim])
            .spawn()
    } else if cfg!(target_os = "macos") {
        Command::new("open").arg(&cim).spawn()
    } else {
        Command::new("xdg-open").arg(&cim).spawn()
    };
    match nyitva {
        Ok(_) => Err(
            "Nem található csatolmányt támogató levelezőprogram; üres levél nyílik, \
             a képek csatolása nélkül."
                .to_owned(),
        ),
        Err(_) => Err("Nem található levelezőprogram.".to_owned()),
    }
}

#[cfg(test)]
mod level_tesztek {
    use super::*;

    #[test]
    fn a_level_targya_es_torzse_a_kepszam_szerint_szol() {
        assert_eq!(level_targy(1), "Küldök egy képet");
        assert_eq!(level_targy(3), "Küldök 3 képet");
        assert_eq!(level_torzs(1), "Ön 1 képet kapott.\n\n");
        assert_eq!(level_torzs(3), "Ön 3 képet kapott.\n\n");
    }

    #[test]
    fn a_level_parancssora_kepeket_csatol() {
        let utak = vec![PathBuf::from("album/a.jpg"), PathBuf::from("album/b.jpg")];
        let sor: Vec<String> = level_parancssor(&utak)
            .iter()
            .map(|darab| darab.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            sor,
            [
                "--utf8",
                "--subject",
                "Küldök 2 képet",
                "--body",
                "Ön 2 képet kapott.\n\n",
                "--attach",
                "album/a.jpg",
                "--attach",
                "album/b.jpg",
            ]
        );
    }

    #[test]
    fn a_level_cime_kodolt_targyat_es_torzset_visz() {
        let cim = level_cim(1);
        assert!(cim.starts_with("mailto:?subject="), "{cim}");
        assert!(!cim.contains(' '), "{cim}");
        assert!(cim.contains("%C3%96n%201%20k%C3%A9pet"), "{cim}");
    }
}
