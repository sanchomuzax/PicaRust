// GENERÁLT FÁJL: a `tests/gyujtemeny_jelszo_meres.py` írja a PicasaPy futtatott értékeiből,
// kézzel ne szerkeszd. A mezők jelentése a `src/gyujtemeny_jelszo_meres_tesztek.rs`
// fejkommentjében áll. A jelszavak mintaértékek.

pub const PICASAPY_MD5: &str = r###"|d41d8cd98f00b204e9800998ecf8427e
a|0cc175b9c0f1b6a831c399e269772661
titok|201016e8206a5f42aa527090511504d5
Titok|d6b48c7ece3a9763b3f72872c50c1670
 titok |61844c26f6faa4df61f3efd15bea9bb6
árvíztűrő tükörfúrógép|4740a17e082e3988a99d1e8ab211814f
😀 kulcs|eb65c393f0e083dbef2baea6f503654b
a\{7c}b|d0726241020676b14aa6298ce6a18b21
a\{5c}b|2b28f46e64b4e84814aa8dc22ab1c36d
xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx|04364420e25c512fd958a70738aa8f72
xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx|668a72d5ba17f08e62dabcafad6db14b
xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx|7dc2ca208106a2f703567bdff99d8981
xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx|c1bb4f81d892b2d57947682aeb252456
xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx|1bc932052302d074bdec39795fe00cf6
yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy|b2ea3db8221fa9ae01ee0adf42970ba0
yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy|723628a6315542e744e4bc6e2f9c84d2
zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz|7057a5f99bf5773b65e06e0539314d1c
"###;

pub const PICASAPY_MODERN: &str = r###"titok|000102030405060708090a0b0c0d0e0f|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=
árvíztűrő|000102030405060708090a0b0c0d0e0f|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$4nc9OI/2JsGMOCNe+hZ1OR3PkJp0kD4A6ozdnJ5AYLU=
"###;

pub const PICASAPY_EGYEZIK: &str = r###"|titok|0
||0
201016e8206a5f42aa527090511504d5|titok|1
201016e8206a5f42aa527090511504d5|Titok|0
201016e8206a5f42aa527090511504d5|titok |0
201016e8206a5f42aa527090511504d5||0
d41d8cd98f00b204e9800998ecf8427e||1
201016E8206A5F42AA527090511504D5|titok|0
201016e8206a5f42aa527090511504d|titok|0
201016e8206a5f42aa527090511504d50|titok|0
201016e8206a5f42aa527090511504d5\{a}|titok|0
 01016e8206a5f42aa527090511504d5|titok|0
gggggggggggggggggggggggggggggggg|titok|0
titok|titok|0
picasapy-pbkdf2-sha256$1$AQgPFh0kKzI5QEdOVVxjag==$X2AdkvWnzpa8nl+hUkK4dQG7w2yMW1/Ur8Ond7PhYcQ=|titok|1
picasapy-pbkdf2-sha256$1$AQgPFh0kKzI5QEdOVVxjag==$X2AdkvWnzpa8nl+hUkK4dQG7w2yMW1/Ur8Ond7PhYcQ=|titokx|0
picasapy-pbkdf2-sha256$2$ICcuNTxDSlFYX2ZtdHuCiQ==$JMPVrT1mLck9S9LvbNlGRS70+2jJddxGr/VSGRMHa3k=|titok|1
picasapy-pbkdf2-sha256$2$ICcuNTxDSlFYX2ZtdHuCiQ==$JMPVrT1mLck9S9LvbNlGRS70+2jJddxGr/VSGRMHa3k=|titokx|0
picasapy-pbkdf2-sha256$1000$P0ZNVFtiaXB3foWMk5qhqA==$gi+m8WJ+7hDiAzc2BWCcLp8qis+Ppbx7DMldWIG/ekg=|titok|1
picasapy-pbkdf2-sha256$1000$P0ZNVFtiaXB3foWMk5qhqA==$gi+m8WJ+7hDiAzc2BWCcLp8qis+Ppbx7DMldWIG/ekg=|titokx|0
picasapy-pbkdf2-sha256$3$XmVsc3qBiI+WnaSrsrnAxw==$+1jRxgZvfmnnY7b9/LOBbVFwsz4kE+Gt+s8YyAxqQLs=||1
picasapy-pbkdf2-sha256$3$XmVsc3qBiI+WnaSrsrnAxw==$+1jRxgZvfmnnY7b9/LOBbVFwsz4kE+Gt+s8YyAxqQLs=|x|0
picasapy-pbkdf2-sha256$2$fQ==$rOzNuD209K6cXDHjJp51Fx526JdKwHgAfgE0CVFjYXw=|árvíztűrő|1
picasapy-pbkdf2-sha256$2$fQ==$rOzNuD209K6cXDHjJp51Fx526JdKwHgAfgE0CVFjYXw=|árvíztűrőx|0
picasapy-pbkdf2-sha256$1$nKOqsbi/xs3U2+Lp8Pf+BQwTGiEoLzY9REtSWWBnbnV8g4qRmJ+mrbS7wsnQ197l7PP6$yM3+ZbWihBuCmYUb9AoosytuwZAX8LoHu1xTht+iTlE=|kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk|1
picasapy-pbkdf2-sha256$1$nKOqsbi/xs3U2+Lp8Pf+BQwTGiEoLzY9REtSWWBnbnV8g4qRmJ+mrbS7wsnQ197l7PP6$yM3+ZbWihBuCmYUb9AoosytuwZAX8LoHu1xTht+iTlE=|kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkx|0
picasapy-pbkdf2-sha256$2$u8LJ0Nfe5ezz+gEIDxYdJCsyOUBHTlVcY2pxeH+GjZSboqmwt77FzNPa4ejv9v0ECxIZIA==$RBvF7q6K/DxZbIr/nIm1gXx6Lafj5Kp9RDx1tj+o7r0=|kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk|1
picasapy-pbkdf2-sha256$2$u8LJ0Nfe5ezz+gEIDxYdJCsyOUBHTlVcY2pxeH+GjZSboqmwt77FzNPa4ejv9v0ECxIZIA==$RBvF7q6K/DxZbIr/nIm1gXx6Lafj5Kp9RDx1tj+o7r0=|kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkx|0
picasapy-pbkdf2-sha256$1$2uHo7/b9BAsSGSAnLjU8Q0pRWF9mbXR7gomQl56lrLO6wcjP1t3k6/L5AAcOFRwjKjE4P0ZNVA==$AJArTREbJXD1L5NmeZk89NAd+0/hJ5miVxN3ITNusy8=|kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk|1
picasapy-pbkdf2-sha256$1$2uHo7/b9BAsSGSAnLjU8Q0pRWF9mbXR7gomQl56lrLO6wcjP1t3k6/L5AAcOFRwjKjE4P0ZNVA==$AJArTREbJXD1L5NmeZk89NAd+0/hJ5miVxN3ITNusy8=|kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkx|0
picasapy-pbkdf2-sha256$1$+QAHDhUcIyoxOD9GTVRbYmlwd36FjJOaoaivtr3Ey9LZ4Ofu9fwDChEYHyYtNDtCSVBXXmVsc3qBiI8=$bnJ09BayGXSya8vzNvOZeuZQZzvwHE6fX6IBGCFjKz0=|kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk|1
picasapy-pbkdf2-sha256$1$+QAHDhUcIyoxOD9GTVRbYmlwd36FjJOaoaivtr3Ey9LZ4Ofu9fwDChEYHyYtNDtCSVBXXmVsc3qBiI8=$bnJ09BayGXSya8vzNvOZeuZQZzvwHE6fX6IBGCFjKz0=|kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkx|0
picasapy-pbkdf2-sha256$2$GB8mLTQ7QklQV15lbHN6gYiPlp2kq7K5wMfO1dzj6vH4/wYNFBsiKTA3PkVMU1phaG92fYSLkpmgp661$CUNf5HvIjR4ombySa/IDLXpZxhqi+t1DxlIQO3Z79H8=|kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk|1
picasapy-pbkdf2-sha256$2$GB8mLTQ7QklQV15lbHN6gYiPlp2kq7K5wMfO1dzj6vH4/wYNFBsiKTA3PkVMU1phaG92fYSLkpmgp661$CUNf5HvIjR4ombySa/IDLXpZxhqi+t1DxlIQO3Z79H8=|kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkx|0
picasapy-pbkdf2-sha256$1$Nz5FTFNaYWhvdn2Ei5KZoKeutbzDytHY3+bt9PsCCRAXHiUsMzpBSE9WXWRrcnmAh46VnKOqsbi/xs3U2+Lp8A==$pfIMHkvbsnalZoA5cWBTqNOpHwQeojIRzZpfY0fMMTI=|kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk|1
picasapy-pbkdf2-sha256$1$Nz5FTFNaYWhvdn2Ei5KZoKeutbzDytHY3+bt9PsCCRAXHiUsMzpBSE9WXWRrcnmAh46VnKOqsbi/xs3U2+Lp8A==$pfIMHkvbsnalZoA5cWBTqNOpHwQeojIRzZpfY0fMMTI=|kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkx|0
picasapy-pbkdf2-sha256$5$Vl1ka3J5gIeOlZyjqrG4v8bN1Nvi6fD3/gUMExohKC82PURLUllgZ251fIOKkZifpq20u8LJ0Nfe5ezz+gEIDxYdJCsyOUBHTlVcY2pxeH+GjZSboqmwt77FzNPa4ejv9v0ECw==$iz6YDIgIV5vVG9AKwM9gbg0dtMp1RNTKqAhMrw0o+Fg=|😀|1
picasapy-pbkdf2-sha256$5$Vl1ka3J5gIeOlZyjqrG4v8bN1Nvi6fD3/gUMExohKC82PURLUllgZ251fIOKkZifpq20u8LJ0Nfe5ezz+gEIDxYdJCsyOUBHTlVcY2pxeH+GjZSboqmwt77FzNPa4ejv9v0ECw==$iz6YDIgIV5vVG9AKwM9gbg0dtMp1RNTKqAhMrw0o+Fg=|😀x|0
picasapy-pbkdf2-sha256$1$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|1
picasapy-pbkdf2-sha256$2$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|0
picasapy-pbkdf2-sha256$1$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|1
picasapy-pbkdf2-sha256$01$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|1
picasapy-pbkdf2-sha256$000002$AAECAwQFBgcICQoLDA0ODw==$IDDpLNE/mq9kOJn2vK1sbY7HU/FzJ99nBdlUrvkq8XI=|titok|1
picasapy-pbkdf2-sha256$$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|0
picasapy-pbkdf2-sha256$abc$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|0
picasapy-pbkdf2-sha256$1.0$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|0
picasapy-pbkdf2-sha256$0x1$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|0
picasapy-pbkdf2-sha256$-1$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|0
picasapy-pbkdf2-sha256$0$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|0
picasapy-pbkdf2-sha256$00$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|0
picasapy-pbkdf2-sha256$1,0$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|0
picasapy-pbkdf2-sha256$1$QUJD$baBI8NoEWkpzvkMvqBaPavG8/t/8U4rjoRTglDKqoi8=|titok|1
picasapy-pbkdf2-sha256$1$QUI=$CGYv5TKPGRGTdgySVACjgKbMFePTp+EjTPROUU1f48A=|titok|1
picasapy-pbkdf2-sha256$1$QQ==$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|1
picasapy-pbkdf2-sha256$1$QR==$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|1
picasapy-pbkdf2-sha256$1$QUJ=$CGYv5TKPGRGTdgySVACjgKbMFePTp+EjTPROUU1f48A=|titok|1
picasapy-pbkdf2-sha256$1$QUJDQQ==$gY/ETP0PsTz8+JbwnNd6V+m5E+theA3WOABXX3JvBnI=|titok|1
picasapy-pbkdf2-sha256$1$+/8=$P3NLtxP8aYg7CQa8cHah2HuihAMhb1DgyRCJkLO0ZRE=|titok|1
picasapy-pbkdf2-sha256$1$QQ=$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$QQ$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$QQ===$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$=QQ=$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$Q=Q=$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$QQ==QUJD$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$ QUJD$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$QUJD\{a}$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$QU JD$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$QUJ-$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$QUJ_$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$====$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$QUJDQ$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$QUJD=$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$A===$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$AA=A$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$QUJDé$etYfeX6/aPyv801QobKGCr5b4GxIym/O9h3ACElKpLE=|titok|0
picasapy-pbkdf2-sha256$1$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKg==|titok|0
picasapy-pbkdf2-sha256$1$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsgA|titok|0
picasapy-pbkdf2-sha256$1$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg|titok|0
picasapy-pbkdf2-sha256$1$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg==|titok|0
picasapy-pbkdf2-sha256$1$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=\{a}|titok|0
picasapy-pbkdf2-sha256$1$AAECAwQFBgcICQoLDA0ODw==$ WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|0
picasapy-pbkdf2-sha256$1$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsh=|titok|1
picasapy-pbkdf2-sha256$1$AAECAwQFBgcICQoLDA0ODw==$|titok|0
picasapy-pbkdf2-sha256$1$AAECAwQFBgcICQoLDA0ODw==$!!!!|titok|0
picasapy-pbkdf2-sha256$|titok|0
picasapy-pbkdf2-sha256$1$AAECAwQFBgcICQoLDA0ODw==|titok|0
picasapy-pbkdf2-sha256$1$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=$|titok|0
picasapy-pbkdf2-sha512$1$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|0
PICASAPY-PBKDF2-SHA256$1$AAECAWQFBGCICQOLDA0ODW==$WBDG4YYIFFQRZOPBHVZ/DAEMC9ONIKMUEVURPAVSKSG=|titok|0
 picasapy-pbkdf2-sha256$1$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|0
"###;

pub const PICASAPY_ELTERO_LENYOMATOK: &str = r###"laza_korszam|picasapy-pbkdf2-sha256$+1$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|1
laza_korszam|picasapy-pbkdf2-sha256$ 1$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|1
laza_korszam|picasapy-pbkdf2-sha256$1 $AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|1
laza_korszam|picasapy-pbkdf2-sha256$1_0$AAECAwQFBgcICQoLDA0ODw==$l2t+cFRs6DIYnS3vKInbk/4xIkjDqbR9Y0t5Q01vUrU=|titok|1
laza_korszam|picasapy-pbkdf2-sha256$١$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|1
laza_korszam|picasapy-pbkdf2-sha256$1\{a}$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|1
laza_korszam|picasapy-pbkdf2-sha256$１$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|1
tul_nagy_korszam|picasapy-pbkdf2-sha256$2147483648$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|OverflowError
tul_nagy_korszam|picasapy-pbkdf2-sha256$18446744073709551616$AAECAwQFBgcICQoLDA0ODw==$WBDG4yyiffqRZoPbhvz/DAEmC9ONIKmUEVUrpaVSKsg=|titok|OverflowError
nul_utan|ti\{0}tok||d309d0421d08a253bb49fecd04223db7
nul_elott|ti||e00fba6fedfb8a49e13346f7099a23fc
"###;

pub const PICASAPY_JELENETEK: &str = r###"beallitas|kezdet|Család||0|0
beallitas|nyit|nyitva|set|Password Entry|Please enter a password to use for this collection|011||||Add/Change a password...|0|00|0||00||0|-
beallitas|U=titok|nyitva|set|Password Entry|Please enter a password to use for this collection|011||titok||Add/Change a password...|0|00|0||00||0|-
beallitas|E=tito|nyitva|set|Password Entry|Please enter a password to use for this collection|011||titok|tito|Add/Change a password...|0|00|1||00||0|-
beallitas|E=titok|nyitva|set|Password Entry|Please enter a password to use for this collection|011||titok|titok|Add/Change a password...|1|00|0||00||0|-
beallitas|U=|nyitva|set|Password Entry|Please enter a password to use for this collection|011|||titok|Add/Change a password...|0|00|0||00||0|-
beallitas|U=titok|nyitva|set|Password Entry|Please enter a password to use for this collection|011||titok|titok|Add/Change a password...|1|00|0||00||0|-
beallitas|kuld|zarva|201016e8206a5f42aa527090511504d5|1|-
beallitas|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|201016e8206a5f42aa527090511504d5|1|-
beallitas|J=rossz|nyitva|manage|Password Entry|Please enter a password to open this collection|100|rossz|||Open|1|11|0||00|201016e8206a5f42aa527090511504d5|1|-
beallitas|kuld|nyitva|manage|Password Entry|Please enter a password to open this collection|100|rossz|||Open|1|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|1|-
beallitas|J=Titok|nyitva|manage|Password Entry|Please enter a password to open this collection|100|Titok|||Open|1|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|1|-
beallitas|kuld|nyitva|manage|Password Entry|Please enter a password to open this collection|100|Titok|||Open|1|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|1|-
beallitas|J=titok|nyitva|manage|Password Entry|Please enter a password to open this collection|100|titok|||Open|1|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|1|-
beallitas|kuld|zarva|201016e8206a5f42aa527090511504d5|0|-
beallitas|ujra|zarva|201016e8206a5f42aa527090511504d5|1|-
beallitas|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|201016e8206a5f42aa527090511504d5|1|-
beallitas|J=titok|nyitva|manage|Password Entry|Please enter a password to open this collection|100|titok|||Open|1|11|0||00|201016e8206a5f42aa527090511504d5|1|-
beallitas|enter=J|zarva|201016e8206a5f42aa527090511504d5|0|-
csere_zart|kezdet|Család|a0e09290ac172c055b4e6fd0df46f0a5|0|0
csere_zart|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_zart|csere|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_zart|J=hibas|nyitva|manage|Password Entry|Please enter a password to open this collection|100|hibas|||Open|1|11|0||00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_zart|csere|nyitva|manage|Password Entry|Please enter a password to open this collection|100|hibas|||Open|1|11|0|Please provide a valid password|00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_zart|J=regi|nyitva|manage|Password Entry|Please enter a password to open this collection|100|regi|||Open|1|11|0|Please provide a valid password|00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_zart|csere|nyitva|change|Password Entry|Please enter a password to use for this collection|111|regi|||Add/Change a password...|0|00|0||00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_zart|U=uj|nyitva|change|Password Entry|Please enter a password to use for this collection|111|regi|uj||Add/Change a password...|0|00|0||00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_zart|E=ujj|nyitva|change|Password Entry|Please enter a password to use for this collection|111|regi|uj|ujj|Add/Change a password...|0|00|1||00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_zart|E=uj|nyitva|change|Password Entry|Please enter a password to use for this collection|111|regi|uj|uj|Add/Change a password...|1|00|0||00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_zart|kuld|zarva|3d2c350ce8caf2783ee09f5f8f9cd5e3|0|-
csere_zart|ujra|zarva|3d2c350ce8caf2783ee09f5f8f9cd5e3|1|-
csere_zart|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|3d2c350ce8caf2783ee09f5f8f9cd5e3|1|-
csere_zart|J=regi|nyitva|manage|Password Entry|Please enter a password to open this collection|100|regi|||Open|1|11|0||00|3d2c350ce8caf2783ee09f5f8f9cd5e3|1|-
csere_zart|kuld|nyitva|manage|Password Entry|Please enter a password to open this collection|100|regi|||Open|1|11|0|Please provide a valid password|00|3d2c350ce8caf2783ee09f5f8f9cd5e3|1|-
csere_zart|J=uj|nyitva|manage|Password Entry|Please enter a password to open this collection|100|uj|||Open|1|11|0|Please provide a valid password|00|3d2c350ce8caf2783ee09f5f8f9cd5e3|1|-
csere_zart|kuld|zarva|3d2c350ce8caf2783ee09f5f8f9cd5e3|0|-
csere_rossz_regivel|kezdet|Család|a0e09290ac172c055b4e6fd0df46f0a5|0|0
csere_rossz_regivel|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_rossz_regivel|J=regi|nyitva|manage|Password Entry|Please enter a password to open this collection|100|regi|||Open|1|11|0||00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_rossz_regivel|csere|nyitva|change|Password Entry|Please enter a password to use for this collection|111|regi|||Add/Change a password...|0|00|0||00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_rossz_regivel|J=masik|nyitva|change|Password Entry|Please enter a password to use for this collection|111|masik|||Add/Change a password...|0|00|0||00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_rossz_regivel|U=uj|nyitva|change|Password Entry|Please enter a password to use for this collection|111|masik|uj||Add/Change a password...|0|00|0||00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_rossz_regivel|E=uj|nyitva|change|Password Entry|Please enter a password to use for this collection|111|masik|uj|uj|Add/Change a password...|1|00|0||00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_rossz_regivel|kuld|nyitva|change|Password Entry|Please enter a password to use for this collection|111|masik|uj|uj|Add/Change a password...|1|00|0|Please provide a valid password|00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_rossz_regivel|J=regi|nyitva|change|Password Entry|Please enter a password to use for this collection|111|regi|uj|uj|Add/Change a password...|1|00|0|Please provide a valid password|00|a0e09290ac172c055b4e6fd0df46f0a5|1|-
csere_rossz_regivel|kuld|zarva|3d2c350ce8caf2783ee09f5f8f9cd5e3|0|-
csere_rossz_regivel|ujra|zarva|3d2c350ce8caf2783ee09f5f8f9cd5e3|1|-
csere_rossz_regivel|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|3d2c350ce8caf2783ee09f5f8f9cd5e3|1|-
csere_rossz_regivel|J=uj|nyitva|manage|Password Entry|Please enter a password to open this collection|100|uj|||Open|1|11|0||00|3d2c350ce8caf2783ee09f5f8f9cd5e3|1|-
csere_rossz_regivel|kuld|zarva|3d2c350ce8caf2783ee09f5f8f9cd5e3|0|-
eltavolitas|kezdet|Család|201016e8206a5f42aa527090511504d5|0|0
eltavolitas|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|201016e8206a5f42aa527090511504d5|1|-
eltavolitas|torol|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|1|-
eltavolitas|J=x|nyitva|manage|Password Entry|Please enter a password to open this collection|100|x|||Open|1|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|1|-
eltavolitas|torol|nyitva|manage|Password Entry|Please enter a password to open this collection|100|x|||Open|1|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|1|-
eltavolitas|J=titok|nyitva|manage|Password Entry|Please enter a password to open this collection|100|titok|||Open|1|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|1|-
eltavolitas|torol|zarva||0|-
eltavolitas|nyit|nyitva|set|Password Entry|Please enter a password to use for this collection|011||||Add/Change a password...|0|00|0||00||0|-
megse|kezdet|Család|201016e8206a5f42aa527090511504d5|0|0
megse|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|201016e8206a5f42aa527090511504d5|1|-
megse|J=titok|nyitva|manage|Password Entry|Please enter a password to open this collection|100|titok|||Open|1|11|0||00|201016e8206a5f42aa527090511504d5|1|-
megse|megse|zarva|201016e8206a5f42aa527090511504d5|1|-
megse|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|201016e8206a5f42aa527090511504d5|1|-
megse|J=titok|nyitva|manage|Password Entry|Please enter a password to open this collection|100|titok|||Open|1|11|0||00|201016e8206a5f42aa527090511504d5|1|-
megse|csere|nyitva|change|Password Entry|Please enter a password to use for this collection|111|titok|||Add/Change a password...|0|00|0||00|201016e8206a5f42aa527090511504d5|1|-
megse|U=uj|nyitva|change|Password Entry|Please enter a password to use for this collection|111|titok|uj||Add/Change a password...|0|00|0||00|201016e8206a5f42aa527090511504d5|1|-
megse|E=uj|nyitva|change|Password Entry|Please enter a password to use for this collection|111|titok|uj|uj|Add/Change a password...|1|00|0||00|201016e8206a5f42aa527090511504d5|1|-
megse|megse|zarva|201016e8206a5f42aa527090511504d5|1|-
megse|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|201016e8206a5f42aa527090511504d5|1|-
enter|kezdet|Család||0|0
enter|nyit|nyitva|set|Password Entry|Please enter a password to use for this collection|011||||Add/Change a password...|0|00|0||00||0|-
enter|M=1|nyitva|set|Password Entry|Please enter a password to use for this collection|011||||Add/Change a password...|0|00|0||00||0|-
enter|U=p|nyitva|set|Password Entry|Please enter a password to use for this collection|011||p||Add/Change a password...|0|00|0||00||0|-
enter|enter=U|nyitva|set|Password Entry|Please enter a password to use for this collection|011||p||Add/Change a password...|0|00|0||00||0|-
enter|E=p|nyitva|set|Password Entry|Please enter a password to use for this collection|011||p|p|Add/Change a password...|1|00|0||00||0|-
enter|enter=E|zarva|83878c91171338902e0fe0fb97a8c47a|1|-
enter|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|83878c91171338902e0fe0fb97a8c47a|1|-
enter|enter=J|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|83878c91171338902e0fe0fb97a8c47a|1|-
enter|J=x|nyitva|manage|Password Entry|Please enter a password to open this collection|100|x|||Open|1|11|0||00|83878c91171338902e0fe0fb97a8c47a|1|-
enter|enter=J|nyitva|manage|Password Entry|Please enter a password to open this collection|100|x|||Open|1|11|0|Please provide a valid password|00|83878c91171338902e0fe0fb97a8c47a|1|-
enter|J=p|nyitva|manage|Password Entry|Please enter a password to open this collection|100|p|||Open|1|11|0|Please provide a valid password|00|83878c91171338902e0fe0fb97a8c47a|1|-
enter|csere|nyitva|change|Password Entry|Please enter a password to use for this collection|111|p|||Add/Change a password...|0|00|0||00|83878c91171338902e0fe0fb97a8c47a|1|-
enter|U=q|nyitva|change|Password Entry|Please enter a password to use for this collection|111|p|q||Add/Change a password...|0|00|0||00|83878c91171338902e0fe0fb97a8c47a|1|-
enter|E=q|nyitva|change|Password Entry|Please enter a password to use for this collection|111|p|q|q|Add/Change a password...|1|00|0||00|83878c91171338902e0fe0fb97a8c47a|1|-
enter|enter=J|nyitva|change|Password Entry|Please enter a password to use for this collection|111|p|q|q|Add/Change a password...|1|00|0||00|83878c91171338902e0fe0fb97a8c47a|1|-
enter|enter=U|zarva|7694f4a66316e53c8cdd9d9954bd611d|0|-
ekezetes|kezdet|Család||0|0
ekezetes|nyit|nyitva|set|Password Entry|Please enter a password to use for this collection|011||||Add/Change a password...|0|00|0||00||0|-
ekezetes|U=árvíztűrő|nyitva|set|Password Entry|Please enter a password to use for this collection|011||árvíztűrő||Add/Change a password...|0|00|0||00||0|-
ekezetes|E=árvíztűrő|nyitva|set|Password Entry|Please enter a password to use for this collection|011||árvíztűrő|árvíztűrő|Add/Change a password...|1|00|0||00||0|-
ekezetes|kuld|zarva|4e84e9c8d11619d7472bc7037f375752|1|-
ekezetes|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|4e84e9c8d11619d7472bc7037f375752|1|-
ekezetes|J=arvizturo|nyitva|manage|Password Entry|Please enter a password to open this collection|100|arvizturo|||Open|1|11|0||00|4e84e9c8d11619d7472bc7037f375752|1|-
ekezetes|kuld|nyitva|manage|Password Entry|Please enter a password to open this collection|100|arvizturo|||Open|1|11|0|Please provide a valid password|00|4e84e9c8d11619d7472bc7037f375752|1|-
ekezetes|J=árvíztűrő|nyitva|manage|Password Entry|Please enter a password to open this collection|100|árvíztűrő|||Open|1|11|0|Please provide a valid password|00|4e84e9c8d11619d7472bc7037f375752|1|-
ekezetes|kuld|zarva|4e84e9c8d11619d7472bc7037f375752|0|-
serult_lenyomat|kezdet|Család|nem-lenyomat|0|0
serult_lenyomat|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|nem-lenyomat|1|-
serult_lenyomat|J=x|nyitva|manage|Password Entry|Please enter a password to open this collection|100|x|||Open|1|11|0||00|nem-lenyomat|1|-
serult_lenyomat|kuld|nyitva|manage|Password Entry|Please enter a password to open this collection|100|x|||Open|1|11|0|Please provide a valid password|00|nem-lenyomat|1|-
serult_lenyomat|J=x|nyitva|manage|Password Entry|Please enter a password to open this collection|100|x|||Open|1|11|0|Please provide a valid password|00|nem-lenyomat|1|-
serult_lenyomat|csere|nyitva|manage|Password Entry|Please enter a password to open this collection|100|x|||Open|1|11|0|Please provide a valid password|00|nem-lenyomat|1|-
serult_lenyomat|J=x|nyitva|manage|Password Entry|Please enter a password to open this collection|100|x|||Open|1|11|0|Please provide a valid password|00|nem-lenyomat|1|-
serult_lenyomat|torol|nyitva|manage|Password Entry|Please enter a password to open this collection|100|x|||Open|1|11|0|Please provide a valid password|00|nem-lenyomat|1|-
rejtett_beallitas|kezdet|rejtett||0|1
rejtett_beallitas|nyit|nyitva|set|Password Entry|Please enter a password to use for this collection|011||||Add/Change a password...|0|00|0||10||0|1:1
rejtett_beallitas|U=titok|nyitva|set|Password Entry|Please enter a password to use for this collection|011||titok||Add/Change a password...|0|00|0||10||0|1:1
rejtett_beallitas|E=titok|nyitva|set|Password Entry|Please enter a password to use for this collection|011||titok|titok|Add/Change a password...|1|00|0||10||0|1:1
rejtett_beallitas|kuld|zarva|201016e8206a5f42aa527090511504d5|1|0:0
rejtett_beallitas|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|201016e8206a5f42aa527090511504d5|1|0:0
rejtett_beallitas|J=rossz|nyitva|manage|Password Entry|Please enter a password to open this collection|100|rossz|||Open|1|11|0||00|201016e8206a5f42aa527090511504d5|1|0:0
rejtett_beallitas|kuld|nyitva|manage|Password Entry|Please enter a password to open this collection|100|rossz|||Open|1|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|1|0:0
rejtett_beallitas|J=titok|nyitva|manage|Password Entry|Please enter a password to open this collection|100|titok|||Open|1|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|1|0:0
rejtett_beallitas|kuld|zarva|201016e8206a5f42aa527090511504d5|0|1:1
rejtett_erosebb|kezdet|rejtett||0|0
rejtett_erosebb|nyit|nyitva|set|Password Entry|Please enter a password to use for this collection|011||||Add/Change a password...|0|00|0||10||0|0:0
rejtett_erosebb|U=titok|nyitva|set|Password Entry|Please enter a password to use for this collection|011||titok||Add/Change a password...|0|00|0||10||0|0:0
rejtett_erosebb|E=titok|nyitva|set|Password Entry|Please enter a password to use for this collection|011||titok|titok|Add/Change a password...|1|00|0||10||0|0:0
rejtett_erosebb|M=1|nyitva|set|Password Entry|Please enter a password to use for this collection|011||titok|titok|Add/Change a password...|1|00|0||11||0|0:0
rejtett_erosebb|kuld|zarva|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|0:0
rejtett_erosebb|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|0:0
rejtett_erosebb|J=rossz|nyitva|manage|Password Entry|Please enter a password to open this collection|100|rossz|||Open|1|11|0||00|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|0:0
rejtett_erosebb|kuld|nyitva|manage|Password Entry|Please enter a password to open this collection|100|rossz|||Open|1|11|0|Please provide a valid password|00|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|0:0
rejtett_erosebb|J=titok|nyitva|manage|Password Entry|Please enter a password to open this collection|100|titok|||Open|1|11|0|Please provide a valid password|00|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|0:0
rejtett_erosebb|kuld|zarva|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|0|1:1
rejtett_csere|kezdet|rejtett|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|0|1
rejtett_csere|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|0:1
rejtett_csere|J=titok|nyitva|manage|Password Entry|Please enter a password to open this collection|100|titok|||Open|1|11|0||00|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|0:1
rejtett_csere|csere|nyitva|change|Password Entry|Please enter a password to use for this collection|111|titok|||Add/Change a password...|0|00|0||10|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|0:1
rejtett_csere|U=uj|nyitva|change|Password Entry|Please enter a password to use for this collection|111|titok|uj||Add/Change a password...|0|00|0||10|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|0:1
rejtett_csere|E=uj|nyitva|change|Password Entry|Please enter a password to use for this collection|111|titok|uj|uj|Add/Change a password...|1|00|0||10|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|0:1
rejtett_csere|M=1|nyitva|change|Password Entry|Please enter a password to use for this collection|111|titok|uj|uj|Add/Change a password...|1|00|0||11|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|0:1
rejtett_csere|kuld|zarva|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$1CF4RTuHIrc00dP5Nn+0J8HrKzvgKQ6CgQRzkxrIkTk=|1|0:0
rejtett_csere|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$1CF4RTuHIrc00dP5Nn+0J8HrKzvgKQ6CgQRzkxrIkTk=|1|0:0
rejtett_csere|J=uj|nyitva|manage|Password Entry|Please enter a password to open this collection|100|uj|||Open|1|11|0||00|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$1CF4RTuHIrc00dP5Nn+0J8HrKzvgKQ6CgQRzkxrIkTk=|1|0:0
rejtett_csere|csere|nyitva|change|Password Entry|Please enter a password to use for this collection|111|uj|||Add/Change a password...|0|00|0||10|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$1CF4RTuHIrc00dP5Nn+0J8HrKzvgKQ6CgQRzkxrIkTk=|1|0:0
rejtett_csere|U=uj2|nyitva|change|Password Entry|Please enter a password to use for this collection|111|uj|uj2||Add/Change a password...|0|00|0||10|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$1CF4RTuHIrc00dP5Nn+0J8HrKzvgKQ6CgQRzkxrIkTk=|1|0:0
rejtett_csere|E=uj2|nyitva|change|Password Entry|Please enter a password to use for this collection|111|uj|uj2|uj2|Add/Change a password...|1|00|0||10|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$1CF4RTuHIrc00dP5Nn+0J8HrKzvgKQ6CgQRzkxrIkTk=|1|0:0
rejtett_csere|kuld|zarva|5251dab3bd650557bc463f64a5513248|1|0:0
rejtett_csere|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|5251dab3bd650557bc463f64a5513248|1|0:0
rejtett_pipa|kezdet|rejtett||0|0
rejtett_pipa|nyit|nyitva|set|Password Entry|Please enter a password to use for this collection|011||||Add/Change a password...|0|00|0||10||0|0:0
rejtett_pipa|M=1|nyitva|set|Password Entry|Please enter a password to use for this collection|011||||Add/Change a password...|0|00|0||11||0|0:0
rejtett_pipa|megse|zarva||0|0:0
rejtett_pipa|nyit|nyitva|set|Password Entry|Please enter a password to use for this collection|011||||Add/Change a password...|0|00|0||10||0|0:0
rejtett_pipa|M=1|nyitva|set|Password Entry|Please enter a password to use for this collection|011||||Add/Change a password...|0|00|0||11||0|0:0
rejtett_pipa|M=0|nyitva|set|Password Entry|Please enter a password to use for this collection|011||||Add/Change a password...|0|00|0||10||0|0:0
rejtett_pipa|U=a|nyitva|set|Password Entry|Please enter a password to use for this collection|011||a||Add/Change a password...|0|00|0||10||0|0:0
rejtett_pipa|E=a|nyitva|set|Password Entry|Please enter a password to use for this collection|011||a|a|Add/Change a password...|1|00|0||10||0|0:0
rejtett_pipa|kuld|zarva|0cc175b9c0f1b6a831c399e269772661|1|0:0
rejtett_eltavolitas|kezdet|rejtett|201016e8206a5f42aa527090511504d5|0|1
rejtett_eltavolitas|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|201016e8206a5f42aa527090511504d5|1|0:1
rejtett_eltavolitas|torol|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|1|0:1
rejtett_eltavolitas|J=x|nyitva|manage|Password Entry|Please enter a password to open this collection|100|x|||Open|1|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|1|0:1
rejtett_eltavolitas|torol|nyitva|manage|Password Entry|Please enter a password to open this collection|100|x|||Open|1|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|1|0:1
rejtett_eltavolitas|J=titok|nyitva|manage|Password Entry|Please enter a password to open this collection|100|titok|||Open|1|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|1|0:1
rejtett_eltavolitas|torol|zarva||0|0:0
rejtett_eltavolitas|nyit|nyitva|set|Password Entry|Please enter a password to use for this collection|011||||Add/Change a password...|0|00|0||10||0|0:0
rejtett_picasa|kezdet|rejtett|201016e8206a5f42aa527090511504d5|0|0
rejtett_picasa|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|201016e8206a5f42aa527090511504d5|1|0:0
rejtett_picasa|J=titok|nyitva|manage|Password Entry|Please enter a password to open this collection|100|titok|||Open|1|11|0||00|201016e8206a5f42aa527090511504d5|1|0:0
rejtett_picasa|kuld|zarva|201016e8206a5f42aa527090511504d5|0|1:1
rejtett_eltavolitas_erosebb|kezdet|rejtett|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|0|0
rejtett_eltavolitas_erosebb|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|0:0
rejtett_eltavolitas_erosebb|J=titok|nyitva|manage|Password Entry|Please enter a password to open this collection|100|titok|||Open|1|11|0||00|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|0:0
rejtett_eltavolitas_erosebb|torol|zarva||0|0:0
"###;

pub const PICASAPY_ELTERO_JELENETEK: &str = r###"feloldott_csere|kezdet|Család|201016e8206a5f42aa527090511504d5|1|0
feloldott_csere|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|201016e8206a5f42aa527090511504d5|0|-
feloldott_csere|csere|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|201016e8206a5f42aa527090511504d5|0|-
feloldott_csere|J=x|nyitva|manage|Password Entry|Please enter a password to open this collection|100|x|||Open|1|11|0||00|201016e8206a5f42aa527090511504d5|0|-
feloldott_csere|csere|nyitva|manage|Password Entry|Please enter a password to open this collection|100|x|||Open|1|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|0|-
feloldott_eltavolitas|kezdet|Család|201016e8206a5f42aa527090511504d5|1|0
feloldott_eltavolitas|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|201016e8206a5f42aa527090511504d5|0|-
feloldott_eltavolitas|torol|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|0|-
feloldott_rejtett|kezdet|rejtett|201016e8206a5f42aa527090511504d5|1|1
feloldott_rejtett|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|201016e8206a5f42aa527090511504d5|0|1:1
feloldott_rejtett|csere|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|201016e8206a5f42aa527090511504d5|0|1:1
feloldott_rejtett|torol|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|0|1:1
valtozatlan_jelszo|kezdet|Család|201016e8206a5f42aa527090511504d5|0|0
valtozatlan_jelszo|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|201016e8206a5f42aa527090511504d5|1|-
valtozatlan_jelszo|J=titok|nyitva|manage|Password Entry|Please enter a password to open this collection|100|titok|||Open|1|11|0||00|201016e8206a5f42aa527090511504d5|1|-
valtozatlan_jelszo|csere|nyitva|change|Password Entry|Please enter a password to use for this collection|111|titok|||Add/Change a password...|0|00|0||00|201016e8206a5f42aa527090511504d5|1|-
valtozatlan_jelszo|U=titok|nyitva|change|Password Entry|Please enter a password to use for this collection|111|titok|titok||Add/Change a password...|0|00|0||00|201016e8206a5f42aa527090511504d5|1|-
valtozatlan_jelszo|E=titok|nyitva|change|Password Entry|Please enter a password to use for this collection|111|titok|titok|titok|Add/Change a password...|1|00|0||00|201016e8206a5f42aa527090511504d5|1|-
valtozatlan_jelszo|kuld|nyitva|change|Password Entry|Please enter a password to use for this collection|111|titok|titok|titok|Add/Change a password...|1|00|0|Please provide a valid password|00|201016e8206a5f42aa527090511504d5|1|-
valtozatlan_rejtett|kezdet|rejtett|201016e8206a5f42aa527090511504d5|0|0
valtozatlan_rejtett|nyit|nyitva|manage|Password Entry|Please enter a password to open this collection|100||||Open|0|11|0||00|201016e8206a5f42aa527090511504d5|1|0:0
valtozatlan_rejtett|J=titok|nyitva|manage|Password Entry|Please enter a password to open this collection|100|titok|||Open|1|11|0||00|201016e8206a5f42aa527090511504d5|1|0:0
valtozatlan_rejtett|csere|nyitva|change|Password Entry|Please enter a password to use for this collection|111|titok|||Add/Change a password...|0|00|0||10|201016e8206a5f42aa527090511504d5|1|0:0
valtozatlan_rejtett|U=titok|nyitva|change|Password Entry|Please enter a password to use for this collection|111|titok|titok||Add/Change a password...|0|00|0||10|201016e8206a5f42aa527090511504d5|1|0:0
valtozatlan_rejtett|E=titok|nyitva|change|Password Entry|Please enter a password to use for this collection|111|titok|titok|titok|Add/Change a password...|1|00|0||10|201016e8206a5f42aa527090511504d5|1|0:0
valtozatlan_rejtett|kuld|zarva|201016e8206a5f42aa527090511504d5|1|0:0
ures_uj|kezdet|Család||0|0
ures_uj|nyit|nyitva|set|Password Entry|Please enter a password to use for this collection|011||||Add/Change a password...|0|00|0||00||0|-
ures_uj|kuld|nyitva|set|Password Entry|Please enter a password to use for this collection|011||||Add/Change a password...|0|00|0||00||0|-
"###;

pub const PICASAPY_KAPCSOLO: &str = r###"0|0|0|0|0|1|1
0|0|1|1|0|0|0
0|1|0|0|0|1|1
0|1|1|1|0|0|0
1|0|0|0|1|0|0
1|0|1|0|1|0|1
1|1|0|0|0|1|1
1|1|1|1|0|0|0
"###;

pub const PICASAPY_FORDITASOK: &str = r###"CollectionPasswordDialog|Password Entry|Jelszó megadása
CollectionPasswordDialog|Please enter a password to use for this collection|Adja meg a gyűjteményhez használt jelszót
CollectionPasswordDialog|Please enter a password to open this collection|Adja meg a gyűjtemény megnyitásához szükséges jelszót
CollectionPasswordDialog|Please verify your password|Ellenőrizze a jelszavát
CollectionPasswordDialog|The passwords did not match.|A jelszavak nem egyeztek.
CollectionPasswordDialog|&Add/Change a password...|&Jelszó megadása/módosítása...
CollectionPasswordDialog|Remove the password|A jelszó törlése
CollectionPasswordDialog|Open|Megnyitás
ConfirmDialog|Cancel|Mégse
CollectionPasswordDialog|Stronger protection (Picasa cannot open it)|Erősebb védelem (a Picasa nem nyitja meg)
HiddenPasswordDialog|This only hides the folders inside PicasaPy. The files stay on the disk and can be opened with any file manager.|Ez csak a PicasaPy-n belül rejti el a mappákat. A fájlok a lemezen maradnak, és bármelyik fájlkezelővel megnyithatók.
"###;
