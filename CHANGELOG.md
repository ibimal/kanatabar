# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.1.1] - 2026-12-29

**KanataBar now guides you to the right permission list on macOS 27.** After you
update, remove `kanatad` from Input Monitoring and System & App Protection
Override, then add `/usr/local/bin/kanatad` to both again. On macOS 26 and
earlier, the second list is Accessibility. Remapping stays off until you do.

### Fixed

- `kanatactl doctor`, the Setup Assistant and the Degraded message now send you
  to the right permission list on macOS 27. macOS 27.3 moved kanatad's
  Accessibility permission to System & App Protection Override; the list still
  named Accessibility is only for assistive apps.
- `doctor` no longer passes when macOS 27.3 limits kanatad's permission to
  chosen apps. It now asks you to pick Override System Protections instead.

### Changed

- The Setup Assistant's two permission steps are shorter.

## [1.1.0] - 2026-12-28

**KanataBar now detects when your Karabiner driver does not work with your
kanata.** If remapping stopped after you upgraded to kanata 1.13, install
driver v8.0.0 and restart your Mac. kanata's own 1.13.0 release notes name
v6.2.0, which does not work with it.

### Added

- `kanatactl doctor` and the Setup Assistant now detect a Karabiner driver that
  does not work with the installed kanata, and doctor names the driver version
  to install. kanata 1.13 needs driver v8.0.0; kanata 1.10 to 1.12 use v6.2.0.
- The compatibility table is generated from kanata's and the driver's own
  sources. When it does not list your versions, `kanatactl doctor` downloads the
  newest table; `--offline` disables that.

### Fixed

- `doctor` and `status --json` kept showing the old kanata version after
  `brew upgrade kanata`. The version is now read each time kanata starts.
- The Degraded message for an unreachable virtual keyboard no longer sends you
  to kanata's release notes. It points to `kanatactl doctor`, and says when to
  restart your Mac instead.

### Security

- Updated `tokio`, `serde_json`, `url`, `cookie` and `pin-project-lite` to clear
  six published advisories and a yanked version. The two `serde_json` `RawValue`
  advisories did not affect KanataBar, which does not enable that feature. A
  seventh advisory, in `tao`, affects only Linux and BSD and is recorded as an
  exception.

## [1.0.3] - 2026-07-27

**`brew upgrade` no longer deletes your presets.** If you upgraded to 1.0.1 or
1.0.2 and found KanataBar back in passthrough with an empty preset list, this
is why — and this release stops it.

### Fixed

- Every `brew upgrade` wiped `/Library/Application Support/KanataBar`
  (`config.toml` with all your presets, `backups/`, `state.json`) and
  `/Library/Logs/KanataBar`. Homebrew runs a cask's uninstall stanza before
  laying down the new version, and ours called `kanatactl uninstall`, which
  removed both directories. `kanatactl uninstall` now keeps them and prints
  what it kept.
- `kanatactl uninstall --purge` is the full removal, and the cask gained a
  `zap` stanza, so `brew uninstall --zap --cask kanatabar` still leaves
  nothing behind. Plain `brew uninstall` now also leaves your presets, which
  is Homebrew's normal uninstall/zap split.

Note: the upgrade *to* 1.0.3 still runs the old destructive uninstall — the
`kanatactl` on disk at that moment is the old one. Back up `config.toml`
before upgrading; from 1.0.3 onward it is safe.

## [1.0.2] - 2026-07-27

Follow-on to 1.0.1: the setup path now finishes the job it describes.

### Changed

- `kanatactl preset add` now applies the preset when KanataBar is idle in
  passthrough, instead of only registering it. The Setup Assistant offers that
  command under "add it as a preset to start remapping", but nothing started
  remapping until you also found the tray's preset menu. Adding a preset while
  another is already running is unchanged — it only persists. A first preset
  whose `.kbd` fails `kanata --check` stays registered and the error says so.

## [1.0.1] - 2026-07-27

Preset persistence fix, from a user report: a preset picked in the menu bar
worked immediately but was forgotten on reboot.

### Fixed

- Preset selection did not survive a reboot. The daemon picks its startup
  preset from the `autostart` flag in `config.toml`, but the tray's only preset
  gesture is `SwitchPreset`, which never wrote that flag — and no tray UI set
  it, so a tray-only user came back to the passthrough safe config on every
  boot. `SwitchPreset` now marks the preset it switches to as the autostart
  pick (clearing the flag elsewhere); `kanatactl autostart off` is the explicit
  opt-out.
- `state.json` was never written under launchd: `--state-dir` has no default,
  and the launchd job runs a bare `kanatad run`, so persistence silently
  no-op'd in production. It now defaults to the support dir. This also revives
  the §6.1b orphan sweep, which reads the persisted pid to kill a kanata left
  behind by a `kill -9`'d daemon and was therefore dead code on installed
  systems.
- Homebrew cask: after a manual `sudo kanatactl uninstall`, every
  `brew upgrade`/`install`/`uninstall` failed with "uninstall script
  /usr/local/bin/kanatactl does not exist". The cask's uninstall now runs via
  `/bin/sh` with an existence guard. (Fixed directly in the tap for 1.0.0;
  the template fix here covers future releases.)

## [1.0.0] - 2026-07-19

The validated 0.2.1, promoted. KanataBar is feature-complete per its spec:
supervision, health, presets, the menu-bar app with native Devices / Health
Check / Setup Assistant windows, live permission status with self-healing
recovery, and clean install/uninstall. Both Homebrew paths (upgrade and clean
install) are verified on a second machine; the full hardware runbook
(docs/HW-TESTS.md) is green on macOS 26.5 with kanata 1.12.0. Earlier macOS
versions (the cask floor is Ventura) are untested — reports welcome.

No code changes from 0.2.1.

## [0.2.1] - 2026-07-19

### Fixed

- Setup Assistant: while the daemon was degraded on a permission denial, the
  wizard stayed pinned on the "Grant Input Monitoring" step even after that
  permission was granted, instead of advancing to the still-missing
  Accessibility step (hit on a real `brew upgrade`: an update invalidates both
  grants, and re-granting the first one didn't move the wizard forward). The
  live permission checks now take precedence; the degraded-state mapping is
  only a fallback when no check is failing.
- The Setup Assistant's completion suggestion for an existing
  `~/.config/kanata/config.kbd` now proposes the preset name `main` instead of
  `config` (matching the CLI's suggestion), so the command reads naturally.

## [0.2.0] - 2026-07-18

### Added

- **Native windows** (Phase 12): **Devices…** (live hotplug refresh),
  **Health Check…** (every doctor check with details and fix hints; "Copy
  report" carries the `doctor --json` bug-report bundle; setup-class failures
  delegate to the Setup Assistant), and **Setup Assistant…** (auto-opens while
  setup is incomplete, live re-check ~2 s, sudo steps are copyable text only).
  Menu renames: "Setup Wizard…" → "Setup Assistant…", "Run Doctor" →
  "Health Check…".
- **Real permission checks, read live.** `doctor` now reads kanatad's own
  Input Monitoring (`IOHIDCheckAccess`) and Accessibility
  (`AXIsProcessTrusted`) grants — as two separate checks — via a fresh probe
  child, so status is live: toggle the permission in System Settings and the
  check (and the Setup Assistant step) flips within seconds. Previously the
  check was informational-only ("TCC is unreadable").
- **Self-healing permission recovery.** While degraded on a TCC denial, the
  supervisor polls the grant every 3 s and restarts kanata automatically the
  moment both permissions are granted — no commands, no daemon restart.
- **Shell completions** for `kanatactl` (bash/zsh/fish): installed into each
  shell's standard lookup dir by `kanatactl install`, or printed with
  `kanatactl completions <shell>`.
- The Setup Assistant's completion panel shows the suggested
  `kanatactl preset add` as a click-to-copy chip with a `~`-abbreviated path.

### Changed

- `doctor` grew from 12 to 13 checks (`accessibility` is new, and
  `input monitoring` can now genuinely fail). Check labels in the Health
  Check window render in sentence case; wire names are unchanged.
- The Health Check window re-checks every ~2 s while open (like the Setup
  Assistant), so a permission granted or revoked while it's open updates in
  place instead of going stale.

### Fixed

- `kanatactl status | head` (any piped, early-closed output) no longer
  panics with a Broken pipe error; it exits quietly like other CLIs.

## [0.1.3] - 2026-07-16

### Added

- The tray's **Run Doctor** now opens the full report (all checks, details, and
  fix hints) in the default text viewer and names the failing checks in the
  notification — mirroring `kanatactl doctor` instead of a bare failure count.

### Fixed

- The tray **Presets** menu stayed disabled after `kanatactl preset add` until a
  reconnect. Preset changes now emit a `PresetsChanged` event and the tray
  refreshes the list live.
- Cleaned up the empty `preset list` guidance (removed a redundant line; a
  `config.kbd` now suggests the preset name `main`).

## [0.1.2] - 2026-07-16

### Added

- The first-run wizard, once setup is complete, scans `~/.config/kanata` and —
  if no preset is configured — offers the exact `preset add` command for an
  existing config, so onboarding ends ready to remap.

### Changed

- Passthrough (no preset selected) is now labelled as such in `status` and
  `doctor` instead of surfacing the internal `safe.kbd` path. New additive
  `Status.passthrough` field.

## [0.1.1] - 2026-07-16

First-release UX fixes from early-user feedback: the daemon no longer fails
silently, and managing presets and kanata no longer requires hand-editing files.

### Added

- `kanatactl preset add <name> <path.kbd> [--autostart]` and `preset remove
  <name>` — manage presets without hand-editing `config.toml`; populates the
  previously-empty tray Presets menu. Adding refuses a nonexistent `.kbd`.
- `kanatactl config reload` — re-read `config.toml` so hand edits to presets
  take effect without restarting the daemon (`[defaults]` still need a restart).
- `doctor` gains a `config file` check that **fails** on a present-but-broken
  `config.toml`, naming the parse error and the fix.
- Empty `preset list` scans `~/.config/kanata` and prints the exact `preset
  add` command for each existing `.kbd`, so an existing kanata config is
  copy-paste to import.

### Fixed

- A broken `config.toml` is no longer silently discarded (which left presets
  mysteriously empty). It is logged at ERROR and surfaced by `doctor`; the
  daemon still runs on defaults so a typo can't take the keyboard down.
- kanata installed via `cargo install` (`~/.cargo/bin`) or MacPorts
  (`/opt/local/bin`) is now detected: `doctor` names the location and the exact
  `kanata_bin` line to set, instead of an unhelpful "not found". (The daemon
  still never auto-runs a user-writable path as root — the user opts in.)

## [0.1.0] - 2026-07-16

Initial public release. Hardware-verified end-to-end on macOS 26.5 with kanata 1.12.0
(see docs/HW-TESTS.md).

### Added

- `kanatad`: root LaunchDaemon supervising kanata — full state machine
  (Running/Paused/Degraded/…), bounded exponential backoff with crash budget,
  healthy-window reset, graceful shutdown.
- Hotplug re-sync: IOKit device watcher with debounce; a hotplugged keyboard triggers
  exactly one kanata restart.
- Health checks: Karabiner driver preflight, VHID-daemon liveness with 15 s grace,
  sleep/wake re-sync, orphan sweep, kanata TCP layer-change relay.
- Actionable Degraded states with fix hints: driver not activated, Input Monitoring
  denied, device grab conflict, VHID daemon down, kanata binary missing, and more.
- VHID-daemon management: installs a LaunchDaemon for the Karabiner virtual-HID daemon
  when nothing else manages it; detects and defers to Karabiner-Elements or an existing
  community plist.
- Config presets (`config.toml`): validate-before-apply (`kanata --check`),
  last-known-good rollback, autostart preset, path-safety checks.
- `kanatactl` CLI: status/start/stop/restart/pause/resume, watch, preset
  list/switch, config validate/apply, logs, devices, autostart, doctor (`--json` as a
  bug-report bundle), install/uninstall (with `--daemon-only`/`--agent-only`).
- KanataBar menu-bar app: live state + active layer, start/stop/pause/resume, preset
  picker, notifications (crash, degraded, recovery), first-run setup wizard
  (driver install/activation, permissions, service install), single-instance,
  launch-at-login.
- Control plane: UNIX-domain socket with peer-credential auth (uid 0 + console user),
  versioned JSON protocol.
- Clean uninstall: removes every installed path and launchd job, leaves shared
  directories and Karabiner files untouched (audited).

[Unreleased]: https://github.com/ibimal/kanatabar/compare/v1.1.1...HEAD
[1.1.1]: https://github.com/ibimal/kanatabar/releases/tag/v1.1.1
[1.1.0]: https://github.com/ibimal/kanatabar/releases/tag/v1.1.0
[1.0.3]: https://github.com/ibimal/kanatabar/releases/tag/v1.0.3
[1.0.2]: https://github.com/ibimal/kanatabar/releases/tag/v1.0.2
[1.0.1]: https://github.com/ibimal/kanatabar/releases/tag/v1.0.1
[1.0.0]: https://github.com/ibimal/kanatabar/releases/tag/v1.0.0
[0.2.1]: https://github.com/ibimal/kanatabar/releases/tag/v0.2.1
[0.2.0]: https://github.com/ibimal/kanatabar/releases/tag/v0.2.0
[0.1.0]: https://github.com/ibimal/kanatabar/releases/tag/v0.1.0
