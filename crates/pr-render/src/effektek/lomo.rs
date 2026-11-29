pub const NEV: &str = "lomo";
pub const LANC_NEV: &str = "Lomo";

const BELSO_RAGYOGAS_LANC: &str = "Vignette=1,70,1.1,0,000000;";
const ELMOSAS_MINOSEGE: usize = 3;

// PicasaPy 0740144f: a teljes apply_filters(parse_filters(lanc)) útból mért pontok.
// Előállító parancs:
// PYTHONPATH=.tmp/lomo-107-picasapy/src PYTHONDONTWRITEBYTECODE=1 python3 - <<'PY'
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// def kep(w,h):
//     y,x=np.indices((h,w),dtype=np.uint64)
//     return np.stack(((31*x+19*y+7)%256,(13*x+47*y+41)%256,(71*x+23*y+3)%256),axis=-1).astype(np.uint8)
// esetek=[("odd_default",9,5,"Lomo=1;",[(0,0),(4,0),(8,0),(0,2),(4,2),(8,2),(0,4),(4,4),(8,4)]),
// ("even_half",8,6,"Lomo=1,50.5,23.5;",[(0,0),(7,0),(0,2),(4,3),(7,3),(0,5),(4,5),(7,5)]),
// ("glow_scale_95",95,95,"Lomo=1;",[(x,y) for y in (0,47,94) for x in (0,47,94)]),
// ("glow_scale_96",96,96,"Lomo=1;",[(x,y) for y in (0,48,95) for x in (0,48,95)]),
// ("one_by_n_range",1,9,"Lomo=1,120,-20;",[(0,y) for y in range(9)]),
// ("large_default",800,600,"Lomo=1,50,0;",[(x,y) for y in (0,299,599) for x in (0,399,799)])]
// for name,w,h,lanc,points in esetek:
//     src=kep(w,h); report=apply_filters(src,parse_filters(lanc)); assert not report.skipped
//     pix=";".join(f"{x},{y},{bytes(src[y,x]).hex()},{bytes(report.image[y,x]).hex()}" for x,y in points)
//     print(f"{name}|{w}|{h}|{lanc}|{pix}")
// PY
// A negatív Blur és a Fade táblasorainak előállító parancsa:
// PYTHONPATH=.tmp/lomo-107-picasapy/src PYTHONDONTWRITEBYTECODE=1 python3 - <<'PY'
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// def kep(w,h):
//     y,x=np.indices((h,w),dtype=np.uint64)
//     return np.stack(((31*x+19*y+7)%256,(13*x+47*y+41)%256,(71*x+23*y+3)%256),axis=-1).astype(np.uint8)
// pontok={ (9,5):[(0,0),(4,0),(8,0),(0,2),(4,2),(8,2),(0,4),(4,4),(8,4)],
//          (97,61):[(0,0),(48,0),(96,0),(0,30),(48,30),(96,30),(0,60),(48,60),(96,60)] }
// for blur in ("-1e10","-1e12","-1e15","-1e20","-1e21"):
//     for (w,h),minta in pontok.items():
//         lanc=f"Lomo=1,{blur},0;"; kep_in=kep(w,h); report=apply_filters(kep_in,parse_filters(lanc))
//         pix=";".join(f"{x},{y},{bytes(kep_in[y,x]).hex()},{bytes(report.image[y,x]).hex()}" for x,y in minta)
//         print(f"neg{w}_{blur}|{w}|{h}|{lanc}|{pix}")
// for fade in ("50","0.00001","99.9999","100"):
//     lanc=f"Lomo=1,50,{fade};"; kep_in=kep(9,5); report=apply_filters(kep_in,parse_filters(lanc))
//     pix=";".join(f"{x},{y},{bytes(kep_in[y,x]).hex()},{bytes(report.image[y,x]).hex()}" for x,y in pontok[(9,5)])
//     nev="blur_fade_50_50" if fade == "50" else f"odd_fade_{fade}"
//     print(f"{nev}|9|5|{lanc}|{pix}")
// for w,h in pontok:
//     report=apply_filters(kep(w,h),parse_filters("Lomo=1,-1e300,0;"))
//     print(f"overflow_{w}_{h}|skipped={report.skipped}")
// PY
#[cfg(test)]
const PICASAPY_ELVARASOK: &str = r#"
odd_default|9|5|Lomo=1;|0,0,072903,052a20;4,0,835d1f,6c3d00;8,0,ff913b,7b4201;0,2,2d8731,0c6d1d;4,2,a9bb4d,cdf500;8,2,25ef69,00ba22;0,4,53e55f,128021;4,4,cf197b,e40069;8,4,4b4d97,11114a
even_half|8|6|Lomo=1,50.5,23.5;|0,0,072903,052e1c;7,0,e084f4,975485;0,2,2d8731,137e23;4,3,bcea64,e0f92a;7,3,191139,180b34;0,5,661476,492851;4,5,e24892,ee177e;7,5,3f6f67,21383f
glow_scale_95|95|95|Lomo=1;|0,0,072903,181d15;47,0,b88c0c,694d02;94,0,69ef15,1c2b17;0,47,84ca3c,446f1a;47,47,352d45,3a2662;94,47,e6904e,7f4b23;0,94,016b75,182220;47,94,b2ce7e,5b6a3b;94,94,633187,1d1e25
glow_scale_96|96|96|Lomo=1;|0,0,072903,171f15;48,0,d79953,775127;95,0,88fc5c,202c1b;0,48,97f953,46821e;48,48,6769a3,7f84ff;95,48,18ccac,067660;0,95,149a8c,162222;48,95,e40adc,8f098a;95,95,956de5,241c2e
one_by_n_range|1|9|Lomo=1,120,-20;|0,0,072903,000000;0,1,1a581a,000000;0,2,2d8731,000a00;0,3,40b648,001e00;0,4,53e55f,002d00;0,5,661476,080010;0,6,79438d,080012;0,7,8c72a4,000009;0,8,9fa1bb,000004
large_default|800|600|Lomo=1,50,0;|0,0,072903,000100;399,0,586cac,23326b;799,0,c8bc9c,110e09;0,299,380ee0,250c86;399,299,895189,d24cd2;799,299,f9a179,74452c;0,599,7c22d4,0d001a;399,599,cd657d,7e243a;799,599,3db56d,001104
neg9_-1e10|9|5|Lomo=1,-1e10,0;|0,0,072903,000000;4,0,835d1f,6d3600;8,0,ff913b,842800;0,2,2d8731,006400;4,2,a9bb4d,cdf500;8,2,25ef69,00cd1c;0,4,53e55f,006e00;4,4,cf197b,e40069;8,4,4b4d97,080b49
neg97_-1e10|97|61|Lomo=1,-1e10,0;|0,0,072903,000000;48,0,d79953,994e00;96,0,a709a3,2c0029;0,30,41abb5,006670;48,30,111b05,000d00;96,30,e18b55,993a00;0,60,7b2d67,14000b;48,60,4b9db7,006280;96,60,1b0d07,000000
neg9_-1e12|9|5|Lomo=1,-1e12,0;|0,0,072903,000000;4,0,835d1f,6d3600;8,0,ff913b,842800;0,2,2d8731,006400;4,2,a9bb4d,cdf500;8,2,25ef69,00cd1c;0,4,53e55f,006e00;4,4,cf197b,e40069;8,4,4b4d97,080b49
neg97_-1e12|97|61|Lomo=1,-1e12,0;|0,0,072903,000000;48,0,d79953,994e00;96,0,a709a3,2c0029;0,30,41abb5,006670;48,30,111b05,000d00;96,30,e18b55,993a00;0,60,7b2d67,14000b;48,60,4b9db7,006280;96,60,1b0d07,000000
neg9_-1e15|9|5|Lomo=1,-1e15,0;|0,0,072903,000000;4,0,835d1f,6d3600;8,0,ff913b,842800;0,2,2d8731,006400;4,2,a9bb4d,cdf500;8,2,25ef69,00cd1c;0,4,53e55f,006e00;4,4,cf197b,e40069;8,4,4b4d97,080b49
neg97_-1e15|97|61|Lomo=1,-1e15,0;|0,0,072903,000000;48,0,d79953,994e00;96,0,a709a3,2c0029;0,30,41abb5,006670;48,30,111b05,000d00;96,30,e18b55,993a00;0,60,7b2d67,14000b;48,60,4b9db7,006280;96,60,1b0d07,000000
neg9_-1e20|9|5|Lomo=1,-1e20,0;|0,0,072903,000000;4,0,835d1f,6d3600;8,0,ff913b,842800;0,2,2d8731,006400;4,2,a9bb4d,cdf500;8,2,25ef69,00cd1c;0,4,53e55f,006e00;4,4,cf197b,e40069;8,4,4b4d97,080b49
neg97_-1e20|97|61|Lomo=1,-1e20,0;|0,0,072903,000000;48,0,d79953,994e00;96,0,a709a3,2c0029;0,30,41abb5,006670;48,30,111b05,000d00;96,30,e18b55,993a00;0,60,7b2d67,14000b;48,60,4b9db7,006280;96,60,1b0d07,000000
neg9_-1e21|9|5|Lomo=1,-1e21,0;|0,0,072903,000000;4,0,835d1f,6d3600;8,0,ff913b,842800;0,2,2d8731,006400;4,2,a9bb4d,cdf500;8,2,25ef69,00cd1c;0,4,53e55f,006e00;4,4,cf197b,e40069;8,4,4b4d97,080b49
neg97_-1e21|97|61|Lomo=1,-1e21,0;|0,0,072903,000000;48,0,d79953,994e00;96,0,a709a3,2c0029;0,30,41abb5,006670;48,30,111b05,000d00;96,30,e18b55,993a00;0,60,7b2d67,14000b;48,60,4b9db7,006280;96,60,1b0d07,000000
blur_fade_50_50|9|5|Lomo=1,50,50;|0,0,072903,052911;4,0,835d1f,774c0f;8,0,ff913b,bc691d;0,2,2d8731,1c7926;4,2,a9bb4d,bad726;8,2,25ef69,12d445;0,4,53e55f,32b23f;4,4,cf197b,d80c71;8,4,4b4d97,2d2e70
odd_fade_0.00001|9|5|Lomo=1,50,0.00001;|0,0,072903,052a20;4,0,835d1f,6c3d00;8,0,ff913b,7b4201;0,2,2d8731,0c6d1d;4,2,a9bb4d,cdf500;8,2,25ef69,00ba22;0,4,53e55f,128021;4,4,cf197b,e40069;8,4,4b4d97,11114a
odd_fade_99.9999|9|5|Lomo=1,50,99.9999;|0,0,072903,062802;4,0,835d1f,825c1e;8,0,ff913b,7b4201;0,2,2d8731,2c8630;4,2,a9bb4d,a8ba4c;8,2,25ef69,00ba22;0,4,53e55f,52e45e;4,4,cf197b,ce187a;8,4,4b4d97,11114a
odd_fade_100|9|5|Lomo=1,50,100;|0,0,072903,072903;4,0,835d1f,835d1f;8,0,ff913b,ff913b;0,2,2d8731,2d8731;4,2,a9bb4d,a9bb4d;8,2,25ef69,25ef69;0,4,53e55f,53e55f;4,4,cf197b,cf197b;8,4,4b4d97,4b4d97
"#;

// A körmaszk kerekítési határait a PicasaPy 0740144f teljes láncából mértem.
// Előállító parancs:
// PYTHONPATH=.tmp/lomo-107-picasapy/src PYTHONDONTWRITEBYTECODE=1 python3 - <<'PY'
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// def kep(w,h):
//     y,x=np.indices((h,w),dtype=np.uint64)
//     return np.stack(((31*x+19*y+7)%256,(13*x+47*y+41)%256,(71*x+23*y+3)%256),axis=-1).astype(np.uint8)
// esetek=[("e204x308_b25",204,308,25,[(36,48),(167,48),(36,259),(167,259)]),
// ("e285x288_b75",285,288,75,[(99,35),(185,35),(33,101),(251,101),(33,187),(251,187),(99,253),(185,253)]),
// ("e56x39_b149",56,39,149,[(24,6)]),("e257x61_b149",257,61,149,[(71,0)]),
// ("e255x32_b149",255,32,149,[(65,0)])]
// for nev,w,h,blur,pontok in esetek:
//     src=kep(w,h); eredmeny=apply_filters(src,tuple(parse_filters(f"Lomo=1,{blur},0;")))
//     pix=";".join(f"{x},{y},{bytes(src[y,x]).hex()},{bytes(eredmeny.image[y,x]).hex()}" for x,y in pontok)
//     print(f"{nev}|{w}|{h}|Lomo=1,{blur},0;|{pix}")
// PY
#[cfg(test)]
const PICASAPY_KORMASZK_ELVARASOK: &str = r#"
e204x308_b25|204|308|Lomo=1,25,0;|36,48,f3cd4f,b18900;167,48,d074a4,a23e72;36,259,9c8a44,6e5a10;167,259,793199,601383
e285x288_b75|285|288|Lomo=1,75,0;|99,35,9d9d9d,838383;185,35,07fb77,00e358;33,101,85613d,7d5532;251,101,eb73b3,d25598;33,187,e72bf7,dc1aee;251,187,4d3d6d,4f4072;99,253,cba333,af8510;185,253,35010d,4d1322
e56x39_b149|56|39|Lomo=1,149,0;|24,6,617b35,4e730f
e257x61_b149|257|61|Lomo=1,149,0;|71,0,a0c4b4,28322d
e255x32_b149|255|32|Lomo=1,149,0;|65,0,e6760a,1a0000
"#;

/// A PicasaPy 0740144f teljes láncának világos, 31×17-es mérései.
/// Előállító parancs:
/// PYTHONPATH=.tmp/lomo-107-picasapy/src PYTHONDONTWRITEBYTECODE=1 python3 - <<'PY'
/// import numpy as np
/// from picasapy.ini.filters import parse_filters
/// from picasapy.render.chain import apply_filters
/// y,x=np.indices((17,31),dtype=np.uint64)
/// kep=np.stack((180+(7*x+11*y)%76,170+(13*x+5*y)%86,160+(3*x+17*y)%96),axis=-1).astype(np.uint8)
/// for blur in (100,120,149,150,151,200):
///     report=apply_filters(kep,parse_filters(f"Lomo=1,{blur},0;"))
///     print(f"bright31|{blur}|{report.image.tobytes().hex()}")
/// PY
#[cfg(test)]
const PICASAPY_VILAGOS_ELVARASOK: &str = r#"
bright31|100|7b716a7d736e80766e7f77707f7a6d81816a848969917371987870a08071a8886f7098766fa37672b0748a71888c7a87918587948f85969884989f81ad6794aa7091757f9177818b798385778381787f7d7d767b7e79777e7b767a7a757e766e817770837972827d70848273898c73929974aa7a84b58389c18f8a80a69482b49688c499a775b4ab83b3b090b3b49eb1b9aaafbbb6acbbbeaad473bb8588bf888fb38793aa86929f838f92808d8a83796f807b737f7f7a7f7d78847b73867c77867c778a8279928a7e9a9a83b77d96c7869c8e9db193afb99ac0c09fd3c4a5e6c6ca8ce6d19ae5d5a8e4dab8e0dfc6dfe3d4db7ceee79f93ffa3a16fa5a86ea0aa6e9ca96f96a26e997b79937c77887d7685807884827d897f7a8c827b8e827d948a82a0988cadad96d088b49c9ec9a6b0dbadc7e7bae2f6c1f3f5cafff7f2a2fff7b1ffffc772ffd67096f87d9aff7cc19e99c5ad99c6b792c3be8cbcbf88b4be85abb580ae81889f838183858086837e89867f8d86818f8780948a87a19592b1a4a28ac4b7a69cdfb2aff5c1c6ffcfe3ffe0fe77e9ff76ffa79bffb89affca98ffdb98aefea6b3ffa4b9ffa3e4b2c3e6c0c0e8cfbbe6d7b4dbd8a9d1d39fd787aac38a9b8b9095888d8b898c848a8a82948a85968a89a08f948da3a694bc7bb1988cc0ac90d2c396e2df97f5fc9bffff9cffff9dffb7c3ffcac2bdefd2c5ffd1cbffced0ffcefeb0f1ffc2efffd2ebffdfe4ffeadcfdeeceeee9bfa399d09d9bbb9998a792959590908d918c87968f8a9a918691998596ac849fc78bc1a0a0d6b8a9e8cfb1fff2bbffffbeffffc1ffafebffc3ebd2ebfcd8fefbdffff8e6fff8ecfff4ffbfffffcfffffe1ffffeefffffbfffffff29dffefb4a3eeada3d2a19eb79a9aa29494949590819a928d97948a989f8ba0b491bb96aacea8b5e6c0c3ffdbd1fffedbffffe0ffffe3d8ccffe0e0ffe6f6ffeffffff6fffffdffffffffffffc7ffffd9ffffebfffff8ffb1ffffb1ffffd0a6ffc8ad8cbcad85afa782a39e7e9c977f9893849b938f98968e9ba094a5b69bc499b5d9acc7f5c3d9ffe1edfffffcffffffb7ffffead1fff6e7fffcfcffffffffffffffffffffffbcffffceffffe592c5ffa2c8ff9dc8ff99c8ff8fe5b1acd4b3a0c6b095b8a98ba8a1889e99859d898999948f98968e9da295a9b8a1c99cc1e3acd6ffc6eeffe4ffb1ffffbcfffff1bffffbd3ffffe8ffffff93ffff92ffff8effff8dffc4b7ffd5b5d1fcc2d5ffc1d7ffb9d8ffb3ffaad2f0b2c3e0b3b0ceb0a4bcaa96aca28ba29887948a8a97928b97948f9da098b38db0c99ac7e5abe0a5d2ffaeeeffc4ff83cfff84ffc4aeffd9afffedafffffaeffffadffffaaffb0d3d3d5e2d8e9dfdbfadbe1ffd7e2ffd3e2ffccffa9e7f8b2d5e4b2bed3aeaebda69c8aa2968b988b91868b92908893918c9c9c7bb38d81cb9783a0b28cadcd91b9eb93c7ff97fca9c0ffbfc4ffd4c5ffe7c4fffcc3ffffc0ffffbfd4bdf7d8d1f6dee2f1e3f4efe7ffece7ffe5e7ffddffa4f6f8abdfe3acc8cea8b58da9a98b9d989081908f85888d8b838f8c809c85808d8d8593988c9eab92acc098b8dd9fc9fea4fba1ceffb6d1ffcbd2ffdcd2ffefd1a3ffe0a9ffddd4b6ffdbc7ffded7ffe4e7fbe6f5f5e9fff0ff94ffff9ef8efa4e090aed38fa8bc8a9ea68b95708d7e798a817c89867f88887c8585808a888391918a9a9f92a8b29cb1caa5c1e7abef98d1ffaad9ffbbd9ffced89defe8a2ffe8cb99ffd0abffd6bbffdccaffded7fce2e5fbe2eff4ff8bff97a37b96a77890a5758e9f728b9570858d71887b77877d7b82827a85857b82827d86837e8c878a949490a0a598abb7a3d07ec4df8acdf09bd78cb9e692c9e797d8e59de8e3c08cffc79affd2ad69d4bb69d9c766dbd663dcdf5f948f8893958192977e8d96788a9174868972867575837774847c7a7f7f75808076817e77817e7c8583838c8989979494a0a59bbc76b77f89ca8195d389a75990b85995c45999d258b98071be8c71c29a70c7a76dc8b16b6dc5758b778b8e81898c87828a8a7d868877838674808171817272807474817775797c727b7d737d7f757d7d767f7b7d8480828e895e9595597a75687b7e677f8764809262859e5d88a85ba56473a86e71ac7b71b0856fb0906d65a1746baa75836f88837581847a7d817c7a7f7d757e7b71816a747d71717c74727c7472
bright31|120|7b716a7d736e80766e827b73857e778a827b8d867e92857b97837b9e8579a58a7879977975a27b77ae778c75898e7c89938686948f85989887989f84aa7091a57a8e80858f84868988888388868386838084827d817e797e7b767a7a757e766e817770847b73877f758a827b8d887e918c7d9e8585ab8888b8908b85a39485b29688c499a775b4ab83b3b090b3b49eb1b9aaafbbb6acbcbca8ce77b8898ab98c91aa8c91a08b90938b8b888a888387858084827d80807b7f7d78847b73867c77897f7a8c847d91877f938c84a5878cb68c96949baa96adb49bbebe9fd3c4a5e6c6ca8ce6d19ae5d5a8e4dab8e0dfc6dfe3d4db7ceee79f93ffa3a171a3a6749fa4779a9f7a94977e8f8a858e898488868186837e84827d897f7a8c827b8f867e938881958d869e998cba8da39d9dbba6add0aec5e3bae2f6c1f3f5cafff7f2a2fff7b1ffffc772ffd67096f87d9aff7cc19e99c5ad99c6b792c1bc8db7ba8aafb487a2a7879b8c8a938e898f8a858c878289867f8d8681908981938c84998f879d938e95a9a0a59bc6b2ade4bec3ffcfe3ffe0fe77e9ff76ffa79bffb89affca98ffdb98aefea6b3ffa4b9ffa3e4b2c3e6c0c0e8cfbbe6d7b4d6d4a7c9c99cc48da1ad8f9495938e93918a918e868d8b83948a85978d889a908b9c958e9ba08caa9b91baa992cdbe96e0de98f5fc9bffff9cffff9dffb7c3ffcac2bdefd2c5ffd1cbffced0ffcefeb0f1ffc2efffd2ebffdfe4ffeadcf9edcce5e0baa499c19e9ba89b99969b968b97928b948f88968f8a9a928d9c9590a29a93a3aa94b6a29dcdb4a8e3ccaefff2bbffffbeffffc1ffafebffc3ebd2ebfcd8fefbdffff8e6fff8ecfff4ffbfffffcfffffe1ffffeefffffbfffffff29effe7b0a4ddaaa0bca09ba09e99919a958e97928b9a928d9c9590a09893a59d95af9ba0c2a7acdabdbdfbd8ccfffedbffffe0ffffe3d8ccffe0e0ffe6f6ffeffffff6fffffdffffffffffffc7ffffd9ffffebfffff8ffb1ffffb1ffffcea6ffc2ac8eb4a88ca8a18fa29a939e978f9b938f9b938f9e9792a19a95a49f97b49ea5c9a9baeabfceffdee8fffffcffffffb7ffffead1fff6e7fffcfcffffffffffffffffffffffbcffffceffffe592c5ffa2c8ff9dc8ff99c8ff8fe1afaacfb19fbcaa96aea192a19a959e97929b938f99948f9c978f9f9a93a49f95b4a0aacfaac3f1c1e2ffe1fdb1ffffbcfffff1bffffbd3ffffe8ffffff93ffff92ffff8effff8dffc4b7ffd5b5d1fcc2d5ffc1d7ffb9d8ffb3ffaad2ecb3c2d6b1aec1ab9faea195a29a939f95909c928d97928b9a958e9e9991a19c94b39ca9d0a8c8a6c9f3adebffc4ff83cfff84ffc4aeffd9afffedafffffaeffffadffffaaffb0d3d3d5e2d8e9dfdbfadbe1ffd7e2ffd3e2ffccffa9e7f2b1d2d9aeb8c3a7a5ab9e979e978f9c928d998f8c92908895938b98968e9e9991ae9a8ea3aa8fabc493b6e596c7ff97fca9c0ffbfc4ffd4c5ffe7c4fffcc3ffffc0ffffbfd4bdf7d8d1f6dee2f1e3f4efe7ffece7ffe5e7ffddffa4f6f0aad9d6a9bdbba3a8999b969a928d978d8b938c878d8b83918e8693918a97948a98988e9fa292a9b898b7d59ec8faa6fba1ceffb6d1ffcbd2ffdcd2ffefd1a3ffe0a9ffddd4b6ffdbc7ffded7ffe4e7fbe6f5f5e9fff0ff94fffd9ef6e6a2d494a8c1959fa6959191958b899288868f858389867f8a8a808d8d8392908693918a99998fa2aa98aec2a1bfe0abef98d1ffaad9ffbbd9ffced89defe8a2ffe8cb99ffd0abffd6bbffdccaffded7fce2e5fbe2eff4ff8bff97a37e97a37b959d7c93937d928a838f87828c847f8a817e82827a85857b88887e8b8b7f8f8c8593918a9a9d93a7af9dc882bcdd8bc9f09bd78cb9e692c9e797d8e59de8e3c08cffc79affd2ad69d4bb69d9c766dbd663dcdf5f978f8893958493958190907f908b7e9083818a827d877d7b847c7a7f7f7580807683837a87877c8a8a808d8b83948f8d9c9c95b47dac838ac18395ce89a75990b85995c45999d258b98071be8c71c29a70c7a76dc8b16b6dc5758c788c9083888e89848e897f8d887e89847d897f7c857e79837976817775797c727b7d737e817781847785857b8a887e8c8a7b939070828074828271828a69829167859e5f88a85ba56473a86e71ac7b71b0856fb0906d68a1776da977857488887983897f7f88817e88817c897f7a867c798079777d76737c7472
bright31|149|7b716a7d736e80766e827b73857e778a827b8d867e928a80958d869a92889c958ea0988ea29a93a29d93a59d95a49f95a49f95a59d95a39b949f9a939c978f99948f96918c918c898e898488868386838084827d817e797e7b767a7a757e766e817770847b73877f758a827b8d887e928a80958d869a928b9f958da29a93a59d93a69f97a7a298a9a29aa9a49aa9a49aa9a29aa7a098a59d98a19c949e99949a959096918e938e898d8b868a888387858084827d80807b7f7d78847b73867c77897f7a8c847d91877f938c84998f879b948aa0968fa39b94a69f97a9a29aaaa59bca8ce6d19ae5d5a8e4dab8e0dfc6dfe3d4db7ceee7a7a098a29d989e9c949c979297928d948f8a8f8c878e898488868186837e84827d897f7a8c827b8f867e938881958d869792899c958ea29a90a79d95a9a298aca59ec1f3f5cafff7f2a2fff7b1ffffc772ffd67096f87d9aff7cc19e99c5ad99c6b792a5a099a19c979e999199948f96918c938e898f8a858c878289867f8d8681908981938c84998f879c928d9e978fa39b94a8a096aba39cafa8a0e0fe77e9ff76ffa79bffb89affca98ffdb98aefea6b3ffa4b9ffa3e4b2c3e6c0c0e8cfbbe7d8b5a7a29aa59d959f9a939c959097948d93918a918e868d8b83948a85978d889a908b9c958ea09893a59d95a9a298aca59eb1a9a2b6aca5ffff9cffff9dffb7c3ffcac2bdefd2c5ffd1cbffced0ffcefeb0f1ffc2efffd2ebffdfe4ffeadcaea6a1a9a49ca69f97a19c949e99919b968b97928b948f88968f8a9a928d9c9590a29a93a59d98a9a29aaea69db0aba2b6aea7ffffbeffffc1ffafebffc3ebd2ebfcd8fefbdffff8e6fff8ecfff4ffbfffffcfffffe1ffffeefffffbfffffff5aea69fa9a49ca69f97a19c949e99919a958e97928b9a928d9c9590a09893a59d95a7a09baca59eafaaa0b4afa5b9b1aaffffe0ffffe3d8ccffe0e0ffe6f6ffeffffff6fffffdffffffffffffc7ffffd9ffffebfffff8ffb1ffffb1ffffb1a9a2aca59ea9a29aa59d98a29a939e978f9b938f9b938f9e9792a19a95a49f97a9a29aaca79fb1a9a2b6aea7bab3abffffffb7ffffead1fff6e7fffcfcffffffffffffffffffffffbcffffceffffe592c5ffa2c8ff9dc8ff99c8ff8fb1a9a2aea69fa9a29aa79d98a19a959e97929b938f99948f9c978f9f9a93a49f95a7a29aaca59eb1a9a2b4afa5b9b1aabcfffff1bffffbd3ffffe8ffffff93ffff92ffff8effff8dffc4b7ffd5b5d1fcc2d5ffc1d7ffb9d8ffb3ffaad2b1a7a3aca59eaaa098a59d95a29a939f95909c928d97928b9a958e9e9991a19c94a49f97a9a49caea69fb3aba4b5b0a6cfff84ffc4aeffd9afffedafffffaeffffadffffaaffb0d3d3d5e2d8e9dfdbfadbe1ffd7e2ffd3e2ffccffa9e7afa5a0a9a29aa79d95a29a939e978f9c928d998f8c92908895938b98968e9e9991a19c94a69f97a9a49cada89eb0aba2fca9c0ffbfc4ffd4c5ffe7c4fffcc3ffffc0ffffbfd4bdf7d8d1f6dee2f1e3f4efe7ffece7ffe5e7ffddffa5f8a9a29aa79d98a298939f95909a928d978d8b938c878d8b83918e8693918a97948a9a97909f9a93a59d95a7a29aaca79dfba1ceffb6d1ffcbd2ffdcd2ffefd1a3ffe0a9ffddd4b6ffdbc7ffded7ffe4e7fbe6f5f5e9fff0ff94ffff9effa59b93a098919d938e998f8c958b899288868f858389867f8a8a808d8d8392908695938998968c9e9991a09e94a5a196a9a49affaad9ffbbd9ffced89defe8a2ffe8cb99ffd0abffd6bbffdccaffded7fce2e5fbe2eff4ff8affa29a939f95909a928d978d88948a858f87828c847f8a817e82827a85857b88887e8b8b7f8f8c8594918797948a9c978d9f9a90a29d96f09bd78cb9e692c9e797d8e59de8e3c08cffc79affd2ad69d4bb69d9c766dbd663dcdf5f948f889d938e998f8c958b869388839083818a827d877d7b847c7a7f7f7580807683837a87877c8a8a808f8c82938e869593899896899e998fa19c9288a85890b85995c45999d258b98071be8c71c29a70c7a76dc8b16b6dc77489758c9c928d978f88948a859187828c847f897f7c857e79837976817775797c727b7d737e817781847785857b8a887e8d8b81918e8496918799948a9e978d9f9a8ea39c8f88aa5aa56473a86e71ac7b71b0856fb3906d63a3749d958b9a928b978d88928a838f85838c8280897f7a867c798079777d76737c7472
bright31|150|7b716a7d736e80766e827b73857e778a827b8d867e928a80958d869a92889c958ea0988ea29a93a29d93a59d95a49f95a49f95a59d95a39b949f9a939c978f99948f96918c918c898e898488868386838084827d817e797e7b767a7a757e766e817770847b73877f758a827b8d887e928a80958d869a928b9f958da29a93a59d9386c79aa775b6ab83b3b090b3b49eb1b9aaafbdb8aea59d98a19c949e99949a959096918e938e898d8b868a888387858084827d80807b7f7d78847b73867c77897f7a8c847d91877f938c84998f879b948aa0968fa39b94a69f97a0d4c5a5e6c6ca8ce6d19ae5d5a8e4dab8e0dfc6dfe3d4db7ceee7a7a098a29d989e9c949c979297928d948f8a8f8c878e898488868186837e84827d897f7a8c827b8f867e938881958d869792899c958ea29a90a79d95a9a298bae2f6c1f3f5cafff7f2a2fff7b1ffffc772ffd67096f87d9aff7cc19e99c5ad99a9a49ca5a099a19c979e999199948f96918c938e898f8a858c878289867f8d8681908981938c84998f879c928d9e978fa39b94a8a096aba39cd0e4ffe0fe77e9ff76ffa79bffb89affca98ffdb98aefea6b3ffa4b9ffa3e4b2c3e6c0c0e8cfbbaca79fa7a29aa59d959f9a939c959097948d93918a918e868d8b83948a85978d889a908b9c958ea09893a59d95a9a298aca59ee7e497f5fc9bffff9cffff9dffb7c3ffcac2bdefd2c5ffd1cbffced0ffcefeb0f1ffc2efffd2ebffdfe4ffeadcaea6a1a9a49ca69f97a19c949e99919b968b97928b948f88968f8a9a928d9c9590a29a93a59d98a9a29aaea69db0aba2fff3bdffffbeffffc1ffafebffc3ebd2ebfcd8fefbdffff8e6fff8ecfff4ffbfffffcfffffe1ffffeefffffbffb3aba4aea69fa9a49ca69f97a19c949e99919a958e97928b9a928d9c9590a09893a59d95a7a09baca59eafaaa0b4afa5fffedbffffe0ffffe3d8ccffe0e0ffe6f6ffeffffff6fffffdffffffffffffc7ffffd9ffffebfffff8ffb1ffffb4afa7b1a9a2aca59ea9a29aa59d98a29a939e978f9b938f9b938f9e9792a19a95a49f97a9a29aaca79fb1a9a2b6aea7fffffcffffffb7ffffead1fff6e7fffcfcffffffffffffffffffffffbcffffceffffe592c5ffa2c8ff9dc8ff99b6aea7b1a9a2aea69fa9a29aa79d98a19a959e97929b938f99948f9c978f9f9a93a49f95a7a29aaca59eb1a9a2b4afa5b1ffffbcfffff1bffffbd3ffffe8ffffff93ffff92ffff8effff8dffc4b7ffd5b5d1fcc2d5ffc1d7ffb9d8ffb3b4ada5b1a7a3aca59eaaa098a59d95a29a939f95909c928d97928b9a958e9e9991a19c94a49f97a9a49caea69fb3aba4c4ff83cfff84ffc4aeffd9afffedafffffaeffffadffffaaffb0d3d3d5e2d8e9dfdbfadbe1ffd7e2ffd3e2ffccb3a9a2afa5a0a9a29aa79d95a29a939e978f9c928d998f8c92908895938b98968e9e9991a19c94a69f97a9a49cada89ec8ff98fca9c0ffbfc4ffd4c5ffe7c4fffcc3ffffc0ffffbfd4bdf7d8d1f6dee2f1e3f4efe7ffece7ffe5e7ffddafa5a0a9a29aa79d98a298939f95909a928d978d8b938c878d8b83918e8693918a97948a9a97909f9a93a59d95a7a29aaca79dfba1ceffb6d1ffcbd2ffdcd2ffefd1a3ffe0a9ffddd4b6ffdbc7ffded7ffe4e7fbe6f5f5e9fff0ada39ca7a098a59b93a098919d938e998f8c958b899288868f858389867f8a8a808d8d8392908695938998968c9e9991a09e94a5a196a9a49affaad9ffbbd9ffced89defe8a2ffe8cb99ffd0abffd6bbffdccaffded7fce2e5fba9a29aa79d98a29a939f95909a928d978d88948a858f87828c847f8a817e82827a85857b88887e8b8b7f8f8c8594918797948a9c978d9f9a90a29d96a8a0968cb9e692c9e797d8e59de8e3c08cffc79affd2ad69d4bb69d9c766a89e97a39b94a098919d938e998f8c958b869388839083818a827d877d7b847c7a7f7f7580807683837a87877c8a8a808f8c82938e869593899896899e998fa19c92a59d9390b85995c45999d258b98071be8c71c29a70c7a76da59d93a29a909f95909c928d978f88948a859187828c847f897f7c857e79837976817775797c727b7d737e817781847785857b8a887e8d8b81918e8496918799948a9e978d9f9a8ea39c8fa59d91a49f92a69f92a59d93a59d91a39c92a0988e9d958b9a928b978d88928a838f85838c8280897f7a867c798079777d76737c7472
bright31|151|7b716a7d736e80766e827b73857e778a827b8d867e928a80958d869a92889c958ea0988ea29a93a29d93a59d95a49f95a49f95a59d95a39b949f9a939c978f99948f96918c918c898e898488868386838084827d817e797e7b767a7a757e766e817770847b73877f758a827b8d887e928a80958d869a928b9f958da29a93a59d9386c79aa775b6ab83b3b090b3b49eb1b9aaafbdb8aea59d98a19c949e99949a959096918e938e898d8b868a888387858084827d80807b7f7d78847b73867c77897f7a8c847d91877f938c84998f879b948aa0968fa39b94a69f97a0d4c5a5e6c6ca8ce6d19ae5d5a8e4dab8e0dfc6dfe3d4db7ceee7a7a098a29d989e9c949c979297928d948f8a8f8c878e898488868186837e84827d897f7a8c827b8f867e938881958d869792899c958ea29a90a79d95a9a298bae2f6c1f3f5cafff7f2a2fff7b1ffffc772ffd67096f87d9aff7cc19e99c5ad99a9a49ca5a099a19c979e999199948f96918c938e898f8a858c878289867f8d8681908981938c84998f879c928d9e978fa39b94a8a096aba39cd0e4ffe0fe77e9ff76ffa79bffb89affca98ffdb98aefea6b3ffa4b9ffa3e4b2c3e6c0c0e8cfbbaca79fa7a29aa59d959f9a939c959097948d93918a918e868d8b83948a85978d889a908b9c958ea09893a59d95a9a298aca59ee7e497f5fc9bffff9cffff9dffb7c3ffcac2bdefd2c5ffd1cbffced0ffcefeb0f1ffc2efffd2ebffdfe4ffeadcaea6a1a9a49ca69f97a19c949e99919b968b97928b948f88968f8a9a928d9c9590a29a93a59d98a9a29aaea69db0aba2fff3bdffffbeffffc1ffafebffc3ebd2ebfcd8fefbdffff8e6fff8ecfff4ffbfffffcfffffe1ffffeefffffbffb3aba4aea69fa9a49ca69f97a19c949e99919a958e97928b9a928d9c9590a09893a59d95a7a09baca59eafaaa0b4afa5fffedbffffe0ffffe3d8ccffe0e0ffe6f6ffeffffff6fffffdffffffffffffc7ffffd9ffffebfffff8ffb1ffffb4afa7b1a9a2aca59ea9a29aa59d98a29a939e978f9b938f9b938f9e9792a19a95a49f97a9a29aaca79fb1a9a2b6aea7fffffcffffffb7ffffead1fff6e7fffcfcffffffffffffffffffffffbcffffceffffe592c5ffa2c8ff9dc8ff99b6aea7b1a9a2aea69fa9a29aa79d98a19a959e97929b938f99948f9c978f9f9a93a49f95a7a29aaca59eb1a9a2b4afa5b1ffffbcfffff1bffffbd3ffffe8ffffff93ffff92ffff8effff8dffc4b7ffd5b5d1fcc2d5ffc1d7ffb9d8ffb3b4ada5b1a7a3aca59eaaa098a59d95a29a939f95909c928d97928b9a958e9e9991a19c94a49f97a9a49caea69fb3aba4c4ff83cfff84ffc4aeffd9afffedafffffaeffffadffffaaffb0d3d3d5e2d8e9dfdbfadbe1ffd7e2ffd3e2ffccb3a9a2afa5a0a9a29aa79d95a29a939e978f9c928d998f8c92908895938b98968e9e9991a19c94a69f97a9a49cada89ec8ff98fca9c0ffbfc4ffd4c5ffe7c4fffcc3ffffc0ffffbfd4bdf7d8d1f6dee2f1e3f4efe7ffece7ffe5e7ffddafa5a0a9a29aa79d98a298939f95909a928d978d8b938c878d8b83918e8693918a97948a9a97909f9a93a59d95a7a29aaca79dfba1ceffb6d1ffcbd2ffdcd2ffefd1a3ffe0a9ffddd4b6ffdbc7ffded7ffe4e7fbe6f5f5e9fff0ada39ca7a098a59b93a098919d938e998f8c958b899288868f858389867f8a8a808d8d8392908695938998968c9e9991a09e94a5a196a9a49affaad9ffbbd9ffced89defe8a2ffe8cb99ffd0abffd6bbffdccaffded7fce2e5fba9a29aa79d98a29a939f95909a928d978d88948a858f87828c847f8a817e82827a85857b88887e8b8b7f8f8c8594918797948a9c978d9f9a90a29d96a8a0968cb9e692c9e797d8e59de8e3c08cffc79affd2ad69d4bb69d9c766a89e97a39b94a098919d938e998f8c958b869388839083818a827d877d7b847c7a7f7f7580807683837a87877c8a8a808f8c82938e869593899896899e998fa19c92a59d9390b85995c45999d258b98071be8c71c29a70c7a76da59d93a29a909f95909c928d978f88948a859187828c847f897f7c857e79837976817775797c727b7d737e817781847785857b8a887e8d8b81918e8496918799948a9e978d9f9a8ea39c8fa59d91a49f92a69f92a59d93a59d91a39c92a0988e9d958b9a928b978d88928a838f85838c8280897f7a867c798079777d76737c7472
bright31|200|7b716a7d736e80766e827b73857e778a827b8d867e928a80958d869a92889c958ea0988ea29a93a29d93a59d95a49f95a49f95a59d95a39b949f9a939c978f99948f96918c918c898e898488868386838084827d817e797e7b767a7a757e766e817770847b73877f758a827b8d887e928a80958d869a928b9f958da29a93a59d9386c79aa775b6ab83b3b090b3b49eb1b9aaafbdb8aea59d98a19c949e99949a959096918e938e898d8b868a888387858084827d80807b7f7d78847b73867c77897f7a8c847d91877f938c84998f879b948aa0968fa39b94a69f97a0d4c5a5e6c6ca8ce6d19ae5d5a8e4dab8e0dfc6dfe3d4db7ceee7a7a098a29d989e9c949c979297928d948f8a8f8c878e898488868186837e84827d897f7a8c827b8f867e938881958d869792899c958ea29a90a79d95a9a298bae2f6c1f3f5cafff7f2a2fff7b1ffffc772ffd67096f87d9aff7cc19e99c5ad99a9a49ca5a099a19c979e999199948f96918c938e898f8a858c878289867f8d8681908981938c84998f879c928d9e978fa39b94a8a096aba39cd0e4ffe0fe77e9ff76ffa79bffb89affca98ffdb98aefea6b3ffa4b9ffa3e4b2c3e6c0c0e8cfbbaca79fa7a29aa59d959f9a939c959097948d93918a918e868d8b83948a85978d889a908b9c958ea09893a59d95a9a298aca59ee7e497f5fc9bffff9cffff9dffb7c3ffcac2bdefd2c5ffd1cbffced0ffcefeb0f1ffc2efffd2ebffdfe4ffeadcaea6a1a9a49ca69f97a19c949e99919b968b97928b948f88968f8a9a928d9c9590a29a93a59d98a9a29aaea69db0aba2fff3bdffffbeffffc1ffafebffc3ebd2ebfcd8fefbdffff8e6fff8ecfff4ffbfffffcfffffe1ffffeefffffbffb3aba4aea69fa9a49ca69f97a19c949e99919a958e97928b9a928d9c9590a09893a59d95a7a09baca59eafaaa0b4afa5fffedbffffe0ffffe3d8ccffe0e0ffe6f6ffeffffff6fffffdffffffffffffc7ffffd9ffffebfffff8ffb1ffffb4afa7b1a9a2aca59ea9a29aa59d98a29a939e978f9b938f9b938f9e9792a19a95a49f97a9a29aaca79fb1a9a2b6aea7fffffcffffffb7ffffead1fff6e7fffcfcffffffffffffffffffffffbcffffceffffe592c5ffa2c8ff9dc8ff99b6aea7b1a9a2aea69fa9a29aa79d98a19a959e97929b938f99948f9c978f9f9a93a49f95a7a29aaca59eb1a9a2b4afa5b1ffffbcfffff1bffffbd3ffffe8ffffff93ffff92ffff8effff8dffc4b7ffd5b5d1fcc2d5ffc1d7ffb9d8ffb3b4ada5b1a7a3aca59eaaa098a59d95a29a939f95909c928d97928b9a958e9e9991a19c94a49f97a9a49caea69fb3aba4c4ff83cfff84ffc4aeffd9afffedafffffaeffffadffffaaffb0d3d3d5e2d8e9dfdbfadbe1ffd7e2ffd3e2ffccb3a9a2afa5a0a9a29aa79d95a29a939e978f9c928d998f8c92908895938b98968e9e9991a19c94a69f97a9a49cada89ec8ff98fca9c0ffbfc4ffd4c5ffe7c4fffcc3ffffc0ffffbfd4bdf7d8d1f6dee2f1e3f4efe7ffece7ffe5e7ffddafa5a0a9a29aa79d98a298939f95909a928d978d8b938c878d8b83918e8693918a97948a9a97909f9a93a59d95a7a29aaca79dfba1ceffb6d1ffcbd2ffdcd2ffefd1a3ffe0a9ffddd4b6ffdbc7ffded7ffe4e7fbe6f5f5e9fff0ada39ca7a098a59b93a098919d938e998f8c958b899288868f858389867f8a8a808d8d8392908695938998968c9e9991a09e94a5a196a9a49affaad9ffbbd9ffced89defe8a2ffe8cb99ffd0abffd6bbffdccaffded7fce2e5fba9a29aa79d98a29a939f95909a928d978d88948a858f87828c847f8a817e82827a85857b88887e8b8b7f8f8c8594918797948a9c978d9f9a90a29d96a8a0968cb9e692c9e797d8e59de8e3c08cffc79affd2ad69d4bb69d9c766a89e97a39b94a098919d938e998f8c958b869388839083818a827d877d7b847c7a7f7f7580807683837a87877c8a8a808f8c82938e869593899896899e998fa19c92a59d9390b85995c45999d258b98071be8c71c29a70c7a76da59d93a29a909f95909c928d978f88948a859187828c847f897f7c857e79837976817775797c727b7d737e817781847785857b8a887e8d8b81918e8496918799948a9e978d9f9a8ea39c8fa59d91a49f92a69f92a59d93a59d91a39c92a0988e9d958b9a928b978d88928a838f85838c8280897f7a867c798079777d76737c7472
"#;

/// A PicasaPy Lomo effektjét alkalmazza a teljes láncból kapott paraméterekkel.
///
/// A lánc a Blur és Fade értéket olvassa, alapértékük 50 és 0. A PicasaPy
/// renderelője ezeket a Lomo lépésnél nem vágja a csúszkatartományra. A
/// belső ragyogás saját 253 képpontos sugárkorlátot használ, a Fade pedig
/// belsőleg 0 és 100 közé kerül.
pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let blur = szam_parameter(parameterek, 0, 50.0)?;
    let fade = szam_parameter(parameterek, 1, 0.0)?;
    if kep.width() == 0 || kep.height() == 0 {
        return Ok(kep.clone());
    }

    let maszk = kormaszk(kep.width(), kep.height(), blur)?;
    let ragyogott = crate::alkalmaz_szigoruan(BELSO_RAGYOGAS_LANC, kep)?;
    let elmosott = nativ_elmosas(&ragyogott, 20.0);
    let maszkolt = maszkolt_keveres(&ragyogott, &elmosott, &maszk);
    let szinmatrixolt = lomo_szinmatrix(&maszkolt);
    Ok(alpha_keveres(kep, &szinmatrixolt, fade))
}

fn szam_parameter(
    parameterek: &[String],
    index: usize,
    alap: f64,
) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    let ertek = nyers
        .trim()
        .parse::<f64>()
        .map_err(|_| crate::Hiba::HibasParameter {
            effekt: NEV.to_owned(),
            ok: nyers.clone(),
        })?;
    Ok(if ertek.is_finite() { ertek } else { alap })
}

fn kormaszk(szelesseg: u32, magassag: u32, blur: f64) -> Result<Vec<u8>, crate::Hiba> {
    let kulso_sugar = f64::from(szelesseg.max(magassag)) / 2.0;
    let belso_sugar = kulso_sugar * 0.5;
    let kulso_atmenet_sugar = kulso_sugar * (2.0 - blur / 100.0);
    let cx = f64::from(szelesseg) / 2.0;
    let cy = f64::from(magassag) / 2.0;

    if kulso_atmenet_sugar <= belso_sugar {
        return Ok((0..magassag)
            .flat_map(|y| {
                (0..szelesseg).map(move |x| {
                    let dx = (x as f32 + 0.5) - cx as f32;
                    let dy = (y as f32 + 0.5) - cy as f32;
                    if dx.hypot(dy) >= belso_sugar as f32 {
                        u8::MAX
                    } else {
                        0
                    }
                })
            })
            .collect());
    }

    let kulso_atmenet_sugar_f64 = kulso_atmenet_sugar;
    let kulso_atmenet_sugar = kulso_atmenet_sugar_f64 as f32;
    let box_magassag_f = 2.0_f32 * (belso_sugar as f32).max(kulso_atmenet_sugar);
    let box_szelesseg_f = box_magassag_f;
    if !kulso_atmenet_sugar.is_finite() || !box_magassag_f.is_finite() {
        return Err(crate::Hiba::HibasParameter {
            effekt: NEV.to_owned(),
            ok: blur.to_string(),
        });
    }

    let box_magassag = nearest_even_f32(box_magassag_f);
    let box_szelesseg = nearest_even_f32(box_szelesseg_f);
    if box_magassag < 1.0 || box_szelesseg < 1.0 {
        return Err(crate::Hiba::HibasParameter {
            effekt: NEV.to_owned(),
            ok: blur.to_string(),
        });
    }
    let left = nearest_even_f32(cx as f32 - box_szelesseg_f * 0.5);
    let top = nearest_even_f32(cy as f32 - box_magassag_f * 0.5);
    let box_cx = left + box_szelesseg * 0.5;
    let box_cy = top + box_magassag * 0.5;
    let scale_x = (1_638.4_f32 / box_szelesseg) * 79.6875_f32;
    let scale_y = (1_638.4_f32 / box_magassag) * 79.6875_f32;

    let stops = kormaszk_megallo_tabla(belso_sugar, kulso_atmenet_sugar_f64);
    Ok((0..magassag)
        .flat_map(|y| {
            (0..szelesseg).map(move |x| {
                let ux = (x as f32 - box_cx) * scale_x;
                let vy = (y as f32 - box_cy) * scale_y;
                let ux_negyzet = ux * ux;
                let vy_negyzet = vy * vy;
                let tavolsag_negyzet = ux_negyzet + vy_negyzet;
                let pozicio = nearest_even(tavolsag_negyzet.sqrt()).clamp(0, 0xff00);
                let rekesz = (pozicio >> 8) as usize;
                let tort = pozicio & 0xff;
                ((i64::from(stops[rekesz + 1]) * tort
                    + i64::from(stops[rekesz]) * (256 - tort))
                    >> 8) as u8
            })
        })
        .collect())
}

fn nearest_even_f32(ertek: f32) -> f32 {
    let also = ertek.floor();
    let tort = ertek - also;
    if tort < 0.5 || (tort == 0.5 && (also as i64) % 2 == 0) {
        also
    } else {
        also + 1.0
    }
}

fn kormaszk_megallo_tabla(belso_sugar_f64: f64, kulso_sugar_f64: f64) -> [u8; 257] {
    let sugar_f64 = belso_sugar_f64.max(kulso_sugar_f64);
    let p1 = (255.0_f64 * belso_sugar_f64 / sugar_f64).trunc() as usize;
    let mut tabla = [0_u8; 257];
    if p1 < 255 {
        for (index, cel) in tabla.iter_mut().enumerate().take(255).skip(p1) {
            let arany = (index - p1) as f32 / (255 - p1) as f32;
            *cel = (255.0_f64 * f64::from(arany)).trunc() as u8;
        }
    }
    tabla[255] = u8::MAX;
    tabla[256] = u8::MAX;
    tabla
}

fn nearest_even(ertek: f32) -> i64 {
    let also = ertek.floor() as i64;
    let tort = ertek - also as f32;
    if tort < 0.5 || (tort == 0.5 && also % 2 == 0) {
        also
    } else {
        also + 1
    }
}

fn nativ_elmosas(kep: &image::RgbImage, sugar: f64) -> image::RgbImage {
    let szelesseg = kep.width() as usize;
    let magassag = kep.height() as usize;
    if szelesseg == 0 || magassag == 0 {
        return kep.clone();
    }
    let sugar = sugar as f32;
    let sugar = if sugar > 255.0 { 255.0 } else { sugar };
    let sugar = if sugar.is_nan() || sugar < 1.0 {
        0.0
    } else if sugar > 5.0 && sugar < 5.13 {
        5.13
    } else if sugar > 4.0 && sugar < 4.13 {
        4.13
    } else if (3.0..3.0625).contains(&sugar) {
        3.0625
    } else if sugar > 2.0 && sugar < 2.065 {
        2.065
    } else {
        sugar
    };
    let x_sugar = sugar.clamp(0.0, 253.0).min(szelesseg as f32 * 0.5);
    let y_sugar = sugar.clamp(0.0, 253.0).min(magassag as f32 * 0.5);
    let mut pixels: Vec<[u8; 3]> = kep.pixels().map(|pixel| pixel.0).collect();

    for (sugar, vizszintes, hossz) in [
        (x_sugar, true, szelesseg),
        (y_sugar, false, magassag),
    ] {
        if hossz < 2 || sugar <= 1.0 {
            continue;
        }
        let egyutthatok = blur_egyutthatok(sugar);
        for _ in 0..ELMOSAS_MINOSEGE {
            pixels = doboz_menet(&pixels, szelesseg, magassag, vizszintes, egyutthatok);
        }
    }

    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        image::Rgb(pixels[y as usize * szelesseg + x as usize])
    })
}

#[derive(Clone, Copy)]
struct BlurEgyutthatok {
    k: u32,
    tavolsag: usize,
    szelso_suly: u32,
    oszto: u32,
}

fn blur_egyutthatok(sugar: f32) -> BlurEgyutthatok {
    let mut egesz = sugar.trunc() as i32;
    let mut k = 6_u32;
    if egesz > 1 {
        while k != 0 {
            k -= 1;
            egesz >>= 1;
            if egesz <= 1 {
                break;
            }
        }
    }
    if k != 0 {
        let resz = ((f64::from(sugar) - 1.0) * f64::from(1_u32 << (k - 1))).trunc() as u32;
        let maszk = (1_u32 << k) - 1;
        return BlurEgyutthatok {
            k,
            tavolsag: (((resz & !maszk) >> k) + 1) as usize,
            szelso_suly: resz & maszk,
            oszto: (1_u32 << k) + 2 * resz,
        };
    }
    let eltolva = f64::from((sugar - 1.0).ceil()) * -0.5;
    let tavolsag = (1 - eltolva.trunc() as i32) as usize;
    BlurEgyutthatok {
        k,
        tavolsag,
        szelso_suly: 0,
        oszto: (2 * tavolsag - 1) as u32,
    }
}

fn doboz_menet(
    pixels: &[[u8; 3]],
    szelesseg: usize,
    magassag: usize,
    vizszintes: bool,
    egyutthatok: BlurEgyutthatok,
) -> Vec<[u8; 3]> {
    let mut eredmeny = vec![[0_u8; 3]; pixels.len()];
    let tengelyhossz = if vizszintes { szelesseg } else { magassag };
    let belso_suly = 1_u32 << egyutthatok.k;
    for y in 0..magassag {
        for x in 0..szelesseg {
            let pozicio = if vizszintes { x } else { y };
            let mut osszegek = [0_u64; 3];
            for offset in -(egyutthatok.tavolsag as isize)..=(egyutthatok.tavolsag as isize) {
                let tavolsag = offset.unsigned_abs();
                let suly = if tavolsag == egyutthatok.tavolsag {
                    egyutthatok.szelso_suly
                } else {
                    belso_suly
                };
                let mintapozicio =
                    (pozicio as isize + offset).clamp(0, tengelyhossz as isize - 1) as usize;
                let index = if vizszintes {
                    y * szelesseg + mintapozicio
                } else {
                    mintapozicio * szelesseg + x
                };
                for (osszeg, csatorna) in osszegek.iter_mut().zip(pixels[index]) {
                    *osszeg += u64::from(csatorna) * u64::from(suly);
                }
            }
            let index = y * szelesseg + x;
            eredmeny[index] = std::array::from_fn(|csatorna| {
                (osszegek[csatorna] / u64::from(egyutthatok.oszto)) as u8
            });
        }
    }
    eredmeny
}

fn maszkolt_keveres(
    alap: &image::RgbImage,
    felso: &image::RgbImage,
    maszk: &[u8],
) -> image::RgbImage {
    image::RgbImage::from_fn(alap.width(), alap.height(), |x, y| {
        let index = y as usize * alap.width() as usize + x as usize;
        let also = alap.get_pixel(x, y);
        let felso = felso.get_pixel(x, y);
        let alfa = i32::from(maszk[index]);
        image::Rgb(std::array::from_fn(|csatorna| {
            ((i32::from(felso[csatorna]) * alfa
                + i32::from(also[csatorna]) * (255 - alfa))
                / 255) as u8
        }))
    })
}

fn lomo_szinmatrix(kep: &image::RgbImage) -> image::RgbImage {
    let telitettseg = 1.0_f64 + 20.0 * 3.0 / 100.0;
    let w = 1.0 - telitettseg;
    let sulyok = [0.3086_f64, 0.6094, 0.0820];
    let mut saturation = matrix_azonossag();
    for (sor, sor_matrix) in saturation.iter_mut().enumerate().take(3) {
        for (oszlop, suly) in sulyok.iter().enumerate() {
            sor_matrix[oszlop] = (w * suly) as f32;
        }
        sor_matrix[sor] += telitettseg as f32;
    }

    // A natív kontraszttábla 35. bejegyzése 0,56.
    let kontraszt = 1.0_f64 + 0.56;
    let mut contrast = matrix_azonossag();
    for (sor, elem) in contrast.iter_mut().enumerate().take(3) {
        elem[sor] = kontraszt as f32;
        elem[3] = ((1.0 - kontraszt) * 63.5) as f32;
    }
    let mut brightness = matrix_azonossag();
    for elem in brightness.iter_mut().take(3) {
        elem[3] = 5.0;
    }

    let matrix = matrix_szorzas(matrix_szorzas(saturation, contrast), brightness);
    let mut coeff = [[0_i64; 3]; 3];
    let mut bias = [0_i64; 3];
    for sor in 0..3 {
        for oszlop in 0..3 {
            let scaled = f64::from(matrix[sor][oszlop]) * 2048.0;
            coeff[sor][oszlop] =
                (scaled + if scaled < 0.0 { -0.5 } else { 0.5 }).trunc() as i64;
        }
        let scaled = f64::from(matrix[sor][3]) * 4.0;
        bias[sor] =
            (scaled + if scaled < 0.0 { -0.5 } else { 0.5 }).trunc() as i64 + 2;
    }
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let bemenet = kep.get_pixel(x, y);
        image::Rgb(std::array::from_fn(|sor| {
            let mut osszeg = bias[sor];
            for oszlop in 0..3 {
                osszeg += (coeff[sor][oszlop] * i64::from(bemenet[oszlop])) >> 9;
            }
            (osszeg >> 2).clamp(0, 255) as u8
        }))
    })
}

fn matrix_azonossag() -> [[f32; 4]; 4] {
    let mut matrix = [[0.0_f32; 4]; 4];
    for (index, sor) in matrix.iter_mut().enumerate() {
        sor[index] = 1.0;
    }
    matrix
}

fn matrix_szorzas(elso: [[f32; 4]; 4], masodik: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut eredmeny = [[0.0_f32; 4]; 4];
    for sor in 0..4 {
        for oszlop in 0..4 {
            let mut reszosszeg = 0.0_f32;
            for index in 0..4 {
                reszosszeg = (f64::from(reszosszeg)
                    + f64::from(elso[sor][index]) * f64::from(masodik[index][oszlop]))
                    as f32;
            }
            eredmeny[sor][oszlop] = reszosszeg;
        }
    }
    eredmeny
}

fn alpha_keveres(
    alap: &image::RgbImage,
    felso: &image::RgbImage,
    fade: f64,
) -> image::RgbImage {
    let alfa = (1.0 - fade / 100.0).clamp(0.0, 1.0) as f32;
    if alfa.to_bits().abs_diff(1.0_f32.to_bits()) < 8 {
        return felso.clone();
    }
    if alfa.to_bits().abs_diff(0.0_f32.to_bits()) < 8 {
        return alap.clone();
    }
    let mut suly = (alfa * 256.0_f32).trunc() as i32;
    if suly > 0 {
        suly -= 1;
    }
    image::RgbImage::from_fn(alap.width(), alap.height(), |x, y| {
        let also = alap.get_pixel(x, y);
        let felso = felso.get_pixel(x, y);
        let utolso_paratlan = alap.width() % 2 == 1 && x + 1 == alap.width();
        image::Rgb(std::array::from_fn(|csatorna| {
            let also = i32::from(also[csatorna]);
            let felso = i32::from(felso[csatorna]);
            let ertek = if utolso_paratlan {
                felso + (((also - felso) * suly) >> 8)
            } else {
                (also * (255 - suly) + felso * suly) >> 8
            };
            ertek.clamp(0, 255) as u8
        }))
    })
}

#[cfg(test)]
mod tesztek {
    use super::{
        alkalmaz, PICASAPY_ELVARASOK, PICASAPY_KORMASZK_ELVARASOK, PICASAPY_VILAGOS_ELVARASOK,
    };

    fn tesztkep(szelesseg: u32, magassag: u32) -> image::RgbImage {
        image::RgbImage::from_fn(szelesseg, magassag, |x, y| {
            image::Rgb([
                ((31 * x + 19 * y + 7) % 256) as u8,
                ((13 * x + 47 * y + 41) % 256) as u8,
                ((71 * x + 23 * y + 3) % 256) as u8,
            ])
        })
    }

    fn vilagos_tesztkep() -> image::RgbImage {
        image::RgbImage::from_fn(31, 17, |x, y| {
            image::Rgb([
                (180 + (7 * x + 11 * y) % 76) as u8,
                (170 + (13 * x + 5 * y) % 86) as u8,
                (160 + (3 * x + 17 * y) % 96) as u8,
            ])
        })
    }

    fn rgb(hex: &str) -> Result<[u8; 3], std::num::ParseIntError> {
        Ok([
            u8::from_str_radix(&hex[0..2], 16)?,
            u8::from_str_radix(&hex[2..4], 16)?,
            u8::from_str_radix(&hex[4..6], 16)?,
        ])
    }

    #[test]
    fn kormaszk_kerekitesi_hatarok_a_picasapy_teljes_lancabol() -> Result<(), Box<dyn std::error::Error>> {
        let mut elteresek = Vec::new();
        for sor in PICASAPY_KORMASZK_ELVARASOK.trim().lines() {
            let mezok: Vec<_> = sor.split('|').collect();
            let szelesseg: u32 = mezok[1].parse()?;
            let magassag: u32 = mezok[2].parse()?;
            let kep = tesztkep(szelesseg, magassag);
            let eredmeny = crate::alkalmaz_szigoruan(mezok[3], &kep)?;
            for minta in mezok[4].split(';') {
                let minta: Vec<_> = minta.split(',').collect();
                let x: u32 = minta[0].parse()?;
                let y: u32 = minta[1].parse()?;
                assert_eq!(kep.get_pixel(x, y).0, rgb(minta[2])?, "{}", mezok[0]);
                let vart = rgb(minta[3])?;
                let tenyleges = eredmeny.get_pixel(x, y).0;
                if tenyleges != vart {
                    elteresek.push(format!(
                        "{} ({x},{y}): {:?} != {:?}",
                        mezok[0], vart, tenyleges
                    ));
                }
            }
        }
        assert!(
            elteresek.is_empty(),
            "{} eltérő mért képpont: {}",
            elteresek.len(),
            elteresek.join("; ")
        );
        Ok(())
    }

    #[test]
    fn egypixeles_kepnel_a_nullara_kerekulo_blur_kimarad() -> Result<(), Box<dyn std::error::Error>> {
        let kep = image::RgbImage::from_pixel(1, 1, image::Rgb([81, 139, 204]));
        let lanc = "Lomo=1,149.9999999999,0;";
        assert_eq!(crate::alkalmaz(lanc, &kep)?, kep);
        assert!(matches!(
            crate::alkalmaz_szigoruan(lanc, &kep),
            Err(crate::Hiba::HibasParameter { effekt, .. }) if effekt == "lomo"
        ));
        Ok(())
    }

    #[test]
    fn picasapy_teljes_lanc_meresi_tabla_bitre_egyezik() -> Result<(), Box<dyn std::error::Error>> {
        for sor in PICASAPY_ELVARASOK.trim().lines() {
            let mezok: Vec<_> = sor.split('|').collect();
            let szelesseg = mezok[1].parse()?;
            let magassag = mezok[2].parse()?;
            let kep = tesztkep(szelesseg, magassag);
            let eredmeny = crate::alkalmaz_szigoruan(mezok[3], &kep)?;
            let mut elteresek = Vec::new();
            for minta in mezok[4].split(';') {
                let minta: Vec<_> = minta.split(',').collect();
                let x: u32 = minta[0].parse()?;
                let y: u32 = minta[1].parse()?;
                let vart_bemenet = rgb(minta[2])?;
                let vart_kimenet = rgb(minta[3])?;
                assert_eq!(kep.get_pixel(x, y).0, vart_bemenet, "{}", mezok[0]);
                let tenyleges = eredmeny.get_pixel(x, y).0;
                if tenyleges != vart_kimenet {
                    elteresek.push(format!(
                        "({x},{y}) {} != {}",
                        minta[3],
                        tenyleges
                            .iter()
                            .map(|csatorna| format!("{csatorna:02x}"))
                            .collect::<String>()
                    ));
                }
            }
            assert!(
                elteresek.is_empty(),
                "{}: {} mért képpont eltér: {}",
                mezok[0],
                elteresek.len(),
                elteresek.join("; ")
            );
        }
        Ok(())
    }

    #[test]
    fn vilagos_kepen_a_picasapy_teljes_lanc_osszes_blur_agat_bitre_egyeztet(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let kep = vilagos_tesztkep();
        for sor in PICASAPY_VILAGOS_ELVARASOK.trim().lines() {
            let mezok: Vec<_> = sor.split('|').collect();
            let lanc = format!("Lomo=1,{},0;", mezok[1]);
            let eredmeny = crate::alkalmaz_szigoruan(&lanc, &kep)?;
            let (parok, maradek) = mezok[2].as_bytes().as_chunks::<2>();
            assert!(maradek.is_empty(), "páratlan hex hossz: {lanc}");
            let mut vart = Vec::with_capacity(parok.len());
            for par in parok {
                vart.push(u8::from_str_radix(std::str::from_utf8(par)?, 16)?);
            }
            assert_eq!(eredmeny.dimensions(), (31, 17), "{lanc}");
            assert_eq!(eredmeny.as_raw(), &vart, "{lanc}");
        }
        Ok(())
    }

    #[test]
    fn picasapy_vegso_tulterhelesnel_a_lomo_kimarad_hiba_nelkul(
    ) -> Result<(), Box<dyn std::error::Error>> {
        for (szelesseg, magassag) in [(9, 5), (97, 61)] {
            let kep = tesztkep(szelesseg, magassag);
            let lanc = "Lomo=1,-1e300,0;";
            assert_eq!(crate::alkalmaz(lanc, &kep)?, kep);
            assert!(matches!(
                crate::alkalmaz_szigoruan(lanc, &kep),
                Err(crate::Hiba::HibasParameter { effekt, .. }) if effekt == "lomo"
            ));
        }
        Ok(())
    }

    #[test]
    fn mind_az_ot_rogzitett_picasapy_elvaras_bitre_egyezik(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let esetek: [(&[u8], &[u8], &str); 5] = [
            (
                include_bytes!("../../../../elvarasok/effekt/bemenet/alakzatok.png"),
                include_bytes!("../../../../elvarasok/effekt/lomo/alap__alakzatok.png"),
                "Lomo=1;",
            ),
            (
                include_bytes!("../../../../elvarasok/effekt/bemenet/borton.png"),
                include_bytes!("../../../../elvarasok/effekt/lomo/alap__borton.png"),
                "Lomo=1;",
            ),
            (
                include_bytes!("../../../../elvarasok/effekt/bemenet/szinatmenet.png"),
                include_bytes!("../../../../elvarasok/effekt/lomo/alap__szinatmenet.png"),
                "Lomo=1;",
            ),
            (
                include_bytes!("../../../../elvarasok/effekt/bemenet/borton.png"),
                include_bytes!("../../../../elvarasok/effekt/lomo/nem_alap__borton.png"),
                "Lomo=1,75,50;",
            ),
            (
                include_bytes!("../../../../elvarasok/effekt/bemenet/szinatmenet.png"),
                include_bytes!("../../../../elvarasok/effekt/lomo/nem_alap__szinatmenet.png"),
                "Lomo=1,75,50;",
            ),
        ];
        for (bemeneti_png, vart_png, lanc) in esetek {
            let bemenet = image::load_from_memory(bemeneti_png)?.to_rgb8();
            let vart = image::load_from_memory(vart_png)?.to_rgb8();
            let eredmeny = crate::alkalmaz_szigoruan(lanc, &bemenet)?;
            let mut elteresek = Vec::new();
            for (index, (tenyleges, elvart)) in
                eredmeny.pixels().zip(vart.pixels()).enumerate()
            {
                if tenyleges != elvart {
                    let x = index as u32 % eredmeny.width();
                    let y = index as u32 / eredmeny.width();
                    elteresek.push(format!("({x},{y}) {:?} != {:?}", tenyleges.0, elvart.0));
                }
            }
            assert!(
                elteresek.is_empty(),
                "{lanc}: {} eltérő képpont; első eltérések: {}",
                elteresek.len(),
                elteresek.iter().take(8).cloned().collect::<Vec<_>>().join("; ")
            );
        }
        Ok(())
    }

    #[test]
    fn hianyzo_es_nem_veges_parameterek_a_picasapy_alapertekeit_hasznaljak(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let kep = tesztkep(9, 5);
        let alap = crate::alkalmaz_szigoruan("Lomo=1;", &kep)?;
        assert_eq!(alap.get_pixel(0, 0).0, [5, 42, 32]);
        for lanc in ["Lomo=1;", "Lomo=1,nan,inf;", "Lomo=1,-inf,NaN;"] {
            assert_eq!(crate::alkalmaz(lanc, &kep), Ok(alap.clone()), "{lanc}");
        }
        Ok(())
    }

    #[test]
    fn ures_es_nem_szam_parameternel_a_lanc_kihagyja_a_hibas_effektet(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let kep = tesztkep(9, 5);
        let ervenyes = crate::alkalmaz_szigoruan("Lomo=1;", &kep)?;
        assert_eq!(ervenyes.get_pixel(0, 0).0, [5, 42, 32]);
        for lanc in ["Lomo=1,;", "Lomo=1,hibas,0;"] {
            assert_eq!(crate::alkalmaz(lanc, &kep), Ok(kep.clone()), "{lanc}");
            assert!(matches!(
                crate::alkalmaz_szigoruan(lanc, &kep),
                Err(crate::Hiba::HibasParameter { .. })
            ));
        }
        for parameterek in [vec![String::new()], vec!["hibas".to_owned()]] {
            assert!(matches!(
                alkalmaz(&kep, &parameterek),
                Err(crate::Hiba::HibasParameter { effekt, .. }) if effekt == "lomo"
            ));
        }
        Ok(())
    }

    #[test]
    fn ures_kepek_es_az_egypixeles_kep_panik_nelkul_futnak(
    ) -> Result<(), Box<dyn std::error::Error>> {
        for (szelesseg, magassag) in [(0, 0), (0, 5), (5, 0)] {
            let kep = image::RgbImage::new(szelesseg, magassag);
            let eredmeny = crate::alkalmaz_szigoruan("Lomo=1;", &kep)?;
            assert_eq!(eredmeny.dimensions(), kep.dimensions());
            if szelesseg == 0 || magassag == 0 {
                assert_eq!(eredmeny, kep);
            }
        }
        let egypixeles = image::RgbImage::from_pixel(1, 1, image::Rgb([81, 139, 204]));
        let eredmeny = crate::alkalmaz_szigoruan("Lomo=1;", &egypixeles)?;
        assert_eq!(eredmeny.get_pixel(0, 0).0, [56, 201, 255]);
        Ok(())
    }
}
