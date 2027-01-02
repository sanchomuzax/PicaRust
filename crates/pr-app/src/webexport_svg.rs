//! Egyéni webexport-sablonok `preview.svg` előnézeti képének raszterizálása (#991).
//!
//! A háttérszálon fut, külső XML-/SVG-csomag nélkül: alapvető vektorelemeket
//! (`rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `path`, `g`)
//! rajzol az előnézeti doboz (`280x175`) méretarányos RGB-pufferébe.

use std::collections::HashMap;

const MAX_SZEL: u32 = 280;
const MAX_MAG: u32 = 175;

#[derive(Clone, Copy)]
struct Szin {
    r: u8,
    g: u8,
    b: u8,
    a: f32,
}

#[derive(Clone, Copy)]
struct Stilus {
    fill: Option<Szin>,
    stroke: Option<Szin>,
    stroke_width: f32,
    opacity: f32,
    fill_opacity: f32,
    stroke_opacity: f32,
    tx: f32,
    ty: f32,
    sx: f32,
    sy: f32,
}

impl Default for Stilus {
    fn default() -> Self {
        Self {
            fill: Some(Szin {
                r: 0,
                g: 0,
                b: 0,
                a: 1.0,
            }),
            stroke: None,
            stroke_width: 1.0,
            opacity: 1.0,
            fill_opacity: 1.0,
            stroke_opacity: 1.0,
            tx: 0.0,
            ty: 0.0,
            sx: 1.0,
            sy: 1.0,
        }
    }
}

struct Vaszon {
    szel: u32,
    mag: u32,
    rgb: Vec<u8>,
    vb_x: f32,
    vb_y: f32,
    meretarany_x: f32,
    meretarany_y: f32,
}

impl Vaszon {
    fn uj(vb_x: f32, vb_y: f32, vb_w: f32, vb_h: f32) -> Option<Self> {
        if vb_w <= 0.0 || vb_h <= 0.0 {
            return None;
        }
        let sk_x = f32::from(u16::try_from(MAX_SZEL).ok()?) / vb_w;
        let sk_y = f32::from(u16::try_from(MAX_MAG).ok()?) / vb_h;
        let sk = sk_x.min(sk_y);
        let szel = ((vb_w * sk).round().max(1.0) as u32).min(MAX_SZEL);
        let mag = ((vb_h * sk).round().max(1.0) as u32).min(MAX_MAG);
        let bajtok = usize::try_from(szel)
            .ok()?
            .checked_mul(usize::try_from(mag).ok()?)?
            .checked_mul(3)?;
        Some(Self {
            szel,
            mag,
            rgb: vec![255; bajtok],
            vb_x,
            vb_y,
            meretarany_x: (szel as f32) / vb_w,
            meretarany_y: (mag as f32) / vb_h,
        })
    }

    fn pontot_vetit(&self, x: f32, y: f32, st: &Stilus) -> (f32, f32) {
        let sx = x * st.sx + st.tx;
        let sy = y * st.sy + st.ty;
        (
            (sx - self.vb_x) * self.meretarany_x,
            (sy - self.vb_y) * self.meretarany_y,
        )
    }

    fn keppontot_kever(&mut self, px: i32, py: i32, szin: Szin) {
        if px < 0 || py < 0 {
            return;
        }
        let Ok(ux) = u32::try_from(px) else {
            return;
        };
        let Ok(uy) = u32::try_from(py) else {
            return;
        };
        if ux >= self.szel || uy >= self.mag {
            return;
        }
        let alpha = szin.a.clamp(0.0, 1.0);
        if alpha <= 0.0 {
            return;
        }
        let idx = ((uy * self.szel + ux) * 3) as usize;
        if idx + 2 >= self.rgb.len() {
            return;
        }
        let hatter = 1.0 - alpha;
        self.rgb[idx] = (f32::from(szin.r) * alpha + f32::from(self.rgb[idx]) * hatter)
            .round()
            .clamp(0.0, 255.0) as u8;
        self.rgb[idx + 1] = (f32::from(szin.g) * alpha + f32::from(self.rgb[idx + 1]) * hatter)
            .round()
            .clamp(0.0, 255.0) as u8;
        self.rgb[idx + 2] = (f32::from(szin.b) * alpha + f32::from(self.rgb[idx + 2]) * hatter)
            .round()
            .clamp(0.0, 255.0) as u8;
    }

    fn sokszoget_kitolt(&mut self, pontok: &[(f32, f32)], szin: Szin) {
        if pontok.len() < 3 || szin.a <= 0.0 {
            return;
        }
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for &(_, y) in pontok {
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
        let y0 = (min_y.floor() as i32).max(0);
        let y1 = (max_y.ceil() as i32).min(i32::try_from(self.mag).unwrap_or(0) - 1);
        for py in y0..=y1 {
            let cy = (py as f32) + 0.5;
            let mut metszetek = Vec::new();
            for i in 0..pontok.len() {
                let (x1, y1_p) = pontok[i];
                let (x2, y2_p) = pontok[(i + 1) % pontok.len()];
                if (y1_p <= cy && y2_p > cy) || (y2_p <= cy && y1_p > cy) {
                    let t = (cy - y1_p) / (y2_p - y1_p);
                    metszetek.push(x1 + t * (x2 - x1));
                }
            }
            metszetek.sort_by(f32::total_cmp);
            for par in metszetek.chunks_exact(2) {
                let x0 = (par[0].floor() as i32).max(0);
                let x1 = (par[1].ceil() as i32).min(i32::try_from(self.szel).unwrap_or(0) - 1);
                for px in x0..=x1 {
                    let cx = (px as f32) + 0.5;
                    if cx >= par[0] && cx <= par[1] {
                        self.keppontot_kever(px, py, szin);
                    }
                }
            }
        }
    }

    fn szakaszt_rajzol(&mut self, p1: (f32, f32), p2: (f32, f32), vastagsag: f32, szin: Szin) {
        if szin.a <= 0.0 || vastagsag <= 0.0 {
            return;
        }
        let r = (vastagsag * 0.5).max(0.5);
        let x0 = (p1.0.min(p2.0) - r).floor() as i32;
        let x1 = (p1.0.max(p2.0) + r).ceil() as i32;
        let y0 = (p1.1.min(p2.1) - r).floor() as i32;
        let y1 = (p1.1.max(p2.1) + r).ceil() as i32;
        let dx = p2.0 - p1.0;
        let dy = p2.1 - p1.1;
        let hossz2 = dx * dx + dy * dy;
        let r2 = r * r;
        for py in y0.max(0)..=y1.min(i32::try_from(self.mag).unwrap_or(0) - 1) {
            let cy = (py as f32) + 0.5;
            for px in x0.max(0)..=x1.min(i32::try_from(self.szel).unwrap_or(0) - 1) {
                let cx = (px as f32) + 0.5;
                let t = if hossz2 > 0.0 {
                    (((cx - p1.0) * dx + (cy - p1.1) * dy) / hossz2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let nx = p1.0 + t * dx;
                let ny = p1.1 + t * dy;
                let d2 = (cx - nx) * (cx - nx) + (cy - ny) * (cy - ny);
                if d2 <= r2 {
                    self.keppontot_kever(px, py, szin);
                }
            }
        }
    }

    fn utvonalat_rajzol(&mut self, pontok: &[(f32, f32)], zart: bool, st: &Stilus) {
        if pontok.is_empty() {
            return;
        }
        let vetitett: Vec<(f32, f32)> = pontok
            .iter()
            .map(|&(x, y)| self.pontot_vetit(x, y, st))
            .collect();
        if zart {
            if let Some(mut f) = st.fill {
                f.a *= st.opacity * st.fill_opacity;
                self.sokszoget_kitolt(&vetitett, f);
            }
        }
        if let Some(mut s) = st.stroke {
            s.a *= st.opacity * st.stroke_opacity;
            let sk = self.meretarany_x.min(self.meretarany_y);
            let vast = (st.stroke_width * st.sx.abs().max(st.sy.abs()) * sk).max(1.0);
            for i in 1..vetitett.len() {
                self.szakaszt_rajzol(vetitett[i - 1], vetitett[i], vast, s);
            }
            if zart && vetitett.len() >= 2 {
                self.szakaszt_rajzol(vetitett[vetitett.len() - 1], vetitett[0], vast, s);
            }
        }
    }
}

/// SVG-forrás bájtjainak raszterizálása legfeljebb `280x175` képpontos RGB-képpé.
pub(crate) fn svg_raszterizalas(bajtok: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let szoveg = std::str::from_utf8(bajtok).ok()?;
    let mut vaszon: Option<Vaszon> = None;
    let mut verem = vec![Stilus::default()];
    let mut poz = 0;

    while let Some(rel) = szoveg[poz..].find('<') {
        let nyit = poz + rel;
        if szoveg[nyit..].starts_with("<!--") {
            let veg = szoveg[nyit + 4..].find("-->")?;
            poz = nyit + 4 + veg + 3;
            continue;
        }
        if szoveg[nyit..].starts_with("<?") || szoveg[nyit..].starts_with("<!") {
            let veg = szoveg[nyit..].find('>')?;
            poz = nyit + veg + 1;
            continue;
        }
        let veg = cimke_vege(&szoveg[nyit..])?;
        let nyers = szoveg[nyit + 1..nyit + veg].trim();
        poz = nyit + veg + 1;
        if nyers.is_empty() {
            continue;
        }
        if nyers.starts_with('/') {
            if verem.len() > 1 {
                verem.pop();
            }
            continue;
        }
        let onzaro = nyers.ends_with('/');
        let tartalom = nyers.trim_end_matches('/').trim();
        let (nev, attrs) = cimke_szetbont(tartalom);
        let szulo = verem.last().copied().unwrap_or_default();
        let stilus = stilust_frissit(szulo, &attrs);

        if nev.eq_ignore_ascii_case("svg") && vaszon.is_none() {
            vaszon = vaszon_svg_attribbol(&attrs);
        } else if let Some(v) = vaszon.as_mut() {
            elemet_rajzol(v, nev, &attrs, &stilus);
        }

        if !onzaro {
            verem.push(stilus);
        }
    }

    vaszon.map(|v| (v.szel, v.mag, v.rgb))
}

fn cimke_vege(szelet: &str) -> Option<usize> {
    let mut idezojel: Option<char> = None;
    for (idx, kar) in szelet.char_indices() {
        match idezojel {
            Some(q) if kar == q => idezojel = None,
            Some(_) => {}
            None if kar == '"' || kar == '\'' => idezojel = Some(kar),
            None if kar == '>' => return Some(idx),
            None => {}
        }
    }
    None
}

fn cimke_szetbont(tartalom: &str) -> (&str, HashMap<String, String>) {
    let nev_veg = tartalom
        .find(|c: char| c.is_whitespace())
        .unwrap_or(tartalom.len());
    let nev = &tartalom[..nev_veg];
    let mut map = HashMap::new();
    let maradek = &tartalom[nev_veg..];
    let mut i = 0;
    let bajtok = maradek.as_bytes();
    while i < bajtok.len() {
        while i < bajtok.len() && bajtok[i].is_ascii_whitespace() {
            i += 1;
        }
        let kulcs_k = i;
        while i < bajtok.len() && bajtok[i] != b'=' && !bajtok[i].is_ascii_whitespace() {
            i += 1;
        }
        let kulcs = maradek[kulcs_k..i].trim();
        while i < bajtok.len() && bajtok[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bajtok.len() {
            break;
        }
        if bajtok[i] != b'=' {
            i += 1;
            continue;
        }
        i += 1;
        while i < bajtok.len() && bajtok[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bajtok.len() {
            break;
        }
        let q = bajtok[i];
        if q != b'"' && q != b'\'' {
            i += 1;
            continue;
        }
        i += 1;
        let ert_k = i;
        while i < bajtok.len() && bajtok[i] != q {
            i += 1;
        }
        if !kulcs.is_empty() {
            map.insert(
                kulcs.to_ascii_lowercase(),
                maradek[ert_k..i].trim().to_owned(),
            );
        }
        if i < bajtok.len() {
            i += 1;
        }
    }
    (nev, map)
}

fn vaszon_svg_attribbol(attrs: &HashMap<String, String>) -> Option<Vaszon> {
    if let Some(vb) = attrs.get("viewbox") {
        let szamok: Vec<f32> = szamlista(vb);
        if szamok.len() == 4 {
            return Vaszon::uj(szamok[0], szamok[1], szamok[2], szamok[3]);
        }
    }
    let w = attrs
        .get("width")
        .and_then(|s| hossz_ertelmez(s))
        .unwrap_or(160.0);
    let h = attrs
        .get("height")
        .and_then(|s| hossz_ertelmez(s))
        .unwrap_or(100.0);
    Vaszon::uj(0.0, 0.0, w, h)
}

fn stilust_frissit(mut st: Stilus, attrs: &HashMap<String, String>) -> Stilus {
    let mut kulcs_ertek = |kulcs: &str, ertek: &str| match kulcs {
        "fill" => st.fill = szin_ertelmez(ertek),
        "stroke" => st.stroke = szin_ertelmez(ertek),
        "stroke-width" => {
            if let Some(v) = hossz_ertelmez(ertek) {
                st.stroke_width = v;
            }
        }
        "opacity" => {
            if let Ok(v) = ertek.parse::<f32>() {
                st.opacity *= v.clamp(0.0, 1.0);
            }
        }
        "fill-opacity" => {
            if let Ok(v) = ertek.parse::<f32>() {
                st.fill_opacity *= v.clamp(0.0, 1.0);
            }
        }
        "stroke-opacity" => {
            if let Ok(v) = ertek.parse::<f32>() {
                st.stroke_opacity *= v.clamp(0.0, 1.0);
            }
        }
        _ => {}
    };

    for (k, v) in attrs {
        kulcs_ertek(k, v);
    }
    if let Some(style) = attrs.get("style") {
        for darab in style.split(';') {
            if let Some((k, v)) = darab.split_once(':') {
                kulcs_ertek(&k.trim().to_ascii_lowercase(), v.trim());
            }
        }
    }
    if let Some(tr) = attrs.get("transform") {
        for resz in tr.split(')') {
            let r = resz.trim();
            if let Some(belso) = r.strip_prefix("translate(") {
                let sz = szamlista(belso);
                if let Some(&tx) = sz.first() {
                    st.tx += tx * st.sx;
                    st.ty += sz.get(1).copied().unwrap_or(0.0) * st.sy;
                }
            } else if let Some(belso) = r.strip_prefix("scale(") {
                let sz = szamlista(belso);
                if let Some(&sx) = sz.first() {
                    st.sx *= sx;
                    st.sy *= sz.get(1).copied().unwrap_or(sx);
                }
            }
        }
    }
    st
}

fn elemet_rajzol(vaszon: &mut Vaszon, nev: &str, attrs: &HashMap<String, String>, st: &Stilus) {
    let f = |k: &str| attrs.get(k).and_then(|s| hossz_ertelmez(s)).unwrap_or(0.0);
    if nev.eq_ignore_ascii_case("rect") {
        let (x, y, w, h) = (f("x"), f("y"), f("width"), f("height"));
        if w > 0.0 && h > 0.0 {
            let pontok = vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
            vaszon.utvonalat_rajzol(&pontok, true, st);
        }
    } else if nev.eq_ignore_ascii_case("circle") {
        let (cx, cy, r) = (f("cx"), f("cy"), f("r"));
        if r > 0.0 {
            vaszon.utvonalat_rajzol(&ellipszis_pontok(cx, cy, r, r), true, st);
        }
    } else if nev.eq_ignore_ascii_case("ellipse") {
        let (cx, cy, rx, ry) = (f("cx"), f("cy"), f("rx"), f("ry"));
        if rx > 0.0 && ry > 0.0 {
            vaszon.utvonalat_rajzol(&ellipszis_pontok(cx, cy, rx, ry), true, st);
        }
    } else if nev.eq_ignore_ascii_case("line") {
        let pontok = vec![(f("x1"), f("y1")), (f("x2"), f("y2"))];
        vaszon.utvonalat_rajzol(&pontok, false, st);
    } else if nev.eq_ignore_ascii_case("polygon") || nev.eq_ignore_ascii_case("polyline") {
        if let Some(pts) = attrs.get("points") {
            let sz = szamlista(pts);
            let pontok: Vec<(f32, f32)> = sz.chunks_exact(2).map(|p| (p[0], p[1])).collect();
            vaszon.utvonalat_rajzol(&pontok, nev.eq_ignore_ascii_case("polygon"), st);
        }
    } else if nev.eq_ignore_ascii_case("path") {
        if let Some(d) = attrs.get("d") {
            for (pontok, zart) in path_alutak(d) {
                vaszon.utvonalat_rajzol(&pontok, zart, st);
            }
        }
    }
}

fn ellipszis_pontok(cx: f32, cy: f32, rx: f32, ry: f32) -> Vec<(f32, f32)> {
    const LEPESEK: usize = 32;
    (0..LEPESEK)
        .map(|i| {
            let szog = std::f32::consts::TAU * (i as f32) / (LEPESEK as f32);
            (cx + rx * szog.cos(), cy + ry * szog.sin())
        })
        .collect()
}

fn path_alutak(d: &str) -> Vec<(Vec<(f32, f32)>, bool)> {
    let mut eredmeny = Vec::new();
    let mut aktualis = Vec::new();
    let mut x = 0.0_f32;
    let mut y = 0.0_f32;
    let mut start = (0.0_f32, 0.0_f32);
    let mut tokenek = path_tokenek(d).into_iter().peekable();
    let mut parancs = ' ';

    let szam_kov = |it: &mut std::iter::Peekable<std::vec::IntoIter<String>>| -> Option<f32> {
        let p = it.peek()?;
        if p.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            return None;
        }
        it.next()?.parse::<f32>().ok()
    };

    while let Some(tok) = tokenek.peek().cloned() {
        if tok.len() == 1 && tok.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            parancs = tok.chars().next().unwrap_or(' ');
            tokenek.next();
            if parancs == 'z' || parancs == 'Z' {
                if !aktualis.is_empty() {
                    eredmeny.push((std::mem::take(&mut aktualis), true));
                }
                x = start.0;
                y = start.1;
                continue;
            }
        }
        match parancs {
            'M' | 'm' => {
                let (Some(nx), Some(ny)) = (szam_kov(&mut tokenek), szam_kov(&mut tokenek)) else {
                    break;
                };
                if !aktualis.is_empty() {
                    eredmeny.push((std::mem::take(&mut aktualis), false));
                }
                x = if parancs == 'm' { x + nx } else { nx };
                y = if parancs == 'm' { y + ny } else { ny };
                start = (x, y);
                aktualis.push(start);
                parancs = if parancs == 'm' { 'l' } else { 'L' };
            }
            'L' | 'l' => {
                let (Some(nx), Some(ny)) = (szam_kov(&mut tokenek), szam_kov(&mut tokenek)) else {
                    break;
                };
                x = if parancs == 'l' { x + nx } else { nx };
                y = if parancs == 'l' { y + ny } else { ny };
                aktualis.push((x, y));
            }
            'H' | 'h' => {
                let Some(nx) = szam_kov(&mut tokenek) else {
                    break;
                };
                x = if parancs == 'h' { x + nx } else { nx };
                aktualis.push((x, y));
            }
            'V' | 'v' => {
                let Some(ny) = szam_kov(&mut tokenek) else {
                    break;
                };
                y = if parancs == 'v' { y + ny } else { ny };
                aktualis.push((x, y));
            }
            'C' | 'c' => {
                let vals: Vec<f32> = (0..6).filter_map(|_| szam_kov(&mut tokenek)).collect();
                if vals.len() != 6 {
                    break;
                }
                let rel = parancs == 'c';
                let (x1, y1) = (
                    if rel { x + vals[0] } else { vals[0] },
                    if rel { y + vals[1] } else { vals[1] },
                );
                let (x2, y2) = (
                    if rel { x + vals[2] } else { vals[2] },
                    if rel { y + vals[3] } else { vals[3] },
                );
                let (x3, y3) = (
                    if rel { x + vals[4] } else { vals[4] },
                    if rel { y + vals[5] } else { vals[5] },
                );
                for i in 1..=8 {
                    let t = (i as f32) / 8.0;
                    let u = 1.0 - t;
                    let bx = u * u * u * x
                        + 3.0 * u * u * t * x1
                        + 3.0 * u * t * t * x2
                        + t * t * t * x3;
                    let by = u * u * u * y
                        + 3.0 * u * u * t * y1
                        + 3.0 * u * t * t * y2
                        + t * t * t * y3;
                    aktualis.push((bx, by));
                }
                x = x3;
                y = y3;
            }
            _ => {
                tokenek.next();
            }
        }
    }
    if !aktualis.is_empty() {
        eredmeny.push((aktualis, false));
    }
    eredmeny
}

fn path_tokenek(d: &str) -> Vec<String> {
    let mut ki = Vec::new();
    let mut puffer = String::new();
    let bajtok = d.as_bytes();
    for (i, &b) in bajtok.iter().enumerate() {
        let c = b as char;
        if c.is_ascii_alphabetic() && c != 'e' && c != 'E' {
            if !puffer.is_empty() {
                ki.push(std::mem::take(&mut puffer));
            }
            ki.push(c.to_string());
        } else if c == ',' || c.is_ascii_whitespace() {
            if !puffer.is_empty() {
                ki.push(std::mem::take(&mut puffer));
            }
        } else if (c == '-' || c == '+')
            && !puffer.is_empty()
            && !matches!(bajtok.get(i.saturating_sub(1)), Some(b'e' | b'E'))
        {
            ki.push(std::mem::take(&mut puffer));
            puffer.push(c);
        } else {
            puffer.push(c);
        }
    }
    if !puffer.is_empty() {
        ki.push(puffer);
    }
    ki
}

fn szamlista(szoveg: &str) -> Vec<f32> {
    szoveg
        .split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok())
        .collect()
}

fn hossz_ertelmez(szoveg: &str) -> Option<f32> {
    let t = szoveg
        .trim()
        .trim_end_matches("px")
        .trim_end_matches("pt")
        .trim();
    t.parse::<f32>().ok()
}

fn szin_ertelmez(nyers: &str) -> Option<Szin> {
    let s = nyers.trim();
    if s.eq_ignore_ascii_case("none") || s.eq_ignore_ascii_case("transparent") {
        return None;
    }
    if let Some(hex) = s.strip_prefix('#') {
        return hex_szin(hex);
    }
    if let Some(belso) = s.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
        let sz = szamlista(belso);
        if sz.len() == 3 {
            return Some(Szin {
                r: sz[0].round().clamp(0.0, 255.0) as u8,
                g: sz[1].round().clamp(0.0, 255.0) as u8,
                b: sz[2].round().clamp(0.0, 255.0) as u8,
                a: 1.0,
            });
        }
    }
    match s.to_ascii_lowercase().as_str() {
        "black" => Some(Szin {
            r: 0,
            g: 0,
            b: 0,
            a: 1.0,
        }),
        "white" => Some(Szin {
            r: 255,
            g: 255,
            b: 255,
            a: 1.0,
        }),
        "red" => Some(Szin {
            r: 255,
            g: 0,
            b: 0,
            a: 1.0,
        }),
        "green" => Some(Szin {
            r: 0,
            g: 128,
            b: 0,
            a: 1.0,
        }),
        "blue" => Some(Szin {
            r: 0,
            g: 0,
            b: 255,
            a: 1.0,
        }),
        "gray" | "grey" => Some(Szin {
            r: 128,
            g: 128,
            b: 128,
            a: 1.0,
        }),
        "silver" => Some(Szin {
            r: 192,
            g: 192,
            b: 192,
            a: 1.0,
        }),
        _ => None,
    }
}

fn hex_szin(hex: &str) -> Option<Szin> {
    let b = hex.as_bytes();
    let nibble = |c: u8| -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        }
    };
    let bajt = |hi: u8, lo: u8| -> Option<u8> { Some((nibble(hi)? << 4) | nibble(lo)?) };
    match b.len() {
        3 => Some(Szin {
            r: bajt(b[0], b[0])?,
            g: bajt(b[1], b[1])?,
            b: bajt(b[2], b[2])?,
            a: 1.0,
        }),
        6 => Some(Szin {
            r: bajt(b[0], b[1])?,
            g: bajt(b[2], b[3])?,
            b: bajt(b[4], b[5])?,
            a: 1.0,
        }),
        8 => Some(Szin {
            r: bajt(b[0], b[1])?,
            g: bajt(b[2], b[3])?,
            b: bajt(b[4], b[5])?,
            a: f32::from(bajt(b[6], b[7])?) / 255.0,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tesztek {
    use super::svg_raszterizalas;

    #[test]
    fn svg_teglalap_elonezet_raszterizalodik_991() {
        let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 160 100\" width=\"160\" height=\"100\"><rect x=\"0\" y=\"0\" width=\"160\" height=\"100\" fill=\"#e02020\"/></svg>";
        let eredmeny = svg_raszterizalas(svg);
        assert!(eredmeny.is_some());
        if let Some((sz, m, rgb)) = eredmeny {
            assert_eq!((sz, m), (280, 175));
            assert_eq!(&rgb[0..3], &[0xe0, 0x20, 0x20]);
        }
    }
}
