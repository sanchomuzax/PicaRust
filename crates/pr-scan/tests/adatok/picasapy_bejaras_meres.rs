const PICASAPY_BEJARAS_CSOPORTOK: &[&str] = &[
    "bmp", "gif", "png", "tga", "tiff", "webp", "psd", "raw", "movies", "quicktime",
];
const PICASAPY_BEJARAS_MERES: &[(&str, &[&str], &str)] = &[
    (
        "alap",
        &[],
        ".|kep.jpg,klip.mp4\ncsak_bmp|kep.bmp\ncsak_raw|nyers.nef\ncsak_video/also|csak_mov.mov\ncsak_video|klip.mp4\nvegyes/also|csak_video.mp4\nvegyes|kikapcsolt.mp4,lathato.jpg",
    ),
    (
        "filmek",
        &["movies"],
        ".|kep.jpg\ncsak_bmp|kep.bmp\ncsak_raw|nyers.nef\ncsak_video/also|csak_mov.mov\ncsak_video|\nvegyes/also|\nvegyes|lathato.jpg",
    ),
    (
        "videok",
        &["movies", "quicktime"],
        ".|kep.jpg\ncsak_bmp|kep.bmp\ncsak_raw|nyers.nef\ncsak_video/also|\ncsak_video|\nvegyes/also|\nvegyes|lathato.jpg",
    ),
    (
        "raw",
        &["raw"],
        ".|kep.jpg,klip.mp4\ncsak_bmp|kep.bmp\ncsak_raw|\ncsak_video/also|csak_mov.mov\ncsak_video|klip.mp4\nvegyes/also|csak_video.mp4\nvegyes|kikapcsolt.mp4,lathato.jpg",
    ),
    (
        "bmp",
        &["bmp"],
        ".|kep.jpg,klip.mp4\ncsak_bmp|\ncsak_raw|nyers.nef\ncsak_video/also|csak_mov.mov\ncsak_video|klip.mp4\nvegyes/also|csak_video.mp4\nvegyes|kikapcsolt.mp4,lathato.jpg",
    ),
];
