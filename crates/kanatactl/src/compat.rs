//! Resolves an unknown `driver version` check with the newest published
//! compatibility table (SPEC §2, §9). This runs in the CLI, as the user: the
//! root daemon never uses the network.

use std::process::Stdio;

use anyhow::{anyhow, bail, Context, Result};
use kanatabar_core::compat::{Table, TABLE_URL, UNKNOWN};
use kanatabar_core::doctor::checks;
use kanatabar_core::ipc::DoctorCheck;
use kanatabar_core::kanata::{parse_version, Version};
use tokio::process::Command;

/// If the daemon's embedded table could not judge the installed versions,
/// download the newest one and judge again. `kanata` is the version the daemon
/// reported. On failure the check stays unknown and says why.
pub async fn resolve_unknown(checks: &mut [DoctorCheck], kanata: Option<&str>) {
    let Some(check) = checks
        .iter_mut()
        .find(|c| c.name == checks::DRIVER_VERSION && c.detail.starts_with(UNKNOWN))
    else {
        return;
    };
    let (Some(kanata), Some(driver)) = (kanata.and_then(parse_version), driver_version().await)
    else {
        return;
    };
    apply(check, kanata, driver, download().await);
}

fn apply(check: &mut DoctorCheck, kanata: Version, driver: Version, table: Result<Table>) {
    match table {
        Ok(table) if table.covers(kanata, driver) => {
            *check = table.check(Some(kanata), Some(driver));
        }
        Ok(_) => check.detail.push_str(", nor in the newest published one"),
        Err(err) => check
            .detail
            .push_str(&format!("; downloading the newest one failed: {err:#}")),
    }
}

async fn download() -> Result<Table> {
    let body = stdout_of(Command::new("/usr/bin/curl").args([
        "--silent",
        "--show-error",
        "--fail",
        "--proto",
        "=https",
        "--max-time",
        "5",
        "--max-filesize",
        "1048576",
        TABLE_URL,
    ]))
    .await?;
    Table::parse(&body).map_err(|err| anyhow!(err))
}

async fn driver_version() -> Option<Version> {
    let mut plutil = Command::new("/usr/bin/plutil");
    plutil
        .args(["-extract", "CFBundleShortVersionString", "raw", "-o", "-"])
        .arg(kanatabar_core::vhidd::VHIDD_INFO_PLIST);
    parse_version(&stdout_of(&mut plutil).await.ok()?)
}

async fn stdout_of(command: &mut Command) -> Result<String> {
    let output = command
        .stdin(Stdio::null())
        .output()
        .await
        .context("could not start the command")?;
    if !output.status.success() {
        bail!("{}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const KANATA: Version = Version::new(99, 0, 0);
    const DRIVER: Version = Version::new(6, 2, 0);

    fn resolved_with(table: Result<Table>) -> DoctorCheck {
        let mut check = Table::embedded().check(Some(KANATA), Some(DRIVER));
        assert!(check.detail.starts_with(UNKNOWN));
        apply(&mut check, KANATA, DRIVER, table);
        check
    }

    #[test]
    fn a_newer_table_turns_unknown_into_a_verdict() {
        let newer = r#"{"schema":1,
            "kanata":{"99.0.0":{"protocol":50,"driver":"98.0.0"}},
            "driver":{"6.2.0":5,"98.0.0":50}}"#;
        let check = resolved_with(Ok(Table::parse(newer).unwrap()));
        assert!(!check.ok);
        assert!(check.fix_hint.unwrap().contains("v98.0.0"));
    }

    #[test]
    fn without_a_usable_table_the_check_stays_unknown() {
        for table in [Ok(Table::embedded()), Err(anyhow!("offline"))] {
            let check = resolved_with(table);
            assert!(check.ok);
            assert!(check.detail.starts_with(UNKNOWN));
        }
    }
}
