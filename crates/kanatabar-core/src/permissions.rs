//! What macOS calls the Accessibility permission (SPEC §2).
//!
//! kanatad needs the same permission on every macOS version, but the list that
//! holds it in System Settings was renamed in macOS 27.0 and split in 27.3.
//! Since the split, the list still named "Accessibility" takes only assistive
//! apps, so an instruction that names it sends the user to the wrong place.

use crate::kanata::Version;

/// The System Settings list that holds kanatad's Accessibility permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessibilityPane {
    /// macOS 26 and earlier.
    Accessibility,
    /// macOS 27.0 to 27.2.
    DeviceControl,
    /// macOS 27.3 and later.
    ProtectionOverride,
}

impl AccessibilityPane {
    /// The list used by a macOS version. An unreadable version maps to the
    /// newest list, whose instructions also say what older versions call it.
    pub fn for_macos(version: Option<Version>) -> Self {
        match version {
            Some(v) if v < Version::new(27, 0, 0) => Self::Accessibility,
            Some(v) if v < Version::new(27, 3, 0) => Self::DeviceControl,
            _ => Self::ProtectionOverride,
        }
    }

    /// The list's name in System Settings → Privacy & Security.
    pub fn name(self) -> &'static str {
        match self {
            Self::Accessibility => "Accessibility",
            Self::DeviceControl => "Device Control and Data Access",
            Self::ProtectionOverride => "System & App Protection Override",
        }
    }

    /// What to do in the list, beyond adding kanatad. Empty when adding it is
    /// all there is.
    pub fn note(self) -> &'static str {
        match self {
            Self::Accessibility => "",
            Self::DeviceControl => " (called Accessibility before macOS 27)",
            Self::ProtectionOverride => {
                " (called Accessibility before macOS 27; the list still named \
                 Accessibility is only for assistive apps). If macOS offers a choice, pick \
                 Override System Protections, not Choose Apps"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_follows_the_macos_version() {
        use AccessibilityPane::{Accessibility, DeviceControl, ProtectionOverride};
        for (version, expected) in [
            (Some(Version::new(15, 7, 0)), Accessibility),
            (Some(Version::new(26, 5, 1)), Accessibility),
            (Some(Version::new(27, 0, 0)), DeviceControl),
            (Some(Version::new(27, 2, 1)), DeviceControl),
            (Some(Version::new(27, 3, 0)), ProtectionOverride),
            (Some(Version::new(28, 0, 0)), ProtectionOverride),
            (None, ProtectionOverride),
        ] {
            assert_eq!(AccessibilityPane::for_macos(version), expected);
        }
    }

    #[test]
    fn only_the_split_list_mentions_the_override_choice() {
        assert!(AccessibilityPane::ProtectionOverride
            .note()
            .contains("Override System Protections"));
        assert!(!AccessibilityPane::DeviceControl.note().contains("Override"));
        assert!(AccessibilityPane::Accessibility.note().is_empty());
    }
}
