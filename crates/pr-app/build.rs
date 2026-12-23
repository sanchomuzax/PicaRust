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
}
