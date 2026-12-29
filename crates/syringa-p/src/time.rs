use std::error::Error;
use std::fmt;
use std::time::Duration;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tick(pub u64);

impl Tick {
    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedClockConfig {
    pub fixed_step: Duration,
    pub max_frame_time: Duration,
    pub max_steps_per_frame: u32,
}

impl Default for FixedClockConfig {
    fn default() -> Self {
        Self {
            fixed_step: Duration::from_secs_f64(1.0 / 60.0),
            max_frame_time: Duration::from_millis(250),
            max_steps_per_frame: 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockError {
    ZeroFixedStep,
    ZeroMaxFrameTime,
    ZeroMaxSteps,
}

impl fmt::Display for ClockError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroFixedStep => write!(formatter, "fixed_step must be positive"),
            Self::ZeroMaxFrameTime => write!(formatter, "max_frame_time must be positive"),
            Self::ZeroMaxSteps => write!(formatter, "max_steps_per_frame must be positive"),
        }
    }
}

impl Error for ClockError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameTiming {
    pub tick: Tick,
    pub updates: u32,
    pub interpolation: f32,
    pub dropped_lag: bool,
}

#[derive(Debug, Clone)]
pub struct FixedClock {
    config: FixedClockConfig,
    accumulator: Duration,
    tick: Tick,
    paused: bool,
}

impl FixedClock {
    pub fn new(config: FixedClockConfig) -> Result<Self, ClockError> {
        if config.fixed_step.is_zero() {
            return Err(ClockError::ZeroFixedStep);
        }
        if config.max_frame_time.is_zero() {
            return Err(ClockError::ZeroMaxFrameTime);
        }
        if config.max_steps_per_frame == 0 {
            return Err(ClockError::ZeroMaxSteps);
        }
        Ok(Self {
            config,
            accumulator: Duration::ZERO,
            tick: Tick::default(),
            paused: false,
        })
    }

    pub fn advance(&mut self, elapsed: Duration) -> FrameTiming {
        if self.paused {
            return self.timing(0, false);
        }
        self.accumulator += elapsed.min(self.config.max_frame_time);
        let mut updates = 0;
        while self.accumulator >= self.config.fixed_step
            && updates < self.config.max_steps_per_frame
        {
            self.accumulator -= self.config.fixed_step;
            self.tick.0 += 1;
            updates += 1;
        }
        let dropped_lag = self.accumulator >= self.config.fixed_step;
        if dropped_lag {
            self.accumulator = Duration::ZERO;
        }
        self.timing(updates, dropped_lag)
    }

    pub fn set_paused(&mut self, paused: bool) {
        if self.paused != paused {
            self.accumulator = Duration::ZERO;
        }
        self.paused = paused;
    }

    pub const fn tick(&self) -> Tick {
        self.tick
    }

    pub const fn fixed_step(&self) -> Duration {
        self.config.fixed_step
    }

    pub const fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn interpolation(&self) -> f32 {
        if self.paused {
            0.0
        } else {
            (self.accumulator.as_secs_f64() / self.config.fixed_step.as_secs_f64()) as f32
        }
    }

    fn timing(&self, updates: u32, dropped_lag: bool) -> FrameTiming {
        FrameTiming {
            tick: self.tick,
            updates,
            interpolation: self.interpolation(),
            dropped_lag,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> FixedClockConfig {
        FixedClockConfig {
            fixed_step: Duration::from_millis(10),
            max_frame_time: Duration::from_millis(100),
            max_steps_per_frame: 3,
        }
    }

    #[test]
    fn elapsed_time_produces_the_same_ticks_at_different_frame_rates() {
        let mut comparison_config = config();
        comparison_config.max_steps_per_frame = 20;
        let mut at_60_fps = FixedClock::new(comparison_config).unwrap();
        let mut at_10_fps = FixedClock::new(comparison_config).unwrap();
        let mut updates_at_60 = 0;
        let mut updates_at_10 = 0;
        for _ in 0..60 {
            updates_at_60 += at_60_fps
                .advance(Duration::from_secs_f64(1.0 / 60.0))
                .updates;
        }
        for _ in 0..10 {
            updates_at_10 += at_10_fps.advance(Duration::from_millis(100)).updates;
        }
        assert_eq!(updates_at_60, 100);
        assert_eq!(updates_at_10, 100);
        assert_eq!(at_60_fps.tick(), at_10_fps.tick());
    }

    #[test]
    fn interpolation_tracks_the_fractional_step() {
        let mut clock = FixedClock::new(config()).unwrap();
        let timing = clock.advance(Duration::from_millis(15));
        assert_eq!(timing.updates, 1);
        assert_eq!(timing.tick, Tick(1));
        assert!((timing.interpolation - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn excessive_lag_is_clamped_and_discarded() {
        let mut clock = FixedClock::new(config()).unwrap();
        let timing = clock.advance(Duration::from_secs(10));
        assert_eq!(timing.updates, 3);
        assert_eq!(timing.tick, Tick(3));
        assert!(timing.dropped_lag);
        assert_eq!(timing.interpolation, 0.0);
    }

    #[test]
    fn pause_discards_accumulator_and_prevents_catch_up() {
        let mut clock = FixedClock::new(config()).unwrap();
        assert_eq!(clock.advance(Duration::from_millis(35)).updates, 3);
        clock.set_paused(true);
        assert_eq!(clock.advance(Duration::from_secs(60)).updates, 0);
        assert_eq!(clock.interpolation(), 0.0);
        clock.set_paused(false);
        let after_resume = clock.advance(Duration::from_millis(9));
        assert_eq!(after_resume.updates, 0);
        assert_eq!(after_resume.tick, Tick(3));
        assert!((after_resume.interpolation - 0.9).abs() < 0.000_001);
    }

    #[test]
    fn invalid_configuration_is_rejected() {
        let mut invalid = config();
        invalid.fixed_step = Duration::ZERO;
        assert_eq!(
            FixedClock::new(invalid).unwrap_err(),
            ClockError::ZeroFixedStep
        );
        invalid = config();
        invalid.max_frame_time = Duration::ZERO;
        assert_eq!(
            FixedClock::new(invalid).unwrap_err(),
            ClockError::ZeroMaxFrameTime
        );
        invalid = config();
        invalid.max_steps_per_frame = 0;
        assert_eq!(
            FixedClock::new(invalid).unwrap_err(),
            ClockError::ZeroMaxSteps
        );
    }
}
