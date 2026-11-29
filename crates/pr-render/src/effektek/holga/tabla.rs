// PicasaPy 0740144f teljes láncának pixelmérései.
//
// Előállítás: a PICASAPY_REPO egy helyi PicasaPy-klón útvonala legyen.
//
// ```sh
// set -euo pipefail
// rm -rf .tmp/picasapy-0740144f
// mkdir -p .tmp/picasapy-0740144f
// git -C "$PICASAPY_REPO" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 | tar -x -C .tmp/picasapy-0740144f
// PICASAPY_SRC=.tmp/picasapy-0740144f/src python3 - <<'PY' > .tmp/holga-picasapy-meres.tsv
// import logging, os, sys, warnings
// import numpy as np
// sys.path.insert(0, os.environ["PICASAPY_SRC"])
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// logging.disable(logging.CRITICAL)
// warnings.filterwarnings("ignore", category=RuntimeWarning)
// def kep(w,h,light=False):
//     y,x=np.indices((h,w),dtype=np.uint32)
//     if light:
//         a,b,c=190+(x*3+y*5)%66,184+(x*7+y*11)%72,196+(x*13+y*17)%60
//     else:
//         a,b,c=(x*41+y*23+19)%256,(x*13+y*67+83)%256,(x*97+y*31+7)%256
//     return np.stack((a,b,c),axis=-1).astype(np.uint8)
// def digest(a):
//     h=0xcbf29ce484222325; s=0
//     for i,b in enumerate(a.reshape(-1)):
//         h=((h^int(b))*0x100000001b3)&0xffffffffffffffff
//         s=(s+(i+1)*int(b))&0xffffffffffffffff
//     return f"{h:016x}",f"{s:016x}"
// main=[
// ("odd_default",7,5,"Holga=1;",0,[(0,0),(3,2),(6,4),(2,3),(6,0)]),
// ("even_custom_tie",6,5,"Holga=1,50,100,25;",0,[(0,0),(3,2),(5,4),(2,3),(5,0)]),
// ("vertical_max",1,9,"Holga=1,100,100,50;",0,[(0,0),(0,1),(0,4),(0,7),(0,8)]),
// ("autofix_1000",40,25,"Holga=1,35,100,0;",0,[(0,0),(39,24),(20,12),(17,11),(1,24)]),
// ("autofix_1025",41,25,"Holga=1,35,100,0;",0,[(0,0),(40,24),(20,12),(17,11),(1,24)]),
// ("range_raw",7,5,"Holga=1,-10,120,-20;",0,[(0,0),(3,2),(6,4),(2,3),(6,0)]),
// ("nonfinite_defaults",7,5,"Holga=1,nan,inf,-inf;",0,[(0,0),(3,2),(6,4),(2,3),(6,0)]),
// ("large_256x192",256,192,"Holga=1,35,65,50;",0,[(0,0),(255,191),(128,96),(64,48),(255,0)]),
// ("grain_m1",7,5,"Holga=1,70,-1,0;",0,[(0,0),(3,2),(6,4),(2,3),(6,0)]),
// ("grain_m1_17",7,5,"Holga=1,70,-1.17,0;",0,[(0,0),(3,2),(6,4),(2,3),(6,0)]),
// ("grain_before_tie",7,5,"Holga=1,70,-1.176470588235294,0;",0,[(0,2),(3,2)]),
// ("grain_at_tie",7,5,"Holga=1,70,-1.1764705882352942,0;",0,[(0,2),(3,2)]),
// ("grain_m1_18",7,5,"Holga=1,70,-1.18,0;",0,[(0,0),(3,2),(6,4),(2,3),(6,0)]),
// ("grain_m10",7,5,"Holga=1,70,-10,0;",0,[(0,0),(3,2),(6,4),(2,3),(6,0)]),
// ("grain_m100",7,5,"Holga=1,70,-100,0;",0,[(0,0),(3,2),(6,4),(2,3),(6,0)]),
// ("grain_tie",7,5,"Holga=1,70,2.7450980392156863,0;",0,[(0,0),(3,2),(6,4),(2,3),(6,0)]),
// ("blur_pos_huge",7,5,"Holga=1,1e308,30,0;",0,[(0,0),(3,2),(6,4),(2,3),(6,0)]),
// ("blur_neg_huge",7,5,"Holga=1,-1e308,30,0;",0,[(0,0),(3,2),(6,4),(2,3),(6,0)]),
// ("large_1500x1001",1500,1001,"Holga=1,35,65,50;",0,[(0,0),(1499,1000),(750,500),(375,250),(1125,750),(1499,0),(0,1000),(751,500),(500,333),(1000,667),(321,876),(1204,124)]),
// ("circle_7x5_neg_1e11",7,5,"Holga=1,-1e11,30,0;",0,[(0,0),(3,2),(6,4),(2,3),(6,0)]),
// ("circle_97x61_neg_3e9",97,61,"Holga=1,-3e9,30,0;",0,[(0,0),(48,30),(96,60),(2,3),(96,0)]),
// ("circle_8x8_round_band",8,8,"Holga=1,-4.2535293579816104e39,30,0;",0,[(0,0),(4,4),(7,7),(2,3),(7,0)]),
// ("resize_333x111",333,111,"Holga=1,35,65,50;",0,[(0,0),(332,110),(166,55),(111,37),(222,74),(332,0),(0,110)]),
// ]
// threshold=[
// ("light_109_9",31,17,"Holga=1,109.9,30,0;",1,[(4,0),(5,0),(3,1),(4,1),(2,7),(29,8),(2,9),(15,8)]),
// ("light_110",31,17,"Holga=1,110,30,0;",1,[(4,0),(5,0),(3,1),(4,1),(2,7),(29,8),(2,9),(15,8)]),
// ("light_120",31,17,"Holga=1,120,30,0;",1,[(4,0),(5,0),(3,1),(4,1),(2,7),(29,8),(2,9),(15,8)]),
// ("light_150",31,17,"Holga=1,150,30,0;",1,[(4,0),(5,0),(3,1),(4,1),(2,7),(29,8),(2,9),(15,8)]),
// ]
// for title,rows in (("PICASAPY_TABLA",main),("PICASAPY_KUSZOB_TABLA",threshold)):
//     print(f"[{title}]")
//     for name,w,h,chain,is_light,points in rows:
//         src=kep(w,h,bool(is_light)); out,skipped=apply_filters(src.copy(),tuple(parse_filters(chain)))
//         samples=";".join(f"{x},{y},{bytes(src[y,x]).hex()},{bytes(out[y,x]).hex()}" for x,y in points)
//         fnv,weighted=digest(out)
//         print(f"{name}|{w}|{h}|{chain}|{samples}|{fnv}|{weighted}|skipped={','.join(skipped)}")
// PY
// ```

pub(super) const PICASAPY_TABLA: &str = r#"
odd_default|7|5|Holga=1;|0,0,135307,323232;3,2,bc0068,757575;6,4,65adc9,202020;2,3,aa3626,6e6e6e;6,0,09a14d,1f1f1f|ecd08d7f794af455|000000000007db98|skipped=
even_custom_tie|6|5|Holga=1,50,100,25;|0,0,135307,182815;3,2,bc0068,754660;5,4,3ca068,263f31;2,3,aa3626,816460;5,0,e094ec,766379|cdb4073961e29534|0000000000064a3c|skipped=
vertical_max|1|9|Holga=1,100,100,50;|0,0,135307,092903;0,1,2a9626,144a12;0,4,6f5f83,372f40;0,7,b428e0,59136f;0,8,cb6bff,64357e|0b153cf1a492465f|0000000000006b3b|skipped=
autofix_1000|40|25|Holga=1,35,100,0;|0,0,135307,040404;39,24,7a96b6,000000;20,12,5b7b0f,696969;17,11,c911cd,696969;1,24,64a850,050505|b2b454989560e62b|0000000016184250|skipped=
autofix_1025|41|25|Holga=1,35,100,0;|0,0,135307,040404;40,24,a3a317,000000;20,12,5b7b0f,515151;17,11,c911cd,808080;1,24,64a850,050505|880b525ff1d75855|00000000172e3912|skipped=
range_raw|7|5|Holga=1,-10,120,-20;|0,0,135307,0b0b0b;3,2,bc0068,727272;6,4,65adc9,1a1a1a;2,3,aa3626,545454;6,0,09a14d,0a0a0a|cbea49215fe5f7aa|00000000000611eb|skipped=
nonfinite_defaults|7|5|Holga=1,nan,inf,-inf;|0,0,135307,323232;3,2,bc0068,757575;6,4,65adc9,202020;2,3,aa3626,6e6e6e;6,0,09a14d,1f1f1f|ecd08d7f794af455|000000000007db98|skipped=
large_256x192|256|192|Holga=1,35,65,50;|0,0,135307,092903;255,191,1343c7,092163;128,96,33f327,5aba54;64,48,a32317,7d3d37;255,0,ea46a6,752353|7299f1bdc8aafde4|0000011345fa5b62|skipped=
grain_m1|7|5|Holga=1,70,-1,0;|0,0,135307,151515;3,2,bc0068,2f2f2f;6,4,65adc9,141414;2,3,aa3626,313131;6,0,09a14d,131313|7de783aafead9dfd|0000000000035fe5|skipped=
grain_m1_17|7|5|Holga=1,70,-1.17,0;|0,0,135307,151515;3,2,bc0068,2f2f2f;6,4,65adc9,141414;2,3,aa3626,313131;6,0,09a14d,131313|7de783aafead9dfd|0000000000035fe5|skipped=
grain_before_tie|7|5|Holga=1,70,-1.176470588235294,0;|0,2,41d945,1e1e1e;3,2,bc0068,2f2f2f|7de783aafead9dfd|0000000000035fe5|skipped=
grain_at_tie|7|5|Holga=1,70,-1.1764705882352942,0;|0,2,41d945,41d945;3,2,bc0068,bc0068|fe18d30365304865|00000000000a61ea|skipped=Holga
grain_m1_18|7|5|Holga=1,70,-1.18,0;|0,0,135307,135307;3,2,bc0068,bc0068;6,4,65adc9,65adc9;2,3,aa3626,aa3626;6,0,09a14d,09a14d|fe18d30365304865|00000000000a61ea|skipped=Holga
grain_m10|7|5|Holga=1,70,-10,0;|0,0,135307,135307;3,2,bc0068,bc0068;6,4,65adc9,65adc9;2,3,aa3626,aa3626;6,0,09a14d,09a14d|fe18d30365304865|00000000000a61ea|skipped=Holga
grain_m100|7|5|Holga=1,70,-100,0;|0,0,135307,135307;3,2,bc0068,bc0068;6,4,65adc9,65adc9;2,3,aa3626,aa3626;6,0,09a14d,09a14d|fe18d30365304865|00000000000a61ea|skipped=Holga
grain_tie|7|5|Holga=1,70,2.7450980392156863,0;|0,0,135307,353535;3,2,bc0068,757575;6,4,65adc9,222222;2,3,aa3626,787878;6,0,09a14d,202020|da8d51bdb7baad20|0000000000082278|skipped=
blur_pos_huge|7|5|Holga=1,1e308,30,0;|0,0,135307,3b3b3b;3,2,bc0068,757575;6,4,65adc9,393939;2,3,aa3626,6e6e6e;6,0,09a14d,555555|a3a7bbfed4454eb4|0000000000086388|skipped=
blur_neg_huge|7|5|Holga=1,-1e308,30,0;|0,0,135307,135307;3,2,bc0068,bc0068;6,4,65adc9,65adc9;2,3,aa3626,aa3626;6,0,09a14d,09a14d|fe18d30365304865|00000000000a61ea|skipped=Holga
large_1500x1001|1500|1001|Holga=1,35,65,50;|0,0,135307,092903;1499,1000,fe2a1a,7f150d;750,500,1d45c1,263a78;375,250,98cc64,a6c08c;1125,750,a2be1e,9aa858;1499,0,267202,133901;0,1000,eb0b1f,75050f;751,500,465222,41472f;500,333,12dece,43a9a1;1000,667,28acb4,498b8f;321,876,30e4bc,429c88;1204,124,0beb3f,21913b|5f87fc7a11f4a202|0003df7f8f5137d4|skipped=
circle_7x5_neg_1e11|7|5|Holga=1,-1e11,30,0;|0,0,135307,000000;3,2,bc0068,757575;6,4,65adc9,202020;2,3,aa3626,6e6e6e;6,0,09a14d,080808|61dc537bf8d1dfca|000000000007a80e|skipped=
circle_97x61_neg_3e9|97|61|Holga=1,-3e9,30,0;|0,0,135307,000000;48,30,759dd9,a3a3a3;96,60,d7e7ab,000000;2,3,aa3626,000000;96,0,733367,000000|e1f3b2bee7a4f69e|000000036ed510ba|skipped=
circle_8x8_round_band|8|8|Holga=1,-4.2535293579816104e39,30,0;|0,0,135307,000000;4,4,139307,454545;7,7,d38387,222222;2,3,aa3626,7c7c7c;7,0,32aeae,0d0d0d|24f227da9974d76b|00000000001aec32|skipped=
resize_333x111|333|111|Holga=1,35,65,50;|0,0,135307,092903;332,110,21f925,107b12;166,55,9a2696,793f77;111,37,2da591,3f7b71;222,74,47f71b,5bb345;332,0,3f2fd3,1f1768;0,110,f51d59,7a0e2c|a69153021e8642ff|00000089c934203f|skipped=
"#;

pub(super) const PICASAPY_KUSZOB_TABLA: &str = r#"
light_109_9|31|17|Holga=1,109.9,30,0;|4,0,cad4f8,343434;5,0,cddbc9,383838;3,1,ccd8fc,343434;4,1,cfdfcd,383838;2,7,e7cbdd,494949;29,8,fbbbe5,414141;2,9,f1e1ff,4e4e4e;15,8,d1e9e3,868686|d1a815fb1fcd9e28|0000000006e32260|skipped=
light_110|31|17|Holga=1,110,30,0;|4,0,cad4f8,070707;5,0,cddbc9,0e0e0e;3,1,ccd8fc,141414;4,1,cfdfcd,1f1f1f;2,7,e7cbdd,484848;29,8,fbbbe5,484848;2,9,f1e1ff,7f7f7f;15,8,d1e9e3,868686|dab8bab1b6f3aca9|0000000006f75bd3|skipped=
light_120|31|17|Holga=1,120,30,0;|4,0,cad4f8,070707;5,0,cddbc9,0e0e0e;3,1,ccd8fc,141414;4,1,cfdfcd,1f1f1f;2,7,e7cbdd,484848;29,8,fbbbe5,484848;2,9,f1e1ff,7f7f7f;15,8,d1e9e3,868686|dab8bab1b6f3aca9|0000000006f75bd3|skipped=
light_150|31|17|Holga=1,150,30,0;|4,0,cad4f8,070707;5,0,cddbc9,0e0e0e;3,1,ccd8fc,141414;4,1,cfdfcd,1f1f1f;2,7,e7cbdd,484848;29,8,fbbbe5,484848;2,9,f1e1ff,7f7f7f;15,8,d1e9e3,868686|dab8bab1b6f3aca9|0000000006f75bd3|skipped=
"#;
