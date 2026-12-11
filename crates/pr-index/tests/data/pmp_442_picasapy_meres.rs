// Generált fájl: a PicasaPy futtatott kimenete a #442 regressziós mintáiról.
pub const PICASAPY_ARC_SEMA: &[&str] = &[
    "face|id|INTEGER|0|-|1",
    "face|photo_id|INTEGER|1|-|0",
    "face|rect_left|REAL|1|-|0",
    "face|rect_top|REAL|1|-|0",
    "face|rect_right|REAL|1|-|0",
    "face|rect_bottom|REAL|1|-|0",
    "face|det_conf|REAL|1|-|0",
    "face|right_eye_x|REAL|1|-|0",
    "face|right_eye_y|REAL|1|-|0",
    "face|left_eye_x|REAL|1|-|0",
    "face|left_eye_y|REAL|1|-|0",
    "face|nose_x|REAL|1|-|0",
    "face|nose_y|REAL|1|-|0",
    "face|mouth_right_x|REAL|1|-|0",
    "face|mouth_right_y|REAL|1|-|0",
    "face|mouth_left_x|REAL|1|-|0",
    "face|mouth_left_y|REAL|1|-|0",
    "face|state|TEXT|1|'unnamed'|0",
    "face|embedding|BLOB|0|-|0",
    "face|group_id|INTEGER|0|-|0",
    "face|person_name|TEXT|0|-|0",
    "face|suggested_name|TEXT|0|-|0",
    "face|source|TEXT|1|'detector'|0",
    "face|fk|group_id|face_group|id|NO ACTION",
    "face|fk|photo_id|kepek|id|CASCADE",
    "face|index|idx_face_group|group_id",
    "face|index|idx_face_person|person_name",
    "face|index|idx_face_photo|photo_id",
    "face|index|idx_face_source_photo|source,photo_id",
    "face|index|idx_face_state|state",
    "face_group|id|INTEGER|0|-|1",
    "face_group|centroid|BLOB|1|-|0",
    "face_group|face_count|INTEGER|1|0|0",
];
pub const PICASAPY_ELSO_DB: usize = 5;
pub const PICASAPY_ELSO_SOROK: &[&str] = &[
    "a.jpg|25.9|37.5|100.0|150.0|0.9|55.0|unnamed|detector|-|-|-|-",
    "a.jpg|201.5|150.0|225.0|168.75|0.9|55.0|unnamed|detector|-|-|-|-",
    "a.jpg|0.006103515625|59.99908447265625|133.331298828125|179.99725341796875|0.0|0.0|unnamed|picasa|-|-|-|-",
    "a.jpg|200.0|150.0|225.0|168.75|0.0|0.0|unnamed|picasa|-|-|-|-",
    "b.jpg|75.0|25.0|150.0|75.0|0.0|0.0|unnamed|picasa|-|-|-|-",
    "c.jpg|13.3331298828125|13.3331298828125|39.9993896484375|26.666259765625|0.0|0.0|unnamed|picasa|-|-|-|-",
    "c.jpg|13.3331298828125|13.3331298828125|39.9993896484375|26.666259765625|0.0|0.0|unnamed|picasa|-|-|-|-",
];
pub const PICASAPY_ISMETELT_DB: usize = 5;
pub const PICASAPY_ISMETELT_SOROK: &[&str] = &[
    "a.jpg|25.9|37.5|100.0|150.0|0.9|55.0|unnamed|detector|-|-|-|-",
    "a.jpg|201.5|150.0|225.0|168.75|0.9|55.0|unnamed|detector|-|-|-|-",
    "a.jpg|0.006103515625|59.99908447265625|133.331298828125|179.99725341796875|0.0|0.0|unnamed|picasa|-|-|-|-",
    "a.jpg|200.0|150.0|225.0|168.75|0.0|0.0|unnamed|picasa|-|-|-|-",
    "b.jpg|75.0|25.0|150.0|75.0|0.0|0.0|unnamed|picasa|-|-|-|-",
    "c.jpg|13.3331298828125|13.3331298828125|39.9993896484375|26.666259765625|0.0|0.0|unnamed|picasa|-|-|-|-",
    "c.jpg|13.3331298828125|13.3331298828125|39.9993896484375|26.666259765625|0.0|0.0|unnamed|picasa|-|-|-|-",
];
pub const PICASAPY_NEVESITETT_DB: usize = 0;
pub const PICASAPY_NEVESITETT_SOROK: &[&str] = &[
    "a.jpg|25.9|37.5|100.0|150.0|0.9|55.0|unnamed|detector|-|-|-|-",
    "a.jpg|201.5|150.0|225.0|168.75|0.9|55.0|unnamed|detector|-|-|-|-",
    "a.jpg|0.006103515625|59.99908447265625|133.331298828125|179.99725341796875|0.0|0.0|unnamed|picasa|-|-|-|-",
    "a.jpg|200.0|150.0|225.0|168.75|0.0|0.0|unnamed|picasa|-|-|-|-",
    "b.jpg|75.0|25.0|150.0|75.0|0.0|0.0|unnamed|picasa|-|-|-|-",
    "c.jpg|13.3331298828125|13.3331298828125|39.9993896484375|26.666259765625|0.0|0.0|unnamed|picasa|-|-|-|-",
    "c.jpg|13.3331298828125|13.3331298828125|39.9993896484375|26.666259765625|0.0|0.0|unnamed|picasa|-|-|-|-",
];
pub const PICASAPY_ATNEVEZETT_DB: usize = 1;
pub const PICASAPY_ATNEVEZETT_SOROK: &[&str] = &[
    "a.jpg|25.9|37.5|100.0|150.0|0.9|55.0|unnamed|detector|-|-|-|-",
    "a.jpg|201.5|150.0|225.0|168.75|0.9|55.0|unnamed|detector|-|-|-|-",
    "b.jpg|75.0|25.0|150.0|75.0|0.0|0.0|unnamed|picasa|-|-|-|-",
    "c.jpg|13.3331298828125|13.3331298828125|39.9993896484375|26.666259765625|0.0|0.0|unnamed|picasa|-|-|-|-",
    "c.jpg|13.3331298828125|13.3331298828125|39.9993896484375|26.666259765625|0.0|0.0|unnamed|picasa|-|-|-|-",
];
pub const PICASAPY_KETSZER_DB: usize = 4;
pub const PICASAPY_KETSZER_SOROK: &[&str] = &[
    "a.jpg|25.9|37.5|100.0|150.0|0.9|55.0|unnamed|detector|-|-|-|-",
    "a.jpg|201.5|150.0|225.0|168.75|0.9|55.0|unnamed|detector|-|-|-|-",
    "b.jpg|0.00457763671875|39.9993896484375|99.99847412109375|119.9981689453125|0.0|0.0|unnamed|picasa|-|-|-|-",
    "b.jpg|18.75|25.0|75.0|100.0|0.0|0.0|unnamed|picasa|-|-|-|-",
    "b.jpg|150.0|100.0|168.75|112.5|0.0|0.0|unnamed|picasa|-|-|-|-",
    "c.jpg|13.3331298828125|13.3331298828125|39.9993896484375|26.666259765625|0.0|0.0|unnamed|picasa|-|-|-|-",
    "c.jpg|13.3331298828125|13.3331298828125|39.9993896484375|26.666259765625|0.0|0.0|unnamed|picasa|-|-|-|-",
];
pub const PICASAPY_UJRAOLVASAS_SOROK: &[&str] = &[
    "a.jpg|25.9|37.5|100.0|150.0|0.9|55.0|unnamed|detector|-|-|-|-",
    "a.jpg|201.5|150.0|225.0|168.75|0.9|55.0|unnamed|detector|-|-|-|-",
    "a.jpg|0.006103515625|59.99908447265625|133.331298828125|179.99725341796875|0.0|0.0|unnamed|picasa|-|-|-|-",
    "a.jpg|200.0|150.0|225.0|168.75|0.0|0.0|unnamed|picasa|-|-|-|-",
    "b.jpg|75.0|25.0|150.0|75.0|0.0|0.0|unnamed|picasa|-|-|-|-",
    "c.jpg|13.3331298828125|13.3331298828125|39.9993896484375|26.666259765625|0.0|0.0|unnamed|picasa|-|-|-|-",
    "c.jpg|13.3331298828125|13.3331298828125|39.9993896484375|26.666259765625|0.0|0.0|unnamed|picasa|-|-|-|-",
];
pub const PICASAPY_MODOSULT_SOROK: &[&str] = &[
    "a.jpg|25.9|37.5|100.0|150.0|0.9|55.0|unnamed|detector|-|-|-|-",
    "a.jpg|201.5|150.0|225.0|168.75|0.9|55.0|unnamed|detector|-|-|-|-",
    "a.jpg|0.006103515625|59.99908447265625|133.331298828125|179.99725341796875|0.0|0.0|unnamed|picasa|-|-|-|-",
    "a.jpg|200.0|150.0|225.0|168.75|0.0|0.0|unnamed|picasa|-|-|-|-",
    "b.jpg|75.0|25.0|150.0|75.0|0.0|0.0|unnamed|picasa|-|-|-|-",
];
