//! macOS TCC permission *status* for kanatad, read from the daemon's own
//! grant (SPEC §9, §11 [VERIFY]).
//!
//! The grants that govern kanata's device access attach to the **supervising
//! daemon** (kanatad is the TCC responsible process for its kanata child —
//! SPEC §2 [HARD, verified]), so the doctor — which runs in-process in
//! kanatad — reads kanatad's own grant here. These are the same public
//! per-process APIs a foreground remapper (e.g. Thaw) uses on itself;
//! crucially they ask the OS "does the *calling* process hold this grant?"
//! and do **not** read the SIP-protected TCC.db.
//!
//! HW-verified 2026-07-17/18 (docs/HW-TESTS.md #19): reads are accurate from
//! the daemon context but launch-cached per process, so the doctor calls
//! these from a freshly spawned probe child (`kanatad tcc-status`) for live
//! status. TCC semantics captured on HW: an explicit deny record and a
//! stale (pre-update) record both read `Denied`; **no record at all** reads
//! `Granted` for Input Monitoring (allow-unless-denied for the root daemon)
//! but not-trusted for Accessibility. The prompting *request* APIs
//! (`IOHIDRequestAccess`/`AXIsProcessTrustedWithOptions`) were removed after
//! HW showed they register nothing from the system context.
//!
//! All `unsafe` in the daemon lives under this module (CLAUDE.md, SPEC §14).

use core_foundation::base::TCFType;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::CFString;
use core_foundation_sys::dictionary::CFDictionaryRef;
use core_foundation_sys::string::CFStringRef;

/// The result of an `IOHIDCheckAccess` query (`IOHIDAccessType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessStatus {
    /// The grant is present (`kIOHIDAccessTypeGranted`).
    Granted,
    /// The grant was explicitly denied (`kIOHIDAccessTypeDenied`).
    Denied,
    /// Not yet determined (`kIOHIDAccessTypeUnknown`) — never requested, or
    /// the daemon context can't resolve it.
    Unknown,
}

/// Wire form for the `kanatad tcc-status` probe (`granted`/`denied`/
/// `unknown`); [`std::str::FromStr`] is the inverse.
impl std::fmt::Display for AccessStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            AccessStatus::Granted => "granted",
            AccessStatus::Denied => "denied",
            AccessStatus::Unknown => "unknown",
        })
    }
}

impl std::str::FromStr for AccessStatus {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "granted" => Ok(AccessStatus::Granted),
            "denied" => Ok(AccessStatus::Denied),
            "unknown" => Ok(AccessStatus::Unknown),
            _ => Err(()),
        }
    }
}

/// The Accessibility permission, including the partial form macOS 27.3 added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessibilityAccess {
    /// Trusted for every app.
    Full,
    /// Trusted only for apps the user chose ("Choose Apps").
    Limited,
    /// Not trusted.
    Denied,
}

/// Wire form for the `kanatad tcc-status` probe (`full`/`limited`/`denied`);
/// [`std::str::FromStr`] is the inverse.
impl std::fmt::Display for AccessibilityAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            AccessibilityAccess::Full => "full",
            AccessibilityAccess::Limited => "limited",
            AccessibilityAccess::Denied => "denied",
        })
    }
}

impl std::str::FromStr for AccessibilityAccess {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "full" => Ok(AccessibilityAccess::Full),
            "limited" => Ok(AccessibilityAccess::Limited),
            "denied" => Ok(AccessibilityAccess::Denied),
            _ => Err(()),
        }
    }
}

// IOHIDRequestType (IOKit/hid/IOHIDLib.h): the access we care about is the
// ability to *listen* to HID events (Input Monitoring).
const K_IOHID_REQUEST_TYPE_LISTEN_EVENT: u32 = 1;

// IOHIDAccessType (IOKit/hid/IOHIDLib.h).
const K_IOHID_ACCESS_TYPE_GRANTED: u32 = 0;
const K_IOHID_ACCESS_TYPE_DENIED: u32 = 1;

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOHIDCheckAccess(request_type: u32) -> u32;
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    // Apple's `Boolean` is an unsigned char; model it as u8 and compare != 0.
    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> u8;
}

/// The calling process's Input Monitoring (listen-event) grant.
pub fn input_monitoring_access() -> AccessStatus {
    // SAFETY: `IOHIDCheckAccess` is a pure query with no pointer arguments;
    // it returns an `IOHIDAccessType` enum value. Safe to call from any
    // thread.
    let raw = unsafe { IOHIDCheckAccess(K_IOHID_REQUEST_TYPE_LISTEN_EVENT) };
    match raw {
        K_IOHID_ACCESS_TYPE_GRANTED => AccessStatus::Granted,
        K_IOHID_ACCESS_TYPE_DENIED => AccessStatus::Denied,
        // kIOHIDAccessTypeUnknown (2) and any future value.
        _ => AccessStatus::Unknown,
    }
}

/// How much the calling process may control through Accessibility. Never
/// prompts, so it is safe to poll from the doctor.
///
/// From macOS 27.3 the user can limit the permission to chosen apps, and
/// `AXIsProcessTrusted` returns true for that too (HIServices/AXUIElement.h).
/// The two constants that ask about *all* apps exist only from 27.3, so they
/// are looked up at run time; without them, trusted means trusted for all.
pub fn accessibility_access() -> AccessibilityAccess {
    // SAFETY: `AXIsProcessTrusted` takes no arguments and only reads the
    // calling process's trust state; it never prompts.
    if unsafe { AXIsProcessTrusted() } == 0 {
        return AccessibilityAccess::Denied;
    }
    match trusted_for_all_apps() {
        Some(false) => AccessibilityAccess::Limited,
        Some(true) | None => AccessibilityAccess::Full,
    }
}

/// Whether the calling process is trusted for every app. `None` before macOS
/// 27.3, where the question does not exist.
fn trusted_for_all_apps() -> Option<bool> {
    let key = cfstring_constant(c"kAXTrustedCheckOptionTargetBundleIdentifier")?;
    let all_apps = cfstring_constant(c"kAXTrustedCheckTargetAllApplications")?;
    let options = CFDictionary::from_CFType_pairs(&[(key, all_apps)]);
    // SAFETY: `options` is a valid CFDictionary that outlives the call, and it
    // omits `kAXTrustedCheckOptionPrompt`, so no dialog is shown.
    Some(unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef()) } != 0)
}

/// The value of an exported `CFStringRef` constant, or `None` when this macOS
/// version does not have it.
fn cfstring_constant(symbol: &std::ffi::CStr) -> Option<CFString> {
    // SAFETY: `symbol` is NUL-terminated, and `RTLD_DEFAULT` searches the
    // images already loaded (ApplicationServices is linked above).
    let address = unsafe { libc::dlsym(libc::RTLD_DEFAULT, symbol.as_ptr()) };
    if address.is_null() {
        return None;
    }
    // SAFETY: callers pass only names that the SDK declares as `CFStringRef`,
    // so a non-null address points at an initialized `CFStringRef`.
    let value = unsafe { *address.cast::<CFStringRef>() };
    if value.is_null() {
        return None;
    }
    // SAFETY: `value` is a valid framework-owned string; the get rule retains
    // it for the returned wrapper.
    Some(unsafe { CFString::wrap_under_get_rule(value) })
}
