//! Distinguish obligations from opportunities and derive date-specific eligibility.
use super::*;
use chrono::{Datelike, Duration};
pub fn period(s: &str) -> Option<(u32, u32)> {
    let (l, h) = s.split_once('-')?;
    let (l, h) = (l.parse().ok()?, h.parse().ok()?);
    (l >= 1 && l <= h && h <= 31).then_some((l, h))
}
pub fn bounds(r: Row, d: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
    let (l, h) = period(r.f("period_days"))?;
    let last = (d.with_day(1)? + Duration::days(32))
        .with_day(1)?
        .pred_opt()?
        .day();
    Some((d.with_day(l.min(last))?, d.with_day(h.min(last))?))
}
pub fn ready(r: Row, d: NaiveDate) -> bool {
    if !matches!(r.id.split('-').next(), Some("T" | "R")) || r.f("trigger").is_empty() {
        return true;
    }
    r.f("released")
        .parse::<NaiveDate>()
        .is_ok_and(|at| at <= d && (r.id.starts_with("T-") || at.with_day(1) == d.with_day(1)))
}
pub fn fulfilled(a: &Files, r: Row, d: NaiveDate) -> bool {
    let prefix = format!(" - {}@{}-", r.id, d.format("%Y-%m"));
    a.get("data/completed.md")
        .is_some_and(|v| v.contains(&prefix))
}
pub fn connected(all: &[Row], item: Row, person: Row) -> bool {
    person.active()
        && person.id.starts_with("P-")
        && ["participants", "environment"].iter().any(|k| {
            person
                .f(k)
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .any(|v| {
                    std::iter::once(item)
                        .chain(all.iter().find(|p| p.id == item.f("project")).copied())
                        .any(|r| r.f(k).split(',').any(|s| s.trim().eq_ignore_ascii_case(v)))
                })
        })
}
pub fn windows(all: &[Row], item: Row, d: NaiveDate, positive: bool) -> Vec<(usize, usize)> {
    all.iter()
        .filter(|p| {
            connected(all, item, **p)
                && if positive {
                    matches!(p.f("effect"), "opportunity" | "available" | "coordinate")
                } else {
                    p.f("effect") == "unavailable"
                }
        })
        .flat_map(|p| schedule::events(*p, d).unwrap_or_default())
        .collect()
}
pub fn notice(r: Row) -> Option<i64> {
    r.f("notice_days")
        .parse()
        .ok()
        .filter(|v| (0..=365).contains(v))
}

pub fn outstanding(path: &Path, a: &Files) -> Result<Vec<(NaiveDate, String)>> {
    outstanding_with(path, a, None)
}
pub fn outstanding_with(
    path: &Path,
    a: &Files,
    locked: Option<&Repo>,
) -> Result<Vec<(NaiveDate, String)>> {
    let day = clock(a)?.date_naive() - Duration::days(1);
    let history = planning::snapshot_with(path, day, locked)?;
    let source = if history.is_empty() {
        a.get(&format!("schedule/{day}.md"))
            .map_or("", String::as_str)
    } else {
        &history
    };
    let all = rows(a);
    let mut todo = vec![];
    for (_, _, key) in source.lines().filter_map(rolling::block) {
        let Some(r) = all
            .iter()
            .find(|r| r.id == activity::base(key) && r.active())
        else {
            continue;
        };
        if key.ends_with("-drive") && !r.f("journey").is_empty() {
            if !answered(a, day, key)
                && !a.get("data/travel.md").is_some_and(|v| {
                    v.lines()
                        .any(|l| l.starts_with(&format!("- {} {day} ", r.id)))
                })
                && !todo.iter().any(|(d, k)| *d == day && k == key)
            {
                todo.push((day, key.to_string()));
            }
            continue;
        }
        if r.f("kind") == "optional"
            || r.id.starts_with("C-") && !r.f("allocation").starts_with("flex ")
            || a.get("data/completed.md")
                .is_some_and(|c| c.contains(&format!(" - {key} - ")))
            || answered(a, day, key)
        {
            continue;
        }
        let entry = (day, key.to_string());
        if !todo.contains(&entry) {
            todo.push(entry);
        }
    }
    Ok(todo)
}
fn answered(a: &Files, d: NaiveDate, key: &str) -> bool {
    a.get("data/review-log.md")
        .is_some_and(|v| v.lines().any(|l| l.starts_with(&format!("- {d} {key} "))))
}
pub fn answer(a: &mut Files, arg: &str) -> Result<String> {
    let mut words = arg.split_whitespace();
    let d = words.next().ok_or("Missing date")?.parse::<NaiveDate>()?;
    let key = words.next().ok_or("Missing item")?;
    let response = words.next().ok_or("Missing answer")?;
    let today = clock(a)?.date_naive();
    let id = activity::base(key);
    let r = rows(a)
        .into_iter()
        .find(|r| r.active() && r.id == id)
        .ok_or("Item changed")?;
    if d != today - Duration::days(1)
        || answered(a, d, key)
        || !matches!(
            response,
            "done" | "partial" | "missed" | "skip" | "carry" | "travel"
        )
    {
        return fail("Expired review");
    }
    let title = r.title.to_string();
    if key.ends_with("-drive") && response != "skip" {
        if response != "travel" {
            return fail("Expected travel time");
        }
        let at = words.next().ok_or("Missing departure")?;
        let n = words.next().ok_or("Missing duration")?;
        let message = journey::log(a, &format!("{id} {d} {at} {n}"))?;
        record(a, d, key, response);
        return Ok(message);
    }
    match response {
        "travel" => return fail("Expected a drive"),
        "done" if !id.starts_with("C-") => {
            activity::finish(a, key, d)?;
        }
        "carry" if id.starts_with("C-") => {
            let text = arg
                .splitn(4, ' ')
                .nth(3)
                .filter(|s| !s.is_empty() && !s.contains('|'))
                .ok_or("Describe remaining work")?;
            let msg = add(a, &format!("T {text} | priority=P1"), today)?;
            if msg.starts_with("Added") {
                record(a, d, key, response);
            }
            return Ok(msg);
        }
        "partial" if id.starts_with("T-") => {
            let n = words
                .next()
                .ok_or("Remaining minutes needed")?
                .parse::<u32>()?;
            if n == 0 {
                return fail("Choose Done");
            };
            edit(a, id, "remaining_min", &n.to_string())?;
        }
        "missed" if id.starts_with("T-") => activity::log(a, id, "defer"),
        "carry" => return fail("Invalid workload"),
        _ => (),
    }
    record(a, d, key, response);
    Ok(format!("Recorded {title}"))
}
fn record(a: &mut Files, d: NaiveDate, key: &str, response: &str) {
    a.entry("data/review-log.md".into())
        .or_insert_with(|| "# Daily review\n".into())
        .push_str(&format!("\n- {d} {key} {response}\n"));
}

pub struct Alert {
    pub key: String,
    pub text: String,
    pub buttons: menu::Keys,
}
pub fn alerts(path: &Path, a: &Files, now: chrono::NaiveDateTime) -> Result<Vec<Alert>> {
    use chrono::Timelike;
    let d = now.date();
    let p = a.get("data/profile.md").map_or("", String::as_str);
    let start = field(p, "notify_from").parse().unwrap_or(8u32);
    let end = field(p, "notify_until").parse().unwrap_or(22u32);
    let mut list = vec![];
    if !(start..end).contains(&now.hour()) {
        return Ok(list);
    }
    if field(p, "daily_review") == "yes"
        && now.hour() >= field(p, "review_hour").parse().unwrap_or(start)
    {
        let count = outstanding(path, a)?.len();
        if count > 0 {
            list.push(Alert {
                key: "review".into(),
                text: format!(
                    "☀️ Good morning! {count} activities from yesterday need a quick check."
                ),
                buttons: vec![vec![
                    ("Review yesterday".into(), ":yesterday".into()),
                    ("Today".into(), "/today".into()),
                ]],
            })
        }
    }
    if field(p, "smart_alerts") != "yes" {
        return Ok(list);
    }
    let all = rows(a);
    for r in all.iter().copied().filter(|r| r.active()) {
        let id = r.id;
        let mut key = id.to_string();
        let mut action = None;
        let mut label = "Done";
        let message = if id.starts_with("P-") {
            let Ok(day) = r.f("date").parse::<NaiveDate>() else {
                continue;
            };
            if r.f("effect") == "birthday"
                && day <= d
                && day.month() == d.month()
                && day.day() == d.day()
            {
                "🎂 Birthday today".into()
            } else if day == d
                && matches!(r.f("effect"), "opportunity" | "coordinate" | "available")
            {
                format!("👥 Today {}–{}", r.f("start"), r.f("end"))
            } else {
                continue;
            }
        } else if id.starts_with("C-") {
            if calendar::due_question(r, d)
                && field(p, &format!("Ask tomorrow {id}")) != d.to_string()
            {
                label = "Set time";
                action = Some(format!(":dates {id}"));
                "Has the organizer confirmed the time?".into()
            } else if let Some((s, _)) = schedule::events(r, d)?.into_iter().find(|(s, _)| {
                let at = (now.hour() * 60 + now.minute()) as usize;
                *s >= at && *s <= at + 30
            }) {
                format!("📅 Starts at {}", schedule::time(s))
            } else {
                continue;
            }
        } else if matches!(id.split('-').next(), Some("R" | "T")) {
            let window = bounds(r, d);
            if window.is_some()
                && (fulfilled(a, r, d)
                    || r.f("next_due").parse::<NaiveDate>().is_ok_and(|v| v > d)
                    || r.f("repeat_until")
                        .parse::<NaiveDate>()
                        .is_ok_and(|v| v < d))
            {
                continue;
            }
            if window.is_some_and(|(from, to)| d < from || d > to) {
                continue;
            }
            if !ready(r, d) {
                label = "Yes, ready";
                action = Some(format!("/edit {id} released {d}"));
                format!("Has this happened? {}", r.f("trigger"))
            } else if let Some((from, to)) = window {
                key = format!("{id}@{d}-01");
                action = Some(format!("/done {key}"));
                if d == to {
                    "⚠️ Last day".into()
                } else if d.succ_opt() == Some(to) {
                    "⚠️ Closes tomorrow".into()
                } else if d == from {
                    "Window opens today".into()
                } else {
                    continue;
                }
            } else if id.starts_with("T-")
                && let Some(due) = r
                    .f("due")
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse::<NaiveDate>().ok())
                && due <= d + Duration::days(1)
            {
                action = Some(format!("/done {id}"));
                if due < d {
                    "🔴 Overdue".into()
                } else if due == d {
                    "Due today".into()
                } else {
                    "Due tomorrow".into()
                }
            } else {
                continue;
            }
        } else {
            continue;
        };
        let mut buttons = vec![
            ("Open".into(), format!(":item {key}")),
            (
                "Later".into(),
                menu::guard(a, &format!(":duration snooze {id}")),
            ),
        ];
        if let Some(cmd) = action {
            buttons.insert(0, (label.into(), menu::guard(a, &cmd)))
        }
        list.push(Alert {
            key: id.into(),
            text: format!("{message}\n{}", r.title),
            buttons: vec![buttons],
        });
    }
    let risks = planning::risks(path, a).unwrap_or_default();
    if let Some(warning) = risks
        .lines()
        .find(|s| s.contains("Fixed conflict") || s.starts_with("Unplaced P0"))
    {
        list.push(Alert {
            key: "conflict".into(),
            text: if warning.contains("Fixed conflict") {
                "⚠️ Appointments overlap. Check conflicts.".into()
            } else {
                format!("⚠️ Schedule needs attention\n{warning}")
            },
            buttons: vec![vec![("Check conflicts".into(), ":conflicts".into())]],
        })
    }
    Ok(list)
}
