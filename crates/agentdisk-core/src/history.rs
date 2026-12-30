//! Saved scan history (`agentdisk scan --save` and `agentdisk history`).
//!
//! The history file holds totals only: one JSON line per saved scan with the
//! time, the total bytes and the allocated agent data per adapter. It never
//! holds paths. A normal scan does not write anything; only `scan --save` does.

use crate::json::{self, Value};
use crate::{paths, scan, size};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub time: u64,
    pub total_bytes: u64,
    pub agents: BTreeMap<String, u64>,
}

impl Record {
    pub fn to_json(&self) -> Value {
        Value::obj(vec![
            ("time", self.time.into()),
            ("total_bytes", self.total_bytes.into()),
            (
                "agents",
                Value::Obj(
                    self.agents
                        .iter()
                        .map(|(k, v)| (k.clone(), (*v).into()))
                        .collect(),
                ),
            ),
        ])
    }

    pub fn from_json(v: &Value) -> Result<Self, String> {
        let time = v
            .get("time")
            .and_then(Value::as_u64)
            .ok_or("missing 'time'")?;
        let total_bytes = v
            .get("total_bytes")
            .and_then(Value::as_u64)
            .ok_or("missing 'total_bytes'")?;
        let Value::Obj(pairs) = v.get("agents").ok_or("missing 'agents'")? else {
            return Err("'agents' must be an object".into());
        };
        let mut agents = BTreeMap::new();
        for (name, value) in pairs {
            let bytes = value
                .as_u64()
                .ok_or_else(|| format!("agent '{name}' needs a byte total"))?;
            agents.insert(name.clone(), bytes);
        }
        Ok(Record {
            time,
            total_bytes,
            agents,
        })
    }
}

/// Totals for one scan: agent data per adapter, plus worktrees and build folders.
pub fn record_from_report(r: &scan::Report) -> Record {
    let mut agents = BTreeMap::new();
    let mut total_bytes = 0u64;
    for a in r.agents.iter().filter(|a| !a.nested) {
        let bytes = a.totals.allocated_bytes;
        total_bytes += bytes;
        *agents.entry(a.adapter.clone()).or_insert(0) += bytes;
    }
    for w in &r.worktrees {
        total_bytes += w.totals.allocated_bytes;
    }
    // Build folders inside a worktree are already in its total.
    for e in r.eco.iter().filter(|e| e.worktree.is_none()) {
        total_bytes += e.totals.allocated_bytes;
    }
    Record {
        time: r.generated,
        total_bytes,
        agents,
    }
}

pub fn path() -> PathBuf {
    paths::data_dir().join("history.jsonl")
}

/// Append one line to the history file. Creates the folder if needed.
pub fn append(path: &Path, record: &Record) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create history folder '{}': {e}", parent.display()))?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("cannot write history file '{}': {e}", path.display()))?;
    writeln!(file, "{}", record.to_json())
        .map_err(|e| format!("cannot write history file '{}': {e}", path.display()))
}

/// Read the history file. Missing file = empty history, no warning.
/// A damaged line is skipped and reported in the warnings.
pub fn load(path: &Path) -> (Vec<Record>, Vec<String>) {
    let mut records = Vec::new();
    let mut warnings = Vec::new();
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (records, warnings),
        Err(e) => {
            warnings.push(format!(
                "cannot read history file '{}': {e}",
                path.display()
            ));
            return (records, warnings);
        }
    };
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match json::parse(line).and_then(|v| Record::from_json(&v)) {
            Ok(record) => records.push(record),
            Err(_) => warnings.push(format!("history line {} is damaged and was skipped", i + 1)),
        }
    }
    (records, warnings)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    Week,
    Month,
}

impl By {
    pub fn as_str(self) -> &'static str {
        match self {
            By::Week => "week",
            By::Month => "month",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Period {
    pub period: String,
    pub total_bytes: u64,
    pub delta_bytes: Option<i128>,
    pub agents: BTreeMap<String, u64>,
}

/// Days since 1970-01-01 to (year, month, day), UTC.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

fn period_key(time: u64, by: By) -> (i64, String) {
    let days = (time / 86_400) as i64;
    match by {
        By::Month => {
            let (y, m, _) = civil(days);
            (y * 12 + i64::from(m) - 1, format!("{y:04}-{m:02}"))
        }
        By::Week => {
            // 1970-01-01 was a Thursday. Monday = 0.
            let start = days - (days + 3).rem_euclid(7);
            let (y, m, d) = civil(start);
            (start, format!("{y:04}-{m:02}-{d:02}"))
        }
    }
}

/// Latest record per week or month, oldest first, with the change to the
/// period before it.
pub fn summarize(records: &[Record], by: By) -> Vec<Period> {
    let mut groups: BTreeMap<i64, (String, Record)> = BTreeMap::new();
    for r in records {
        let (key, label) = period_key(r.time, by);
        match groups.get(&key) {
            Some((_, existing)) if existing.time >= r.time => {}
            _ => {
                groups.insert(key, (label, r.clone()));
            }
        }
    }
    let mut out = Vec::new();
    let mut previous: Option<u64> = None;
    for (_, (period, rec)) in groups {
        let delta_bytes = previous.map(|p| i128::from(rec.total_bytes) - i128::from(p));
        previous = Some(rec.total_bytes);
        out.push(Period {
            period,
            total_bytes: rec.total_bytes,
            delta_bytes,
            agents: rec.agents.clone(),
        });
    }
    out
}

pub fn to_json(by: By, periods: &[Period]) -> Value {
    Value::obj(vec![
        ("schema_version", 1u64.into()),
        ("by", by.as_str().into()),
        (
            "periods",
            Value::Arr(
                periods
                    .iter()
                    .map(|p| {
                        Value::obj(vec![
                            ("period", p.period.as_str().into()),
                            ("total_bytes", p.total_bytes.into()),
                            (
                                "delta_bytes",
                                p.delta_bytes.map_or(Value::Null, |d| Value::Num(d as f64)),
                            ),
                            (
                                "agents",
                                Value::Obj(
                                    p.agents
                                        .iter()
                                        .map(|(k, v)| (k.clone(), (*v).into()))
                                        .collect(),
                                ),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

fn signed(bytes: u64, negative: bool) -> String {
    format!("{}{}", if negative { "-" } else { "+" }, size::human(bytes))
}

pub fn render(by: By, periods: &[Period]) -> String {
    if periods.is_empty() {
        return format!(
            "No saved scans yet. Save one with `{} scan --save`.\n",
            crate::util::cmd()
        );
    }
    let max = periods
        .iter()
        .map(|p| p.total_bytes)
        .max()
        .unwrap_or(0)
        .max(1);
    let mut s = format!(
        "History by {} ({} saved period(s))\n\n",
        by.as_str(),
        periods.len()
    );
    s.push_str(&format!(
        "{:<12} {:>10} {:>10}  {}\n",
        "Period", "Total", "Change", "Chart"
    ));
    for p in periods {
        let change = match p.delta_bytes {
            None => "-".to_string(),
            Some(d) => signed(d.unsigned_abs() as u64, d < 0),
        };
        let width = ((p.total_bytes as f64 / max as f64) * 20.0).round() as usize;
        s.push_str(&format!(
            "{:<12} {:>10} {:>10}  {}\n",
            p.period,
            size::human(p.total_bytes),
            change,
            "#".repeat(width.max(1))
        ));
    }
    if let Some(last) = periods.last() {
        let previous = if periods.len() >= 2 {
            Some(&periods[periods.len() - 2].agents)
        } else {
            None
        };
        if !last.agents.is_empty() {
            s.push_str(&format!("\nAgent data in {}:\n", last.period));
            for (name, bytes) in &last.agents {
                let change = match previous {
                    None => String::new(),
                    Some(before) => {
                        let d = i128::from(*bytes) - i128::from(*before.get(name).unwrap_or(&0));
                        format!(" ({})", signed(d.unsigned_abs() as u64, d < 0))
                    }
                };
                s.push_str(&format!(
                    "  {:<16} {:>10}{}\n",
                    name,
                    size::human(*bytes),
                    change
                ));
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "agentdisk-history-{tag}-{}-{nanos}.jsonl",
            std::process::id()
        ))
    }

    fn rec(time: u64, total: u64, agents: &[(&str, u64)]) -> Record {
        Record {
            time,
            total_bytes: total,
            agents: agents.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
        }
    }

    #[test]
    fn empty_history_has_no_periods_and_no_warnings() {
        let path = temp_file("empty");
        let (records, warnings) = load(&path);
        assert!(records.is_empty());
        assert!(warnings.is_empty());
        assert!(summarize(&records, By::Week).is_empty());
        assert!(render(By::Week, &[]).contains("No saved scans yet"));
    }

    #[test]
    fn append_then_load_gives_two_moments() {
        let path = temp_file("two");
        let _ = fs::remove_file(&path);
        append(&path, &rec(1_700_000_000, 1000, &[("claude", 600)])).unwrap();
        append(&path, &rec(1_700_600_000, 1500, &[("claude", 900)])).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 2, "one JSON line per saved scan");
        let (records, warnings) = load(&path);
        assert!(warnings.is_empty());
        assert_eq!(records.len(), 2);
        assert_eq!(records[0], rec(1_700_000_000, 1000, &[("claude", 600)]));

        let periods = summarize(&records, By::Week);
        assert_eq!(periods.len(), 2);
        assert_eq!(periods[0].delta_bytes, None);
        assert_eq!(periods[0].total_bytes, 1000);
        assert_eq!(periods[1].delta_bytes, Some(500));
        assert_eq!(periods[1].agents.get("claude"), Some(&900));
        let text = render(By::Week, &periods);
        assert!(text.contains("claude"));
        assert!(text.contains("+500 B"));
        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn damaged_line_is_skipped_with_a_warning() {
        let path = temp_file("damaged");
        fs::write(
            &path,
            "{\"time\":100,\"total_bytes\":10,\"agents\":{}}\nnot json\n{\"time\":700000,\"total_bytes\":20,\"agents\":{}}\n",
        )
        .unwrap();
        let (records, warnings) = load(&path);
        assert_eq!(records.len(), 2);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("line 2"));
        assert!(warnings[0].contains("damaged"));
        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn records_in_the_same_period_keep_the_latest_and_month_differs_from_week() {
        // 2026-12-28 00:00 UTC (Monday) and 2026-12-30 00:00 UTC (Wednesday)
        // are in the same week; 2027-01-04 (Monday) starts the next one.
        let monday = 1_798_416_000; // 2026-12-28T00:00:00Z
        let wednesday = monday + 2 * 86_400;
        let next_month = monday + 7 * 86_400; // 2027-01-04T00:00:00Z
        let records = vec![
            rec(monday, 100, &[("claude", 100)]),
            rec(wednesday, 250, &[("claude", 200), ("codex", 50)]),
            rec(next_month, 300, &[("claude", 220)]),
        ];
        let weeks = summarize(&records, By::Week);
        assert_eq!(weeks.len(), 2);
        assert_eq!(weeks[0].period, "2026-12-28");
        assert_eq!(weeks[0].total_bytes, 250, "latest save in the week wins");
        assert_eq!(weeks[1].period, "2027-01-04");
        assert_eq!(weeks[1].delta_bytes, Some(50));

        let months = summarize(&records, By::Month);
        assert_eq!(months.len(), 2);
        assert_eq!(months[0].period, "2026-12");
        assert_eq!(months[0].total_bytes, 250);
        assert_eq!(months[1].period, "2027-01");
        assert_eq!(months[1].total_bytes, 300);
        assert_eq!(months[1].delta_bytes, Some(50));
    }

    #[test]
    fn json_has_schema_version_and_period_fields() {
        let records = vec![rec(1_700_000_000, 100, &[("claude", 100)])];
        let value = to_json(By::Week, &summarize(&records, By::Week));
        let text = value.to_string();
        let parsed = json::parse(&text).unwrap();
        assert_eq!(
            parsed.get("schema_version").and_then(Value::as_u64),
            Some(1)
        );
        assert_eq!(parsed.get("by").and_then(Value::as_str), Some("week"));
        let periods = parsed.get("periods").and_then(Value::as_arr).unwrap();
        assert_eq!(periods.len(), 1);
        assert!(periods[0].get("period").is_some());
        assert_eq!(periods[0].get("delta_bytes"), Some(&Value::Null));
        assert!(periods[0].get("agents").is_some());
    }
}
