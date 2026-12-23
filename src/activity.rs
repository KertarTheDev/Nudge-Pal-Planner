//! Optional activity evidence. Only explicit decisions change completion.
use super::*;
use std::collections::BTreeMap;
const LOG: &str = "data/activity-log.md";
#[derive(Default, Clone)]
pub struct Entry {
    pub started: Option<i64>,
    pub seconds: i64,
    pub deferred: usize,
    pub last_progress: Option<i64>,
    pub extra: usize,
    pub paused: bool,
    pub opportunities: usize,
}
impl Entry {
    pub fn remaining(&self, estimate: usize, explicit: bool) -> usize {
        let spent = if explicit {
            0
        } else {
            (self.seconds.max(0) / 60) as usize
        };
        estimate
            .saturating_add(self.extra)
            .saturating_sub(spent)
            .max(estimate.min(5))
    }
    pub fn minutes(&self, now: i64) -> usize {
        let total = self
            .seconds
            .saturating_add(self.started.map_or(0, |s| now.saturating_sub(s).max(0)));
        (total as usize).div_ceil(60)
    }
}
pub fn log(a: &mut Files, key: &str, event: &str) {
    let text = a
        .entry(LOG.into())
        .or_insert_with(|| "# Activity history\n".into());
    text.push_str(&format!(
        "\n- {} {event} {key}\n",
        chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
    ));
}
pub fn history(a: &Files) -> BTreeMap<&str, Entry> {
    let mut items = BTreeMap::<&str, Entry>::new();
    for line in a.get(LOG).into_iter().flat_map(|v| v.lines()) {
        let Some(line) = line.strip_prefix("- ") else {
            continue;
        };
        let mut parts = line.split_whitespace();
        let Some(at) = parts
            .next()
            .and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok())
            .map(|t| t.timestamp())
        else {
            continue;
        };
        let (Some(verb), Some(key)) = (parts.next(), parts.next()) else {
            continue;
        };
        let item = items.entry(key).or_default();
        match verb {
            "start" | "resume" => {
                item.started = Some(at);
                item.paused = false;
            }
            "pause" | "defer" | "done" => {
                if let Some(s) = item.started.take() {
                    item.paused = true;
                    item.seconds = item.seconds.saturating_add(at.saturating_sub(s).max(0));
                    if at > s {
                        item.last_progress = Some(at);
                    }
                }
                if verb == "defer" {
                    item.deferred += 1;
                }
                item.paused = verb != "done"
                    && (item.paused || verb == "pause" || item.last_progress.is_some());
            }
            "extend" => item.extra += 15,
            "slot" => item.opportunities += 1,
            _ => {}
        }
    }
    items
}
pub fn running(a: &Files) -> Option<String> {
    history(a)
        .into_iter()
        .find_map(|(id, t)| t.started.map(|_| id.to_owned()))
}
pub fn base(key: &str) -> &str {
    key.split('@').next().unwrap_or(key)
}
pub fn track(a: &mut Files, arg: &str) -> Result<String> {
    let (verb, key) = arg.split_once(' ').ok_or("Choose action and item")?;
    let now = clock(a)?;
    let current = running(a);
    if verb == "pause" && current.as_deref() == Some(key) {
        let minutes = history(a)[key].minutes(now.timestamp());
        log(a, key, verb);
        return Ok(format!("Paused {key} after {minutes} min"));
    }
    let r = rows(a)
        .into_iter()
        .find(|r| r.id == base(key) && r.active())
        .ok_or("Inactive or missing item")?;
    if key.contains(char::is_whitespace)
        || !(r.id.starts_with("T-") && key == r.id
            || (r.id.starts_with("R-") || r.id.starts_with("A-"))
                && (1..=schedule::daily_count(r))
                    .any(|n| key == format!("{}@{}-{n:02}", r.id, now.date_naive())))
        || a.get("data/completed.md")
            .is_some_and(|c| c.contains(&format!(" - {key} - ")))
    {
        return fail("Select a task or today's unfinished occurrence");
    }
    let state = history(a).get(key).cloned().unwrap_or_default();
    let title = r.title.to_owned();
    let msg = match verb {
        "start" | "resume" => {
            if current.is_some() {
                return fail("Pause the running activity first");
            }
            if verb == "resume" && !state.paused {
                return fail("No paused session");
            }
            format!("Tracking {title}")
        }
        "extend" => format!("Added 15 minutes to {title}"),
        _ => return fail("Activity changed. Refresh the action."),
    };
    log(a, key, verb);
    Ok(msg)
}
pub fn finish(a: &mut Files, arg: &str, date: NaiveDate) -> Result<String> {
    let id = arg.split_whitespace().next().ok_or("Specify an item")?;
    let tracked = history(a)
        .get(id)
        .map_or(0, |t| t.minutes(chrono::Utc::now().timestamp()));
    let arg = if tracked > 0 && id == arg {
        format!("{arg} {tracked}")
    } else {
        arg.into()
    };
    let msg = done(a, &arg, date)?;
    log(a, id, "done");
    Ok(msg)
}
pub fn review(a: &Files) -> String {
    let records = rows(a);
    let mut out = Vec::new();
    let mut totals = BTreeMap::<&str, (usize, usize, Option<i64>)>::new();
    for (key, e) in history(a) {
        let t = totals.entry(base(key)).or_default();
        t.0 += e.deferred;
        t.1 += e.opportunities;
        t.2 = t.2.max(e.last_progress);
    }
    for (id, (postponed, slots, last)) in totals {
        if let Some(r) = records.iter().find(|r| r.id == id && r.active())
            && (postponed > 0 || slots > 0 || last.is_some())
        {
            let since = last
                .map(|t| {
                    format!(
                        "{} days since tracked progress",
                        (chrono::Utc::now().timestamp() - t).max(0) / 86400
                    )
                })
                .unwrap_or_else(|| "no tracked progress".into());
            out.push(format!(
                "{}: {postponed} postponements, {slots} saved slots, {since}",
                r.title
            ));
        }
    }
    out.join("\n")
}
