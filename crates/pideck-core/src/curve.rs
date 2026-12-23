//! Fan curve with hysteresis.

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// From this temperature on the fan always runs at full speed, whatever the
/// curve says. The firmware starts throttling at the same point.
pub const FULL_SPEED_AT: f32 = 80.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CurvePoint {
    /// Degrees Celsius.
    pub temp: u8,
    /// Fan speed in percent.
    pub speed: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FanCurve {
    pub points: Vec<CurvePoint>,
    /// How far the temperature has to fall before the fan slows down.
    pub hysteresis: u8,
    /// Stop the fan completely below this temperature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off_below: Option<u8>,
}

impl FanCurve {
    pub fn new(points: &[(u8, u8)], hysteresis: u8) -> Self {
        Self {
            points: points
                .iter()
                .map(|&(temp, speed)| CurvePoint { temp, speed })
                .collect(),
            hysteresis,
            off_below: None,
        }
    }

    pub fn quiet() -> Self {
        Self::new(&[(40, 0), (52, 15), (64, 30), (74, 60), (80, 100)], 5)
    }

    pub fn normal() -> Self {
        Self::new(&[(40, 10), (50, 30), (60, 50), (70, 75), (80, 100)], 5)
    }

    pub fn cool() -> Self {
        Self::new(&[(36, 30), (45, 50), (54, 70), (63, 90), (72, 100)], 4)
    }

    /// Rejects curves that could leave the board without cooling.
    pub fn validate(&self) -> Result<()> {
        if !(2..=8).contains(&self.points.len()) {
            return Err(Error::invalid("a fan curve needs 2 to 8 points"));
        }
        for p in &self.points {
            if !(20..=95).contains(&p.temp) {
                return Err(Error::invalid("curve temperatures must be 20 to 95 °C"));
            }
            if p.speed > 100 {
                return Err(Error::invalid("fan speed must be 0 to 100 %"));
            }
        }
        for pair in self.points.windows(2) {
            if pair[1].temp <= pair[0].temp {
                return Err(Error::invalid("curve temperatures must rise"));
            }
            if pair[1].speed < pair[0].speed {
                return Err(Error::invalid("fan speed must not fall as it gets hotter"));
            }
        }
        if !(1..=15).contains(&self.hysteresis) {
            return Err(Error::invalid("hysteresis must be 1 to 15 °C"));
        }
        if self.off_below.is_some_and(|t| !(20..=55).contains(&t)) {
            return Err(Error::invalid("the fan may only stop below 20 to 55 °C"));
        }
        Ok(())
    }

    /// Speed in percent for a temperature, without hysteresis.
    pub fn speed_at(&self, temp: f32) -> f32 {
        if temp >= FULL_SPEED_AT {
            return 100.0;
        }
        if self.off_below.is_some_and(|t| temp < f32::from(t)) {
            return 0.0;
        }
        let Some(first) = self.points.first() else {
            return 100.0;
        };
        if temp <= f32::from(first.temp) {
            return f32::from(first.speed);
        }
        for pair in self.points.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            if temp <= f32::from(b.temp) {
                let span = f32::from(b.temp) - f32::from(a.temp);
                let share = (temp - f32::from(a.temp)) / span;
                return f32::from(a.speed) + (f32::from(b.speed) - f32::from(a.speed)) * share;
            }
        }
        self.points.last().map_or(100.0, |p| f32::from(p.speed))
    }
}

/// Turns temperatures into fan speeds. Speeds up at once, slows down only after
/// the temperature has dropped by the hysteresis.
#[derive(Debug, Default)]
pub struct FanController {
    held_temp: Option<f32>,
    missing: u32,
    last_speed: u8,
}

/// After this many failed readings in a row the fan goes to full speed.
const MAX_MISSING: u32 = 3;
/// Small fans often do not start at low duty cycles.
const KICK_SPEED: u8 = 60;

impl FanController {
    pub fn step(&mut self, curve: &FanCurve, temp: Option<f32>) -> u8 {
        let Some(temp) = temp.filter(|t| t.is_finite()) else {
            self.missing += 1;
            if self.missing >= MAX_MISSING {
                self.last_speed = 100;
            }
            return self.last_speed;
        };
        self.missing = 0;
        let hysteresis = f32::from(curve.hysteresis);
        let held = match self.held_temp {
            Some(held) if temp < held - hysteresis => temp + hysteresis,
            Some(held) if temp < held => held,
            _ => temp,
        };
        self.held_temp = Some(held);
        // The safety limit looks at the real temperature, not at the held one.
        let wanted = if temp >= FULL_SPEED_AT {
            100
        } else {
            curve.speed_at(held.min(FULL_SPEED_AT - 0.1)).round() as u8
        };
        let speed = if self.last_speed == 0 && wanted > 0 && wanted < KICK_SPEED {
            // Runs for one step, the next one settles on the wanted speed.
            self.last_speed = wanted;
            return KICK_SPEED;
        } else {
            wanted
        };
        self.last_speed = speed;
        speed
    }

    /// Forget the held temperature, for example after a new curve.
    pub fn reset(&mut self) {
        self.held_temp = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_valid() {
        for curve in [FanCurve::quiet(), FanCurve::normal(), FanCurve::cool()] {
            curve.validate().unwrap();
        }
    }

    #[test]
    fn interpolates_between_points() {
        let curve = FanCurve::normal();
        assert_eq!(curve.speed_at(20.0), 10.0);
        assert_eq!(curve.speed_at(45.0), 20.0);
        assert_eq!(curve.speed_at(65.0), 62.5);
        assert_eq!(curve.speed_at(90.0), 100.0);
    }

    #[test]
    fn rejects_dangerous_curves() {
        assert!(FanCurve::new(&[(40, 10)], 5).validate().is_err());
        assert!(FanCurve::new(&[(40, 50), (60, 20)], 5).validate().is_err());
        assert!(FanCurve::new(&[(60, 10), (50, 20)], 5).validate().is_err());
        assert!(FanCurve::new(&[(40, 10), (99, 20)], 5).validate().is_err());
        assert!(FanCurve::new(&[(40, 10), (60, 120)], 5).validate().is_err());
        assert!(FanCurve::new(&[(40, 10), (60, 20)], 0).validate().is_err());
        let mut curve = FanCurve::normal();
        curve.off_below = Some(70);
        assert!(curve.validate().is_err());
    }

    #[test]
    fn full_speed_when_hot_even_with_a_lazy_curve() {
        let curve = FanCurve::new(&[(40, 0), (90, 10)], 5);
        let mut fan = FanController::default();
        assert_eq!(fan.step(&curve, Some(81.0)), 100);
    }

    #[test]
    fn slows_down_only_after_the_hysteresis() {
        let curve = FanCurve::normal();
        let mut fan = FanController::default();
        fan.step(&curve, Some(60.0));
        assert_eq!(fan.step(&curve, Some(60.0)), 50);
        assert_eq!(fan.step(&curve, Some(57.0)), 50);
        assert_eq!(fan.step(&curve, Some(55.0)), 50);
        // 54 is more than 5 degrees below 60, so the held value becomes 59.
        assert_eq!(fan.step(&curve, Some(54.0)), 48);
        assert_eq!(fan.step(&curve, Some(62.0)), 55);
    }

    #[test]
    fn kicks_a_stopped_fan() {
        let mut curve = FanCurve::normal();
        curve.off_below = Some(45);
        let mut fan = FanController::default();
        assert_eq!(fan.step(&curve, Some(40.0)), 0);
        assert_eq!(fan.step(&curve, Some(50.0)), KICK_SPEED);
        assert_eq!(fan.step(&curve, Some(50.0)), 30);
    }

    #[test]
    fn lost_sensor_means_full_speed() {
        let curve = FanCurve::normal();
        let mut fan = FanController::default();
        fan.step(&curve, Some(50.0));
        fan.step(&curve, Some(50.0));
        assert_eq!(fan.step(&curve, None), 30);
        assert_eq!(fan.step(&curve, None), 30);
        assert_eq!(fan.step(&curve, None), 100);
    }
}
