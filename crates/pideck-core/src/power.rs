//! Parses the output of `vcgencmd pmic_read_adc`.

/// What the power controller of the Raspberry Pi 5 measures.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PmicReading {
    pub input_v: Option<f32>,
    pub cpu_w: f32,
    pub ram_w: f32,
    pub other_w: f32,
}

/// Every rail appears twice, as `<rail>_A` with its current and as `<rail>_V`
/// with its voltage. The input only has a voltage.
pub fn parse_pmic(text: &str) -> Option<PmicReading> {
    let mut amps: Vec<(&str, f32)> = Vec::new();
    let mut volts: Vec<(&str, f32)> = Vec::new();
    for line in text.lines() {
        let Some((name, value)) = line.trim().split_once(' ') else {
            continue;
        };
        let Some((_, number)) = value.split_once('=') else {
            continue;
        };
        let Ok(number) = number.trim_end_matches(['A', 'V']).parse::<f32>() else {
            continue;
        };
        if let Some(rail) = name.strip_suffix("_A") {
            amps.push((rail, number));
        } else if let Some(rail) = name.strip_suffix("_V") {
            volts.push((rail, number));
        }
    }
    let volt = |rail: &str| volts.iter().find(|(r, _)| *r == rail).map(|&(_, v)| v);
    let mut reading = PmicReading {
        input_v: volt("EXT5V").filter(|v| *v > 0.5),
        ..PmicReading::default()
    };
    let mut rails = 0;
    for &(rail, current) in &amps {
        let Some(voltage) = volt(rail) else { continue };
        rails += 1;
        let watts = current * voltage;
        match rail {
            "VDD_CORE" => reading.cpu_w += watts,
            r if r.starts_with("DDR_") => reading.ram_w += watts,
            _ => reading.other_w += watts,
        }
    }
    (rails > 0 || reading.input_v.is_some()).then_some(reading)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
 3V7_WL_SW_A current(0)=0.10000000A
  DDR_VDD2_A current(3)=0.20000000A
  DDR_VDDQ_A current(4)=0.10000000A
  VDD_CORE_A current(7)=2.00000000A
 3V7_WL_SW_V volt(8)=3.70000000V
  DDR_VDD2_V volt(11)=1.10000000V
  DDR_VDDQ_V volt(12)=0.60000000V
  VDD_CORE_V volt(15)=0.90000000V
   EXT5V_V volt(24)=5.08734000V
    BATT_V volt(25)=0.00000000V
";

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.001
    }

    #[test]
    fn adds_up_the_rails() {
        let r = parse_pmic(SAMPLE).unwrap();
        assert!(close(r.input_v.unwrap(), 5.08734));
        assert!(close(r.cpu_w, 1.8));
        assert!(close(r.ram_w, 0.28));
        assert!(close(r.other_w, 0.37));
    }

    #[test]
    fn ignores_nonsense() {
        assert_eq!(parse_pmic(""), None);
        assert_eq!(
            parse_pmic("error=1 error_msg=\"Command not registered\""),
            None
        );
        assert_eq!(parse_pmic("VDD_CORE_A current(7)=abcA"), None);
    }
}
