//! A nagy képet váró effektpróbák hibaüzenete: mi látszik a várt kép helyett (#611).

use super::*;

/// A lánc előtagjai az üres lánctól a teljesig: ezek képe látszhat egy elakadt nézőben.
fn lanc_elotagjai(lanc: &str) -> Vec<String> {
    let mut elotag = String::new();
    let mut mind = vec![String::new()];
    for tag in lanc.split_inclusive(';') {
        elotag.push_str(tag);
        mind.push(elotag.clone());
    }
    mind
}

/// A bukott várakozás leírása: melyik lánc képe látszik a nagy kép helyén, mekkora forrásból,
/// milyen eltolással, és hol tart a szerkesztő meg a render.
pub(super) fn nagy_kep_leirasa(p: &mut Proba, vart_lanc: &str) -> String {
    let rajz = p.rajzol();
    let jeloltek: Vec<(String, RgbImage)> = lanc_elotagjai(vart_lanc)
        .into_iter()
        .filter_map(|lanc| {
            let kep = pr_render::alkalmaz(&lanc, &minta()).ok()?;
            Some((lanc, kep))
        })
        .collect();
    let nezo = p.app.get_nezo_kep();
    let nezo_lanc = nezo.to_rgb8().and_then(|puffer| {
        let egyezo = |(_, kep): &&(String, RgbImage)| kep.as_raw().as_slice() == puffer.as_bytes();
        jeloltek.iter().find(egyezo).map(|(lanc, _)| lanc.clone())
    });
    // a kirajzolt kép: melyik lánc képe, a várt helyhez képest milyen eltolással
    let mut rajzolt = None;
    'kereses: for (lanc, kep) in &jeloltek {
        let vart = kivagas(kep, 0, 0);
        for dy in -8_i32..=8 {
            for dx in -8_i32..=8 {
                let (x, y) = ((294 + dx) as u32, (89 + dy) as u32);
                if y + 456 <= rajz.height() && kivagas(&rajz, x, y) == vart {
                    rajzolt = Some(format!("{lanc:?} eltolás=({dx},{dy})"));
                    break 'kereses;
                }
            }
        }
    }
    // ha egyik sem: a várt képtől eltérő képpontok száma és befoglaló téglalapja az ablakban
    let mut elteres: Option<(u32, [u32; 4])> = None;
    if let Some((_, vart)) = jeloltek.last() {
        for (x, y, pont) in vart.enumerate_pixels() {
            let (ax, ay) = (x + 294, y + 89);
            if ax < rajz.width() && ay < rajz.height() && rajz.get_pixel(ax, ay) == pont {
                continue;
            }
            let (db, [x0, y0, x1, y1]) = elteres.unwrap_or((0, [ax, ay, ax, ay]));
            elteres = Some((db + 1, [x0.min(ax), y0.min(ay), x1.max(ax), y1.max(ay)]));
        }
    }
    let szerkeszto = p.kezelo.szerkeszto.borrow();
    let forras = szerkeszto
        .elonezet()
        .map(|e| (e.kep.dimensions(), e.forras_meret));
    let render = p.kezelo.szerkeszto_munkas.as_ref().map(|munkas| {
        let kesz = munkas.render_elkeszult();
        let utolsok = kesz.iter().rev().take(6).rev().collect::<Vec<_>>();
        format!(
            "fut={} kész={} utolsók={utolsok:?}",
            munkas.render_fut(),
            kesz.len()
        )
    });
    format!(
        "ablak={:?} képterület={}x{} forgatás={} | rajzolt={rajzolt:?} eltérés(db,[x0,y0,x1,y1])={elteres:?} \
         | néző-kép={:?} lánca={nezo_lanc:?} kijelző={:?} | szerkesztő lánc={:?} \
         (verzió,betöltés,kirajzolt)={:?} forrás(dekódolt,eredeti)={forras:?} | render: {render:?} \
         | hibasáv={:?} csempesúgó={:?} a(z) {}. csempén",
        p.ablak.size(),
        p.app.get_nezo_kepterulet_szel(),
        p.app.get_nezo_kepterulet_mag(),
        p.app.get_nezo_forgatas(),
        nezo.size(),
        p.app.get_nezo_kijelzo().size(),
        szerkeszto.lanc(),
        szerkeszto.verziok(),
        p.app.global::<HibasavAllapot>().get_szoveg(),
        p.app.global::<EffektAllapot>().get_sugo_szoveg(),
        p.app.global::<EffektAllapot>().get_sugo_csempe(),
    )
}
