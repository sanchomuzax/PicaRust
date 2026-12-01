// A PicasaPy Lineáris homályosítás effektje.
pub const NEV: &str = "linblur";
pub const LANC_NEV: &str = "linblur";

// A PicasaPy 0740144f teljes parse_filters + apply_filters láncából mért tábla.
// A hibás paraméterszámú sorok elvárása a PicaRust lanc.rs láncvágási szabályát követi.
// A PICASAPY_ROOT mutasson a PicasaPy munkafára.
// Az alábbi előállító parancsot a PicaRust munkafa gyökeréből kell futtatni.
// ```sh
// mkdir -p .tmp/linblur/picasapy-src
// git -C "$PICASAPY_ROOT" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 src/picasapy | tar -xf - -C .tmp/linblur/picasapy-src
// PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=.tmp/linblur/picasapy-src/src python3 - <<'PY' > .tmp/linblur/linblur.csv
// import logging
// import sys
// 
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// 
// logging.disable(logging.CRITICAL)
// 
// 
// def source(width, height):
//     y, x = np.indices((height, width), dtype=np.uint64)
//     return np.stack(
//         ((43 * x + 17 * y + 19) % 256,
//          (11 * x + 71 * y + 83) % 256,
//          (29 * x + 37 * y + 151) % 256),
//         axis=-1,
//     ).astype(np.uint8)
// 
// 
// def digest(image):
//     fnv, weighted = 0xcbf29ce484222325, 0
//     for index, byte in enumerate(image.reshape(-1)):
//         fnv = ((fnv ^ int(byte)) * 0x100000001b3) & 0xffffffffffffffff
//         weighted = (weighted + (index + 1) * int(byte)) & 0xffffffffffffffff
//     return f"{fnv:016x}", f"{weighted:016x}"
// 
// 
// cases = [
//     ("default_odd_5x3", 5, 3, "linblur=1;", True),
//     ("default_even_6x4", 6, 4, "linblur=1;", True),
//     ("parameters_odd_9x7", 9, 7, "linblur=1,0.25,0.75,4.5;", True),
//     ("parameters_even_8x6", 8, 6, "linblur=1,1,1,10;", True),
//     ("outside_coordinates", 9, 7, "linblur=1,1.5,-0.25,3;", True),
//     ("amount_zero", 7, 5, "linblur=1,0.25,0.75,0;", True),
//     ("amount_min_clamp", 7, 5, "linblur=1,0.25,0.75,-1;", True),
//     ("amount_max", 7, 5, "linblur=1,0.5,0.5,10;", True),
//     ("amount_max_clamp", 7, 5, "linblur=1,0.5,0.5,11;", True),
//     ("puck_rounding_tie", 5, 5, "linblur=1,0.4,0.5,2;", True),
//     ("projection_both_caps", 17, 9, "linblur=1,0.2,0.2,2;", True),
//     ("projection_boundary_17x9", 17, 9, "linblur=1,0.17647058823529416,-0.5555555555555556,2;", True),
//     ("projection_integer_guard_65536", 4, 4, "linblur=1,32768,0.5,2;", True),
//     ("projection_integer_guard_65537", 4, 4, "linblur=1,32768.5,0.5,2;", True),
//     ("projection_integer_guard_40000", 4, 4, "linblur=1,20000,0,2;", True),
//     ("projection_integer_guard_equal_65536", 4, 4, "linblur=1,32768,0,2;", True),
//     ("projection_guard_large_y_positive", 5, 3, "linblur=1,0.5,1e300,2;", True),
//     ("projection_guard_large_y_negative", 5, 3, "linblur=1,0.5,-1e300,2;", True),
//     ("projection_guard_negative_disc", 5, 3, "linblur=1,-1e300,0.5,2;", True),
//     ("negative_disc_coordinate_floor", 5, 5, "linblur=1,0.5,-2.3,2;", True),
//     ("projection_inside_cap_17x9", 17, 9, "linblur=1,0.6470588235294118,-0.5555555555555556,2;", True),
//     ("projection_neg_inside_cap_17x9", 17, 9, "linblur=1,0.8823529411764706,-0.7777777777777778,2;", True),
//     ("center_identity", 5, 3, "linblur=1,0.1,0.1,2;", True),
//     ("zero_radius", 5, 3, "linblur=1,0,0.5,2;", True),
//     ("negative_radius", 7, 5, "linblur=1,-0.5,0.25,3;", True),
//     ("one_by_n", 1, 13, "linblur=1,0.5,0.25,3;", True),
//     ("n_by_one", 13, 1, "linblur=1,0.25,0.5,3;", True),
//     ("amount_nan", 5, 3, "linblur=1,0.25,0.75,nan;", True),
//     ("amount_inf", 5, 3, "linblur=1,0.25,0.75,inf;", True),
//     ("amount_overflow", 5, 3, "linblur=1,0.25,0.75,1e999;", True),
//     ("huge_finite_x", 5, 3, "linblur=1,1e300,0.5,2;", True),
//     ("overflowing_coordinate", 5, 3, "linblur=1,1e308,0.5,2;", True),
//     ("empty_x", 5, 3, "linblur=1,,0.75,3;", True),
//     ("nonnumeric_y", 5, 3, "linblur=1,0.25,nope,3;", True),
//     ("nonnumeric_amount", 5, 3, "linblur=1,0.25,0.75,nope;", True),
//     ("nan_x", 5, 3, "linblur=1,nan,0.75,3;", True),
//     ("inf_y", 5, 3, "linblur=1,0.25,inf,3;", True),
//     ("underscore_x", 7, 5, "linblur=1,1_0,0.5,3;", True),
//     ("whitespace_parameters", 9, 7, "linblur=1, 0.25 , 0.75 , 4 ;", True),
//     ("partial_arity", 5, 3, "linblur=1,0.25,0.75;", False),
//     ("extra_arity", 5, 3, "linblur=1,0.25,0.75,3,9;", False),
//     ("trailing_empty_amount", 5, 3, "linblur=1,0.25,0.75,;", False),
//     ("large_odd_1500x1001", 1500, 1001, "linblur=1,0.5,0.5,2;", True),
// ]
// 
// for name, width, height, chain, valid in cases:
//     original = source(width, height)
//     rendered = apply_filters(original.copy(), tuple(parse_filters(chain))).image
//     if not valid:
//         rendered = original.copy()
//     if width * height <= 64:
//         points = [(x, y) for y in range(height) for x in range(width)]
//     elif name == "projection_boundary_17x9":
//         points = sorted({(3, 0), (9, 0), (15, 0), (1, 6), (3, 6), (9, 6), (0, 0), (16, 8)}, key=lambda point: (point[1], point[0]))
//     elif name == "projection_inside_cap_17x9":
//         points = sorted({(15, 0), (16, 0), (0, 0), (8, 4), (16, 8)}, key=lambda point: (point[1], point[0]))
//     elif name == "projection_neg_inside_cap_17x9":
//         points = sorted({(5, 2), (6, 2), (0, 0), (8, 4), (16, 8)}, key=lambda point: (point[1], point[0]))
//     else:
//         points = sorted({
//             (0, 0), (1, 1), (width // 2, height // 2),
//             (width - 1, height - 1), (width - 1, 0), (0, height - 1),
//             (width // 2 - 1, height // 2), (width // 2 + 1, height // 2),
//         }, key=lambda point: (point[1], point[0]))
//     samples = ";".join(
//         f"{x},{y},{bytes(original[y, x]).hex()},{bytes(rendered[y, x]).hex()}"
//         for x, y in points
//     )
//     fnv, weighted = digest(rendered)
//     mode = "picasapy" if valid else "picarust-arity"
//     print(f"{name}|{width}|{height}|{chain}|{mode}|{samples}|{fnv}|{weighted}")
// PY
// ```
#[cfg(test)]
const PICASAPY_ELVARASOK: &str = r#"
default_odd_5x3|5|3|linblur=1;|picasapy|0,0,135397,467fa6;1,0,3e5eb4,557fa1;2,0,6969d1,697e96;3,0,9474ee,7b7a89;4,0,bf7f0b,a27c43;0,1,249abc,4989a7;1,1,4fa5d9,5887a1;2,1,7ab0f6,6c8494;3,1,a5bb13,919c4b;4,1,d0c630,cec431;0,2,35e1e1,4c90a9;1,2,60ecfe,5b8ea2;2,2,8bf71b,7cbf56;3,2,b60238,b40439;4,2,e10d55,e10d55|4eb88c0fe0103508|000000000001ed1a
default_even_6x4|6|4|linblur=1;|picasapy|0,0,135397,4a7394;1,0,3e5eb4,5b7490;2,0,6969d1,707587;3,0,9474ee,857579;4,0,bf7f0b,94776a;5,0,ea8a28,9c7861;0,1,249abc,4e778e;1,1,4fa5d9,5e778a;2,1,7ab0f6,727681;3,1,a5bb13,857474;4,1,d0c630,937566;5,1,fbd14d,c8a258;0,2,35e1e1,527785;1,2,60ecfe,617681;2,2,8bf71b,747379;3,2,b60238,856c6d;4,2,e10d55,b73d5d;5,2,0c1872,0f1971;0,3,462806,55727c;1,3,713323,647179;2,3,9c3e40,766e72;3,3,c7495d,a55a64;4,3,f2547a,ef5479;5,3,1d5f97,1d5f97|6c50fbcd2ac6cd59|0000000000048f37
parameters_odd_9x7|9|7|linblur=1,0.25,0.75,4.5;|picasapy|0,0,135397,4a7893;1,0,3e5eb4,587991;2,0,6969d1,697b8b;3,0,9474ee,777d7f;4,0,bf7f0b,7c8172;5,0,ea8a28,78856d;6,0,159545,6f8b6f;7,0,40a062,6a8f73;8,0,6bab7f,6b9277;0,1,249abc,507e8d;1,1,4fa5d9,5d7e8b;2,1,7ab0f6,6d7e86;3,1,a5bb13,797e7d;4,1,d0c630,7c7f74;5,1,fbd14d,778272;6,1,26dc6a,708775;7,1,51e787,6d8a7a;8,1,7cf2a4,6e8c7d;0,2,35e1e1,588182;1,2,60ecfe,647f81;2,2,8bf71b,727d7f;3,2,b60238,7b7b7b;4,2,e10d55,7b7a78;5,2,0c1872,767b79;6,2,37238f,717e7d;7,2,622eac,6f7d81;8,2,8d39c9,747d87;0,3,462806,618074;1,3,713323,6c7d76;2,3,9c3e40,777b79;3,3,c7495d,7d797a;4,3,f2547a,7c777b;5,3,1d5f97,707780;6,3,486ab4,6d7987;7,3,7375d1,747895;8,3,9e80ee,857caa;0,4,576f2b,6a856e;1,4,827a48,737f72;2,4,ad8565,7e7d76;3,4,d89082,897d7d;4,4,039b9f,5f8186;5,4,2ea6bc,5c8996;6,4,59b1d9,6795ad;7,4,84bcf6,80a3cc;8,4,afc713,a4b42b;0,5,68b650,6f906a;1,5,93c16d,7f9172;2,5,becc8a,969980;3,5,e9d7a7,b5a893;4,5,14e2c4,38bcac;5,5,3fede1,4bd2cb;6,5,6af8fe,6be7ee;7,5,95031b,930921;8,5,c00e38,be1039;0,6,79fd75,77c472;1,6,a40892,963488;2,6,cf13af,be2aa3;3,6,fa1ecc,eb29c2;4,6,2529e9,2a2de2;5,6,503406,503508;6,6,7b3f23,7b3f23;7,6,a64a40,a54a40;8,6,d1555d,d1555d|14a3e0a4d95b8b03|000000000021bc6a
parameters_even_8x6|8|6|linblur=1,1,1,10;|picasapy|0,0,135397,4d788e;1,0,3e5eb4,587a8b;2,0,6969d1,657c86;3,0,9474ee,6f7f7e;4,0,bf7f0b,738175;5,0,ea8a28,708470;6,0,159545,69876e;7,0,40a062,648a6f;0,1,249abc,527d88;1,1,4fa5d9,5c7e86;2,1,7ab0f6,687f82;3,1,a5bb13,70807d;4,1,d0c630,738277;5,1,fbd14d,6f8474;6,1,26dc6a,678975;7,1,51e787,639579;0,2,35e1e1,57807f;1,2,60ecfe,61807f;2,2,8bf71b,6b807d;3,2,b60238,72807c;4,2,e10d55,73817a;5,2,0c1872,6b7f7b;6,2,37238f,63777f;7,2,622eac,656a8c;0,3,462806,5d8074;1,3,713323,658176;2,3,9c3e40,6e8279;3,3,c7495d,73827b;4,3,f2547a,74827d;5,3,1d5f97,658083;6,3,486ab4,607d91;7,3,7375d1,6c7daa;0,4,576f2b,62846f;1,4,827a48,698572;2,4,ad8565,718678;3,4,d89082,74877d;4,4,039b9f,6b8983;5,4,2ea6bc,5f8d92;6,4,59b1d9,6198ab;7,4,84bcf6,7aa9d1;0,5,68b650,65896d;1,5,93c16d,6c8a72;2,5,becc8a,738b78;3,5,e9d7a7,798f80;4,5,14e2c4,63998e;5,5,3fede1,5caea9;6,5,6af8fe,69cbd0;7,5,95031b,8c1e33|eea15c2a603cdffb|000000000013e203
outside_coordinates|9|7|linblur=1,1.5,-0.25,3;|picasapy|0,0,135397,53798a;1,0,3e5eb4,5b7a88;2,0,6969d1,657b84;3,0,9474ee,6c7c7f;4,0,bf7f0b,727f76;5,0,ea8a28,7f826c;6,0,159545,568968;7,0,40a062,58926c;8,0,6bab7f,6b9f7c;0,1,249abc,577c85;1,1,4fa5d9,5f7c84;2,1,7ab0f6,687d82;3,1,a5bb13,6e7d7e;4,1,d0c630,748077;5,1,fbd14d,7f8873;6,1,26dc6a,5e9774;7,1,51e787,61af7f;8,1,7cf2a4,77cb95;0,2,35e1e1,5c7e80;1,2,60ecfe,647d80;2,2,8bf71b,6b7d7f;3,2,b60238,717c7d;4,2,e10d55,757a7a;5,2,0c1872,6a7579;6,2,37238f,656a7f;7,2,622eac,6b5e8e;8,2,8d39c9,8254ab;0,3,462806,628079;1,3,713323,697e7b;2,3,9c3e40,6f7d7c;3,3,c7495d,747b7c;4,3,f2547a,777b7b;5,3,1d5f97,6d797e;6,3,486ab4,6b7887;7,3,7375d1,73799c;8,3,9e80ee,8d7ebf;0,4,576f2b,678275;1,4,827a48,6d8078;2,4,ad8565,727e7a;3,4,d89082,767c7c;4,4,039b9f,747c7c;5,4,2ea6bc,707d80;6,4,59b1d9,71838c;7,4,84bcf6,7b90a7;8,4,afc713,96a542;0,5,68b650,6c8574;1,5,93c16d,718278;2,5,becc8a,76807a;3,5,e9d7a7,797c7c;4,5,14e2c4,777c7d;5,5,3fede1,738082;6,5,6af8fe,758b90;7,5,95031b,82525c;8,5,c00e38,9f4058;0,6,79fd75,6f8774;1,6,a40892,748378;2,6,cf13af,78807b;3,6,fa1ecc,7b7c7d;4,6,2529e9,797a7e;5,6,503406,777677;6,6,7b3f23,7a6f70;7,6,a64a40,886969;8,6,d1555d,a7656c|a87353cc6a02ee07|000000000021619a
amount_zero|7|5|linblur=1,0.25,0.75,0;|picasapy|0,0,135397,487491;1,0,3e5eb4,56768f;2,0,6969d1,687887;3,0,9474ee,767a7b;4,0,bf7f0b,7d7d6d;5,0,ea8a28,7a8065;6,0,159545,738364;0,1,249abc,4d798a;1,1,4fa5d9,5a7a88;2,1,7ab0f6,6a7a81;3,1,a5bb13,777a77;4,1,d0c630,7b7c6e;5,1,fbd14d,797f69;6,1,26dc6a,678a6a;0,2,35e1e1,53797e;1,2,60ecfe,5f797d;2,2,8bf71b,6d7879;3,2,b60238,787372;4,2,e10d55,84696d;5,2,0c1872,4d5571;6,2,37238f,494185;0,3,462806,59736f;1,3,713323,64726e;2,3,9c3e40,756e6b;3,3,c7495d,92656a;4,3,f2547a,c55f77;5,3,1d5f97,266193;6,3,486ab4,486ab2;0,4,576f2b,5b7260;1,4,827a48,70765e;2,4,ad8565,977f68;3,4,d89082,cb8c80;4,4,039b9f,059a9e;5,4,2ea6bc,2ea5bb;6,4,59b1d9,59b1d9|00b4f1afbed8a356|00000000000a09e4
amount_min_clamp|7|5|linblur=1,0.25,0.75,-1;|picasapy|0,0,135397,487491;1,0,3e5eb4,56768f;2,0,6969d1,687887;3,0,9474ee,767a7b;4,0,bf7f0b,7d7d6d;5,0,ea8a28,7a8065;6,0,159545,738364;0,1,249abc,4d798a;1,1,4fa5d9,5a7a88;2,1,7ab0f6,6a7a81;3,1,a5bb13,777a77;4,1,d0c630,7b7c6e;5,1,fbd14d,797f69;6,1,26dc6a,678a6a;0,2,35e1e1,53797e;1,2,60ecfe,5f797d;2,2,8bf71b,6d7879;3,2,b60238,787372;4,2,e10d55,84696d;5,2,0c1872,4d5571;6,2,37238f,494185;0,3,462806,59736f;1,3,713323,64726e;2,3,9c3e40,756e6b;3,3,c7495d,92656a;4,3,f2547a,c55f77;5,3,1d5f97,266193;6,3,486ab4,486ab2;0,4,576f2b,5b7260;1,4,827a48,70765e;2,4,ad8565,977f68;3,4,d89082,cb8c80;4,4,039b9f,059a9e;5,4,2ea6bc,2ea5bb;6,4,59b1d9,59b1d9|00b4f1afbed8a356|00000000000a09e4
amount_max|7|5|linblur=1,0.5,0.5,10;|picasapy|0,0,135397,497490;1,0,3e5eb4,57768d;2,0,6969d1,687886;3,0,9474ee,757a7a;4,0,bf7f0b,7d7c6b;5,0,ea8a28,a0824f;6,0,159545,209248;0,1,249abc,4d7989;1,1,4fa5d9,5a7987;2,1,7ab0f6,6a7a81;3,1,a5bb13,767a77;4,1,d0c630,848366;5,1,fbd14d,cbb357;6,1,26dc6a,27d96a;0,2,35e1e1,53797e;1,2,60ecfe,5f797c;2,2,8bf71b,6d7879;3,2,b60238,777372;4,2,e10d55,9c5067;5,2,0c1872,182371;6,2,37238f,37238e;0,3,462806,59746f;1,3,713323,647470;2,3,9c3e40,707571;3,3,c7495d,7f6e6f;4,3,f2547a,c55f77;5,3,1d5f97,1e5f96;6,3,486ab4,486ab4;0,4,576f2b,5c7368;1,4,827a48,67746b;2,4,ad8565,72756e;3,4,d89082,987e77;4,4,039b9f,11969a;5,4,2ea6bc,2ea5bb;6,4,59b1d9,59b1d9|70fdf9bcc75f5299|000000000009d0ee
amount_max_clamp|7|5|linblur=1,0.5,0.5,11;|picasapy|0,0,135397,497490;1,0,3e5eb4,57768d;2,0,6969d1,687886;3,0,9474ee,757a7a;4,0,bf7f0b,7d7c6b;5,0,ea8a28,a0824f;6,0,159545,209248;0,1,249abc,4d7989;1,1,4fa5d9,5a7987;2,1,7ab0f6,6a7a81;3,1,a5bb13,767a77;4,1,d0c630,848366;5,1,fbd14d,cbb357;6,1,26dc6a,27d96a;0,2,35e1e1,53797e;1,2,60ecfe,5f797c;2,2,8bf71b,6d7879;3,2,b60238,777372;4,2,e10d55,9c5067;5,2,0c1872,182371;6,2,37238f,37238e;0,3,462806,59746f;1,3,713323,647470;2,3,9c3e40,707571;3,3,c7495d,7f6e6f;4,3,f2547a,c55f77;5,3,1d5f97,1e5f96;6,3,486ab4,486ab4;0,4,576f2b,5c7368;1,4,827a48,67746b;2,4,ad8565,72756e;3,4,d89082,987e77;4,4,039b9f,11969a;5,4,2ea6bc,2ea5bb;6,4,59b1d9,59b1d9|70fdf9bcc75f5299|000000000009d0ee
puck_rounding_tie|5|5|linblur=1,0.4,0.5,2;|picasapy|0,0,135397,4a7392;1,0,3e5eb4,5a7490;2,0,6969d1,6d758a;3,0,9474ee,7e7580;4,0,bf7f0b,897775;0,1,249abc,4f788a;1,1,4fa5d9,5f7888;2,1,7ab0f6,727882;3,1,a5bb13,827776;4,1,d0c630,ad9e51;0,2,35e1e1,56787d;1,2,60ecfe,65777c;2,2,8bf71b,777875;3,2,b60238,9d3a54;4,2,e10d55,df0f55;0,3,462806,5c736d;1,3,713323,6a706c;2,3,9c3e40,8b5856;3,3,c7495d,c5495d;4,3,f2547a,f2547a;0,4,576f2b,5e7164;1,4,827a48,767558;2,4,ad8565,ab8465;3,4,d89082,d89082;4,4,039b9f,039b9f|7f2c5e0567ca934f|0000000000052f83
projection_both_caps|17|9|linblur=1,0.2,0.2,2;|picasapy|0,0,135397,4b7794;16,0,c30367,c30367;1,1,4fa5d9,5d7d8c;7,4,84bcf6,7c827f;8,4,afc713,828479;9,4,dad230,a09f60;0,8,9b8bbf,898192;16,8,4b3b8f,4b3b8f|50b4f66e817ce1ea|0000000000cfbd16
projection_boundary_17x9|17|9|linblur=1,0.17647058823529416,-0.5555555555555556,2;|picasapy|0,0,135397,4b7794;3,0,9474ee,777d80;9,0,96b69c,96b69c;15,0,98f84a,98f84a;1,6,a40892,837d86;3,6,fa1ecc,807c84;9,6,fc607a,818280;16,8,4b3b8f,4c3c8e|877a209847d9c61c|0000000000ce079e
projection_integer_guard_65536|4|4|linblur=1,32768,0.5,2;|picasapy|0,0,135397,135296;1,0,3e5eb4,2857a4;2,0,6969d1,3d5db3;3,0,9474ee,5262c1;0,1,249abc,1b75a8;1,1,4fa5d9,307bb7;2,1,7ab0f6,4680c5;3,1,a5bb13,5b8655;0,2,35e1e1,2398bb;1,2,60ecfe,399ec9;2,2,8bf71b,4ea358;3,2,b60238,632a67;0,3,462806,2c3d4e;1,3,713323,41425c;2,3,9c3e40,56486b;3,3,c7495d,6c4d79|173cb668a9a2b786|000000000001ce95
projection_integer_guard_65537|4|4|linblur=1,32768.5,0.5,2;|picasapy|0,0,135397,135296;1,0,3e5eb4,2857a4;2,0,6969d1,3d5db3;3,0,9474ee,5262c1;0,1,249abc,1b75a8;1,1,4fa5d9,307bb7;2,1,7ab0f6,4680c5;3,1,a5bb13,5b8655;0,2,35e1e1,2398bb;1,2,60ecfe,399ec9;2,2,8bf71b,4ea358;3,2,b60238,632a67;0,3,462806,2c3d4e;1,3,713323,41425c;2,3,9c3e40,56486b;3,3,c7495d,6c4d79|173cb668a9a2b786|000000000001ce95
projection_integer_guard_40000|4|4|linblur=1,20000,0,2;|picasapy|0,0,135397,135296;1,0,3e5eb4,175399;2,0,6969d1,1c549c;3,0,9474ee,21559f;0,1,249abc,145a9a;1,1,4fa5d9,195b9d;2,1,7ab0f6,1e5ca0;3,1,a5bb13,235d87;0,2,35e1e1,16629e;1,2,60ecfe,1b63a1;2,2,8bf71b,206488;3,2,b60238,25488b;0,3,462806,184d85;1,3,713323,1d4e88;2,3,9c3e40,224f8c;3,3,c7495d,27508f|52da2a490aa93041|0000000000019663
projection_integer_guard_equal_65536|4|4|linblur=1,32768,0,2;|picasapy|0,0,135397,135296;1,0,3e5eb4,135296;2,0,6969d1,145297;3,0,9474ee,155297;0,1,249abc,135396;1,1,4fa5d9,135397;2,1,7ab0f6,155397;3,1,a5bb13,155493;0,2,35e1e1,135497;1,2,60ecfe,145497;2,2,8bf71b,155593;3,2,b60238,165094;0,3,462806,135193;1,3,713323,145194;2,3,9c3e40,155194;3,3,c7495d,165194|820b5211e1ef8801|00000000000188fb
projection_guard_large_y_positive|5|3|linblur=1,0.5,1e300,2;|picasapy|0,0,135397,2c699e;1,0,3e5eb4,496eaa;2,0,6969d1,6973b3;3,0,9474ee,8777ba;4,0,bf7f0b,a27c43;0,1,249abc,3691b1;1,1,4fa5d9,5395bc;2,1,7ab0f6,7299c4;3,1,a5bb13,919c4b;4,1,d0c630,aca054;0,2,35e1e1,40b8c4;1,2,60ecfe,5dbccf;2,2,8bf71b,7cbf56;3,2,b60238,9b415d;4,2,e10d55,b64466|c0e212181f11fb92|0000000000021ad4
projection_guard_large_y_negative|5|3|linblur=1,0.5,-1e300,2;|picasapy|0,0,135397,2c699e;1,0,3e5eb4,496eaa;2,0,6969d1,6973b3;3,0,9474ee,8777ba;4,0,bf7f0b,a27c43;0,1,249abc,3691b1;1,1,4fa5d9,5395bc;2,1,7ab0f6,7299c4;3,1,a5bb13,919c4b;4,1,d0c630,aca054;0,2,35e1e1,40b8c4;1,2,60ecfe,5dbccf;2,2,8bf71b,7cbf56;3,2,b60238,9b415d;4,2,e10d55,b64466|c0e212181f11fb92|0000000000021ad4
projection_guard_negative_disc|5|3|linblur=1,-1e300,0.5,2;|picasapy|0,0,135397,135397;1,0,3e5eb4,3e5eb4;2,0,6969d1,6969d1;3,0,9474ee,9474ee;4,0,bf7f0b,bf7f0b;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55|8f690c38639a6b47|0000000000022fd0
negative_disc_coordinate_floor|5|5|linblur=1,0.5,-2.3,2;|picasapy|0,0,135397,3d6b93;1,0,3e5eb4,526d99;2,0,6969d1,6b71a1;3,0,9474ee,8574aa;4,0,bf7f0b,9f7a48;0,1,249abc,4d7a8d;1,1,4fa5d9,5d7b8e;2,1,7ab0f6,727e8f;3,1,a5bb13,867f6a;4,1,d0c630,968566;0,2,35e1e1,56787d;1,2,60ecfe,64777d;2,2,8bf71b,767875;3,2,b60238,866f6f;4,2,e10d55,906e6c;0,3,462806,5d736d;1,3,713323,6a726e;2,3,9c3e40,7a736d;3,3,c7495d,87706b;4,3,f2547a,8d716a;0,4,576f2b,607266;1,4,827a48,6d7268;2,4,ad8565,7b7369;3,4,d89082,87716a;4,4,039b9f,8b726a|aba7bcc1ba74d9e8|0000000000050b4b
projection_inside_cap_17x9|17|9|linblur=1,0.6470588235294118,-0.5555555555555556,2;|picasapy|0,0,135397,4c7793;15,0,98f84a,97f74a;16,0,c30367,c30367;8,4,afc713,81847a;16,8,4b3b8f,4c3c8e|2bf7796643dde107|0000000000cd210d
projection_neg_inside_cap_17x9|17|9|linblur=1,0.8823529411764706,-0.7777777777777778,2;|picasapy|0,0,135397,4e7891;5,2,0c1872,787f78;6,2,37238f,77827b;8,4,afc713,80847a;16,8,4b3b8f,544888|7c9173dfb3b3c825|0000000000cccafa
center_identity|5|3|linblur=1,0.1,0.1,2;|picasapy|0,0,135397,135397;1,0,3e5eb4,3e5eb4;2,0,6969d1,6969d1;3,0,9474ee,9474ee;4,0,bf7f0b,bf7f0b;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55|8f690c38639a6b47|0000000000022fd0
zero_radius|5|3|linblur=1,0,0.5,2;|picasapy|0,0,135397,135397;1,0,3e5eb4,3e5eb4;2,0,6969d1,6969d1;3,0,9474ee,9474ee;4,0,bf7f0b,bf7f0b;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55|8f690c38639a6b47|0000000000022fd0
negative_radius|7|5|linblur=1,-0.5,0.25,3;|picasapy|0,0,135397,135397;1,0,3e5eb4,3e5eb4;2,0,6969d1,6969d1;3,0,9474ee,9474ee;4,0,bf7f0b,bf7f0b;5,0,ea8a28,ea8a28;6,0,159545,159545;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;5,1,fbd14d,fbd14d;6,1,26dc6a,26dc6a;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55;5,2,0c1872,0c1872;6,2,37238f,37238f;0,3,462806,462806;1,3,713323,713323;2,3,9c3e40,9c3e40;3,3,c7495d,c7495d;4,3,f2547a,f2547a;5,3,1d5f97,1d5f97;6,3,486ab4,486ab4;0,4,576f2b,576f2b;1,4,827a48,827a48;2,4,ad8565,ad8565;3,4,d89082,d89082;4,4,039b9f,039b9f;5,4,2ea6bc,2ea6bc;6,4,59b1d9,59b1d9|7139b6414da3e995|00000000000a16c8
one_by_n|1|13|linblur=1,0.5,0.25,3;|picasapy|0,0,135397,267393;0,1,249abc,2f7c8e;0,2,35e1e1,3a8282;0,3,462806,488270;0,4,576f2b,578768;0,5,68b650,678f6b;0,6,79fd75,779473;0,7,8a449a,87678a;0,8,9b8bbf,9a8abd;0,9,acd2e4,acd2e4;0,10,bd1909,bd1909;0,11,ce602e,ce602e;0,12,dfa753,dfa753|2c898a69087f843a|0000000000019031
n_by_one|13|1|linblur=1,0.25,0.5,3;|picasapy|0,0,135397,3c5f9e;1,0,3e5eb4,4c649d;2,0,6969d1,606b98;3,0,9474ee,72748a;4,0,bf7f0b,7d7e75;5,0,ea8a28,7e886a;6,0,159545,73936a;7,0,40a062,5a9e6c;8,0,6bab7f,6baa7f;9,0,96b69c,96b69c;10,0,c1c1b9,c1c1b9;11,0,ecccd6,ecccd6;12,0,17d7f3,17d7f3|1f6a4750fe9bef30|000000000001d76f
amount_nan|5|3|linblur=1,0.25,0.75,nan;|picasapy|0,0,135397,457fa6;1,0,3e5eb4,557fa1;2,0,6969d1,697e95;3,0,9474ee,7c7a89;4,0,bf7f0b,a37c43;0,1,249abc,4889a8;1,1,4fa5d9,5888a1;2,1,7ab0f6,6c8493;3,1,a5bb13,919c4b;4,1,d0c630,cec431;0,2,35e1e1,4b91aa;1,2,60ecfe,5b8fa2;2,2,8bf71b,7cbf56;3,2,b60238,b40439;4,2,e10d55,e10d55|c54098dd1964b488|000000000001ed6a
amount_inf|5|3|linblur=1,0.25,0.75,inf;|picasapy|0,0,135397,457fa6;1,0,3e5eb4,557fa1;2,0,6969d1,697e95;3,0,9474ee,7c7a89;4,0,bf7f0b,a37c43;0,1,249abc,4889a8;1,1,4fa5d9,5888a1;2,1,7ab0f6,6c8493;3,1,a5bb13,919c4b;4,1,d0c630,cec431;0,2,35e1e1,4b91aa;1,2,60ecfe,5b8fa2;2,2,8bf71b,7cbf56;3,2,b60238,b40439;4,2,e10d55,e10d55|c54098dd1964b488|000000000001ed6a
amount_overflow|5|3|linblur=1,0.25,0.75,1e999;|picasapy|0,0,135397,457fa6;1,0,3e5eb4,557fa1;2,0,6969d1,697e95;3,0,9474ee,7c7a89;4,0,bf7f0b,a37c43;0,1,249abc,4889a8;1,1,4fa5d9,5888a1;2,1,7ab0f6,6c8493;3,1,a5bb13,919c4b;4,1,d0c630,cec431;0,2,35e1e1,4b91aa;1,2,60ecfe,5b8fa2;2,2,8bf71b,7cbf56;3,2,b60238,b40439;4,2,e10d55,e10d55|c54098dd1964b488|000000000001ed6a
huge_finite_x|5|3|linblur=1,1e300,0.5,2;|picasapy|0,0,135397,135397;1,0,3e5eb4,2858a5;2,0,6969d1,3d5db3;3,0,9474ee,5263c2;4,0,bf7f0b,686851;0,1,249abc,1b76a9;1,1,4fa5d9,307bb7;2,1,7ab0f6,4681c6;3,1,a5bb13,5b8655;4,1,d0c630,708c63;0,2,35e1e1,2399bb;1,2,60ecfe,399eca;2,2,8bf71b,4ea459;3,2,b60238,632a67;4,2,e10d55,793076|1fe3f080385ff284|000000000001c366
overflowing_coordinate|5|3|linblur=1,1e308,0.5,2;|picasapy|0,0,135397,135397;1,0,3e5eb4,3e5eb4;2,0,6969d1,6969d1;3,0,9474ee,9474ee;4,0,bf7f0b,bf7f0b;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55|8f690c38639a6b47|0000000000022fd0
empty_x|5|3|linblur=1,,0.75,3;|picasapy|0,0,135397,135397;1,0,3e5eb4,3e5eb4;2,0,6969d1,6969d1;3,0,9474ee,9474ee;4,0,bf7f0b,bf7f0b;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55|8f690c38639a6b47|0000000000022fd0
nonnumeric_y|5|3|linblur=1,0.25,nope,3;|picasapy|0,0,135397,135397;1,0,3e5eb4,3e5eb4;2,0,6969d1,6969d1;3,0,9474ee,9474ee;4,0,bf7f0b,bf7f0b;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55|8f690c38639a6b47|0000000000022fd0
nonnumeric_amount|5|3|linblur=1,0.25,0.75,nope;|picasapy|0,0,135397,135397;1,0,3e5eb4,3e5eb4;2,0,6969d1,6969d1;3,0,9474ee,9474ee;4,0,bf7f0b,bf7f0b;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55|8f690c38639a6b47|0000000000022fd0
nan_x|5|3|linblur=1,nan,0.75,3;|picasapy|0,0,135397,135397;1,0,3e5eb4,3e5eb4;2,0,6969d1,6969d1;3,0,9474ee,9474ee;4,0,bf7f0b,bf7f0b;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55|8f690c38639a6b47|0000000000022fd0
inf_y|5|3|linblur=1,0.25,inf,3;|picasapy|0,0,135397,135397;1,0,3e5eb4,3e5eb4;2,0,6969d1,6969d1;3,0,9474ee,9474ee;4,0,bf7f0b,bf7f0b;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55|8f690c38639a6b47|0000000000022fd0
underscore_x|7|5|linblur=1,1_0,0.5,3;|picasapy|0,0,135397,3f6782;1,0,3e5eb4,3f6782;2,0,6969d1,416882;3,0,9474ee,426883;4,0,bf7f0b,43697f;5,0,ea8a28,476a7e;6,0,159545,3f6b7f;0,1,249abc,3f6882;1,1,4fa5d9,406882;2,1,7ab0f6,416883;3,1,a5bb13,426980;4,1,d0c630,446b7f;5,1,fbd14d,486c80;6,1,26dc6a,406e80;0,2,35e1e1,3f6882;1,2,60ecfe,406982;2,2,8bf71b,416980;3,2,b60238,436680;4,2,e10d55,456680;5,2,0c1872,406681;6,2,37238f,416582;0,3,462806,406781;1,3,713323,406781;2,3,9c3e40,426781;3,3,c7495d,436781;4,3,f2547a,456881;5,3,1d5f97,406882;6,3,486ab4,426984;0,4,576f2b,406881;1,4,827a48,406881;2,4,ad8565,426881;3,4,d89082,436882;4,4,039b9f,3f6a82;5,4,2ea6bc,416b84;6,4,59b1d9,436c86|27d943b02444099f|0000000000088456
whitespace_parameters|9|7|linblur=1, 0.25 , 0.75 , 4 ;|picasapy|0,0,135397,4a7893;1,0,3e5eb4,587991;2,0,6969d1,697b8b;3,0,9474ee,777d7f;4,0,bf7f0b,7c8172;5,0,ea8a28,78856d;6,0,159545,6f8b6f;7,0,40a062,6a8f73;8,0,6bab7f,6b9277;0,1,249abc,507e8d;1,1,4fa5d9,5d7e8b;2,1,7ab0f6,6d7e86;3,1,a5bb13,797e7d;4,1,d0c630,7c7f74;5,1,fbd14d,778272;6,1,26dc6a,708775;7,1,51e787,6d8a7a;8,1,7cf2a4,6e8c7d;0,2,35e1e1,588182;1,2,60ecfe,647f81;2,2,8bf71b,727d7f;3,2,b60238,7b7b7b;4,2,e10d55,7b7a78;5,2,0c1872,767b79;6,2,37238f,717e7d;7,2,622eac,6f7d81;8,2,8d39c9,747d87;0,3,462806,618074;1,3,713323,6c7d76;2,3,9c3e40,777b79;3,3,c7495d,7d797a;4,3,f2547a,7c777b;5,3,1d5f97,707780;6,3,486ab4,6d7987;7,3,7375d1,747895;8,3,9e80ee,857caa;0,4,576f2b,6a856e;1,4,827a48,737f72;2,4,ad8565,7e7d76;3,4,d89082,897d7d;4,4,039b9f,5f8186;5,4,2ea6bc,5c8996;6,4,59b1d9,6795ad;7,4,84bcf6,80a3cc;8,4,afc713,a4b42b;0,5,68b650,6f906a;1,5,93c16d,7f9172;2,5,becc8a,969980;3,5,e9d7a7,b5a893;4,5,14e2c4,38bcac;5,5,3fede1,4bd2cb;6,5,6af8fe,6be7ee;7,5,95031b,930921;8,5,c00e38,be1039;0,6,79fd75,77c472;1,6,a40892,963488;2,6,cf13af,be2aa3;3,6,fa1ecc,eb29c2;4,6,2529e9,2a2de2;5,6,503406,503508;6,6,7b3f23,7b3f23;7,6,a64a40,a54a40;8,6,d1555d,d1555d|14a3e0a4d95b8b03|000000000021bc6a
partial_arity|5|3|linblur=1,0.25,0.75;|picarust-arity|0,0,135397,135397;1,0,3e5eb4,3e5eb4;2,0,6969d1,6969d1;3,0,9474ee,9474ee;4,0,bf7f0b,bf7f0b;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55|8f690c38639a6b47|0000000000022fd0
extra_arity|5|3|linblur=1,0.25,0.75,3,9;|picarust-arity|0,0,135397,135397;1,0,3e5eb4,3e5eb4;2,0,6969d1,6969d1;3,0,9474ee,9474ee;4,0,bf7f0b,bf7f0b;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55|8f690c38639a6b47|0000000000022fd0
trailing_empty_amount|5|3|linblur=1,0.25,0.75,;|picarust-arity|0,0,135397,135397;1,0,3e5eb4,3e5eb4;2,0,6969d1,6969d1;3,0,9474ee,9474ee;4,0,bf7f0b,bf7f0b;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55|8f690c38639a6b47|0000000000022fd0
large_odd_1500x1001|1500|1001|linblur=1,0.5,0.5,2;|picasapy|0,0,135397,4b7793;1499,0,dcbc66,d2b566;1,1,4fa5d9,5e7e8b;749,500,162eb4,787881;750,500,4139d1,767981;751,500,6c44ee,7a7a7f;0,1000,7bab1f,79837c;1499,1000,4414ee,4414ee|27ef06e752b31f11|00047eed3993a37a
"#;

const LINBLUR_TABLA_MERET: usize = 0x180;
const LINBLUR_TABLA_LEPES: f64 = 1.0 / 256.0;
const LINBLUR_TABLA_SKALA: f64 = 255.9999;
const LINBLUR_CSUSZKA_MIN: f64 = 0.0;
const LINBLUR_CSUSZKA_MAX: f64 = 10.0;
const LINBLUR_VETULET_EGESZ: i128 = 1 << 16;
const LINBLUR_VETULET_TARTOMANY: i128 = LINBLUR_TABLA_MERET as i128;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Beallitas {
    x: f64,
    y: f64,
    mennyiseg: f64,
}

#[derive(Clone, Copy)]
struct VetuletiEgyutthatok {
    lejto_x: i128,
    lejto_y: i128,
    eltolas: i128,
}

/// A teljes láncból kapott paraméterekkel alkalmazza a PicasaPy linblur effektet.
pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    if kep.width() == 0 || kep.height() == 0 {
        return Ok(kep.clone());
    }

    let beallitas = beallitas(parameterek)?;
    // A PicasaPy leírása szerint a mennyiség hatástalan, az x értéke a sugár.
    let _ = beallitas.mennyiseg;
    let kozep = (i128::from(kep.width() >> 1), i128::from(kep.height() >> 1));
    let korong = (
        korong_pixel(kep.width(), beallitas.x, parameterek.first())?,
        korong_pixel(kep.height(), beallitas.y, parameterek.get(1))?,
    );
    if korong == kozep {
        return Ok(kep.clone());
    }

    let mut elmosott = kep.clone();
    super::_effekt_glow::elmosas(&mut elmosott, beallitas.x);
    super::_effekt_glow::elmosas(&mut elmosott, beallitas.x);

    let sulyok = linblur_sulyok();
    let vetuleti_egyutthatok = vetuleti_egyutthatok(korong, kozep);
    let mut kimenet = kep.clone();
    for y in 0..kep.height() {
        for x in 0..kep.width() {
            let index = vetuleti_index(x, y, vetuleti_egyutthatok);
            let pixel = if index >= LINBLUR_VETULET_TARTOMANY {
                *kep.get_pixel(x, y)
            } else if index <= -LINBLUR_VETULET_TARTOMANY {
                *elmosott.get_pixel(x, y)
            } else {
                linblur_keveres(
                    *kep.get_pixel(x, y),
                    *elmosott.get_pixel(x, y),
                    index,
                    sulyok,
                )
            };
            kimenet.put_pixel(x, y, pixel);
        }
    }
    Ok(kimenet)
}

fn beallitas(parameterek: &[String]) -> Result<Beallitas, crate::Hiba> {
    let x = szam_parameter(parameterek, 0, 0.5)?;
    let y = szam_parameter(parameterek, 1, 0.5)?;
    let mennyiseg = szam_parameter(parameterek, 2, 2.0)?;
    if !x.is_finite() {
        return Err(hibas_parameter(parameterek.first()));
    }
    if !y.is_finite() {
        return Err(hibas_parameter(parameterek.get(1)));
    }
    let mennyiseg = mennyiseg.clamp(LINBLUR_CSUSZKA_MIN, LINBLUR_CSUSZKA_MAX);
    Ok(Beallitas { x, y, mennyiseg })
}

fn szam_parameter(
    parameterek: &[String],
    index: usize,
    alap: f64,
) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    super::_effekt_soften::picasapy_float(nyers)
        .ok_or_else(|| hibas_parameter(Some(nyers)))
}

fn hibas_parameter(nyers: Option<&String>) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: nyers
            .map(|ertek| ertek.trim().to_owned())
            .unwrap_or_else(|| "érvénytelen korongkoordináta".to_owned()),
    }
}

fn korong_pixel(
    meret: u32,
    koordinata: f64,
    nyers: Option<&String>,
) -> Result<i128, crate::Hiba> {
    let pixel = 0.5 * f64::from(meret) * (1.0 + koordinata);
    if !pixel.is_finite() {
        return Err(hibas_parameter(nyers));
    }
    Ok(pixel.trunc() as i128)
}

fn vetuleti_egyutthatok(
    korong: (i128, i128),
    kozep: (i128, i128),
) -> Option<VetuletiEgyutthatok> {
    let dx = korong.0.saturating_sub(kozep.0);
    let dy = korong.1.saturating_sub(kozep.1);
    if dx.unsigned_abs().max(dy.unsigned_abs()) > LINBLUR_VETULET_EGESZ as u128 {
        return None;
    }
    let tavolsagnegyzet = dx * dx + dy * dy;
    let lejto_x = (dx << 16) / tavolsagnegyzet;
    let lejto_y = (dy << 16) / tavolsagnegyzet;
    let eltolas = -((kozep.0 + korong.0) * lejto_x + (kozep.1 + korong.1) * lejto_y);
    Some(VetuletiEgyutthatok {
        lejto_x,
        lejto_y,
        eltolas,
    })
}

fn vetuleti_index(x: u32, y: u32, egyutthatok: Option<VetuletiEgyutthatok>) -> i128 {
    let Some(egyutthatok) = egyutthatok else {
        return 0;
    };
    (2 * egyutthatok.lejto_x * i128::from(x)
        + 2 * egyutthatok.lejto_y * i128::from(y)
        + egyutthatok.eltolas)
        >> 8
}

fn linblur_keveres(
    eles: image::Rgb<u8>,
    elmosott: image::Rgb<u8>,
    index: i128,
    sulyok: &[u8; LINBLUR_TABLA_MERET],
) -> image::Rgb<u8> {
    let korlatozott = index.clamp(
        -(LINBLUR_VETULET_TARTOMANY - 1),
        LINBLUR_VETULET_TARTOMANY - 1,
    );
    let abszolut = usize::try_from(korlatozott.unsigned_abs()).unwrap_or_default();
    let tabla_suly = i32::from(sulyok[abszolut]);
    let elojelezett_suly = if korlatozott < 0 {
        -tabla_suly
    } else {
        tabla_suly
    };
    let alfa = (elojelezett_suly + 255) / 2;
    let mut eredmeny = image::Rgb([0; 3]);
    for csatorna in 0..3 {
        let eles = i32::from(eles[csatorna]);
        let elmosott = i32::from(elmosott[csatorna]);
        let ertek = elmosott + (((eles - elmosott) * alfa) >> 8);
        eredmeny[csatorna] = ertek.clamp(0, 255) as u8;
    }
    eredmeny
}

fn linblur_sulyok() -> &'static [u8; LINBLUR_TABLA_MERET] {
    static SULYOK: std::sync::OnceLock<[u8; LINBLUR_TABLA_MERET]> =
        std::sync::OnceLock::new();
    SULYOK.get_or_init(|| {
        std::array::from_fn(|index| {
            let t = index as f64 * LINBLUR_TABLA_LEPES;
            let nyers = (1.0 - 2.0 * linblur_spline_fele(t)) * LINBLUR_TABLA_SKALA;
            nyers.round_ties_even().clamp(0.0, 255.0) as u8
        })
    })
}

fn linblur_spline_fele(t: f64) -> f64 {
    if t > 1.5 {
        return 0.0;
    }
    let negyzet = t * t;
    let kob = negyzet * t;
    if t <= 0.5 {
        0.5 - (t * 0.75 - kob * (1.0 / 3.0))
    } else {
        0.5625 - (t * 1.125 + (kob * (1.0 / 6.0) - negyzet * 0.75))
    }
}

#[cfg(test)]
mod tesztek {
    use super::{beallitas, linblur_spline_fele, PICASAPY_ELVARASOK};
    use image::{Rgb, RgbImage};

    const ALAKZATOK_BE: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/alakzatok.png");
    const BORTON_BE: &[u8] = include_bytes!("../../../../elvarasok/effekt/bemenet/borton.png");
    const SZINATMENET_BE: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/szinatmenet.png");
    const ALAKZATOK_KI: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/linblur/alap__alakzatok.png");
    const BORTON_KI: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/linblur/alap__borton.png");
    const SZINATMENET_KI: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/linblur/alap__szinatmenet.png");

    fn rgb(kep: &[u8]) -> Result<RgbImage, image::ImageError> {
        image::load_from_memory(kep).map(|kep| kep.to_rgb8())
    }

    fn elteres_osszefoglalo(bemenet: &RgbImage, vart: &RgbImage, kapott: &RgbImage) -> String {
        if vart.dimensions() != kapott.dimensions() {
            return format!(
                "méreteltérés: elvárt {:?}, kapott {:?}",
                vart.dimensions(),
                kapott.dimensions()
            );
        }
        let mut darab = 0;
        let mut elsok = Vec::new();
        for (index, (elvart, tenyleges)) in vart.pixels().zip(kapott.pixels()).enumerate() {
            if elvart == tenyleges {
                continue;
            }
            darab += 1;
            if elsok.len() < 8 {
                let width = usize::try_from(vart.width()).unwrap_or(usize::MAX);
                let x = u32::try_from(index % width).unwrap_or_default();
                let y = u32::try_from(index / width).unwrap_or_default();
                elsok.push(format!(
                    "({x},{y}) be={:?} elvárt={:?} kapott={:?}",
                    bemenet.get_pixel(x, y).0,
                    elvart.0,
                    tenyleges.0
                ));
            }
        }
        format!("{darab} eltérő pixel; első eltérések: {}", elsok.join(", "))
    }

    fn forras(szelesseg: u32, magassag: u32) -> RgbImage {
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            let x = u64::from(x);
            let y = u64::from(y);
            Rgb([
                ((43 * x + 17 * y + 19) % 256) as u8,
                ((11 * x + 71 * y + 83) % 256) as u8,
                ((29 * x + 37 * y + 151) % 256) as u8,
            ])
        })
    }

    fn szin(hex: &str) -> Result<[u8; 3], String> {
        if hex.len() != 6 {
            return Err(format!("hibás hex szín: {hex}"));
        }
        let r = u8::from_str_radix(&hex[0..2], 16).map_err(|hiba| hiba.to_string())?;
        let g = u8::from_str_radix(&hex[2..4], 16).map_err(|hiba| hiba.to_string())?;
        let b = u8::from_str_radix(&hex[4..6], 16).map_err(|hiba| hiba.to_string())?;
        Ok([r, g, b])
    }

    fn parse_u32(ertek: &str) -> Result<u32, String> {
        ertek
            .parse::<u32>()
            .map_err(|hiba| format!("hibás egész érték {ertek}: {hiba}"))
    }

    fn parse_u64_hex(ertek: &str) -> Result<u64, String> {
        u64::from_str_radix(ertek, 16)
            .map_err(|hiba| format!("hibás ellenőrzőösszeg {ertek}: {hiba}"))
    }

    fn parameter(ertekek: &[&str]) -> Vec<String> {
        ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
    }

    fn beallitas_ellenorzese(ertekek: &[&str]) -> Result<super::Beallitas, String> {
        beallitas(&parameter(ertekek)).map_err(|hiba| hiba.to_string())
    }

    fn checksum(kep: &RgbImage) -> (u64, u64) {
        let mut fnv = 0xcbf29ce484222325_u64;
        let mut sulyozott = 0_u64;
        for (index, byte) in kep.as_raw().iter().enumerate() {
            fnv = (fnv ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
            sulyozott = sulyozott
                .wrapping_add((index as u64 + 1).wrapping_mul(u64::from(*byte)));
        }
        (fnv, sulyozott)
    }

    #[test]
    fn linblur_rogzitett_picasapy_esetei_bitre_egyeznek() -> Result<(), Box<dyn std::error::Error>> {
        for (nev, bemenet, elvart) in [
            ("alakzatok", ALAKZATOK_BE, ALAKZATOK_KI),
            ("borton", BORTON_BE, BORTON_KI),
            ("szinatmenet", SZINATMENET_BE, SZINATMENET_KI),
        ] {
            let bemenet = rgb(bemenet)?;
            let elvart = rgb(elvart)?;
            let kapott = crate::alkalmaz("linblur=1;", &bemenet)?;
            assert!(
                kapott == elvart,
                "eltérő linblur kimenet: {nev}; {}",
                elteres_osszefoglalo(&bemenet, &elvart, &kapott)
            );
        }
        Ok(())
    }

    #[test]
    fn linblur_picasapy_teljes_lanc_meresi_tabla_bitre_egyezik() -> Result<(), String> {
        let mut esetszam = 0;
        for sor in PICASAPY_ELVARASOK.lines().filter(|sor| !sor.is_empty()) {
            let mut mezok = sor.split('|');
            let nev = mezok.next().ok_or_else(|| format!("név nélküli sor: {sor}"))?;
            let szelesseg = parse_u32(mezok.next().ok_or_else(|| format!("szélesség: {sor}"))?)?;
            let magassag = parse_u32(mezok.next().ok_or_else(|| format!("magasság: {sor}"))?)?;
            let lanc = mezok.next().ok_or_else(|| format!("lánc: {sor}"))?;
            let merce = mezok.next().ok_or_else(|| format!("mérce: {sor}"))?;
            if !matches!(merce, "picasapy" | "picarust-arity") {
                return Err(format!("ismeretlen mérce {merce}: {nev}"));
            }
            let mintak = mezok.next().ok_or_else(|| format!("minták: {sor}"))?;
            let vart_fnv = parse_u64_hex(mezok.next().ok_or_else(|| format!("FNV: {sor}"))?)?;
            let vart_suly = parse_u64_hex(mezok.next().ok_or_else(|| format!("súlyozott összeg: {sor}"))?)?;
            let bemenet = forras(szelesseg, magassag);
            let kapott = crate::alkalmaz(lanc, &bemenet)
                .map_err(|hiba| format!("{nev}: {hiba}"))?;
            let mut eltero = 0;
            let mut elsok = Vec::new();
            for minta in mintak.split(';') {
                let mut adatok = minta.split(',');
                let x = parse_u32(adatok.next().ok_or_else(|| format!("x: {nev}"))?)?;
                let y = parse_u32(adatok.next().ok_or_else(|| format!("y: {nev}"))?)?;
                let bemeneti_hex = adatok.next().ok_or_else(|| format!("bemenet: {nev}"))?;
                let elvart_hex = adatok.next().ok_or_else(|| format!("kimenet: {nev}"))?;
                let elvart_bemenet = szin(bemeneti_hex)?;
                let elvart_kimenet = szin(elvart_hex)?;
                let tenyleges_bemenet = bemenet.get_pixel(x, y).0;
                let tenyleges_kimenet = kapott.get_pixel(x, y).0;
                if tenyleges_bemenet != elvart_bemenet || tenyleges_kimenet != elvart_kimenet {
                    eltero += 1;
                    if elsok.len() < 8 {
                        elsok.push(format!(
                            "({x},{y}) be={tenyleges_bemenet:02x?} elvárt={elvart_kimenet:02x?} kapott={tenyleges_kimenet:02x?}"
                        ));
                    }
                }
            }
            let (fnv, suly) = checksum(&kapott);
            assert_eq!(eltero, 0, "{nev}: {eltero} eltérő minta; {}", elsok.join(", "));
            assert_eq!((fnv, suly), (vart_fnv, vart_suly), "{nev}: teljes képes ellenőrzőösszeg");
            esetszam += 1;
        }
        assert_eq!(esetszam, 43, "a linblur táblázat eseteinek száma");
        Ok(())
    }

    #[test]
    fn linblur_spline_fele_hataron_tul_nullat_ad() {
        assert_ne!(linblur_spline_fele(1.499), 0.0);
        assert_eq!(linblur_spline_fele(1.5), 0.0);
        assert_eq!(linblur_spline_fele(1.5001), 0.0);
    }

    #[test]
    fn linblur_kanonikus_neveket_tarol() {
        assert_eq!(super::NEV, "linblur");
        assert_eq!(super::LANC_NEV, "linblur");
    }

    #[test]
    fn linblur_ures_kepek_hibas_parametertol_fuggetlenul_ures_kimenetet_ad() -> Result<(), String> {
        let hibas = [String::new()];
        for (szelesseg, magassag) in [(0, 0), (0, 5), (5, 0)] {
            let bemenet = RgbImage::new(szelesseg, magassag);
            let kapott = super::alkalmaz(&bemenet, &hibas)
                .map_err(|hiba| hiba.to_string())?;
            assert!(kapott.is_empty(), "nem üres kimenet: {szelesseg}x{magassag}");
        }
        let egy_pixel = RgbImage::from_pixel(1, 1, Rgb([17, 34, 51]));
        let kapott = crate::alkalmaz("linblur=1;", &egy_pixel).map_err(|hiba| hiba.to_string())?;
        assert_eq!(kapott, egy_pixel);
        Ok(())
    }

    #[test]
    fn linblur_parameterek_hianya_uressege_szovege_es_tartomanya() -> Result<(), String> {
        let alap = beallitas_ellenorzese(&[])?;
        assert_eq!((alap.x, alap.y, alap.mennyiseg), (0.5, 0.5, 2.0));
        let reszleges_x = beallitas_ellenorzese(&["0.25"])?;
        assert_eq!((reszleges_x.x, reszleges_x.y, reszleges_x.mennyiseg), (0.25, 0.5, 2.0));
        let reszleges_xy = beallitas_ellenorzese(&["0.25", "0.75"])?;
        assert_eq!((reszleges_xy.x, reszleges_xy.y, reszleges_xy.mennyiseg), (0.25, 0.75, 2.0));
        for hibas in [
            ["", "0.5", "2.0"],
            ["0.5", "", "2.0"],
            ["0.5", "0.5", ""],
            ["nem_szam", "0.5", "2.0"],
            ["0.5", "nem_szam", "2.0"],
            ["0.5", "0.5", "nem_szam"],
            ["nan", "0.5", "2.0"],
            ["0.5", "inf", "2.0"],
        ] {
            assert!(beallitas_ellenorzese(&hibas).is_err(), "elfogadott hibás paraméter: {hibas:?}");
        }
        assert_eq!(beallitas_ellenorzese(&["0.5", "0.5", "-1"])?.mennyiseg, 0.0);
        assert_eq!(beallitas_ellenorzese(&["0.5", "0.5", "11"])?.mennyiseg, 10.0);
        assert!(beallitas_ellenorzese(&["0.5", "0.5", "nan"])?.mennyiseg.is_nan());
        assert_eq!(beallitas_ellenorzese(&["0.5", "0.5", "inf"])?.mennyiseg, 10.0);
        assert_eq!(beallitas_ellenorzese(&["0.5", "0.5", "-inf"])?.mennyiseg, 0.0);
        assert_eq!(beallitas_ellenorzese(&["1_0", "0.5", "2.0"])?.x, 10.0);
        Ok(())
    }

    #[test]
    fn linblur_lancszabaly_elvagja_a_reszleges_es_folos_parametereket() -> Result<(), String> {
        let bemenet = forras(5, 3);
        for lanc in [
            "linblur=1,0.25,0.75;",
            "linblur=1,0.25,0.75,3,9;",
            "linblur=1,0.25,0.75,;",
        ] {
            let kapott = crate::alkalmaz(lanc, &bemenet).map_err(|hiba| hiba.to_string())?;
            assert!(kapott == bemenet, "a PicaRust láncolvasó nem vágta el: {lanc}");
        }
        Ok(())
    }
}
