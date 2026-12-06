use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Portrait {
    pub unify: bool,
    pub light: u8,
    pub tint: i8,
    pub clean_color: u8,
    pub smooth: u8,
    pub pores: u8,
    pub blemish: bool,
    pub folds: u8,
    pub neck_lines: u8,
    pub contour: u8,
    pub temples: u8,
    pub cheeks: u8,
    pub jaw: u8,
}

impl Default for Portrait {
    fn default() -> Self {
        Self {
            unify: false,
            light: 0,
            tint: 0,
            clean_color: 0,
            smooth: 0,
            pores: 95,
            blemish: false,
            folds: 0,
            neck_lines: 0,
            contour: 0,
            temples: 0,
            cheeks: 0,
            jaw: 0,
        }
    }
}

impl Portrait {
    pub fn active(self) -> bool {
        Self { pores: 95, ..self } != Self::default()
    }
    pub fn valid(self) -> bool {
        (-50..=50).contains(&self.tint)
            && [self.light, self.clean_color, self.smooth, self.pores, self.folds, self.neck_lines, self.contour, self.temples, self.cheeks, self.jaw]
                .into_iter()
                .all(|v| v <= 100)
    }
}

#[derive(Default, Clone, Deserialize)]
pub struct PortraitReport {
    pub faces: usize,
    pub delta_before: Option<f32>,
    pub delta_after: Option<f32>,
}
