use super::*;
use chrono::{Datelike, Duration, Timelike};
use planning::Advice;
pub(crate) fn minute(s: &str) -> Option<usize> {
    let (h, m) = s.split_once(':')?;
    let (h, m) = (h.parse::<usize>().ok()?, m.parse::<usize>().ok()?);
    (h < 24 && m < 60).then(|| h * 60 + m)
}
pub(crate) fn time(m: usize) -> String {
    format!("{:02}:{:02}", m / 60, m % 60)
}
fn weekday(s: &str, d: NaiveDate) -> bool {
    s.split(',')
        .any(|part| constraints::applies(part.trim(), d))
        || s.to_lowercase()
            .contains(&d.format("%A").to_string().to_lowercase())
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
    if let Some(value) = exception(r, d) {
        return value;
    }
    let fixed = r.id.starts_with("C-") || r.id.starts_with("P-");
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
    if rule == "yearly" {
        return anchor.is_some_and(|a| a.month() == d.month() && a.day() == d.day());
    }
    if let Some(a) = anchor {
        if a == d && (!constraints::valid_days(rule) || constraints::applies(rule, d)) {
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
fn free_now(a: &Files, all: &[Row], mut mins: usize) -> Result<usize> {
    let now = clock(a)?;
    let today = now.date_naive();
    let start = now.hour() as usize * 60 + now.minute() as usize;
    let profile = a.get("data/profile.md").map_or("", String::as_str);
    let mut constrain = |(s, e): (usize, usize)| {
        if start < e {
            mins = mins.min(s.saturating_sub(start))
        }
    };
    for event in all.iter().filter(|r| r.active() && r.id.starts_with("C-")) {
        for range in events(*event, today)? {
            constrain(range)
        }
    }
    if all.iter().any(|r| r.active() && !r.f("journey").is_empty()) {
        let plan = compute(&mut a.clone(), "today", false, &Advice::default(), true)?;
        for (s, e, key) in plan[0].text.lines().filter_map(rolling::block) {
            if journey::segment(key) {
                constrain((s, e))
            }
        }
    }
    for range in constraints::Constraints::read(profile).on(today) {
        constrain(range)
    }
    if let Some(schedule) = a.get(&format!("schedule/{today}.md")) {
        for range in schedule.lines().filter_map(|l| {
            l.strip_prefix("[locked] ")?
                .split_whitespace()
                .next()
                .and_then(window)
        }) {
            constrain(range)
        }
    }
    if let Some(end) = minute(field(profile, "Typical sleep time")) {
        mins = mins.min(end.saturating_sub(start))
    }
    if minute(field(profile, "Typical wake time")).is_some_and(|s| s > start) {
        mins = 0
    }
    if rolling::Changes::read(profile, now).day(today).busy > start {
        return Ok(0);
    }
    Ok(mins.min(1440 - start))
}
pub fn ready_now(a: &Files, all: &[Row], limit: usize) -> Result<impl Fn(Row) -> Option<usize>> {
    let now = clock(a)?;
    let day = now.date_naive();
    let start = now.hour() as usize * 60 + now.minute() as usize;
    let changes =
        rolling::Changes::read(a.get("data/profile.md").map_or("", String::as_str), now).day(day);
    let learned = medians(a);
    let free = free_now(a, all, limit)?;
    Ok(move |r: Row| {
        let n = estimate(r, &learned);
        (n <= free
            && start + n <= cutoff(r, day)
            && n > 0
            && changes.earliest(r) <= start
            && availability(all, r, day).iter().all(|w| fits(w, start, n)))
        .then_some(n)
    })
}
pub fn recommend(a: &Files, arg: &str) -> Result<String> {
    recommend_with(a, arg, &Advice::default())
}
pub fn recommend_with(a: &Files, arg: &str, advice: &Advice) -> Result<String> {
    let mut args = arg.split_whitespace();
    let mut mins = args.next().unwrap_or("30").parse::<usize>()?;
    let energy = args.next().unwrap_or("");
    let context = args.next().unwrap_or("");
    let all = rows(a);
    let now = clock(a)?;
    let today = now.date_naive();
    let start = now.hour() as usize * 60 + now.minute() as usize;
    let learned = medians(a);
    mins = free_now(a, &all, mins)?;
    let Some(r) = all
        .iter()
        .copied()
        .filter(|r| {
            eligible(&all, *r)
                && intent::ready(*r, today)
                && matches!(r.id.split('-').next(), Some("T" | "A"))
                && estimate(*r, &learned) <= mins
                && start + estimate(*r, &learned) <= cutoff(*r, today)
                && !r
                    .f("work_date")
                    .parse::<NaiveDate>()
                    .is_ok_and(|d| d > today)
                && (urgent(*r, today)
                    || advice
                        .windows(*r, today)
                        .iter()
                        .all(|ranges| fits(ranges, start, estimate(*r, &learned))))
                && availability(&all, *r, today)
                    .iter()
                    .all(|ranges| fits(ranges, start, estimate(*r, &learned)))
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
        .min_by_key(|r| (tier(*r, today), advice.order(*r), rank(*r)))
    else {
        return Ok("Take a break. No ready item fits.".into());
    };
    let cue = r.f("minimum_viable_progress");
    Ok(format!(
        "{} · {} ({} min)\n{} fits this window. Start with {}. Stop after that step if interrupted.",
        r.title,
        r.id,
        estimate(r, &learned),
        r.f("priority"),
        if cue.is_empty() {
            "two minutes of preparation"
        } else {
            cue
        }
    ))
}
fn due(r: Row) -> Option<NaiveDate> {
    r.f("due").split_whitespace().next()?.parse().ok()
}
fn cutoff(r: Row, d: NaiveDate) -> usize {
    if r.f("deadline_policy") != "hard" {
        return 1440;
    }
    match due(r) {
        Some(day) if day < d => 0,
        Some(day) if day == d => r
            .f("due")
            .split_whitespace()
            .nth(1)
            .and_then(minute)
            .unwrap_or(1440),
        _ => 1440,
    }
}
fn urgent(r: Row, d: NaiveDate) -> bool {
    r.f("priority") == "P0" || due(r).is_some_and(|at| at <= d)
}
fn tier(r: Row, d: NaiveDate) -> u8 {
    if r.f("kind") == "optional" && due(r).is_none() {
        return 5;
    }
    if !r.f("period_days").is_empty() {
        return 3;
    }
    match (r.f("priority"), due(r).is_some_and(|at| at <= d)) {
        ("P0", true) => 0,
        ("P1", true) => 1,
        ("P0", _) => 2,
        (_, true) => 3,
        ("P1", _) => 4,
        ("P3", _) => 6,
        _ => 5,
    }
}
pub fn plan(a: &mut Files, arg: &str, save: bool) -> Result<String> {
    guided(a, arg, save, &Advice::default())
}
pub fn span(a: &Files, arg: &str) -> Result<(NaiveDate, i64)> {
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
    Ok((first, days))
}
pub fn guided(a: &mut Files, arg: &str, save: bool, advice: &Advice) -> Result<String> {
    Ok(compute(a, arg, save, advice, false)?
        .into_iter()
        .map(|day| day.text)
        .collect::<Vec<_>>()
        .join("\n\n"))
}
pub struct DayPlan {
    pub text: String,
    pub flexible: usize,
    pub pending: usize,
    pub queue: Vec<String>,
    pub capacity: usize,
}
pub fn simulate(a: &Files, advice: &Advice) -> Result<Vec<DayPlan>> {
    compute(&mut a.clone(), "today 30", false, advice, true)
}
fn compute(
    a: &mut Files,
    arg: &str,
    save: bool,
    advice: &Advice,
    rolling: bool,
) -> Result<Vec<DayPlan>> {
    let (first, days) = span(a, arg)?;
    let now = clock(a)?;
    let today = now.date_naive();
    let learned = medians(a);
    let mut all = rows(a);
    let history = activity::history(a);
    let active = history
        .iter()
        .find(|(_, entry)| entry.started.is_some())
        .map(|(id, _)| activity::base(id));
    let progress = |key: &str, r: Row| {
        let n = estimate(r, &learned);
        history
            .get(key)
            .map_or(n, |t| t.remaining(n, !r.f("remaining_min").is_empty()))
    };
    all.sort_by_key(|r| rank(*r));
    let mut changed = Files::new();
    let mut planned = std::collections::HashMap::new();
    let mut skipped = std::collections::HashMap::new();
    let mut ordered = Vec::new();
    // Propagate deadline pressure to prerequisites before selecting other work.
    let mut priority: std::collections::HashMap<_, _> = all
        .iter()
        .map(|r| {
            let mut level = tier(*r, first);
            if rolling && due(*r).is_some_and(|d| d < first + Duration::days(days)) {
                level = level.min(3)
            }
            (r.id, level)
        })
        .collect();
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
            let level = priority[r.id];
            for dep in r.f("depends_on").split(',').map(str::trim) {
                if let Some(previous) = priority.get_mut(dep)
                    && *previous > level
                {
                    *previous = level;
                    advanced = true;
                }
            }
            if let Some(end) = bounds.get(r.id).copied() {
                let start = end - Duration::minutes(estimate(*r, &learned).min(525600) as i64 + 10);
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
    // With the same deadline, give scarce windows first choice.
    all.sort_by_cached_key(|r| {
        (
            priority[r.id],
            bounds
                .get(r.id)
                .copied()
                .unwrap_or(chrono::NaiveDateTime::MAX),
            if rolling {
                r.f("available_windows")
                    .split(',')
                    .filter_map(constraints::availability_window)
                    .map(|(_, (s, e))| e - s)
                    .reduce(|x, y| x + y)
                    .unwrap_or(usize::MAX)
            } else {
                0
            },
            advice.order(*r),
            rank(*r),
        )
    });
    if rolling
        && let Some(id) = active
        && let Some(i) = all.iter().position(|r| r.id == id)
    {
        let action = all.remove(i);
        all.insert(0, action);
    }
    let mut pending: std::collections::HashSet<_> =
        all.iter().filter(|r| r.active()).map(|r| r.id).collect();
    while !all.is_empty() {
        let Some(index) = all.iter().position(|r| {
            !r.f("depends_on")
                .split(',')
                .any(|id| pending.contains(id.trim()))
        }) else {
            return fail("Dependency cycle");
        };
        pending.remove(all[index].id);
        ordered.push(all.remove(index));
    }
    let all = ordered;
    let mut latest = std::collections::HashMap::new();
    let mut output = vec![];
    let profile = a.get("data/profile.md").map_or("", String::as_str);
    let ruleset = constraints::Constraints::read(profile);
    let rules = a.get("data/planning-rules.md").map_or("", String::as_str);
    let percent = field(rules, "Daily discretionary buffer")
        .split_whitespace()
        .next()
        .and_then(|x| x.parse::<usize>().ok())
        .unwrap_or(15)
        .min(100);
    let mut remaining: std::collections::HashMap<_, _> = all
        .iter()
        .filter(|r| r.id.starts_with("T-"))
        .map(|r| (r.id, progress(r.id, *r)))
        .collect();
    let transition = field(profile, "Transition minutes")
        .parse::<usize>()
        .unwrap_or(10)
        .min(120);
    let completed = a.get("data/completed.md").map_or("", String::as_str);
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
            if rolling && !line.starts_with("[locked] ") {
                continue;
            }
            let line = line.trim_start_matches("[locked] ");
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
    let project_actions: std::collections::HashSet<_> = all
        .iter()
        .filter(|p| {
            !p.f("next_action_id").is_empty()
                && all
                    .iter()
                    .any(|s| s.project_focus() && s.active() && s.f("project") == p.id)
        })
        .map(|p| p.f("next_action_id"))
        .collect();
    let project_preferences: std::collections::HashMap<_, _> = all
        .iter()
        .filter(|r| r.id.starts_with("PRJ-") && r.active())
        .map(|r| (r.id, r.f("preferred_windows")))
        .collect();
    // A lock on day 12 already owns its effort on day one.
    if rolling {
        for offset in 0..days {
            let day = first + Duration::days(offset);
            if let Some(text) = a.get(&format!("schedule/{day}.md")) {
                for line in text.lines().filter_map(|l| l.strip_prefix("[locked] ")) {
                    let mut fields = line.split_whitespace();
                    if let Some((s, e)) = fields.next().and_then(window) {
                        for id in fields.take(2) {
                            if let Some(left) = remaining.get_mut(id) {
                                *left = left.saturating_sub(e - s);
                            }
                        }
                    }
                }
            }
        }
    }
    let mut counts = std::collections::HashMap::new();
    let mut served = std::collections::HashMap::new();
    let mut locked_effort = std::collections::HashMap::new();
    let adjustments = rolling::Changes::read(profile, now);
    let prerequisites: std::collections::HashSet<_> = all
        .iter()
        .flat_map(|r| r.f("depends_on").split(',').map(str::trim))
        .collect();
    let mut share = std::collections::HashMap::new();
    for r in &all {
        if let Ok(day) = r.f("last_done").parse::<NaiveDate>() {
            served.insert(r.id, day);
        }
    }
    let mut held = std::collections::HashSet::new();
    let mut caught = false;
    for i in 0..days {
        let d = first
            .checked_add_signed(Duration::days(i))
            .ok_or("Invalid date")?;
        let explicit_wake = minute(field(profile, "Typical wake time"));
        let mut start = explicit_wake.unwrap_or(540);
        if d == today {
            start = start.max(now.hour() as usize * 60 + now.minute() as usize)
        }
        let end = minute(field(profile, "Typical sleep time")).unwrap_or(1260);
        let mut free = [false; 1440];
        // A stated journey can start before the default working day, but never before an explicit wake time.
        let wake = explicit_wake.unwrap_or(0);
        if wake < end {
            free[wake..end].fill(true)
        }
        let mut queue = vec![];
        let mut blocks = vec![];
        let mut retained = Vec::new();
        let changes = adjustments.day(d);
        if rolling {
            // Reconsider all unlocked work including a block in progress.
            previous_blocks(a, d, 0, &mut free, &mut locked_effort, &mut retained)?;
        } else {
            previous_blocks(a, d, start, &mut free, &mut remaining, &mut retained)?;
        }
        for line in &retained {
            let mut parts = line.trim_start_matches("[locked] ").split_whitespace();
            if let Some((_, e)) = parts.next().and_then(window) {
                for id in parts.take(2) {
                    if let Some((&task, &0)) = remaining.get_key_value(id) {
                        latest.insert(task, (d, e));
                    }
                }
            }
        }
        use chrono::TimeZone;
        let zone = now.timezone();
        let midnight = d.and_hms_opt(0, 0, 0).unwrap();
        let valid = |m| {
            zone.from_local_datetime(&(midnight + Duration::minutes(m)))
                .single()
                .is_some()
        };
        if zone.offset_from_local_datetime(&midnight)
            != zone.offset_from_local_datetime(&(midnight + Duration::days(1)))
        {
            for (m, v) in free.iter_mut().enumerate() {
                *v &= valid(m as i64) && valid(m as i64 + 1)
            }
        }
        let mut risks = vec![];
        if changes.busy > start {
            free[start..changes.busy].fill(false);
            risks.push(format!("Unavailable until {}", time(changes.busy)));
            if retained
                .iter()
                .filter_map(|l| l.strip_prefix("[locked] "))
                .filter_map(|l| window(l.split_whitespace().next()?))
                .any(|(s, e)| e > start && s < changes.busy)
            {
                risks.push("Fixed conflict with interruption".into())
            }
        }
        for (s, e) in ruleset.on(d) {
            free[s..e].fill(false);
        }
        if i == 0 {
            risks.extend(ruleset.questions().take(1))
        }
        if minute(field(profile, "Typical wake time")).is_none()
            || minute(field(profile, "Typical sleep time")).is_none()
        {
            risks.push("Assumed availability 09:00-21:00 where missing".into())
        }
        for &r in &all {
            if !r.active() || !r.id.starts_with("C-") {
                continue;
            }
            for (s, e) in events(r, d)? {
                if !valid(s as i64) || !valid(e as i64) {
                    return fail("Calendar time ambiguous or missing at clock change");
                }
                if free[s..e]
                    .iter()
                    .enumerate()
                    .any(|(j, v)| !*v && s + j >= start && s + j < end)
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
                ));
            }
        }
        journey::place(a, &all, d, &mut free, &mut blocks, &mut risks)?;
        free[..start].fill(false);
        if rolling && i % 7 == 0 {
            caught = false;
        }
        let initial_free = free;
        let capacity = free.iter().filter(|v| **v).count();
        let buffer = (capacity * percent).div_ceil(100);
        let mut budget = capacity - buffer;
        if days >= 7
            && !caught
            && (!rolling
                || !all.iter().any(|r| {
                    r.active()
                        && bounds
                            .get(r.id)
                            .is_some_and(|at| at.date() <= d + Duration::days(1))
                        && remaining.get(r.id).is_some_and(|n| *n > 0)
                }))
            && budget >= 120
            && !all.iter().any(|r| {
                r.active() && priority[r.id] <= 2 && remaining.get(r.id).is_some_and(|n| *n > 0)
            })
        {
            budget -= 60;
            caught = true;
            risks.push("60 min reserved for catch-up".into())
        }
        let energy_by_period = ["Morning", "Afternoon", "Evening"]
            .map(|period| constraints::energy(field(profile, period)));
        let mut used = 0;
        let (mut flexible, mut pending) = (0, 0);
        // Reorder only independent discretionary work. Dependency and deadline
        // order is protected. Rotate by previous service, then by group load.
        let mut candidates = all.clone();
        if rolling {
            let tail = &mut candidates[..];
            let independent = |r: &Row| {
                !bounds.contains_key(r.id)
                    && !prerequisites.contains(r.id)
                    && r.f("depends_on").is_empty()
                    && matches!(r.id.split('-').next(), Some("T" | "R" | "A"))
            };
            // Protect peers whose entire slot survived fixed reservations
            // before looking for a new home for displaced work.
            let displaced = |r: &Row| {
                if i >= 7 {
                    return 0;
                }
                let Some(&(_, s, e)) = advice
                    .anchors
                    .get(r.id)
                    .and_then(|v| v.iter().find(|(day, s, _)| *day == d && *s >= start))
                else {
                    return 2;
                };
                if free
                    .get(s..e)
                    .is_some_and(|interval| interval.iter().all(|m| *m))
                {
                    0
                } else {
                    1
                }
            };
            // Preserve independent peers in their original priority tier.
            // Leave every dependency and deadline at its topological position.
            if i < 7 {
                for level in [2, 4] {
                    let peer = |r: &Row| independent(r) && priority[r.id] == level;
                    let mut peers: Vec<_> = tail.iter().copied().filter(peer).collect();
                    peers.sort_by_key(|r| {
                        (
                            active != Some(r.id),
                            intent::windows(&all, *r, d, true).is_empty(),
                            displaced(r),
                        )
                    });
                    for (slot, r) in tail.iter_mut().filter(|r| peer(r)).zip(peers) {
                        *slot = r;
                    }
                }
            }
            let discretionary = |r: &Row| independent(r) && priority[r.id] >= 5;
            let mut flexible: Vec<_> = tail.iter().copied().filter(discretionary).collect();
            flexible.sort_by_cached_key(|r| {
                let last = served.get(r.id).copied();
                let group = r.f("project");
                (
                    active != Some(r.id),
                    intent::windows(&all, *r, d, true).is_empty(),
                    changes.high > start && r.f("energy") != "high",
                    displaced(r),
                    last,
                    share.get(group).copied().unwrap_or(0usize),
                    advice.offered.get(r.id).copied(),
                    priority[r.id],
                    advice.order(*r),
                )
            });
            for (slot, r) in tail.iter_mut().filter(|r| discretionary(r)).zip(flexible) {
                *slot = r;
            }
        }
        // Protect running work and urgent recovery, then fit calendar effort
        // before the rest of the discretionary queue.
        let split = candidates
            .iter()
            .position(|r| {
                r.active()
                    && matches!(r.id.split('-').next(), Some("T" | "R" | "A"))
                    && active != Some(r.id)
                    && priority[r.id] > 3
            })
            .unwrap_or(candidates.len());
        let mut calendar_day = calendar::Day {
            date: d,
            all: &all,
            advice,
            changes: &changes,
            transition,
            held: &mut held,
        };
        let ordered = candidates[..split]
            .iter()
            .map(Some)
            .chain([None])
            .chain(candidates[split..].iter().map(Some));
        for (candidate, occurrence) in ordered.flat_map(|candidate| {
            let times = candidate.map_or(1, |r| {
                if r.id.starts_with("A-") || r.id.starts_with("R-") {
                    daily_count(*r)
                } else {
                    1
                }
            });
            (1..=times).map(move |n| (candidate, n))
        }) {
            let Some(&r) = candidate else {
                (flexible, pending) =
                    calendar_day.place(&mut free, &mut budget, &mut blocks, &mut risks);
                continue;
            };
            let repeated = r.id.starts_with("R-") || r.id.starts_with("A-");
            if !repeated && !r.id.starts_with("T-") || !r.active() {
                continue;
            }
            if !intent::ready(r, d) {
                continue;
            }
            let monthly = intent::bounds(r, d);
            if let Some((lo, hi)) = monthly
                && (d < lo || d > hi || intent::fulfilled(a, r, d))
            {
                continue;
            }
            let target = if monthly.is_some() {
                "1/month"
            } else {
                r.f("target_frequency")
            };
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
                    .map(|j| {
                        let x = mon + Duration::days(j);
                        (1..=daily_count(r))
                            .filter(|n| {
                                let key = format!("{}@{x}-{n:02}", r.id);
                                completed.contains(&key)
                                    || ((x < first || x >= first + Duration::days(days))
                                        && x >= today
                                        && a.get(&format!("schedule/{x}.md"))
                                            .is_some_and(|v| v.contains(&key)))
                            })
                            .count()
                    })
                    .sum()
            });
            let key = format!("{}@{d}-{occurrence:02}", r.id);
            if repeated {
                if exception(r, d) == Some(false) || completed.contains(&key) {
                    continue;
                }
                if retained.iter().any(|line| line.contains(&key)) {
                    served.insert(r.id, d);
                    *count += 1;
                    continue;
                }
                let missed = r.f("skip_policy") == "catch up"
                    && r.f("kind") != "workload"
                    && d == today
                    && occurrence == 1
                    && r.f("next_due").parse::<NaiveDate>().is_ok_and(|x| x < d)
                    && r.f("last_done") != d.to_string()
                    && !r
                        .f("repeat_until")
                        .parse::<NaiveDate>()
                        .is_ok_and(|end| end < d);
                if goal > 0 {
                    if rolling
                        && span > 1
                        && goal > 1
                        && exception(r, d) != Some(true)
                        && let Some(last) = served.get(r.id)
                        && (d - *last).num_days() < span / goal as i64
                    {
                        continue;
                    }
                    if (*count >= goal && exception(r, d) != Some(true))
                        || r.f("repeat_until")
                            .parse::<NaiveDate>()
                            .is_ok_and(|x| x < d)
                        || r.f("next_due").parse::<NaiveDate>().is_ok_and(|x| x > d)
                    {
                        continue;
                    }
                } else if !occurs(r, d) {
                    if !missed {
                        continue;
                    }
                    risks.push(format!("Catch-up for missed {}", r.title));
                }
            }
            if r.f("work_date").parse::<NaiveDate>().is_ok_and(|x| x > d) {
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
            if r.project_focus() {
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
                && project_actions.contains(r.id)
                && priority[r.id] > if rolling { 3 } else { 2 }
            {
                continue;
            }
            if !intent::ready(task, d) {
                continue;
            }
            let left = remaining.entry(task.id).or_insert(estimate(task, &learned));
            if repeated && task.id == r.id {
                *left = progress(&key, r)
            }
            if *left == 0 {
                continue;
            }
            let mut earliest = changes.earliest(task).max(changes.earliest(r));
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
                .f("work_date")
                .parse::<NaiveDate>()
                .is_ok_and(|v| v > d)
                || task
                    .f("earliest_start")
                    .parse::<NaiveDate>()
                    .is_ok_and(|x| d < x)
            {
                continue;
            }
            let protected = active == Some(r.id)
                || priority[task.id] <= 2
                || urgent(task, d)
                || (rolling
                    && bounds
                        .get(task.id)
                        .is_some_and(|at| at.date() < first + Duration::days(days)));
            if !protected && (advice.later(task, d) || advice.later(r, d)) {
                risks.push(format!("Deferred {} for a later day", task.id));
                continue;
            }
            let mut requested = (*left).min(if repeated && task.id != r.id {
                estimate(r, &learned)
            } else {
                usize::MAX
            });
            let mut required = availability(&all, r, d);
            if task.id != r.id {
                required.extend(availability(&all, task, d));
            }
            let opportunities = intent::windows(&all, task, d, true);
            let mut suggested = advice.windows(task, d);
            if task.id != r.id {
                suggested.extend(advice.windows(r, d))
            }
            let preferred = if !r.f("preferred_windows").is_empty() {
                r.f("preferred_windows")
            } else if !task.f("preferred_windows").is_empty() {
                task.f("preferred_windows")
            } else {
                project_preferences
                    .get(r.f("project"))
                    .copied()
                    .unwrap_or("")
            };
            let windows = preferred
                .split(',')
                .filter_map(|s| preference(s, end))
                .collect::<Vec<_>>();
            if !preferred.is_empty() && windows.is_empty() {
                risks.push(format!("Check preferred time for {}", r.id));
            }
            let need = constraints::energy(task.f("energy"));
            if rolling
                && !r.project_focus()
                && intent::ready(task, d)
                && requested > 0
                && requested <= capacity - buffer
                && earliest < 1440
                && task.f("depends_on").is_empty()
            {
                let duration = requested;
                if initial_free[..cutoff(task, d)]
                    .windows(duration)
                    .enumerate()
                    .skip(earliest)
                    .any(|(at, w)| {
                        w.iter().all(|v| *v)
                            && required.iter().all(|ranges| fits(ranges, at, duration))
                            && (protected
                                || suggested.iter().all(|ranges| fits(ranges, at, duration)))
                    })
                {
                    queue.push(if repeated {
                        key.clone()
                    } else {
                        r.id.to_owned()
                    });
                }
            }
            if budget == 0 {
                risks.push(format!("{} overflow {}", r.f("priority"), r.title));
                continue;
            }
            let late = bounds.get(task.id).is_some_and(|at| {
                *at <= d.and_hms_opt(0, 0, 0).unwrap() + Duration::minutes(start as i64)
            });
            if late {
                let label = if due(task).is_some_and(|day| day <= d) {
                    "Overdue"
                } else {
                    "Prerequisite late"
                };
                risks.push(format!("{label} {} {}", task.f("priority"), task.id));
            }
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
                    Some(at) if !late && at.date() == d => {
                        at.hour() as usize * 60 + at.minute() as usize
                    }
                    _ => 1440,
                };
                let previous = advice.anchor(r.id, d, earliest.max(start)).or_else(|| {
                    a.get(&format!("schedule/{d}.md"))
                        .and_then(|v| {
                            v.lines().find(|l| {
                                l.split_whitespace()
                                    .any(|x| x == task.id || x.starts_with(&format!("{}@", r.id)))
                            })
                        })
                        .and_then(|l| l.get(..5))
                        .and_then(minute)
                });
                let i_day = i;
                let suitable = |s, n| suggested.iter().all(|ranges| fits(ranges, s, n));
                let slot_for = |n: usize, limit: usize| {
                    free[..limit.min(cutoff(task, d))]
                        .windows(n)
                        .enumerate()
                        .skip(earliest)
                        .filter(|(i, w)| {
                            w.iter().all(|b| *b)
                                && (protected || suitable(*i, n))
                                && required.iter().all(|ranges| fits(ranges, *i, n))
                        })
                        .min_by_key(|(i, _)| {
                            let period = match i {
                                0..720 => 0,
                                720..1020 => 1,
                                _ => 2,
                            };
                            let mismatch = match need {
                                None => 0,
                                Some(need) => match energy_by_period[period] {
                                    Some(level) if level == need => 0,
                                    None => 1,
                                    _ => 2,
                                },
                            };
                            let outside = !windows.is_empty()
                                && !windows.iter().any(|(s, e)| i >= s && *i + n <= *e);
                            let distance = previous.map_or(*i, |v| v.abs_diff(*i));
                            let running = active == Some(r.id);
                            let near = i_day == 0 && previous.is_some_and(|s| s < start + 120);
                            (
                                if running { *i } else { 0 },
                                changes.high > start && need == Some("high") && *i >= changes.high,
                                !suitable(*i, n),
                                !opportunities.is_empty() && !fits(&opportunities, *i, n),
                                near && distance > 0,
                                outside,
                                i_day < 7 && previous.is_some() && distance > 0,
                                mismatch,
                                if i_day < 7 { distance } else { *i },
                            )
                        })
                        .map(|(i, _)| i)
                };
                let mut slot = if n <= budget {
                    slot_for(n, limit)
                } else {
                    None
                };
                if !repeated && task.f("splittable") == "yes" {
                    while n > 10 && (n > budget || slot.is_none()) {
                        n = (n - 5).min(budget.max(10));
                        slot = slot_for(n, limit)
                    }
                }
                if rolling && limit < 1440 && n <= budget && slot.is_none() {
                    slot = slot_for(n, 1440);
                    if slot.is_some() {
                        risks.push(format!("Cannot meet time for {}. Recovery today.", task.id));
                    }
                }
                if n > budget || slot.is_none() {
                    risks.push(format!("{} overflow {}", r.f("priority"), r.title));
                    break;
                }
                let s = slot.unwrap();
                if !windows.is_empty() && !fits(&windows, s, n) {
                    risks.push(format!("Outside preferred time for {}", r.id));
                }
                if !suitable(s, n) {
                    risks.push(format!("Check timing for urgent {}", task.id));
                }
                let e = s + n;
                free[s.saturating_sub(transition)..(e + transition).min(1440)].fill(false);
                let id = if repeated { key.clone() } else { r.id.into() };
                blocks.push(format!(
                    "{}-{} {id} {} {}",
                    time(s),
                    time(e),
                    if r.id == task.id { "" } else { task.id },
                    task.title
                ));
                served.insert(r.id, d);
                let group = r.f("project");
                if !group.is_empty() {
                    *share.entry(group).or_insert(0usize) += n
                }
                budget -= n;
                used += n;
                *left -= n;
                requested -= n;
                earliest = e;
                if *left == 0 {
                    latest.insert(task.id, (d, e));
                }
                if repeated && requested == 0 {
                    *count += 1;
                    planned.insert(r.id.to_owned(), d.to_string());
                }
            }
        }
        for task in all.iter().filter(|t| {
            t.id.starts_with("T-")
                && matches!(t.f("priority"), "P0" | "P1")
                && due(**t).is_some_and(|day| day <= d)
                && matches!(t.f("status"), "" | "active" | "blocked")
        }) {
            if let Some(&left) = remaining.get(task.id)
                && left > 0
            {
                let reason = if !task.active() {
                    "blocked"
                } else if ["earliest_start", "work_date"]
                    .iter()
                    .any(|k| task.f(k).parse::<NaiveDate>().is_ok_and(|x| x > d))
                {
                    "future start"
                } else if !task.f("depends_on").is_empty()
                    && risks.iter().any(|s| s == &format!("Blocked {}", task.id))
                {
                    "dependency"
                } else {
                    "no feasible slot"
                };
                risks.push(format!(
                    "Outstanding {} {} {} ({left} min, {reason})",
                    task.f("priority"),
                    task.id,
                    task.title
                ));
            }
        }
        journey::companions(&all, d, &mut blocks);
        blocks.extend(retained);
        blocks.sort_by_key(|l| l.split_whitespace().find_map(window));
        let mut occupied = [false; 1440];
        for line in &blocks {
            let Some((s, e)) = line
                .trim_start_matches("[done] ")
                .trim_start_matches("[locked] ")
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
                if rolling && s < e {
                    risks.push(format!("Fixed conflict on {d}"));
                } else {
                    return fail(format!("Overloaded: overlapping fixed blocks on {d}"));
                }
            }
            occupied[s..e].fill(true)
        }
        if used + flexible + pending + buffer > capacity {
            return fail("Insufficient capacity");
        }
        if risks.iter().any(|s| {
            s.contains("P0 overflow")
                || s.starts_with("Outstanding P0")
                || s.contains("Fixed conflict")
        }) {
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
        if rolling {
            // The monthly projection already accounts for flexible carryover.
            risks.retain(|line| {
                !line.starts_with("P3 overflow") && !line.starts_with("P2 overflow")
            });
        }
        let calendar = if flexible + pending > 0 {
            format!(" · {flexible} flexible calendar min · {pending} pending min")
        } else {
            String::new()
        };
        let text = format!(
            "# {d}\n{used} focus minutes · {buffer} min buffer{calendar}\n{}\n{}",
            blocks.join("\n"),
            risks.join("\n")
        );
        changed.insert(format!("schedule/{d}.md"), text.clone());
        output.push(DayPlan {
            queue,
            capacity,
            text,
            flexible,
            pending,
        })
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
    Ok(output)
}

pub(crate) fn exception(r: Row, d: NaiveDate) -> Option<bool> {
    if r.f("except").split(',').any(|x| x.trim().parse() == Ok(d)) {
        return Some(false);
    }
    for pair in r.f("postpone").split(',') {
        if let Some((from, to)) = pair.trim().split_once('>') {
            if from.parse() == Ok(d) {
                return Some(false);
            }
            if to.parse() == Ok(d) {
                return Some(true);
            }
        }
    }
    None
}

pub fn valid_event_time(r: Row) -> bool {
    let Some(s) = minute(r.f("start")) else {
        return false;
    };
    match r.f("end") {
        "" | "24:00" => true,
        end => minute(end).is_some_and(|e| s != e),
    }
}
pub(crate) fn events(r: Row, d: NaiveDate) -> Result<Vec<(usize, usize)>> {
    let mut ranges = vec![];
    if r.f("start").is_empty() {
        return Ok(window(calendar::assigned(r, d)).into_iter().collect());
    }
    if !valid_event_time(r) {
        return Ok(ranges);
    }
    let today = occurs(r, d);
    let yesterday = occurs(r, d.pred_opt().ok_or("Date outside supported range")?);
    if !today && !yesterday {
        return Ok(ranges);
    }
    let s = minute(r.f("start")).ok_or("Missing event start")?;
    let e = match r.f("end") {
        "" => s + 30,
        "24:00" => 1440,
        end => minute(end).ok_or("Invalid event end")?,
    };
    if e == s {
        return fail("Zero-length calendar event");
    }
    if today {
        ranges.push((s, if e < s { 1440 } else { e.min(1440) }))
    }
    if yesterday && (e < s || e > 1440) && e % 1440 > 0 {
        ranges.push((0, e % 1440))
    }
    Ok(ranges)
}

type Window = (usize, usize);

fn fits(ranges: &[Window], start: usize, duration: usize) -> bool {
    ranges
        .iter()
        .any(|&(s, e)| s <= start && start.saturating_add(duration) <= e)
}

// Ranges in one record are alternatives. A project and its members must all fit.
pub(crate) fn availability(all: &[Row], item: Row, day: NaiveDate) -> Vec<Vec<Window>> {
    let project = item.f("project");
    let parent = if project.is_empty() {
        None
    } else {
        all.iter().find(|p| p.id == project).copied()
    };
    let shared = all.iter().copied().filter(|rule| {
        rule.active()
            && rule.id.starts_with("M-")
            && ["participants", "environment"].iter().any(|k| {
                rule.f(k).split(',').map(str::trim).any(|label| {
                    !label.is_empty()
                        && std::iter::once(item).chain(parent).any(|r| {
                            r.f(k)
                                .split(',')
                                .any(|v| v.trim().eq_ignore_ascii_case(label))
                        })
                })
            })
    });
    let mut required: Vec<Vec<Window>> = std::iter::once(item)
        .chain(parent)
        .chain(shared)
        .filter_map(|r| {
            let text = r.f("available_windows");
            if text.is_empty() {
                return None;
            }
            Some(
                text.split(',')
                    .filter_map(constraints::availability_window)
                    .filter(|(days, _)| constraints::applies(days, day))
                    .map(|(_, hours)| hours)
                    .collect(),
            )
        })
        .collect();
    for (s, e) in intent::windows(all, item, day, false) {
        required.push(vec![(0, s), (e, 1440)])
    }
    required
}

pub(crate) fn preference(text: &str, sleep: usize) -> Option<Window> {
    match text.trim().to_ascii_lowercase().as_str() {
        "any" | "any time" | "any free window" | "flexible" => Some((0, 1440)),
        "morning" => Some((0, 720)),
        "afternoon" => Some((720, 1020)),
        "evening" => Some((1020, sleep)),
        "before bed" | "evening before bed" => Some((sleep.saturating_sub(120).max(1020), sleep)),
        _ => window(text),
    }
}

pub(crate) fn window(text: &str) -> Option<(usize, usize)> {
    let (s, e) = text.trim().split_once('-')?;
    let (s, e) = (
        minute(s.trim())?,
        if e.trim() == "24:00" {
            1440
        } else {
            minute(e.trim())?
        },
    );
    (s < e).then_some((s, e))
}

fn medians(a: &Files) -> std::collections::HashMap<String, usize> {
    let mut history = std::collections::HashMap::<String, Vec<usize>>::new();
    if let Some(log) = a.get("data/completed.md") {
        for entry in log.split("\n### ").skip(1) {
            if let Some(title) = entry.lines().next().and_then(|l| l.splitn(3, " - ").nth(2))
                && let Ok(n) = field(entry, "actual_min").parse()
                && (1..=525600).contains(&n)
            {
                history.entry(title.to_lowercase()).or_default().push(n)
            }
        }
    }
    history
        .into_iter()
        .filter(|(_, v)| v.len() >= 3)
        .map(|(title, mut v)| {
            v.sort_unstable();
            let n = v.len();
            (title, (v[(n - 1) / 2] + v[n / 2]) / 2)
        })
        .collect()
}
fn estimate(r: Row, learned: &std::collections::HashMap<String, usize>) -> usize {
    if ["estimate_min", "remaining_min", "min_duration"]
        .iter()
        .all(|k| r.f(k).is_empty())
    {
        learned.get(&r.title.to_lowercase()).copied().unwrap_or(30)
    } else {
        r.minutes()
    }
}

pub fn daily_count(r: Row) -> usize {
    r.f("target_frequency")
        .strip_suffix("/day")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(1)
        .clamp(1, 24)
}
fn previous_blocks(
    a: &Files,
    d: NaiveDate,
    start: usize,
    free: &mut [bool],
    remaining: &mut std::collections::HashMap<&str, usize>,
    blocks: &mut Vec<String>,
) -> Result<()> {
    let Some(old) = a.get(&format!("schedule/{d}.md")) else {
        return Ok(());
    };
    for line in old.lines() {
        let locked = line.starts_with("[locked] ");
        let done = line.starts_with("[done] ");
        let raw = line
            .trim_start_matches("[done] ")
            .trim_start_matches("[locked] ");
        let mut terms = raw.split_whitespace();
        let Some((s, e)) = terms.next().and_then(window) else {
            continue;
        };
        if !locked
            && !done
            && (s >= start || terms.clone().next().is_some_and(|id| id.starts_with("C-")))
        {
            continue;
        }
        if !done && !locked && e <= start {
            continue;
        }
        if locked || !done {
            for id in terms.take(2) {
                if let Some(n) = remaining.get_mut(id) {
                    *n = n.saturating_sub(e - s);
                }
            }
        }
        free[s..e].fill(false);
        blocks.push(line.to_string());
    }
    Ok(())
}

pub fn lock(a: &mut Files, arg: &str, lock: bool) -> Result<String> {
    let (day, at) = arg.split_once(' ').ok_or("Specify YYYY-MM-DD HH:MM")?;
    let day = day.parse::<NaiveDate>()?;
    let start = minute(at).ok_or("Specify HH:MM")?;
    let file = a
        .get_mut(&format!("schedule/{day}.md"))
        .ok_or("No plan for that day")?;
    let mut lines = file.lines().map(String::from).collect::<Vec<_>>();
    for line in &mut lines {
        let raw = line.trim_start_matches("[locked] ");
        let mut parts = raw.split_whitespace();
        if parts
            .next()
            .and_then(window)
            .is_some_and(|(s, _)| s == start)
            && parts.next().is_some_and(|id| {
                id.starts_with("T-") || id.starts_with("A-") || id.starts_with("R-")
            })
        {
            *line = if lock {
                format!("[locked] {raw}")
            } else {
                raw.into()
            };
            *file = lines.join("\n");
            return Ok(format!(
                "{} {day} {at}",
                if lock { "Locked" } else { "Unlocked" }
            ));
        }
    }
    fail("No flexible block at that time")
}
