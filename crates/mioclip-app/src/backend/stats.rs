use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;

use mioclip_runtime::settings;
use serde_json::{Map, Value, json};

pub const STATS_VERSION: u32 = 1;
/// Retain slightly over 6 months (26 weeks = 182 days) of daily rollups.
pub const RETENTION_DAYS: i32 = 186;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupTrigger {
    Selection,
    Hold,
    Hotkey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalNow {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u8,
}

impl LocalNow {
    pub fn now() -> Self {
        #[cfg(windows)]
        // SAFETY: `GetLocalTime` writes to a stack-allocated `SYSTEMTIME` with no handles.
        unsafe {
            let st = windows::Win32::System::SystemInformation::GetLocalTime();
            Self {
                year: st.wYear as i32,
                month: (st.wMonth as u32).clamp(1, 12),
                day: (st.wDay as u32).clamp(1, 31),
                hour: (st.wHour as u8).min(23),
            }
        }
        #[cfg(unix)]
        {
            let now_secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as libc::time_t)
                .unwrap_or(0);
            let mut tm: libc::tm = unsafe { std::mem::zeroed() };
            let ptr = unsafe { libc::localtime_r(&now_secs, &mut tm) };
            if !ptr.is_null() {
                return Self {
                    year: tm.tm_year + 1900,
                    month: ((tm.tm_mon + 1) as u32).clamp(1, 12),
                    day: (tm.tm_mday as u32).clamp(1, 31),
                    hour: (tm.tm_hour as u8).min(23),
                };
            }
        }
        #[cfg(not(any(windows, unix)))]
        Self {
            year: 2026,
            month: 1,
            day: 1,
            hour: 0,
        }
    }

    pub fn epoch_days(self) -> i32 {
        days_from_civil(self.year, self.month, self.day)
    }

    pub fn day_key(self) -> String {
        format_day_key(self.year, self.month, self.day)
    }
}

/// Converts a Gregorian civil date to days since 1970-01-01 (Howard Hinnant's algorithm).
pub fn days_from_civil(y: i32, m: u32, d: u32) -> i32 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = m as i32;
    let d = d as i32;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Converts days since 1970-01-01 back to `(year, month, day)`.
pub fn civil_from_days(z: i32) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    (y, m as u32, d as u32)
}

pub fn format_day_key(y: i32, m: u32, d: u32) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn format_day_key_from_epoch(epoch_days: i32) -> String {
    let (y, m, d) = civil_from_days(epoch_days);
    format_day_key(y, m, d)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HourSlot {
    pub popups: u64,
    pub runs: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DayRollup {
    pub popups: u64,
    pub runs: u64,
    pub sel: u64,
    pub hold: u64,
    pub key: u64,
    pub extensions: BTreeMap<String, u64>,
    pub extra: Map<String, Value>,
}

impl DayRollup {
    fn from_value(v: &Value) -> Option<Self> {
        let obj = v.as_object()?;
        let mut out = Self::default();
        for (k, val) in obj {
            match k.as_str() {
                "p" => out.popups = val.as_u64().unwrap_or(0),
                "r" => out.runs = val.as_u64().unwrap_or(0),
                "s" => out.sel = val.as_u64().unwrap_or(0),
                "h" => out.hold = val.as_u64().unwrap_or(0),
                "k" => out.key = val.as_u64().unwrap_or(0),
                "e" => {
                    if let Some(ext_obj) = val.as_object() {
                        for (ext_id, cnt) in ext_obj {
                            if let Some(n) = cnt.as_u64()
                                && n > 0
                            {
                                out.extensions.insert(ext_id.clone(), n);
                            }
                        }
                    }
                }
                _ => {
                    out.extra.insert(k.clone(), val.clone());
                }
            }
        }
        Some(out)
    }

    fn to_value(&self) -> Value {
        let mut map = self.extra.clone();
        if self.popups > 0 {
            map.insert("p".into(), json!(self.popups));
        }
        if self.runs > 0 {
            map.insert("r".into(), json!(self.runs));
        }
        if self.sel > 0 {
            map.insert("s".into(), json!(self.sel));
        }
        if self.hold > 0 {
            map.insert("h".into(), json!(self.hold));
        }
        if self.key > 0 {
            map.insert("k".into(), json!(self.key));
        }
        if !self.extensions.is_empty() {
            map.insert("e".into(), json!(self.extensions));
        }
        Value::Object(map)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UsageStats {
    pub today_date: String,
    pub today_hours: [HourSlot; 24],
    pub days: BTreeMap<String, DayRollup>,
    pub last_pruned_date: String,
    pub extra: Map<String, Value>,
}

struct BgWriter {
    pending: Mutex<Option<(PathBuf, Vec<u8>)>>,
    signal: Condvar,
}

static WRITER: OnceLock<BgWriter> = OnceLock::new();

fn writer() -> &'static BgWriter {
    WRITER.get_or_init(|| {
        let _ = std::thread::Builder::new()
            .name("mioclip-stats-writer".into())
            .spawn(|| {
                let w = writer();
                loop {
                    let mut guard = w.pending.lock().unwrap();
                    while guard.is_none() {
                        guard = w.signal.wait(guard).unwrap();
                    }
                    // Coalesce burst updates (e.g. popup followed quickly by action click).
                    let _ = w.signal.wait_timeout(guard, Duration::from_millis(1200));
                    guard = w.pending.lock().unwrap();
                    let Some((path, bytes)) = guard.take() else {
                        continue;
                    };
                    drop(guard);
                    let _ = write_atomic(&path, &bytes);
                }
            });
        BgWriter {
            pending: Mutex::new(None),
            signal: Condvar::new(),
        }
    })
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

impl UsageStats {
    fn stats_path() -> Option<PathBuf> {
        settings::local_dir().map(|d| d.join("stats.json"))
    }

    pub fn load() -> Self {
        Self::load_with_now(LocalNow::now())
    }

    fn load_with_now(now: LocalNow) -> Self {
        let Some(path) = Self::stats_path() else {
            let mut s = Self::default();
            s.ensure_current(now);
            return s;
        };
        let mut stats = Self::load_from(&path);
        if stats.ensure_current(now) {
            stats.enqueue_save();
        }
        stats
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(value) = serde_json::from_str::<Value>(&raw) else {
            return Self::default();
        };
        let Some(obj) = value.as_object() else {
            return Self::default();
        };
        if obj.get("version").and_then(Value::as_u64) != Some(STATS_VERSION as u64) {
            return Self::default();
        }
        let mut stats = Self::default();
        for (k, val) in obj {
            match k.as_str() {
                "version" => {}
                "today" => {
                    if let Some(date) = val.get("date").and_then(Value::as_str) {
                        stats.today_date = date.to_string();
                    }
                    if let Some(hours) = val.get("hours").and_then(Value::as_array) {
                        for (idx, slot) in hours.iter().take(24).enumerate() {
                            if let Some(arr) = slot.as_array() {
                                let p = arr.first().and_then(Value::as_u64).unwrap_or(0);
                                let r = arr.get(1).and_then(Value::as_u64).unwrap_or(0);
                                stats.today_hours[idx] = HourSlot { popups: p, runs: r };
                            }
                        }
                    }
                }
                "days" => {
                    if let Some(days_obj) = val.as_object() {
                        for (date, day_val) in days_obj {
                            if let Some(rollup) = DayRollup::from_value(day_val) {
                                stats.days.insert(date.clone(), rollup);
                            }
                        }
                    }
                }
                _ => {
                    stats.extra.insert(k.clone(), val.clone());
                }
            }
        }
        stats
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut root = self.extra.clone();
        root.insert("version".into(), json!(STATS_VERSION));
        let hours: Vec<[u64; 2]> = self
            .today_hours
            .iter()
            .map(|h| [h.popups, h.runs])
            .collect();
        root.insert(
            "today".into(),
            json!({
                "date": self.today_date,
                "hours": hours,
            }),
        );
        let mut days_obj = Map::new();
        for (k, v) in &self.days {
            days_obj.insert(k.clone(), v.to_value());
        }
        root.insert("days".into(), Value::Object(days_obj));
        serde_json::to_vec(&Value::Object(root)).unwrap_or_else(|_| b"{}".to_vec())
    }

    #[cfg(test)]
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        write_atomic(path, &self.to_bytes())
    }

    fn enqueue_save(&self) {
        let Some(path) = Self::stats_path() else {
            return;
        };
        let bytes = self.to_bytes();
        let w = writer();
        *w.pending.lock().unwrap() = Some((path, bytes));
        w.signal.notify_all();
    }

    /// Ensures `today_hours` belongs to `now`'s day and prunes days older than `RETENTION_DAYS`.
    /// O(1) fast path within the same day; O(log N + k) once per day at most.
    pub fn ensure_current(&mut self, now: LocalNow) -> bool {
        let today_key = now.day_key();
        if self.today_date == today_key && self.last_pruned_date == today_key {
            return false;
        }
        let mut dirty = false;
        if self.today_date != today_key {
            self.today_date = today_key.clone();
            self.today_hours = [HourSlot::default(); 24];
            dirty = true;
        }
        let cutoff = format_day_key_from_epoch(now.epoch_days() - (RETENTION_DAYS - 1));
        while matches!(self.days.first_key_value(), Some((k, _)) if k.as_str() < cutoff.as_str()) {
            self.days.pop_first();
            dirty = true;
        }
        self.last_pruned_date = today_key;
        dirty
    }

    pub fn record_popup(&mut self, trigger: PopupTrigger, now: LocalNow) {
        self.ensure_current(now);
        let hour = (now.hour as usize).min(23);
        self.today_hours[hour].popups = self.today_hours[hour].popups.saturating_add(1);
        let day = self.days.entry(now.day_key()).or_default();
        day.popups = day.popups.saturating_add(1);
        match trigger {
            PopupTrigger::Selection => day.sel = day.sel.saturating_add(1),
            PopupTrigger::Hold => day.hold = day.hold.saturating_add(1),
            PopupTrigger::Hotkey => day.key = day.key.saturating_add(1),
        }
        self.enqueue_save();
    }

    pub fn record_extension(&mut self, id: &str, now: LocalNow) {
        if id.is_empty() {
            return;
        }
        self.ensure_current(now);
        let hour = (now.hour as usize).min(23);
        self.today_hours[hour].runs = self.today_hours[hour].runs.saturating_add(1);
        let day = self.days.entry(now.day_key()).or_default();
        day.runs = day.runs.saturating_add(1);
        let cnt = day.extensions.entry(id.to_string()).or_insert(0);
        *cnt = cnt.saturating_add(1);
        self.enqueue_save();
    }

    /// Compact today-only typed summary embedded inside `Model::snapshot()`.
    pub fn today_summary_typed(&mut self, now: LocalNow) -> crate::backend::types::TodayStats {
        if self.ensure_current(now) {
            self.enqueue_save();
        }
        let Some(today) = self.days.get(&now.day_key()) else {
            return crate::backend::types::TodayStats::default();
        };
        crate::backend::types::TodayStats {
            popups: today.popups,
            runs: today.runs,
            extensions: today
                .extensions
                .iter()
                .map(|(k, &v)| (k.clone(), v))
                .collect(),
        }
    }

    /// Compact today-only payload embedded inside JSON views.
    #[cfg(test)]
    pub fn today_summary(&mut self, now: LocalNow) -> Value {
        if self.ensure_current(now) {
            self.enqueue_save();
        }
        let Some(today) = self.days.get(&now.day_key()) else {
            return json!({
                "popups": 0,
                "runs": 0,
                "extensions": {},
            });
        };
        json!({
            "popups": today.popups,
            "runs": today.runs,
            "extensions": today.extensions,
        })
    }

    /// Range analytics query for `today`, `7d`, `30d`, or `6m`.
    pub fn query_range(&mut self, range: &str, now: LocalNow) -> Value {
        if self.ensure_current(now) {
            self.enqueue_save();
        }
        let today_epoch = now.epoch_days();
        let stored_days = self.days.len();
        let mut popups: u64 = 0;
        let mut runs: u64 = 0;
        let mut sel: u64 = 0;
        let mut hold: u64 = 0;
        let mut key: u64 = 0;
        let mut extensions: HashMap<String, u64> = HashMap::new();
        let mut active_days: u64 = 0;
        let mut buckets: Vec<Value> = Vec::new();
        let days_span: u64;
        let normalized_range = match range {
            "7d" | "30d" | "6m" => range,
            _ => "today",
        };

        if normalized_range == "today" {
            days_span = 1;
            if let Some(today) = self.days.get(&now.day_key()) {
                popups = today.popups;
                runs = today.runs;
                sel = today.sel;
                hold = today.hold;
                key = today.key;
                if today.popups > 0 || today.runs > 0 {
                    active_days = 1;
                }
                for (id, cnt) in &today.extensions {
                    extensions.insert(id.clone(), *cnt);
                }
            }
            for (h, slot) in self.today_hours.iter().enumerate() {
                buckets.push(json!({
                    "label": format!("{h:02}:00"),
                    "tooltip": format!("{h:02}:00 – {h:02}:59"),
                    "popups": slot.popups,
                    "runs": slot.runs,
                }));
            }
        } else if normalized_range == "7d" || normalized_range == "30d" {
            let n = if normalized_range == "7d" { 7 } else { 30 };
            days_span = n as u64;
            for offset in (0..n).rev() {
                let d_epoch = today_epoch - offset;
                let (y, m, d) = civil_from_days(d_epoch);
                let day_key = format_day_key(y, m, d);
                let (dp, dr) = if let Some(day) = self.days.get(&day_key) {
                    popups += day.popups;
                    runs += day.runs;
                    sel += day.sel;
                    hold += day.hold;
                    key += day.key;
                    if day.popups > 0 || day.runs > 0 {
                        active_days += 1;
                    }
                    for (id, cnt) in &day.extensions {
                        *extensions.entry(id.clone()).or_insert(0) += *cnt;
                    }
                    (day.popups, day.runs)
                } else {
                    (0, 0)
                };
                buckets.push(json!({
                    "label": format!("{m:02}/{d:02}"),
                    "tooltip": format!("{y:04}/{m:02}/{d:02}"),
                    "popups": dp,
                    "runs": dr,
                }));
            }
        } else {
            // "6m": 26 weekly (7-day) buckets = 182 days ending today.
            const WEEKS: i32 = 26;
            days_span = (WEEKS * 7) as u64;
            let first_epoch = today_epoch - (WEEKS * 7 - 1);
            for w in 0..WEEKS {
                let start_epoch = first_epoch + w * 7;
                let end_epoch = start_epoch + 6;
                let (sy, sm, sd) = civil_from_days(start_epoch);
                let (ey, em, ed) = civil_from_days(end_epoch);
                let mut wp = 0u64;
                let mut wr = 0u64;
                for d_epoch in start_epoch..=end_epoch {
                    let k = format_day_key_from_epoch(d_epoch);
                    if let Some(day) = self.days.get(&k) {
                        wp += day.popups;
                        wr += day.runs;
                        popups += day.popups;
                        runs += day.runs;
                        sel += day.sel;
                        hold += day.hold;
                        key += day.key;
                        if day.popups > 0 || day.runs > 0 {
                            active_days += 1;
                        }
                        for (id, cnt) in &day.extensions {
                            *extensions.entry(id.clone()).or_insert(0) += *cnt;
                        }
                    }
                }
                let tooltip = if sy == ey {
                    format!("{sy:04}/{sm:02}/{sd:02} – {em:02}/{ed:02}")
                } else {
                    format!("{sy:04}/{sm:02}/{sd:02} – {ey:04}/{em:02}/{ed:02}")
                };
                buckets.push(json!({
                    "label": format!("{sm:02}/{sd:02}"),
                    "tooltip": tooltip,
                    "popups": wp,
                    "runs": wr,
                }));
            }
        }

        json!({
            "range": normalized_range,
            "daysSpan": days_span,
            "activeDays": active_days,
            "storedDays": stored_days,
            "popups": popups,
            "runs": runs,
            "triggers": {
                "sel": sel,
                "hold": hold,
                "key": key,
            },
            "buckets": buckets,
            "extensions": extensions,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32, hour: u8) -> LocalNow {
        LocalNow {
            year: y,
            month: m,
            day: d,
            hour,
        }
    }

    #[test]
    fn records_hourly_rollover_and_prunes_past_six_months() {
        let mut stats = UsageStats::default();
        let d_today = day(2026, 12, 16, 10);
        let today_epoch = d_today.epoch_days();

        let (old_y, old_m, old_d) = civil_from_days(today_epoch - RETENTION_DAYS);
        let (keep_y, keep_m, keep_d) = civil_from_days(today_epoch - (RETENTION_DAYS - 1));
        let old_key = format_day_key(old_y, old_m, old_d);
        let keep_key = format_day_key(keep_y, keep_m, keep_d);
        stats.days.insert(
            old_key.clone(),
            DayRollup {
                popups: 99,
                ..Default::default()
            },
        );
        stats.days.insert(
            keep_key.clone(),
            DayRollup {
                popups: 3,
                runs: 1,
                sel: 3,
                ..Default::default()
            },
        );

        let d_yesterday = day(2026, 12, 15, 22);
        stats.record_popup(PopupTrigger::Selection, d_yesterday);
        stats.record_extension("mioclip.copy", d_yesterday);
        assert_eq!(stats.today_hours[22].popups, 1);
        assert_eq!(stats.today_hours[22].runs, 1);

        stats.record_popup(PopupTrigger::Hold, d_today);
        assert_eq!(stats.today_date, "2026-12-16");
        assert_eq!(stats.today_hours[22].popups, 0);
        assert_eq!(stats.today_hours[10].popups, 1);
        assert!(!stats.days.contains_key(&old_key));
        assert!(stats.days.contains_key(&keep_key));
        assert_eq!(stats.days["2026-12-15"].popups, 1);
        assert_eq!(stats.days["2026-12-16"].hold, 1);
    }

    #[test]
    fn aggregates_today_7d_30d_and_6m_ranges() {
        let mut stats = UsageStats::default();
        let d_today = day(2026, 12, 16, 14);
        let epoch_today = d_today.epoch_days();

        let (d10_y, d10_m, d10_d) = civil_from_days(epoch_today - 10);
        stats.record_popup(PopupTrigger::Hotkey, day(d10_y, d10_m, d10_d, 9));
        stats.record_extension("mioclip.search", day(d10_y, d10_m, d10_d, 9));

        stats.record_popup(PopupTrigger::Selection, d_today);
        stats.record_popup(PopupTrigger::Hold, d_today);
        stats.record_extension("mioclip.copy", d_today);

        let dir = std::env::temp_dir().join(format!("mioclip-stats-v1-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("stats.json");
        assert!(stats.save_to(&path).is_ok());
        let mut reloaded = UsageStats::load_from(&path);
        let _ = fs::remove_dir_all(&dir);

        let q_today = reloaded.query_range("today", d_today);
        assert_eq!(q_today["popups"], 2);
        assert_eq!(q_today["runs"], 1);
        assert_eq!(q_today["buckets"].as_array().unwrap().len(), 24);
        assert_eq!(q_today["buckets"][14]["popups"], 2);

        let q_7d = reloaded.query_range("7d", d_today);
        assert_eq!(q_7d["popups"], 2);
        assert_eq!(q_7d["buckets"].as_array().unwrap().len(), 7);

        let q_30d = reloaded.query_range("30d", d_today);
        assert_eq!(q_30d["popups"], 3);
        assert_eq!(q_30d["runs"], 2);
        assert_eq!(q_30d["activeDays"], 2);
        assert_eq!(q_30d["triggers"], json!({ "sel": 1, "hold": 1, "key": 1 }));
        assert_eq!(q_30d["buckets"].as_array().unwrap().len(), 30);

        let q_6m = reloaded.query_range("6m", d_today);
        assert_eq!(q_6m["popups"], 3);
        assert_eq!(q_6m["buckets"].as_array().unwrap().len(), 26);

        let summary = reloaded.today_summary(d_today);
        assert_eq!(summary["popups"], 2);
        assert_eq!(summary["runs"], 1);
        assert_eq!(summary["extensions"]["mioclip.copy"], 1);
    }
}
