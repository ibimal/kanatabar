//! kanata ↔ Karabiner driver compatibility (SPEC §2 version coupling).
//!
//! kanata's DriverKit client and the driver work together only when both speak
//! the same **client protocol**. Upstream publishes that number for both sides;
//! `ci/update-driver-compat.py` collects it into `resources/driver-compat.json`,
//! which is embedded here. Versions missing from the table are reported as
//! unknown, never judged.
//!
//! Driver versions here are **pkg** versions (e.g. 8.0.0). The DriverKit
//! extension has its own version (1.8.0 across pkgs 5.0.0–9.1.0), which cannot
//! tell compatible drivers from incompatible ones (HW 2026-07-11).

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::doctor::checks;
use crate::ipc::DoctorCheck;
use crate::kanata::{parse_version, Version};

const EMBEDDED: &str = include_str!("../../../resources/driver-compat.json");
const SCHEMA: u32 = 1;

/// Starts the check's detail when the table could not judge the versions;
/// `kanatactl doctor` keys off it to try the published table.
pub const UNKNOWN: &str = "compatibility unknown";

/// Where the newest table is published; its format is guarded by `schema`.
pub const TABLE_URL: &str =
    "https://raw.githubusercontent.com/ibimal/kanatabar/main/resources/driver-compat.json";

/// What one kanata release needs from the driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Requirement {
    protocol: u32,
    /// The driver release kanata's client library was built from.
    driver: Version,
}

/// Client protocols by kanata and driver version.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Table {
    kanata: BTreeMap<Version, Requirement>,
    driver: BTreeMap<Version, u32>,
}

#[derive(Deserialize)]
struct RawTable {
    schema: u32,
    kanata: BTreeMap<String, RawRequirement>,
    driver: BTreeMap<String, u32>,
}

#[derive(Deserialize)]
struct RawRequirement {
    protocol: u32,
    driver: String,
}

impl Table {
    /// The table built into this KanataBar release.
    pub fn embedded() -> Self {
        // A unit test pins that the embedded file parses; an empty table would
        // only make every verdict `Unknown`.
        Self::parse(EMBEDDED).unwrap_or_default()
    }

    /// Parse a table, rejecting unknown schemas and malformed versions.
    pub fn parse(json: &str) -> Result<Self, String> {
        let raw: RawTable = serde_json::from_str(json).map_err(|err| err.to_string())?;
        if raw.schema != SCHEMA {
            return Err(format!("unsupported table schema {}", raw.schema));
        }
        let version = |text: &str| {
            parse_version(text)
                .filter(|v| v.to_string() == text)
                .ok_or_else(|| format!("bad version {text:?}"))
        };
        let mut table = Self::default();
        for (kanata, entry) in &raw.kanata {
            let requirement = Requirement {
                protocol: entry.protocol,
                driver: version(&entry.driver)?,
            };
            table.kanata.insert(version(kanata)?, requirement);
        }
        for (driver, protocol) in &raw.driver {
            table.driver.insert(version(driver)?, *protocol);
        }
        Ok(table)
    }

    /// The driver release to install for this kanata, when known.
    pub fn recommended_driver(&self, kanata: Version) -> Option<Version> {
        self.kanata.get(&kanata).map(|entry| entry.driver)
    }

    /// Whether the table covers both versions, so [`Self::check`] can judge.
    pub fn covers(&self, kanata: Version, driver: Version) -> bool {
        self.kanata.contains_key(&kanata) && self.driver.contains_key(&driver)
    }

    /// The `driver version` doctor check for the installed versions.
    pub fn check(&self, kanata: Option<Version>, driver: Option<Version>) -> DoctorCheck {
        let (Some(kanata), Some(driver)) = (kanata, driver) else {
            let missing = if kanata.is_none() { "kanata" } else { "driver" };
            return check(
                format!("{UNKNOWN} — could not read the {missing} version"),
                None,
            );
        };
        let (Some(needs), Some(&has)) = (self.kanata.get(&kanata), self.driver.get(&driver)) else {
            return check(
                format!(
                    "{UNKNOWN} — kanata {kanata} with driver v{driver} is not in \
                     KanataBar's compatibility table"
                ),
                None,
            );
        };
        if needs.protocol == has {
            return check(
                format!("driver v{driver} matches kanata {kanata} (both use protocol {has})"),
                None,
            );
        }
        check(
            format!(
                "driver v{driver} uses protocol {has}, but kanata {kanata} needs protocol {} \
                 (driver v{})",
                needs.protocol, needs.driver
            ),
            Some(format!(
                "{}, then restart your Mac",
                install_hint(needs.driver)
            )),
        )
    }
}

/// "Install driver vX" with a link to exactly that release.
pub fn install_hint(driver: Version) -> String {
    format!(
        "install driver v{driver} from https://github.com/pqrs-org/\
         Karabiner-DriverKit-VirtualHIDDevice/releases/tag/v{driver} \
         (newer is not always compatible)"
    )
}

/// A `driver version` check that fails exactly when there is a fix to suggest.
fn check(detail: String, fix_hint: Option<String>) -> DoctorCheck {
    DoctorCheck {
        name: checks::DRIVER_VERSION.to_string(),
        ok: fix_hint.is_none(),
        detail,
        fix_hint,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn v(major: u32, minor: u32, patch: u32) -> Version {
        Version::new(major, minor, patch)
    }

    fn judge(kanata: Version, driver: Version) -> DoctorCheck {
        Table::embedded().check(Some(kanata), Some(driver))
    }

    #[test]
    fn embedded_table_parses_and_is_consistent() {
        let table = Table::parse(EMBEDDED).expect("embedded table is valid");
        assert!(!table.kanata.is_empty());
        for (kanata, needs) in &table.kanata {
            assert_eq!(
                table.driver.get(&needs.driver),
                Some(&needs.protocol),
                "kanata {kanata} recommends a driver that does not match it"
            );
        }
    }

    /// The upgrade that broke remapping: kanata 1.12 → 1.13 with driver v6.2.0.
    #[test]
    fn mismatch_fails_and_names_the_driver_to_install() {
        let check = judge(v(1, 13, 0), v(6, 2, 0));
        assert!(!check.ok);
        assert_eq!(check.name, checks::DRIVER_VERSION);
        assert!(check.detail.contains("protocol 5"), "{}", check.detail);
        assert!(
            check.detail.contains("protocol 7 (driver v8.0.0)"),
            "{}",
            check.detail
        );
        assert!(check.fix_hint.unwrap().contains("tag/v8.0.0"));

        // HW 2026-07-11: the reverse direction, driver too new.
        let check = judge(v(1, 12, 0), v(8, 0, 0));
        assert!(!check.ok);
        assert!(check.fix_hint.unwrap().contains("tag/v6.2.0"));
    }

    #[test]
    fn equal_protocols_pass_even_when_the_driver_is_newer() {
        for (kanata, driver) in [
            (v(1, 12, 0), v(6, 2, 0)),
            (v(1, 13, 0), v(8, 0, 0)),
            (v(1, 13, 0), v(9, 1, 0)),
        ] {
            let check = judge(kanata, driver);
            assert!(check.ok, "{}", check.detail);
            assert_eq!(check.fix_hint, None);
        }
    }

    #[test]
    fn versions_outside_the_table_are_unknown_not_judged() {
        let table = Table::embedded();
        for (kanata, driver) in [
            (Some(v(99, 0, 0)), Some(v(6, 2, 0))),
            (Some(v(1, 13, 0)), Some(v(99, 0, 0))),
            (None, Some(v(6, 2, 0))),
            (Some(v(1, 13, 0)), None),
        ] {
            let check = table.check(kanata, driver);
            assert!(check.ok);
            assert!(check.detail.contains("unknown"), "{}", check.detail);
        }
        assert!(!table.covers(v(99, 0, 0), v(6, 2, 0)));
        assert!(table.covers(v(1, 13, 0), v(6, 2, 0)));
    }

    /// The table can come from the network: malformed input is an error.
    #[test]
    fn malformed_tables_are_rejected() {
        for json in [
            "404: Not Found",
            r#"{"schema":2,"kanata":{},"driver":{}}"#,
            r#"{"schema":1,"kanata":{},"driver":{"8.0.0-rc1":7}}"#,
            r#"{"schema":1,"kanata":{"1.13.0":{"protocol":7,"driver":"x"}},"driver":{}}"#,
        ] {
            assert!(Table::parse(json).is_err(), "accepted {json}");
        }
    }
}
