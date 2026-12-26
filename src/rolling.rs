//! Single account-local allocation. A snapshot is evidence of intent, never completion.
use super::*;
use chrono::{DateTime, Duration, Timelike};
use chrono_tz::Tz;
use std::collections::HashMap;

pub struct Changes(Vec<(String, DateTime<Tz>)>);
#[derive(Default)]
pub struct DayChanges {
    pub busy: usize,
    context: Option<(String, usize)>,
    low: usize,
    pub high: usize,
    deferred: HashMap<String, usize>,
}
impl DayChanges {
    pub fn earliest(&self, r: Row) -> usize {
        let low = if r.f("energy") == "low" { 0 } else { self.low };
        let unavailable = self
            .context
            .as_ref()
            .filter(|(context, _)| {
                !matches!(r.f("context"), "" | "any") && r.f("context") != *context
            })
            .map_or(0, |(_, end)| *end);
        unavailable
            .max(low)
            .max(self.deferred.get(r.id).copied().unwrap_or(0))
    }
}
impl Changes {
    pub fn read(profile: &str, now: DateTime<Tz>) -> Self {
        Self(
            field(profile, "Temporary adjustments")
                .split(';')
                .filter_map(|entry| {
                    let (kind, at) = entry.trim().split_once(' ')?;
                    let end = DateTime::parse_from_rfc3339(at)
                        .ok()?
                        .with_timezone(&now.timezone());
                    (end > now).then(|| (kind.into(), end))
                })
                .collect(),
        )
    }
    pub fn day(&self, d: NaiveDate) -> DayChanges {
        let mut result = DayChanges::default();
        for (kind, end) in &self.0 {
            if end.date_naive() < d {
                continue;
            }
            let m = if end.date_naive() > d {
                1440
            } else {
                (end.hour() * 60 + end.minute()) as usize
            };
            match kind.as_str() {
                "busy" => result.busy = m,
                "low" => result.low = m,
                "high" => result.high = m,
                name if name.starts_with("context:") => {
                    result.context = Some((name[8..].into(), m))
                }
                id => {
                    result.deferred.insert(id.into(), m);
                }
            }
        }
        result
    }
}
pub fn adjust(a: &mut Files, arg: &str) -> Result<String> {
    let now = clock(a)?;
    let mut changes = Changes::read(a.get("data/profile.md").map_or("", String::as_str), now);
    let args = arg.split_whitespace().collect::<Vec<_>>();
    let msg = if args == ["clear"] {
        changes.0.clear();
        "Cleared temporary adjustments".into()
    } else {
        let place;
        let (kind, n) = match args.as_slice() {
            ["place", n, context] if !context.contains(';') => {
                place = format!("context:{context}");
                (place.as_str(), *n)
            }
            [k @ ("low" | "busy" | "high"), n] => (*k, *n),
            ["defer", n, id]
                if rows(a).iter().any(|r| {
                    r.active()
                        && r.id == *id
                        && matches!(r.id.split('-').next(), Some("T" | "A" | "R"))
                }) =>
            {
                (*id, *n)
            }
            _ => return fail("Use busy MINUTES, low MINUTES, defer MINUTES ID or clear"),
        };
        let n = n.parse::<i64>()?;
        if !(1..=1440).contains(&n) {
            return fail("Choose 1 to 1440 minutes");
        }
        let end = now + Duration::minutes(n);
        changes.0.retain(|(k, _)| {
            k != kind
                && !(matches!(kind, "low" | "high") && matches!(k.as_str(), "low" | "high"))
                && !(kind.starts_with("context:") && k.starts_with("context:"))
        });
        changes.0.push((kind.into(), end));
        format!("Temporary {kind} until {}", end.format("%Y-%m-%d %H:%M"))
    };
    if let ["defer", _, id] = args.as_slice() {
        let active = activity::running(a);
        let key = active
            .as_deref()
            .filter(|key| activity::base(key) == *id)
            .unwrap_or(id);
        activity::log(a, key, "defer");
    } else if args.first() == Some(&"busy")
        && let Some(key) = activity::running(a)
    {
        activity::log(a, &key, "pause");
    }
    let value = changes
        .0
        .iter()
        .map(|(kind, end)| {
            format!(
                "{kind} {}",
                end.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let profile = a.entry("data/profile.md".into()).or_default();
    *profile = set(profile, "Temporary adjustments", &value);
    Ok(msg)
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Timeline {
    pub first: NaiveDate,
    pub days: Vec<String>,
    pub queues: Vec<Vec<String>>,
    pub capacity: Vec<usize>,
    pub summary: String,
    pub alerts: Vec<String>,
}
pub fn block(line: &str) -> Option<(usize, usize, &str)> {
    let mut words = line.trim_start_matches("[locked] ").split_whitespace();
    let (s, e) = schedule::window(words.next()?)?;
    Some((s, e, words.next()?))
}
impl Timeline {
    pub fn build(a: &Files, advice: &planning::Advice) -> Result<Self> {
        let first = clock(a)?.date_naive();
        let allocation = schedule::simulate(a, advice)?;
        let mut days = Vec::with_capacity(30);
        let mut queues = Vec::new();
        let mut capacity = Vec::new();
        let mut held = [0; 5];
        let mut summary = planning::outlook(a, first)?;
        let mut alerts = calendar::warnings(a, advice, first);
        let mut placed = HashMap::new();
        let mut assigned = HashMap::<&str, usize>::new();
        let history = activity::history(a);
        let mut totals = [0; 5];
        for (i, day) in allocation.into_iter().enumerate() {
            totals[i / 7] += day.flexible;
            held[i / 7] += day.pending;
            queues.push(day.queue);
            capacity.push(day.capacity);
            days.push(day.text);
        }
        for (i, text) in days.iter().enumerate() {
            for line in text.lines() {
                if line.starts_with("Travel conflict:")
                    || line.starts_with("Calendar shortfall:")
                    || line.ends_with("sessions outstanding")
                    || line.starts_with("Fixed conflict")
                {
                    alerts.push(format!("{} {line}", first + Duration::days(i as i64)));
                }
                if let Some((s, e, id)) = block(line)
                    && !id.starts_with("C-")
                {
                    totals[i / 7] += e - s;
                    let key = id.split('@').next().unwrap_or(id);
                    placed.insert(key, (i, e));
                    *assigned.entry(key).or_default() += e - s;
                    if let Some(child) = line
                        .trim_start_matches("[locked] ")
                        .split_whitespace()
                        .nth(2)
                        .filter(|w| w.starts_with("T-"))
                    {
                        placed.insert(child, (i, e));
                        *assigned.entry(child).or_default() += e - s;
                    }
                }
            }
        }
        for (i, mins) in totals.iter().enumerate() {
            summary += &format!(
                "From {}: {mins} allocated work min, {} pending min\n",
                first + Duration::days((7 * i) as i64),
                held[i]
            );
        }
        for r in rows(a)
            .into_iter()
            .filter(|r| r.active() && r.minutes() > 0)
        {
            if !r.id.starts_with("T-") {
                if matches!(r.id.split('-').next(), Some("A" | "R"))
                    && !placed.contains_key(r.id)
                    && !r
                        .f("next_due")
                        .parse::<NaiveDate>()
                        .is_ok_and(|d| d >= first + Duration::days(30))
                    && !r
                        .f("repeat_until")
                        .parse::<NaiveDate>()
                        .is_ok_and(|d| d < first)
                {
                    summary += &format!("No session: {} {}\n", r.f("priority"), r.title);
                }
                continue;
            }
            let due = r
                .f("due")
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<NaiveDate>().ok());
            if !intent::ready(r, first) {
                summary += &format!("Waiting for {}: {}\n", r.f("trigger"), r.title);
                continue;
            }
            let urgent = matches!(r.f("priority"), "P0" | "P1")
                || due.is_some_and(|d| d < first + Duration::days(30));
            let Some(&(i, end)) = placed.get(r.id) else {
                if r.f("earliest_start")
                    .parse::<NaiveDate>()
                    .is_ok_and(|d| d >= first + Duration::days(30))
                    && due.is_none()
                {
                    continue;
                }
                let warning = format!("Unplaced {} {} {}", r.f("priority"), r.id, r.title);
                if urgent {
                    alerts.push(warning)
                } else {
                    summary += &format!("{warning}\n")
                }
                continue;
            };
            let date = first + Duration::days(i as i64);
            let required = history.get(r.id).map_or(r.minutes(), |t| {
                t.remaining(r.minutes(), !r.f("remaining_min").is_empty())
            });
            if assigned[r.id] < required
                && (!r.f("remaining_min").is_empty() || !r.f("estimate_min").is_empty())
            {
                alerts.push(format!(
                    "Partial: {} {} min still needed",
                    r.title,
                    required - assigned[r.id]
                ));
            }
            let late = due.is_some_and(|d| {
                date > d
                    || date == d
                        && r.f("due")
                            .split_whitespace()
                            .nth(1)
                            .is_some_and(|at| schedule::time(end).as_str() > at)
            });
            if late {
                alerts.push(format!(
                    "Deadline missed: {} {} recovery {date}",
                    r.id, r.title
                ))
            }
            if urgent {
                summary += &format!("{date} {} {}\n", r.f("priority"), r.title);
            }
        }
        for r in rows(a)
            .into_iter()
            .filter(|r| r.f("status") == "blocked" && matches!(r.f("priority"), "P0" | "P1"))
        {
            alerts.push(format!("Blocked {} {}", r.f("priority"), r.title));
        }
        let alerts_text = alerts.join("\n");
        summary += &alerts_text;
        Ok(Self {
            first,
            queues,
            capacity,
            days,
            summary,
            alerts,
        })
    }
    pub fn moved(&self, old: &str) -> String {
        let mut changes = Vec::new();
        for (s, _, key) in old
            .lines()
            .filter_map(block)
            .filter(|(_, _, id)| id.starts_with("T-"))
        {
            let when = self.days.iter().enumerate().find_map(|(i, day)| {
                day.lines()
                    .filter_map(block)
                    .find(|(_, _, id)| *id == key)
                    .map(|(start, _, _)| (i, start))
            });
            match when {
                Some((0, start)) if start == s => (),
                Some((i, start)) => changes.push(format!(
                    "{key} moved to {} {}",
                    self.first + Duration::days(i as i64),
                    schedule::time(start)
                )),
                None => changes.push(format!("{key} needs a new slot")),
            }
        }
        changes.dedup();
        changes.truncate(6);
        changes.join("\n")
    }
    pub fn slots(&self) -> HashMap<String, Vec<(NaiveDate, usize, usize)>> {
        let mut out = HashMap::new();
        for (i, day) in self.days.iter().enumerate() {
            for (s, e, key) in day.lines().filter_map(block) {
                if !key.starts_with("C-") {
                    out.entry(key.split('@').next().unwrap().to_string())
                        .or_insert_with(Vec::new)
                        .push((self.first + Duration::days(i as i64), s, e));
                }
            }
        }
        out
    }
    pub fn week(&self) -> String {
        self.days[..7].join("\n\n")
    }
    fn next(&self, a: &Files, args: &str, hour: bool) -> Result<String> {
        let now = clock(a)?;
        let start = (now.hour() * 60 + now.minute()) as usize;
        let mut terms = args.split_whitespace();
        let n = if hour {
            60
        } else {
            terms.next().unwrap_or("30").parse::<usize>()?
        };
        if !(1..=1440).contains(&n) {
            return fail("Choose 1 to 1440 minutes");
        }
        let end = (start + n).min(1440);
        let profile = a.get("data/profile.md").map_or("", String::as_str);
        let busy = Changes::read(profile, now).day(self.first).busy;
        if !hour
            && let Some(key) = activity::running(a)
            && let Some(r) = rows(a)
                .into_iter()
                .find(|r| r.id == activity::base(&key) && r.active())
        {
            let minutes = activity::history(a)[key.as_str()].minutes(now.timestamp());
            return Ok(format!(
                "Running {key} {} ({minutes} min). Pause or finish before switching.",
                r.title
            ));
        }
        let mut lines = vec![];
        if busy > start {
            lines.push(format!("Unavailable until {}", schedule::time(busy)))
        }
        for (s, e) in constraints::Constraints::read(profile).on(self.first) {
            if s < end && e > start && (hour || s <= start) {
                lines.push(format!(
                    "Reserved {}-{}",
                    schedule::time(s),
                    schedule::time(e)
                ))
            }
        }
        if !hour && !lines.is_empty() {
            return Ok(lines.join("\n"));
        }
        for line in self.days[0].lines() {
            let Some((s, e, key)) = block(line) else {
                continue;
            };
            if e <= start || s >= end {
                continue;
            }
            if hour {
                lines.push(line.to_owned());
                continue;
            }
            if s > start {
                return Ok(format!("In {} min. Next: {line}", s - start));
            }
            if key.starts_with("C-") || line.starts_with("[locked] ") {
                return Ok(line.to_string());
            }
            let id = key.split('@').next().unwrap_or(key);
            let cue = rows(a)
                .into_iter()
                .find(|r| r.id == id)
                .map_or("", |r| r.f("minimum_viable_progress"));
            let slice = e.min(end) - start;
            return Ok(format!(
                "{line}\nNext {slice} min: {}.",
                if cue.is_empty() {
                    "start the first step"
                } else {
                    cue
                }
            ));
        }
        if hour && start + n > 1440 {
            lines.extend(
                self.days[1]
                    .lines()
                    .filter(|l| block(l).is_some_and(|(s, _, _)| s < start + n - 1440))
                    .map(|l| format!("Tomorrow {l}")),
            );
        }
        if lines.is_empty() {
            Ok("No planned action in this window. Keep it free.".into())
        } else {
            Ok(lines.join("\n"))
        }
    }
    pub fn view(&self, a: &mut Files, input: &str, advice: &planning::Advice) -> Result<String> {
        let (cmd, arg) = input.split_once(' ').unwrap_or((input, ""));
        if cmd == "/now" {
            let args = arg.split_whitespace().collect::<Vec<_>>();
            if args.len() > 1 {
                let n = args[0].parse::<i64>()?;
                if !(1..=1440).contains(&n) {
                    return fail("Choose 1 to 1440 minutes");
                }
                let mut snapshot = a.clone();
                if args[1] == "low" {
                    adjust(&mut snapshot, &format!("low {n}"))?;
                }
                if let Some(context) = args.get(2) {
                    if context.contains(';') {
                        return fail("Invalid context");
                    }
                    let until = clock(a)? + Duration::minutes(n);
                    let profile = snapshot.entry("data/profile.md".into()).or_default();
                    *profile = set(
                        profile,
                        "Temporary adjustments",
                        &format!(
                            "{}; context:{} {}",
                            field(profile, "Temporary adjustments"),
                            context,
                            until.to_rfc3339()
                        ),
                    );
                }
                return Self::build(&snapshot, advice)?.next(&snapshot, args[0], false);
            }
        }
        let mut result = match cmd {
            "/now" | "/hour" => self.next(a, arg, cmd == "/hour")?,
            "/today" => self.days[0].clone(),
            "/horizon" => self.week(),
            "/outlook" => return Ok(self.summary.clone()),
            "/preview" | "/plan" => {
                let (date, n) = schedule::span(a, arg)?;
                let i = (date - self.first).num_days();
                if i < 0 || i + n > 30 {
                    return schedule::guided(a, arg, cmd == "/plan", advice);
                }
                let slice = &self.days[i as usize..(i + n) as usize];
                if cmd == "/plan" {
                    if slice.iter().any(|s| s.contains("Fixed conflict")) {
                        return fail("Resolve fixed conflicts before saving");
                    }
                    for (offset, day) in slice.iter().enumerate() {
                        let day_date = date + Duration::days(offset as i64);
                        let dest = format!("schedule/{day_date}.md");
                        for (_, _, id) in day
                            .lines()
                            .filter_map(block)
                            .filter(|(_, _, id)| !id.starts_with("C-"))
                        {
                            if !a.get(&dest).is_some_and(|text| {
                                text.lines().filter_map(block).any(|(_, _, old)| old == id)
                            }) {
                                activity::log(a, id, "slot");
                            }
                        }
                        a.insert(dest, day.clone());
                        for id in day
                            .lines()
                            .filter_map(block)
                            .filter_map(|(_, _, key)| key.split_once('@').map(|(id, _)| id))
                        {
                            if id.starts_with("A-") || id.starts_with("R-") {
                                edit(a, id, "last_planned", &day_date.to_string())?;
                            }
                        }
                    }
                }
                slice.join("\n\n")
            }
            _ => return fail("Unknown plan view"),
        };
        if let Some(issue) = self.alerts.iter().find(|s| s.starts_with("Calendar:"))
            && matches!(cmd, "/now" | "/hour")
        {
            result += &format!("\n{issue}");
        }
        if !self.alerts.is_empty() && !matches!(cmd, "/now" | "/hour") {
            result += &format!(
                "\n{} planning risk(s). See /outlook.\n{}",
                self.alerts.len(),
                self.alerts[0]
            )
        }
        Ok(result)
    }
}
