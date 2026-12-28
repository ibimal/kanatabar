//! Pure parser for `systemextensionsctl list` (SPEC §6.5 driver preflight
//! [HARD]).
//!
//! Decides whether the Karabiner-DriverKit-VirtualHIDDevice system extension is
//! `activated enabled`. Running the command is I/O (the daemon's job); this
//! module parses its text so every state is unit-testable on captured output.

/// The Karabiner DriverKit extension's state in the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DriverState {
    /// `[activated enabled]` — ready to use.
    ActivatedEnabled,
    /// Present but not fully active (e.g. `activated waiting for user`,
    /// `terminated waiting to uninstall on reboot`). Carries the raw state.
    Present {
        /// The bracketed state text.
        state: String,
    },
    /// The extension is not listed at all.
    NotFound,
}

impl DriverState {
    /// Whether the driver is ready (`activated enabled`).
    pub fn is_ready(&self) -> bool {
        matches!(self, DriverState::ActivatedEnabled)
    }

    /// A user-facing, actionable message for a non-ready state (SPEC §15).
    pub fn message(&self) -> String {
        match self {
            DriverState::ActivatedEnabled => "Karabiner driver activated".to_string(),
            DriverState::Present { state } => format!(
                "Karabiner driver present but not enabled ([{state}]) — approve it in \
                 System Settings → Privacy & Security, or run the Setup Assistant"
            ),
            DriverState::NotFound => {
                "Karabiner-DriverKit-VirtualHIDDevice not installed — run the Setup Assistant"
                    .to_string()
            }
        }
    }
}

/// The bundle/name substring identifying the Karabiner virtual HID extension.
const KARABINER_EXTENSION: &str = "Karabiner-DriverKit-VirtualHIDDevice";

/// Parse `systemextensionsctl list` output for the Karabiner extension's state.
///
/// Each extension row ends with a bracketed state such as `[activated enabled]`;
/// we find the Karabiner row and read that bracket. [VERIFY] the exact column
/// layout across macOS / `systemextensionsctl` versions.
pub fn parse_systemextensions(output: &str) -> DriverState {
    for line in output.lines() {
        if !line.contains(KARABINER_EXTENSION) {
            continue;
        }
        return match (line.rfind('['), line.rfind(']')) {
            (Some(open), Some(close)) if open < close => {
                let state = line[open + 1..close].trim().to_string();
                if state == "activated enabled" {
                    DriverState::ActivatedEnabled
                } else {
                    DriverState::Present { state }
                }
            }
            // Karabiner row present but no bracketed state we recognize.
            _ => DriverState::Present {
                state: String::new(),
            },
        };
    }
    DriverState::NotFound
}

#[cfg(test)]
mod tests {
    use super::*;

    // Captured `systemextensionsctl list` outputs (SPEC §6.5, §19 gate).

    const ACTIVATED: &str = "\
1 extension(s)
--- com.apple.system_extension.driver_extension
enabled\tactive\tteamID\tbundleID (version)\tname\t[state]
*\t*\tX2WJ2XB2YT\torg.pqrs.Karabiner-DriverKit-VirtualHIDDevice (5.0.0/5.0.0)\tKarabiner-DriverKit-VirtualHIDDevice\t[activated enabled]
";

    const WAITING_FOR_USER: &str = "\
1 extension(s)
--- com.apple.system_extension.driver_extension
enabled\tactive\tteamID\tbundleID (version)\tname\t[state]
\t\tX2WJ2XB2YT\torg.pqrs.Karabiner-DriverKit-VirtualHIDDevice (5.0.0/5.0.0)\tKarabiner-DriverKit-VirtualHIDDevice\t[activated waiting for user]
";

    const TERMINATED: &str = "\
1 extension(s)
--- com.apple.system_extension.driver_extension
enabled\tactive\tteamID\tbundleID (version)\tname\t[state]
\t\tX2WJ2XB2YT\torg.pqrs.Karabiner-DriverKit-VirtualHIDDevice (5.0.0/5.0.0)\tKarabiner-DriverKit-VirtualHIDDevice\t[terminated waiting to uninstall on reboot]
";

    const NO_KARABINER: &str = "\
1 extension(s)
--- com.apple.system_extension.driver_extension
enabled\tactive\tteamID\tbundleID (version)\tname\t[state]
*\t*\tABCDE12345\tcom.example.OtherDriver (1.0/1.0)\tOtherDriver\t[activated enabled]
";

    const EMPTY: &str = "0 extension(s)\n";

    #[test]
    fn detects_activated_enabled() {
        assert_eq!(
            parse_systemextensions(ACTIVATED),
            DriverState::ActivatedEnabled
        );
        assert!(parse_systemextensions(ACTIVATED).is_ready());
    }

    #[test]
    fn detects_waiting_for_user() {
        let state = parse_systemextensions(WAITING_FOR_USER);
        assert_eq!(
            state,
            DriverState::Present {
                state: "activated waiting for user".into()
            }
        );
        assert!(!state.is_ready());
        assert!(state.message().contains("Privacy & Security"));
    }

    #[test]
    fn detects_terminated() {
        assert_eq!(
            parse_systemextensions(TERMINATED),
            DriverState::Present {
                state: "terminated waiting to uninstall on reboot".into()
            }
        );
    }

    #[test]
    fn other_driver_is_not_found() {
        assert_eq!(parse_systemextensions(NO_KARABINER), DriverState::NotFound);
        assert!(!parse_systemextensions(NO_KARABINER).is_ready());
    }

    #[test]
    fn empty_list_is_not_found() {
        assert_eq!(parse_systemextensions(EMPTY), DriverState::NotFound);
    }

    /// The real `systemextensionsctl list` captured on hardware (2026-07-11):
    /// tab-separated, bundle version `1.8.0` while the installed pkg was a
    /// July-2026 release — why `compat` compares pkg versions instead.
    #[test]
    fn parses_the_captured_hw_output() {
        const HW_CAPTURE: &str = "\
1 extension(s)
--- com.apple.system_extension.driver_extension (Go to 'System Settings > General > Login Items & Extensions > Driver Extensions' to modify these system extension(s))
enabled\tactive\tteamID\tbundleID (version)\tname\t[state]
*\t*\tG43BCU2T37\torg.pqrs.Karabiner-DriverKit-VirtualHIDDevice (1.8.0/1.8.0)\torg.pqrs.Karabiner-DriverKit-VirtualHIDDevice\t[activated enabled]
";
        assert_eq!(
            parse_systemextensions(HW_CAPTURE),
            DriverState::ActivatedEnabled
        );
    }
}
