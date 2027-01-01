//! A repó gyökerének kötelező fájljai megvannak, és a `.gitignore` tartalmazza
//! a titokmintákat.

use std::fs;
use std::path::{Path, PathBuf};

const KOTELEZO_FAJLOK: &[&str] = &[
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "deny.toml",
    "fuggesek.toml",
    ".gitignore",
    "README.md",
    "CONTRIBUTING.md",
    "CLAUDE.md",
    "AGENTS.md",
    "CHANGELOG.md",
    "changelog.d/README.md",
    ".github/ISSUE_TEMPLATE/hiba.md",
    ".github/workflows/ci.yml",
    ".github/workflows/szerzo-kapu.yml",
    ".github/workflows/kiadasi-or.yml",
    ".claude/settings.json",
    "crates/pr-core/Cargo.toml",
    "crates/pr-core/src/lib.rs",
];

/// A `.gitignore` sorai, amelyek nélkül titok kerülhet a repóba.
const TITOKMINTAK: &[&str] = &[
    ".env*",
    "*.pem",
    "*.key",
    "id_rsa*",
    "*.p12",
    "credentials*.json",
    "token*.json",
];

/// A `.gitignore` sorai, amelyek az eszközök és a build állapotát tartják ki.
const ALLAPOTMINTAK: &[&str] = &[
    "target/",
    ".ell/",
    ".bt/",
    ".tmp/",
    ".codex-*",
    ".gemini-*",
    ".ellenor-*",
];

fn gyoker() -> Result<PathBuf, String> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .ok_or_else(|| "a pr-core nem a munkaterület alatt van".to_string())
}

fn gitignore_sorai() -> Result<Vec<String>, String> {
    let szoveg = fs::read_to_string(gyoker()?.join(".gitignore"))
        .map_err(|hiba| format!(".gitignore nem olvasható: {hiba}"))?;
    Ok(szoveg.lines().map(|sor| sor.trim().to_string()).collect())
}

fn ci_munkanevek(szoveg: &str) -> Vec<String> {
    let mut munkakban = false;
    let mut munkaban = false;
    let mut nevek = Vec::new();
    for sor in szoveg.lines() {
        let tartalom = sor.split('#').next().unwrap_or("").trim_end();
        let behuzas = tartalom.len() - tartalom.trim_start().len();
        let tartalom = tartalom.trim();
        if tartalom.is_empty() {
            continue;
        }
        if behuzas == 0 {
            munkakban = tartalom == "jobs:";
            munkaban = false;
            continue;
        }
        if !munkakban {
            continue;
        }
        if behuzas == 2 && tartalom.ends_with(':') {
            munkaban = true;
            continue;
        }
        if behuzas == 2 {
            munkaban = false;
        }
        if behuzas == 4 && munkaban {
            if let Some((kulcs, ertek)) = tartalom.split_once(':') {
                if kulcs.trim() == "name" {
                    nevek.push(
                        ertek
                            .trim()
                            .trim_matches(|karakter| karakter == '"' || karakter == '\'')
                            .to_string(),
                    );
                }
            }
        }
    }
    nevek
}

#[test]
fn a_gyoker_kotelezo_fajljai_megvannak() -> Result<(), String> {
    let gyoker = gyoker()?;
    let hianyzo: Vec<&str> = KOTELEZO_FAJLOK
        .iter()
        .copied()
        .filter(|ut| !gyoker.join(ut).is_file())
        .collect();
    assert!(hianyzo.is_empty(), "hiányzó fájlok: {hianyzo:?}");
    Ok(())
}

#[test]
fn a_gitignore_tartalmazza_a_titokmintakat() -> Result<(), String> {
    let sorok = gitignore_sorai()?;
    let hianyzo: Vec<&str> = TITOKMINTAK
        .iter()
        .copied()
        .filter(|minta| !sorok.iter().any(|sor| sor == minta))
        .collect();
    assert!(hianyzo.is_empty(), "hiányzó titokminták: {hianyzo:?}");
    Ok(())
}

#[test]
fn a_gitignore_kizarja_az_eszkoz_es_build_allapotot() -> Result<(), String> {
    let sorok = gitignore_sorai()?;
    let hianyzo: Vec<&str> = ALLAPOTMINTAK
        .iter()
        .copied()
        .filter(|minta| !sorok.iter().any(|sor| sor == minta))
        .collect();
    assert!(hianyzo.is_empty(), "hiányzó állapotminták: {hianyzo:?}");
    Ok(())
}

#[test]
fn a_ci_ellenorzesek_neve_rogzitett() -> Result<(), String> {
    let gyoker = gyoker()?;
    let ci = fs::read_to_string(gyoker.join(".github/workflows/ci.yml"))
        .map_err(|hiba| hiba.to_string())?;
    for nev in ["teszt (ubuntu-latest)", "csomag (windows-latest)"] {
        assert!(
            ci_munkanevek(&ci).iter().any(|munkanev| munkanev == nev),
            "hiányzó ellenőrzésnév a ci.yml-ben: {nev}"
        );
    }
    let kapu = fs::read_to_string(gyoker.join(".github/workflows/szerzo-kapu.yml"))
        .map_err(|hiba| hiba.to_string())?;
    assert!(
        ci_munkanevek(&kapu)
            .iter()
            .any(|munkanev| munkanev == "szerzo"),
        "a kapu ellenőrzés-neve `szerzo`"
    );
    Ok(())
}

/// A kötelező windowsos ellenőrzés a párhuzamos részek összegzője (#1186): `always()` nélkül a
/// GitHub egy piros rész után kihagyná, és a kihagyott kötelező ellenőrzést sikeresnek venné.
#[test]
fn a_windowsos_osszegzo_minden_reszt_megvar_es_a_ket_szuro_kiegeszito() -> Result<(), String> {
    let ci = fs::read_to_string(gyoker()?.join(".github").join("workflows").join("ci.yml"))
        .map_err(|hiba| hiba.to_string())?
        .replace("\r\n", "\n");
    let (_, osszegzo) = ci
        .split_once("\n  csomag:\n")
        .ok_or("nincs `csomag` munka a ci.yml-ben")?;
    for elvart in [
        "    name: csomag (windows-latest)\n",
        "    needs: [windows-teszt, windows-csomag]\n",
        "    if: always()\n",
        "PROBAK: ${{ needs.windows-teszt.result }}\n",
        "CSOMAG: ${{ needs.windows-csomag.result }}\n",
        "[[ \"$PROBAK\" == success && \"$CSOMAG\" == success ]]",
    ] {
        assert!(
            osszegzo.contains(elvart),
            "hiányzik az összegzőből: {elvart}"
        );
    }
    let szurok: Vec<&str> = ci
        .lines()
        .filter_map(|sor| sor.trim().strip_prefix("szuro: "))
        .map(|szuro| szuro.trim_matches('"'))
        .collect();
    let [elso, masodik, egyeb] = szurok[..] else {
        return Err(format!("három windowsos rész kell, van: {szurok:?}"));
    };
    // az első rész szűrői mind a `felulet::` részhalmazai, a második pontosan ezeket hagyja ki
    assert!(elso.split(' ').all(|szuro| szuro.contains("felulet::")));
    let kihagyas: String = elso
        .split(' ')
        .map(|szuro| format!(" --skip {szuro}"))
        .collect();
    assert_eq!(masodik, format!("felulet::{kihagyas}"));
    assert_eq!(egyeb, "--skip felulet::");
    // a linuxos próbák ugyanezt a három részt futtatják, külön folyamatban (#1304)
    let valtozo = |nev: &str| {
        ci.lines()
            .find_map(|sor| sor.trim().strip_prefix(nev)?.strip_prefix(": "))
            .map(|ertek| ertek.trim_matches('"'))
    };
    for (nev, szuro) in [
        ("PROBA_NEZO_ES_RACS", elso),
        ("PROBA_TOBBI_FELULET", masodik),
        ("PROBA_TOBBI", egyeb),
    ] {
        assert_eq!(valtozo(nev), Some(szuro), "{nev}");
    }
    assert!(ci.contains(HAROM_RESZ), "a linuxos próbák három részben");
    Ok(())
}

/// A próbák három részének ciklusa a linuxos munkafolyamatokban.
const HAROM_RESZ: &str =
    r#"for resz in "$PROBA_NEZO_ES_RACS" "$PROBA_TOBBI_FELULET" "$PROBA_TOBBI"; do"#;

/// A lefedettségmérés a teljes próbakészletet futtatja újra, ezért a beolvadások ellenőrzésétől
/// külön, éjjel fut, ugyanazokkal a részekkel és verziókkal (#1304).
#[test]
fn a_lefedettseg_a_ci_tol_kulon_ejjel_fut() -> Result<(), String> {
    let mappa = gyoker()?.join(".github").join("workflows");
    let olvas = |nev: &str| {
        fs::read_to_string(mappa.join(nev))
            .map(|szoveg| szoveg.replace("\r\n", "\n"))
            .map_err(|hiba| hiba.to_string())
    };
    let (ci, meres) = (olvas("ci.yml")?, olvas("lefedettseg.yml")?);
    assert!(!ci.contains("llvm-cov"), "a mérés a beolvadást tartaná fel");
    assert!(
        meres.contains(
            "\non:\n  schedule:\n    - cron: \"30 1 * * *\"\n  workflow_dispatch:\n\npermissions:"
        ),
        "a mérés csak éjjel és kézi indításra fut"
    );
    assert!(meres.contains("cargo llvm-cov --no-report") && meres.contains(HAROM_RESZ));
    for elvart in [
        "set -uo pipefail\n          hibas=\"\"\n          for resz in",
        "-- \"${szuro[@]}\" || hibas+=\" [$resz]\"\n",
        "| tee lefedettseg.txt || osszesites=1\n",
        "if [ -n \"$hibas\" ]; then\n              echo \"**Részleges mérés:** hibával állt le ez a rész:$hibas\"\n",
        "if [ \"$osszesites\" -ne 0 ]; then\n              echo \"**Az összesítés hibával állt le,**",
        "exit \"$osszesites\"\n",
    ] {
        assert!(meres.contains(elvart), "a mérés hibája rejtve maradna: {elvart}");
    }
    let (_, probak_utan) = ci
        .split_once("          exit \"$hiba\"\n")
        .ok_or("nincs a próbák lépésének vége a ci.yml-ben")?;
    let allapot = "        if: always()\n        run: |\n          free -m\n          df -h /\n";
    assert!(
        probak_utan.find(allapot) < probak_utan.find("\n  windows-teszt:\n")
            && probak_utan.contains(allapot),
        "a linuxos próbák után nem látszik, mennyi memória és lemez maradt"
    );
    for nev in [
        "RUSTUP_TOOLCHAIN",
        "ORT_VERZIO",
        "ORT_LINUX_SHA256",
        "PROBA_NEZO_ES_RACS",
        "PROBA_TOBBI_FELULET",
        "PROBA_TOBBI",
    ] {
        let eleje = format!("  {nev}: ");
        let sor = |szoveg: &str| {
            szoveg
                .lines()
                .find(|sor| sor.starts_with(&eleje))
                .map(str::to_owned)
        };
        assert!(sor(&ci).is_some(), "{nev} hiányzik a ci.yml-ből");
        assert_eq!(sor(&ci), sor(&meres), "{nev}");
    }
    Ok(())
}

#[test]
fn a_ci_megjegyzesben_levo_nev_nem_munkanev() {
    let yaml = "# jobs:\n#   teszt:\n#     name: teszt (ubuntu-latest)\njobs:\n  ellenorzes:\n    runs-on: ubuntu-latest\n";
    assert!(ci_munkanevek(yaml).is_empty());
}

#[test]
fn a_ci_munkaszintu_idezojeles_nevet_megtalalja() {
    let yaml =
        "jobs:\n  ellenorzes:\n    name: \"teszt (ubuntu-latest)\"\n    runs-on: ubuntu-latest\n";
    assert_eq!(ci_munkanevek(yaml), ["teszt (ubuntu-latest)".to_string()]);
}

#[test]
fn a_ci_lepesszintu_nev_nem_munkanev() {
    let yaml = "jobs:\n  ellenorzes:\n    runs-on: ubuntu-latest\n    steps:\n      - name: teszt (ubuntu-latest)\n        run: cargo test\n";
    assert!(ci_munkanevek(yaml).is_empty());
}
