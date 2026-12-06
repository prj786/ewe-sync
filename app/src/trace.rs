//! Start-up marks for `scripts/perf.sh`: with `EWE_SYNC_TRACE=1` each mark
//! prints `trace <name> <ms>` (milliseconds since the process started, from
//! its start time in /proc) to stderr, once per name. Without the variable a
//! mark costs one environment lookup, once.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("EWE_SYNC_TRACE").is_some())
}

/// Milliseconds since this process started (the kernel's start time, so the
/// mark includes everything before `main`).
fn since_start() -> Option<f64> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    // field 22 (starttime, in clock ticks since boot), after the ")" of comm
    let fields: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
    let start_ticks: f64 = fields.get(19)?.parse().ok()?;
    let uptime: f64 = std::fs::read_to_string("/proc/uptime")
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    // CLK_TCK is 100 on Linux (x86_64 and aarch64)
    Some((uptime - start_ticks / 100.0) * 1000.0)
}

/// Print the mark `name` once.
pub fn mark(name: &str) {
    if !on() {
        return;
    }
    static SEEN: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    if let Ok(mut g) = SEEN.lock()
        && !g.get_or_insert_with(HashSet::new).insert(name.to_string())
    {
        return;
    }
    if let Some(ms) = since_start() {
        eprintln!("trace {name} {ms:.0}");
    }
}
