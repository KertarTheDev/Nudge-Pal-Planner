use super::*;
use chrono::{Datelike, Duration, Timelike};
fn minute(s: &str) -> Option<usize> {
    let (h, m) = s.split_once(':')?;
    let (h, m) = (h.parse::<usize>().ok()?, m.parse::<usize>().ok()?);
    (h < 24 && m < 60).then(|| h * 60 + m)
}
fn time(m: usize) -> String {
    format!("{:02}:{:02}", m / 60, m % 60)
}
fn weekday(s: &str, d: NaiveDate) -> bool {
    let s = s.to_lowercase();
    s.contains(&d.format("%A").to_string().to_lowercase())
        || s.contains("weekday") && d.weekday().number_from_monday() < 6
        || matches!(s.as_str(), "daily" | "every day")
}
pub fn next(s: &str, d: NaiveDate) -> Option<NaiveDate> {
    if s == "weekly" {
        return d.checked_add_signed(Duration::days(7));
    }
    if let Some(n) = s
        .strip_prefix("every ")
        .and_then(|s| s.strip_suffix(" days"))
        .and_then(|s| s.parse::<u16>().ok())
    {
        return d.checked_add_signed(Duration::days(n.into()));
    }
    (1..=7)
        .filter_map(|i| d.checked_add_signed(Duration::days(i)))
        .find(|x| weekday(s, *x))
}
fn occurs(r: Row, d: NaiveDate) -> bool {
    let fixed = r.id.starts_with("C-");
    let rule = r.f(if fixed { "repeats" } else { "cadence" });
    let anchor = r
        .f(if fixed { "date" } else { "next_due" })
        .parse::<NaiveDate>()
        .ok();
    if anchor.is_some_and(|a| a > d)
        || r.f("repeat_until")
            .parse::<NaiveDate>()
            .is_ok_and(|x| x < d)
    {
        return false;
    }
    if let Some(a) = anchor {
        if a == d {
            return true;
        }
        if let Some(b) = next(rule, a) {
            let days = (b - a).num_days();
            if days > 0 && (rule == "weekly" || rule.ends_with(" days")) {
                return (d - a).num_days() % days == 0;
            }
        }
    }
    weekday(rule, d)
}
fn rank(r: Row<'_>) -> (bool, String, &str, bool, &str) {
    let due = r.f("due");
    (
        r.f("priority") != "P0",
        if due.is_empty() {
            "9999".into()
        } else {
            due.into()
        },
        r.f("priority"),
        r.f("project").is_empty(),
        r.id,
    )
}
fn eligible<'a>(all: &[Row<'a>], r: Row<'a>) -> bool {
    r.active()
        && (r.f("depends_on").split(',').all(|x| {
            x.is_empty()
                || all
                    .iter()
                    .any(|t| t.id == x.trim() && t.f("status") == "done")
        }))
}
pub fn recommend(a: &Files, arg: &str) -> Result<String> {
    let mut args = arg.split_whitespace();
    let mut mins = args.next().unwrap_or("30").parse::<usize>()?;
    let energy = args.next().unwrap_or("");
    let context = args.next().unwrap_or("");
    let all = rows(a);
    let now = clock(a)?;
    let today = now.date_naive();
    let start = now.hour() as usize * 60 + now.minute() as usize;
    for event in all
        .iter()
        .filter(|r| r.active() && r.id.starts_with("C-") && occurs(**r, today))
    {
        if let Some(at) = minute(event.f("start")) {
            let end = minute(event.f("end")).unwrap_or(at + 30);
            if start < end {
                mins = mins.min(at.saturating_sub(start))
            }
        }
    }
    let Some(r) = all
        .iter()
        .copied()
        .filter(|r| {
            eligible(&all, *r)
                && matches!(r.id.split('-').next(), Some("T" | "A"))
                && r.minutes() <= mins
                && r.minutes() > 0
                && !r
                    .f("earliest_start")
                    .parse::<NaiveDate>()
                    .is_ok_and(|d| d > today)
                && (energy != "low" || r.f("energy") == "low")
                && (context.is_empty()
                    || matches!(r.f("context"), "" | "any")
                    || r.f("context") == context)
        })
        .min_by_key(|r| rank(*r))
    else {
        return Ok("Take a break. No ready item fits.".into());
    };
    let cue = r.f("minimum_viable_progress");
    Ok(format!(
        "{} · {} ({} min)\n{} fits this window. Start with {}. Stop after that step if interrupted.",
        r.title,
        r.id,
        r.minutes(),
        r.f("priority"),
        if cue.is_empty() {
            "two minutes of preparation"
        } else {
            cue
        }
    ))
}
pub fn plan(a: &mut Files, arg: &str, save: bool) -> Result<String> {
    let now = clock(a)?;
    let today = now.date_naive();
    let mut args = arg.split_whitespace();
    let first = match args.next().unwrap_or("today") {
        "today" => today,
        "tomorrow" => today + Duration::days(1),
        "week" => today + Duration::days(8 - today.weekday().number_from_monday() as i64),
        date => date.parse()?,
    };
    let days = args
        .next()
        .unwrap_or(if arg == "week" { "7" } else { "1" })
        .parse::<i64>()?;
    if !(1..=31).contains(&days) {
        return fail("Choose 1 to 31 days");
    }
    if !(1900..=9900).contains(&first.year()) {
        return fail("Date outside supported range");
    }
    let mut all = rows(a);
    all.sort_by_key(|r| rank(*r));
    let mut changed = Files::new();
    let mut planned = std::collections::HashMap::new();
    let mut skipped = std::collections::HashMap::new();
    let mut ordered = Vec::new();
    // Propagate deadline pressure to prerequisites before selecting other work.
    let mut bounds = std::collections::HashMap::new();
    for r in &all {
        if let Some(day) = r
            .f("due")
            .split_whitespace()
            .next()
            .and_then(|v| v.parse::<NaiveDate>().ok())
        {
            let at = r
                .f("due")
                .split_whitespace()
                .nth(1)
                .and_then(minute)
                .unwrap_or(1440);
            bounds.insert(
                r.id,
                day.and_hms_opt(0, 0, 0).unwrap() + Duration::minutes(at as i64),
            );
        }
    }
    for _ in 0..all.len() {
        let mut advanced = false;
        for r in all.iter().filter(|r| r.active()) {
            if let Some(end) = bounds.get(r.id).copied() {
                let start = end - Duration::minutes(r.minutes().min(525600) as i64 + 10);
                for dep in r
                    .f("depends_on")
                    .split(',')
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                {
                    if bounds.get(dep).is_none_or(|old| start < *old) {
                        bounds.insert(dep, start);
                        advanced = true;
                    }
                }
            }
        }
        if !advanced {
            break;
        }
    }
    all.sort_by_key(|r| {
        (
            r.f("priority") != "P0",
            bounds
                .get(r.id)
                .copied()
                .unwrap_or(chrono::NaiveDateTime::MAX),
            rank(*r),
        )
    });
    while !all.is_empty() {
        let Some(index) = all.iter().position(|r| {
            !r.f("depends_on")
                .split(',')
                .any(|id| all.iter().any(|x| x.id == id.trim() && x.active()))
        }) else {
            return fail("Dependency cycle");
        };
        ordered.push(all.remove(index));
    }
    let all = ordered;
    let mut latest = std::collections::HashMap::new();
    let mut output = vec![];
    let profile = a.get("data/profile.md").map_or("", String::as_str);
    let rules = a.get("data/planning-rules.md").map_or("", String::as_str);
    let percent = field(rules, "Daily discretionary buffer")
        .split_whitespace()
        .next()
        .and_then(|x| x.parse::<usize>().ok())
        .unwrap_or(15)
        .min(100);
    let mut remaining = std::collections::HashMap::new();
    // Reserve task effort already allocated outside this planning window.
    for (k, v) in a.iter().filter(|(k, _)| k.starts_with("schedule/")) {
        let Some(day) = k[9..]
            .strip_suffix(".md")
            .and_then(|d| d.parse::<NaiveDate>().ok())
        else {
            continue;
        };
        if day < today || (day >= first && day < first + Duration::days(days)) {
            continue;
        }
        for line in v.lines() {
            let Some((start, end)) = line
                .split_whitespace()
                .next()
                .and_then(|s| s.split_once('-'))
                .and_then(|(s, e)| Some((minute(s)?, minute(e)?)))
            else {
                continue;
            };
            if let Some(r) = all.iter().find(|r| {
                r.id.starts_with("T-") && line.split_whitespace().take(3).any(|x| x == r.id)
            }) {
                let left = remaining.entry(r.id).or_insert(r.minutes());
                *left = left.saturating_sub(end.saturating_sub(start));
            }
        }
    }
    let mut counts = std::collections::HashMap::new();
    let mut caught = false;
    for i in 0..days {
        let d = first
            .checked_add_signed(Duration::days(i))
            .ok_or("Invalid date")?;
        let mut start = minute(field(profile, "Typical wake time")).unwrap_or(540);
        if d == today {
            start = start.max(now.hour() as usize * 60 + now.minute() as usize)
        }
        let end = minute(field(profile, "Typical sleep time")).unwrap_or(1260);
        let mut free = [false; 1440];
        if start < end {
            free[start..end].fill(true)
        }
        let mut blocks = vec![];
        let mut risks = vec![];
        for k in [
            "Meals",
            "Commute or travel constraints",
            "No-go times",
            "Recovery",
        ] {
            for window in field(profile, k).split(',').filter(|w| !w.is_empty()) {
                if let Some((s, e)) = window
                    .trim()
                    .split_once('-')
                    .and_then(|(s, e)| Some((minute(s.trim())?, minute(e.trim())?)))
                    && s < e
                {
                    free[s..e].fill(false)
                } else {
                    risks.push(format!("Check {k} manually"))
                }
            }
        }
        if minute(field(profile, "Typical wake time")).is_none()
            || minute(field(profile, "Typical sleep time")).is_none()
        {
            risks.push("Assumed availability 09:00-21:00 where missing".into())
        }
        for &r in &all {
            if !r.active() || !r.id.starts_with("C-") || !occurs(r, d) {
                continue;
            }
            let Some(s) = minute(r.f("start")) else {
                return fail("Missing event start");
            };
            let e = minute(r.f("end")).unwrap_or((s + 30).min(1440));
            if e <= s {
                return fail("Split overnight events at midnight");
            }
            if free[s..e]
                .iter()
                .enumerate()
                .any(|(j, v)| !v && s + j >= start && s + j < end)
            {
                risks.push(format!("Fixed conflict {}", r.id))
            }
            free[s..e].fill(false);
            blocks.push(format!(
                "{}-{} {}@{d}-01 {}",
                time(s),
                time(e),
                r.id,
                r.title
            ))
        }
        let capacity = free.iter().filter(|v| **v).count();
        let buffer = (capacity * percent).div_ceil(100);
        let mut budget = capacity - buffer;
        if days >= 7 && !caught && budget >= 120 {
            budget -= 60;
            caught = true;
            risks.push("60 min reserved for catch-up".into())
        }
        let mut used = 0;
        for &r in &all {
            let repeated = r.id.starts_with("R-") || r.id.starts_with("A-");
            if !repeated && !r.id.starts_with("T-") || !r.active() {
                continue;
            }
            let target = r.f("target_frequency");
            let (period, span) = if target.contains("month") {
                let beginning = d.with_day(1).unwrap();
                (
                    beginning,
                    ((beginning + Duration::days(32)).with_day(1).unwrap() - beginning).num_days(),
                )
            } else if target.contains("day") {
                (d, 1)
            } else {
                (
                    d - Duration::days(d.weekday().num_days_from_monday() as i64),
                    7,
                )
            };

            let goal = target
                .split(|c: char| !c.is_ascii_digit())
                .next()
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0);
            let count = counts.entry((r.id, period)).or_insert_with(|| {
                let mon = period;
                (0..span)
                    .filter(|j| {
                        let x = mon + Duration::days(*j);
                        let key = format!("{}@{x}-", r.id);
                        a.get("data/completed.md").is_some_and(|v| v.contains(&key))
                            || ((x < first || x >= first + Duration::days(days))
                                && a.get(&format!("schedule/{x}.md"))
                                    .is_some_and(|v| v.contains(&key)))
                    })
                    .count()
            });
            if repeated
                && (if goal > 0 {
                    *count >= goal
                } else {
                    !occurs(r, d)
                })
            {
                continue;
            }
            if repeated
                && a.get("data/completed.md")
                    .is_some_and(|v| v.contains(&format!("{}@{d}-", r.id)))
            {
                continue;
            }
            if r.f("work_date").parse::<NaiveDate>().is_ok_and(|x| x > d) && r.f("priority") != "P0"
            {
                continue;
            }
            if r.f("skip_policy").contains("previous 2 days")
                && r.f("last_done")
                    .parse::<NaiveDate>()
                    .is_ok_and(|x| (1..=2).contains(&(d - x).num_days()))
            {
                if let Some(n) = next(r.f("cadence"), d) {
                    skipped.insert(r.id.to_owned(), n.to_string());
                    risks.push(format!("Skipped {}", r.id))
                }
                continue;
            }
            let mut task = r;
            if repeated && !r.f("project").is_empty() {
                let Some(t) = all
                    .iter()
                    .find(|p| p.id == r.f("project") && p.active())
                    .and_then(|p| {
                        all.iter()
                            .find(|t| t.id == p.f("next_action_id") && t.active())
                    })
                else {
                    risks.push(format!("Missing next action {}", r.id));
                    continue;
                };
                task = *t
            } else if !repeated
                && all.iter().any(|p| {
                    p.f("next_action_id") == r.id
                        && all
                            .iter()
                            .any(|s| s.id.starts_with("R-") && s.active() && s.f("project") == p.id)
                })
            {
                continue;
            }
            let left = remaining.entry(task.id).or_insert(task.minutes());
            if repeated && task.id == r.id {
                *left = r.minutes()
            }
            if *left == 0 {
                continue;
            }
            let mut earliest = 0;
            let blocked = task
                .f("depends_on")
                .split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .any(|x| {
                    if all.iter().any(|y| y.id == x && y.f("status") == "done") {
                        return false;
                    }
                    if let Some(&(day, t)) = latest.get(x) {
                        if day == d {
                            earliest = earliest.max(t)
                        }
                        false
                    } else {
                        true
                    }
                });
            if blocked {
                risks.push(format!("Blocked {}", task.id));
                continue;
            }
            if task
                .f("earliest_start")
                .parse::<NaiveDate>()
                .is_ok_and(|x| d < x)
            {
                continue;
            }
            let mut requested = (*left).min(if repeated { r.minutes() } else { usize::MAX });
            while requested > 0 {
                let max_block = field(rules, "Maximum focused block")
                    .split_whitespace()
                    .next()
                    .and_then(|x| x.parse::<usize>().ok())
                    .unwrap_or(90)
                    .clamp(1, 1440);
                let mut n = requested.min(max_block);
                let deadline = bounds.get(task.id);
                let limit = match deadline {
                    Some(at) if at.date() == d => at.hour() as usize * 60 + at.minute() as usize,
                    Some(at) if at.date() < d => {
                        risks.push(format!("Overdue {} {}", task.f("priority"), task.title));
                        break;
                    }
                    _ => 1440,
                };
                let previous = a
                    .get(&format!("schedule/{d}.md"))
                    .and_then(|v| {
                        v.lines().find(|l| {
                            l.split_whitespace()
                                .any(|x| x == task.id || x.starts_with(&format!("{}@", r.id)))
                        })
                    })
                    .and_then(|l| l.get(..5))
                    .and_then(minute);
                let slot_for = |n| {
                    free[..limit]
                        .windows(n)
                        .enumerate()
                        .skip(earliest)
                        .filter(|(_, w)| w.iter().all(|b| *b))
                        .min_by_key(|(i, _)| previous.map_or(*i, |v| v.abs_diff(*i)))
                        .map(|(i, _)| i)
                };
                let mut slot = slot_for(n);
                if !repeated && task.f("splittable") == "yes" {
                    while n > 10 && (n > budget || slot.is_none()) {
                        n -= 5;
                        slot = slot_for(n)
                    }
                }
                if n > budget || slot.is_none() {
                    risks.push(format!("{} overflow {}", r.f("priority"), r.title));
                    break;
                }
                let s = slot.unwrap();
                let e = s + n;
                free[s..(e + 10).min(1440)].fill(false);
                let id = if repeated {
                    format!("{}@{d}-01", r.id)
                } else {
                    r.id.into()
                };
                blocks.push(format!(
                    "{}-{} {id} {} {}",
                    time(s),
                    time(e),
                    if r.id == task.id { "" } else { task.id },
                    task.title
                ));
                budget -= n;
                used += n;
                *left -= n;
                requested -= n;
                if *left == 0 {
                    latest.insert(task.id, (d, e));
                }
                if repeated && requested == 0 {
                    *count += 1;
                    planned.insert(r.id.to_owned(), d.to_string());
                }
            }
        }
        blocks.sort();
        let mut occupied = [false; 1440];
        for line in &blocks {
            let Some((s, e)) = line
                .split_whitespace()
                .next()
                .and_then(|x| x.split_once('-'))
                .and_then(|(s, e)| {
                    Some((minute(s)?, if e == "24:00" { 1440 } else { minute(e)? }))
                })
            else {
                return fail("Malformed block");
            };
            if s >= e || occupied[s..e].iter().any(|b| *b) {
                return fail(format!("Overloaded: overlapping fixed blocks on {d}"));
            }
            occupied[s..e].fill(true)
        }
        if used + buffer > capacity {
            return fail("Insufficient capacity");
        }
        if risks
            .iter()
            .any(|s| s.contains("P0 overflow") || s.contains("Fixed conflict"))
        {
            risks.insert(0, "OVERLOADED".into())
        }
        if i == days - 1 && days >= 7 && !caught {
            risks.push("No weekly catch-up capacity".into())
        }
        if d.weekday() == chrono::Weekday::Sun || i == days - 1 {
            for r in all
                .iter()
                .filter(|r| r.active() && r.f("target_frequency").contains("week"))
            {
                if let Some(n) = r
                    .f("target_frequency")
                    .split(|c: char| !c.is_ascii_digit())
                    .next()
                    .and_then(|v| v.parse::<usize>().ok())
                {
                    let short = n.saturating_sub(
                        *counts
                            .get(&(
                                r.id,
                                d - Duration::days(d.weekday().num_days_from_monday() as i64),
                            ))
                            .unwrap_or(&0),
                    );
                    if short > 0 {
                        risks.push(format!("{}: {short} sessions outstanding", r.title))
                    }
                }
            }
        }
        let text = format!(
            "# {d}\n{used} focus minutes · {buffer} min buffer\n{}\n{}",
            blocks.join("\n"),
            risks.join("\n")
        );
        changed.insert(format!("schedule/{d}.md"), text.clone());
        output.push(text)
    }
    if save {
        a.extend(changed);
        for (id, v) in planned {
            edit(a, &id, "last_planned", &v)?
        }
        for (id, v) in skipped {
            edit(a, &id, "next_due", &v)?
        }
    }
    Ok(output.join("\n\n"))
}
