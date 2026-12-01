/// A PicasaPy `grain` régi Filmszemcse effektje.
pub const NEV: &str = "grain";
pub const LANC_NEV: &str = "grain";

// A PicasaPy a grain lépésnél nem olvas effektparamétert.
pub fn alkalmaz(
    kep: &image::RgbImage,
    _parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    super::_effekt_grain2::alkalmaz(kep, _parameterek)
}

#[cfg(test)]
mod tesztek {
    use image::{Rgb, RgbImage};
    use std::collections::BTreeMap;

    // Előállító parancs, ahol PICASAPY_ROOT a 0740144f commitot tartalmazó klón:
    // PYTHONPATH="$PICASAPY_ROOT/src" python3 - <<'PY'
    // import numpy as np
    // from picasapy.ini.filters import parse_filters
    // from picasapy.render.chain import apply_filters
    //
    // def pixel(i):
    //     return [i % 256, (i * 37 + 7) % 256, (255 - i * 11) % 256]
    //
    // def case_pixel(name, i):
    //     if name == 'gray_sweep':
    //         return [i % 256] * 3
    //     if name == 'black':
    //         return [0, 0, 0]
    //     if name == 'low':
    //         value = 1 + i % 3
    //         return [value] * 3
    //     return pixel(i)
    //
    // def emit(name, chain, measured_chain, width, height, samples):
    //     source = np.array([case_pixel(name, i) for i in range(width * height)], dtype=np.uint8).reshape(height, width, 3)
    //     rendered = apply_filters(source.copy(), parse_filters(measured_chain)).image
    //     for i in samples:
    //         x, y = i % width, i // width
    //         to_hex = lambda value: ''.join(f'{int(channel):02x}' for channel in value)
    //         print(f'{name}|{chain}|{measured_chain}|{width}|{height}|{x}|{y}|{to_hex(source[y, x])}|{to_hex(rendered[y, x])}')
    //
    // print('# PicasaPy 0740144f teljes renderlánc; RGB minta: i, (37*i+7)%256, (255-11*i)%256')
    // print('# grain/grain2 a mért láncban ugyanaz a kezelő; grain nem olvas effektparamétert, a grain arity-határ a PicaRust lanc.rs szerint vág')
    // print('# mezők: eset|PicaRust-lánc|mért érvényes prefix|szélesség|magasság|x|y|bemenet_rgb|kimenet_rgb')
    // cases = [
    //     ('small','grain=1;','grain=1;',5,3,range(15)),
    //     ('odd_line','grain=1;','grain=1;',1,9,range(9)),
    //     ('even_square','grain=1;','grain=1;',4,4,range(16)),
    //     ('singleton','grain=1;','grain=1;',1,1,range(1)),
    //     ('gray_sweep','grain=1;','grain=1;',256,1,range(256)),
    //     ('large','grain=1;','grain=1;',41,29,(0,1,310,311,312,623,624,999,1000,1188)),
    //     ('black','grain=1;','grain=1;',4,2,range(8)),
    //     ('low','grain=1;','grain=1;',4,2,range(8)),
    //     ('missing_flag','grain=;','grain=;',5,3,(0,7,14)),
    //     ('trailing_empty','grain=1,;','grain=1,;',5,3,(0,7,14)),
    //     ('empty_fields','grain=1,,;','grain=1,,;',5,3,(0,7,14)),
    //     ('flag_range','grain=999;','grain=999;',5,3,(0,7,14)),
    //     ('flag_text','grain=abc;','grain=abc;',5,3,(0,7,14)),
    //     ('flag_nonfinite','grain=nan;','grain=nan;',5,3,(0,7,14)),
    //     ('bad_text','grain=1,abc;Invert=1;','',5,3,(0,7,14)),
    //     ('bad_range','Invert=1;grain=1,999;grain2=1;','Invert=1;',5,3,(0,7,14)),
    //     ('bad_nonfinite','grain=1,inf;Invert=1;','',5,3,(0,7,14)),
    //     ('bad_overflow','grain=1,1e999;Invert=1;','',5,3,(0,7,14)),
    //     ('grain_then_grain2','grain=1;grain2=1;','grain=1;grain2=1;',5,3,range(15)),
    //     ('grain2_then_grain','grain2=1;grain=1;','grain2=1;grain=1;',5,3,range(15)),
    //     ('grain2_grain_grain2','grain2=1;grain=1;grain2=1;','grain2=1;grain=1;grain2=1;',5,3,range(15)),
    //     ('grain_grain_grain2','grain=1;grain=1;grain2=1;','grain=1;grain=1;grain2=1;',5,3,range(15)),
    //     ('bad_after_grain2','grain2=1;grain=1,abc;grain2=1;','grain2=1;',5,3,range(15)),
    // ]
    // for case in cases:
    //     emit(*case)
    // PY
    //
    // A hibás arity sorok mért prefixe a PicaRust lanc.rs szabálya; a
    // PicasaPy ugyanazon érvényes prefixét futtatjuk az összevető adathoz.
    const ELVARASOK: &str = r#"
# PicasaPy 0740144f teljes renderlánc; RGB minta: i, (37*i+7)%256, (255-11*i)%256
# grain/grain2 a mért láncban ugyanaz a kezelő; grain nem olvas effektparamétert, a grain arity-határ a PicaRust lanc.rs szerint vág
# mezők: eset|PicaRust-lánc|mért érvényes prefix|szélesség|magasság|x|y|bemenet_rgb|kimenet_rgb
small|grain=1;|grain=1;|5|3|0|0|0007ff|0008ff
small|grain=1;|grain=1;|5|3|1|0|012cf4|0231f5
small|grain=1;|grain=1;|5|3|2|0|0251e9|0251e8
small|grain=1;|grain=1;|5|3|3|0|0376de|0275db
small|grain=1;|grain=1;|5|3|4|0|049bd3|06a2d5
small|grain=1;|grain=1;|5|3|0|1|05c0c8|05c1c9
small|grain=1;|grain=1;|5|3|1|1|06e5bd|07e8be
small|grain=1;|grain=1;|5|3|2|1|070ab2|0709b0
small|grain=1;|grain=1;|5|3|3|1|082fa7|062ba1
small|grain=1;|grain=1;|5|3|4|1|09549c|09549e
small|grain=1;|grain=1;|5|3|0|2|0a7991|0a768e
small|grain=1;|grain=1;|5|3|1|2|0b9e86|0ba68c
small|grain=1;|grain=1;|5|3|2|2|0cc37b|0bc279
small|grain=1;|grain=1;|5|3|3|2|0de870|09e261
small|grain=1;|grain=1;|5|3|4|2|0e0d65|111272
odd_line|grain=1;|grain=1;|1|9|0|0|0007ff|020bff
odd_line|grain=1;|grain=1;|1|9|0|1|012cf4|032ff3
odd_line|grain=1;|grain=1;|1|9|0|2|0251e9|0458ec
odd_line|grain=1;|grain=1;|1|9|0|3|0376de|037fde
odd_line|grain=1;|grain=1;|1|9|0|4|049bd3|0397ce
odd_line|grain=1;|grain=1;|1|9|0|5|05c0c8|04c1ca
odd_line|grain=1;|grain=1;|1|9|0|6|06e5bd|06e5be
odd_line|grain=1;|grain=1;|1|9|0|7|070ab2|0305a7
odd_line|grain=1;|grain=1;|1|9|0|8|082fa7|021f96
even_square|grain=1;|grain=1;|4|4|0|0|0007ff|010aff
even_square|grain=1;|grain=1;|4|4|1|0|012cf4|012ef4
even_square|grain=1;|grain=1;|4|4|2|0|0251e9|014fe7
even_square|grain=1;|grain=1;|4|4|3|0|0376de|057fe1
even_square|grain=1;|grain=1;|4|4|0|1|049bd3|059ed3
even_square|grain=1;|grain=1;|4|4|1|1|05c0c8|05c4c8
even_square|grain=1;|grain=1;|4|4|2|1|06e5bd|06e5bd
even_square|grain=1;|grain=1;|4|4|3|1|070ab2|0508ad
even_square|grain=1;|grain=1;|4|4|0|2|082fa7|082ca5
even_square|grain=1;|grain=1;|4|4|1|2|09549c|085299
even_square|grain=1;|grain=1;|4|4|2|2|0a7991|097a91
even_square|grain=1;|grain=1;|4|4|3|2|0b9e86|0ca68c
even_square|grain=1;|grain=1;|4|4|0|3|0cc37b|07b96d
even_square|grain=1;|grain=1;|4|4|1|3|0de870|0ce870
even_square|grain=1;|grain=1;|4|4|2|3|0e0d65|0c0b5e
even_square|grain=1;|grain=1;|4|4|3|3|0f325a|07254d
singleton|grain=1;|grain=1;|1|1|0|0|0007ff|030bff
gray_sweep|grain=1;|grain=1;|256|1|0|0|000000|010202
gray_sweep|grain=1;|grain=1;|256|1|1|0|010101|030201
gray_sweep|grain=1;|grain=1;|256|1|2|0|020202|040303
gray_sweep|grain=1;|grain=1;|256|1|3|0|030303|060804
gray_sweep|grain=1;|grain=1;|256|1|4|0|040404|040403
gray_sweep|grain=1;|grain=1;|256|1|5|0|050505|040405
gray_sweep|grain=1;|grain=1;|256|1|6|0|060606|080807
gray_sweep|grain=1;|grain=1;|256|1|7|0|070707|040103
gray_sweep|grain=1;|grain=1;|256|1|8|0|080808|040406
gray_sweep|grain=1;|grain=1;|256|1|9|0|090909|0a0d0b
gray_sweep|grain=1;|grain=1;|256|1|10|0|0a0a0a|0a0606
gray_sweep|grain=1;|grain=1;|256|1|11|0|0b0b0b|0d100e
gray_sweep|grain=1;|grain=1;|256|1|12|0|0c0c0c|060607
gray_sweep|grain=1;|grain=1;|256|1|13|0|0d0d0d|070505
gray_sweep|grain=1;|grain=1;|256|1|14|0|0e0e0e|10110f
gray_sweep|grain=1;|grain=1;|256|1|15|0|0f0f0f|080708
gray_sweep|grain=1;|grain=1;|256|1|16|0|101010|0a0c0d
gray_sweep|grain=1;|grain=1;|256|1|17|0|111111|0a090b
gray_sweep|grain=1;|grain=1;|256|1|18|0|121212|080809
gray_sweep|grain=1;|grain=1;|256|1|19|0|131313|151315
gray_sweep|grain=1;|grain=1;|256|1|20|0|141414|121112
gray_sweep|grain=1;|grain=1;|256|1|21|0|151515|131612
gray_sweep|grain=1;|grain=1;|256|1|22|0|161616|0e0e10
gray_sweep|grain=1;|grain=1;|256|1|23|0|171717|141616
gray_sweep|grain=1;|grain=1;|256|1|24|0|181818|1c1b1c
gray_sweep|grain=1;|grain=1;|256|1|25|0|191919|161817
gray_sweep|grain=1;|grain=1;|256|1|26|0|1a1a1a|151818
gray_sweep|grain=1;|grain=1;|256|1|27|0|1b1b1b|1b1d1e
gray_sweep|grain=1;|grain=1;|256|1|28|0|1c1c1c|1e1e1d
gray_sweep|grain=1;|grain=1;|256|1|29|0|1d1d1d|232425
gray_sweep|grain=1;|grain=1;|256|1|30|0|1e1e1e|121214
gray_sweep|grain=1;|grain=1;|256|1|31|0|1f1f1f|16191a
gray_sweep|grain=1;|grain=1;|256|1|32|0|202020|1e1e1f
gray_sweep|grain=1;|grain=1;|256|1|33|0|212121|222421
gray_sweep|grain=1;|grain=1;|256|1|34|0|222222|222526
gray_sweep|grain=1;|grain=1;|256|1|35|0|232323|1c211f
gray_sweep|grain=1;|grain=1;|256|1|36|0|242424|252024
gray_sweep|grain=1;|grain=1;|256|1|37|0|252525|292825
gray_sweep|grain=1;|grain=1;|256|1|38|0|262626|232420
gray_sweep|grain=1;|grain=1;|256|1|39|0|272727|272928
gray_sweep|grain=1;|grain=1;|256|1|40|0|282828|282528
gray_sweep|grain=1;|grain=1;|256|1|41|0|292929|292427
gray_sweep|grain=1;|grain=1;|256|1|42|0|2a2a2a|1c1b1e
gray_sweep|grain=1;|grain=1;|256|1|43|0|2b2b2b|262b2b
gray_sweep|grain=1;|grain=1;|256|1|44|0|2c2c2c|323334
gray_sweep|grain=1;|grain=1;|256|1|45|0|2d2d2d|302d30
gray_sweep|grain=1;|grain=1;|256|1|46|0|2e2e2e|363638
gray_sweep|grain=1;|grain=1;|256|1|47|0|2f2f2f|3b3d3c
gray_sweep|grain=1;|grain=1;|256|1|48|0|303030|312e2d
gray_sweep|grain=1;|grain=1;|256|1|49|0|313131|282728
gray_sweep|grain=1;|grain=1;|256|1|50|0|323232|353739
gray_sweep|grain=1;|grain=1;|256|1|51|0|333333|363b38
gray_sweep|grain=1;|grain=1;|256|1|52|0|343434|2e2e2f
gray_sweep|grain=1;|grain=1;|256|1|53|0|353535|353430
gray_sweep|grain=1;|grain=1;|256|1|54|0|363636|313534
gray_sweep|grain=1;|grain=1;|256|1|55|0|373737|313831
gray_sweep|grain=1;|grain=1;|256|1|56|0|383838|2b2c2c
gray_sweep|grain=1;|grain=1;|256|1|57|0|393939|333436
gray_sweep|grain=1;|grain=1;|256|1|58|0|3a3a3a|37373a
gray_sweep|grain=1;|grain=1;|256|1|59|0|3b3b3b|363032
gray_sweep|grain=1;|grain=1;|256|1|60|0|3c3c3c|323235
gray_sweep|grain=1;|grain=1;|256|1|61|0|3d3d3d|3c393d
gray_sweep|grain=1;|grain=1;|256|1|62|0|3e3e3e|2e2d30
gray_sweep|grain=1;|grain=1;|256|1|63|0|3f3f3f|39393e
gray_sweep|grain=1;|grain=1;|256|1|64|0|404040|494745
gray_sweep|grain=1;|grain=1;|256|1|65|0|414141|3d383a
gray_sweep|grain=1;|grain=1;|256|1|66|0|424242|3c3a38
gray_sweep|grain=1;|grain=1;|256|1|67|0|434343|444548
gray_sweep|grain=1;|grain=1;|256|1|68|0|444444|444241
gray_sweep|grain=1;|grain=1;|256|1|69|0|454545|444c48
gray_sweep|grain=1;|grain=1;|256|1|70|0|464646|383739
gray_sweep|grain=1;|grain=1;|256|1|71|0|474747|4b4946
gray_sweep|grain=1;|grain=1;|256|1|72|0|484848|565757
gray_sweep|grain=1;|grain=1;|256|1|73|0|494949|50524f
gray_sweep|grain=1;|grain=1;|256|1|74|0|4a4a4a|434848
gray_sweep|grain=1;|grain=1;|256|1|75|0|4b4b4b|4d5552
gray_sweep|grain=1;|grain=1;|256|1|76|0|4c4c4c|5c5958
gray_sweep|grain=1;|grain=1;|256|1|77|0|4d4d4d|4a4e4a
gray_sweep|grain=1;|grain=1;|256|1|78|0|4e4e4e|47464c
gray_sweep|grain=1;|grain=1;|256|1|79|0|4f4f4f|525556
gray_sweep|grain=1;|grain=1;|256|1|80|0|505050|493e43
gray_sweep|grain=1;|grain=1;|256|1|81|0|515151|413e43
gray_sweep|grain=1;|grain=1;|256|1|82|0|525252|626161
gray_sweep|grain=1;|grain=1;|256|1|83|0|535353|58605e
gray_sweep|grain=1;|grain=1;|256|1|84|0|545454|4c4f4c
gray_sweep|grain=1;|grain=1;|256|1|85|0|555555|554954
gray_sweep|grain=1;|grain=1;|256|1|86|0|565656|575659
gray_sweep|grain=1;|grain=1;|256|1|87|0|575757|535a52
gray_sweep|grain=1;|grain=1;|256|1|88|0|585858|625f5c
gray_sweep|grain=1;|grain=1;|256|1|89|0|595959|5b555b
gray_sweep|grain=1;|grain=1;|256|1|90|0|5a5a5a|606761
gray_sweep|grain=1;|grain=1;|256|1|91|0|5b5b5b|56565b
gray_sweep|grain=1;|grain=1;|256|1|92|0|5c5c5c|494d4a
gray_sweep|grain=1;|grain=1;|256|1|93|0|5d5d5d|48464d
gray_sweep|grain=1;|grain=1;|256|1|94|0|5e5e5e|52534e
gray_sweep|grain=1;|grain=1;|256|1|95|0|5f5f5f|4c4a56
gray_sweep|grain=1;|grain=1;|256|1|96|0|606060|626466
gray_sweep|grain=1;|grain=1;|256|1|97|0|616161|6d6968
gray_sweep|grain=1;|grain=1;|256|1|98|0|626262|515457
gray_sweep|grain=1;|grain=1;|256|1|99|0|636363|676363
gray_sweep|grain=1;|grain=1;|256|1|100|0|646464|646768
gray_sweep|grain=1;|grain=1;|256|1|101|0|656565|767976
gray_sweep|grain=1;|grain=1;|256|1|102|0|666666|665d62
gray_sweep|grain=1;|grain=1;|256|1|103|0|676767|6f7070
gray_sweep|grain=1;|grain=1;|256|1|104|0|686868|696368
gray_sweep|grain=1;|grain=1;|256|1|105|0|696969|5f6362
gray_sweep|grain=1;|grain=1;|256|1|106|0|6a6a6a|6f7573
gray_sweep|grain=1;|grain=1;|256|1|107|0|6b6b6b|686966
gray_sweep|grain=1;|grain=1;|256|1|108|0|6c6c6c|676a6a
gray_sweep|grain=1;|grain=1;|256|1|109|0|6d6d6d|7b797b
gray_sweep|grain=1;|grain=1;|256|1|110|0|6e6e6e|727973
gray_sweep|grain=1;|grain=1;|256|1|111|0|6f6f6f|707275
gray_sweep|grain=1;|grain=1;|256|1|112|0|707070|6c6e6d
gray_sweep|grain=1;|grain=1;|256|1|113|0|717171|838b84
gray_sweep|grain=1;|grain=1;|256|1|114|0|727272|706e66
gray_sweep|grain=1;|grain=1;|256|1|115|0|737373|807f7d
gray_sweep|grain=1;|grain=1;|256|1|116|0|747474|6e756d
gray_sweep|grain=1;|grain=1;|256|1|117|0|757575|808a85
gray_sweep|grain=1;|grain=1;|256|1|118|0|767676|747972
gray_sweep|grain=1;|grain=1;|256|1|119|0|777777|7e7f83
gray_sweep|grain=1;|grain=1;|256|1|120|0|787878|786c6a
gray_sweep|grain=1;|grain=1;|256|1|121|0|797979|62656b
gray_sweep|grain=1;|grain=1;|256|1|122|0|7a7a7a|818784
gray_sweep|grain=1;|grain=1;|256|1|123|0|7b7b7b|6d7272
gray_sweep|grain=1;|grain=1;|256|1|124|0|7c7c7c|757172
gray_sweep|grain=1;|grain=1;|256|1|125|0|7d7d7d|7d7d75
gray_sweep|grain=1;|grain=1;|256|1|126|0|7e7e7e|787972
gray_sweep|grain=1;|grain=1;|256|1|127|0|7f7f7f|7b8276
gray_sweep|grain=1;|grain=1;|256|1|128|0|808080|83857c
gray_sweep|grain=1;|grain=1;|256|1|129|0|818181|636469
gray_sweep|grain=1;|grain=1;|256|1|130|0|828282|8c9293
gray_sweep|grain=1;|grain=1;|256|1|131|0|838383|7b6e77
gray_sweep|grain=1;|grain=1;|256|1|132|0|848484|807e7e
gray_sweep|grain=1;|grain=1;|256|1|133|0|858585|7c7078
gray_sweep|grain=1;|grain=1;|256|1|134|0|868686|848486
gray_sweep|grain=1;|grain=1;|256|1|135|0|878787|8d958f
gray_sweep|grain=1;|grain=1;|256|1|136|0|888888|6e6d6f
gray_sweep|grain=1;|grain=1;|256|1|137|0|898989|797b80
gray_sweep|grain=1;|grain=1;|256|1|138|0|8a8a8a|958e8c
gray_sweep|grain=1;|grain=1;|256|1|139|0|8b8b8b|969190
gray_sweep|grain=1;|grain=1;|256|1|140|0|8c8c8c|8a8d89
gray_sweep|grain=1;|grain=1;|256|1|141|0|8d8d8d|7a8079
gray_sweep|grain=1;|grain=1;|256|1|142|0|8e8e8e|9fa598
gray_sweep|grain=1;|grain=1;|256|1|143|0|8f8f8f|868d89
gray_sweep|grain=1;|grain=1;|256|1|144|0|909090|878c8a
gray_sweep|grain=1;|grain=1;|256|1|145|0|919191|969b9d
gray_sweep|grain=1;|grain=1;|256|1|146|0|929292|878686
gray_sweep|grain=1;|grain=1;|256|1|147|0|939393|a4a3a2
gray_sweep|grain=1;|grain=1;|256|1|148|0|949494|99a4a2
gray_sweep|grain=1;|grain=1;|256|1|149|0|959595|8b908f
gray_sweep|grain=1;|grain=1;|256|1|150|0|969696|9c969e
gray_sweep|grain=1;|grain=1;|256|1|151|0|979797|8b8792
gray_sweep|grain=1;|grain=1;|256|1|152|0|989898|918887
gray_sweep|grain=1;|grain=1;|256|1|153|0|999999|aaa6a0
gray_sweep|grain=1;|grain=1;|256|1|154|0|9a9a9a|908a8d
gray_sweep|grain=1;|grain=1;|256|1|155|0|9b9b9b|9b949d
gray_sweep|grain=1;|grain=1;|256|1|156|0|9c9c9c|969c97
gray_sweep|grain=1;|grain=1;|256|1|157|0|9d9d9d|a2a29e
gray_sweep|grain=1;|grain=1;|256|1|158|0|9e9e9e|85848e
gray_sweep|grain=1;|grain=1;|256|1|159|0|9f9f9f|8c8d8e
gray_sweep|grain=1;|grain=1;|256|1|160|0|a0a0a0|8e8889
gray_sweep|grain=1;|grain=1;|256|1|161|0|a1a1a1|928e8d
gray_sweep|grain=1;|grain=1;|256|1|162|0|a2a2a2|b0b1ad
gray_sweep|grain=1;|grain=1;|256|1|163|0|a3a3a3|a3a1a1
gray_sweep|grain=1;|grain=1;|256|1|164|0|a4a4a4|b0b2ab
gray_sweep|grain=1;|grain=1;|256|1|165|0|a5a5a5|a0aaab
gray_sweep|grain=1;|grain=1;|256|1|166|0|a6a6a6|adadac
gray_sweep|grain=1;|grain=1;|256|1|167|0|a7a7a7|b1afad
gray_sweep|grain=1;|grain=1;|256|1|168|0|a8a8a8|a5adab
gray_sweep|grain=1;|grain=1;|256|1|169|0|a9a9a9|bfbdbc
gray_sweep|grain=1;|grain=1;|256|1|170|0|aaaaaa|b3bdbc
gray_sweep|grain=1;|grain=1;|256|1|171|0|ababab|a6ada7
gray_sweep|grain=1;|grain=1;|256|1|172|0|acacac|b0acae
gray_sweep|grain=1;|grain=1;|256|1|173|0|adadad|bcc1b8
gray_sweep|grain=1;|grain=1;|256|1|174|0|aeaeae|b1b3aa
gray_sweep|grain=1;|grain=1;|256|1|175|0|afafaf|b0abad
gray_sweep|grain=1;|grain=1;|256|1|176|0|b0b0b0|aeb3b3
gray_sweep|grain=1;|grain=1;|256|1|177|0|b1b1b1|b7bbb5
gray_sweep|grain=1;|grain=1;|256|1|178|0|b2b2b2|9f9fa4
gray_sweep|grain=1;|grain=1;|256|1|179|0|b3b3b3|afb0aa
gray_sweep|grain=1;|grain=1;|256|1|180|0|b4b4b4|b1a7a9
gray_sweep|grain=1;|grain=1;|256|1|181|0|b5b5b5|bdbdb9
gray_sweep|grain=1;|grain=1;|256|1|182|0|b6b6b6|c4c4c1
gray_sweep|grain=1;|grain=1;|256|1|183|0|b7b7b7|c2bdbb
gray_sweep|grain=1;|grain=1;|256|1|184|0|b8b8b8|c0bfbb
gray_sweep|grain=1;|grain=1;|256|1|185|0|b9b9b9|bfbabd
gray_sweep|grain=1;|grain=1;|256|1|186|0|bababa|b2afb5
gray_sweep|grain=1;|grain=1;|256|1|187|0|bbbbbb|b3afb7
gray_sweep|grain=1;|grain=1;|256|1|188|0|bcbcbc|adabb2
gray_sweep|grain=1;|grain=1;|256|1|189|0|bdbdbd|bbbebe
gray_sweep|grain=1;|grain=1;|256|1|190|0|bebebe|c6c9c7
gray_sweep|grain=1;|grain=1;|256|1|191|0|bfbfbf|bcbebe
gray_sweep|grain=1;|grain=1;|256|1|192|0|c0c0c0|afabb0
gray_sweep|grain=1;|grain=1;|256|1|193|0|c1c1c1|c1bcbd
gray_sweep|grain=1;|grain=1;|256|1|194|0|c2c2c2|adadae
gray_sweep|grain=1;|grain=1;|256|1|195|0|c3c3c3|cac9c9
gray_sweep|grain=1;|grain=1;|256|1|196|0|c4c4c4|bcbbb7
gray_sweep|grain=1;|grain=1;|256|1|197|0|c5c5c5|c7c9cc
gray_sweep|grain=1;|grain=1;|256|1|198|0|c6c6c6|cbc7c3
gray_sweep|grain=1;|grain=1;|256|1|199|0|c7c7c7|c8cecc
gray_sweep|grain=1;|grain=1;|256|1|200|0|c8c8c8|cac9cd
gray_sweep|grain=1;|grain=1;|256|1|201|0|c9c9c9|c2bcbe
gray_sweep|grain=1;|grain=1;|256|1|202|0|cacaca|cdcfce
gray_sweep|grain=1;|grain=1;|256|1|203|0|cbcbcb|c2c0c0
gray_sweep|grain=1;|grain=1;|256|1|204|0|cccccc|d2d2d0
gray_sweep|grain=1;|grain=1;|256|1|205|0|cdcdcd|cdc9cb
gray_sweep|grain=1;|grain=1;|256|1|206|0|cecece|cbc8ce
gray_sweep|grain=1;|grain=1;|256|1|207|0|cfcfcf|ccd3d1
gray_sweep|grain=1;|grain=1;|256|1|208|0|d0d0d0|d8dada
gray_sweep|grain=1;|grain=1;|256|1|209|0|d1d1d1|d3cfd5
gray_sweep|grain=1;|grain=1;|256|1|210|0|d2d2d2|dfe1dd
gray_sweep|grain=1;|grain=1;|256|1|211|0|d3d3d3|cccdcd
gray_sweep|grain=1;|grain=1;|256|1|212|0|d4d4d4|d0d1ce
gray_sweep|grain=1;|grain=1;|256|1|213|0|d5d5d5|d4d7d4
gray_sweep|grain=1;|grain=1;|256|1|214|0|d6d6d6|dededa
gray_sweep|grain=1;|grain=1;|256|1|215|0|d7d7d7|d0d1d5
gray_sweep|grain=1;|grain=1;|256|1|216|0|d8d8d8|cecfcf
gray_sweep|grain=1;|grain=1;|256|1|217|0|d9d9d9|d4d1d5
gray_sweep|grain=1;|grain=1;|256|1|218|0|dadada|e0e0e0
gray_sweep|grain=1;|grain=1;|256|1|219|0|dbdbdb|e3e3e2
gray_sweep|grain=1;|grain=1;|256|1|220|0|dcdcdc|d3d4d4
gray_sweep|grain=1;|grain=1;|256|1|221|0|dddddd|d9ddd9
gray_sweep|grain=1;|grain=1;|256|1|222|0|dedede|e1dce2
gray_sweep|grain=1;|grain=1;|256|1|223|0|dfdfdf|dbdedd
gray_sweep|grain=1;|grain=1;|256|1|224|0|e0e0e0|dfe4e2
gray_sweep|grain=1;|grain=1;|256|1|225|0|e1e1e1|e1dfe0
gray_sweep|grain=1;|grain=1;|256|1|226|0|e2e2e2|e0e2de
gray_sweep|grain=1;|grain=1;|256|1|227|0|e3e3e3|e2e6e5
gray_sweep|grain=1;|grain=1;|256|1|228|0|e4e4e4|e6e2e0
gray_sweep|grain=1;|grain=1;|256|1|229|0|e5e5e5|e4e5e5
gray_sweep|grain=1;|grain=1;|256|1|230|0|e6e6e6|ddddde
gray_sweep|grain=1;|grain=1;|256|1|231|0|e7e7e7|f1f0ef
gray_sweep|grain=1;|grain=1;|256|1|232|0|e8e8e8|e7e9e8
gray_sweep|grain=1;|grain=1;|256|1|233|0|e9e9e9|e2e1e1
gray_sweep|grain=1;|grain=1;|256|1|234|0|eaeaea|ecebe8
gray_sweep|grain=1;|grain=1;|256|1|235|0|ebebeb|eeece9
gray_sweep|grain=1;|grain=1;|256|1|236|0|ececec|efeeef
gray_sweep|grain=1;|grain=1;|256|1|237|0|ededed|e9eaed
gray_sweep|grain=1;|grain=1;|256|1|238|0|eeeeee|e4e2e2
gray_sweep|grain=1;|grain=1;|256|1|239|0|efefef|f3f2f2
gray_sweep|grain=1;|grain=1;|256|1|240|0|f0f0f0|f3f1f4
gray_sweep|grain=1;|grain=1;|256|1|241|0|f1f1f1|f0eeee
gray_sweep|grain=1;|grain=1;|256|1|242|0|f2f2f2|f5f5f3
gray_sweep|grain=1;|grain=1;|256|1|243|0|f3f3f3|f7f8f9
gray_sweep|grain=1;|grain=1;|256|1|244|0|f4f4f4|f2f5f5
gray_sweep|grain=1;|grain=1;|256|1|245|0|f5f5f5|f8faf9
gray_sweep|grain=1;|grain=1;|256|1|246|0|f6f6f6|f6f2f3
gray_sweep|grain=1;|grain=1;|256|1|247|0|f7f7f7|fbf9f7
gray_sweep|grain=1;|grain=1;|256|1|248|0|f8f8f8|f5f6f7
gray_sweep|grain=1;|grain=1;|256|1|249|0|f9f9f9|f8f8f8
gray_sweep|grain=1;|grain=1;|256|1|250|0|fafafa|fafaf9
gray_sweep|grain=1;|grain=1;|256|1|251|0|fbfbfb|ffffff
gray_sweep|grain=1;|grain=1;|256|1|252|0|fcfcfc|f6f6f8
gray_sweep|grain=1;|grain=1;|256|1|253|0|fdfdfd|f9f7fa
gray_sweep|grain=1;|grain=1;|256|1|254|0|fefefe|fafbfc
gray_sweep|grain=1;|grain=1;|256|1|255|0|ffffff|fcfdfd
large|grain=1;|grain=1;|41|29|0|0|0007ff|040cff
large|grain=1;|grain=1;|41|29|1|0|012cf4|0230f4
large|grain=1;|grain=1;|41|29|23|7|36d5ad|37d4ac
large|grain=1;|grain=1;|41|29|24|7|37faa2|3cfba7
large|grain=1;|grain=1;|41|29|25|7|381f97|3a2097
large|grain=1;|grain=1;|41|29|8|15|6f123a|78163d
large|grain=1;|grain=1;|41|29|9|15|70372f|70352d
large|grain=1;|grain=1;|41|29|15|24|e76a12|e86f14
large|grain=1;|grain=1;|41|29|16|24|e88f07|e78e07
large|grain=1;|grain=1;|41|29|40|28|a4bbf3|9dbbf2
black|grain=1;|grain=1;|4|2|0|0|000000|000001
black|grain=1;|grain=1;|4|2|1|0|000000|020302
black|grain=1;|grain=1;|4|2|2|0|000000|010000
black|grain=1;|grain=1;|4|2|3|0|000000|010301
black|grain=1;|grain=1;|4|2|0|1|000000|000000
black|grain=1;|grain=1;|4|2|1|1|000000|000000
black|grain=1;|grain=1;|4|2|2|1|000000|020201
black|grain=1;|grain=1;|4|2|3|1|000000|000000
low|grain=1;|grain=1;|4|2|0|0|010101|010102
low|grain=1;|grain=1;|4|2|1|0|020202|040504
low|grain=1;|grain=1;|4|2|2|0|030303|050303
low|grain=1;|grain=1;|4|2|3|0|010101|020402
low|grain=1;|grain=1;|4|2|0|1|020202|020202
low|grain=1;|grain=1;|4|2|1|1|030303|020202
low|grain=1;|grain=1;|4|2|2|1|010101|030302
low|grain=1;|grain=1;|4|2|3|1|020202|000000
missing_flag|grain=;|grain=;|5|3|0|0|0007ff|0008ff
missing_flag|grain=;|grain=;|5|3|2|1|070ab2|0709b0
missing_flag|grain=;|grain=;|5|3|4|2|0e0d65|111272
trailing_empty|grain=1,;|grain=1,;|5|3|0|0|0007ff|0008ff
trailing_empty|grain=1,;|grain=1,;|5|3|2|1|070ab2|0709b0
trailing_empty|grain=1,;|grain=1,;|5|3|4|2|0e0d65|111272
empty_fields|grain=1,,;|grain=1,,;|5|3|0|0|0007ff|0008ff
empty_fields|grain=1,,;|grain=1,,;|5|3|2|1|070ab2|0709b0
empty_fields|grain=1,,;|grain=1,,;|5|3|4|2|0e0d65|111272
flag_range|grain=999;|grain=999;|5|3|0|0|0007ff|0008ff
flag_range|grain=999;|grain=999;|5|3|2|1|070ab2|0709b0
flag_range|grain=999;|grain=999;|5|3|4|2|0e0d65|111272
flag_text|grain=abc;|grain=abc;|5|3|0|0|0007ff|0008ff
flag_text|grain=abc;|grain=abc;|5|3|2|1|070ab2|0709b0
flag_text|grain=abc;|grain=abc;|5|3|4|2|0e0d65|111272
flag_nonfinite|grain=nan;|grain=nan;|5|3|0|0|0007ff|0008ff
flag_nonfinite|grain=nan;|grain=nan;|5|3|2|1|070ab2|0709b0
flag_nonfinite|grain=nan;|grain=nan;|5|3|4|2|0e0d65|111272
bad_text|grain=1,abc;Invert=1;||5|3|0|0|0007ff|0007ff
bad_text|grain=1,abc;Invert=1;||5|3|2|1|070ab2|070ab2
bad_text|grain=1,abc;Invert=1;||5|3|4|2|0e0d65|0e0d65
bad_range|Invert=1;grain=1,999;grain2=1;|Invert=1;|5|3|0|0|0007ff|fff800
bad_range|Invert=1;grain=1,999;grain2=1;|Invert=1;|5|3|2|1|070ab2|f8f54d
bad_range|Invert=1;grain=1,999;grain2=1;|Invert=1;|5|3|4|2|0e0d65|f1f29a
bad_nonfinite|grain=1,inf;Invert=1;||5|3|0|0|0007ff|0007ff
bad_nonfinite|grain=1,inf;Invert=1;||5|3|2|1|070ab2|070ab2
bad_nonfinite|grain=1,inf;Invert=1;||5|3|4|2|0e0d65|0e0d65
bad_overflow|grain=1,1e999;Invert=1;||5|3|0|0|0007ff|0007ff
bad_overflow|grain=1,1e999;Invert=1;||5|3|2|1|070ab2|070ab2
bad_overflow|grain=1,1e999;Invert=1;||5|3|4|2|0e0d65|0e0d65
grain_then_grain2|grain=1;grain2=1;|grain=1;grain2=1;|5|3|0|0|0007ff|020aff
grain_then_grain2|grain=1;grain2=1;|grain=1;grain2=1;|5|3|1|0|012cf4|0333f6
grain_then_grain2|grain=1;grain2=1;|grain=1;grain2=1;|5|3|2|0|0251e9|0455ea
grain_then_grain2|grain=1;grain2=1;|grain=1;grain2=1;|5|3|3|0|0376de|0480e2
grain_then_grain2|grain=1;grain2=1;|grain=1;grain2=1;|5|3|4|0|049bd3|0aafda
grain_then_grain2|grain=1;grain2=1;|grain=1;grain2=1;|5|3|0|1|05c0c8|05c5cb
grain_then_grain2|grain=1;grain2=1;|grain=1;grain2=1;|5|3|1|1|06e5bd|09eac0
grain_then_grain2|grain=1;grain2=1;|grain=1;grain2=1;|5|3|2|1|070ab2|0506ac
grain_then_grain2|grain=1;grain2=1;|grain=1;grain2=1;|5|3|3|1|082fa7|062da5
grain_then_grain2|grain=1;grain2=1;|grain=1;grain2=1;|5|3|4|1|09549c|074d9b
grain_then_grain2|grain=1;grain2=1;|grain=1;grain2=1;|5|3|0|2|0a7991|03607a
grain_then_grain2|grain=1;grain2=1;|grain=1;grain2=1;|5|3|1|2|0b9e86|0caf92
grain_then_grain2|grain=1;grain2=1;|grain=1;grain2=1;|5|3|2|2|0cc37b|0dca80
grain_then_grain2|grain=1;grain2=1;|grain=1;grain2=1;|5|3|3|2|0de870|03d84f
grain_then_grain2|grain=1;grain2=1;|grain=1;grain2=1;|5|3|4|2|0e0d65|131678
grain2_then_grain|grain2=1;grain=1;|grain2=1;grain=1;|5|3|0|0|0007ff|020aff
grain2_then_grain|grain2=1;grain=1;|grain2=1;grain=1;|5|3|1|0|012cf4|0333f6
grain2_then_grain|grain2=1;grain=1;|grain2=1;grain=1;|5|3|2|0|0251e9|0455ea
grain2_then_grain|grain2=1;grain=1;|grain2=1;grain=1;|5|3|3|0|0376de|0480e2
grain2_then_grain|grain2=1;grain=1;|grain2=1;grain=1;|5|3|4|0|049bd3|0aafda
grain2_then_grain|grain2=1;grain=1;|grain2=1;grain=1;|5|3|0|1|05c0c8|05c5cb
grain2_then_grain|grain2=1;grain=1;|grain2=1;grain=1;|5|3|1|1|06e5bd|09eac0
grain2_then_grain|grain2=1;grain=1;|grain2=1;grain=1;|5|3|2|1|070ab2|0506ac
grain2_then_grain|grain2=1;grain=1;|grain2=1;grain=1;|5|3|3|1|082fa7|062da5
grain2_then_grain|grain2=1;grain=1;|grain2=1;grain=1;|5|3|4|1|09549c|074d9b
grain2_then_grain|grain2=1;grain=1;|grain2=1;grain=1;|5|3|0|2|0a7991|03607a
grain2_then_grain|grain2=1;grain=1;|grain2=1;grain=1;|5|3|1|2|0b9e86|0caf92
grain2_then_grain|grain2=1;grain=1;|grain2=1;grain=1;|5|3|2|2|0cc37b|0dca80
grain2_then_grain|grain2=1;grain=1;|grain2=1;grain=1;|5|3|3|2|0de870|03d84f
grain2_then_grain|grain2=1;grain=1;|grain2=1;grain=1;|5|3|4|2|0e0d65|131678
grain2_grain_grain2|grain2=1;grain=1;grain2=1;|grain2=1;grain=1;grain2=1;|5|3|0|0|0007ff|0001f9
grain2_grain_grain2|grain2=1;grain=1;grain2=1;|grain2=1;grain=1;grain2=1;|5|3|1|0|012cf4|0127f1
grain2_grain_grain2|grain2=1;grain=1;grain2=1;|grain2=1;grain=1;grain2=1;|5|3|2|0|0251e9|003de2
grain2_grain_grain2|grain2=1;grain=1;grain2=1;|grain2=1;grain=1;grain2=1;|5|3|3|0|0376de|006ddc
grain2_grain_grain2|grain2=1;grain=1;grain2=1;|grain2=1;grain=1;grain2=1;|5|3|4|0|049bd3|059ed0
grain2_grain_grain2|grain2=1;grain=1;grain2=1;|grain2=1;grain=1;grain2=1;|5|3|0|1|05c0c8|02b7c0
grain2_grain_grain2|grain2=1;grain=1;grain2=1;|grain2=1;grain=1;grain2=1;|5|3|1|1|06e5bd|05e3b6
grain2_grain_grain2|grain2=1;grain=1;grain2=1;|grain2=1;grain=1;grain2=1;|5|3|2|1|070ab2|0505ac
grain2_grain_grain2|grain2=1;grain=1;grain2=1;|grain2=1;grain=1;grain2=1;|5|3|3|1|082fa7|04289f
grain2_grain_grain2|grain2=1;grain=1;grain2=1;|grain2=1;grain=1;grain2=1;|5|3|4|1|09549c|064896
grain2_grain_grain2|grain2=1;grain=1;grain2=1;|grain2=1;grain=1;grain2=1;|5|3|0|2|0a7991|02566e
grain2_grain_grain2|grain2=1;grain=1;grain2=1;|grain2=1;grain=1;grain2=1;|5|3|1|2|0b9e86|08a384
grain2_grain_grain2|grain2=1;grain=1;grain2=1;|grain2=1;grain=1;grain2=1;|5|3|2|2|0cc37b|0ccb85
grain2_grain_grain2|grain2=1;grain=1;grain2=1;|grain2=1;grain=1;grain2=1;|5|3|3|2|0de870|03d64d
grain2_grain_grain2|grain2=1;grain=1;grain2=1;|grain2=1;grain=1;grain2=1;|5|3|4|2|0e0d65|16187d
grain_grain_grain2|grain=1;grain=1;grain2=1;|grain=1;grain=1;grain2=1;|5|3|0|0|0007ff|0001f9
grain_grain_grain2|grain=1;grain=1;grain2=1;|grain=1;grain=1;grain2=1;|5|3|1|0|012cf4|0127f1
grain_grain_grain2|grain=1;grain=1;grain2=1;|grain=1;grain=1;grain2=1;|5|3|2|0|0251e9|003de2
grain_grain_grain2|grain=1;grain=1;grain2=1;|grain=1;grain=1;grain2=1;|5|3|3|0|0376de|006ddc
grain_grain_grain2|grain=1;grain=1;grain2=1;|grain=1;grain=1;grain2=1;|5|3|4|0|049bd3|059ed0
grain_grain_grain2|grain=1;grain=1;grain2=1;|grain=1;grain=1;grain2=1;|5|3|0|1|05c0c8|02b7c0
grain_grain_grain2|grain=1;grain=1;grain2=1;|grain=1;grain=1;grain2=1;|5|3|1|1|06e5bd|05e3b6
grain_grain_grain2|grain=1;grain=1;grain2=1;|grain=1;grain=1;grain2=1;|5|3|2|1|070ab2|0505ac
grain_grain_grain2|grain=1;grain=1;grain2=1;|grain=1;grain=1;grain2=1;|5|3|3|1|082fa7|04289f
grain_grain_grain2|grain=1;grain=1;grain2=1;|grain=1;grain=1;grain2=1;|5|3|4|1|09549c|064896
grain_grain_grain2|grain=1;grain=1;grain2=1;|grain=1;grain=1;grain2=1;|5|3|0|2|0a7991|02566e
grain_grain_grain2|grain=1;grain=1;grain2=1;|grain=1;grain=1;grain2=1;|5|3|1|2|0b9e86|08a384
grain_grain_grain2|grain=1;grain=1;grain2=1;|grain=1;grain=1;grain2=1;|5|3|2|2|0cc37b|0ccb85
grain_grain_grain2|grain=1;grain=1;grain2=1;|grain=1;grain=1;grain2=1;|5|3|3|2|0de870|03d64d
grain_grain_grain2|grain=1;grain=1;grain2=1;|grain=1;grain=1;grain2=1;|5|3|4|2|0e0d65|16187d
bad_after_grain2|grain2=1;grain=1,abc;grain2=1;|grain2=1;|5|3|0|0|0007ff|0008ff
bad_after_grain2|grain2=1;grain=1,abc;grain2=1;|grain2=1;|5|3|1|0|012cf4|0231f5
bad_after_grain2|grain2=1;grain=1,abc;grain2=1;|grain2=1;|5|3|2|0|0251e9|0251e8
bad_after_grain2|grain2=1;grain=1,abc;grain2=1;|grain2=1;|5|3|3|0|0376de|0275db
bad_after_grain2|grain2=1;grain=1,abc;grain2=1;|grain2=1;|5|3|4|0|049bd3|06a2d5
bad_after_grain2|grain2=1;grain=1,abc;grain2=1;|grain2=1;|5|3|0|1|05c0c8|05c1c9
bad_after_grain2|grain2=1;grain=1,abc;grain2=1;|grain2=1;|5|3|1|1|06e5bd|07e8be
bad_after_grain2|grain2=1;grain=1,abc;grain2=1;|grain2=1;|5|3|2|1|070ab2|0709b0
bad_after_grain2|grain2=1;grain=1,abc;grain2=1;|grain2=1;|5|3|3|1|082fa7|062ba1
bad_after_grain2|grain2=1;grain=1,abc;grain2=1;|grain2=1;|5|3|4|1|09549c|09549e
bad_after_grain2|grain2=1;grain=1,abc;grain2=1;|grain2=1;|5|3|0|2|0a7991|0a768e
bad_after_grain2|grain2=1;grain=1,abc;grain2=1;|grain2=1;|5|3|1|2|0b9e86|0ba68c
bad_after_grain2|grain2=1;grain=1,abc;grain2=1;|grain2=1;|5|3|2|2|0cc37b|0bc279
bad_after_grain2|grain2=1;grain=1,abc;grain2=1;|grain2=1;|5|3|3|2|0de870|09e261
bad_after_grain2|grain2=1;grain=1,abc;grain2=1;|grain2=1;|5|3|4|2|0e0d65|111272
"#;

    type CsoportKulcs = (String, String, String, u32, u32);
    type PixelMinta = (u32, u32, [u8; 3], [u8; 3]);

    #[test]
    fn grain_a_picasapy_teljes_lancabol_rogzitett_keppontokat_ad() {
        let mut csoportok: BTreeMap<CsoportKulcs, Vec<PixelMinta>> = BTreeMap::new();
        for sor in ELVARASOK.lines().filter(|sor| !sor.is_empty() && !sor.starts_with('#')) {
            let mezok: Vec<_> = sor.split('|').collect();
            assert_eq!(mezok.len(), 9, "Hibás táblázatsor: {sor}");
            let kulcs = (
                mezok[0].to_owned(),
                mezok[1].to_owned(),
                mezok[2].to_owned(),
                mezok[3].parse().unwrap_or_default(),
                mezok[4].parse().unwrap_or_default(),
            );
            csoportok.entry(kulcs).or_default().push((
                mezok[5].parse().unwrap_or_default(),
                mezok[6].parse().unwrap_or_default(),
                rgb(mezok[7]),
                rgb(mezok[8]),
            ));
        }

        for ((eset, lanc, mert_prefix, szelesseg, magassag), mintak) in csoportok {
            let kep = RgbImage::from_fn(szelesseg, magassag, |x, y| {
                Rgb(bemeneti_pixel(&eset, (y * szelesseg + x) as usize))
            });
            let ertelmezett = crate::lanc::ertelmez(&lanc);
            let nevek: Vec<_> = ertelmezett
                .lepesek
                .iter()
                .map(|lepes| lepes.nev.to_ascii_lowercase())
                .collect();
            let vart_nevek: Vec<String> = mert_prefix
                .split(';')
                .filter(|tag| !tag.is_empty())
                .map(|tag| tag.split('=').next().unwrap_or_default().to_ascii_lowercase())
                .collect();
            assert_eq!(nevek, vart_nevek, "Eltérő láncelőtag: {eset}, {lanc}");

            let futtatas = crate::alkalmaz(&lanc, &kep);
            assert!(futtatas.is_ok(), "A részleges lánc hibára futott: {eset}");
            let eredmeny = futtatas.unwrap_or_else(|_| kep.clone());
            assert_eq!(eredmeny.dimensions(), (szelesseg, magassag), "{eset}");
            for (x, y, vart_bemenet, vart_kimenet) in mintak {
                assert_eq!(kep.get_pixel(x, y).0, vart_bemenet, "bemenet: {eset}, ({x},{y})");
                assert_eq!(eredmeny.get_pixel(x, y).0, vart_kimenet, "kimenet: {eset}, ({x},{y})");
            }
        }
    }

    #[test]
    fn grain_parameterei_nem_olvasott_flaget_es_ures_zaro_mezot_tartalmaznak() {
        let kep = RgbImage::from_fn(5, 3, |x, y| {
            Rgb(bemeneti_pixel("small", (y * 5 + x) as usize))
        });
        let elvart = [0, 8, 255];
        for lanc in ["grain=;", "grain=1,;", "grain=1,,;", "grain=abc;", "grain=999;", "grain=nan;"] {
            let ertelmezett = crate::lanc::ertelmez(lanc);
            assert_eq!(ertelmezett.lepesek.len(), 1, "{lanc}");
            assert_eq!(ertelmezett.elvagva, None, "{lanc}");
            let futtatas = crate::alkalmaz(lanc, &kep);
            assert!(futtatas.is_ok(), "A grain hibára futott: {lanc}");
            assert_eq!(futtatas.unwrap_or_else(|_| kep.clone()).get_pixel(0, 0).0, elvart, "{lanc}");
        }
        assert_eq!(
            crate::alkalmaz("grain=1;", &kep)
                .unwrap_or_else(|_| kep.clone())
                .get_pixel(0, 0)
                .0,
            elvart
        );

        for lanc in ["grain=1,abc;", "grain=1,999;", "grain=1,nan;", "grain=1,inf;", "grain=1,1e999;"] {
            let ertelmezett = crate::lanc::ertelmez(lanc);
            assert!(ertelmezett.lepesek.is_empty(), "{lanc}");
            assert!(ertelmezett.elvagva.is_some(), "{lanc}");
            let futtatas = crate::alkalmaz(lanc, &kep);
            assert!(futtatas.is_ok(), "A levágott lánc hibára futott: {lanc}");
            assert_eq!(
                futtatas.unwrap_or_else(|_| kep.clone()).get_pixel(0, 0).0,
                kep.get_pixel(0, 0).0,
                "{lanc}"
            );
        }
    }

    fn bemeneti_pixel(eset: &str, index: usize) -> [u8; 3] {
        match eset {
            "gray_sweep" => [index as u8; 3],
            "black" => [0; 3],
            "low" => [1 + (index % 3) as u8; 3],
            _ => [
                (index % 256) as u8,
                ((index * 37 + 7) % 256) as u8,
                ((255 + 256 - (index * 11) % 256) % 256) as u8,
            ],
        }
    }

    fn rgb(hex: &str) -> [u8; 3] {
        [
            u8::from_str_radix(&hex[0..2], 16).unwrap_or_default(),
            u8::from_str_radix(&hex[2..4], 16).unwrap_or_default(),
            u8::from_str_radix(&hex[4..6], 16).unwrap_or_default(),
        ]
    }
}
