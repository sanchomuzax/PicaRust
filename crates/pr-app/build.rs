mod ikon_eroforras;

/// A program ikonja; a rajz és a méretek szabályai a mappa leírásában.
const IKON: &str = "../../assets/logo/picarust.ico";

/// A kiadás commitja a változásnapló legfelső fejezetét írja, és a címke erre kerül; a
/// `Cargo.toml` verziója nem a kiadásé.
const VALTOZASNAPLO: &str = "../../CHANGELOG.md";

/// A Slint-fordító mélyen rekurzív: a Windows 1 MiB-os főszál-verme az `app.slint` méreténél már
/// túlcsordul (STATUS_STACK_OVERFLOW, #630), ezért a fordítás saját, nagy vermű szálon fut.
const FORDITO_VEREM: usize = 64 * 1024 * 1024;

fn main() {
    let szal = std::thread::Builder::new()
        .name("slint-forditas".to_owned())
        .stack_size(FORDITO_VEREM)
        .spawn(|| slint_build::compile("ui/app.slint").map_err(|hiba| hiba.to_string()));
    let eredmeny = match szal {
        Ok(fogantyu) => fogantyu
            .join()
            .unwrap_or_else(|_| Err("a fordítószál összeomlott".to_owned())),
        Err(hiba) => Err(format!("a fordítószál nem indult: {hiba}")),
    };
    if let Err(hiba) = eredmeny {
        eprintln!("A Slint-felület fordítása sikertelen: {hiba}");
        std::process::exit(1);
    }
    if let Err(hiba) = verziot_ad() {
        eprintln!("A kiadott verzió nem olvasható: {hiba}");
        std::process::exit(1);
    }
    if let Err(hiba) = ikont_beepit() {
        eprintln!("A program ikonja nem építhető be: {hiba}");
        std::process::exit(1);
    }
}

/// A névjegy verziója: a `PICARUST_VERZIO` környezeti változó a fordításban (#997).
fn verziot_ad() -> Result<(), String> {
    println!("cargo:rerun-if-changed={VALTOZASNAPLO}");
    let naplo = std::fs::read_to_string(VALTOZASNAPLO)
        .map_err(|hiba| format!("{VALTOZASNAPLO}: {hiba}"))?;
    let verzio = naplo
        .lines()
        .filter_map(|sor| sor.strip_prefix("## [")?.split_once(']'))
        .map(|(verzio, _)| verzio)
        .find(|verzio| verzio.starts_with(|c: char| c.is_ascii_digit()))
        .ok_or_else(|| format!("{VALTOZASNAPLO}: nincs kiadási fejezet"))?;
    println!("cargo:rustc-env=PICARUST_VERZIO={verzio}");
    Ok(())
}

/// Windowson az ikon a futtatható fájl erőforrása: innen veszi az Intéző, a parancsikon, a tálca,
/// az eltávolító és a program ablaka is (#1147).
fn ikont_beepit() -> Result<(), String> {
    println!("cargo:rerun-if-changed={IKON}");
    println!("cargo:rerun-if-changed=ikon_eroforras.rs");
    let cel = |nev: &str| std::env::var(nev).unwrap_or_default();
    if cel("CARGO_CFG_TARGET_OS") != "windows" || cel("CARGO_CFG_TARGET_ENV") != "msvc" {
        return Ok(());
    }
    let ico = std::fs::read(IKON).map_err(|hiba| format!("{IKON}: {hiba}"))?;
    let res = std::path::Path::new(&cel("OUT_DIR")).join("picarust.res");
    std::fs::write(&res, ikon_eroforras::res_fajl(&ico)?)
        .map_err(|hiba| format!("{}: {hiba}", res.display()))?;
    println!("cargo:rustc-link-arg-bins={}", res.display());
    Ok(())
}
