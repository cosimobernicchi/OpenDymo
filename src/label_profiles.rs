//! Independent stock facts from the reviewed LabelWriter Duo PPD (points, 72/in).
//! No vendor templates or runtime dependency on the macOS installation.
#[derive(Debug)]
pub struct LabelProfile {
    pub id: &'static str,
    pub name: &'static str,
    pub codes: &'static str,
    pub nominal_mm: [f32; 2], // landscape length, transverse width
    pub paper_pt: [f32; 2],   // PPD transverse, feed
    pub page_pt: [u32; 2],
    pub area_pt: [f32; 4], // PPD left, bottom, right, top
    pub page_size: &'static str,
}
pub const PROFILES: &[LabelProfile] = &[
    LabelProfile {
        id: "99012",
        name: "Indirizzo grande",
        codes: "99012 / S0722400 / 99013 / S0722410 / 30321",
        nominal_mm: [89., 36.],
        paper_pt: [101.28, 251.04],
        page_pt: [102, 252],
        area_pt: [4.32, 4.32, 98.40, 234.96],
        page_size: "w102h252.1",
    },
    LabelProfile {
        id: "99010",
        name: "Indirizzo standard",
        codes: "99010 / S0722370 / 99011 / S0722380 / 30252",
        nominal_mm: [89., 28.],
        paper_pt: [78.96, 252.],
        page_pt: [79, 252],
        area_pt: [4.32, 4.32, 76.08, 235.44],
        page_size: "w79h252.2",
    },
    LabelProfile {
        id: "11352",
        name: "Indirizzo mittente",
        codes: "11352 / S0722520",
        nominal_mm: [54., 25.],
        paper_pt: [72., 153.12],
        page_pt: [72, 154],
        area_pt: [4.08, 4.32, 69.12, 146.64],
        page_size: "w72h154",
    },
    LabelProfile {
        id: "30330",
        name: "Mittente piccolo",
        codes: "30330",
        nominal_mm: [51., 19.],
        paper_pt: [54., 144.],
        page_pt: [54, 144],
        area_pt: [4.08, 4.32, 51.12, 127.68],
        page_size: "w54h144.1",
    },
    LabelProfile {
        id: "99014",
        name: "Spedizione",
        codes: "99014 / S0722430",
        nominal_mm: [101., 54.],
        paper_pt: [153.12, 285.84],
        page_pt: [154, 286],
        area_pt: [4.32, 4.32, 150.24, 270.48],
        page_size: "w154h286.2",
    },
    LabelProfile {
        id: "11354",
        name: "Multiuso",
        codes: "11354 / S0722540",
        nominal_mm: [32., 57.],
        paper_pt: [162., 90.],
        page_pt: [162, 90],
        area_pt: [2.88, 4.32, 159.12, 85.68],
        page_size: "w162h90",
    },
];
pub fn find(code: &str) -> Option<&'static LabelProfile> {
    PROFILES
        .iter()
        .find(|p| p.codes.split(" / ").any(|alias| alias == code))
}
impl LabelProfile {
    pub fn dimensions_mm(&self) -> [f32; 2] {
        [self.paper_pt[1] * 25.4 / 72., self.paper_pt[0] * 25.4 / 72.]
    }
    pub fn area_mm(&self) -> [f32; 4] {
        let [left, bottom, right, top] = self.area_pt;
        [
            bottom * 25.4 / 72.,
            left * 25.4 / 72.,
            (top - bottom) * 25.4 / 72.,
            (right - left) * 25.4 / 72.,
        ]
    }
    pub fn title(&self) -> String {
        format!(
            "{} — {} — {} × {} mm",
            crate::i18n::text(self.name),
            self.id,
            self.nominal_mm[1],
            self.nominal_mm[0]
        )
    }
}
