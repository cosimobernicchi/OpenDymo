//! Model capabilities independent of the GUI and the transport.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrinterModel {
    #[default]
    Duo,
    Pnp,
}
impl PrinterModel {
    pub fn is_duo(&self) -> bool {
        *self == Self::Duo
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Duo => "LabelWriter 450 Duo",
            Self::Pnp => "LabelManager PnP",
        }
    }
    pub fn tape_widths(self) -> &'static [f32] {
        match self {
            Self::Duo => &[6., 9., 12., 19., 24.],
            Self::Pnp => &[6., 9., 12.],
        }
    }
    pub fn print_height_mm(self, width: f32) -> f32 {
        let dots = match (self, width as u32) {
            (Self::Pnp, 6) => 30,
            (Self::Pnp, 9) => 50,
            (Self::Pnp, 12) => 58,
            (Self::Duo, 6) => 36,
            (Self::Duo, 9) => 50,
            (Self::Duo, 12) => 64,
            (Self::Duo, 19) => 100,
            (Self::Duo, 24) => 128,
            _ => 0,
        };
        dots as f32 * 25.4 / 180.
    }
    pub fn auto_cut(self) -> bool {
        self == Self::Duo
    }
}
