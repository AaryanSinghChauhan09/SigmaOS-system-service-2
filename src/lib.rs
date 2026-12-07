// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-system-service-2: service lifecycle operations.
//!
//! Wraps `systemctl` lifecycle verbs (start/stop/restart/reload/
//! enable/disable/mask/unmask) with:
//! - dry-run argv preview (`--dry-run`)
//! - precondition checks (is-active/is-enabled parsing)
//! - post-op verification (poll is-active until timeout)
//! - structured OpResult reporting
//!
//! Env: SIGMAOS_SYSTEMCTL (default "systemctl"),
//!      SIGMAOS_VERIFY_TIMEOUT_MS (default 10000).

use std::process::Command;
use std::time::{Duration, Instant};

fn systemctl() -> String {
    std::env::var("SIGMAOS_SYSTEMCTL").unwrap_or_else(|_| "systemctl".into())
}

fn run(args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new(systemctl()).args(args).output()
}

/// Lifecycle verb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Start,
    Stop,
    Restart,
    Reload,
    ReloadOrRestart,
    Enable,
    Disable,
    Mask,
    Unmask,
    TryRestart,
    TryReloadOrRestart,
}

impl Op {
    /// systemctl verb string.
    pub fn verb(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Restart => "restart",
            Self::Reload => "reload",
            Self::ReloadOrRestart => "reload-or-restart",
            Self::Enable => "enable",
            Self::Disable => "disable",
            Self::Mask => "mask",
            Self::Unmask => "unmask",
            Self::TryRestart => "try-restart",
            Self::TryReloadOrRestart => "try-reload-or-restart",
        }
    }
    /// Whether this op needs the unit to be active afterwards.
    pub fn expects_active(self) -> bool {
        matches!(
            self,
            Self::Start
                | Self::Restart
                | Self::ReloadOrRestart
                | Self::TryRestart
                | Self::TryReloadOrRestart
        )
    }
    /// Parse from CLI name.
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "start" => Self::Start,
            "stop" => Self::Stop,
            "restart" => Self::Restart,
            "reload" => Self::Reload,
            "reload-or-restart" => Self::ReloadOrRestart,
            "enable" => Self::Enable,
            "disable" => Self::Disable,
            "mask" => Self::Mask,
            "unmask" => Self::Unmask,
            "try-restart" => Self::TryRestart,
            "try-reload-or-restart" => Self::TryReloadOrRestart,
            _ => return None,
        })
    }
}

/// Result of a lifecycle operation.
#[derive(Debug)]
pub struct OpResult {
    pub op: Op,
    pub unit: String,
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    /// Verified active state after op (None if not checked).
    pub verified_active: Option<bool>,
}

/// `systemctl is-active` → normalized state string.
/// is-active exits nonzero for non-active states; stdout still holds
/// the state word, so read stdout regardless of exit status.
pub fn is_active(unit: &str) -> Option<String> {
    let out = run(&["is-active", unit]).ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// `systemctl is-enabled` → normalized state (same exit-status caveat).
pub fn is_enabled(unit: &str) -> Option<String> {
    let out = run(&["is-enabled", unit]).ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// `systemctl is-failed`.
pub fn is_failed(unit: &str) -> bool {
    run(&["is-failed", unit])
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Build argv for an op (for dry-run / audit).
pub fn op_argv(op: Op, unit: &str) -> Vec<String> {
    vec![systemctl(), op.verb().to_string(), unit.to_string()]
}

/// Execute a lifecycle op, then verify state if applicable.
pub fn run_op(op: Op, unit: &str, dry_run: bool) -> OpResult {
    if dry_run {
        return OpResult {
            op,
            unit: unit.to_string(),
            success: true,
            stdout: op_argv(op, unit).join(" "),
            stderr: String::new(),
            verified_active: None,
        };
    }
    match run(&[op.verb(), unit]) {
        Ok(out) => {
            let success = out.status.success();
            let stdout = String::from_utf8_lossy(&out.stdout).to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).to_string();
            let verified_active = if success && op.expects_active() {
                Some(verify_active(
                    unit,
                    Duration::from_millis(
                        std::env::var("SIGMAOS_VERIFY_TIMEOUT_MS")
                            .ok()
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(10_000),
                    ),
                ))
            } else {
                None
            };
            OpResult {
                op,
                unit: unit.to_string(),
                success,
                stdout,
                stderr,
                verified_active,
            }
        }
        Err(e) => OpResult {
            op,
            unit: unit.to_string(),
            success: false,
            stdout: String::new(),
            stderr: e.to_string(),
            verified_active: None,
        },
    }
}

/// Poll `is-active` until "active" or timeout.
pub fn verify_active(unit: &str, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if is_active(unit).as_deref() == Some("active") {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Check whether an op is safe to run given current state.
/// Returns Err(reason) if the op is a no-op or invalid.
pub fn precheck(op: Op, unit: &str) -> Result<(), String> {
    let state = is_active(unit).unwrap_or_else(|| "unknown".into());
    let enabled = is_enabled(unit).unwrap_or_else(|| "unknown".into());
    match op {
        Op::Start if state == "active" => Err(format!("{unit} already active")),
        Op::Stop if state != "active" => Err(format!("{unit} not active (state={state})")),
        Op::Restart if state != "active" => Err(format!(
            "{unit} not active; use start instead (state={state})"
        )),
        Op::Reload if state != "active" => {
            Err(format!("{unit} not active; cannot reload (state={state})"))
        }
        Op::Enable if enabled == "enabled" => Err(format!("{unit} already enabled")),
        Op::Disable if enabled == "disabled" => Err(format!("{unit} already disabled")),
        Op::Mask if enabled == "masked" => Err(format!("{unit} already masked")),
        Op::Unmask if enabled != "masked" && enabled != "masked-runtime" => {
            Err(format!("{unit} not masked (enabled={enabled})"))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn op_verbs() {
        assert_eq!(Op::Start.verb(), "start");
        assert_eq!(Op::ReloadOrRestart.verb(), "reload-or-restart");
        assert_eq!(Op::parse("try-restart"), Some(Op::TryRestart));
        assert_eq!(Op::parse("bogus"), None);
    }

    #[test]
    fn argv_shape() {
        let argv = op_argv(Op::Restart, "dbus.service");
        assert_eq!(argv.len(), 3);
        assert!(argv[1] == "restart");
        assert!(argv[2] == "dbus.service");
    }

    #[test]
    fn dry_run_no_side_effects() {
        let r = run_op(Op::Stop, "definitely-not-a-real-unit-xyz", true);
        assert!(r.success);
        assert!(r.stdout.contains("stop"));
        assert!(r.verified_active.is_none());
    }

    #[test]
    fn expects_active_flags() {
        assert!(Op::Start.expects_active());
        assert!(Op::Restart.expects_active());
        assert!(!Op::Stop.expects_active());
        assert!(!Op::Enable.expects_active());
    }
}
