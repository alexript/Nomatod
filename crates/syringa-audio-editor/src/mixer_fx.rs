//! Effects and mixer settings model shared by the FX/mixer panel and `LiveAudioCore`.

use serde::{Deserialize, Serialize};

use syringa_p::audio::{
    AudioBus, AudioEffects, DelayParameters, DistortionParameters, EffectKind, EffectSends,
    ReverbParameters,
};

pub const MIN_POLYPHONY_LIMIT: usize = 4;
pub const MAX_POLYPHONY_LIMIT: usize = 8;
pub const MAX_DELAY_FEEDBACK_SETTING: f32 = 0.85;
pub const MAX_DELAY_TIME_SECONDS: f32 = 1.5;
pub const MIN_DELAY_TIME_SECONDS: f32 = 0.005;
pub const MAX_DISTORTION_DRIVE: f32 = 32.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BusFxParams {
    pub delay: DelayParameters,
    pub reverb: ReverbParameters,
    pub distortion: DistortionParameters,
    pub sends: EffectSends,
    pub delay_bypass: bool,
    pub reverb_bypass: bool,
    pub distortion_bypass: bool,
}

impl Default for BusFxParams {
    fn default() -> Self {
        Self {
            delay: DelayParameters {
                time_seconds: 0.25,
                feedback: 0.3,
                mix: 0.35,
            },
            reverb: ReverbParameters {
                room_size: 0.5,
                damping: 0.3,
                mix: 0.35,
            },
            distortion: DistortionParameters {
                drive: 2.5,
                mix: 0.3,
            },
            sends: EffectSends {
                delay: 0.2,
                reverb: 0.25,
                distortion: 0.15,
            },
            delay_bypass: false,
            reverb_bypass: false,
            distortion_bypass: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FxMixerParam {
    FxBus,
    DelayTime,
    DelayFeedback,
    DelayMix,
    ReverbSize,
    ReverbDamping,
    ReverbMix,
    DistDrive,
    DistMix,
    BusDelaySend,
    BusReverbSend,
    BusDistortionSend,
    DelayBypass,
    ReverbBypass,
    DistBypass,
    MusicVolume,
    SfxVolume,
    MasterMute,
    PolyphonyLimit,
    MixerTrack,
    TrackMute,
    TrackSolo,
    StereoWidth,
    VoicePan,
    BusMixLevel,
    StealDemo,
    ReleaseStealDemo,
    SfxProtectDemo,
}

const FX_MIXER_ROWS: [FxMixerParam; 28] = [
    FxMixerParam::FxBus,
    FxMixerParam::DelayTime,
    FxMixerParam::DelayFeedback,
    FxMixerParam::DelayMix,
    FxMixerParam::ReverbSize,
    FxMixerParam::ReverbDamping,
    FxMixerParam::ReverbMix,
    FxMixerParam::DistDrive,
    FxMixerParam::DistMix,
    FxMixerParam::BusDelaySend,
    FxMixerParam::BusReverbSend,
    FxMixerParam::BusDistortionSend,
    FxMixerParam::DelayBypass,
    FxMixerParam::ReverbBypass,
    FxMixerParam::DistBypass,
    FxMixerParam::MusicVolume,
    FxMixerParam::SfxVolume,
    FxMixerParam::MasterMute,
    FxMixerParam::PolyphonyLimit,
    FxMixerParam::MixerTrack,
    FxMixerParam::TrackMute,
    FxMixerParam::TrackSolo,
    FxMixerParam::StereoWidth,
    FxMixerParam::VoicePan,
    FxMixerParam::BusMixLevel,
    FxMixerParam::StealDemo,
    FxMixerParam::ReleaseStealDemo,
    FxMixerParam::SfxProtectDemo,
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MixerFxSettings {
    pub fx_bus: AudioBus,
    pub music_fx: BusFxParams,
    pub sfx_fx: BusFxParams,
    pub music_volume: f32,
    pub sfx_volume: f32,
    pub muted: bool,
    pub polyphony_limit: usize,
    pub mixer_track_index: usize,
    pub stereo_width: f32,
    pub voice_pan: f32,
    pub bus_mix_level: f32,
}

impl Default for MixerFxSettings {
    fn default() -> Self {
        Self {
            fx_bus: AudioBus::Music,
            music_fx: BusFxParams::default(),
            sfx_fx: BusFxParams {
                sends: EffectSends {
                    delay: 0.1,
                    reverb: 0.15,
                    distortion: 0.05,
                },
                ..BusFxParams::default()
            },
            music_volume: 0.8,
            sfx_volume: 0.85,
            muted: false,
            polyphony_limit: 8,
            mixer_track_index: 0,
            stereo_width: 1.0,
            voice_pan: 0.0,
            bus_mix_level: 0.3,
        }
    }
}

impl MixerFxSettings {
    pub fn active_bus_params(&self) -> &BusFxParams {
        match self.fx_bus {
            AudioBus::Music => &self.music_fx,
            AudioBus::Sfx => &self.sfx_fx,
        }
    }

    pub fn active_bus_params_mut(&mut self) -> &mut BusFxParams {
        match self.fx_bus {
            AudioBus::Music => &mut self.music_fx,
            AudioBus::Sfx => &mut self.sfx_fx,
        }
    }

    pub fn bus_params(&self, bus: AudioBus) -> &BusFxParams {
        match bus {
            AudioBus::Music => &self.music_fx,
            AudioBus::Sfx => &self.sfx_fx,
        }
    }

    pub fn set_delay_feedback(&mut self, bus: AudioBus, feedback: f32) -> bool {
        let feedback = if feedback.is_finite() {
            feedback.clamp(0.0, MAX_DELAY_FEEDBACK_SETTING)
        } else {
            return false;
        };
        let slot = match bus {
            AudioBus::Music => &mut self.music_fx,
            AudioBus::Sfx => &mut self.sfx_fx,
        };
        if (slot.delay.feedback - feedback).abs() < 1e-6 {
            return false;
        }
        slot.delay.feedback = feedback;
        true
    }

    pub fn apply_to_audio_effects(&self, fx: &mut AudioEffects) {
        for bus in [AudioBus::Music, AudioBus::Sfx] {
            let params = self.bus_params(bus);
            fx.set_delay_parameters(bus, params.delay);
            fx.set_reverb_parameters(bus, params.reverb);
            fx.set_distortion_parameters(bus, params.distortion);
            fx.set_send(bus, EffectKind::Delay, params.sends.delay);
            fx.set_send(bus, EffectKind::Reverb, params.sends.reverb);
            fx.set_send(bus, EffectKind::Distortion, params.sends.distortion);
            fx.set_bypass(bus, EffectKind::Delay, params.delay_bypass);
            fx.set_bypass(bus, EffectKind::Reverb, params.reverb_bypass);
            fx.set_bypass(bus, EffectKind::Distortion, params.distortion_bypass);
        }
    }

    pub fn param_rows(&self) -> Vec<FxMixerParam> {
        FX_MIXER_ROWS.to_vec()
    }

    pub fn param_label_value(&self, param: FxMixerParam) -> (String, String, bool) {
        let b = self.active_bus_params();
        let bus_name = match self.fx_bus {
            AudioBus::Music => "Music",
            AudioBus::Sfx => "SFX",
        };
        match param {
            FxMixerParam::FxBus => ("FX bus".to_owned(), bus_name.to_owned(), true),
            FxMixerParam::DelayTime => (
                "Delay time s".to_owned(),
                format!("{:.3}", b.delay.time_seconds),
                false,
            ),
            FxMixerParam::DelayFeedback => (
                "Delay feedback".to_owned(),
                format!("{:.2}", b.delay.feedback),
                false,
            ),
            FxMixerParam::DelayMix => {
                ("Delay mix".to_owned(), format!("{:.2}", b.delay.mix), false)
            }
            FxMixerParam::ReverbSize => (
                "Reverb size".to_owned(),
                format!("{:.2}", b.reverb.room_size),
                false,
            ),
            FxMixerParam::ReverbDamping => (
                "Reverb damping".to_owned(),
                format!("{:.2}", b.reverb.damping),
                false,
            ),
            FxMixerParam::ReverbMix => (
                "Reverb mix".to_owned(),
                format!("{:.2}", b.reverb.mix),
                false,
            ),
            FxMixerParam::DistDrive => (
                "Dist drive".to_owned(),
                format!("{:.2}", b.distortion.drive),
                false,
            ),
            FxMixerParam::DistMix => (
                "Dist mix".to_owned(),
                format!("{:.2}", b.distortion.mix),
                false,
            ),
            FxMixerParam::BusDelaySend => (
                "Bus delay send".to_owned(),
                format!("{:.2}", b.sends.delay),
                false,
            ),
            FxMixerParam::BusReverbSend => (
                "Bus reverb send".to_owned(),
                format!("{:.2}", b.sends.reverb),
                false,
            ),
            FxMixerParam::BusDistortionSend => (
                "Bus dist send".to_owned(),
                format!("{:.2}", b.sends.distortion),
                false,
            ),
            FxMixerParam::DelayBypass => on_off("Delay bypass", b.delay_bypass),
            FxMixerParam::ReverbBypass => on_off("Reverb bypass", b.reverb_bypass),
            FxMixerParam::DistBypass => on_off("Dist bypass", b.distortion_bypass),
            FxMixerParam::MusicVolume => (
                "Music volume".to_owned(),
                format!("{:.2}", self.music_volume),
                false,
            ),
            FxMixerParam::SfxVolume => (
                "SFX volume".to_owned(),
                format!("{:.2}", self.sfx_volume),
                false,
            ),
            FxMixerParam::MasterMute => on_off("Master mute", self.muted),
            FxMixerParam::PolyphonyLimit => (
                "Polyphony limit".to_owned(),
                format!("{}", self.polyphony_limit),
                false,
            ),
            FxMixerParam::MixerTrack => (
                "Mixer track".to_owned(),
                format!("{}", self.mixer_track_index + 1),
                false,
            ),
            FxMixerParam::TrackMute => ("Track mute".to_owned(), "OFF".to_owned(), true),
            FxMixerParam::TrackSolo => ("Track solo".to_owned(), "OFF".to_owned(), true),
            FxMixerParam::StereoWidth => (
                "Stereo width".to_owned(),
                format!("{:.2}", self.stereo_width),
                false,
            ),
            FxMixerParam::VoicePan => (
                "Voice pan".to_owned(),
                format!("{:.2}", self.voice_pan),
                false,
            ),
            FxMixerParam::BusMixLevel => (
                "Bus mix level".to_owned(),
                format!("{:.2}", self.bus_mix_level),
                false,
            ),
            FxMixerParam::StealDemo => (
                "Voice stress: steal".to_owned(),
                "Left/Right run".to_owned(),
                true,
            ),
            FxMixerParam::ReleaseStealDemo => (
                "Voice stress: release 1st".to_owned(),
                "Left/Right run".to_owned(),
                true,
            ),
            FxMixerParam::SfxProtectDemo => (
                "Voice stress: SFX guard".to_owned(),
                "Left/Right run".to_owned(),
                true,
            ),
        }
    }

    pub fn apply_fx_param(&mut self, param: FxMixerParam, direction: f32) -> bool {
        if !direction.is_finite() {
            return false;
        }
        let dir = if direction >= 0.0 { 1.0 } else { -1.0 };
        let dir_i: i64 = if direction >= 0.0 { 1 } else { -1 };
        if matches!(
            param,
            FxMixerParam::TrackMute
                | FxMixerParam::TrackSolo
                | FxMixerParam::StealDemo
                | FxMixerParam::ReleaseStealDemo
                | FxMixerParam::SfxProtectDemo
        ) {
            return false;
        }
        if param == FxMixerParam::FxBus {
            self.fx_bus = match self.fx_bus {
                AudioBus::Music => AudioBus::Sfx,
                AudioBus::Sfx => AudioBus::Music,
            };
            return true;
        }
        if param == FxMixerParam::MixerTrack {
            let len = 8_usize;
            self.mixer_track_index =
                (self.mixer_track_index as i64 + dir_i).rem_euclid(len as i64) as usize;
            return true;
        }

        let before = self.clone();
        match param {
            FxMixerParam::DelayTime => adjust(
                &mut self.active_bus_params_mut().delay.time_seconds,
                dir,
                0.02,
                MIN_DELAY_TIME_SECONDS,
                MAX_DELAY_TIME_SECONDS,
            ),
            FxMixerParam::DelayFeedback => {
                let bus = self.fx_bus;
                let current = self.active_bus_params().delay.feedback;
                let next = (current + dir * 0.05).clamp(0.0, MAX_DELAY_FEEDBACK_SETTING);
                self.set_delay_feedback(bus, next);
            }
            FxMixerParam::DelayMix => adjust(
                &mut self.active_bus_params_mut().delay.mix,
                dir,
                0.05,
                0.0,
                1.0,
            ),
            FxMixerParam::ReverbSize => adjust(
                &mut self.active_bus_params_mut().reverb.room_size,
                dir,
                0.05,
                0.0,
                1.0,
            ),
            FxMixerParam::ReverbDamping => adjust(
                &mut self.active_bus_params_mut().reverb.damping,
                dir,
                0.05,
                0.0,
                1.0,
            ),
            FxMixerParam::ReverbMix => adjust(
                &mut self.active_bus_params_mut().reverb.mix,
                dir,
                0.05,
                0.0,
                1.0,
            ),
            FxMixerParam::DistDrive => adjust(
                &mut self.active_bus_params_mut().distortion.drive,
                dir,
                0.25,
                0.01,
                MAX_DISTORTION_DRIVE,
            ),
            FxMixerParam::DistMix => adjust(
                &mut self.active_bus_params_mut().distortion.mix,
                dir,
                0.05,
                0.0,
                1.0,
            ),
            FxMixerParam::BusDelaySend => adjust(
                &mut self.active_bus_params_mut().sends.delay,
                dir,
                0.05,
                0.0,
                1.0,
            ),
            FxMixerParam::BusReverbSend => adjust(
                &mut self.active_bus_params_mut().sends.reverb,
                dir,
                0.05,
                0.0,
                1.0,
            ),
            FxMixerParam::BusDistortionSend => adjust(
                &mut self.active_bus_params_mut().sends.distortion,
                dir,
                0.05,
                0.0,
                1.0,
            ),
            FxMixerParam::DelayBypass => {
                let b = self.active_bus_params_mut();
                b.delay_bypass = !b.delay_bypass;
            }
            FxMixerParam::ReverbBypass => {
                let b = self.active_bus_params_mut();
                b.reverb_bypass = !b.reverb_bypass;
            }
            FxMixerParam::DistBypass => {
                let b = self.active_bus_params_mut();
                b.distortion_bypass = !b.distortion_bypass;
            }
            FxMixerParam::MusicVolume => adjust(&mut self.music_volume, dir, 0.05, 0.0, 1.0),
            FxMixerParam::SfxVolume => adjust(&mut self.sfx_volume, dir, 0.05, 0.0, 1.0),
            FxMixerParam::MasterMute => self.muted = !self.muted,
            FxMixerParam::StereoWidth => adjust(&mut self.stereo_width, dir, 0.1, 0.0, 2.0),
            FxMixerParam::VoicePan => adjust(&mut self.voice_pan, dir, 0.1, -1.0, 1.0),
            FxMixerParam::BusMixLevel => adjust(&mut self.bus_mix_level, dir, 0.05, 0.0, 1.0),
            FxMixerParam::PolyphonyLimit => {
                self.polyphony_limit = (self.polyphony_limit as i64 + dir_i).clamp(4, 8) as usize;
            }
            FxMixerParam::FxBus
            | FxMixerParam::MixerTrack
            | FxMixerParam::TrackMute
            | FxMixerParam::TrackSolo
            | FxMixerParam::StealDemo
            | FxMixerParam::ReleaseStealDemo
            | FxMixerParam::SfxProtectDemo => {}
        }
        *self != before
    }
}

fn on_off(label: &str, value: bool) -> (String, String, bool) {
    (
        label.to_owned(),
        if value {
            "ON".to_owned()
        } else {
            "OFF".to_owned()
        },
        true,
    )
}

fn adjust(value: &mut f32, dir: f32, step: f32, min: f32, max: f32) {
    let base = if value.is_finite() { *value } else { min };
    *value = (base + dir * step).clamp(min, max);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_fx_settings_apply_to_audio_effects_and_clamp_feedback() {
        let mut settings = MixerFxSettings::default();
        for param in settings.param_rows() {
            if param == FxMixerParam::TrackMute || param == FxMixerParam::TrackSolo {
                continue;
            }
            settings.apply_fx_param(param, 1.0);
            settings.apply_fx_param(param, -1.0);
        }
        settings.fx_bus = AudioBus::Sfx;
        settings.apply_fx_param(FxMixerParam::DelayFeedback, 1.0);
        for _ in 0..50 {
            settings.apply_fx_param(FxMixerParam::DelayFeedback, 1.0);
        }
        assert!(settings.sfx_fx.delay.feedback <= 0.85);
        assert!(settings.set_delay_feedback(AudioBus::Music, 2.5));
        assert_eq!(settings.music_fx.delay.feedback, 0.85);
        assert!(!settings.set_delay_feedback(AudioBus::Music, 0.85));

        let mut fx = AudioEffects::new(48_000);
        settings.apply_to_audio_effects(&mut fx);
        for bus in [AudioBus::Music, AudioBus::Sfx] {
            let b = settings.bus_params(bus);
            assert_eq!(fx.delay_parameters(bus), b.delay);
            assert_eq!(fx.reverb_parameters(bus), b.reverb);
            assert_eq!(fx.distortion_parameters(bus), b.distortion);
            assert_eq!(fx.sends(bus), b.sends);
            assert_eq!(fx.bypassed(bus, EffectKind::Delay), b.delay_bypass);
            assert_eq!(fx.bypassed(bus, EffectKind::Reverb), b.reverb_bypass);
            assert_eq!(
                fx.bypassed(bus, EffectKind::Distortion),
                b.distortion_bypass
            );
            assert!(fx.delay_parameters(bus).feedback <= 0.85);
        }
    }
}
