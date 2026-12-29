#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenEffects {
    pub enabled: bool,
    pub glow_intensity: f32,
    pub glow_radius_pixels: f32,
    pub saturation: f32,
    pub vignette: f32,
}

impl Default for ScreenEffects {
    fn default() -> Self {
        Self {
            enabled: false,
            glow_intensity: 0.0,
            glow_radius_pixels: 3.0,
            saturation: 1.0,
            vignette: 0.0,
        }
    }
}

impl ScreenEffects {
    pub fn sanitized(self) -> Self {
        fn finite(value: f32, fallback: f32) -> f32 {
            if value.is_finite() { value } else { fallback }
        }
        Self {
            enabled: self.enabled,
            glow_intensity: finite(self.glow_intensity, 0.0).clamp(0.0, 1.0),
            glow_radius_pixels: finite(self.glow_radius_pixels, 3.0).clamp(0.0, 16.0),
            saturation: finite(self.saturation, 1.0).clamp(0.0, 2.0),
            vignette: finite(self.vignette, 0.0).clamp(0.0, 1.0),
        }
    }

    pub fn is_active(self) -> bool {
        let effects = self.sanitized();
        effects.enabled
            && (effects.glow_intensity > 0.0
                || effects.vignette > 0.0
                || (effects.saturation - 1.0).abs() > f32::EPSILON)
    }

    pub fn reduced(self) -> Self {
        let mut effects = self.sanitized();
        effects.glow_intensity *= 0.25;
        effects.glow_radius_pixels = effects.glow_radius_pixels.min(3.0);
        effects
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_and_neutral_effects_use_the_direct_render_path() {
        assert!(!ScreenEffects::default().is_active());
        assert!(
            !ScreenEffects {
                enabled: false,
                glow_intensity: 0.35,
                ..ScreenEffects::default()
            }
            .is_active()
        );
        assert!(
            ScreenEffects {
                enabled: true,
                glow_intensity: 0.35,
                vignette: 0.1,
                ..ScreenEffects::default()
            }
            .is_active()
        );
    }

    #[test]
    fn runtime_parameters_are_finite_and_bounded() {
        let effects = ScreenEffects {
            enabled: true,
            glow_intensity: f32::NAN,
            glow_radius_pixels: 1000.0,
            saturation: f32::INFINITY,
            vignette: -2.0,
        }
        .sanitized();
        assert_eq!(effects.glow_intensity, 0.0);
        assert_eq!(effects.glow_radius_pixels, 16.0);
        assert_eq!(effects.saturation, 1.0);
        assert_eq!(effects.vignette, 0.0);
    }

    #[test]
    fn reduced_effects_limit_glow_without_disabling_color_filters() {
        let effects = ScreenEffects {
            enabled: true,
            glow_intensity: 0.8,
            glow_radius_pixels: 12.0,
            saturation: 1.2,
            vignette: 0.4,
        }
        .reduced();
        assert_eq!(effects.glow_intensity, 0.2);
        assert_eq!(effects.glow_radius_pixels, 3.0);
        assert_eq!(effects.saturation, 1.2);
        assert_eq!(effects.vignette, 0.4);
    }
}
