//! A forgatott kép a PicasaPy nézőjével összevetve (#683): ugyanaz a valódi fotó, ugyanaz az
//! ini-sor, ugyanaz az 1000x680-as ablak. A referenciát a
//! `crates/pr-app/tests/nezo_forgatas_683_picasapy.py` készíti (`referencia/README.md`).

use image::imageops::crop_imm;

use super::*;

/// Csatornánkénti tűrés.
const KUSZOB: u8 = 64;
/// A fotó szélén a két program fél képpontnyi kerekítése eltérhet.
const SZEGELY: u32 = 4;

struct Allapotpar {
    nev: &'static str,
    ini: &'static str,
    /// Az összevetett rész: bal, fent, szélesség, magasság.
    terulet: (u32, u32, u32, u32),
    vagas: bool,
}

/// Az álló kép a teljes fotó a szegély nélkül. A fekvő kép alján a PicasaPy a fotó fölé
/// gombokat rajzol, ott az alsó 40 képpont kimarad.
const ALLO: (u32, u32, u32, u32) = (
    488 + SZEGELY,
    89 + SZEGELY,
    304 - 2 * SZEGELY,
    456 - 2 * SZEGELY,
);
const FEKVO: (u32, u32, u32, u32) = (
    298 + SZEGELY,
    89 + SZEGELY,
    684 - 2 * SZEGELY,
    456 - SZEGELY - 40,
);

const ALLAPOTOK: [Allapotpar; 4] = [
    Allapotpar {
        nev: "forgatas1",
        ini: "rotate=rotate(1)\r\n",
        terulet: ALLO,
        vagas: false,
    },
    Allapotpar {
        nev: "forgatas2",
        ini: "rotate=rotate(2)\r\n",
        terulet: FEKVO,
        vagas: false,
    },
    Allapotpar {
        nev: "forgatas3-tukrozott",
        ini: "rotate=rotate(3)\r\nflipped=flipped(1)\r\n",
        terulet: ALLO,
        vagas: false,
    },
    Allapotpar {
        nev: "vagas-forgatas1",
        ini: "rotate=rotate(1)\r\nfilters=crop64=1,40004000c0008000;\r\ncrop=rect64(40004000c0008000)\r\n",
        terulet: ALLO,
        vagas: true,
    },
];

#[test]
fn a_forgatott_kep_a_picasapy_nezojevel_egyezik_683() -> Result<(), String> {
    let minta = picasapy_referencia_fajl("picasapy-nezo-627/minta.jpg")?;
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("683-huseg")?;
    let album = alap.0.join("album");
    std::fs::create_dir_all(&album).map_err(|h| h.to_string())?;
    let meret = std::fs::metadata(&minta).map_err(|h| h.to_string())?.len();
    let mut fotok = Vec::new();
    let mut ini = String::new();
    for (i, allapot) in ALLAPOTOK.iter().enumerate() {
        let ut = album.join(format!("k{i}.jpg"));
        std::fs::copy(&minta, &ut).map_err(|h| h.to_string())?;
        fotok.push(Foto {
            ut,
            meret,
            mtime_ns: 1,
        });
        ini.push_str(&format!("[k{i}.jpg]\r\n{}", allapot.ini));
    }
    std::fs::write(album.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;

    let mut p = Proba::uj(&album, &fotok)?;
    let mut hibak = Vec::new();
    for (id, allapot) in ALLAPOTOK.iter().enumerate() {
        megnyit(&mut p, id)?;
        if allapot.vagas {
            let _ = p.rajzol();
            p.kattint(59.0, 152.0);
            p.varj("vágás a mentett kerettel", |p| {
                p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
                    && p.app.global::<VagasAllapot>().get_sel_van()
                    && p.kezelo.szerkeszto.borrow().render_kesz()
            })?;
        }
        let ablak = p.rajzol();
        let vart = picasapy_referencia_fajl(&format!(
            "picasapy-nezo-683/picasapy-nezo-683-{}.png",
            allapot.nev
        ))?;
        let vart = image::open(vart).map_err(|h| h.to_string())?.into_rgb8();
        let (x, y, szel, mag) = allapot.terulet;
        let elteres = kepek_osszevetese(
            &crop_imm(&ablak, x, y, szel, mag).to_image(),
            &crop_imm(&vart, x, y, szel, mag).to_image(),
            KUSZOB,
        )?;
        let sor = format!(
            "FELULETHUSEG: nezo-683-{} terulet={x},{y},{szel}x{mag} kuszob={KUSZOB} eltero={}/{}\n",
            allapot.nev, elteres.eltero_pixel, elteres.osszes_pixel
        );
        std::io::stdout()
            .write_all(sor.as_bytes())
            .map_err(|h| h.to_string())?;
        if elteres.eltero_pixel * 20 > elteres.osszes_pixel {
            hibak.push(sor);
        }
    }
    assert!(hibak.is_empty(), "5% fölötti eltérés: {hibak:?}");
    Ok(())
}
