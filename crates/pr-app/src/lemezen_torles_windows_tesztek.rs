use super::parancs_szovege;

/// A Lomtár elemei soronként: név, eredeti hely, a lomtári út.
#[cfg(windows)]
fn lomtar_elemei() -> Result<Vec<(String, String, String)>, String> {
    let parancs = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; \
         $shell = New-Object -ComObject Shell.Application; \
         $lomtar = $shell.Namespace(10); \
         foreach ($elem in $lomtar.Items()) { \
         $nev = $lomtar.GetDetailsOf($elem, 0); \
         $hely = $lomtar.GetDetailsOf($elem, 1); \
         [Console]::WriteLine($nev + '|' + $hely + '|' + $elem.Path) }";
    let kimenet = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", parancs])
        .output()
        .map_err(|hiba| format!("a Lomtár olvasása nem indul: {hiba}"))?;
    if !kimenet.status.success() {
        return Err("a Lomtár olvasása nem sikerül".to_string());
    }
    Ok(String::from_utf8_lossy(&kimenet.stdout)
        .lines()
        .filter_map(|sor| {
            let mut reszek = sor.splitn(3, '|');
            Some((
                reszek.next()?.to_string(),
                reszek.next()?.to_string(),
                reszek.next()?.to_string(),
            ))
        })
        .collect())
}

/// Csak a saját elem törlődik a Lomtár elemei közül, a kísérő adataival együtt.
#[cfg(windows)]
fn sajat_elem_torlese(lomtar_ut: &str) -> Result<(), String> {
    let parancs = "Remove-Item -LiteralPath $env:PICARUST_LOMTAR_ELEM -Force; \
         $mappa = Split-Path $env:PICARUST_LOMTAR_ELEM; \
         $nev = (Split-Path $env:PICARUST_LOMTAR_ELEM -Leaf) -replace '^\\$R', '$I'; \
         $adat = Join-Path $mappa $nev; \
         if (Test-Path -LiteralPath $adat) { Remove-Item -LiteralPath $adat -Force }";
    let allapot = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", parancs])
        .env("PICARUST_LOMTAR_ELEM", lomtar_ut)
        .status()
        .map_err(|hiba| format!("a saját elem törlése nem indul: {hiba}"))?;
    if allapot.success() {
        Ok(())
    } else {
        Err("a saját elem törlése nem sikerül".to_string())
    }
}

/// A valódi Lomtárat vagy annak rendszerszintű beállításait használó próbák közös zárja,
/// hogy a párhuzamos próbafuttatásban ne módosítsák egymás környezetét.
#[cfg(windows)]
static LOMTAR_ZAR: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(windows)]
fn lomtar_zar() -> std::sync::MutexGuard<'static, ()> {
    LOMTAR_ZAR
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(windows)]
#[test]
fn a_fajl_a_rendszer_lomtaraba_kerul() -> Result<(), String> {
    use super::rendszer_lomtarba;
    let _zar = lomtar_zar();
    let mappa = std::env::temp_dir().join(format!("picarust-lomtar-proba-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    // ékezetes és szóközös név, egyedi jelöléssel
    let nev = format!("árvíztűrő kép {}.jpg", std::process::id());
    let fajl = mappa.join(&nev);
    std::fs::write(&fajl, b"proba").map_err(|hiba| hiba.to_string())?;
    let eredmeny = rendszer_lomtarba(&fajl);
    assert!(
        eredmeny.is_ok(),
        "a lomtárba helyezés sikerül: {eredmeny:?}"
    );
    assert!(!fajl.exists(), "a fájl eltűnt a helyéről");
    // a Lomtár a rövid mappanevet hosszan írja ki, az ismert kiterjesztést pedig elrejtheti
    let elemek = lomtar_elemei()?;
    let jeloles = nev.trim_end_matches(".jpg");
    let (_, elem_hely, lomtar_ut) = elemek
        .iter()
        .find(|(elem_nev, _, _)| elem_nev.trim_end_matches(".jpg") == jeloles)
        .ok_or_else(|| {
            format!(
                "a fájl nincs a Lomtár {} eleme között: {:?}",
                elemek.len(),
                elemek.iter().rev().take(5).collect::<Vec<_>>()
            )
        })?;
    let valodi = |ut: &std::path::Path| std::fs::canonicalize(ut).map_err(|h| h.to_string());
    assert_eq!(
        valodi(std::path::Path::new(elem_hely))?,
        valodi(&mappa)?,
        "az eredeti hely"
    );
    // a tartalom is megvan: a kép visszaállítható, nem végleg törlődött
    let tartalom = std::fs::read(lomtar_ut).map_err(|hiba| hiba.to_string())?;
    assert_eq!(tartalom, b"proba", "a lomtári fájl tartalma");
    sajat_elem_torlese(lomtar_ut)?;
    let _ = std::fs::remove_dir(&mappa);
    // nem létező út hibát ad, fájl nem keletkezik
    let hianyzo = mappa.join("nincs ilyen fájl.jpg");
    assert!(
        rendszer_lomtarba(&hianyzo).is_err(),
        "a hiányzó út hibát ad"
    );
    assert!(!hianyzo.exists(), "a hiányzó út nem keletkezik");
    Ok(())
}

#[cfg(windows)]
#[test]
fn a_torles_a_lomtarat_valasztja_es_a_kep_szakasza_megmarad() -> Result<(), String> {
    let _zar = lomtar_zar();
    let mappa =
        std::env::temp_dir().join(format!("picarust-lomtar-szakasz-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let kep = mappa.join("kep.jpg");
    let ini = mappa.join(".picasa.ini");
    std::fs::write(&kep, b"proba").map_err(|hiba| hiba.to_string())?;
    std::fs::write(&ini, b"[kep.jpg]\r\nstar=yes\r\n").map_err(|hiba| hiba.to_string())?;
    assert!(
        super::super::lomtarba_kerulhet(&kep, false),
        "végleges törlést kérne"
    );
    let (toroltek, hibak) = super::super::torles_vegrehajt(vec![kep.clone()], true, None);
    assert_eq!((toroltek, hibak), (vec![kep.clone()], Vec::new()));
    assert!(!kep.exists(), "a kép a helyén maradt");
    let szoveg = std::fs::read_to_string(&ini).map_err(|hiba| hiba.to_string())?;
    assert!(szoveg.contains("[kep.jpg]"), "{szoveg}");
    drop(std::fs::remove_dir_all(&mappa));
    Ok(())
}

/// A mostani jelzőkkel, az őr NÉLKÜL futtatott törlés kilépési kódja: ezt méri a próba.
#[cfg(windows)]
fn nyers_torles(ut: &str) -> Result<Option<i32>, String> {
    let parancs = [super::PARANCS_ELEJE, super::PARANCS_TORLES].concat();
    let mut gyerek = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &parancs])
        .env("PICARUST_TORLES_UT", ut)
        .spawn()
        .map_err(|hiba| format!("a nyers törlés nem indul: {hiba}"))?;
    let kezdet = std::time::Instant::now();
    while kezdet.elapsed() < std::time::Duration::from_secs(120) {
        if let Some(allapot) = gyerek.try_wait().map_err(|hiba| hiba.to_string())? {
            return Ok(allapot.code());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    drop(gyerek.kill());
    Err("a nyers törlés 120 mp alatt nem ért véget (párbeszédre várhat)".to_string())
}

/// `subst` meghajtó a próba saját mappájára; eldobáskor leválik.
#[cfg(windows)]
struct Subst(String);

#[cfg(windows)]
impl Drop for Subst {
    fn drop(&mut self) {
        let parancs = [self.0.as_str(), "/D"];
        drop(std::process::Command::new("subst").args(parancs).status());
    }
}

#[cfg(windows)]
fn subst(mappa: &std::path::Path) -> Result<Subst, String> {
    for betu in ('P'..='Z').rev() {
        let meghajto = format!("{betu}:");
        if std::path::Path::new(&format!("{meghajto}\\")).exists() {
            continue;
        }
        let allapot = std::process::Command::new("subst")
            .arg(&meghajto)
            .arg(mappa)
            .status()
            .map_err(|hiba| format!("a subst nem indul: {hiba}"))?;
        if allapot.success() {
            return Ok(Subst(meghajto));
        }
    }
    Err("nincs szabad meghajtóbetű a subst számára".to_string())
}

/// Lomtár nélküli úton (a saját ideiglenes mappa UNC-n és `subst` meghajtón) a kép a kérdés
/// előtt nem törlődhet. A `MERES 722` sorok azt is kiírják, mit tesz a Shell a mostani
/// jelzőkkel az őr nélkül: a kilépési kódot, és hogy a fájl megmaradt-e.
#[cfg(windows)]
#[test]
fn lomtar_nelkuli_uton_a_kep_a_helyen_marad_es_kerdest_ker() -> Result<(), String> {
    let _zar = lomtar_zar();
    let folyamat = std::process::id();
    let mappa = std::env::temp_dir().join(format!("picarust-lomtar-nelkul-{folyamat}"));
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let teljes = mappa.to_string_lossy().into_owned();
    let (betu, maradek) = teljes
        .split_once(":\\")
        .ok_or("az ideiglenes mappa nem meghajtóbetűs")?;
    let unc = format!("\\\\localhost\\{betu}$\\{maradek}");
    let meghajto = subst(&mappa)?;
    let utak = [("UNC", unc), ("subst", format!("{}\\", meghajto.0))];
    for (fajta, gyoker) in utak {
        let gyoker = gyoker.trim_end_matches('\\');
        let nev = format!("picarust-nyers-{fajta}-{folyamat}.jpg");
        std::fs::write(mappa.join(&nev), b"proba").map_err(|hiba| hiba.to_string())?;
        let kod = nyers_torles(&format!("{gyoker}\\{nev}"))?;
        let a_helyen = mappa.join(&nev).exists();
        let jeloles = nev.trim_end_matches(".jpg");
        let lomtarban = lomtar_elemei()?
            .into_iter()
            .find(|(elem, _, _)| elem.trim_end_matches(".jpg") == jeloles);
        let sor = format!(
            "MERES 722 őr nélkül, {fajta}: kilépési kód={kod:?}, a helyén={a_helyen}, \
             a Lomtárban={}\n",
            lomtarban.is_some()
        );
        std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes())
            .map_err(|hiba| hiba.to_string())?;
        if let Some((_, _, lomtar_ut)) = lomtarban {
            sajat_elem_torlese(&lomtar_ut)?;
        }
        // az őrrel: a kép marad, és a hívó külön kérdést kap
        let nev = format!("picarust-orzott-{fajta}-{folyamat}.jpg");
        std::fs::write(mappa.join(&nev), b"proba").map_err(|hiba| hiba.to_string())?;
        let ut = std::path::PathBuf::from(format!("{gyoker}\\{nev}"));
        let eredmeny = super::rendszer_lomtarba(&ut);
        assert!(
            matches!(eredmeny, Err(super::TorlesHiba::Azonnali)),
            "{fajta}: {eredmeny:?}"
        );
        let tartalom = std::fs::read(mappa.join(&nev)).map_err(|hiba| hiba.to_string())?;
        assert_eq!(tartalom, b"proba", "{fajta}: a kép a kérdés előtt eltűnt");
    }
    drop(meghajto);
    drop(std::fs::remove_dir_all(&mappa));
    Ok(())
}

#[cfg(windows)]
fn beallitas_leker(ut: &str, nev: &str) -> Result<String, String> {
    let parancs = "$ErrorActionPreference = 'Stop'; \
         $ut = $env:PICARUST_BEALLITAS_UT; \
         $nev = $env:PICARUST_BEALLITAS_NEV; \
         $regi = $null; \
         if (Test-Path -LiteralPath $ut) { \
         $regi = (Get-ItemProperty -LiteralPath $ut -ErrorAction SilentlyContinue).$nev }; \
         if ($null -eq $regi) { [Console]::WriteLine('nincs') } \
         else { [Console]::WriteLine($regi) }";
    let kimenet = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", parancs])
        .env("PICARUST_BEALLITAS_UT", ut)
        .env("PICARUST_BEALLITAS_NEV", nev)
        .output()
        .map_err(|hiba| format!("a beállítás olvasása nem indul: {hiba}"))?;
    if kimenet.status.success() {
        Ok(String::from_utf8_lossy(&kimenet.stdout).trim().to_string())
    } else {
        Err(format!(
            "a beállítás olvasása nem sikerül: {}",
            String::from_utf8_lossy(&kimenet.stderr).trim()
        ))
    }
}

#[cfg(windows)]
fn beallitas_ir(ut: &str, nev: &str, ertek: &str) -> Result<(), String> {
    let parancs = "$ErrorActionPreference = 'Stop'; \
         $ut = $env:PICARUST_BEALLITAS_UT; \
         $nev = $env:PICARUST_BEALLITAS_NEV; \
         $ertek = $env:PICARUST_BEALLITAS_ERTEK; \
         if ($ertek -eq 'nincs') { \
         if (Test-Path -LiteralPath $ut) { \
         Remove-ItemProperty -LiteralPath $ut -Name $nev -ErrorAction SilentlyContinue } } \
         else { \
         if (-not (Test-Path -LiteralPath $ut)) { New-Item -Path $ut -Force | Out-Null }; \
         Set-ItemProperty -LiteralPath $ut -Name $nev -Value ([int]$ertek) }";
    let kimenet = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", parancs])
        .env("PICARUST_BEALLITAS_UT", ut)
        .env("PICARUST_BEALLITAS_NEV", nev)
        .env("PICARUST_BEALLITAS_ERTEK", ertek)
        .output()
        .map_err(|hiba| format!("a beállítás írása nem indul: {hiba}"))?;
    if kimenet.status.success() {
        Ok(())
    } else {
        Err(format!(
            "a beállítás írása nem sikerül: {}",
            String::from_utf8_lossy(&kimenet.stderr).trim()
        ))
    }
}

/// A beállításjegyzék egy értékét ideiglenesen módosítja, és eldobáskor (hiba vagy pánik
/// esetén is) visszaállítja az eredeti állapotot.
#[cfg(windows)]
struct BeallitasOr {
    ut: String,
    nev: &'static str,
    regi: String,
    visszaallitva: bool,
}

#[cfg(windows)]
impl BeallitasOr {
    fn beallit(ut: String, nev: &'static str, uj_ertek: &str) -> Result<Self, String> {
        let regi = beallitas_leker(&ut, nev)?;
        beallitas_ir(&ut, nev, uj_ertek)?;
        Ok(Self {
            ut,
            nev,
            regi,
            visszaallitva: false,
        })
    }

    fn visszaallit(mut self) -> Result<(), String> {
        self.visszaallitva = true;
        beallitas_ir(&self.ut, self.nev, &self.regi)
    }
}

#[cfg(windows)]
impl Drop for BeallitasOr {
    fn drop(&mut self) {
        if !self.visszaallitva {
            drop(beallitas_ir(&self.ut, self.nev, &self.regi));
        }
    }
}

#[cfg(windows)]
fn kotet_beallitas_ut(mappa: &std::path::Path) -> Result<String, String> {
    let betu = mappa
        .to_string_lossy()
        .chars()
        .next()
        .ok_or("az ideiglenes mappa nem meghajtóbetűs")?;
    let parancs = "$ErrorActionPreference = 'Stop'; \
         $azonosito = (Get-Volume -DriveLetter $env:PICARUST_KORLAT_BETU).UniqueId; \
         if ($azonosito -notmatch '\\{[^}]+\\}') { exit 2 }; \
         [Console]::WriteLine(\
         'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\BitBucket\\Volume\\' \
         + $Matches[0])";
    let kimenet = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", parancs])
        .env("PICARUST_KORLAT_BETU", betu.to_string())
        .output()
        .map_err(|hiba| format!("a kötet lekérdezése nem indul: {hiba}"))?;
    if kimenet.status.success() {
        Ok(String::from_utf8_lossy(&kimenet.stdout).trim().to_string())
    } else {
        Err(format!(
            "a kötet lekérdezése nem sikerül: {}",
            String::from_utf8_lossy(&kimenet.stderr).trim()
        ))
    }
}

#[cfg(windows)]
fn beallitassal_azonnali_kerdest_ker(
    mappa_nev: &str,
    ut: String,
    kulcs_nev: &'static str,
    ertek: &str,
    tartalom: &[u8],
) -> Result<(), String> {
    // A zár előbb jön létre az őrnél, így eldobáskor az őr még zárt állapotban állítja vissza
    // a beállítást, és csak azután engedi el a kölcsönös kizárást.
    let _zar = lomtar_zar();
    let mappa = std::env::temp_dir().join(format!("{mappa_nev}-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let fajl = mappa.join("kep.jpg");
    std::fs::write(&fajl, tartalom).map_err(|hiba| hiba.to_string())?;
    let or = BeallitasOr::beallit(ut, kulcs_nev, ertek)?;
    let eredmeny = super::rendszer_lomtarba(&fajl);
    let vissza = or.visszaallit();
    assert!(
        matches!(eredmeny, Err(super::TorlesHiba::Azonnali)),
        "{kulcs_nev}: {eredmeny:?}"
    );
    let olvasott = std::fs::read(&fajl).map_err(|hiba| hiba.to_string())?;
    assert!(
        olvasott == tartalom,
        "{kulcs_nev}: a kép a kérdés előtt eltűnt vagy megváltozott ({} vs {} bájt)",
        olvasott.len(),
        tartalom.len()
    );
    vissza?;
    drop(std::fs::remove_dir_all(&mappa));
    Ok(())
}

/// A Lomtár korlátja fölötti fájl kérdést kér, és bájtra változatlanul a helyén marad.
/// Csak a CI eldobható gépén fut: a szűkebb korlát egy valódi felhasználó Lomtárát ürítené.
#[cfg(windows)]
#[test]
fn a_lomtar_meretkorlatjanal_nagyobb_fajl_kerdest_ker() -> Result<(), String> {
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return Ok(());
    }
    let ut = kotet_beallitas_ut(&std::env::temp_dir())?;
    let nagy = vec![7u8; 2 * 1024 * 1024];
    beallitassal_azonnali_kerdest_ker("picarust-lomtar-korlat", ut, "MaxCapacity", "1", &nagy)
}

/// Ha a Lomtár a kötetre ki van kapcsolva (`NukeOnDelete=1`), a törlés külön kérdést kér,
/// és a fájl bájtra változatlanul a helyén marad. Csak a CI gépén ír a beállításjegyzékbe.
#[cfg(windows)]
#[test]
fn a_lomtar_kikapcsolt_allapotban_kerdest_ker_es_a_fajl_helyben_marad() -> Result<(), String> {
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return Ok(());
    }
    let ut = kotet_beallitas_ut(&std::env::temp_dir())?;
    beallitassal_azonnali_kerdest_ker("picarust-lomtar-nuke", ut, "NukeOnDelete", "1", b"proba")
}

/// Ha a Lomtárat házirend tiltja (`NoRecycleFiles=1` a felhasználó `Policies\Explorer`
/// kulcsában), a törlés külön kérdést kér, és a fájl bájtra változatlanul a helyén marad.
/// Csak a CI gépén ír a beállításjegyzékbe.
#[cfg(windows)]
#[test]
fn a_lomtarat_tilto_hazirend_kerdest_ker_es_a_fajl_helyben_marad() -> Result<(), String> {
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return Ok(());
    }
    beallitassal_azonnali_kerdest_ker(
        "picarust-lomtar-hazirend",
        "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer".to_string(),
        "NoRecycleFiles",
        "1",
        b"proba",
    )
}

#[test]
fn a_parancs_a_torles_elott_ellenorzi_hogy_van_e_lomtar() {
    let szoveg = parancs_szovege();
    let hivas = szoveg.find("::SHFileOperationW([ref]").unwrap_or(0);
    assert!(hivas > 0, "nincs törlő hívás");
    for ellenorzes in [
        "$ut.StartsWith('\\\\')",
        "::GetVolumePathNameW(",
        "::GetDriveTypeW(",
        "::QueryDosDeviceW(",
        "$fajta -ne 3",
        ".NoRecycleFiles",
        "$p.NoRecycleFiles -eq 1",
        ".NukeOnDelete",
        "$b.NukeOnDelete -eq 1",
        ".MaxCapacity",
        "-gt [int64]$b.MaxCapacity * 1MB",
        "exit 15",
    ] {
        assert!(
            szoveg[..hivas].contains(ellenorzes),
            "a törlés előtt hiányzik: {ellenorzes}"
        );
    }
}

#[test]
fn a_parancs_a_rendszer_lomtaraba_torol() {
    let szoveg = parancs_szovege();
    // a visszavonható törlés jelzője és a kettős nulla lezárás a lényeg
    assert!(szoveg.contains("0x0040"));
    assert!(szoveg.contains("0x0010"));
    assert!(szoveg.contains("0x0004"));
    assert!(szoveg.contains("$m.wFunc = 3"));
    assert!(szoveg.contains("[char]0 + [char]0"));
    assert!(szoveg.contains("SHFileOperationW"));
    assert!(szoveg.contains("$env:PICARUST_TORLES_UT"));
    assert!(szoveg.contains("if ($eredmeny -eq 15) { exit 15 }"));
}

/// A mappa `Length` értéke a PowerShellben nem a tartalom mérete: a korlátnál nagyobb mappát az
/// őr csak a fájljai összegéből ismeri fel (#942).
#[test]
fn a_parancs_mappanal_a_tartalom_meretet_veti_ossze_mappa_torles_942() {
    let szoveg = parancs_szovege();
    let hivas = szoveg.find("::SHFileOperationW([ref]").unwrap_or(0);
    assert!(hivas > 0, "nincs törlő hívás");
    for ellenorzes in [
        "$elem.PSIsContainer",
        "Get-ChildItem -LiteralPath $ut -Recurse -Force -File",
        "Measure-Object -Property Length -Sum",
        "if ($null -ne $osszeg)",
        "$meret = [int64]0",
    ] {
        assert!(
            szoveg[..hivas].contains(ellenorzes),
            "a törlés előtt hiányzik: {ellenorzes}"
        );
    }
}

#[cfg(windows)]
#[test]
fn a_hosszu_gyermekut_elott_a_mappa_torlese_megall() -> Result<(), String> {
    let mappa = std::env::temp_dir().join(format!("picarust-hosszu-{}", std::process::id()));
    let mut elem = mappa.clone();
    std::fs::create_dir_all(&elem).map_err(|hiba| hiba.to_string())?;
    for szam in 0..5 {
        elem = elem.join(format!("m{szam}-{}", "a".repeat(46)));
        std::fs::create_dir(&elem).map_err(|hiba| hiba.to_string())?;
    }
    let kep = elem.join("kep.jpg");
    std::fs::write(&kep, b"ne torlodjon veglegesen").map_err(|hiba| hiba.to_string())?;

    let eredmeny = crate::lomtar::mappa_kukaba(&mappa, None);

    assert!(matches!(eredmeny, Err(crate::lomtar::MappaHiba::Nem(_))));
    assert_eq!(
        std::fs::read(&kep).map_err(|hiba| hiba.to_string())?,
        b"ne torlodjon veglegesen"
    );
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    Ok(())
}

#[cfg(windows)]
#[test]
fn az_ures_mappa_meretenek_null_osszege_a_kukaba_helyezheto() -> Result<(), String> {
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return Ok(());
    }
    let _zar = lomtar_zar();
    let ut = kotet_beallitas_ut(&std::env::temp_dir())?;
    let _beallitas = BeallitasOr::beallit(ut, "MaxCapacity", "1")?;
    let mappa = std::env::temp_dir().join(format!("picarust-ures-mappa-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;

    let eredmeny = crate::lomtar::mappa_kukaba(&mappa, None);

    assert!(eredmeny.is_ok(), "az üres mappa mérete nulla: {eredmeny:?}");
    assert!(!mappa.exists(), "a Shell kódja után a mappa eltűnt");
    Ok(())
}

#[cfg(windows)]
#[test]
fn a_hosszu_utvonalor_nem_jarja_be_a_mappacsatolas_tartalmat() -> Result<(), String> {
    let gyoker = std::env::temp_dir().join(format!("picarust-csatolas-{}", std::process::id()));
    let cel = gyoker.join("cel");
    let mut hosszu = cel.clone();
    for szam in 0..5 {
        hosszu = hosszu.join(format!("m{szam}-{}", "b".repeat(46)));
    }
    std::fs::create_dir_all(&hosszu).map_err(|hiba| hiba.to_string())?;
    let mappa = gyoker.join("mappa");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let csatolas = mappa.join("atjaro");
    let status = std::process::Command::new("cmd.exe")
        .args(["/C", "mklink", "/J"])
        .arg(&csatolas)
        .arg(&cel)
        .status()
        .map_err(|hiba| hiba.to_string())?;
    if !status.success() {
        let _ = std::fs::remove_dir_all(&gyoker);
        return Err(
            "a próbához a Windows mappacsatolás (`mklink /J`) létrehozása nem sikerült".to_owned(),
        );
    }

    assert!(!crate::lomtar::hosszu_utvonal_van(&mappa, 260).map_err(|hiba| hiba.to_string())?);
    std::fs::remove_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    Ok(())
}

/// A Lomtár korlátjánál nagyobb mappa kérdést kér, és a tartalmával együtt a helyén marad.
/// Csak a CI eldobható gépén fut, mint a fájlos párja.
#[cfg(windows)]
#[test]
fn a_lomtar_meretkorlatjanal_nagyobb_mappa_a_helyen_marad_mappa_torles_942() -> Result<(), String> {
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return Ok(());
    }
    let ut = kotet_beallitas_ut(&std::env::temp_dir())?;
    let _zar = lomtar_zar();
    let mappa = std::env::temp_dir().join(format!("picarust-lomtar-mappa-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let fajl = mappa.join("kep.jpg");
    let tartalom = vec![7u8; 2 * 1024 * 1024];
    std::fs::write(&fajl, &tartalom).map_err(|hiba| hiba.to_string())?;
    let or = BeallitasOr::beallit(ut, "MaxCapacity", "1")?;
    let eredmeny = super::rendszer_lomtarba(&mappa);
    let vissza = or.visszaallit();
    assert!(
        matches!(eredmeny, Err(super::TorlesHiba::Azonnali)),
        "{eredmeny:?}"
    );
    let olvasott = std::fs::read(&fajl).map_err(|hiba| hiba.to_string())?;
    assert!(
        olvasott == tartalom,
        "a mappa tartalma a kérdés előtt eltűnt"
    );
    vissza?;
    drop(std::fs::remove_dir_all(&mappa));
    Ok(())
}
