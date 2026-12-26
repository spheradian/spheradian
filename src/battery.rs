//! The charge of the computer, as Linux tells it in `/sys/class/power_supply`.

use std::fs;
use std::path::Path;

const POWER_SUPPLIES: &str = "/sys/class/power_supply";

/// All batteries of the computer together.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Battery {
    /// From 0 to 100.
    percent: u8,
    charging: bool,
}

impl Battery {
    /// Nothing on a computer without a battery.
    pub fn read() -> Option<Self> {
        Self::read_from(Path::new(POWER_SUPPLIES))
    }

    fn read_from(folder: &Path) -> Option<Self> {
        let supplies = fs::read_dir(folder).ok()?.flatten();
        let cells: Vec<Cell> = supplies
            .filter_map(|supply| Cell::read(&supply.path()))
            .collect();
        // Sizes can be compared only if every battery tells its own.
        let sizes_known = cells.iter().all(|cell| cell.size.is_some());
        let size = |cell: &Cell| cell.size.filter(|_| sizes_known).unwrap_or(1.0);
        let whole: f64 = cells.iter().map(size).sum();
        if whole <= 0.0 {
            return None;
        }
        let charged: f64 = cells.iter().map(|cell| size(cell) * cell.percent).sum();
        Some(Self {
            percent: (charged / whole).round() as u8,
            charging: cells.iter().any(|cell| cell.charging),
        })
    }

    pub fn label(self) -> String {
        let charging = if self.charging { ", charging" } else { "" };
        format!("Battery {}%{charging}", self.percent)
    }
}

/// One battery. Some laptops have two of different sizes.
struct Cell {
    percent: f64,
    /// Energy when it is full, in microwatt-hours.
    size: Option<f64>,
    charging: bool,
}

impl Cell {
    fn read(supply: &Path) -> Option<Self> {
        let value = |name: &str| {
            let text = fs::read_to_string(supply.join(name)).ok()?;
            Some(text.trim().to_string())
        };
        let number = |name| value(name)?.parse::<f64>().ok();
        // A wireless mouse or headset has a battery too, with the scope `Device`.
        let is_of_computer = value("type")? == "Battery"
            && value("scope").is_none_or(|scope| scope != "Device")
            && value("present").is_none_or(|present| present != "0");
        if !is_of_computer {
            return None;
        }
        Some(Self {
            percent: number("capacity")?.clamp(0.0, 100.0),
            size: number("energy_full").filter(|size| *size > 0.0),
            charging: value("status").is_some_and(|status| status == "Charging"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A folder like the one of Linux, removed at the end of its test.
    struct Supplies(PathBuf);

    impl Supplies {
        fn new(test: &str, supplies: &[(&str, &[(&str, &str)])]) -> Self {
            let name = format!("spheradian-battery-{test}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            for (supply, files) in supplies {
                fs::create_dir_all(folder.join(supply)).expect("a folder");
                for (file, text) in *files {
                    let path = folder.join(supply).join(file);
                    fs::write(path, format!("{text}\n")).expect("a file");
                }
            }
            Self(folder)
        }

        fn label(&self) -> Option<String> {
            Battery::read_from(&self.0).map(Battery::label)
        }
    }

    impl Drop for Supplies {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn says_the_charge_and_whether_it_grows() {
        let battery = |status| [("type", "Battery"), ("capacity", "82"), ("status", status)];
        let label = |test, status| Supplies::new(test, &[("BAT0", &battery(status))]).label();
        assert_eq!(
            label("in-use", "Discharging").as_deref(),
            Some("Battery 82%")
        );
        let charging = label("charging", "Charging");
        assert_eq!(charging.as_deref(), Some("Battery 82%, charging"));
    }

    #[test]
    fn computers_without_a_battery_say_nothing() {
        let supplies: &[(&str, &[(&str, &str)])] = &[
            ("AC", &[("type", "Mains"), ("online", "1")]),
            (
                "mouse",
                &[("type", "Battery"), ("scope", "Device"), ("capacity", "50")],
            ),
            (
                "empty-bay",
                &[("type", "Battery"), ("present", "0"), ("capacity", "0")],
            ),
        ];
        assert_eq!(Supplies::new("none", supplies).label(), None);
        assert_eq!(Battery::read_from(Path::new("/nowhere")), None);
    }

    #[test]
    fn a_larger_battery_counts_for_more() {
        let large = [
            ("type", "Battery"),
            ("capacity", "100"),
            ("energy_full", "60"),
        ];
        let small = [
            ("type", "Battery"),
            ("capacity", "0"),
            ("energy_full", "20"),
        ];
        let two = Supplies::new("sizes", &[("BAT0", &large), ("BAT1", &small)]);
        assert_eq!(two.label().as_deref(), Some("Battery 75%"));
        let unknown = Supplies::new("unknown", &[("BAT0", &large), ("BAT1", &small[..2])]);
        assert_eq!(unknown.label().as_deref(), Some("Battery 50%"));
    }
}
