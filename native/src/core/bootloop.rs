//! Magisk Lambda tiered anti-bootloop protection: boot tracing, decision, reports.
//! The decision logic itself lives in the pure `lambda` crate.

use crate::consts::{
    BOOT_TRACE, BOOT_TRACE_PREV, HEALTHY_MODULES, LAMBDA_DIR, LOGFILE, MODULEROOT,
    PROTECTION_MARKER, REPORTS_DIR, TIER1_DONE,
};
use crate::daemon::MagiskD;
use crate::ffi::DbEntryKey;
use crate::thread::ThreadPool;
use base::const_format::concatcp;
use base::{error, info, libc, warn};
use lambda::{
    Culprit, ModuleState, Tier, compute_suspects, decide_tier, likely_culprit, parse_healthy,
    next_report_name, report_needed, reports_to_prune, serialize_healthy, tier1_targets, trace_line,
    trace_stage,
};
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::Path;

const PSTORE_DIR: &str = "/sys/fs/pstore";
const NEW_MARKER: &str = "new";
// Retry for up to 10 minutes after boot-complete
const NOTIFY_ATTEMPTS: u32 = 40;
const NOTIFY_RETRY_DELAY: std::time::Duration = std::time::Duration::from_secs(15);

fn ensure_lambda_dir() {
    if let Err(e) = fs::create_dir_all(LAMBDA_DIR) {
        error!("lambda: cannot create {LAMBDA_DIR}: {e}");
    }
}

fn boottime_ms() -> u64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut ts) };
    ts.tv_sec as u64 * 1000 + ts.tv_nsec as u64 / 1_000_000
}

/// Append one event to the current boot trace and flush it to disk immediately,
/// so that it survives a hard reboot right after.
pub fn boot_trace(subject: &str, stage: &str, blocking: bool, event: &str) {
    let line = trace_line(boottime_ms(), subject, trace_stage(stage, blocking), event);
    let res = OpenOptions::new()
        .create(true)
        .append(true)
        .open(BOOT_TRACE)
        .and_then(|mut f| {
            f.write_all(line.as_bytes())?;
            f.sync_data()
        });
    if let Err(e) = res {
        warn!("lambda: boot trace failed: {e}");
    }
}

/// Keep the trace of the previous boot and start a fresh one.
fn rotate_trace() {
    ensure_lambda_dir();
    if Path::new(BOOT_TRACE).exists() {
        fs::rename(BOOT_TRACE, BOOT_TRACE_PREV).ok();
    } else {
        fs::remove_file(BOOT_TRACE_PREV).ok();
    }
}

fn read_version_code(module_dir: &Path) -> i64 {
    fs::read_to_string(module_dir.join("module.prop"))
        .ok()
        .and_then(|props| {
            props.lines().find_map(|l| {
                l.strip_prefix("versionCode=")
                    .and_then(|v| v.trim().parse().ok())
            })
        })
        .unwrap_or(-1)
}

/// Installed modules (excluding the ones pending removal).
fn current_modules() -> Vec<ModuleState> {
    let Ok(entries) = fs::read_dir(MODULEROOT) else {
        return Vec::new();
    };
    let mut mods: Vec<ModuleState> = entries
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter_map(|e| {
            let id = e.file_name().into_string().ok()?;
            if id == ".core" {
                return None;
            }
            let dir = e.path();
            if dir.join("remove").exists() {
                return None;
            }
            Some(ModuleState {
                version_code: read_version_code(&dir),
                enabled: !dir.join("disable").exists(),
                id,
            })
        })
        .collect();
    mods.sort_by(|a, b| a.id.cmp(&b.id));
    mods
}

fn mark_disabled_by_protection(id: &str) {
    let dir = Path::new(MODULEROOT).join(id);
    for name in ["disable", PROTECTION_MARKER] {
        if let Err(e) = File::create(dir.join(name)) {
            error!("lambda: cannot mark {id} as disabled: {e}");
        }
    }
}

fn existing_reports() -> Vec<String> {
    fs::read_dir(REPORTS_DIR)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default()
}

fn report_name() -> String {
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&now, &mut tm) };
    let timestamp = format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    );
    next_report_name(&existing_reports(), &timestamp)
}

fn copy_dir_flat(src: &Path, dst: &Path) {
    let Ok(entries) = fs::read_dir(src) else {
        return;
    };
    if fs::create_dir_all(dst).is_err() {
        return;
    }
    for e in entries.flatten() {
        if e.file_type().map(|t| t.is_file()).unwrap_or(false) {
            fs::copy(e.path(), dst.join(e.file_name())).ok();
        }
    }
}

struct Report<'a> {
    tier: Tier,
    boot_count: i32,
    manual: bool,
    culprit: &'a Culprit,
    disabled: &'a [String],
    suspects: &'a [String],
    healthy_present: bool,
    modules: &'a [ModuleState],
}

fn write_report(r: &Report, keep: i32) {
    let name = report_name();
    let dir = Path::new(REPORTS_DIR).join(&name);
    if let Err(e) = fs::create_dir_all(&dir) {
        error!("lambda: cannot create report {name}: {e}");
        return;
    }

    let culprit = match r.culprit {
        Culprit::Mount => "mount".to_string(),
        Culprit::Module(id) => id.clone(),
        Culprit::Unknown => "unknown".to_string(),
    };
    let mut summary = String::new();
    let tier = if r.tier == Tier::DisableAll { 2 } else { 1 };
    let _ = writeln!(summary, "tier={tier}");
    let _ = writeln!(summary, "boot_count={}", r.boot_count);
    let reason = if r.manual { "manual" } else { "bootloop" };
    let _ = writeln!(summary, "reason={reason}");
    let _ = writeln!(summary, "culprit={culprit}");
    let _ = writeln!(summary, "disabled={}", r.disabled.join(","));
    let _ = writeln!(summary, "suspects={}", r.suspects.join(","));
    let healthy = if r.healthy_present { "present" } else { "missing" };
    let _ = writeln!(summary, "healthy_list={healthy}");
    let _ = writeln!(summary, "zygisk_disabled={}", (tier == 2) as u8);
    fs::write(dir.join("summary.prop"), summary).ok();
    fs::write(dir.join("modules.txt"), serialize_healthy(r.modules)).ok();
    fs::copy(BOOT_TRACE_PREV, dir.join("boot_trace")).ok();
    fs::copy(concatcp!(LOGFILE, ".bak"), dir.join("magisk.log")).ok();
    copy_dir_flat(Path::new(PSTORE_DIR), &dir.join("pstore"));
    File::create(dir.join(NEW_MARKER)).ok();
    info!("lambda: bootloop report saved as {name} (tier {tier}, culprit {culprit})");

    // Rotate old reports
    for old in reports_to_prune(&existing_reports(), keep.max(1) as usize) {
        fs::remove_dir_all(Path::new(REPORTS_DIR).join(old)).ok();
    }
}

impl MagiskD {
    /// Called at post-fs-data. Returns the tier applied for this boot.
    /// `boot_cnt` is the number of consecutive failed boots before this one.
    pub fn lambda_bootloop_protection(&self, boot_cnt: i32, manual: bool) -> Tier {
        rotate_trace();

        let enabled = self.get_db_setting(DbEntryKey::LambdaAblEnabled) != 0;
        let t1 = self.get_db_setting(DbEntryKey::LambdaAblTier1);
        let t2 = self.get_db_setting(DbEntryKey::LambdaAblTier2);
        let keep = self.get_db_setting(DbEntryKey::LambdaAblReports);

        let modules = current_modules();
        let healthy = fs::read_to_string(HEALTHY_MODULES)
            .ok()
            .and_then(|c| parse_healthy(&c));
        let suspects = compute_suspects(healthy.as_deref(), &modules);
        let culprit = fs::read_to_string(BOOT_TRACE_PREV)
            .map(|t| likely_culprit(&t))
            .unwrap_or(Culprit::Unknown);
        let targets = tier1_targets(&suspects, &culprit, &modules);
        let tier1_done = Path::new(TIER1_DONE).exists();

        let tier = decide_tier(
            boot_cnt,
            t1,
            t2,
            enabled,
            manual,
            !targets.is_empty(),
            tier1_done,
        );
        if tier == Tier::None {
            return tier;
        }

        let disabled: Vec<String> = match tier {
            Tier::DisableSuspects => {
                info!("* Lambda protection: disabling suspect modules");
                File::create(TIER1_DONE).ok();
                targets
            }
            _ => {
                info!("* Lambda protection: disabling all modules");
                modules
                    .iter()
                    .filter(|m| m.enabled)
                    .map(|m| m.id.clone())
                    .collect()
            }
        };
        for id in &disabled {
            mark_disabled_by_protection(id);
        }

        if !report_needed(tier, manual, disabled.len()) {
            info!("lambda: still failing to boot, nothing left to disable");
            return tier;
        }
        write_report(
            &Report {
                tier,
                boot_count: boot_cnt,
                manual,
                culprit: &culprit,
                disabled: &disabled,
                suspects: &suspects,
                healthy_present: healthy.is_some(),
                modules: &modules,
            },
            keep,
        );
        tier
    }

    /// Called at boot-complete: the current module set is known to boot.
    pub fn lambda_boot_complete(&self) {
        ensure_lambda_dir();
        fs::remove_file(TIER1_DONE).ok();
        if let Err(e) = fs::write(HEALTHY_MODULES, serialize_healthy(&current_modules())) {
            error!("lambda: cannot write healthy module list: {e}");
        }

        // Notify the app about reports it has not seen yet
        let Ok(entries) = fs::read_dir(REPORTS_DIR) else {
            return;
        };
        let mut pending: Vec<String> = entries
            .flatten()
            .filter(|e| e.path().join(NEW_MARKER).exists())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        pending.sort();
        if let Some(latest) = pending.last() {
            let dir = Path::new(REPORTS_DIR).join(latest);
            let count = fs::read_to_string(dir.join("summary.prop"))
                .ok()
                .and_then(|s| {
                    s.lines()
                        .find_map(|l| l.strip_prefix("disabled=").map(|v| v.to_string()))
                })
                .map(|v| v.split(',').filter(|s| !s.is_empty()).count() as i32)
                .unwrap_or(0);
            let latest = latest.clone();
            // At boot-complete the user may not have unlocked the device yet (file-based
            // encryption): the app cannot answer until then, so keep retrying in the background.
            ThreadPool::exec_task(move || {
                for attempt in 0..NOTIFY_ATTEMPTS {
                    if attempt > 0 {
                        std::thread::sleep(NOTIFY_RETRY_DELAY);
                    }
                    if MagiskD::get().notify_bootloop_report(&latest, count) {
                        for name in &pending {
                            fs::remove_file(Path::new(REPORTS_DIR).join(name).join(NEW_MARKER))
                                .ok();
                        }
                        return;
                    }
                }
                warn!("lambda: could not notify the app about bootloop report {latest}");
            });
        }
    }
}
