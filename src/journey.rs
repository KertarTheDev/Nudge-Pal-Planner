//! One same-day, ordered approach to a fixed appointment. Travel, optional
//! stops and companions never create independent work or completion records.
use super::*;
use schedule::{minute, time, window};
type Span = (usize, usize);
struct Step<'a> {
    label: &'a str,
    duration: usize,
    range: Span,
    waiting: bool,
}
struct Band {
    from: usize,
    times: [usize; 3],
    samples: Vec<usize>,
}
struct Journey<'a> {
    hard: bool,
    early: usize,
    before: Vec<Step<'a>>,
    departures: Span,
    bands: Vec<Band>,
    stop: Option<(usize, &'a str)>,
}
fn duration(v: &str) -> Option<usize> {
    v.parse().ok().filter(|n| (1..=720).contains(n))
}
fn parse(raw: &str) -> Option<Journey<'_>> {
    if raw.len() > 1000 || raw.contains(['\r', '\n', '|']) {
        return None;
    }
    let mut parts = raw.split(';').map(str::trim);
    let (kind, n) = parts.next()?.split_once(' ')?;
    let hard = match kind {
        "hard" => true,
        "soft" => false,
        _ => return None,
    };
    let early = n.parse::<usize>().ok().filter(|n| *n <= 240)?;
    let mut before = vec![];
    let mut bands: Vec<Band> = vec![];
    let mut departures = (0, 0);
    let mut stop = None;
    for part in parts {
        let (op, arg) = part.split_once(' ')?;
        match op {
            "step" | "wait" if bands.is_empty() && before.len() < 8 => {
                let mut terms = arg.splitn(3, ' ');
                let duration = duration(terms.next()?)?;
                let range = window(terms.next()?)?;
                let label = terms.next()?.trim();
                if label.is_empty() || range.1 - range.0 < duration {
                    return None;
                }
                before.push(Step {
                    label,
                    duration,
                    range,
                    waiting: op == "wait",
                });
            }
            "drive" if bands.is_empty() => {
                let (range, values) = arg.split_once(' ')?;
                departures = window(range)?;
                if departures.1 >= 1440 {
                    return None;
                }
                for item in values.split(',') {
                    let (at, span) = item.trim().split_once(' ')?;
                    let from = minute(at)?;
                    let times: [usize; 3] = span
                        .split('/')
                        .map(duration)
                        .collect::<Option<Vec<_>>>()?
                        .try_into()
                        .ok()?;
                    if !times.is_sorted()
                        || from > departures.1
                        || bands
                            .last()
                            .map_or(from != departures.0, |b| b.from >= from)
                    {
                        return None;
                    }
                    bands.push(Band {
                        from,
                        times,
                        samples: vec![],
                    });
                }
            }
            "stop" if !bands.is_empty() && stop.is_none() => {
                let (n, name) = arg.split_once(' ')?;
                if name.trim().is_empty() {
                    return None;
                }
                stop = Some((duration(n)?, name));
            }
            _ => return None,
        }
    }
    if bands.is_empty() {
        return None;
    }
    Some(Journey {
        hard,
        early,
        before,
        departures,
        bands,
        stop,
    })
}

fn companion(s: &str) -> Option<(&str, usize)> {
    let (kind, n) = s.split_once(' ')?;
    matches!(kind, "audio" | "waiting").then_some((kind, duration(n)?))
}
pub fn validate(id: &str, key: &str, v: &str) -> Result<()> {
    match key {
        "journey" if !(id.starts_with("C-") && (v.is_empty() || parse(v).is_some())) => {
            fail("Invalid journey")
        }
        "alongside" if !(id.starts_with("S-") && (v.is_empty() || companion(v).is_some())) => {
            fail("Invalid companion")
        }
        _ => Ok(()),
    }
}
fn suggest(all: &[Row], host: Row, kind: &str, mins: usize, d: NaiveDate, at: usize) -> String {
    let best = all
        .iter()
        .filter(|r| {
            r.id.starts_with("S-")
                && matches!(r.f("status"), "inbox" | "active")
                && ["location", "context"]
                    .iter()
                    .all(|k| matches!(r.f(k), "" | "any") || r.f(k).eq_ignore_ascii_case(host.f(k)))
                && r.f("depends_on").is_empty()
                && !r
                    .f("earliest_start")
                    .parse::<NaiveDate>()
                    .is_ok_and(|v| v > d)
                && companion(r.f("alongside")).is_some_and(|(k, n)| {
                    k == kind
                        && n <= mins
                        && schedule::availability(all, **r, d)
                            .iter()
                            .all(|ranges| ranges.iter().any(|&(s, e)| at >= s && at + n <= e))
                })
        })
        .min_by_key(|r| (r.f("priority"), r.id));
    best.map_or_else(String::new, |r| {
        format!(
            " · optional {}: {}",
            if kind == "audio" {
                "hands-free audio"
            } else {
                "while free"
            },
            r.title
        )
    })
}
fn evidence(raw: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(raw.as_bytes())[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
impl Journey<'_> {
    fn learn(&mut self, a: &Files, r: Row, d: NaiveDate) {
        let Some(log) = a.get("data/travel.md") else {
            return;
        };
        let version = evidence(r.f("journey"));
        for line in log.lines().rev() {
            let words = line.split_whitespace().collect::<Vec<_>>();
            if let ["-", id, day, ver, start, n] = words.as_slice()
                && *id == r.id
                && *ver == version
                && day.parse::<NaiveDate>().is_ok_and(|date| date < d)
                && let (Some(t), Some(n)) = (minute(start), duration(n))
                && let Some(b) = self.bands.iter_mut().rev().find(|b| t >= b.from)
                && b.samples.len() < 15
            {
                b.samples.push(n);
            }
        }
        for b in &mut self.bands {
            if b.samples.len() >= 3 {
                b.samples.sort_unstable();
                let typical = b.samples[b.samples.len() / 2];
                b.times = [
                    b.times[0].min(b.samples[0]),
                    typical,
                    b.times[2].max(*b.samples.last().unwrap()),
                ];
            }
        }
    }
}
pub fn log(a: &mut Files, arg: &str) -> Result<String> {
    use chrono::Timelike;
    let now = clock(a)?;
    let words = arg.split_whitespace().collect::<Vec<_>>();
    let [id, date, at, n] = words.as_slice() else {
        return fail("Use /travel ID YYYY-MM-DD HH:MM minutes");
    };
    let day = date.parse::<NaiveDate>()?;
    let start = minute(at).ok_or("Invalid departure")?;
    let mins = duration(n).ok_or("Invalid duration")?;
    let event = rows(a)
        .into_iter()
        .find(|r| r.id == *id && r.active() && r.id.starts_with("C-"))
        .ok_or("Unknown event")?;
    let trip = parse(event.f("journey")).ok_or("Invalid journey")?;
    let end = start + mins;
    if day > now.date_naive()
        || end > 1440
        || (day == now.date_naive() && end > (now.hour() * 60 + now.minute()) as usize)
        || start < trip.departures.0
        || schedule::events(event, day)?
            .iter()
            .all(|(s, _)| *s <= start)
    {
        return fail("Check travel date and departure");
    }
    let version = evidence(event.f("journey"));
    let title = event.title.to_owned();
    let log = a
        .entry("data/travel.md".into())
        .or_insert_with(|| "# Actual travel times\n".into());
    let prefix = format!("- {id} {day} ");
    if log.lines().any(|l| l.starts_with(&prefix)) {
        return fail("Already recorded");
    }
    log.push_str(&format!("\n{prefix}{version} {at} {mins}\n"));
    Ok(format!("Recorded {mins} min of travel for {title}."))
}

struct Choice {
    times: [usize; 3],
    start: usize,
    learned: bool,
}
impl Journey<'_> {
    fn choose(&self, meeting: Span, free: &[bool], override_time: Option<usize>) -> Option<Choice> {
        let (start, end) = meeting;
        let target = start.saturating_sub(self.early);
        let (lo, hi) = override_time.map_or(self.departures, |t| (t, t));
        (lo..=hi.min(start.saturating_sub(1)))
            .filter_map(|depart| {
                let mut cursor = depart;
                if override_time.is_none() {
                    for step in self.before.iter().rev() {
                        let s = cursor.checked_sub(step.duration)?;
                        if s < step.range.0 || cursor > step.range.1 {
                            return None;
                        }
                        cursor = s;
                    }
                }
                if cursor >= start || !free[cursor..start].iter().all(|v| *v) {
                    return None;
                }
                let b = self.bands.iter().rev().find(|b| b.from <= depart)?;
                let [_, normal, worst] = b.times;
                if depart + normal >= end || self.hard && depart + worst > start {
                    return None;
                }
                let arrival = depart + normal;
                let misses_stop = self.stop.is_some_and(|(n, _)| arrival + n > target);
                let score = (
                    arrival.saturating_sub(target),
                    misses_stop,
                    (depart + worst).saturating_sub(start),
                    std::cmp::Reverse(depart),
                );
                Some((
                    score,
                    Choice {
                        times: b.times,
                        start: cursor,
                        learned: b.samples.len() >= 3,
                    },
                ))
            })
            .min_by_key(|v| v.0)
            .map(|v| v.1)
    }
}

pub fn place(
    a: &Files,
    all: &[Row],
    day: NaiveDate,
    free: &mut [bool],
    blocks: &mut Vec<String>,
    risks: &mut Vec<String>,
) -> Result<()> {
    let mut events = vec![];
    for &r in all
        .iter()
        .filter(|r| r.active() && r.id.starts_with("C-") && !r.f("journey").is_empty())
    {
        for (start, end) in schedule::events(r, day)? {
            if start == 0 && minute(r.f("start")) == Some(0) {
                risks.push(format!(
                    "Travel conflict: {} needs a previous-day journey",
                    r.title
                ));
            } else if start > 0 {
                events.push((start, end, r))
            }
        }
    }
    events.sort_by_key(|e| e.0);
    for (start, end, r) in events {
        let Some(mut trip) = parse(r.f("journey")) else {
            risks.push(format!(
                "Travel conflict: {} needs a valid journey",
                r.title
            ));
            continue;
        };
        trip.learn(a, r, day);
        let actual = minute(r.f(&format!("departure_{}", day.format("%Y%m%d"))));
        let Some(c) = trip.choose((start, end), free, actual) else {
            risks.push(format!(
                "Travel conflict: no feasible approach to {}",
                r.title
            ));
            continue;
        };
        let id = r.id;
        let mut push = |s, e, tag: &str, label: String| {
            if s < e {
                blocks.push(format!("{}-{} {id}@{day}-{tag} {label}", time(s), time(e)))
            }
        };
        let mut t = c.start;
        if actual.is_none() {
            for (i, step) in trip.before.iter().enumerate() {
                let extra = if step.waiting {
                    suggest(all, r, "waiting", step.duration, day, t)
                } else {
                    String::new()
                };
                push(
                    t,
                    t + step.duration,
                    &format!("prep{i}"),
                    format!("{}{extra}", step.label),
                );
                t += step.duration;
            }
        }
        let [best, normal, worst] = c.times;
        let arrival = t + normal;
        let target = start.saturating_sub(trip.early);
        let mut label = format!(
            "Drive to {} · {best}/{normal}/{worst} min{} · ETA {} · aim for {}",
            r.title,
            if c.learned { " (learned)" } else { "" },
            time(arrival),
            time(target)
        );
        label += &suggest(all, r, "audio", best, day, t);
        if arrival > start {
            label += " · late arrival";
            risks.push(format!(
                "Travel conflict: {} expected {} min late",
                r.title,
                arrival - start
            ))
        } else if t + worst > start {
            label += " · traffic may cause delay"
        }
        if let Some((mins, name)) = trip.stop {
            if arrival + mins <= target {
                label += &format!(
                    " · {name} only if there by {}, otherwise go directly",
                    time(target - mins)
                );
            } else {
                label += " · go directly";
                if t + best + mins <= target {
                    label += &format!(" unless there by {} for {name}", time(target - mins))
                }
            }
        }
        push(t, arrival.min(start), "drive", label);
        let mut slack = arrival;
        if let Some((mins, name)) = trip.stop
            && arrival + mins <= target
        {
            push(
                arrival,
                arrival + mins,
                "stop",
                format!("Optional · {name} if on time"),
            );
            slack += mins;
        }
        push(
            slack,
            start,
            "buffer",
            format!("Arrival buffer for {}", r.title),
        );
        // Unused arrival slack is a traffic/arrival buffer, never a second work slot.
        free[c.start..start].fill(false);
    }
    Ok(())
}

pub fn segment(key: &str) -> bool {
    key.starts_with("C-")
        && (key.ends_with("-drive")
            || key.ends_with("-stop")
            || key.ends_with("-buffer")
            || key.contains("-prep"))
}

pub fn depart(a: &mut Files, arg: &str) -> Result<String> {
    let mut words = arg.split_whitespace();
    let (Some(id), Some(date), Some(at), None) =
        (words.next(), words.next(), words.next(), words.next())
    else {
        return fail("Use /depart ID YYYY-MM-DD HH:MM or clear");
    };
    let day = date.parse::<NaiveDate>()?;
    let event = rows(a)
        .into_iter()
        .find(|r| r.id == id && r.active() && r.id.starts_with("C-"))
        .ok_or("Unknown event")?;
    let trip = parse(event.f("journey")).ok_or("Invalid journey")?;
    let start = minute(event.f("start")).ok_or("Missing appointment")?;
    if day < clock(a)?.date_naive()
        || !schedule::events(event, day)?
            .iter()
            .any(|(s, _)| *s == start)
        || at != "clear" && !minute(at).is_some_and(|t| t >= trip.departures.0 && t < start)
    {
        return fail("Check travel date and departure");
    }
    let k = format!("departure_{}", day.format("%Y%m%d"));
    let raw = set(event.raw, &k, if at == "clear" { "" } else { at });
    let name = event.key.to_owned();
    let file = a[&name].replacen(&format!("\n### {}", event.raw), &format!("\n### {raw}"), 1);
    a.insert(name, file);
    Ok(if at == "clear" {
        "Restored normal journey.".into()
    } else {
        format!("Ready to leave at {at} on {date}. Preparation omitted for this date.")
    })
}

pub fn companions(all: &[Row], day: NaiveDate, blocks: &mut [String]) {
    if !all
        .iter()
        .any(|r| r.id.starts_with("S-") && !r.f("alongside").is_empty())
    {
        return;
    }
    for line in blocks {
        let Some((s, e, key)) = rolling::block(line) else {
            continue;
        };
        if segment(key) {
            continue;
        }
        if let Some(&host) = all.iter().find(|r| r.id == activity::base(key))
            && matches!(host.f("allows"), "audio" | "waiting")
        {
            line.push_str(&suggest(all, host, host.f("allows"), e - s, day, s))
        }
    }
}

pub fn describe(raw: &str) -> String {
    let Some(t) = parse(raw) else {
        return "Check journey details.".to_owned();
    };
    let mut out = format!(
        "🚗 Aim to arrive {} min early · {}",
        t.early,
        if t.hard {
            "hard start"
        } else {
            "lateness allowed"
        }
    );
    for s in &t.before {
        out += &format!(
            "\n{}–{} · {} min · {}{}",
            time(s.range.0),
            time(s.range.1),
            s.duration,
            s.label,
            if s.waiting { " (waiting)" } else { "" }
        );
    }
    out += &format!(
        "\nDepart {}–{} · fast / typical / slow",
        time(t.departures.0),
        time(t.departures.1)
    );
    for b in &t.bands {
        let [a, m, z] = b.times;
        out += &format!("\nFrom {} · {a} / {m} / {z} min", time(b.from));
    }
    if let Some((n, name)) = t.stop {
        out += &format!("\nOptional stop · {name} · {n} min");
    }
    out
}
