/// A PicasaPy `LocalContrast` effekt a teljes lánc paramétereivel.
pub const NEV: &str = "localcontrast";
pub const LANC_NEV: &str = "LocalContrast";

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let sugar = super::_effekt_hdr::szam_parameter(parameterek, 0, 15.0, NEV)?.max(1.3);
    let erosseg = super::_effekt_hdr::szam_parameter(parameterek, 1, 1.5, NEV)?;
    if kep.width() == 0 || kep.height() == 0 {
        return Ok(kep.clone());
    }

    let q11 = super::_effekt_hdr::erosseg_q11(erosseg, NEV, "Strength Q11 tartományon kívül")?;
    let elmosott = super::_effekt_hdr::nativ_elmosas(kep, sugar);
    Ok(helyi_kontraszt(kep, &elmosott, q11))
}

fn helyi_kontraszt(
    kep: &image::RgbImage,
    elmosott: &image::RgbImage,
    q11: i32,
) -> image::RgbImage {
    let mut kimenet = image::RgbImage::new(kep.width(), kep.height());
    for ((bemenet, blur), cel) in kep
        .pixels()
        .zip(elmosott.pixels())
        .zip(kimenet.pixels_mut())
    {
        for csatorna in 0..3 {
            let eredeti = i32::from(bemenet[csatorna]);
            let lagyitott = i32::from(blur[csatorna]);
            let a = (lagyitott - super::_effekt_hdr::szorzott_resz(lagyitott - eredeti, q11)).clamp(0, 255);
            cel[csatorna] = (a + super::_effekt_hdr::szorzott_resz(eredeti - lagyitott, q11)).clamp(0, 255) as u8;
        }
    }
    kimenet
}

#[cfg(test)]
mod tesztek {
    use super::alkalmaz;
    use crate::Hiba;
    use image::{Rgb, RgbImage};

    // A mért tábla előállítása: a bemeneti eseteket ez a parancs sorolja fel,
    // nem olvassa vissza a Rust-forrást vagy a korábban beágyazott táblát.
    //
    // ```sh
    // mkdir -p .tmp/localcontrast-picasapy
    // git -C "$PICASAPY_REPO" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 | tar -x -C .tmp/localcontrast-picasapy
    // PICASAPY_SRC=.tmp/localcontrast-picasapy/src python3 - <<'PY' > .tmp/localcontrast-table.txt
    // import logging
    // import os
    // import sys
    // import numpy as np
    // sys.path.insert(0, os.environ["PICASAPY_SRC"])
    // from picasapy.ini.filters import parse_filters
    // from picasapy.render.chain import apply_filters
    // logging.disable(logging.CRITICAL)
    // CASES = [
    //     ("default_odd_9x5", 9, 5, "LocalContrast=1;", None),
    //     ("default_1x9", 1, 9, "LocalContrast=1;", None),
    //     ("default_9x1", 9, 1, "LocalContrast=1;", None),
    //     ("explicit_even_8x6", 8, 6, "LocalContrast=1,27.5,2.25;", None),
    //     ("radius_min_9x5", 9, 5, "LocalContrast=1,-4,2.25;", None),
    //     ("radius_above_ui_101x99", 101, 99, "LocalContrast=1,55,2.25;", "grid"),
    //     ("radius_ui_max_101x99", 101, 99, "LocalContrast=1,40,2.25;", "grid"),
    //     ("q11_half_tie_13x9", 13, 9, "LocalContrast=1,5.5,1.099853515625;", None),
    //     ("negative_strength_9x5", 9, 5, "LocalContrast=1,15,-1.5;", None),
    //     ("strength_above_ui_9x5", 9, 5, "LocalContrast=1,15,6;", None),
    //     ("saturation_11x7", 11, 7, "LocalContrast=1,1.3,80;", None),
    //     ("radius_max_cap_520x520", 520, 520, "LocalContrast=1,999,2.25;", "large"),
    //     ("nan_radius_9x5", 9, 5, "LocalContrast=1,nan,2.25;", None),
    //     ("inf_radius_9x5", 9, 5, "LocalContrast=1,-inf,2.25;", None),
    //     ("inf_strength_9x5", 9, 5, "LocalContrast=1,15,inf;", None),
    //     ("empty_radius_9x5", 9, 5, "LocalContrast=1,,2.25;", None),
    //     ("bad_radius_9x5", 9, 5, "LocalContrast=1,nem-szam,2.25;", None),
    //     ("empty_strength_9x5", 9, 5, "LocalContrast=1,15,;", None),
    //     ("bad_strength_9x5", 9, 5, "LocalContrast=1,15,nem-szam;", None),
    //     ("overflow_strength_9x5", 9, 5, "LocalContrast=1,15,1e300;", None),
    //     ("python_float_underscores_9x5", 9, 5, "LocalContrast=1,1_5,1.5;", None),
    //     ("axis_length_2_width_2x5", 2, 5, "LocalContrast=1,15,1.5;", None),
    //     ("axis_length_2_height_5x2", 5, 2, "LocalContrast=1,15,1.5;", None),
    //     ("finite_q11_overflow_2e6", 9, 5, "LocalContrast=1,15,2e6;", None),
    //     ("trimmed_plus_float_9x5", 9, 5, "LocalContrast=1, +1_5 , +1.5 ;", None),
    //     ("leading_underscore_9x5", 9, 5, "LocalContrast=1,_1,2.25;", None),
    //     ("trailing_underscore_9x5", 9, 5, "LocalContrast=1,1_,2.25;", None),
    //     ("repeated_underscore_9x5", 9, 5, "LocalContrast=1,1__5,2.25;", None),
    //     ("uppercase_nonfinite_9x5", 9, 5, "LocalContrast=1,NAN,+Infinity;", None),
    // ]
    // def image(width, height):
    //     y, x = np.indices((height, width), dtype=np.uint32)
    //     return np.stack(((67*x+29*y+11)%256, (17*x+83*y+37)%256,
    //                      (113*x+41*y+73)%256), axis=2).astype(np.uint8)
    // def positions(width, height, mode):
    //     if mode is None:
    //         return [(x, y) for y in range(height) for x in range(width)]
    //     if mode == "grid":
    //         return sorted({(x*(width-1)//10, y*(height-1)//8)
    //                        for y in range(9) for x in range(11)})
    //     xs = [0,1,2,126,127,252,253,254,255,256,258,259,260,510,519]
    //     ys = [0,1,2,126,127,252,253,254,255,256,258,259,260,510,519]
    //     return [(x,y) for y in ys for x in xs]
    // print("# PicasaPy teljes lánc, oszlopok: eset|szélesség|magasság|lánc|kihagyva|x,y,bemenet,elvárt;...")
    // for name, width, height, chain, mode in CASES:
    //     source = image(width, height)
    //     with np.errstate(over="ignore", invalid="ignore"):
    //         report = apply_filters(source, parse_filters(chain))
    //     samples = []
    //     for x, y in positions(width, height, mode):
    //         inp = "".join(f"{int(v):02x}" for v in source[y,x])
    //         out = "".join(f"{int(v):02x}" for v in report.image[y,x])
    //         samples.append(f"{x},{y},{inp},{out}")
    //     skipped = "1" if "LocalContrast" in report.skipped else "0"
    //     print(f"{name}|{width}|{height}|{chain}|{skipped}|" + ";".join(samples))
    // PY
    // ```
    const PICASAPY_ELVARASOK: &str = r###"# PicasaPy teljes lánc, oszlopok: eset|szélesség|magasság|lánc|kihagyva|x,y,bemenet,elvárt;...
default_odd_9x5|9|5|LocalContrast=1;|0|0,0,0b2549,000434;1,0,4e36ba,451bde;2,0,91472b,a63106;3,0,d4589c,ff48af;4,0,17690d,005e00;5,0,5a7a7e,49767c;6,0,9d8bef,af8fff;7,0,e09c60,ffa946;8,0,23add1,00c3ed;0,1,287872,0c7b6f;1,1,6b89e3,6e93ff;2,1,ae9a54,cfaa41;3,1,f1abc5,ffc2ea;4,1,34bc36,11da12;5,1,77cda7,74f4ba;6,1,bade18,daff00;7,1,fdef89,ffff88;8,1,4000fa,2600ff;0,2,45cb9b,32f3a7;1,2,88dc0c,96ff00;2,2,cbed7d,f8ff7b;3,2,0efeee,00ffff;4,2,510f5f,3c004f;5,2,9420d0,a100f9;6,2,d73141,ff0822;7,2,1a42b2,0022cc;8,2,5d5323,503c00;0,3,621ec4,5a00de;1,3,a52f35,be0809;2,3,e840a6,ff20b6;3,3,2b5117,053700;4,3,6e6288,694e8d;5,3,b173f9,ce66ff;6,3,f4846a,ff7d64;7,3,3795db,1796ff;8,3,7aa64c,7cae39;0,4,7f71ed,8470ff;1,4,c2825e,e98843;2,4,0593cf,009ef2;3,4,48a440,31b31e;4,4,8bb5b1,96c8cc;5,4,cec622,fadd00;6,4,11d793,00f2a4;7,4,54e804,43ff00;8,4,97f975,a8ff7b
default_1x9|1|9|LocalContrast=1;|0|0,0,0b2549,000933;0,1,287872,1f846e;0,2,45cb9b,41fea9;0,3,621ec4,6100e5;0,4,7f71ed,8072ff;0,5,9cc416,9eec00;0,6,b9173f,be0023;0,7,d66a68,e05f63;0,8,f3bd91,ffdaa2
default_9x1|9|1|LocalContrast=1;|0|0,0,0b2549,001b3d;1,0,4e36ba,4c31e6;2,0,91472b,ab450d;3,0,d4589c,ff57b4;4,0,17690d,006a00;5,0,5a7a7e,4d7c7b;6,0,9d8bef,b38eff;7,0,e09c60,ffa340;8,0,23add1,00b9e5
explicit_even_8x6|8|6|LocalContrast=1,27.5,2.25;|0|0,0,0b2549,000012;1,0,4e36ba,3600ff;2,0,91472b,bf1000;3,0,d4589c,ff2bcc;4,0,17690d,004800;5,0,5a7a7e,1a6584;6,0,9d8bef,a583ff;7,0,e09c60,ffa23a;0,1,287872,008068;1,1,6b89e3,70a2ff;2,1,ae9a54,fdc226;3,1,f1abc5,ffe2ff;4,1,34bc36,00ff00;5,1,77cda7,62ffdc;6,1,bade18,f0ff00;7,1,fdef89,ffff92;0,2,45cb9b,15ffba;1,2,88dc0c,a6ff00;2,2,cbed7d,ffff79;3,2,0efeee,00ffff;4,2,510f5f,190034;5,2,9420d0,ab00ff;6,2,d73141,ff0000;7,2,1a42b2,0000ec;0,3,621ec4,4900ff;1,3,a52f35,df0000;2,3,e840a6,ff00d1;3,3,2b5117,001000;4,3,6e6288,5e3990;5,3,b173f9,f661ff;6,3,f4846a,ff8850;7,3,3795db,00adff;0,4,7f71ed,804bff;1,4,c2825e,ff732b;2,4,0593cf,009bff;3,4,48a440,08c700;4,4,8bb5b1,a0f5ed;5,4,cec622,ffff00;6,4,11d793,00ffb7;7,4,54e804,2eff00;0,5,9cc416,bbf900;1,5,dfd587,ffff87;2,5,22e6f8,00ffff;3,5,65f769,48ff45;4,5,a808da,e300ff;5,5,eb194b,ff0014;6,5,2e2abc,0000ff;7,5,713b2d,720000
radius_min_9x5|9|5|LocalContrast=1,-4,2.25;|0|0,0,0b2549,000420;1,0,4e36ba,4519fa;2,0,91472b,952a00;3,0,d4589c,ff3ed3;4,0,17690d,005400;5,0,5a7a7e,4a6783;6,0,9d8bef,a17bff;7,0,e09c60,ff9d21;8,0,23add1,00d8ef;0,1,287872,117c65;1,1,6b89e3,6e91ff;2,1,ae9a54,caa426;3,1,f1abc5,ffc2ff;4,1,34bc36,00f700;5,1,77cda7,74ffdc;6,1,bade18,d6ff00;7,1,fdef89,ffff88;8,1,4000fa,1900ff;0,2,45cb9b,30ffb7;1,2,88dc0c,92ff00;2,2,cbed7d,ffff81;3,2,0efeee,00ffff;4,2,510f5f,3d0032;5,2,9420d0,9f00ff;6,2,d73141,ff0000;7,2,1a42b2,000bee;8,2,5d5323,604100;0,3,621ec4,5000f0;1,3,a52f35,bf0000;2,3,e840a6,ff00dc;3,3,2b5117,001a00;4,3,6e6288,6b4f8d;5,3,b173f9,ce6eff;6,3,f4846a,ff814c;7,3,3795db,0095ff;8,3,7aa64c,8eb032;0,4,7f71ed,7b84ff;1,4,c2825e,ff9a29;2,4,0593cf,00abff;3,4,48a440,3bbd09;4,4,8bb5b1,9ed3f2;5,4,cec622,ffe700;6,4,11d793,00f9c5;7,4,54e804,4aff00;8,4,97f975,bbff94
radius_above_ui_101x99|101|99|LocalContrast=1,55,2.25;|0|0,0,0b2549,00000f;0,12,670935,580000;0,24,c3ed21,ffff00;0,36,1fd10d,00ff00;0,49,980822,bc0000;0,61,f4ec0e,ffff00;0,73,50d0fa,1dffff;0,85,acb4e6,eef0ff;0,98,25ebfb,00ffff;10,0,a9cfb3,edfffd;10,12,05b39f,00ffcf;10,24,61978b,44bea0;10,36,bd7b77,ff7c71;10,49,36b28c,00f69f;10,61,929678,afb46f;10,73,ee7a64,ff7240;10,85,4a5e50,10310f;10,98,c39565,ffa93a;20,0,47791d,0d7d00;20,12,a35d09,da3c00;20,24,ff41f5,ff00ff;20,36,5b25e1,3300ff;20,49,d45cf6,ff34ff;20,61,3040e2,0000ff;20,73,8c24ce,a100ff;20,85,e808ba,ff00ff;20,98,613fcf,4400ff;30,0,e52387,ff0097;30,12,410773,000069;30,24,9deb5f,c8ff3c;30,36,f9cf4b,ffff0e;30,49,720660,65003c;30,61,ceea4c,ffff0f;30,73,2ace38,00ff00;30,85,86b224,94f200;30,98,ffe939,ffff00;40,0,83cdf1,8effff;40,12,dfb1dd,fff5ff;40,24,3b95c9,00b4ff;40,36,9779b5,b975fc;40,49,10b0ca,00f0ff;40,61,6c94b6,58b1fd;40,73,c878a2,ff72cf;40,85,245c8e,0031a2;40,98,9d93a3,c6acd0;50,0,21775b,006f30;50,12,7d5b47,7e3003;50,24,d93f33,ff0000;50,36,35231f,000000;50,49,ae5a34,eb2e00;50,61,0a3e20,000000;50,73,66220c,490000;50,85,c206f8,ff00ff;50,98,3b3d0d,000000;60,0,bf21c5,ff00ff;60,12,1b05b1,0000f2;60,24,77e99d,71ffc5;60,36,d3cd89,ffff98;60,49,4c049e,1000c7;60,61,a8e88a,deff9a;60,73,04cc76,00ff6e;60,85,60b062,3cf041;60,98,d9e777,ffff71;70,0,5dcb2f,39ff00;70,12,b9af1b,ffeb00;70,24,159307,00ad00;70,36,7177f3,636fff;70,49,eaae08,ffeb00;70,61,4692f4,02acff;70,73,a276e0,d26dff;70,85,fe5acc,ff2eff;70,98,7791e1,72aaff;80,0,fb7599,ff66bf;80,12,575985,2c2890;80,24,b33d71,f90063;80,36,0f215d,000035;80,49,885872,972a64;80,61,e43c5e,ff0038;80,73,40204a,00000d;80,85,9c0436,c50000;80,98,153b4b,000013;90,0,991f03,c40000;90,12,f503ef,ff00ff;90,24,51e7db,1effff;90,36,adcbc7,ecffff;90,49,2602dc,0000ff;90,61,82e6c8,8affff;90,73,decab4,fffffd;90,85,3aaea0,00ead2;90,98,b3e5b5,fcffff;100,0,37c96d,00ff5b;100,12,93ad59,b6e32e;100,24,ef9145,ffa600;100,36,4b7531,0f6a00;100,49,c4ac46,ffe701;100,61,209032,00a800;100,73,7c741e,7f6900;100,85,d8580a,ff2800;100,98,518f1f,20a400
radius_ui_max_101x99|101|99|LocalContrast=1,40,2.25;|0|0,0,0b2549,000011;0,12,670935,570000;0,24,c3ed21,ffff00;0,36,1fd10d,00ff00;0,49,980822,bb0000;0,61,f4ec0e,ffff00;0,73,50d0fa,1bffff;0,85,acb4e6,eef3ff;0,98,25ebfb,00ffff;10,0,a9cfb3,edfffd;10,12,05b39f,00ffcf;10,24,61978b,43bd9f;10,36,bd7b77,ff7b71;10,49,36b28c,00f69f;10,61,929678,aeb570;10,73,ee7a64,ff7541;10,85,4a5e50,0f3210;10,98,c39565,ffac3a;20,0,47791d,0b7d00;20,12,a35d09,d83b00;20,24,ff41f5,ff00ff;20,36,5b25e1,3200ff;20,49,d45cf6,ff34ff;20,61,3040e2,0000ff;20,73,8c24ce,a000ff;20,85,e808ba,ff00ff;20,98,613fcf,4300ff;30,0,e52387,ff0095;30,12,410773,000068;30,24,9deb5f,c6ff3b;30,36,f9cf4b,ffff0e;30,49,720660,64003c;30,61,ceea4c,ffff0f;30,73,2ace38,00ff00;30,85,86b224,93f300;30,98,ffe939,ffff00;40,0,83cdf1,8cffff;40,12,dfb1dd,fff3ff;40,24,3b95c9,00b4ff;40,36,9779b5,b875fb;40,49,10b0ca,00f0ff;40,61,6c94b6,57b1fd;40,73,c878a2,ff72d0;40,85,245c8e,0031a2;40,98,9d93a3,c4add1;50,0,21775b,006f30;50,12,7d5b47,7c3003;50,24,d93f33,ff0000;50,36,35231f,000000;50,49,ae5a34,ea2e00;50,61,0a3e20,000000;50,73,66220c,480000;50,85,c206f8,ff00ff;50,98,3b3d0d,000000;60,0,bf21c5,ff00ff;60,12,1b05b1,0000f2;60,24,77e99d,6fffc5;60,36,d3cd89,ffff98;60,49,4c049e,0f00c7;60,61,a8e88a,deff9a;60,73,04cc76,00ff6d;60,85,60b062,3cf040;60,98,d9e777,ffff6f;70,0,5dcb2f,37ff00;70,12,b9af1b,ffec00;70,24,159307,00af00;70,36,7177f3,636fff;70,49,eaae08,ffeb00;70,61,4692f4,01acff;70,73,a276e0,d26dff;70,85,fe5acc,ff2eff;70,98,7791e1,71aaff;80,0,fb7599,ff66bd;80,12,575985,2b2990;80,24,b33d71,f90063;80,36,0f215d,000035;80,49,885872,962a64;80,61,e43c5e,ff0037;80,73,40204a,00000b;80,85,9c0436,c50000;80,98,153b4b,000011;90,0,991f03,c40000;90,12,f503ef,ff00ff;90,24,51e7db,1cffff;90,36,adcbc7,eaffff;90,49,2602dc,0000ff;90,61,82e6c8,8affff;90,73,decab4,fffffb;90,85,3aaea0,00ead2;90,98,b3e5b5,fdffff;100,0,37c96d,00ff5b;100,12,93ad59,b6e32d;100,24,ef9145,ffa800;100,36,4b7531,0e6a00;100,49,c4ac46,ffe701;100,61,209032,00a800;100,73,7c741e,7d6700;100,85,d8580a,ff2800;100,98,518f1f,21a400
q11_half_tie_13x9|13|9|LocalContrast=1,5.5,1.099853515625;|0|0,0,0b2549,031e44;1,0,4e36ba,4c30c1;2,0,91472b,954323;3,0,d4589c,de55a0;4,0,17690d,0d6702;5,0,5a7a7e,57797e;6,0,9d8bef,a08cfa;7,0,e09c60,ea9e5d;8,0,23add1,1ab1d9;9,0,66be42,64c33c;10,0,a9cfb3,aed5b8;11,0,ece024,f8e81b;12,0,2ff195,29fa97;0,1,287872,227971;1,1,6b89e3,6b8bee;2,1,ae9a54,b59e50;3,1,f1abc5,feb0cc;4,1,34bc36,2dc22f;5,1,77cda7,77d5ab;6,1,bade18,c0e70e;7,1,fdef89,fffa8a;8,1,4000fa,3a00ff;9,1,83116b,840569;10,1,c622dc,ce17e5;11,1,09334d,002a48;12,1,4c44be,483cc4;0,2,45cb9b,41d49e;1,2,88dc0c,8be601;2,2,cbed7d,d4f97d;3,2,0efeee,04fff9;4,2,510f5f,4d045c;5,2,9420d0,9716d8;6,2,d73141,e0293b;7,2,1a42b2,103cb7;8,2,5d5323,5a4e1a;9,2,a06494,a46196;10,2,e37505,ee7300;11,2,268676,1e8575;12,2,6997e7,6898f2;0,3,621ec4,6015cb;1,3,a52f35,aa272e;2,3,e840a6,f33aaa;3,3,2b5117,234d0d;4,3,6e6288,6d5f89;5,3,b173f9,b672ff;6,3,f4846a,ff8568;7,3,3795db,3097e5;8,3,7aa64c,7aaa47;9,3,bdb7bd,c4bcc4;10,3,00c82e,00cf26;11,3,43d99f,3de1a3;12,3,86ea10,87f405;0,4,7f71ed,7f70f8;1,4,c2825e,c9835b;2,4,0593cf,0095d7;3,4,48a440,43a83a;4,4,8bb5b1,8cbbb6;5,4,cec622,d6cd19;6,4,11d793,06e095;7,4,54e804,50f300;8,4,97f975,9aff74;9,4,da0ae6,e300f1;10,4,1d1b57,131153;11,4,602cc8,5d24d0;12,4,a33d39,a73632;0,5,9cc416,9ecb0c;1,5,dfd587,e8de88;2,5,22e6f8,18f0ff;3,5,65f769,62ff67;4,5,a808da,ac00e4;5,5,eb194b,f60f46;6,5,2e2abc,2622c3;7,5,713b2d,703525;8,5,b44c9e,b947a1;9,5,f75d0f,ff5a04;10,5,3a6e80,336d80;11,5,7d7ff1,7d7ffc;12,5,c09062,c6925f;0,6,b9173f,bd0c39;1,6,fc28b0,ff1fb6;2,6,3f3921,373218;3,6,824a92,814595;4,6,c55b03,cc5800;5,6,086c74,006b73;6,6,4b7de5,467ef0;7,6,8e8e56,909152;8,6,d19fc7,d9a3ce;9,6,14b038,09b631;10,6,57c1a9,53c9ad;11,6,9ad21a,9cdb0f;12,6,dde38b,e6ee8b;0,7,d66a68,dc6767;1,7,197bd9,0d7ae3;2,7,5c8c4a,578d45;3,7,9f9dbb,a1a0c2;4,7,e2ae2c,ebb324;5,7,25bf9d,1cc6a1;6,7,68d00e,66d903;7,7,abe17f,b0ec7f;8,7,eef2f0,f9fffb;9,7,310361,29005e;10,7,7414d2,730ada;11,7,b72543,bc1d3c;12,7,fa36b4,ff30b8;0,8,f3bd91,fcc294;1,8,36ce02,2cd500;2,8,79df73,76e873;3,8,bcf0e4,c1fbef;4,8,ff0155,ff0052;5,8,4212c6,3b08ce;6,8,852337,861b30;7,8,c834a8,cf2eac;8,8,0b4519,00410f;9,8,4e568a,49548a;10,8,9167fb,9366ff;11,8,d4786c,dc7968;12,8,1789dd,0c8be4
negative_strength_9x5|9|5|LocalContrast=1,15,-1.5;|0|0,0,0b2549,576672;1,0,4e36ba,5f6b72;2,0,91472b,687274;3,0,d4589c,727876;4,0,17690d,787e7c;5,0,5a7a7e,7b8282;6,0,9d8bef,79838b;7,0,e09c60,768393;8,0,23add1,72829a;0,1,287872,5f7378;1,1,6b89e3,657678;2,1,ae9a54,6d7a79;3,1,f1abc5,757d7b;4,1,34bc36,7a807e;5,1,77cda7,7c8081;6,1,bade18,7a8086;7,1,fdef89,777e8a;8,1,4000fa,747c8e;0,2,45cb9b,6a7c83;1,2,88dc0c,6d7e82;2,2,cbed7d,728080;3,2,0efeee,77827f;4,2,510f5f,7a837f;5,2,9420d0,7b837e;6,2,d73141,7a837e;7,2,1a42b2,78817e;8,2,5d5323,76817e;0,3,621ec4,727990;1,3,a52f35,737c8c;2,3,e840a6,748087;3,3,2b5117,778482;4,3,6e6288,78897e;5,3,b173f9,788d7a;6,3,f4846a,789176;7,3,3795db,779473;8,3,7aa64c,769671;0,4,7f71ed,757299;1,4,c2825e,757793;2,4,0593cf,747d8a;3,4,48a440,758683;4,4,8bb5b1,768f7c;5,4,cec622,769875;6,4,11d793,76a171;7,4,54e804,76a86d;8,4,97f975,76ad6a
strength_above_ui_9x5|9|5|LocalContrast=1,15,6;|0|0,0,0b2549,000000;1,0,4e36ba,0000ff;2,0,91472b,ff0000;3,0,d4589c,ff00ff;4,0,17690d,000000;5,0,5a7a7e,00526a;6,0,9d8bef,ffb3ff;7,0,e09c60,ffff00;8,0,23add1,00ffff;0,1,287872,009154;1,1,6b89e3,89e8ff;2,1,ae9a54,ffff00;3,1,f1abc5,ffffff;4,1,34bc36,00ff00;5,1,77cda7,5effff;6,1,bade18,ffff00;7,1,fdef89,ffff84;8,1,4000fa,0000ff;0,2,45cb9b,00ffff;1,2,88dc0c,ffff00;2,2,cbed7d,ffff6e;3,2,0efeee,00ffff;4,2,510f5f,000000;5,2,9420d0,ff00ff;6,2,d73141,ff0000;7,2,1a42b2,0000ff;8,2,5d5323,000000;0,3,621ec4,1200ff;1,3,a52f35,ff0000;2,3,e840a6,ff00ff;3,3,2b5117,000000;4,3,6e6288,3c00ba;5,3,b173f9,ff00ff;6,3,f4846a,ff432e;7,3,3795db,009aff;8,3,7aa64c,8ef600;0,4,7f71ed,b16cff;1,4,c2825e,ffb900;2,4,0593cf,00ffff;3,4,48a440,00ff00;4,4,8bb5b1,f4ffff;5,4,cec622,ffff00;6,4,11d793,00ffff;7,4,54e804,00ff00;8,4,97f975,ffffac
saturation_11x7|11|7|LocalContrast=1,1.3,80;|0|0,0,0b2549,000000;1,0,4e36ba,0000ff;2,0,91472b,ff0000;3,0,d4589c,ff00ff;4,0,17690d,000000;5,0,5a7a7e,0000ff;6,0,9d8bef,ff00ff;7,0,e09c60,ff4d00;8,0,23add1,00ffff;9,0,66be42,00ff00;10,0,a9cfb3,ffffff;0,1,287872,00ff00;1,1,6b89e3,ffffff;2,1,ae9a54,ffff00;3,1,f1abc5,ffffff;4,1,34bc36,00ff00;5,1,77cda7,00ffff;6,1,bade18,ffff00;7,1,fdef89,ffffff;8,1,4000fa,0000ff;9,1,83116b,340000;10,1,c622dc,ff00ff;0,2,45cb9b,00ffff;1,2,88dc0c,ffff00;2,2,cbed7d,ffffff;3,2,0efeee,00ffff;4,2,510f5f,000000;5,2,9420d0,ff00ff;6,2,d73141,ff0000;7,2,1a42b2,0000ff;8,2,5d5323,000000;9,2,a06494,ff64ff;10,2,e37505,ffff00;0,3,621ec4,0000ff;1,3,a52f35,ff0000;2,3,e840a6,ff00ff;3,3,2b5117,000000;4,3,6e6288,0000ff;5,3,b173f9,ff73ff;6,3,f4846a,ffff00;7,3,3795db,00ffff;8,3,7aa64c,ffff00;9,3,bdb7bd,ffffff;10,3,00c82e,00ff00;0,4,7f71ed,0022ff;1,4,c2825e,ffff00;2,4,0593cf,00ffff;3,4,48a440,00ff00;4,4,8bb5b1,ffffff;5,4,cec622,ffff00;6,4,11d793,00ffff;7,4,54e804,00ff00;8,4,97f975,ffffff;9,4,da0ae6,ff00ff;10,4,1d1b57,000000;0,5,9cc416,00ff00;1,5,dfd587,ffffff;2,5,22e6f8,00ffff;3,5,65f769,00ff00;4,5,a808da,ff00ff;5,5,eb194b,ff0000;6,5,2e2abc,0000ff;7,5,713b2d,000000;8,5,b44c9e,ff00ff;9,5,f75d0f,ff0000;10,5,3a6e80,00bdff;0,6,b9173f,6a0000;1,6,fc28b0,ff00ff;2,6,3f3921,000000;3,6,824a92,ff00ff;4,6,c55b03,ffff00;5,6,086c74,00ff74;6,6,4b7de5,00ffff;7,6,8e8e56,ffff00;8,6,d19fc7,ffffff;9,6,14b038,00ff00;10,6,57c1a9,ffffff
radius_max_cap_520x520|520|520|LocalContrast=1,999,2.25;|0|0,0,0b2549,00000f;1,0,4e36ba,2200ff;2,0,91472b,b91000;126,0,0583e7,0091ff;127,0,489458,0db72d;252,0,ffe185,ffff8f;253,0,42f2f6,00ffff;254,0,850367,8f004b;255,0,c814d8,ff00ff;256,0,0b2549,000008;258,0,91472b,aa0300;259,0,d4589c,ff2ac3;260,0,17690d,005000;510,0,850367,84004f;519,0,e09c60,ffc03f;0,1,287872,007e6c;1,1,6b89e3,63a5ff;2,1,ae9a54,facb28;126,1,22d610,00ff00;127,1,65e781,4eff8a;252,1,1c34ae,0000eb;253,1,5f451f,390000;254,1,a25690,d025a8;255,1,e56701,ff4b00;256,1,287872,007264;258,1,ae9a54,ebbe21;259,1,f1abc5,ffe5ff;260,1,34bc36,00ff00;510,1,a25690,c523ac;519,1,fdef89,ffff9c;0,2,45cb9b,0effc8;1,2,88dc0c,a5ff00;2,2,cbed7d,ffff85;126,2,3f2939,000000;127,2,823aaa,9000e6;252,2,3987d7,0094ff;253,2,7c9848,7bba06;254,2,bfa9b9,ffe0ff;255,2,02ba2a,00ff00;256,2,45cb9b,00ffc1;258,2,cbed7d,ffff7d;259,2,0efeee,00ffff;260,2,510f5f,190039;510,2,bfa9b9,ffdeff;519,2,1a42b2,0000f8;0,126,51ff77,21ff73;1,126,9410e8,b800ff;2,126,d72159,ff0030;126,126,4b5d15,103700;127,126,8e6e86,a75e94;252,126,45bbb3,00fff7;253,126,88cc24,96ff00;254,126,cbdd95,ffffb3;255,126,0eee06,00ff00;256,126,51ff77,1aff6f;258,126,d72159,ff002c;259,126,1a32ca,0000ff;260,126,5d433b,340000;510,126,cbdd95,ffffb6;519,126,26768e,006ca6;0,127,6e52a0,6322d0;1,127,b16311,fa4900;2,127,f47482,ff6f8c;126,127,68b03e,51f200;127,127,abc1af,e8fff0;252,127,620edc,4000ff;253,127,a51f4d,d70011;254,127,e830be,ff00ff;255,127,2b412f,000000;256,127,6e52a0,5b1ccc;258,127,f47482,ff6988;259,127,3785f3,008fff;260,127,7a9664,75b545;510,127,e830be,ff00ff;519,127,43c9b7,00ffff;0,252,97d9a5,b9ffd8;1,252,daea16,ffff00;2,252,1dfb87,00ff95;126,252,913743,ab0000;127,252,d448b4,ff07fa;252,252,8b95e1,9db3ff;253,252,cea652,ffd91c;254,252,11b7c3,00ffff;255,252,54c834,21ff00;256,252,97d9a5,b8ffd7;258,252,1dfb87,00ff94;259,252,600cf8,3a00ff;260,252,a31d69,d10050;510,252,11b7c3,00ffff;519,252,6c50bc,5716ff;0,253,b42cce,fa00ff;1,253,f73d3f,ff0000;2,253,3a4eb0,0014f1;126,253,ae8a6c,ed9c58;127,253,f19bdd,ffc2ff;252,253,a8e80a,deff00;253,253,ebf97b,ffff78;254,253,2e0aec,0000ff;255,253,711b5d,620035;256,253,b42cce,f900ff;258,253,3a4eb0,0013f0;259,253,7d5f21,7c3900;260,253,c07092,ff60ac;510,253,2e0aec,0000ff;519,253,89a3e5,98d1ff;0,254,d17ff7,ff83ff;1,254,149068,00a94f;2,254,57a1d9,29cfff;126,254,cbdd95,ffffb4;127,254,0eee06,00ff00;252,254,c53b33,ff0000;253,254,084ca4,000fd5;254,254,4b5d15,0c3500;255,254,8e6e86,a35b91;256,254,d17ff7,ff82ff;258,254,57a1d9,27ceff;259,254,9ab24a,bdf40a;260,254,ddc3bb,ffffff;510,254,4b5d15,0c3500;519,254,a6f60e,d9ff00;0,255,eed220,ffff00;1,255,31e391,00ffab;2,255,74f402,6aff00;126,255,e830be,ff00ff;127,255,2b412f,000000;252,255,e28e5c,ffa333;253,255,259fcd,00caff;254,255,68b03e,4ef000;255,255,abc1af,e5ffee;256,255,eed220,ffff00;258,255,74f402,69ff00;259,255,b70573,fe0066;260,255,fa16e4,ff00ff;510,255,68b03e,4ef000;519,255,c34937,ff0700;0,256,0b2549,000009;1,256,4e36ba,1400ff;2,256,91472b,ab0500;126,256,0583e7,008cff;127,256,489458,07b22b;252,256,ffe185,ffff8f;253,256,42f2f6,00ffff;254,256,850367,8f004b;255,256,c814d8,ff00ff;256,256,0b2549,000008;258,256,91472b,aa0300;259,256,d4589c,ff2ac3;260,256,17690d,005000;510,256,850367,8f004d;519,256,e09c60,ffc23d;0,258,45cb9b,00ffc2;1,258,88dc0c,97ff00;2,258,cbed7d,ffff7e;126,258,3f2939,000000;127,258,823aaa,8a00e4;252,258,3987d7,0094ff;253,258,7c9848,7bba06;254,258,bfa9b9,ffe0ff;255,258,02ba2a,00ff00;256,258,45cb9b,00ffc1;258,258,cbed7d,ffff7d;259,258,0efeee,00ffff;260,258,510f5f,190039;510,258,bfa9b9,ffe0ff;519,258,1a42b2,0000f6;0,259,621ec4,4100ff;1,259,a52f35,d80000;2,259,e840a6,ff00db;126,259,5c7c62,347c41;127,259,9f8dd3,cba2ff;252,259,56da00,25ff00;253,259,99eb71,bcff62;254,259,dcfce2,ffffff;255,259,1f0d53,00001e;256,259,621ec4,4000ff;258,259,e840a6,ff00d9;259,259,2b5117,001a00;260,259,6e6288,5a4096;510,259,dcfce2,ffffff;519,259,3795db,00b2ff;0,260,7f71ed,8363ff;1,260,c2825e,ff8a38;2,260,0593cf,00b0ff;126,260,79cf8b,75ff9e;127,260,bce0fc,ffffff;252,260,732d29,660000;253,260,b63e9a,fd00be;254,260,f94f0b,ff1500;255,260,3c607c,003c7b;256,260,7f71ed,8262ff;258,260,0593cf,00afff;259,260,48a440,04d500;260,260,8bb5b1,9bfbf2;510,260,f94f0b,ff1500;519,260,54e804,21ff00;0,510,d17ff7,ff84ff;1,510,149068,00aa51;2,510,57a1d9,1dd1ff;126,510,cbdd95,ffffb4;127,510,0eee06,00ff00;252,510,c53b33,ff0000;253,510,084ca4,000fd5;254,510,4b5d15,0b3500;255,510,8e6e86,a25b91;256,510,d17ff7,ff82ff;258,510,57a1d9,26cdff;259,510,9ab24a,bdf30a;260,510,ddc3bb,ffffff;510,510,4b5d15,072a00;519,510,a6f60e,d4ff00;0,519,d66a68,ff5551;1,519,197bd9,007bff;2,519,5c8c4a,29a10e;126,519,d0c806,ffff00;127,519,13d977,00ff71;252,519,ca26a4,ff00d5;253,519,0d3715,000000;254,519,504886,160691;255,519,9359f7,ad2cff;256,519,d66a68,ff524e;258,519,5c8c4a,319e0a;259,519,9f9dbb,c8c4ff;260,519,e2ae2c,ffea00;510,519,504886,130091;519,519,abe17f,e0ff82
nan_radius_9x5|9|5|LocalContrast=1,nan,2.25;|0|0,0,0b2549,000016;1,0,4e36ba,3900ff;2,0,91472b,c41100;3,0,d4589c,ff30cc;4,0,17690d,004f00;5,0,5a7a7e,317079;6,0,9d8bef,ca95ff;7,0,e09c60,ffbb20;8,0,23add1,00e3ff;0,1,287872,007e6a;1,1,6b89e3,73a1ff;2,1,ae9a54,ffc226;3,1,f1abc5,ffe5ff;4,1,34bc36,00ff00;5,1,77cda7,71ffd7;6,1,bade18,ffff00;7,1,fdef89,ffff88;8,1,4000fa,0000ff;0,2,45cb9b,17ffb9;1,2,88dc0c,aaff00;2,2,cbed7d,ffff79;3,2,0efeee,00ffff;4,2,510f5f,1e0037;5,2,9420d0,b300ff;6,2,d73141,ff0000;7,2,1a42b2,0000f3;8,2,5d5323,3e1900;0,3,621ec4,4e00ff;1,3,a52f35,e40000;2,3,e840a6,ff00cd;3,3,2b5117,001100;4,3,6e6288,613195;5,3,b173f9,f852ff;6,3,f4846a,ff745b;7,3,3795db,0096ff;8,3,7aa64c,7fba1e;0,4,7f71ed,8c70ff;1,4,c2825e,ff901c;2,4,0593cf,00afff;3,4,48a440,10ca00;4,4,8bb5b1,a5e5f3;5,4,cec622,ffff00;6,4,11d793,00ffbe;7,4,54e804,29ff00;8,4,97f975,c0ff83
inf_radius_9x5|9|5|LocalContrast=1,-inf,2.25;|0|0,0,0b2549,000016;1,0,4e36ba,3900ff;2,0,91472b,c41100;3,0,d4589c,ff30cc;4,0,17690d,004f00;5,0,5a7a7e,317079;6,0,9d8bef,ca95ff;7,0,e09c60,ffbb20;8,0,23add1,00e3ff;0,1,287872,007e6a;1,1,6b89e3,73a1ff;2,1,ae9a54,ffc226;3,1,f1abc5,ffe5ff;4,1,34bc36,00ff00;5,1,77cda7,71ffd7;6,1,bade18,ffff00;7,1,fdef89,ffff88;8,1,4000fa,0000ff;0,2,45cb9b,17ffb9;1,2,88dc0c,aaff00;2,2,cbed7d,ffff79;3,2,0efeee,00ffff;4,2,510f5f,1e0037;5,2,9420d0,b300ff;6,2,d73141,ff0000;7,2,1a42b2,0000f3;8,2,5d5323,3e1900;0,3,621ec4,4e00ff;1,3,a52f35,e40000;2,3,e840a6,ff00cd;3,3,2b5117,001100;4,3,6e6288,613195;5,3,b173f9,f852ff;6,3,f4846a,ff745b;7,3,3795db,0096ff;8,3,7aa64c,7fba1e;0,4,7f71ed,8c70ff;1,4,c2825e,ff901c;2,4,0593cf,00afff;3,4,48a440,10ca00;4,4,8bb5b1,a5e5f3;5,4,cec622,ffff00;6,4,11d793,00ffbe;7,4,54e804,29ff00;8,4,97f975,c0ff83
inf_strength_9x5|9|5|LocalContrast=1,15,inf;|0|0,0,0b2549,000434;1,0,4e36ba,451bde;2,0,91472b,a63106;3,0,d4589c,ff48af;4,0,17690d,005e00;5,0,5a7a7e,49767c;6,0,9d8bef,af8fff;7,0,e09c60,ffa946;8,0,23add1,00c3ed;0,1,287872,0c7b6f;1,1,6b89e3,6e93ff;2,1,ae9a54,cfaa41;3,1,f1abc5,ffc2ea;4,1,34bc36,11da12;5,1,77cda7,74f4ba;6,1,bade18,daff00;7,1,fdef89,ffff88;8,1,4000fa,2600ff;0,2,45cb9b,32f3a7;1,2,88dc0c,96ff00;2,2,cbed7d,f8ff7b;3,2,0efeee,00ffff;4,2,510f5f,3c004f;5,2,9420d0,a100f9;6,2,d73141,ff0822;7,2,1a42b2,0022cc;8,2,5d5323,503c00;0,3,621ec4,5a00de;1,3,a52f35,be0809;2,3,e840a6,ff20b6;3,3,2b5117,053700;4,3,6e6288,694e8d;5,3,b173f9,ce66ff;6,3,f4846a,ff7d64;7,3,3795db,1796ff;8,3,7aa64c,7cae39;0,4,7f71ed,8470ff;1,4,c2825e,e98843;2,4,0593cf,009ef2;3,4,48a440,31b31e;4,4,8bb5b1,96c8cc;5,4,cec622,fadd00;6,4,11d793,00f2a4;7,4,54e804,43ff00;8,4,97f975,a8ff7b
empty_radius_9x5|9|5|LocalContrast=1,,2.25;|1|0,0,0b2549,0b2549;1,0,4e36ba,4e36ba;2,0,91472b,91472b;3,0,d4589c,d4589c;4,0,17690d,17690d;5,0,5a7a7e,5a7a7e;6,0,9d8bef,9d8bef;7,0,e09c60,e09c60;8,0,23add1,23add1;0,1,287872,287872;1,1,6b89e3,6b89e3;2,1,ae9a54,ae9a54;3,1,f1abc5,f1abc5;4,1,34bc36,34bc36;5,1,77cda7,77cda7;6,1,bade18,bade18;7,1,fdef89,fdef89;8,1,4000fa,4000fa;0,2,45cb9b,45cb9b;1,2,88dc0c,88dc0c;2,2,cbed7d,cbed7d;3,2,0efeee,0efeee;4,2,510f5f,510f5f;5,2,9420d0,9420d0;6,2,d73141,d73141;7,2,1a42b2,1a42b2;8,2,5d5323,5d5323;0,3,621ec4,621ec4;1,3,a52f35,a52f35;2,3,e840a6,e840a6;3,3,2b5117,2b5117;4,3,6e6288,6e6288;5,3,b173f9,b173f9;6,3,f4846a,f4846a;7,3,3795db,3795db;8,3,7aa64c,7aa64c;0,4,7f71ed,7f71ed;1,4,c2825e,c2825e;2,4,0593cf,0593cf;3,4,48a440,48a440;4,4,8bb5b1,8bb5b1;5,4,cec622,cec622;6,4,11d793,11d793;7,4,54e804,54e804;8,4,97f975,97f975
bad_radius_9x5|9|5|LocalContrast=1,nem-szam,2.25;|1|0,0,0b2549,0b2549;1,0,4e36ba,4e36ba;2,0,91472b,91472b;3,0,d4589c,d4589c;4,0,17690d,17690d;5,0,5a7a7e,5a7a7e;6,0,9d8bef,9d8bef;7,0,e09c60,e09c60;8,0,23add1,23add1;0,1,287872,287872;1,1,6b89e3,6b89e3;2,1,ae9a54,ae9a54;3,1,f1abc5,f1abc5;4,1,34bc36,34bc36;5,1,77cda7,77cda7;6,1,bade18,bade18;7,1,fdef89,fdef89;8,1,4000fa,4000fa;0,2,45cb9b,45cb9b;1,2,88dc0c,88dc0c;2,2,cbed7d,cbed7d;3,2,0efeee,0efeee;4,2,510f5f,510f5f;5,2,9420d0,9420d0;6,2,d73141,d73141;7,2,1a42b2,1a42b2;8,2,5d5323,5d5323;0,3,621ec4,621ec4;1,3,a52f35,a52f35;2,3,e840a6,e840a6;3,3,2b5117,2b5117;4,3,6e6288,6e6288;5,3,b173f9,b173f9;6,3,f4846a,f4846a;7,3,3795db,3795db;8,3,7aa64c,7aa64c;0,4,7f71ed,7f71ed;1,4,c2825e,c2825e;2,4,0593cf,0593cf;3,4,48a440,48a440;4,4,8bb5b1,8bb5b1;5,4,cec622,cec622;6,4,11d793,11d793;7,4,54e804,54e804;8,4,97f975,97f975
empty_strength_9x5|9|5|LocalContrast=1,15,;|1|0,0,0b2549,0b2549;1,0,4e36ba,4e36ba;2,0,91472b,91472b;3,0,d4589c,d4589c;4,0,17690d,17690d;5,0,5a7a7e,5a7a7e;6,0,9d8bef,9d8bef;7,0,e09c60,e09c60;8,0,23add1,23add1;0,1,287872,287872;1,1,6b89e3,6b89e3;2,1,ae9a54,ae9a54;3,1,f1abc5,f1abc5;4,1,34bc36,34bc36;5,1,77cda7,77cda7;6,1,bade18,bade18;7,1,fdef89,fdef89;8,1,4000fa,4000fa;0,2,45cb9b,45cb9b;1,2,88dc0c,88dc0c;2,2,cbed7d,cbed7d;3,2,0efeee,0efeee;4,2,510f5f,510f5f;5,2,9420d0,9420d0;6,2,d73141,d73141;7,2,1a42b2,1a42b2;8,2,5d5323,5d5323;0,3,621ec4,621ec4;1,3,a52f35,a52f35;2,3,e840a6,e840a6;3,3,2b5117,2b5117;4,3,6e6288,6e6288;5,3,b173f9,b173f9;6,3,f4846a,f4846a;7,3,3795db,3795db;8,3,7aa64c,7aa64c;0,4,7f71ed,7f71ed;1,4,c2825e,c2825e;2,4,0593cf,0593cf;3,4,48a440,48a440;4,4,8bb5b1,8bb5b1;5,4,cec622,cec622;6,4,11d793,11d793;7,4,54e804,54e804;8,4,97f975,97f975
bad_strength_9x5|9|5|LocalContrast=1,15,nem-szam;|1|0,0,0b2549,0b2549;1,0,4e36ba,4e36ba;2,0,91472b,91472b;3,0,d4589c,d4589c;4,0,17690d,17690d;5,0,5a7a7e,5a7a7e;6,0,9d8bef,9d8bef;7,0,e09c60,e09c60;8,0,23add1,23add1;0,1,287872,287872;1,1,6b89e3,6b89e3;2,1,ae9a54,ae9a54;3,1,f1abc5,f1abc5;4,1,34bc36,34bc36;5,1,77cda7,77cda7;6,1,bade18,bade18;7,1,fdef89,fdef89;8,1,4000fa,4000fa;0,2,45cb9b,45cb9b;1,2,88dc0c,88dc0c;2,2,cbed7d,cbed7d;3,2,0efeee,0efeee;4,2,510f5f,510f5f;5,2,9420d0,9420d0;6,2,d73141,d73141;7,2,1a42b2,1a42b2;8,2,5d5323,5d5323;0,3,621ec4,621ec4;1,3,a52f35,a52f35;2,3,e840a6,e840a6;3,3,2b5117,2b5117;4,3,6e6288,6e6288;5,3,b173f9,b173f9;6,3,f4846a,f4846a;7,3,3795db,3795db;8,3,7aa64c,7aa64c;0,4,7f71ed,7f71ed;1,4,c2825e,c2825e;2,4,0593cf,0593cf;3,4,48a440,48a440;4,4,8bb5b1,8bb5b1;5,4,cec622,cec622;6,4,11d793,11d793;7,4,54e804,54e804;8,4,97f975,97f975
overflow_strength_9x5|9|5|LocalContrast=1,15,1e300;|1|0,0,0b2549,0b2549;1,0,4e36ba,4e36ba;2,0,91472b,91472b;3,0,d4589c,d4589c;4,0,17690d,17690d;5,0,5a7a7e,5a7a7e;6,0,9d8bef,9d8bef;7,0,e09c60,e09c60;8,0,23add1,23add1;0,1,287872,287872;1,1,6b89e3,6b89e3;2,1,ae9a54,ae9a54;3,1,f1abc5,f1abc5;4,1,34bc36,34bc36;5,1,77cda7,77cda7;6,1,bade18,bade18;7,1,fdef89,fdef89;8,1,4000fa,4000fa;0,2,45cb9b,45cb9b;1,2,88dc0c,88dc0c;2,2,cbed7d,cbed7d;3,2,0efeee,0efeee;4,2,510f5f,510f5f;5,2,9420d0,9420d0;6,2,d73141,d73141;7,2,1a42b2,1a42b2;8,2,5d5323,5d5323;0,3,621ec4,621ec4;1,3,a52f35,a52f35;2,3,e840a6,e840a6;3,3,2b5117,2b5117;4,3,6e6288,6e6288;5,3,b173f9,b173f9;6,3,f4846a,f4846a;7,3,3795db,3795db;8,3,7aa64c,7aa64c;0,4,7f71ed,7f71ed;1,4,c2825e,c2825e;2,4,0593cf,0593cf;3,4,48a440,48a440;4,4,8bb5b1,8bb5b1;5,4,cec622,cec622;6,4,11d793,11d793;7,4,54e804,54e804;8,4,97f975,97f975
python_float_underscores_9x5|9|5|LocalContrast=1,1_5,1.5;|0|0,0,0b2549,000434;1,0,4e36ba,451bde;2,0,91472b,a63106;3,0,d4589c,ff48af;4,0,17690d,005e00;5,0,5a7a7e,49767c;6,0,9d8bef,af8fff;7,0,e09c60,ffa946;8,0,23add1,00c3ed;0,1,287872,0c7b6f;1,1,6b89e3,6e93ff;2,1,ae9a54,cfaa41;3,1,f1abc5,ffc2ea;4,1,34bc36,11da12;5,1,77cda7,74f4ba;6,1,bade18,daff00;7,1,fdef89,ffff88;8,1,4000fa,2600ff;0,2,45cb9b,32f3a7;1,2,88dc0c,96ff00;2,2,cbed7d,f8ff7b;3,2,0efeee,00ffff;4,2,510f5f,3c004f;5,2,9420d0,a100f9;6,2,d73141,ff0822;7,2,1a42b2,0022cc;8,2,5d5323,503c00;0,3,621ec4,5a00de;1,3,a52f35,be0809;2,3,e840a6,ff20b6;3,3,2b5117,053700;4,3,6e6288,694e8d;5,3,b173f9,ce66ff;6,3,f4846a,ff7d64;7,3,3795db,1796ff;8,3,7aa64c,7cae39;0,4,7f71ed,8470ff;1,4,c2825e,e98843;2,4,0593cf,009ef2;3,4,48a440,31b31e;4,4,8bb5b1,96c8cc;5,4,cec622,fadd00;6,4,11d793,00f2a4;7,4,54e804,43ff00;8,4,97f975,a8ff7b
axis_length_2_width_2x5|2|5|LocalContrast=1,15,1.5;|0|0,0,0b2549,010d3b;1,0,4e36ba,441ec2;0,1,287872,25826e;1,1,6b89e3,6893ff;0,2,45cb9b,46fa9c;1,2,88dc0c,89ff00;0,3,621ec4,6500c9;1,3,a52f35,a80928;0,4,7f71ed,8a7afc;1,4,c2825e,cd8b6a
axis_length_2_height_5x2|5|2|LocalContrast=1,15,1.5;|0|0,0,0b2549,001f38;1,0,4e36ba,4b35e2;2,0,91472b,a3480f;3,0,d4589c,ff5ac1;4,0,17690d,007000;0,1,287872,117261;1,1,6b89e3,6888ff;2,1,ae9a54,c09b38;3,1,f1abc5,ffadea;4,1,34bc36,0cc31a
finite_q11_overflow_2e6|9|5|LocalContrast=1,15,2e6;|1|0,0,0b2549,0b2549;1,0,4e36ba,4e36ba;2,0,91472b,91472b;3,0,d4589c,d4589c;4,0,17690d,17690d;5,0,5a7a7e,5a7a7e;6,0,9d8bef,9d8bef;7,0,e09c60,e09c60;8,0,23add1,23add1;0,1,287872,287872;1,1,6b89e3,6b89e3;2,1,ae9a54,ae9a54;3,1,f1abc5,f1abc5;4,1,34bc36,34bc36;5,1,77cda7,77cda7;6,1,bade18,bade18;7,1,fdef89,fdef89;8,1,4000fa,4000fa;0,2,45cb9b,45cb9b;1,2,88dc0c,88dc0c;2,2,cbed7d,cbed7d;3,2,0efeee,0efeee;4,2,510f5f,510f5f;5,2,9420d0,9420d0;6,2,d73141,d73141;7,2,1a42b2,1a42b2;8,2,5d5323,5d5323;0,3,621ec4,621ec4;1,3,a52f35,a52f35;2,3,e840a6,e840a6;3,3,2b5117,2b5117;4,3,6e6288,6e6288;5,3,b173f9,b173f9;6,3,f4846a,f4846a;7,3,3795db,3795db;8,3,7aa64c,7aa64c;0,4,7f71ed,7f71ed;1,4,c2825e,c2825e;2,4,0593cf,0593cf;3,4,48a440,48a440;4,4,8bb5b1,8bb5b1;5,4,cec622,cec622;6,4,11d793,11d793;7,4,54e804,54e804;8,4,97f975,97f975
trimmed_plus_float_9x5|9|5|LocalContrast=1, +1_5 , +1.5 ;|0|0,0,0b2549,000434;1,0,4e36ba,451bde;2,0,91472b,a63106;3,0,d4589c,ff48af;4,0,17690d,005e00;5,0,5a7a7e,49767c;6,0,9d8bef,af8fff;7,0,e09c60,ffa946;8,0,23add1,00c3ed;0,1,287872,0c7b6f;1,1,6b89e3,6e93ff;2,1,ae9a54,cfaa41;3,1,f1abc5,ffc2ea;4,1,34bc36,11da12;5,1,77cda7,74f4ba;6,1,bade18,daff00;7,1,fdef89,ffff88;8,1,4000fa,2600ff;0,2,45cb9b,32f3a7;1,2,88dc0c,96ff00;2,2,cbed7d,f8ff7b;3,2,0efeee,00ffff;4,2,510f5f,3c004f;5,2,9420d0,a100f9;6,2,d73141,ff0822;7,2,1a42b2,0022cc;8,2,5d5323,503c00;0,3,621ec4,5a00de;1,3,a52f35,be0809;2,3,e840a6,ff20b6;3,3,2b5117,053700;4,3,6e6288,694e8d;5,3,b173f9,ce66ff;6,3,f4846a,ff7d64;7,3,3795db,1796ff;8,3,7aa64c,7cae39;0,4,7f71ed,8470ff;1,4,c2825e,e98843;2,4,0593cf,009ef2;3,4,48a440,31b31e;4,4,8bb5b1,96c8cc;5,4,cec622,fadd00;6,4,11d793,00f2a4;7,4,54e804,43ff00;8,4,97f975,a8ff7b
leading_underscore_9x5|9|5|LocalContrast=1,_1,2.25;|1|0,0,0b2549,0b2549;1,0,4e36ba,4e36ba;2,0,91472b,91472b;3,0,d4589c,d4589c;4,0,17690d,17690d;5,0,5a7a7e,5a7a7e;6,0,9d8bef,9d8bef;7,0,e09c60,e09c60;8,0,23add1,23add1;0,1,287872,287872;1,1,6b89e3,6b89e3;2,1,ae9a54,ae9a54;3,1,f1abc5,f1abc5;4,1,34bc36,34bc36;5,1,77cda7,77cda7;6,1,bade18,bade18;7,1,fdef89,fdef89;8,1,4000fa,4000fa;0,2,45cb9b,45cb9b;1,2,88dc0c,88dc0c;2,2,cbed7d,cbed7d;3,2,0efeee,0efeee;4,2,510f5f,510f5f;5,2,9420d0,9420d0;6,2,d73141,d73141;7,2,1a42b2,1a42b2;8,2,5d5323,5d5323;0,3,621ec4,621ec4;1,3,a52f35,a52f35;2,3,e840a6,e840a6;3,3,2b5117,2b5117;4,3,6e6288,6e6288;5,3,b173f9,b173f9;6,3,f4846a,f4846a;7,3,3795db,3795db;8,3,7aa64c,7aa64c;0,4,7f71ed,7f71ed;1,4,c2825e,c2825e;2,4,0593cf,0593cf;3,4,48a440,48a440;4,4,8bb5b1,8bb5b1;5,4,cec622,cec622;6,4,11d793,11d793;7,4,54e804,54e804;8,4,97f975,97f975
trailing_underscore_9x5|9|5|LocalContrast=1,1_,2.25;|1|0,0,0b2549,0b2549;1,0,4e36ba,4e36ba;2,0,91472b,91472b;3,0,d4589c,d4589c;4,0,17690d,17690d;5,0,5a7a7e,5a7a7e;6,0,9d8bef,9d8bef;7,0,e09c60,e09c60;8,0,23add1,23add1;0,1,287872,287872;1,1,6b89e3,6b89e3;2,1,ae9a54,ae9a54;3,1,f1abc5,f1abc5;4,1,34bc36,34bc36;5,1,77cda7,77cda7;6,1,bade18,bade18;7,1,fdef89,fdef89;8,1,4000fa,4000fa;0,2,45cb9b,45cb9b;1,2,88dc0c,88dc0c;2,2,cbed7d,cbed7d;3,2,0efeee,0efeee;4,2,510f5f,510f5f;5,2,9420d0,9420d0;6,2,d73141,d73141;7,2,1a42b2,1a42b2;8,2,5d5323,5d5323;0,3,621ec4,621ec4;1,3,a52f35,a52f35;2,3,e840a6,e840a6;3,3,2b5117,2b5117;4,3,6e6288,6e6288;5,3,b173f9,b173f9;6,3,f4846a,f4846a;7,3,3795db,3795db;8,3,7aa64c,7aa64c;0,4,7f71ed,7f71ed;1,4,c2825e,c2825e;2,4,0593cf,0593cf;3,4,48a440,48a440;4,4,8bb5b1,8bb5b1;5,4,cec622,cec622;6,4,11d793,11d793;7,4,54e804,54e804;8,4,97f975,97f975
repeated_underscore_9x5|9|5|LocalContrast=1,1__5,2.25;|1|0,0,0b2549,0b2549;1,0,4e36ba,4e36ba;2,0,91472b,91472b;3,0,d4589c,d4589c;4,0,17690d,17690d;5,0,5a7a7e,5a7a7e;6,0,9d8bef,9d8bef;7,0,e09c60,e09c60;8,0,23add1,23add1;0,1,287872,287872;1,1,6b89e3,6b89e3;2,1,ae9a54,ae9a54;3,1,f1abc5,f1abc5;4,1,34bc36,34bc36;5,1,77cda7,77cda7;6,1,bade18,bade18;7,1,fdef89,fdef89;8,1,4000fa,4000fa;0,2,45cb9b,45cb9b;1,2,88dc0c,88dc0c;2,2,cbed7d,cbed7d;3,2,0efeee,0efeee;4,2,510f5f,510f5f;5,2,9420d0,9420d0;6,2,d73141,d73141;7,2,1a42b2,1a42b2;8,2,5d5323,5d5323;0,3,621ec4,621ec4;1,3,a52f35,a52f35;2,3,e840a6,e840a6;3,3,2b5117,2b5117;4,3,6e6288,6e6288;5,3,b173f9,b173f9;6,3,f4846a,f4846a;7,3,3795db,3795db;8,3,7aa64c,7aa64c;0,4,7f71ed,7f71ed;1,4,c2825e,c2825e;2,4,0593cf,0593cf;3,4,48a440,48a440;4,4,8bb5b1,8bb5b1;5,4,cec622,cec622;6,4,11d793,11d793;7,4,54e804,54e804;8,4,97f975,97f975
uppercase_nonfinite_9x5|9|5|LocalContrast=1,NAN,+Infinity;|0|0,0,0b2549,000434;1,0,4e36ba,451bde;2,0,91472b,a63106;3,0,d4589c,ff48af;4,0,17690d,005e00;5,0,5a7a7e,49767c;6,0,9d8bef,af8fff;7,0,e09c60,ffa946;8,0,23add1,00c3ed;0,1,287872,0c7b6f;1,1,6b89e3,6e93ff;2,1,ae9a54,cfaa41;3,1,f1abc5,ffc2ea;4,1,34bc36,11da12;5,1,77cda7,74f4ba;6,1,bade18,daff00;7,1,fdef89,ffff88;8,1,4000fa,2600ff;0,2,45cb9b,32f3a7;1,2,88dc0c,96ff00;2,2,cbed7d,f8ff7b;3,2,0efeee,00ffff;4,2,510f5f,3c004f;5,2,9420d0,a100f9;6,2,d73141,ff0822;7,2,1a42b2,0022cc;8,2,5d5323,503c00;0,3,621ec4,5a00de;1,3,a52f35,be0809;2,3,e840a6,ff20b6;3,3,2b5117,053700;4,3,6e6288,694e8d;5,3,b173f9,ce66ff;6,3,f4846a,ff7d64;7,3,3795db,1796ff;8,3,7aa64c,7cae39;0,4,7f71ed,8470ff;1,4,c2825e,e98843;2,4,0593cf,009ef2;3,4,48a440,31b31e;4,4,8bb5b1,96c8cc;5,4,cec622,fadd00;6,4,11d793,00f2a4;7,4,54e804,43ff00;8,4,97f975,a8ff7b
"###;

    fn tesztkep(szelesseg: u32, magassag: u32) -> RgbImage {
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            Rgb([
                ((67 * x + 29 * y + 11) % 256) as u8,
                ((17 * x + 83 * y + 37) % 256) as u8,
                ((113 * x + 41 * y + 73) % 256) as u8,
            ])
        })
    }

    fn parameterek(ertekek: &[&str]) -> Vec<String> {
        ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
    }

    fn rgb(hex: &str) -> [u8; 3] {
        let bajtok = hex.as_bytes();
        let mut szin = [0_u8; 3];
        for (index, csatorna) in szin.iter_mut().enumerate() {
            let par = bajtok.get(index * 2..index * 2 + 2).unwrap_or_default();
            let par = std::str::from_utf8(par).unwrap_or_default();
            *csatorna = u8::from_str_radix(par, 16).unwrap_or_default();
        }
        szin
    }

    #[test]
    fn teljes_picasapy_lanc_tablaja_bitre_egyezik() {
        let mut esetek = 0;
        let mut volt_fekete = false;
        let mut volt_feher = false;
        for sor in PICASAPY_ELVARASOK.lines().filter(|sor| !sor.is_empty() && !sor.starts_with('#')) {
            let mezok: Vec<_> = sor.splitn(6, '|').collect();
            assert_eq!(mezok.len(), 6, "hibás táblasor: {sor}");
            let szelesseg = mezok[1].parse::<u32>().unwrap_or_default();
            let magassag = mezok[2].parse::<u32>().unwrap_or_default();
            let bemenet = tesztkep(szelesseg, magassag);
            let kimenet = crate::alkalmaz(mezok[3], &bemenet).unwrap_or_default();
            if mezok[4] == "1" {
                assert_eq!(kimenet, bemenet, "a PicasaPy kihagyta: {}", mezok[0]);
            }
            for minta in mezok[5].split(';') {
                let adatok: Vec<_> = minta.split(',').collect();
                assert_eq!(adatok.len(), 4, "hibás pixelminta: {minta}");
                let x = adatok[0].parse::<u32>().unwrap_or_default();
                let y = adatok[1].parse::<u32>().unwrap_or_default();
                let bemeneti_szin = rgb(adatok[2]);
                let elvart = rgb(adatok[3]);
                assert_eq!(bemenet.get_pixel(x, y).0, bemeneti_szin, "bemenet: {} ({x},{y})", mezok[0]);
                assert_eq!(kimenet.get_pixel(x, y).0, elvart, "kimenet: {} ({x},{y})", mezok[0]);
                volt_fekete |= elvart.contains(&0);
                volt_feher |= elvart.contains(&255);
            }
            esetek += 1;
        }
        assert!(esetek >= 20, "kevés a futtatott PicasaPy-eset: {esetek}");
        assert!(volt_fekete && volt_feher, "a táblából hiányzik a telítési határ");

        let bemenet = tesztkep(9, 5);
        let reszleges = crate::lanc::ertelmez("LocalContrast=1,15;Invert=1;");
        assert!(reszleges.lepesek.is_empty());
        assert!(reszleges.elvagva.is_some());
        assert_eq!(crate::alkalmaz("LocalContrast=1,15;Invert=1;", &bemenet), Ok(bemenet));
    }

    #[test]
    fn hianyzo_es_nem_veges_parameterek_picasapy_alapertelmezeset_hasznaljak() {
        let kep = tesztkep(9, 5);
        let alap = alkalmaz(&kep, &[]);

        assert_eq!(alap.as_ref().map(|kimenet| kimenet.get_pixel(0, 0).0), Ok([0, 4, 52]));
        assert_eq!(alap, alkalmaz(&kep, &parameterek(&["15", "1.5"])));
        assert_eq!(alap, alkalmaz(&kep, &parameterek(&["nan", "inf"])));
    }

    #[test]
    fn ures_es_nem_szamszeru_parameternel_hibat_ad() {
        let kep = tesztkep(9, 5);

        for ertekek in [&["", "2.25"][..], &["15", ""][..], &["hiba", "2.25"][..], &["15", "hiba"][..]] {
            assert!(matches!(
                alkalmaz(&kep, &parameterek(ertekek)),
                Err(Hiba::HibasParameter { effekt, .. }) if effekt == "localcontrast"
            ));
        }
    }

    #[test]
    fn a_picasapy_minimum_sugarat_hasznalja_de_felul_nem_vagja_a_sugarat_vagy_erosseget() {
        let kis_kep = tesztkep(9, 5);
        assert_eq!(
            alkalmaz(&kis_kep, &parameterek(&["-4", "2.25"])),
            alkalmaz(&kis_kep, &parameterek(&["1.3", "2.25"]))
        );
        assert_ne!(
            alkalmaz(&kis_kep, &parameterek(&["15", "6"])),
            alkalmaz(&kis_kep, &parameterek(&["15", "3"]))
        );

        let iso_kep = tesztkep(101, 99);
        assert_ne!(
            alkalmaz(&iso_kep, &parameterek(&["55", "2.25"])),
            alkalmaz(&iso_kep, &parameterek(&["40", "2.25"]))
        );
    }

}
