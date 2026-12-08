//! Pure decision logic for the Magisk Lambda anti-bootloop protection.
//! This crate only depends on std so it can be unit tested on the host.

use std::collections::HashMap;
use std::fmt::Write;

/// State of an installed module, as seen at boot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleState {
    pub id: String,
    pub version_code: i64,
    pub enabled: bool,
}

/// Serialize the healthy module list: one line per module, `id\tversionCode\t0|1`.
pub fn serialize_healthy(mods: &[ModuleState]) -> String {
    let mut out = String::new();
    for m in mods {
        let _ = writeln!(out, "{}\t{}\t{}", m.id, m.version_code, m.enabled as u8);
    }
    out
}

/// Parse a healthy module list. Invalid lines are ignored.
/// Returns `None` when there is no usable list at all.
pub fn parse_healthy(content: &str) -> Option<Vec<ModuleState>> {
    let mods: Vec<ModuleState> = content
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let id = parts.next()?;
            let version_code = parts.next()?.parse().ok()?;
            let enabled = match parts.next()? {
                "1" => true,
                "0" => false,
                _ => return None,
            };
            if id.is_empty() || parts.next().is_some() {
                return None;
            }
            Some(ModuleState {
                id: id.to_string(),
                version_code,
                enabled,
            })
        })
        .collect();
    if mods.is_empty() { None } else { Some(mods) }
}

/// Modules that are enabled now and were not known as healthy and enabled with the same
/// versionCode at the last successful boot. Without a healthy list, every enabled module
/// is a suspect.
pub fn compute_suspects(healthy: Option<&[ModuleState]>, current: &[ModuleState]) -> Vec<String> {
    let known: Option<HashMap<&str, &ModuleState>> =
        healthy.map(|h| h.iter().map(|m| (m.id.as_str(), m)).collect());
    current
        .iter()
        .filter(|m| m.enabled)
        .filter(|m| match &known {
            None => true,
            Some(known) => match known.get(m.id.as_str()) {
                Some(h) => !h.enabled || h.version_code != m.version_code,
                None => true,
            },
        })
        .map(|m| m.id.clone())
        .collect()
}

/// Modules disabled by tier 1: the suspects, plus the module the boot trace names as the likely
/// cause when it is still enabled (e.g. an old module that breaks after a ROM update).
pub fn tier1_targets(suspects: &[String], culprit: &Culprit, current: &[ModuleState]) -> Vec<String> {
    let mut targets = suspects.to_vec();
    if let Culprit::Module(id) = culprit
        && !targets.contains(id)
        && current.iter().any(|m| m.enabled && &m.id == id)
    {
        targets.push(id.clone());
    }
    targets
}

/// Action taken by the protection for the current boot.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Tier {
    None,
    DisableSuspects,
    DisableAll,
}

/// Decide which protection tier applies to this boot.
///
/// `boot_cnt` is the number of consecutive failed boots before this one. `tier1_done` tells
/// whether tier 1 was already applied during the current series of failures.
pub fn decide_tier(
    boot_cnt: i32,
    t1: i32,
    t2: i32,
    enabled: bool,
    manual: bool,
    has_suspects: bool,
    tier1_done: bool,
) -> Tier {
    if manual {
        return Tier::DisableAll;
    }
    if !enabled {
        return Tier::None;
    }
    if boot_cnt >= t2 {
        return Tier::DisableAll;
    }
    if boot_cnt >= t1 {
        return if tier1_done {
            Tier::None
        } else if has_suspects {
            Tier::DisableSuspects
        } else {
            Tier::DisableAll
        };
    }
    Tier::None
}

/// Stage events are recorded as `ms\tsubject\tstage\tevent`. `subject` is a module id,
/// or `*` for global stages such as `mount`.
pub fn trace_line(ms: u64, subject: &str, stage: &str, event: &str) -> String {
    format!("{ms}\t{subject}\t{stage}\t{event}\n")
}

/// The most likely cause of a failed boot.
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Culprit {
    Mount,
    Module(String),
    Unknown,
}

/// The last `mount` or `post-fs-data` step that started but never ended.
/// `service` scripts are not waited for, so they are never blamed.
pub fn likely_culprit(trace: &str) -> Culprit {
    let mut open: Vec<(String, String)> = Vec::new();
    for line in trace.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        let [_, subject, stage, event] = parts[..] else {
            continue;
        };
        if stage != "mount" && stage != "post-fs-data" {
            continue;
        }
        let key = (subject.to_string(), stage.to_string());
        match event {
            "start" => open.push(key),
            "end" => open.retain(|k| *k != key),
            _ => {}
        }
    }
    match open.pop() {
        None => Culprit::Unknown,
        Some((_, stage)) if stage == "mount" => Culprit::Mount,
        Some((subject, _)) => Culprit::Module(subject),
    }
}

/// Stage name recorded in the trace. `post-fs-data` scripts that run after the blocking phase
/// (timed out, or never entered) no longer block the boot: they are traced separately so that
/// they are never blamed.
pub fn trace_stage(stage: &str, blocking: bool) -> &str {
    if stage == "post-fs-data" && !blocking {
        "post-fs-data-async"
    } else {
        stage
    }
}

/// Whether this activation deserves a report. A tier 2 that has nothing left to disable (the
/// device keeps failing for a reason that is not a module) would only push out useful reports.
pub fn report_needed(tier: Tier, manual: bool, disabled_count: usize) -> bool {
    match tier {
        Tier::None => false,
        Tier::DisableSuspects => true,
        Tier::DisableAll => manual || disabled_count > 0,
    }
}

fn report_seq(name: &str) -> u32 {
    name.split('-')
        .next()
        .filter(|s| s.len() == 6)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

/// Report names are `SSSSSS-YYYYmmdd-HHMMSS`: an increasing sequence number decides the order
/// (the wall clock can be wrong early in boot), the timestamp is only for display.
pub fn next_report_name(existing: &[String], timestamp: &str) -> String {
    let seq = existing.iter().map(|n| report_seq(n)).max().unwrap_or(0) + 1;
    format!("{seq:06}-{timestamp}")
}

/// Report names sort chronologically (`SSSSSS-...`). Returns the names to delete so
/// that only the `keep` newest remain; at least one report is always kept.
pub fn reports_to_prune(names: &[String], keep: usize) -> Vec<String> {
    let keep = keep.max(1);
    let mut sorted = names.to_vec();
    sorted.sort();
    let excess = sorted.len().saturating_sub(keep);
    sorted.truncate(excess);
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: &str, version_code: i64, enabled: bool) -> ModuleState {
        ModuleState {
            id: id.to_string(),
            version_code,
            enabled,
        }
    }

    #[test]
    fn healthy_roundtrip() {
        let mods = vec![m("a", 3, true), m("b", 10, false)];
        assert_eq!(parse_healthy(&serialize_healthy(&mods)), Some(mods));
    }

    #[test]
    fn corrupted_line_is_ignored() {
        let parsed = parse_healthy("a\t3\t1\ngarbage\nb\tx\t1\n");
        assert_eq!(parsed, Some(vec![m("a", 3, true)]));
    }

    #[test]
    fn missing_healthy_list_marks_all_suspect() {
        assert_eq!(parse_healthy(""), None);
        let current = vec![m("a", 1, true), m("b", 1, false)];
        assert_eq!(compute_suspects(None, &current), vec!["a".to_string()]);
    }

    #[test]
    fn new_module_is_suspect() {
        let healthy = vec![m("a", 1, true)];
        let current = vec![m("a", 1, true), m("b", 1, true)];
        assert_eq!(compute_suspects(Some(&healthy), &current), vec!["b".to_string()]);
    }

    #[test]
    fn updated_module_is_suspect() {
        let healthy = vec![m("a", 1, true)];
        let current = vec![m("a", 2, true)];
        assert_eq!(compute_suspects(Some(&healthy), &current), vec!["a".to_string()]);
    }

    #[test]
    fn reenabled_module_is_suspect() {
        let healthy = vec![m("a", 1, false)];
        let current = vec![m("a", 1, true)];
        assert_eq!(compute_suspects(Some(&healthy), &current), vec!["a".to_string()]);
    }

    #[test]
    fn unchanged_module_is_not_suspect() {
        let healthy = vec![m("a", 1, true)];
        let current = vec![m("a", 1, true)];
        assert!(compute_suspects(Some(&healthy), &current).is_empty());
    }

    #[test]
    fn disabled_module_is_never_suspect() {
        let healthy = vec![];
        let current = vec![m("a", 1, false)];
        assert!(compute_suspects(Some(&healthy), &current).is_empty());
    }

    #[test]
    fn tier_none_below_threshold() {
        assert_eq!(decide_tier(1, 2, 3, true, false, true, false), Tier::None);
    }

    #[test]
    fn tier_one_at_t1() {
        assert_eq!(decide_tier(2, 2, 3, true, false, true, false), Tier::DisableSuspects);
    }

    #[test]
    fn tier_escalates_when_no_suspects() {
        assert_eq!(decide_tier(2, 2, 3, true, false, false, false), Tier::DisableAll);
    }

    #[test]
    fn tier_waits_after_tier_one() {
        assert_eq!(decide_tier(3, 2, 4, true, false, false, true), Tier::None);
    }

    #[test]
    fn tier_two_at_t2() {
        assert_eq!(decide_tier(3, 2, 3, true, false, true, true), Tier::DisableAll);
    }

    #[test]
    fn manual_is_tier_two() {
        assert_eq!(decide_tier(0, 2, 3, false, true, true, false), Tier::DisableAll);
    }

    #[test]
    fn disabled_protection_does_nothing() {
        assert_eq!(decide_tier(5, 2, 3, false, false, true, false), Tier::None);
    }

    fn trace(lines: &[(&str, &str, &str)]) -> String {
        lines
            .iter()
            .enumerate()
            .map(|(i, (s, st, e))| trace_line(i as u64, s, st, e))
            .collect()
    }

    #[test]
    fn culprit_is_unfinished_post_fs_data() {
        let t = trace(&[
            ("*", "mount", "start"),
            ("*", "mount", "end"),
            ("a", "post-fs-data", "start"),
            ("a", "post-fs-data", "end"),
            ("b", "post-fs-data", "start"),
        ]);
        assert_eq!(likely_culprit(&t), Culprit::Module("b".to_string()));
    }

    #[test]
    fn culprit_is_timed_out_post_fs_data() {
        let t = trace(&[
            ("a", "post-fs-data", "start"),
            ("a", "post-fs-data", "timeout"),
        ]);
        assert_eq!(likely_culprit(&t), Culprit::Module("a".to_string()));
    }

    #[test]
    fn culprit_is_killed_post_fs_data() {
        let t = trace(&[
            ("a", "post-fs-data", "start"),
            ("a", "post-fs-data", "killed"),
            ("*", "mount", "start"),
            ("*", "mount", "end"),
        ]);
        assert_eq!(likely_culprit(&t), Culprit::Module("a".to_string()));
    }

    #[test]
    fn culprit_ignores_service() {
        let t = trace(&[
            ("a", "post-fs-data", "start"),
            ("a", "post-fs-data", "end"),
            ("c", "service", "start"),
        ]);
        assert_eq!(likely_culprit(&t), Culprit::Unknown);
    }

    #[test]
    fn culprit_is_mount_when_mount_unfinished() {
        let t = trace(&[("*", "mount", "start")]);
        assert_eq!(likely_culprit(&t), Culprit::Mount);
    }

    #[test]
    fn prune_keeps_newest() {
        let names: Vec<String> = (1..=7).map(|d| format!("2026120{d}-120000")).collect();
        assert_eq!(
            reports_to_prune(&names, 5),
            vec!["20261201-120000".to_string(), "20261202-120000".to_string()]
        );
        assert_eq!(reports_to_prune(&names[..2], 0), vec!["20261201-120000".to_string()]);
    }
}

#[cfg(test)]
mod review_fixes_tests {
    use super::*;

    #[test]
    fn blocking_post_fs_data_keeps_stage() {
        assert_eq!(trace_stage("post-fs-data", true), "post-fs-data");
    }

    #[test]
    fn non_blocking_post_fs_data_is_async() {
        assert_eq!(trace_stage("post-fs-data", false), "post-fs-data-async");
    }

    #[test]
    fn service_stage_unchanged() {
        assert_eq!(trace_stage("service", false), "service");
    }

    #[test]
    fn tier2_with_nothing_disabled_writes_no_report() {
        assert!(!report_needed(Tier::DisableAll, false, 0));
    }

    #[test]
    fn manual_tier2_always_reported() {
        assert!(report_needed(Tier::DisableAll, true, 0));
    }

    #[test]
    fn tier1_reported() {
        assert!(report_needed(Tier::DisableSuspects, false, 2));
    }

    #[test]
    fn report_names_use_increasing_sequence() {
        assert_eq!(next_report_name(&[], "20261207-120000"), "000001-20261207-120000");
        let existing = vec![
            "000002-19700101-000000".to_string(),
            "000010-20261201-000000".to_string(),
        ];
        assert_eq!(next_report_name(&existing, "19700101-000005"), "000011-19700101-000005");
    }

    #[test]
    fn prune_orders_by_sequence_not_clock() {
        let names = vec![
            "000003-19700101-000000".to_string(),
            "000001-20261207-120000".to_string(),
            "000002-20261207-130000".to_string(),
        ];
        assert_eq!(reports_to_prune(&names, 2), vec!["000001-20261207-120000".to_string()]);
    }
}

#[cfg(test)]
mod tier1_targets_tests {
    use super::*;

    fn m(id: &str, enabled: bool) -> ModuleState {
        ModuleState {
            id: id.to_string(),
            version_code: 1,
            enabled,
        }
    }

    #[test]
    fn known_culprit_is_added_to_suspects() {
        let current = vec![m("hosts", true), m("pfs", true)];
        let targets = tier1_targets(&["hosts".to_string()], &Culprit::Module("pfs".into()), &current);
        assert_eq!(targets, vec!["hosts".to_string(), "pfs".to_string()]);
    }

    #[test]
    fn culprit_alone_when_no_suspect() {
        let current = vec![m("pfs", true)];
        let targets = tier1_targets(&[], &Culprit::Module("pfs".into()), &current);
        assert_eq!(targets, vec!["pfs".to_string()]);
    }

    #[test]
    fn culprit_not_duplicated() {
        let current = vec![m("pfs", true)];
        let targets = tier1_targets(&["pfs".to_string()], &Culprit::Module("pfs".into()), &current);
        assert_eq!(targets, vec!["pfs".to_string()]);
    }

    #[test]
    fn disabled_or_missing_culprit_ignored() {
        let current = vec![m("pfs", false)];
        assert!(tier1_targets(&[], &Culprit::Module("pfs".into()), &current).is_empty());
        assert!(tier1_targets(&[], &Culprit::Module("gone".into()), &current).is_empty());
    }

    #[test]
    fn mount_or_unknown_culprit_adds_nothing() {
        let current = vec![m("a", true)];
        assert!(tier1_targets(&[], &Culprit::Mount, &current).is_empty());
        assert!(tier1_targets(&[], &Culprit::Unknown, &current).is_empty());
    }
}
