use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Glow {
    pub color: [u8; 3],
    pub radius: u16,
    pub softness: u8,
    pub opacity: u8,
    pub follow_ms: u16,
}

impl Default for Glow {
    fn default() -> Self {
        Self {
            color: [195, 222, 255],
            radius: 88,
            softness: 100,
            opacity: 38,
            follow_ms: 0,
        }
    }
}

impl Glow {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=512).contains(&self.radius),
            "Glow radius must be 1–512 pixels."
        );
        ensure!(
            self.softness <= 100 && self.opacity <= 100,
            "Glow percentages must be 0–100."
        );
        ensure!(
            self.follow_ms <= 1000,
            "Glow follow delay must be 0–1000 ms."
        );
        Ok(())
    }

    pub fn alpha(&self, distance: f32) -> u8 {
        if distance >= 1.0 {
            return 0;
        }
        let feather = f32::from(self.softness) / 100.0;
        let edge = if feather == 0.0 {
            1.0
        } else {
            ((1.0 - distance) / feather).clamp(0.0, 1.0)
        };
        (2.55 * f32::from(self.opacity) * edge * edge * (3.0 - 2.0 * edge)).round() as u8
    }

    pub fn follow(&self, old: [f32; 2], target: [f32; 2], seconds: f32) -> [f32; 2] {
        if self.follow_ms == 0 {
            return target;
        }
        let step = 1.0 - (-seconds * 1000.0 / f32::from(self.follow_ms)).exp();
        std::array::from_fn(|i| old[i] + (target[i] - old[i]) * step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Photo, Theme};

    #[test]
    fn opt_in_and_saved_parameters_survive_library_upgrade() {
        let mut theme = Theme::preset(Photo::Canopy);
        assert!(!theme.mouse_glow);
        let mut old = serde_json::to_value(&theme).unwrap();
        old.as_object_mut().unwrap().remove("glow");
        old.as_object_mut().unwrap().remove("mouse_glow");
        assert_eq!(serde_json::from_value::<Theme>(old).unwrap(), theme);
        theme.mouse_glow = true;
        theme.glow = Glow {
            color: [255, 45, 16],
            radius: 167,
            softness: 67,
            opacity: 23,
            follow_ms: 80,
        };
        assert_eq!(
            serde_json::from_slice::<Theme>(&serde_json::to_vec(&theme).unwrap()).unwrap(),
            theme
        );
    }

    #[test]
    fn custom_edges_and_movement() {
        let mut g = Glow {
            opacity: 100,
            ..Default::default()
        };
        assert_eq!((g.alpha(0.0), g.alpha(0.5), g.alpha(1.0)), (255, 128, 0));
        g.softness = 0;
        assert_eq!(g.alpha(0.99), 255);
        g.opacity = 0;
        assert_eq!(g.alpha(0.0), 0);
        assert_eq!(g.follow([0.0; 2], [100.0; 2], 0.016), [100.0; 2]);
        g.follow_ms = 100;
        let moved = g.follow([0.0; 2], [100.0; 2], 0.1);
        assert!((moved[0] - 63.2).abs() < 0.1);
    }
}
