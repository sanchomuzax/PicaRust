const PICASAPY_225_ORACLE: &str = r###"relative_path|kind|size|mtime_ns|star|hidden|caption_ini|keywords_ini|rotate_steps|flip_flags|filters|taken_at|orientation|width|height|geotag_ini|exif_lat|exif_lon
album-a/dated.jpg|photo|228|1700000000000000000|1|1|Oracle caption|alpha, beta|1|3|sepia/soften|2024-05-06T07:08:09|6|3|2|43.25,-79.50|-41.4|-72.5
album-a/dated.png|photo|274|1700000001000000000|0|0|NULL|NULL|0|0|NULL|2024-05-06T07:08:09|6|3|2|NULL|-41.4|-72.5
album-a/plain.png|photo|78|1700000002000000000|0|0|NULL|NULL|0|0|NULL|NULL|1|3|2|NULL|NULL|NULL
album-b/dated.jpg|photo|228|1700000003000000000|0|0|NULL|NULL|0|0|NULL|2024-05-06T07:08:09|6|3|2|NULL|-41.4|-72.5
album-broken/broken.jpg|photo|633|1700000004000000000|0|0|NULL|NULL|0|0|NULL|NULL|1|3|2|NULL|NULL|NULL
"###;

const PICASAPY_225_KIEGESZITO_ORACLE: &str = r###"relative_path|kind|size|mtime_ns|star|hidden|caption_ini|keywords_ini|rotate_steps|flip_flags|filters|taken_at|orientation|width|height|geotag_ini|exif_lat|exif_lon
album-both/both.jpg|photo|633|1700000022000000000|1|0|Dot file|NULL|0|0|NULL|NULL|1|3|2|NULL|NULL|NULL
album-dot-directory/fallback.jpg|photo|633|1700000023000000000|1|0|Directory fallback|NULL|0|0|NULL|NULL|1|3|2|NULL|NULL|NULL
album-extra/after-idat.png|photo|274|1700000012000000000|0|0|NULL|NULL|0|0|NULL|2024-05-06T07:08:09|6|3|2|NULL|-41.4|-72.5
album-extra/changed.jpg|photo|228|1700000016000000000|0|0|NULL|NULL|0|0|NULL|2024-05-06T07:08:09|6|3|2|NULL|-41.4|-72.5
album-extra/clip.mp4|video|228|1700000015000000000|0|0|NULL|NULL|0|0|NULL|NULL|1|NULL|NULL|NULL|NULL|NULL
album-extra/jpeg-garbage.jpg|photo|229|1700000021000000000|0|0|NULL|NULL|0|0|NULL|2024-05-06T07:08:09|6|3|2|NULL|-41.4|-72.5
album-extra/large-many-after-idat.png|photo|17231385|1700000020000000000|0|0|NULL|NULL|0|0|NULL|2024-05-06T07:08:09|6|4096|1400|NULL|-41.4|-72.5
album-extra/large-single-before-idat.png|photo|17206185|1700000019000000000|0|0|NULL|NULL|0|0|NULL|2024-05-06T07:08:09|6|4096|1400|NULL|-41.4|-72.5
album-extra/north-east.jpg|photo|228|1700000010000000000|1|0|Mixed case section|NULL|0|0|NULL|2024-05-06T07:08:09|6|3|2|NULL|51.5|0.11666666666666667
album-extra/photo.nef|raw|228|1700000014000000000|0|0|NULL|NULL|0|0|NULL|NULL|1|NULL|NULL|NULL|NULL|NULL
album-extra/sof-less-gps.jpg|photo|215|1700000013000000000|0|0|NULL|NULL|0|0|NULL|NULL|1|NULL|NULL|NULL|NULL|NULL
album-extra/two-dates.jpg|photo|260|1700000011000000000|0|0|NULL|NULL|0|0|NULL|2022-03-04T05:06:07|6|3|2|NULL|-41.4|-72.5
album-legacy/legacy.jpg|photo|633|1700000017000000000|1|0|Legacy file|NULL|0|0|NULL|NULL|1|3|2|NULL|NULL|NULL
"###;

const PICASAPY_225_INCREMENTAL_ORACLE: &str = r###"album-extra/changed.jpg|photo|228|1700000018000000000|0|0|NULL|NULL|0|0|NULL|2025-05-06T07:08:09|6|3|2|NULL|-41.4|-72.5
"###;
