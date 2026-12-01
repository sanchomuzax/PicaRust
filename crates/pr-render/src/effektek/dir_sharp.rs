// A PicasaPy 0740144f teljes láncából mért dir_sharp táblája.
// Újragenerálás a PicasaPy gyökeréből, a CASES lista önállóan felsorol minden sort:
// PYTHONPATH=src python3 - 2>/dev/null <<'PY'
// import csv, sys
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// CASES = [
//  ("alap_odd_5x3",5,3,"dir_sharp=1;"),
//  ("direct_defaults_both",5,3,"dir_sharp=1;"),
//  ("direct_missing_vertical",9,7,"dir_sharp=1,0.5;"),
//  ("x5_negativ_elesitesi_osszeg_9x7",9,7,"dir_sharp=1,0.5,0.5;"),
//  ("paros_10x8",10,8,"dir_sharp=1,-0.75,0.25;"),
//  ("hatar_alatt_15",15,15,"dir_sharp=1,0.75,-0.25;"),
//  ("hataron_16",16,16,"dir_sharp=1,0.75,-0.25;"),
//  ("1xn",1,33,"dir_sharp=1,0.25,1;"),
//  ("nx1",33,1,"dir_sharp=1,-1,0.5;"),
//  ("nemnegyzet_257x131",257,131,"dir_sharp=1,0.3333333333333333,0.6666666666666666;"),
//  ("kerekites_0_1_0_7",17,33,"dir_sharp=1,0.1,0.7;"),
//  ("hataron_kivul",17,9,"dir_sharp=1,2,-2;"),
//  ("half_anchor_tie",3,1,"dir_sharp=1,0.00390625,0;"),
//  ("ures_vizszintes",9,7,"dir_sharp=1,,0.5;"),
//  ("ures_fuggoleges",9,7,"dir_sharp=1,0.5,;"),
//  ("nem_szam",9,7,"dir_sharp=1,rossz,0.5;"),
//  ("nan",9,7,"dir_sharp=1,nan,0.5;"),
//  ("vegtelen_vagva",9,7,"dir_sharp=1,inf,-inf;"),
//  ("hianyzo_param",9,7,"dir_sharp=1,0.5;"),
//  ("folos_param",9,7,"dir_sharp=1,0.5,0.5,1;"),
//  ("nagy_1500x1001",1500,1001,"dir_sharp=1,0.1,0.7;"),
//  ("nullas_horgony_felgyules_9x3",9,3,"dir_sharp=1,0.0078124995,0;"),
// ]
// def source(width,height,name):
//  yy,xx=np.indices((height,width),dtype=np.uint32)
//  image=np.empty((height,width,3),dtype=np.uint8)
//  image[...,0]=(xx*43+yy*17+13)%256; image[...,1]=(xx*19+yy*71+47)%256
//  image[...,2]=(xx*83+yy*29+101)%256
//  if width and height: image[0,0]=(0,0,0); image[-1,-1]=(255,255,255)
//  if name=="half_anchor_tie": image[0,:,:]=np.array([[255]*3,[50]*3,[255]*3],dtype=np.uint8)
//  if name=="nullas_horgony_felgyules_9x3": image[:]=(255,255,255); image[:,-1]=(50,50,50)
//  return image
// def digest(image):
//  fnv=0xcbf29ce484222325; weighted=0
//  for index,value in enumerate(image.tobytes()):
//   fnv=((fnv^value)*0x100000001b3)&0xffffffffffffffff
//   weighted=(weighted+(index+1)*value)&0xffffffffffffffff
//  return f"{fnv:016x}",f"{weighted:016x}"
// writer=csv.writer(sys.stdout,delimiter="|",lineterminator="\n")
// writer.writerow(("eset","szelesseg","magassag","lanc","merce","mintak","fnv","sulyozott"))
// for name,width,height,chain in CASES:
//  original=source(width,height,name); parsed=tuple(parse_filters(chain))
//  count=len(parsed[0].params)-1
//  if name.startswith("direct_"):
//   output=apply_filters(original.copy(),parsed)[0]; mode="kezelo"
//  elif count!=2: output=original.copy(); mode="picarust-arity"
//  else: output=apply_filters(original.copy(),parsed)[0]; mode="picasapy"
//  if width*height<=64: points=[(x,y) for y in range(height) for x in range(width)]
//  else:
//   points=sorted({(0,0),(1,1),(width//2,height//2),(width-1,height-1),
//    (width-1,0),(0,height-1),(width//2-1,height//2),(width//2+1,height//2)},
//    key=lambda point:(point[1],point[0]))
//  samples=";".join(f"{x},{y},{bytes(original[y,x]).hex()},{bytes(output[y,x]).hex()}" for x,y in points)
//  fnv,weighted=digest(output)
//  writer.writerow((name,width,height,chain,mode,samples,fnv,weighted))
// PY

pub const NEV: &str = "dir_sharp";
pub const LANC_NEV: &str = "dir_sharp";

const ELMOSAS_SUGAR_OSZTO: u32 = 8;
const CSUSZKA_MINIMUM: f64 = -1.0;
const CSUSZKA_MAXIMUM: f64 = 1.0;

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let (horizontal, vertical) =
        super::_effekt_dir_tint::irany_parameterek(parameterek, NEV)?;
    if kep.width() == 0 || kep.height() == 0 {
        return Ok(kep.clone());
    }
    if horizontal.is_nan() || vertical.is_nan() {
        return Ok(kep.clone());
    }

    let horizontal = horizontal.clamp(CSUSZKA_MINIMUM, CSUSZKA_MAXIMUM) as f32;
    let vertical = vertical.clamp(CSUSZKA_MINIMUM, CSUSZKA_MAXIMUM) as f32;
    let kozeppont_x = super::_effekt_dir_tint::kozeppont(kep.width(), 0.5, "x")?;
    let kozeppont_y = super::_effekt_dir_tint::kozeppont(kep.height(), 0.5, "y")?;
    let x_rampa = super::_effekt_dir_tint::tengelyrampa(kep.width(), horizontal, kozeppont_x);
    let y_rampa = super::_effekt_dir_tint::tengelyrampa(kep.height(), vertical, kozeppont_y);
    let horgony = super::_effekt_dir_tint::tengelyrampa_suly(horizontal.abs(), vertical.abs());
    let sugar = f64::from((kep.width().min(kep.height()) / ELMOSAS_SUGAR_OSZTO).max(1));
    let mut elmosott = kep.clone();
    super::_effekt_glow::elmosas(&mut elmosott, sugar);

    let mut eredmeny = kep.clone();
    for (x, y, pixel) in eredmeny.enumerate_pixels_mut() {
        let irany_suly = super::_effekt_dir_tint::tengelyrampa_suly(
            x_rampa[x as usize],
            y_rampa[y as usize],
        );
        let erosseg = (horgony + irany_suly) * 2;
        if erosseg > 0 {
            *pixel = super::_effekt_unsharp::unsharp_keveres_pixel(
                kep.get_pixel(x, y),
                elmosott.get_pixel(x, y),
                erosseg,
            );
        }
    }
    Ok(eredmeny)
}

#[cfg(test)]
mod tesztek {
    use super::alkalmaz;
    use image::{Rgb, RgbImage};

    const PICASAPY_ELVARASOK: &str = r#"
eset|szelesseg|magassag|lanc|merce|mintak|fnv|sulyozott
alap_odd_5x3|5|3|dir_sharp=1;|picarust-arity|0,0,000000,000000;1,0,3842b8,3842b8;2,0,63550b,63550b;3,0,8e685e,8e685e;4,0,b97bb1,b97bb1;0,1,1e7682,1e7682;1,1,4989d5,4989d5;2,1,749c28,749c28;3,1,9faf7b,9faf7b;4,1,cac2ce,cac2ce;0,2,2fbd9f,2fbd9f;1,2,5ad0f2,5ad0f2;2,2,85e345,85e345;3,2,b0f698,b0f698;4,2,ffffff,ffffff|feb85540fc01f512|00000000000292ca
direct_defaults_both|5|3|dir_sharp=1;|kezelo|0,0,000000,000000;1,0,3842b8,3842b8;2,0,63550b,63550b;3,0,8e685e,8e685e;4,0,b97bb1,b97bb1;0,1,1e7682,1e7682;1,1,4989d5,4989d5;2,1,749c28,749c28;3,1,9faf7b,9faf7b;4,1,cac2ce,cac2ce;0,2,2fbd9f,2fbd9f;1,2,5ad0f2,5ad0f2;2,2,85e345,85e345;3,2,b0f698,b0f698;4,2,ffffff,ffffff|feb85540fc01f512|00000000000292ca
direct_missing_vertical|9|7|dir_sharp=1,0.5;|kezelo|0,0,000000,000000;1,0,3842b8,363fc2;2,0,63550b,625100;3,0,8e685e,95635a;4,0,b97bb1,d27ad1;5,0,e48e04,ff9100;6,0,0fa157,00aa40;7,0,3ab4aa,1acac6;8,0,65c7fd,67f3ff;0,1,1e7682,1e7682;1,1,4989d5,478ce1;2,1,749c28,76a517;3,1,9faf7b,aac07e;4,1,cac2ce,eae1f9;5,1,f5d521,ffff00;6,1,20e874,00ff73;7,1,4bfbc7,36ffff;8,1,760e1a,820000;0,2,2fbd9f,2fbd9f;1,2,5ad0f2,59dbff;2,2,85e345,89fc38;3,2,b0f698,bfffa2;4,2,db09eb,ff00ff;5,2,061c3e,00001e;6,2,312f91,0a00a3;7,2,5c42e4,510cff;8,2,875537,9c2c00;0,3,4004bc,4004bc;1,3,6b170f,6b0c01;2,3,962a62,9b185c;3,3,c13db5,d428cb;4,3,ec5008,ff3e00;5,3,17635b,00554e;6,3,4276ae,2472d8;7,3,6d8901,699000;8,3,989c54,b4b338;0,4,514bd9,514bd9;1,4,7c5e2c,7d5a21;2,4,a7717f,ae6d7f;3,4,d284d2,ea85f1;4,4,fd9725,ffa300;5,4,28aa78,00c37a;6,4,53bdcb,3deaff;7,4,7ed01e,80ff00;8,4,a9e371,caff6d;0,5,6292f6,6292f6;1,5,8da549,8fa742;2,5,b8b89c,c2c2a2;3,5,e3cbef,ffe4ff;4,5,0ede42,00ff28;5,5,39f195,17ffa5;6,5,6404e8,5800ff;7,5,8f173b,9a0008;8,5,ba2a8e,e2009e;0,6,73d913,73d913;1,6,9eec66,a1f664;2,6,c9ffb9,d6ffc9;3,6,f4120c,ff0000;4,6,1f255f,000056;5,6,4a38b2,3111d6;6,6,754b05,712f00;7,6,a05e58,b2473d;8,6,ffffff,ffffff|d53943d377374c73|0000000000231fb6
x5_negativ_elesitesi_osszeg_9x7|9|7|dir_sharp=1,0.5,0.5;|picasapy|0,0,000000,000000;1,0,3842b8,363fc2;2,0,63550b,625100;3,0,8e685e,95635a;4,0,b97bb1,d27ad1;5,0,e48e04,ff9100;6,0,0fa157,00aa40;7,0,3ab4aa,1acac6;8,0,65c7fd,67f3ff;0,1,1e7682,197a85;1,1,4989d5,4691f1;2,1,749c28,77ab0c;3,1,9faf7b,afc87f;4,1,cac2ce,f5ecff;5,1,f5d521,ffff00;6,1,20e874,00ff73;7,1,4bfbc7,32ffff;8,1,760e1a,830000;0,2,2fbd9f,26d7a9;1,2,5ad0f2,58f9ff;2,2,85e345,8eff28;3,2,b0f698,cdffac;4,2,db09eb,ff00ff;5,2,061c3e,00000d;6,2,312f91,0000aa;7,2,5c42e4,4d00ff;8,2,875537,a21e00;0,3,4004bc,3500d5;1,3,6b170f,6c0000;2,3,962a62,a70052;3,3,c13db5,ee0be9;4,3,ec5008,ff2c00;5,3,17635b,004b44;6,3,4276ae,106ff5;7,3,6d8901,679400;8,3,989c54,c2be2a;0,4,514bd9,4632ff;1,4,7c5e2c,824900;2,4,a7717f,c3657f;3,4,d284d2,ff89ff;4,4,fd9725,ffb200;5,4,28aa78,00dd7d;6,4,53bdcb,29ffff;7,4,7ed01e,82ff00;8,4,a9e371,dfff6a;0,5,6292f6,5a99ff;1,5,8da549,9cbb14;2,5,b8b89c,e6e4b9;3,5,e3cbef,ffffff;4,5,0ede42,00ff00;5,5,39f195,00ffbc;6,5,6404e8,4a00ff;7,5,8f173b,a50000;8,5,ba2a8e,ff00ab;0,6,73d913,74ff00;1,6,9eec66,bcff57;2,6,c9ffb9,ffffff;3,6,f4120c,ff0000;4,6,1f255f,000045;5,6,4a38b2,0900ff;6,6,754b05,6c0a00;7,6,a05e58,c72d1f;8,6,ffffff,ffffff|47066c95fc0fdcb2|0000000000239542
paros_10x8|10|8|dir_sharp=1,-0.75,0.25;|picasapy|0,0,000000,000000;9,0,90da50,92e248;1,1,4989d5,3ab4ff;4,4,fd9725,ffb300;5,4,28aa78,00d278;6,4,53bdcb,36edff;0,7,842030,930000;9,7,ffffff,ffffff|1292cd926f0144dd|00000000003b90ff
hatar_alatt_15|15|15|dir_sharp=1,0.75,-0.25;|picasapy|0,0,000000,000000;14,0,6739ef,6909ff;1,1,4989d5,439aff;6,7,869222,8ba100;7,7,b1a575,d7c571;8,7,dcb8c8,ffecff;0,14,fb11fb,fb10fb;14,14,ffffff,ffffff|ac6d41902fc03d68|0000000001c9cc92
hataron_16|16|16|dir_sharp=1,0.75,-0.25;|picasapy|0,0,000000,000000;15,0,924c42,bb2700;1,1,4989d5,429dff;7,8,c2ec92,f8ffa5;8,8,edffe5,ffffff;9,8,181238,000000;0,15,0c5818,085714;15,15,ffffff,ffffff|ebe55195b716920f|0000000002430ca4
1xn|1|33|dir_sharp=1,0.25,1;|picasapy|0,0,000000,000000;0,1,1e7682,1d7884;0,2,2fbd9f,2fc8a2;0,3,4004bc,4000c2;0,4,514bd9,5145e6;0,5,6292f6,629aff;0,6,73d913,73f900;0,7,842030,84001b;0,8,95674d,965c41;0,9,a6ae6a,a8be64;0,10,b7f587,bcff87;0,11,c83ca4,d30cac;0,12,d983c1,ee83d4;0,13,eacade,ffffff;0,14,fb11fb,ff00ff;0,15,0c5818,004000;0,16,1d9f35,00bb06;0,17,2ee652,12ff3a;0,18,3f2d6f,2f0068;0,19,50748c,477595;0,20,61bba9,5dffc7;0,21,7202c6,7000ff;0,22,8349e3,8422ff;0,23,949000,96b200;0,24,a5d71d,acff00;0,25,b61e3a,c20011;0,26,c76557,dc3c41;0,27,d8ac74,ffd66b;0,28,e9f391,ffff91;0,29,fa3aae,ff00b7;0,30,0b81cb,004cdf;0,31,1cc8e8,00e8ff;0,32,ffffff,ffffff|41157efa0d62b889|00000000000aa502
nx1|33|1|dir_sharp=1,-1,0.5;|picasapy|0,0,000000,000000;1,0,3842b8,2e55ff;2,0,63550b,736200;3,0,8e685e,bb7168;4,0,b97bb1,ff83ff;5,0,e48e04,ff9800;6,0,0fa157,00b130;7,0,3ab4aa,00cdd7;8,0,65c7fd,54f2ff;9,0,90da50,a4ff00;10,0,bbeda3,f7ffab;11,0,e600f6,ff00ff;12,0,111349,000000;13,0,3c269c,0a079e;14,0,6739ef,5929ff;15,0,924c42,a04400;16,0,bd5f95,e95c96;17,0,e872e8,ff72ff;18,0,13853b,008600;19,0,3e988e,1b9c8e;20,0,69abe1,60b1ff;21,0,94be34,9dc900;22,0,bfd187,dae387;23,0,eae4da,ffffff;24,0,15f72d,00ff07;25,0,400a80,2d0080;26,0,6b1dd3,660aef;27,0,963026,99270d;28,0,c14379,cb3e78;29,0,ec56cc,fb53d8;30,0,17691f,0a6713;31,0,427c72,3d7a70;32,0,ffffff,ffffff|36f95dc9f841adb9|000000000009e312
nemnegyzet_257x131|257|131|dir_sharp=1,0.3333333333333333,0.6666666666666666;|picasapy|0,0,000000,000000;256,0,0d2f65,000056;1,1,4989d5,4889d6;127,65,b3a3ef,e9c9ff;128,65,deb642,ffef06;129,65,09c995,00ffac;0,130,af3d1f,f20000;256,130,ffffff,ffffff|62e4cd53e1fc2048|000000987fe2b760
kerekites_0_1_0_7|17|33|dir_sharp=1,0.1,0.7;|picasapy|0,0,000000,000000;16,0,bd5f95,c65d97;1,1,4989d5,488ada;7,16,4a247a,24007a;8,16,7537cd,6d00ff;9,16,a04a20,b62200;0,32,2d0f05,000000;16,32,ffffff,ffffff|bc64e8e2a6e9e3d9|000000000ae54948
hataron_kivul|17|9|dir_sharp=1,2,-2;|picasapy|0,0,000000,000000;16,0,bd5f95,ff43c1;1,1,4989d5,36c3ff;7,4,7ed01e,7cff00;8,4,a9e371,e1ff5b;9,4,d4f6c4,ffffff;0,8,95674d,95674d;16,8,ffffff,ffffff|e5c0fe60f0c52e4c|0000000000d3a613
half_anchor_tie|3|1|dir_sharp=1,0.00390625,0;|picasapy|0,0,ffffff,ffffff;1,0,323232,323232;2,0,ffffff,ffffff|e49762dc79a591d9|00000000000020d0
ures_vizszintes|9|7|dir_sharp=1,,0.5;|picasapy|0,0,000000,000000;1,0,3842b8,3842b8;2,0,63550b,63550b;3,0,8e685e,8e685e;4,0,b97bb1,b97bb1;5,0,e48e04,e48e04;6,0,0fa157,0fa157;7,0,3ab4aa,3ab4aa;8,0,65c7fd,65c7fd;0,1,1e7682,1e7682;1,1,4989d5,4989d5;2,1,749c28,749c28;3,1,9faf7b,9faf7b;4,1,cac2ce,cac2ce;5,1,f5d521,f5d521;6,1,20e874,20e874;7,1,4bfbc7,4bfbc7;8,1,760e1a,760e1a;0,2,2fbd9f,2fbd9f;1,2,5ad0f2,5ad0f2;2,2,85e345,85e345;3,2,b0f698,b0f698;4,2,db09eb,db09eb;5,2,061c3e,061c3e;6,2,312f91,312f91;7,2,5c42e4,5c42e4;8,2,875537,875537;0,3,4004bc,4004bc;1,3,6b170f,6b170f;2,3,962a62,962a62;3,3,c13db5,c13db5;4,3,ec5008,ec5008;5,3,17635b,17635b;6,3,4276ae,4276ae;7,3,6d8901,6d8901;8,3,989c54,989c54;0,4,514bd9,514bd9;1,4,7c5e2c,7c5e2c;2,4,a7717f,a7717f;3,4,d284d2,d284d2;4,4,fd9725,fd9725;5,4,28aa78,28aa78;6,4,53bdcb,53bdcb;7,4,7ed01e,7ed01e;8,4,a9e371,a9e371;0,5,6292f6,6292f6;1,5,8da549,8da549;2,5,b8b89c,b8b89c;3,5,e3cbef,e3cbef;4,5,0ede42,0ede42;5,5,39f195,39f195;6,5,6404e8,6404e8;7,5,8f173b,8f173b;8,5,ba2a8e,ba2a8e;0,6,73d913,73d913;1,6,9eec66,9eec66;2,6,c9ffb9,c9ffb9;3,6,f4120c,f4120c;4,6,1f255f,1f255f;5,6,4a38b2,4a38b2;6,6,754b05,754b05;7,6,a05e58,a05e58;8,6,ffffff,ffffff|892b85909f8e502e|0000000000233fa6
ures_fuggoleges|9|7|dir_sharp=1,0.5,;|picasapy|0,0,000000,000000;1,0,3842b8,3842b8;2,0,63550b,63550b;3,0,8e685e,8e685e;4,0,b97bb1,b97bb1;5,0,e48e04,e48e04;6,0,0fa157,0fa157;7,0,3ab4aa,3ab4aa;8,0,65c7fd,65c7fd;0,1,1e7682,1e7682;1,1,4989d5,4989d5;2,1,749c28,749c28;3,1,9faf7b,9faf7b;4,1,cac2ce,cac2ce;5,1,f5d521,f5d521;6,1,20e874,20e874;7,1,4bfbc7,4bfbc7;8,1,760e1a,760e1a;0,2,2fbd9f,2fbd9f;1,2,5ad0f2,5ad0f2;2,2,85e345,85e345;3,2,b0f698,b0f698;4,2,db09eb,db09eb;5,2,061c3e,061c3e;6,2,312f91,312f91;7,2,5c42e4,5c42e4;8,2,875537,875537;0,3,4004bc,4004bc;1,3,6b170f,6b170f;2,3,962a62,962a62;3,3,c13db5,c13db5;4,3,ec5008,ec5008;5,3,17635b,17635b;6,3,4276ae,4276ae;7,3,6d8901,6d8901;8,3,989c54,989c54;0,4,514bd9,514bd9;1,4,7c5e2c,7c5e2c;2,4,a7717f,a7717f;3,4,d284d2,d284d2;4,4,fd9725,fd9725;5,4,28aa78,28aa78;6,4,53bdcb,53bdcb;7,4,7ed01e,7ed01e;8,4,a9e371,a9e371;0,5,6292f6,6292f6;1,5,8da549,8da549;2,5,b8b89c,b8b89c;3,5,e3cbef,e3cbef;4,5,0ede42,0ede42;5,5,39f195,39f195;6,5,6404e8,6404e8;7,5,8f173b,8f173b;8,5,ba2a8e,ba2a8e;0,6,73d913,73d913;1,6,9eec66,9eec66;2,6,c9ffb9,c9ffb9;3,6,f4120c,f4120c;4,6,1f255f,1f255f;5,6,4a38b2,4a38b2;6,6,754b05,754b05;7,6,a05e58,a05e58;8,6,ffffff,ffffff|892b85909f8e502e|0000000000233fa6
nem_szam|9|7|dir_sharp=1,rossz,0.5;|picasapy|0,0,000000,000000;1,0,3842b8,3842b8;2,0,63550b,63550b;3,0,8e685e,8e685e;4,0,b97bb1,b97bb1;5,0,e48e04,e48e04;6,0,0fa157,0fa157;7,0,3ab4aa,3ab4aa;8,0,65c7fd,65c7fd;0,1,1e7682,1e7682;1,1,4989d5,4989d5;2,1,749c28,749c28;3,1,9faf7b,9faf7b;4,1,cac2ce,cac2ce;5,1,f5d521,f5d521;6,1,20e874,20e874;7,1,4bfbc7,4bfbc7;8,1,760e1a,760e1a;0,2,2fbd9f,2fbd9f;1,2,5ad0f2,5ad0f2;2,2,85e345,85e345;3,2,b0f698,b0f698;4,2,db09eb,db09eb;5,2,061c3e,061c3e;6,2,312f91,312f91;7,2,5c42e4,5c42e4;8,2,875537,875537;0,3,4004bc,4004bc;1,3,6b170f,6b170f;2,3,962a62,962a62;3,3,c13db5,c13db5;4,3,ec5008,ec5008;5,3,17635b,17635b;6,3,4276ae,4276ae;7,3,6d8901,6d8901;8,3,989c54,989c54;0,4,514bd9,514bd9;1,4,7c5e2c,7c5e2c;2,4,a7717f,a7717f;3,4,d284d2,d284d2;4,4,fd9725,fd9725;5,4,28aa78,28aa78;6,4,53bdcb,53bdcb;7,4,7ed01e,7ed01e;8,4,a9e371,a9e371;0,5,6292f6,6292f6;1,5,8da549,8da549;2,5,b8b89c,b8b89c;3,5,e3cbef,e3cbef;4,5,0ede42,0ede42;5,5,39f195,39f195;6,5,6404e8,6404e8;7,5,8f173b,8f173b;8,5,ba2a8e,ba2a8e;0,6,73d913,73d913;1,6,9eec66,9eec66;2,6,c9ffb9,c9ffb9;3,6,f4120c,f4120c;4,6,1f255f,1f255f;5,6,4a38b2,4a38b2;6,6,754b05,754b05;7,6,a05e58,a05e58;8,6,ffffff,ffffff|892b85909f8e502e|0000000000233fa6
nan|9|7|dir_sharp=1,nan,0.5;|picasapy|0,0,000000,000000;1,0,3842b8,3842b8;2,0,63550b,63550b;3,0,8e685e,8e685e;4,0,b97bb1,b97bb1;5,0,e48e04,e48e04;6,0,0fa157,0fa157;7,0,3ab4aa,3ab4aa;8,0,65c7fd,65c7fd;0,1,1e7682,1e7682;1,1,4989d5,4989d5;2,1,749c28,749c28;3,1,9faf7b,9faf7b;4,1,cac2ce,cac2ce;5,1,f5d521,f5d521;6,1,20e874,20e874;7,1,4bfbc7,4bfbc7;8,1,760e1a,760e1a;0,2,2fbd9f,2fbd9f;1,2,5ad0f2,5ad0f2;2,2,85e345,85e345;3,2,b0f698,b0f698;4,2,db09eb,db09eb;5,2,061c3e,061c3e;6,2,312f91,312f91;7,2,5c42e4,5c42e4;8,2,875537,875537;0,3,4004bc,4004bc;1,3,6b170f,6b170f;2,3,962a62,962a62;3,3,c13db5,c13db5;4,3,ec5008,ec5008;5,3,17635b,17635b;6,3,4276ae,4276ae;7,3,6d8901,6d8901;8,3,989c54,989c54;0,4,514bd9,514bd9;1,4,7c5e2c,7c5e2c;2,4,a7717f,a7717f;3,4,d284d2,d284d2;4,4,fd9725,fd9725;5,4,28aa78,28aa78;6,4,53bdcb,53bdcb;7,4,7ed01e,7ed01e;8,4,a9e371,a9e371;0,5,6292f6,6292f6;1,5,8da549,8da549;2,5,b8b89c,b8b89c;3,5,e3cbef,e3cbef;4,5,0ede42,0ede42;5,5,39f195,39f195;6,5,6404e8,6404e8;7,5,8f173b,8f173b;8,5,ba2a8e,ba2a8e;0,6,73d913,73d913;1,6,9eec66,9eec66;2,6,c9ffb9,c9ffb9;3,6,f4120c,f4120c;4,6,1f255f,1f255f;5,6,4a38b2,4a38b2;6,6,754b05,754b05;7,6,a05e58,a05e58;8,6,ffffff,ffffff|892b85909f8e502e|0000000000233fa6
vegtelen_vagva|9|7|dir_sharp=1,inf,-inf;|picasapy|0,0,000000,000000;1,0,3842b8,1419ff;2,0,63550b,602d00;3,0,8e685e,c24945;4,0,b97bb1,ff75ff;5,0,e48e04,ff9e00;6,0,0fa157,00ce00;7,0,3ab4aa,00ffff;8,0,65c7fd,6dffff;0,1,1e7682,009ea6;1,1,4989d5,37c2ff;2,1,749c28,85e900;3,1,9faf7b,e7ff90;4,1,cac2ce,ffffff;5,1,f5d521,ffff00;6,1,20e874,00ff70;7,1,4bfbc7,00ffff;8,1,760e1a,a10000;0,2,2fbd9f,0dffc7;1,2,5ad0f2,55ffff;2,2,85e345,a2ff00;3,2,b0f698,ffffd4;4,2,db09eb,ff00ff;5,2,061c3e,000000;6,2,312f91,0000d4;7,2,5c42e4,3700ff;8,2,875537,cc0000;0,3,4004bc,2b00ee;1,3,6b170f,6d0000;2,3,962a62,b80042;3,3,c13db5,ff00ff;4,3,ec5008,ff0800;5,3,17635b,00332e;6,3,4276ae,0069ff;7,3,6d8901,629e00;8,3,989c54,ebe000;0,4,514bd9,4632ff;1,4,7c5e2c,834600;2,4,a7717f,cb6180;3,4,d284d2,ff8bff;4,4,fd9725,ffbf00;5,4,28aa78,00f67f;6,4,53bdcb,14ffff;7,4,7ed01e,85ff00;8,4,a9e371,ffff66;0,5,6292f6,5e95ff;1,5,8da549,96b228;2,5,b8b89c,dbdab2;3,5,e3cbef,ffffff;4,5,0ede42,00ff00;5,5,39f195,00ffbf;6,5,6404e8,4600ff;7,5,8f173b,aa0000;8,5,ba2a8e,ff00b3;0,6,73d913,73d913;1,6,9eec66,a4ff62;2,6,c9ffb9,e4ffd9;3,6,f4120c,ff0000;4,6,1f255f,00004e;5,6,4a38b2,1800fb;6,6,754b05,6d1300;7,6,a05e58,c43023;8,6,ffffff,ffffff|7debf1fa80a81722|000000000023d354
hianyzo_param|9|7|dir_sharp=1,0.5;|picarust-arity|0,0,000000,000000;1,0,3842b8,3842b8;2,0,63550b,63550b;3,0,8e685e,8e685e;4,0,b97bb1,b97bb1;5,0,e48e04,e48e04;6,0,0fa157,0fa157;7,0,3ab4aa,3ab4aa;8,0,65c7fd,65c7fd;0,1,1e7682,1e7682;1,1,4989d5,4989d5;2,1,749c28,749c28;3,1,9faf7b,9faf7b;4,1,cac2ce,cac2ce;5,1,f5d521,f5d521;6,1,20e874,20e874;7,1,4bfbc7,4bfbc7;8,1,760e1a,760e1a;0,2,2fbd9f,2fbd9f;1,2,5ad0f2,5ad0f2;2,2,85e345,85e345;3,2,b0f698,b0f698;4,2,db09eb,db09eb;5,2,061c3e,061c3e;6,2,312f91,312f91;7,2,5c42e4,5c42e4;8,2,875537,875537;0,3,4004bc,4004bc;1,3,6b170f,6b170f;2,3,962a62,962a62;3,3,c13db5,c13db5;4,3,ec5008,ec5008;5,3,17635b,17635b;6,3,4276ae,4276ae;7,3,6d8901,6d8901;8,3,989c54,989c54;0,4,514bd9,514bd9;1,4,7c5e2c,7c5e2c;2,4,a7717f,a7717f;3,4,d284d2,d284d2;4,4,fd9725,fd9725;5,4,28aa78,28aa78;6,4,53bdcb,53bdcb;7,4,7ed01e,7ed01e;8,4,a9e371,a9e371;0,5,6292f6,6292f6;1,5,8da549,8da549;2,5,b8b89c,b8b89c;3,5,e3cbef,e3cbef;4,5,0ede42,0ede42;5,5,39f195,39f195;6,5,6404e8,6404e8;7,5,8f173b,8f173b;8,5,ba2a8e,ba2a8e;0,6,73d913,73d913;1,6,9eec66,9eec66;2,6,c9ffb9,c9ffb9;3,6,f4120c,f4120c;4,6,1f255f,1f255f;5,6,4a38b2,4a38b2;6,6,754b05,754b05;7,6,a05e58,a05e58;8,6,ffffff,ffffff|892b85909f8e502e|0000000000233fa6
folos_param|9|7|dir_sharp=1,0.5,0.5,1;|picarust-arity|0,0,000000,000000;1,0,3842b8,3842b8;2,0,63550b,63550b;3,0,8e685e,8e685e;4,0,b97bb1,b97bb1;5,0,e48e04,e48e04;6,0,0fa157,0fa157;7,0,3ab4aa,3ab4aa;8,0,65c7fd,65c7fd;0,1,1e7682,1e7682;1,1,4989d5,4989d5;2,1,749c28,749c28;3,1,9faf7b,9faf7b;4,1,cac2ce,cac2ce;5,1,f5d521,f5d521;6,1,20e874,20e874;7,1,4bfbc7,4bfbc7;8,1,760e1a,760e1a;0,2,2fbd9f,2fbd9f;1,2,5ad0f2,5ad0f2;2,2,85e345,85e345;3,2,b0f698,b0f698;4,2,db09eb,db09eb;5,2,061c3e,061c3e;6,2,312f91,312f91;7,2,5c42e4,5c42e4;8,2,875537,875537;0,3,4004bc,4004bc;1,3,6b170f,6b170f;2,3,962a62,962a62;3,3,c13db5,c13db5;4,3,ec5008,ec5008;5,3,17635b,17635b;6,3,4276ae,4276ae;7,3,6d8901,6d8901;8,3,989c54,989c54;0,4,514bd9,514bd9;1,4,7c5e2c,7c5e2c;2,4,a7717f,a7717f;3,4,d284d2,d284d2;4,4,fd9725,fd9725;5,4,28aa78,28aa78;6,4,53bdcb,53bdcb;7,4,7ed01e,7ed01e;8,4,a9e371,a9e371;0,5,6292f6,6292f6;1,5,8da549,8da549;2,5,b8b89c,b8b89c;3,5,e3cbef,e3cbef;4,5,0ede42,0ede42;5,5,39f195,39f195;6,5,6404e8,6404e8;7,5,8f173b,8f173b;8,5,ba2a8e,ba2a8e;0,6,73d913,73d913;1,6,9eec66,9eec66;2,6,c9ffb9,c9ffb9;3,6,f4120c,f4120c;4,6,1f255f,1f255f;5,6,4a38b2,4a38b2;6,6,754b05,754b05;7,6,a05e58,a05e58;8,6,ffffff,ffffff|892b85909f8e502e|0000000000233fa6
nagy_1500x1001|1500|1001|dir_sharp=1,0.1,0.7;|picasapy|0,0,000000,000000;1499,0,d67066,e76d61;1,1,4989d5,4989d5;749,500,1072e0,0069ff;750,500,3b8533,068b00;751,500,669886,53ad8d;0,1000,7587ad,6b94ee;1499,1000,ffffff,ffffff|8045bc2bcad336d6|0004a211eb072b6f
nullas_horgony_felgyules_9x3|9|3|dir_sharp=1,0.0078124995,0;|picasapy|0,0,ffffff,ffffff;1,0,ffffff,ffffff;2,0,ffffff,ffffff;3,0,ffffff,ffffff;4,0,ffffff,ffffff;5,0,ffffff,ffffff;6,0,ffffff,ffffff;7,0,ffffff,ffffff;8,0,323232,313131;0,1,ffffff,ffffff;1,1,ffffff,ffffff;2,1,ffffff,ffffff;3,1,ffffff,ffffff;4,1,ffffff,ffffff;5,1,ffffff,ffffff;6,1,ffffff,ffffff;7,1,ffffff,ffffff;8,1,323232,313131;0,2,ffffff,ffffff;1,2,ffffff,ffffff;2,2,ffffff,ffffff;3,2,ffffff,ffffff;4,2,ffffff,ffffff;5,2,ffffff,ffffff;6,2,ffffff,ffffff;7,2,ffffff,ffffff;8,2,323232,313131|3c93f0e3358a2e6c|00000000000b6c31
"#;

    const ALAKZATOK_BE: &[u8] = include_bytes!("../../../../elvarasok/effekt/bemenet/alakzatok.png");
    const ALAKZATOK_ALAP_KI: &[u8] = include_bytes!("../../../../elvarasok/effekt/dir_sharp/alap__alakzatok.png");
    const ALAKZATOK_NEM_ALAP_KI: &[u8] = include_bytes!("../../../../elvarasok/effekt/dir_sharp/nem_alap__alakzatok.png");
    const BORTON_BE: &[u8] = include_bytes!("../../../../elvarasok/effekt/bemenet/borton.png");
    const BORTON_KI: &[u8] = include_bytes!("../../../../elvarasok/effekt/dir_sharp/alap__borton.png");
    const SZINATMENET_BE: &[u8] = include_bytes!("../../../../elvarasok/effekt/bemenet/szinatmenet.png");
    const SZINATMENET_ALAP_KI: &[u8] = include_bytes!("../../../../elvarasok/effekt/dir_sharp/alap__szinatmenet.png");
    const SZINATMENET_NEM_ALAP_KI: &[u8] = include_bytes!("../../../../elvarasok/effekt/dir_sharp/nem_alap__szinatmenet.png");

    fn png(kodolas: &[u8]) -> Result<RgbImage, image::ImageError> {
        Ok(image::load_from_memory(kodolas)?.to_rgb8())
    }

    fn forras(szelesseg: u32, magassag: u32, nev: &str) -> RgbImage {
        let mut kep = RgbImage::from_fn(szelesseg, magassag, |x, y| {
            Rgb([
                (x * 43 + y * 17 + 13) as u8,
                (x * 19 + y * 71 + 47) as u8,
                (x * 83 + y * 29 + 101) as u8,
            ])
        });
        if szelesseg > 0 && magassag > 0 {
            kep.put_pixel(0, 0, Rgb([0, 0, 0]));
            kep.put_pixel(szelesseg - 1, magassag - 1, Rgb([255, 255, 255]));
        }
        if nev == "half_anchor_tie" {
            for (x, szurke) in [255, 50, 255].into_iter().enumerate() {
                kep.put_pixel(x as u32, 0, Rgb([szurke; 3]));
            }
        }
        if nev == "nullas_horgony_felgyules_9x3" {
            for pixel in kep.pixels_mut() {
                *pixel = Rgb([255; 3]);
            }
            for y in 0..magassag {
                kep.put_pixel(szelesseg - 1, y, Rgb([50; 3]));
            }
        }
        kep
    }

    fn ellenorzo_osszeg(kep: &RgbImage) -> (u64, u64) {
        let mut fnv = 0xcbf29ce484222325_u64;
        let mut sulyozott = 0_u64;
        for (index, byte) in kep.as_raw().iter().enumerate() {
            fnv = (fnv ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
            sulyozott = sulyozott.wrapping_add((index as u64 + 1).wrapping_mul(u64::from(*byte)));
        }
        (fnv, sulyozott)
    }

    fn elteres(nev: &str, elvart: &RgbImage, kapott: &RgbImage) -> String {
        if elvart.dimensions() != kapott.dimensions() {
            return format!("{nev}: méret {:?}, várt {:?}", kapott.dimensions(), elvart.dimensions());
        }
        let mut darab = 0;
        let mut elsok = Vec::new();
        for (index, (elvart_pixel, kapott_pixel)) in elvart.pixels().zip(kapott.pixels()).enumerate() {
            if elvart_pixel != kapott_pixel {
                darab += 1;
                if elsok.len() < 8 {
                    let x = index as u32 % kapott.width();
                    let y = index as u32 / kapott.width();
                    elsok.push(format!("({x},{y}) várt={:02x?} kapott={:02x?}", elvart_pixel.0, kapott_pixel.0));
                }
            }
        }
        format!("{nev}: {darab} eltérő pixel; {}", elsok.join(", "))
    }

    fn hex_szin(ertek: &str) -> Result<Rgb<u8>, String> {
        if ertek.len() != 6 {
            return Err(format!("hibás RGB minta: {ertek}"));
        }
        let csatornak = (0..3)
            .map(|index| u8::from_str_radix(&ertek[index * 2..index * 2 + 2], 16))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|hiba| hiba.to_string())?;
        Ok(Rgb([csatornak[0], csatornak[1], csatornak[2]]))
    }

    fn hex_u64(ertek: &str) -> Result<u64, String> {
        u64::from_str_radix(ertek, 16).map_err(|hiba| hiba.to_string())
    }

    #[test]
    fn dir_sharp_rogzitett_picasapy_esetei_bitre_egyeznek() -> Result<(), Box<dyn std::error::Error>> {
        let esetek = [
            ("alakzatok alap", ALAKZATOK_BE, ALAKZATOK_ALAP_KI, "dir_sharp=1;"),
            ("borton alap", BORTON_BE, BORTON_KI, "dir_sharp=1;"),
            ("szinatmenet alap", SZINATMENET_BE, SZINATMENET_ALAP_KI, "dir_sharp=1;"),
            ("alakzatok nem alap", ALAKZATOK_BE, ALAKZATOK_NEM_ALAP_KI, "dir_sharp=1,0.5,0.5;"),
            ("szinatmenet nem alap", SZINATMENET_BE, SZINATMENET_NEM_ALAP_KI, "dir_sharp=1,0.5,0.5;"),
        ];
        for (nev, bemenet, elvart, lanc) in esetek {
            let bemenet = png(bemenet)?;
            let elvart = png(elvart)?;
            let kapott = crate::alkalmaz(lanc, &bemenet)?;
            assert_eq!(elvart, kapott, "{}", elteres(nev, &elvart, &kapott));
        }
        Ok(())
    }

    #[test]
    fn dir_sharp_picasapy_teljes_lanc_meresi_tabla_bitre_egyezik() -> Result<(), String> {
        let mut esetszam = 0;
        for sor in PICASAPY_ELVARASOK
            .lines()
            .filter(|sor| !sor.is_empty())
            .skip(1)
        {
            let mezok: Vec<_> = sor.split('|').collect();
            if mezok.len() != 8 {
                return Err(format!("hibás táblasor: {sor}"));
            }
            let [nev, szelesseg, magassag, lanc, merce, mintak, vart_fnv, vart_suly] =
                mezok.as_slice()
            else {
                return Err(format!("hibás táblasor: {sor}"));
            };
            if !matches!(*merce, "picasapy" | "picarust-arity" | "kezelo") {
                return Err(format!("ismeretlen mérce {merce}: {nev}"));
            }
            let szelesseg = szelesseg.parse::<u32>().map_err(|hiba| hiba.to_string())?;
            let magassag = magassag.parse::<u32>().map_err(|hiba| hiba.to_string())?;
            let bemenet = forras(szelesseg, magassag, nev);
            let kapott = if *merce == "kezelo" {
                let nyers = lanc
                    .split_once('=')
                    .ok_or_else(|| format!("hiányzó egyenlőségjel: {lanc}"))?
                    .1
                    .trim_end_matches(';');
                let mut mezok = nyers.split(',');
                let _engedelyezo = mezok.next();
                let parameterek: Vec<String> = mezok.map(str::to_owned).collect();
                alkalmaz(&bemenet, &parameterek).map_err(|hiba| hiba.to_string())?
            } else {
                crate::alkalmaz(lanc, &bemenet).map_err(|hiba| hiba.to_string())?
            };
            let mut eltero = 0;
            let mut elsok = Vec::new();
            for minta in mintak.split(';') {
                let adatok: Vec<_> = minta.split(',').collect();
                if adatok.len() != 4 {
                    return Err(format!("hibás pixelminta {nev}: {minta}"));
                }
                let x = adatok[0].parse::<u32>().map_err(|hiba| hiba.to_string())?;
                let y = adatok[1].parse::<u32>().map_err(|hiba| hiba.to_string())?;
                let vart_be = hex_szin(adatok[2])?;
                let vart_ki = hex_szin(adatok[3])?;
                let tenyleges_be = *bemenet.get_pixel(x, y);
                let tenyleges_ki = *kapott.get_pixel(x, y);
                if tenyleges_be != vart_be || tenyleges_ki != vart_ki {
                    eltero += 1;
                    if elsok.len() < 8 {
                        elsok.push(format!("({x},{y}) be={tenyleges_be:02x?}, ki={tenyleges_ki:02x?}, várt ki={vart_ki:02x?}"));
                    }
                }
            }
            let (fnv, sulyozott) = ellenorzo_osszeg(&kapott);
            assert_eq!(eltero, 0, "{nev}: {eltero} eltérő minta; {}", elsok.join(", "));
            assert_eq!(fnv, hex_u64(vart_fnv)?, "{nev}: teljes képes FNV összeg");
            assert_eq!(sulyozott, hex_u64(vart_suly)?, "{nev}: teljes képes súlyozott összeg");
            esetszam += 1;
        }
        assert_eq!(esetszam, 22, "a PicasaPy mérőtábla eseteinek száma");
        Ok(())
    }

    #[test]
    fn dir_sharp_parameterei_hiany_es_hibas_mezo_kezeleset_vedik() {
        let kep = forras(9, 7, "teszt");
        assert_eq!(alkalmaz(&kep, &[]), Ok(kep.clone()));
        for parameterek in [&[String::new()][..], &["hibas".to_owned()][..]] {
            assert!(matches!(
                alkalmaz(&kep, parameterek),
                Err(crate::Hiba::HibasParameter { ref effekt, .. }) if effekt == "dir_sharp"
            ));
        }
        assert_eq!(crate::alkalmaz("dir_sharp=1,,0.5;", &kep), Ok(kep.clone()));
        assert_eq!(crate::alkalmaz("dir_sharp=1,rossz,0.5;", &kep), Ok(kep));
    }

    #[test]
    fn dir_sharp_parameterei_vagjak_a_tartomanyt_es_kezelik_a_nem_vegeseket() {
        let kep = forras(9, 7, "teszt");
        assert_eq!(
            alkalmaz(&kep, &["2".to_owned(), "-2".to_owned()]),
            alkalmaz(&kep, &["1".to_owned(), "-1".to_owned()])
        );
        assert_eq!(
            alkalmaz(&kep, &["inf".to_owned(), "-inf".to_owned()]),
            alkalmaz(&kep, &["1".to_owned(), "-1".to_owned()])
        );
        assert_eq!(alkalmaz(&kep, &["nan".to_owned(), "0.5".to_owned()]), Ok(kep.clone()));
        assert_eq!(crate::alkalmaz("dir_sharp=1,nan,0.5;", &kep), Ok(kep));
    }

    #[test]
    fn dir_sharp_ures_kepeken_is_uresen_ter_vissza() -> Result<(), crate::Hiba> {
        for (szelesseg, magassag) in [(0, 0), (0, 5), (5, 0), (1, 1)] {
            let kep = RgbImage::from_pixel(szelesseg, magassag, Rgb([81, 139, 204]));
            let kapott = alkalmaz(&kep, &["0.5".to_owned(), "0.5".to_owned()])?;
            assert_eq!(kapott, kep, "{szelesseg}x{magassag}");
        }
        Ok(())
    }

    #[test]
    fn dir_sharp_nev_es_lancnev_kanonikus() {
        assert_eq!(super::NEV, "dir_sharp");
        assert_eq!(super::LANC_NEV, "dir_sharp");
    }
}
