//! A Windows valódi rendszermappái: Asztal, Dokumentumok, Képek, Zene, Videók (#662).
//!
//! A OneDrive a Képek, a Dokumentumok és az Asztal mappát átirányíthatja; ilyenkor a
//! `USERPROFILE\Pictures` nem a felhasználó Képek mappája, és a program rossz helyen keresne. A
//! közvetlen `SHGetKnownFolderPath` hívás `unsafe` vagy új külső csomag volna, ezért a rendszer
//! PowerShellje kérdezi le, mint a meghajtókat (`elso_inditas_meghajtok.rs`): a .NET
//! `[Environment]::GetFolderPath` ugyanazt az átirányított útvonalat adja. Az útvonal UTF-16
//! kódegységek számsoraként jön át, így az ékezetes mappanév a konzol kódlapjától függetlenül ép
//! marad. A lekérdezés folyamatonként egyszer fut; hiba esetén nincs valódi mappa, és a hívó a
//! saját mappa alatti alapnévre esik vissza.

use std::path::PathBuf;
use std::sync::OnceLock;

/// A lekérdezett mappák a `SpecialFolder` nevükkel, a kimenet sorrendjében.
const NEVEK: [&str; 5] = [
    "DesktopDirectory",
    "MyDocuments",
    "MyPictures",
    "MyMusic",
    "MyVideos",
];

/// Soronként `név=kódegységek vesszővel`; az üres útvonalú (nem létező) mappa sora üres értékű.
/// A `DoNotVerify` a még nem létező mappa útvonalát is megadja; a létezést a hívó nézi.
const PARANCS: &str = "foreach ($n in 'DesktopDirectory','MyDocuments','MyPictures','MyMusic',\
'MyVideos') { $p = [Environment]::GetFolderPath([Environment+SpecialFolder]$n, \
[Environment+SpecialFolderOption]::DoNotVerify); $n + '=' + (([int[]][char[]]$p) -join ',') }";

/// A rendszer valódi mappái; ami nem kérdezhető le, az `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ValodiMappak {
    pub asztal: Option<PathBuf>,
    pub dokumentumok: Option<PathBuf>,
    pub kepek: Option<PathBuf>,
    pub zene: Option<PathBuf>,
    pub videok: Option<PathBuf>,
}

impl ValodiMappak {
    /// A mappa az XDG-kulcsa szerint, ahogy a többi rendszer beállításai is hivatkoznak rá.
    pub(crate) fn xdg_kulcsra(&self, kulcs: &str) -> Option<PathBuf> {
        match kulcs {
            "XDG_DESKTOP_DIR" => self.asztal.clone(),
            "XDG_DOCUMENTS_DIR" => self.dokumentumok.clone(),
            "XDG_PICTURES_DIR" => self.kepek.clone(),
            "XDG_MUSIC_DIR" => self.zene.clone(),
            "XDG_VIDEOS_DIR" => self.videok.clone(),
            _ => None,
        }
    }
}

/// A futó rendszer valódi mappái. Windowson az első hívás elindítja a PowerShellt, ezért
/// háttérszálon hívandó; a többi hívás a kész eredményt kapja. Más rendszeren üres.
pub(crate) fn rendszer() -> &'static ValodiMappak {
    static MAPPAK: OnceLock<ValodiMappak> = OnceLock::new();
    MAPPAK.get_or_init(|| {
        if cfg!(windows) {
            lekerdez()
        } else {
            ValodiMappak::default()
        }
    })
}

fn lekerdez() -> ValodiMappak {
    match crate::elso_inditas::meghajtok::powershell_kimenet(PARANCS) {
        Ok(kimenet) => mappak_a_kimenetbol(&kimenet),
        Err(hiba) => {
            crate::naplo(&format!("a rendszermappak nem kerhetok le: {hiba}"));
            ValodiMappak::default()
        }
    }
}

/// Egy sor értéke útvonalként; a hibás számsor és az üres érték nem útvonal.
fn utvonal(ertek: &str) -> Option<PathBuf> {
    let egysegek = ertek
        .split(',')
        .map(|szam| szam.trim().parse::<u16>())
        .collect::<Result<Vec<u16>, _>>()
        .ok()?;
    String::from_utf16(&egysegek)
        .ok()
        .filter(|ut| !ut.is_empty())
        .map(PathBuf::from)
}

/// A kimenet soraiból a mappák; az ismeretlen sor (például figyelmeztetés) kimarad.
fn mappak_a_kimenetbol(kimenet: &[u8]) -> ValodiMappak {
    let szoveg = String::from_utf8_lossy(kimenet);
    let erteke = |nev: &str| {
        szoveg
            .lines()
            .filter_map(|sor| sor.trim().split_once('='))
            .find(|(talalt, _)| *talalt == nev)
            .and_then(|(_, ertek)| utvonal(ertek))
    };
    let [asztal, dokumentumok, kepek, zene, videok] = NEVEK.map(erteke);
    ValodiMappak {
        asztal,
        dokumentumok,
        kepek,
        zene,
        videok,
    }
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn kodolva(ut: &str) -> String {
        ut.encode_utf16()
            .map(|egyseg| egyseg.to_string())
            .collect::<Vec<_>>()
            .join(",")
    }

    /// A OneDrive-ra átirányított, ékezetes Képek mappa épen jön át, és nem a
    /// `USERPROFILE\Pictures` lesz belőle.
    #[test]
    fn az_atiranyitott_ekezetes_mappa_epen_jon_at_662() {
        let kepek = r"C:\Users\felhasználó\OneDrive\Képek";
        let asztal = r"D:\Áthelyezett\Asztal 𝄞";
        let kimenet = format!(
            "DesktopDirectory={}\r\nMyDocuments=\r\nMyPictures={}\r\nWARNING: valami\r\n",
            kodolva(asztal),
            kodolva(kepek)
        );

        let mappak = mappak_a_kimenetbol(kimenet.as_bytes());

        assert_eq!(mappak.kepek, Some(PathBuf::from(kepek)));
        assert_eq!(mappak.asztal, Some(PathBuf::from(asztal)));
        assert_eq!(mappak.dokumentumok, None, "az üres útvonal nem mappa");
        assert_eq!(mappak.zene, None, "a hiányzó sor nem mappa");
        assert_eq!(mappak.xdg_kulcsra("XDG_PICTURES_DIR"), mappak.kepek);
        assert_eq!(mappak.xdg_kulcsra("XDG_DESKTOP_DIR"), mappak.asztal);
        assert_eq!(mappak.xdg_kulcsra("XDG_VIDEOS_DIR"), None);
        assert_eq!(mappak.xdg_kulcsra("XDG_ISMERETLEN"), None);
    }

    #[test]
    fn a_hibas_szamsor_es_az_ures_kimenet_nem_ad_mappat_662() {
        let kimenet = b"MyPictures=67,58,x\r\nMyMusic=70000\r\nMyVideos=55296\r\n";

        assert_eq!(mappak_a_kimenetbol(kimenet), ValodiMappak::default());
        assert_eq!(mappak_a_kimenetbol(b""), ValodiMappak::default());
    }

    /// A parancs pontosan a kimenetben várt neveket kérdezi le.
    #[test]
    fn a_parancs_minden_vart_nevet_lekerdez_662() {
        for nev in NEVEK {
            assert!(PARANCS.contains(&format!("'{nev}'")), "hiányzik: {nev}");
        }
    }

    /// A valódi lekérdezés; csak a Windows CI futtatja. A Képek mappa létezik, és a rendszer
    /// szerinti útvonala abszolút.
    #[cfg(windows)]
    #[test]
    fn windowson_a_kepek_mappa_lekerdezheto_662() {
        let mappak = lekerdez();

        let kepek = mappak.kepek.unwrap_or_default();
        assert!(kepek.is_absolute(), "nem abszolút: {}", kepek.display());
        assert!(mappak.dokumentumok.is_some());
        assert!(mappak.asztal.is_some());
    }
}
