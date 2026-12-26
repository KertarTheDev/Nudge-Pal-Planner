//! Private-chat navigation. The transport replaces every command with an
//! opaque one-use token. Only the planner session can commit changes.
mod review;
use super::*;
use chrono::{Datelike, Duration};
pub type Keys = Vec<Vec<(String, String)>>;
type Page = (String, Keys);
fn grid(pairs: &[(&str, &str)]) -> Keys {
    pairs
        .chunks(2)
        .map(|row| {
            row.iter()
                .map(|(name, cmd)| (name.to_string(), cmd.to_string()))
                .collect()
        })
        .collect()
}
pub fn home() -> Keys {
    grid(&[
        ("What now?", "/now"),
        ("Today", "/today"),
        ("Capture", ":capture"),
        ("Adjust", ":adjust"),
        ("Planning", ":plan"),
        ("My tasks", ":tasks"),
        ("People", ":people"),
        ("Review", ":review"),
        ("Reminders", ":reminders"),
        ("Settings", ":settings"),
    ])
}
fn page(title: &str, buttons: &[(&str, &str)]) -> Page {
    let mut keys = grid(buttons);
    keys.push(vec![("Menu".into(), "/menu".into())]);
    (title.to_string(), keys)
}
fn ask(session: &mut Session, field: &str, question: &str) -> Page {
    session.prompt = Some((field.to_owned(), chrono::Utc::now().timestamp() + 600, None));
    page(question, &[])
}
fn read(path: &Path) -> Result<Files> {
    Repo::open(path)?.read()
}
pub fn guard(a: &Files, command: &str) -> String {
    let hash = planning::revision(a)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    format!(":guard {hash} {command}")
}
fn item(a: &Files, key: &str) -> Result<Page> {
    let id = activity::base(key);
    let Some(r) = rows(a).into_iter().find(|r| r.id == id) else {
        return Ok(page("That item is no longer available.", &[]));
    };
    let mut info = format!("{}\n{} {}", r.title, r.f("priority"), r.f("status"));
    for k in [
        "due",
        "estimate_min",
        "remaining_min",
        "cadence",
        "target_frequency",
        "work_date",
        "earliest_start",
        "available_windows",
        "preferred_windows",
        "allocation",
        "start",
        "end",
        "repeats",
        "effect",
        "participants",
        "period_days",
        "notice_days",
        "deadline_policy",
        "allows",
        "alongside",
        "remind",
    ] {
        if !r.f(k).is_empty() {
            info += &format!("\n{k} {}", r.f(k))
        }
    }
    if !r.f("journey").is_empty() {
        info += &format!("\n\n{}", journey::describe(r.f("journey")));
    }
    let mut keys = Vec::new();
    let pair = |label: &str, cmd: String| (label.into(), guard(a, &cmd));
    if r.active() && matches!(id.split('-').next(), Some("T" | "R" | "A" | "C")) {
        keys.push(vec![pair("Compatible activities", format!(":allows {id}"))]);
    }
    if r.active() && matches!(id.split('-').next(), Some("T" | "R" | "PRJ")) {
        keys.push(vec![pair("🕒 Allowed hours", format!(":ask hours {id}"))]);
    }
    if r.active() && id.starts_with("T-") && !r.f("due").is_empty() {
        keys.push(vec![
            pair("Hard cutoff", format!("/edit {id} deadline_policy hard")),
            pair("Allow recovery", format!("/edit {id} deadline_policy soft")),
        ]);
    }
    if r.active() && id.starts_with("C-") && !r.f("start").is_empty() {
        keys.push(vec![pair("🚗 Plan journey", format!(":ask trip {id}"))]);
        if !r.f("journey").is_empty() {
            keys.push(vec![
                pair("Ready to leave", format!(":ask depart {id}")),
                pair("Log actual drive", format!(":ask travel {id}")),
            ]);
        }
    }
    if id.starts_with("S-") && !matches!(r.f("status"), "done" | "dropped") {
        keys.push(vec![
            pair("🎧 Hands-free audio", format!(":ask companion {id} audio")),
            pair("⏳ While waiting", format!(":ask companion {id} waiting")),
        ]);
    }
    if r.active() && id.starts_with("C-") && r.f("start").is_empty() {
        for line in r
            .raw
            .lines()
            .filter_map(|s| s.trim().strip_prefix("- occurrence_"))
        {
            if let Some((date, value)) = line.split_once(": ")
                && let Ok(day) = NaiveDate::parse_from_str(date, "%Y%m%d")
                && day >= clock(a)?.date_naive()
            {
                info += &format!("\n{day} {value}");
            }
        }
        keys.push(vec![
            pair("Flexible work", format!(":ask flex {id}")),
            pair("Awaiting time", format!(":ask pending {id}")),
        ]);
        keys.push(vec![
            pair("Guide me · work", format!(":days flex {id}")),
            pair("Guide me · appointment", format!(":days pending {id}")),
        ]);
        keys.push(vec![pair("When will I know?", format!(":lead {id}"))]);
        keys.push(vec![pair("Set one date", format!(":dates {id}"))]);
    }
    if r.active() && !intent::ready(r, clock(a)?.date_naive()) {
        keys.push(vec![pair(
            "Condition met",
            format!("/edit {id} released {}", clock(a)?.date_naive()),
        )]);
        info += &format!("\nWaiting for {}", r.f("trigger"));
    }
    if r.active() && matches!(id.split('-').next(), Some("T" | "A" | "R")) {
        let history = activity::history(a);
        let state = history.get(key);
        let (name, verb) = if state.is_some_and(|v| v.started.is_some()) {
            ("Pause", "pause")
        } else if state.is_some_and(|v| v.paused) {
            ("Resume", "resume")
        } else {
            ("Start", "start")
        };
        if let Some(t) = state {
            info += &format!(
                "\nTracked {} min, postponed {} times",
                t.minutes(chrono::Utc::now().timestamp()),
                t.deferred
            )
        }
        if id.starts_with("T-")
            || key.split_once('@').is_some_and(|(_, occ)| {
                clock(a).is_ok_and(|t| occ.starts_with(&t.date_naive().to_string()))
            })
        {
            keys.push(vec![
                pair(name, format!("/track {verb} {key}")),
                pair("Done", format!("/done {key}")),
            ]);
            keys.push(vec![
                pair("+15 min", format!("/track extend {key}")),
                pair("Postpone", format!(":duration defer {id}")),
            ]);
            keys.push(vec![
                pair("Something else", format!("/adjust defer 30 {id}")),
                ("Alternatives".into(), ":options".into()),
            ]);
        }
        keys.push(vec![
            pair("Participants", format!(":ask link {id}")),
            pair("Wait for event", format!(":ask trigger {id}")),
        ]);
        keys.push(vec![
            ("Limited time".into(), ":duration now".into()),
            ("Low energy".into(), ":duration low".into()),
        ]);
        keys.push(vec![pair("Remind me", format!(":duration snooze {id}"))]);
        keys.push(vec![
            pair("Remaining time", format!(":ask remaining {id}")),
            pair("Change priority", format!(":priority {id}")),
        ]);
    } else if matches!(r.f("status"), "blocked") {
        keys.push(vec![pair("Unblock", format!("/edit {id} status active"))]);
    } else if r.active() && (id.starts_with("PRJ-") || id.starts_with("G-")) {
        keys.push(vec![
            pair("Complete", format!(":complete {id}")),
            pair("Priority", format!(":priority {id}")),
        ]);
    } else if id.starts_with("I-") || id.starts_with("S-") {
        keys.push(vec![pair("Make task", format!(":promote {id}"))]);
    }
    if r.active() {
        for pending in r
            .raw
            .lines()
            .filter_map(|l| l.trim().strip_prefix("- [ ] "))
            .take(6)
        {
            keys.push(vec![pair(
                &format!("Check {}", pending.chars().take(40).collect::<String>()),
                format!("/edit {id} check {pending}"),
            )]);
        }
        if id.starts_with("T-") {
            keys.push(vec![
                pair("Move task", format!(":move {id}")),
                pair("Set deadline", format!(":ask due {id}")),
                pair("Mark waiting", format!("/edit {id} status blocked")),
            ]);
        }
    }
    if !matches!(r.f("status"), "done" | "dropped") {
        keys.push(vec![
            pair("Drop", format!("/edit {id} status dropped")),
            ("Back to tasks".into(), ":tasks".into()),
        ]);
    }
    keys.push(vec![("Menu".into(), "/menu".into())]);
    Ok((info, keys))
}
fn list(a: &Files, arg: &str) -> Result<Page> {
    let (page_no, kind) = arg.split_once(' ').unwrap_or(("0", arg));
    let offset = page_no.parse::<usize>()?.min(100000) * 8;
    let today = clock(a)?.date_naive();
    let history = activity::history(a);
    let mut matches = rows(a)
        .into_iter()
        .filter(|r| {
            let due = match r.f("due") {
                "" => r.f("deadline"),
                date => date,
            }
            .split_whitespace()
            .next()
            .and_then(|v| v.parse::<NaiveDate>().ok());
            if matches!(r.f("status"), "done" | "dropped") {
                return false;
            }
            match kind {
                "overdue" => due.is_some_and(|d| d < today),
                "soon" => due.is_some_and(|d| d >= today && d <= today + Duration::days(7)),
                "optional" => r.f("kind") == "optional",
                "active" => r.active() && r.id.starts_with("T-"),
                "waiting" => r.f("status") == "blocked" || !intent::ready(*r, today),
                "routines" => r.id.starts_with("A-") || r.id.starts_with("R-"),
                "paused" => history
                    .iter()
                    .any(|(k, t)| activity::base(k) == r.id && t.paused),
                s if s.starts_with("search ") => {
                    r.title.to_lowercase().contains(&s[7..].to_lowercase())
                }
                s => r.id.starts_with(&format!("{s}-")),
            }
        })
        .collect::<Vec<_>>();
    matches.sort_by_key(|r| (r.f("priority"), r.f("due"), r.id));
    let mut keys = vec![];
    for r in matches.iter().skip(offset).take(8) {
        let key = history
            .iter()
            .find(|(k, t)| activity::base(k) == r.id && (t.started.is_some() || t.paused))
            .map_or(r.id, |(k, _)| *k);
        keys.push(vec![(
            format!(
                "{} {}",
                r.f("priority"),
                r.title.chars().take(45).collect::<String>()
            ),
            format!(":item {key}"),
        )]);
    }
    let mut nav = vec![];
    if offset > 0 {
        nav.push((
            "Previous".into(),
            format!(":list {} {kind}", offset / 8 - 1),
        ))
    }
    if offset + 8 < matches.len() {
        nav.push(("More".into(), format!(":list {} {kind}", offset / 8 + 1)))
    }
    if !nav.is_empty() {
        keys.push(nav)
    }
    keys.push(vec![
        ("Tasks".into(), ":tasks".into()),
        ("Menu".into(), "/menu".into()),
    ]);
    Ok((
        format!("{} matching items. Select one.", matches.len()),
        keys,
    ))
}
fn durations(arg: &str) -> Page {
    let mut keys = grid(&[]);
    let choices = if arg == "now" {
        vec![5, 15, 30, 45, 60]
    } else {
        vec![15, 30, 60, 120]
    };
    for row in choices.chunks(2) {
        keys.push(
            row.iter()
                .map(|n| (format!("{n} min"), format!(":minutes {n} {arg}")))
                .collect(),
        );
    }
    keys.push(vec![
        ("Custom".into(), format!(":ask duration {arg}")),
        ("Until...".into(), format!(":ask until {arg}")),
    ]);
    if arg == "busy" {
        keys.push(vec![(
            "Unknown (hold 24h until cleared)".into(),
            "/adjust busy 1440".into(),
        )]);
    }
    keys.push(vec![("Menu".into(), "/menu".into())]);
    ("Choose a duration.".into(), keys)
}
fn minutes(n: i64, action: &str) -> Result<String> {
    if !(1..=1440).contains(&n) {
        return fail("Choose 1 to 1440 minutes");
    }
    let (kind, target) = action.split_once(' ').unwrap_or((action, ""));
    Ok(match kind {
        "now" => format!("/now {n}"),
        "snooze" => format!("/snooze {target} {n}"),
        "defer" => format!("/adjust defer {n} {target}"),
        "place" => format!("/adjust place {n} {target}"),
        "low" | "high" | "busy" => format!("/adjust {kind} {n}"),
        _ => return fail("Unknown duration"),
    })
}
fn answer(path: &Path, field: &str, text: &str) -> Result<String> {
    let (kind, target) = field.split_once(' ').unwrap_or((field, ""));
    // Only descriptions addressed to the model accept paragraphs. Keep the
    // fixed wrapper so a line that looks like a command stays user text.
    if matches!(kind, "trip" | "model") && !text.trim().is_empty() {
        let text = text.trim();
        return Ok(if kind == "trip" {
            format!(
                "Plan the journey for the existing appointment {target}. {text} Call edit with the journey field to stage a change for confirmation. If any essential details are missing, ask first."
            )
        } else {
            format!("Capture a {target} from this description. Check for duplicates first. {text}")
        });
    }
    if text.contains(['\n', '\r']) || text.is_empty() {
        return fail("One line required");
    }
    match kind {
        "hours" if !text.contains('|') => Ok(format!("/edit {target} available_windows {text}")),
        "hour" => {
            let n = text.parse::<u8>()?;
            if n > 23 {
                return fail("Invalid hour");
            }
            Ok(format!("/profile review_hour={n}"))
        }
        "optional" if !text.contains('|') => Ok(format!(":create T {text} | kind=optional")),
        "partial" => Ok(format!("/answer {target} partial {}", text.parse::<u32>()?)),
        "carry" if !text.contains('|') => Ok(format!("/answer {target} carry {text}")),
        "effort" => Ok(format!(
            "/propose-calendar {target} {}",
            text.parse::<u16>()?
        )),
        "link" if !text.contains('|') => Ok(format!("/edit {target} participants {text}")),
        "monthly" if !text.contains('|') => {
            let (period, title) = text.split_once(' ').ok_or("Enter days and title")?;
            Ok(format!(":create R {title} | period_days={period}"))
        }
        "trigger" if !text.contains('|') => Ok(format!("/edit {target} trigger {text}")),
        "person" if !text.contains('|') => {
            let parts = text.splitn(4, ' ').collect::<Vec<_>>();
            if target == "birthday" {
                let (date, name) = text.split_once(' ').ok_or("Enter date and name")?;
                Ok(format!(
                    ":create P {name} | participants={name} | date={date} | repeats=yearly | effect=birthday"
                ))
            } else if let [date, start, end, name] = parts.as_slice() {
                Ok(format!(
                    ":create P {name} | participants={name} | date={date} | start={start} | end={end} | effect={target}"
                ))
            } else {
                fail("Enter date, hours and person")
            }
        }
        "depart" | "travel" => Ok(format!("/{kind} {target} {text}")),
        "observation" => Ok(format!("/answer {target} travel {text}")),
        "companion" => {
            let (id, k) = target.split_once(' ').ok_or("Missing type")?;
            Ok(format!(
                "/edit {id} alongside {k} {}",
                text.parse::<usize>()?
            ))
        }
        "audio" | "waiting" => {
            let (mins, title) = text.split_once(' ').ok_or("Minutes and title needed")?;
            if title.contains('|') {
                return fail("Use plain text");
            }
            Ok(format!(
                ":create S {title} | alongside={kind} {}",
                mins.parse::<usize>()?
            ))
        }
        "lead" if text.parse::<u16>().is_ok_and(|n| n <= 365) => {
            Ok(format!("/edit {target} notice_days {text}"))
        }
        "reserved"
            if text
                .split(',')
                .all(|v| constraints::availability_window(v).is_some()) =>
        {
            Ok(format!("/profile Reserved {target}={text}"))
        }
        "search" => Ok(format!(":list 0 search {text}")),
        "duration" => minutes(text.parse()?, target),
        "until" => {
            use chrono::Timelike;
            let t = chrono::NaiveTime::parse_from_str(text, "%H:%M")?;
            let now = clock(&read(path)?)?;
            let n = (i64::from(t.hour() * 60 + t.minute())
                - i64::from(now.hour() * 60 + now.minute()))
            .rem_euclid(1440);
            minutes(n, target)
        }
        "place" if !text.contains([' ', ';']) => Ok(format!(":duration place {text}")),
        "flex" | "pending" => Ok(format!(
            "/propose-calendar {target} allocation {kind} {text}"
        )),
        "interval" => {
            let (id, date) = target.split_once(' ').ok_or("Select a date")?;
            Ok(format!("/propose-calendar {id} occurrence {date} {text}"))
        }
        "occurrence" => Ok(format!("/propose-calendar {target} occurrence {text}")),
        "due" => Ok(format!("/edit {target} due {text}")),
        "remaining" => Ok(format!(
            "/edit {target} remaining_min {}",
            text.parse::<u32>()?
        )),
        "zone" => Ok(format!("/profile Timezone={text}")),
        "note" if !text.contains('|') => Ok(format!("/inbox {text}")),
        "capture" => {
            if text.contains('|') {
                return fail("Use a plain title");
            }
            let arg = match target {
                "C" => {
                    let v = text.splitn(4, ' ').collect::<Vec<_>>();
                    if v.len() != 4 {
                        return fail("Enter date, start, end, title");
                    }
                    format!("C {} | date={} | start={} | end={}", v[3], v[0], v[1], v[2])
                }
                "reminder" => {
                    let v = text.splitn(3, ' ').collect::<Vec<_>>();
                    if v.len() != 3 {
                        return fail("Enter date, time, title");
                    }
                    format!("T {} | remind={} {}", v[2], v[0], v[1])
                }
                "R" => {
                    let (cadence, title) =
                        text.split_once(' ').ok_or("Specify cadence and title")?;
                    if !matches!(cadence, "daily" | "weekdays" | "weekends" | "weekly") {
                        return fail("Choose cadence");
                    }
                    format!(
                        "R {title} | cadence={cadence} | next_due={}",
                        clock(&read(path)?)?.date_naive()
                    )
                }
                _ => format!("{target} {text}"),
            };
            Ok(format!(":create {arg}"))
        }
        _ => fail("Input expired"),
    }
}

pub fn route(
    session: &mut Session,
    path: &Path,
    input: &str,
    receipt: &str,
    authorized: impl Fn() -> Result<bool>,
) -> Result<Page> {
    let mut input = input.to_owned();
    let mut expected = None;
    let prompt = session.prompt.take();
    if !input.starts_with(['/', ':'])
        && let Some((field, expiry, revision)) = prompt
    {
        if expiry < chrono::Utc::now().timestamp() {
            return Ok(("Input expired. Please choose again.".into(), home()));
        }
        expected = revision;
        input = answer(path, &field, &input)?;
    }
    if let Some(raw) = input.strip_prefix(":guard ") {
        let Some((_, cmd)) = raw.split_once(' ') else {
            return fail("Stale action");
        };
        let snapshot = read(path)?;
        expected = Some(planning::revision(&snapshot));
        if guard(&snapshot, cmd) != input {
            return Ok(("Plan changed. Choose an updated action.".into(), home()));
        }
        input = cmd.to_owned();
    }
    let (kind, arg) = input.split_once(' ').unwrap_or((&input, ""));
    let mut cmd = input.clone();
    let result = match kind {
        "/menu" | "/start" => Some((
            "NudgePal. Choose an action or type a request. This is a cloud chat.".into(),
            home(),
        )),
        "/plans" => {
            let repo = Repo::open(path)?;
            Some(planning::history::page(&repo, &repo.read()?, arg)?)
        }
        ":yesterday" => Some(yesterday(path, &read(path)?)?),
        ":rebuild" => Some(page(
            "Reallocate flexible work from scratch? Saved constraints and locks still apply.",
            &[
                ("Rebuild schedule", "/rebuild"),
                ("Keep current plan", ":diagnostics"),
            ],
        )),
        ":diagnostics" => {
            let a = read(path)?;
            Some(page(
                &planning::diagnostics(path, &a)?,
                &[
                    ("Refresh review", "/reconsider"),
                    ("Rebuild schedule", ":rebuild"),
                ],
            ))
        }
        ":options" => Some(page(
            "What suits you?",
            &[
                ("5 minutes", ":queue 5"),
                ("30 minutes", ":queue 30"),
                ("Low energy", ":queue low"),
                ("Important", ":queue important"),
                ("Personal", ":queue personal"),
                ("All", ":queue all"),
            ],
        )),
        ":queue" => Some(choices(path, &read(path)?, arg)?),
        ":people" => Some(page(
            "👥 People and opportunities",
            &[
                ("Schedule", ":list P"),
                ("Available", ":ask person available"),
                ("Unavailable", ":ask person unavailable"),
                ("Visiting", ":ask person opportunity"),
                ("Birthday", ":ask person birthday"),
                ("Coordination", ":ask person coordinate"),
            ],
        )),
        ":reminders" => Some(page(
            "🔔 Choose what to receive during your notification hours.",
            &[
                ("Review hour", ":ask hour"),
                ("Morning review on", "/profile daily_review=yes"),
                ("Review off", "/profile daily_review=no"),
                ("Smart reminders on", "/profile smart_alerts=yes"),
                ("Smart reminders off", "/profile smart_alerts=no"),
                ("Review yesterday", ":yesterday"),
                ("Deadlines", ":list soon"),
            ],
        )),
        ":dates" | ":move" => {
            let moving = input.starts_with(":move ");
            let a = read(path)?;
            let today = clock(&a)?.date_naive();
            let mut keys = vec![];
            for i in 0..4 {
                keys.push(
                    (0..2)
                        .map(|j| {
                            let date = today + Duration::days(2 * i + j);
                            (
                                date.format("%a %e %b").to_string(),
                                if moving {
                                    guard(&a, &format!("/edit {arg} work_date {date}"))
                                } else {
                                    guard(&a, &format!(":ask interval {arg} {date}"))
                                },
                            )
                        })
                        .collect(),
                );
            }
            if moving {
                keys.push(vec![("Menu".into(), "/menu".into())]);
                return Ok((
                    "Schedule on or after which date? The deadline stays unchanged.".into(),
                    keys,
                ));
            }
            keys.push(vec![
                (
                    "Other date".into(),
                    guard(&a, &format!(":ask occurrence {arg}")),
                ),
                ("Menu".into(), "/menu".into()),
            ]);
            Some(("Which date?".into(), keys))
        }
        ":days" => {
            let (mode, id) = arg.split_once(' ').ok_or("Missing event")?;
            let mut keys = vec![];
            for (name, days) in [
                ("Weekdays", "weekdays"),
                ("Weekends", "weekends"),
                ("Any day", "daily"),
            ] {
                keys.push(vec![(
                    name.into(),
                    guard(
                        &read(path)?,
                        &format!(":ask effort {id} allocation {mode} {days}"),
                    ),
                )])
            }
            keys.push(vec![
                ("Custom days".into(), format!(":ask {mode} {id}")),
                ("Menu".into(), "/menu".into()),
            ]);
            Some(("Which days are possible?".into(), keys))
        }
        ":lead" => {
            let a = read(path)?;
            let mut keys = vec![];
            for n in [0, 1, 2, 3, 7] {
                keys.push(vec![(
                    if n == 0 {
                        "Same day".into()
                    } else {
                        format!("{n} day(s)")
                    },
                    guard(&a, &format!("/edit {arg} notice_days {n}")),
                )])
            }
            keys.push(vec![
                ("Custom".into(), guard(&a, &format!(":ask lead {arg}"))),
                ("Menu".into(), "/menu".into()),
            ]);
            Some((
                "How many days beforehand will you know the time?".into(),
                keys,
            ))
        }
        ":plan" => Some(page(
            "Planning",
            &[
                ("Daily queues", ":options"),
                ("🗂 Schedule history", "/plans"),
                ("Questions", ":questions"),
                ("Next hour", "/hour"),
                ("Today", "/today"),
                ("Tomorrow", "/preview tomorrow"),
                ("This week", ":week"),
                ("Next week", "/preview week"),
                ("30 days", "/outlook"),
                ("Deadlines", ":list soon"),
                ("Conflicts", ":conflicts"),
                ("Reconsider plan", "/reconsider"),
                ("Next 7 days", "/horizon"),
            ],
        )),
        ":adjust" => Some(page(
            "What changed?",
            &[
                ("Low energy", ":duration low"),
                ("High energy", ":duration high"),
                ("Interrupted", ":duration busy"),
                ("Running late", ":duration busy"),
                ("Changed place", ":ask place"),
                ("Free earlier", "/adjust clear"),
                ("New commitment", ":ask capture C"),
                ("Paused items", ":list paused"),
                ("Undo", "/undo"),
            ],
        )),
        ":tasks" => Some(page(
            "My tasks",
            &[
                ("Overdue", ":list overdue"),
                ("Due soon", ":list soon"),
                ("Active", ":list active"),
                ("Waiting", ":list waiting"),
                ("Projects", ":list PRJ"),
                ("Goals", ":list G"),
                ("Routines", ":list routines"),
                ("Personal", ":list optional"),
                ("Someday", ":list S"),
                ("Inbox", ":list I"),
                ("Search", ":ask search"),
                ("Paused", ":list paused"),
                ("Calendar", ":list C"),
            ],
        )),
        ":review" => Some(page(
            "Review",
            &[
                ("Questions", ":questions"),
                ("Yesterday", ":yesterday"),
                ("Weekly review", "/review"),
                ("🗂 Schedule history", "/plans"),
                ("Month", "/month"),
                ("Overdue", ":list overdue"),
                ("Conflicts", ":conflicts"),
                ("Constraints", "/constraints"),
                ("Ask model", "/constraints review"),
            ],
        )),
        ":settings" => Some(page(
            "Settings",
            &[
                ("Timezone", ":ask zone"),
                ("Diagnostics", ":diagnostics"),
                ("Block alerts on", "/profile notify_blocks=yes"),
                ("Block alerts off", "/profile notify_blocks=no"),
                ("Preferences", ":list M"),
                ("Undo", "/undo"),
                ("Help", "/help"),
            ],
        )),
        ":capture" => Some(page(
            "Capture locally or choose model-assisted entry.",
            &[
                ("Quick note", ":ask note"),
                ("Personal interest", ":ask optional"),
                ("Task", ":ask capture T"),
                ("Project", ":ask capture PRJ"),
                ("Goal", ":ask capture G"),
                ("Event", ":ask capture C"),
                ("Routine", ":ask capture R"),
                ("Monthly window", ":ask monthly"),
                ("Reminder", ":ask capture reminder"),
                ("Preference", ":ask capture M"),
                ("Someday", ":ask capture S"),
                ("🎧 Hands-free audio", ":ask audio"),
                ("⏳ While waiting", ":ask waiting"),
                ("Describe to model", ":ask model planner item"),
            ],
        )),
        ":ask" => Some(ask(
            session,
            arg,
            match arg {
                s if s.starts_with("hours ") => {
                    "Replace this item's allowed hours. The whole session must fit. Include every allowed day, e.g. 08:00-20:00 or weekdays 08:00-18:00, weekends 10:00-19:00."
                }
                s if s.starts_with("trip ") => {
                    "Describe your approach to this appointment for the model. Include the arrival target, tolerance for lateness, preparation, departure window, fast/typical/slow drive times and any optional stop. Exclude travel already counted elsewhere."
                }
                s if s.starts_with("depart ") => {
                    "When will you be ready to leave? Send YYYY-MM-DD HH:MM. This replaces preparation for that date. Use YYYY-MM-DD clear to reset."
                }
                s if s.starts_with("travel ") => {
                    "After parking, send the date, actual departure and driving minutes. Example: 2030-03-14 08:10 25."
                }
                s if s.starts_with("observation ") => {
                    "Send yesterday's actual departure time and driving minutes, e.g. 08:10 25."
                }
                s if s.starts_with("companion ") => {
                    "Minimum useful minutes? Only choose passive, preselected hands-free audio for driving or interruptible activities for waiting."
                }
                "audio" => {
                    "Send minimum minutes and a title for passive audio to queue before driving, e.g. 15 History podcast."
                }
                "waiting" => {
                    "Send minimum minutes and an interruptible idea, e.g. 5 Review flashcards."
                }
                s if s.starts_with("lead ") => "How many days ahead? Enter a number from 0 to 365.",
                s if s.starts_with("reserved ") => {
                    "Enter the additional blocked hours, e.g. weekdays 08:00-08:30, Fri 17:00-18:00."
                }
                s if s.starts_with("due ") => "Enter YYYY-MM-DD or YYYY-MM-DD HH:MM.",
                s if s.starts_with("flex ") => {
                    "Send days and minutes per day, e.g. weekdays 180 or Mon/Wed 60."
                }
                s if s.starts_with("pending ") => {
                    "Send possible days and total minutes including travel for one externally assigned session per week, e.g. weekends 75."
                }
                s if s.starts_with("interval ") => {
                    "Send the interval including travel, e.g. 10:00-11:15, or remaining work minutes. Send 0 to skip."
                }
                s if s.starts_with("occurrence ") => {
                    "Send YYYY-MM-DD HH:MM-HH:MM including travel, or YYYY-MM-DD followed by remaining minutes for flexible work. Use 0 to skip or clear to remove the override."
                }
                "hour" => "Which local hour, from 0 to 23? Quiet hours still apply.",
                "monthly" => {
                    "Which days each month? Send the range and title, e.g. 5-15 Submit readings."
                }
                s if s.starts_with("link ") => {
                    "Which people are needed? Use the names from People, separated by commas."
                }
                s if s.starts_with("trigger ") => {
                    "What must happen before this becomes actionable?"
                }
                "person birthday" => "Send YYYY-MM-DD followed by the name.",
                s if s.starts_with("person ") => {
                    "Send YYYY-MM-DD HH:MM HH:MM followed by the person or group name."
                }
                s if s.starts_with("partial ") => "How many minutes are left?",
                s if s.starts_with("carry ") => {
                    "What specific work remains? Send a short task title."
                }
                s if s.starts_with("effort ") => "How many minutes, including any travel?",
                "duration now" => "How many minutes do you have?",
                "place" => "Enter a context label such as home or office.",
                "zone" => "Enter a timezone such as Europe/London.",
                "search" => "Enter part of a title.",
                "capture C" => "Enter YYYY-MM-DD HH:MM HH:MM event title.",
                "capture reminder" => "Enter YYYY-MM-DD HH:MM reminder title.",
                "capture R" => "Enter daily, weekdays, weekends or weekly followed by the title.",
                s if s.starts_with("until ") => "Local time HH:MM?",
                s if s.starts_with("duration ") || s.starts_with("remaining ") => {
                    "How many minutes?"
                }
                s if s.starts_with("model ") => {
                    "Describe the item, including any dates and preferences."
                }
                _ => "Send a title or short note.",
            },
        )),
        ":item" => {
            let a = read(path)?;
            let today = planning::today(path, &a)?;
            let key = today
                .lines()
                .filter_map(|l| l.trim_start_matches("[locked] ").split_whitespace().nth(1))
                .find(|key| key.contains('@') && activity::base(key) == arg)
                .unwrap_or(arg);
            let (mut info, mut keys) = item(&a, key)?;
            if arg.starts_with("C-")
                && let Some(suggestion) = planning::suggested_allocation(path, &a, arg)
            {
                info += &format!("\nProposed pattern: {suggestion}");
                keys.insert(
                    0,
                    vec![(
                        "Review estimate".into(),
                        guard(
                            &a,
                            &format!("/propose-calendar {arg} allocation {suggestion}"),
                        ),
                    )],
                );
            }
            Some((info, keys))
        }
        ":list" => Some(list(&read(path)?, arg)?),
        ":priority" => {
            let a = read(path)?;
            let mut keys = grid(&[]);
            for group in [["P0", "P1"], ["P2", "P3"]] {
                keys.push(
                    group
                        .iter()
                        .map(|v| {
                            (
                                v.to_string(),
                                guard(&a, &format!("/edit {arg} priority {v}")),
                            )
                        })
                        .collect(),
                )
            }
            keys.push(vec![("Menu".into(), "/menu".into())]);
            Some(("Choose priority.".into(), keys))
        }
        ":duration" => {
            let (msg, mut keys) = durations(arg);
            if expected.is_some() {
                let a = read(path)?;
                for (label, cmd) in keys.iter_mut().flatten() {
                    if label != "Menu" {
                        *cmd = guard(&a, cmd)
                    }
                }
            }
            Some((msg, keys))
        }
        ":minutes" => {
            let (n, target) = arg.split_once(' ').ok_or("Missing duration")?;
            cmd = minutes(n.parse()?, target)?;
            None
        }
        ":week" => {
            cmd = format!(
                "/preview today {}",
                8 - clock(&read(path)?)?.weekday().number_from_monday()
            );
            None
        }
        ":allows" => {
            let a = read(path)?;
            let mut buttons = vec![];
            for (name, kind) in [
                ("Hands-free audio", "audio"),
                ("Free to pause and read", "waiting"),
                ("None", "none"),
            ] {
                buttons.push(vec![(
                    name.to_string(),
                    guard(&a, &format!("/edit {arg} allows {kind}")),
                )]);
            }
            buttons.push(vec![("Menu".into(), "/menu".into())]);
            Some(("What is safe during this activity? For driving use only passive audio selected before leaving.".into(),buttons))
        }
        ":questions" => Some(review::next(path, &read(path)?)?),
        ":conflicts" => Some(review::summary(path, &read(path)?, kind, arg)?),
        ":complete" => {
            cmd = format!("/propose-done {arg}");
            None
        }
        ":promote" => {
            cmd = format!("/promote {arg}");
            None
        }
        ":create" => {
            cmd = format!("/propose-add {arg}");
            None
        }
        _ => None,
    };
    if let Some(page) = result {
        if let Some((_, _, revision)) = &mut session.prompt {
            *revision = expected;
        }
        return Ok(page);
    }
    let assigned = session.pending.as_ref().is_some_and(|(old, new, _)| {
        let prior = rows(old);
        rows(new).iter().any(|r| {
            r.id.starts_with("C-")
                && r.f("allocation").starts_with("pending ")
                && prior.iter().any(|v| {
                    v.id == r.id
                        && v.raw != r.raw
                        && r.raw.lines().any(|l| {
                            l.starts_with("- occurrence_") && !v.raw.lines().any(|s| s == l)
                        })
                })
        })
    });
    let followup = session.pending.as_ref().and_then(|(old, new, _)| {
        rows(new)
            .into_iter()
            .find(|r| {
                r.id.starts_with("C-")
                    && r.f("allocation").starts_with("pending ")
                    && intent::notice(*r).is_none()
                    && !rows(old)
                        .iter()
                        .any(|v| v.id == r.id && v.f("allocation") == r.f("allocation"))
            })
            .map(|r| r.id.to_string())
    });
    session.guard = expected;
    let mut answer = session.run_checked(path, &cmd, receipt, authorized)?;
    if cmd == "/confirm" && assigned && answer == "Saved" {
        let (next, keys) = review::next(path, &read(path)?)?;
        return Ok((format!("✅ Assignment saved.\n\n{next}"), keys));
    }
    if cmd.starts_with("/depart ") {
        return Ok(page(
            &answer,
            &[
                ("Today", "/today"),
                ("Tomorrow", "/preview tomorrow"),
                ("Conflicts", ":conflicts"),
            ],
        ));
    }
    if cmd == "/confirm"
        && answer == "Saved"
        && let Some(changed) = followup
    {
        let data = read(path)?;
        if let Some(r) = rows(&data).into_iter().find(|r| {
            r.active()
                && r.id == changed
                && r.id.starts_with("C-")
                && r.f("allocation").starts_with("pending ")
                && intent::notice(*r).is_none()
        }) {
            return Ok(page(
                &format!(
                    "Saved. How far ahead will you know the time for {}?",
                    r.title
                ),
                &[("Choose notice", &format!(":lead {}", r.id))],
            ));
        }
    }
    if let Some((before, after, _)) = &session.pending
        && answer.ends_with("/confirm or /cancel")
    {
        let records = rows(after);
        answer = answer
            .lines()
            .map(|line| {
                let words = line.split_whitespace().collect::<Vec<_>>();
                if let [verb @ ("Change" | "/edit" | "Complete"), id, tail @ ..] = words.as_slice()
                    && let Some(r) = records.iter().find(|r| r.id == id.trim_end_matches('?'))
                {
                    if tail.first() == Some(&"journey") && !r.f("journey").is_empty() {
                        return format!("{}\n{}", r.title, journey::describe(r.f("journey")));
                    }
                    if *verb == "Complete" {
                        return format!("Complete {}?", r.title);
                    }
                    if tail == ["status", "dropped"] {
                        return format!("Drop {}?", r.title);
                    }
                    return format!("{} · {}", r.title, tail.join(" "));
                }
                if line.starts_with("Possible duplicate")
                    && let Some(r) = rows(before).iter().find(|r| line.contains(r.id))
                {
                    return format!(
                        "Possible duplicate of {}. Confirm only for a separate item.",
                        r.title
                    );
                }
                line.to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n");
        return Ok((
            answer,
            grid(&[("Confirm", "/confirm"), ("Cancel", "/cancel")]),
        ));
    }
    if matches!(cmd.as_str(), "/reconsider" | "/rebuild") {
        let (mut summary, keys) = review::summary(path, &read(path)?, &cmd, "")?;
        if answer.starts_with("Review unavailable.") {
            summary = format!(
                "Review unavailable. Kept the current plan.\n{}",
                summary.split_once('\n').map_or("", |(_, rest)| rest)
            );
        } else if let Some((details, _)) = answer.split_once("\n# ") {
            summary += "\n\n";
            summary += details
                .strip_prefix("Model-reviewed outlook.\n")
                .unwrap_or(details);
        }
        return Ok((summary, keys));
    }
    if (cmd.starts_with("/profile Ask tomorrow ")
        || cmd.starts_with("/profile Reserved ")
        || cmd.starts_with("/edit ")
            && matches!(
                cmd.split_whitespace().nth(2),
                Some("notice_days" | "preferred_windows")
            ))
        && answer.starts_with("Updated")
    {
        let (next, buttons) = review::next(path, &read(path)?)?;
        let status = if cmd.starts_with("/profile Ask tomorrow ") {
            "💤 Postponed until tomorrow."
        } else {
            "✅ Saved."
        };
        return Ok((format!("{status}\n\n{next}"), buttons));
    }
    if cmd.starts_with("/edit ")
        && let Some(id) = cmd.split_whitespace().nth(1)
        && let Some(r) = rows(&read(path)?).into_iter().find(|r| r.id == id)
    {
        answer = format!("Updated {}", r.title);
    }
    if cmd.starts_with("/profile ")
        && let Some((name, val)) = cmd[9..].split_once('=')
    {
        let label = match name {
            "daily_review" => "Morning review",
            "smart_alerts" => "Smart reminders",
            "review_hour" => "Review hour",
            "notify_blocks" => "Block alerts",
            _ => "Preference",
        };
        answer = format!("{label} · {val}");
    }

    if cmd.starts_with("/answer ") {
        let a = read(path)?;
        let _ = planning::today(path, &a);
        let (next, k) = yesterday(path, &a)?;
        return Ok((format!("{answer}\n\n{next}"), k));
    }
    if cmd == "/horizon" || cmd.starts_with("/preview ") && answer.matches("# ").count() > 1 {
        let mut days = vec![];
        let mut out = String::from("📆 Schedule · choose a day for details\n");
        for section in answer.split("# ") {
            let mut lines = section.lines();
            if let Some(date) = lines.next().and_then(|v| v.parse::<NaiveDate>().ok()) {
                let label = date.format("%a %e %b").to_string();
                let blocks = lines.filter_map(rolling::block).collect::<Vec<_>>();
                let mins: usize = blocks.iter().map(|(s, e, _)| e - s).sum();
                out += &format!(
                    "\n{label} · {} blocks · {}h {:02}m",
                    blocks.len(),
                    mins / 60,
                    mins % 60
                );
                days.push(vec![(label, format!("/preview {date}"))]);
            }
        }
        days.push(vec![
            ("Questions".into(), ":questions".into()),
            ("Conflicts".into(), ":conflicts".into()),
        ]);
        days.push(vec![("Menu".into(), "/menu".into())]);
        return Ok((out, days));
    }
    if (cmd == "/today" || cmd.starts_with("/preview ") || cmd.starts_with("/plan "))
        && answer.contains("# ")
    {
        return Ok(schedule_page(&read(path)?, &answer));
    }
    if cmd.starts_with("/now") || cmd.starts_with("/track ") || cmd.starts_with("/adjust ") {
        let data = read(path)?;
        if cmd.starts_with("/adjust ") {
            let mut snapshot = data.clone();
            if let Ok(action) = planning::local_view(path, &mut snapshot, "/now") {
                answer = format!("{action}\n\n{answer}");
            }
        }
        answer = answer
            .lines()
            .filter(|l| !l.starts_with("Calendar:"))
            .map(|l| {
                if let Some((id, detail)) = l.split_once(' ')
                    && (detail.starts_with("moved to ") || detail.starts_with("needs a new slot"))
                    && let Some(r) = rows(&data).iter().find(|r| r.id == id)
                {
                    return format!("{} {detail}", r.title);
                }
                l.to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n");
        if let Some((head, day)) = answer.split_once("# ") {
            answer = format!(
                "{}\n\n{}",
                head.trim(),
                schedule_page(&data, &format!("# {day}")).0
            );
        }
        let key = activity::running(&data).or_else(|| {
            if cmd.starts_with("/track ") {
                return cmd.split_whitespace().nth(2).map(str::to_owned);
            }
            if !cmd.starts_with("/now") && !cmd.starts_with("/adjust ") {
                return None;
            }
            answer.split("\n\n").next()?.lines().find_map(|line| {
                let mut fields = line
                    .split_once(" min. Next: ")
                    .map_or(line, |(_, v)| v)
                    .trim_start_matches("[locked] ")
                    .split_whitespace();
                schedule::window(fields.next()?)?;
                let id = fields.next()?;
                matches!(id.split('-').next(), Some("T" | "R" | "A")).then(|| id.to_string())
            })
        });
        if let Some(key) = key {
            return Ok((answer, item(&data, &key)?.1));
        }
        return Ok(page(
            &answer,
            &[
                ("Limited time", ":duration now"),
                ("Adjust", ":adjust"),
                ("Paused items", ":list paused"),
                ("Tasks", ":tasks"),
            ],
        ));
    }
    if cmd == "/hour" {
        answer = format!(
            "🕐 Next hour\n\n{}",
            answer
                .lines()
                .filter(|l| !l.starts_with("Calendar:"))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
    if cmd == "/outlook" {
        let data = read(path)?;
        let (_, live, _) = planning::assessment(path, &data)?;
        let mut text = String::from("🗓 Next 30 days\n");
        for (i, week) in live.days.chunks(7).enumerate() {
            let date = live.first + Duration::days(i as i64 * 7);
            let mins: usize = week
                .iter()
                .flat_map(|d| d.lines().filter_map(rolling::block))
                .map(|(s, e, _)| e - s)
                .sum();
            text += &format!(
                "\n{} · {}h {:02}m scheduled",
                date.format("%e %b"),
                mins / 60,
                mins % 60
            );
        }
        let (summary, keys) = review::summary(path, &data, &cmd, "")?;
        return Ok((format!("{text}\n\n{summary}"), keys));
    }
    Ok((answer, home()))
}

fn yesterday(path: &Path, a: &Files) -> Result<Page> {
    let open = intent::outstanding(path, a)?;
    let Some((date, key)) = open.first() else {
        return Ok(page(
            "✅ Yesterday reviewed. Today's plan reflects your answers.",
            &[("Today", "/today"), ("What now?", "/now")],
        ));
    };
    let all = rows(a);
    let r = all
        .iter()
        .find(|r| r.id == activity::base(key))
        .ok_or("Missing item")?;
    if key.ends_with("-drive") {
        let snapshot = planning::snapshot(path, *date)?;
        let history = if snapshot.is_empty() {
            a.get(&format!("schedule/{date}.md"))
                .map_or("", String::as_str)
        } else {
            &snapshot
        };
        let (start, end, _) = history
            .lines()
            .filter_map(rolling::block)
            .find(|(_, _, id)| id == key)
            .ok_or("Expired review")?;
        let at = schedule::time(start);
        let mut keys = vec![vec![
            (
                "Other time".into(),
                guard(a, &format!(":ask observation {date} {key}")),
            ),
            (
                "Skip".into(),
                guard(a, &format!("/answer {date} {key} skip")),
            ),
        ]];
        let mut times = vec![15, 30, 45, 60, end - start];
        times.sort_unstable();
        times.dedup();
        for group in times.chunks(3) {
            keys.push(
                group
                    .iter()
                    .map(|n| {
                        (
                            format!("{n} min"),
                            guard(a, &format!("/answer {date} {key} travel {at} {n}")),
                        )
                    })
                    .collect(),
            )
        }
        keys.push(vec![("Menu".into(), "/menu".into())]);
        return Ok((
            format!(
                "🚗 Yesterday · {}\n\nIf you left at {at}, how many minutes did the drive take? Choose Other time for a different departure.",
                r.title
            ),
            keys,
        ));
    }
    let work = r.id.starts_with("C-");
    let action = |title: &str, verb: &str| {
        (
            title.into(),
            guard(a, &format!("/answer {date} {key} {verb}")),
        )
    };
    let mut keys = vec![vec![
        action(if work { "All handled" } else { "✅ Done" }, "done"),
        action(if work { "No work" } else { "Not done" }, "missed"),
    ]];
    if work || r.id.starts_with("T-") {
        keys.push(vec![(
            if work {
                "Work remains"
            } else {
                "Partially done"
            }
            .into(),
            guard(
                a,
                &format!(
                    ":ask {} {date} {key}",
                    if work { "carry" } else { "partial" }
                ),
            ),
        )]);
    }
    if r.id.starts_with("T-") {
        keys.push(vec![(
            "No longer needed".into(),
            guard(a, &format!("/edit {} status dropped", r.id)),
        )]);
    }
    keys.push(vec![
        action("Skip question", "skip"),
        ("Later".into(), "/menu".into()),
    ]);
    Ok((
        format!(
            "☀️ Yesterday · {} remaining\n\n{}\n{}",
            open.len(),
            r.title,
            if work {
                "Does anything need carrying forward?"
            } else {
                "Did you finish this?"
            }
        ),
        keys,
    ))
}
fn choices(path: &Path, a: &Files, arg: &str) -> Result<Page> {
    let (offset, mode) = arg.split_once(' ').unwrap_or(("0", arg));
    let i = offset.parse::<usize>()?;
    let (capacity, queue) = planning::queue(path, a, i)?;
    let all = rows(a);
    let mut keys = vec![];
    let immediate = i == 0 && matches!(mode, "5" | "30" | "low");
    let ready = schedule::ready_now(a, &all, mode.parse().unwrap_or(1440))?;
    for key in queue {
        let Some(r) = all.iter().find(|r| r.id == activity::base(&key)) else {
            continue;
        };
        let Some(minutes) = (if immediate {
            ready(*r)
        } else {
            Some(r.minutes())
        }) else {
            continue;
        };
        if match mode {
            "low" => r.f("energy") != "low",
            "important" => !matches!(r.f("priority"), "P0" | "P1"),
            "personal" => r.f("kind") != "optional",
            "all" => false,
            _ => minutes > mode.parse::<usize>()?,
        } {
            continue;
        }
        keys.push(vec![(
            format!(
                "{} · {} min",
                r.title.chars().take(38).collect::<String>(),
                minutes
            ),
            format!(":item {key}"),
        )]);
        if keys.len() == 10 {
            break;
        }
    }
    let d = clock(a)?.date_naive() + Duration::days(i as i64);
    let title = format!(
        "{} · {}h {:02}m before flexible work and buffers\n{}",
        d.format("%a, %e %b"),
        capacity / 60,
        capacity % 60,
        if keys.is_empty() {
            "No matching activities."
        } else if immediate {
            "Fits now. Select an activity to adjust it."
        } else {
            "Ranked alternatives for this day. Select one to adjust it."
        }
    );
    let mut nav = vec![];
    if i > 0 {
        nav.push(("Previous day".into(), format!(":queue {} {mode}", i - 1)))
    }
    if i < 29 {
        nav.push(("Next day".into(), format!(":queue {} {mode}", i + 1)))
    }
    keys.push(nav);
    keys.push(vec![
        ("Other choices".into(), ":options".into()),
        ("Menu".into(), "/menu".into()),
    ]);
    Ok((title, keys))
}
pub fn schedule_page(a: &Files, text: &str) -> Page {
    let all = rows(a);
    let mut keys = vec![];
    let mut out = String::new();
    let mut period = "";
    for line in text.lines() {
        if let Some(date) = line
            .strip_prefix("# ")
            .and_then(|s| s.parse::<NaiveDate>().ok())
        {
            out += &format!("\n📅 {}\n", date.format("%A, %e %B"));
            period = "";
            continue;
        }
        if let Some((s, e, key)) = rolling::block(line)
            && let Some(r) = all.iter().find(|r| r.id == activity::base(key))
        {
            let part = if s < 720 {
                "🌅 Morning"
            } else if s < 1020 {
                "☀️ Afternoon"
            } else {
                "🌙 Evening"
            };
            if period != part {
                out += &format!("\n{part}\n");
                period = part;
            }
            let icon = match r.f("priority") {
                "P0" => "🔴 ",
                "P1" => "🟠 ",
                _ => "",
            };
            let title = if journey::segment(key) {
                line.split_once(key)
                    .map_or(r.title, |(_, rest)| rest.trim())
            } else {
                r.title
            };
            let start = schedule::time(s);
            let label = if line.contains("[provisional]") {
                " (estimate)"
            } else if line.contains("[locked]") {
                " 🔒"
            } else {
                ""
            };
            let extra = if journey::segment(key) {
                ""
            } else {
                line.split_once(" · optional ").map_or("", |(_, v)| v)
            };
            out += &format!("{start}–{} · {icon}{}{label}\n", schedule::time(e), title);
            if !extra.is_empty() {
                out += &format!("  ↳ Optional {extra}\n");
            }
            if keys.len() < 85 {
                keys.push(vec![(
                    format!("{start} · {}", title.chars().take(38).collect::<String>()),
                    guard(a, &format!(":item {key}")),
                )])
            }
        } else if line.starts_with("Travel conflict:") {
            out += &format!("\n⚠️ {line}\n");
        } else if line.starts_with("Fixed conflict") && !out.contains("⚠️ Fixed conflict") {
            out += "\n⚠️ Fixed conflict · check Conflicts.\n";
        } else if line == "OVERLOADED" {
            out += "\n⚠️ Not everything fits.\n";
        } else if line.starts_with("Calendar: ")
            && (line.contains("has no usable start")
                || line.contains("has invalid hours")
                || line.contains("provisional"))
            && !out.contains("📌")
            && let Some(r) = all
                .iter()
                .find(|r| line.split_whitespace().nth(1) == Some(r.id))
        {
            out += &format!("\n📌 Timing to review · {}\n", r.title);
        } else if let Some(note) = line.strip_prefix("Awaiting time: ") {
            out += &format!("\n⏳ {}\n", friendly(note));
        } else if line.starts_with("Local estimate") {
            out += "📝 Provisional schedule\n";
        } else if line.contains(" focus minutes · ") {
            out += &format!(
                "{}\n",
                line.split(" · ").take(2).collect::<Vec<_>>().join(" · ")
            );
        }
    }
    if !text.lines().any(|l| rolling::block(l).is_some()) {
        out += "\nNo scheduled blocks.\n";
    }
    keys.push(vec![
        ("Questions".into(), ":questions".into()),
        ("Conflicts".into(), ":conflicts".into()),
    ]);
    keys.push(vec![
        ("Adjust".into(), ":adjust".into()),
        ("Alternatives".into(), ":options".into()),
    ]);
    keys.push(vec![("Menu".into(), "/menu".into())]);
    (out.trim().into(), keys)
}
pub fn button(name: &str) -> String {
    let icon = match name {
        "What now?" => "▶️",
        "Today" => "📅",
        "Capture" => "➕",
        "Adjust" => "🎚️",
        "Planning" => "🗓",
        "My tasks" => "✅",
        "People" => "👥",
        "Review" => "🔎",
        "Reminders" => "🔔",
        "Settings" => "⚙️",
        "Menu" => "🏠",
        "Tomorrow" => "🌅",
        "Questions" => "💬",
        "Conflicts" => "⚠️",
        "Refresh review" | "Reconsider plan" | "Reconsider" => "🔄",
        "Diagnostics" => "🩺",
        "This week" => "📆",
        "Daily queues" => "📋",
        "All" => "📋",
        "Morning" => "🌅",
        "Afternoon" => "☀️",
        "Evening" => "🌙",
        "Any time" => "🕒",
        "Other" => "✏️",
        "Same day" | "1 day" | "2 days" | "3 days" | "7 days" => "📅",
        "Confirm" => "✅",
        "Cancel" => "✖️",
        "Undo" => "↩️",
        "Yesterday" => "⏪",
        "Next hour" => "🕐",
        "Rebuild schedule" => "🔀",
        "Keep current plan" => "📌",
        "Next week" | "Next 7 days" | "Weekly review" => "📆",
        "30 days" | "Month" | "Monthly window" => "🗓️",
        "Schedule" | "Calendar" | "Event" | "Set one date" | "Other date" => "📅",
        "New commitment" => "➕",
        "Deadlines" | "Set deadline" | "Hard cutoff" => "⏰",
        "Overdue" => "🔴",
        "Due soon" => "🟠",
        "Important" | "Priority" | "Change priority" => "⭐",
        "Active" | "Available" => "🟢",
        "Done" | "Complete" | "Condition met" => "✅",
        "Start" | "Resume" => "▶️",
        "Pause" | "Paused" | "Paused items" => "⏸️",
        "+15 min" | "Remaining time" | "5 minutes" | "30 minutes" => "⏱️",
        "Waiting" | "Mark waiting" | "Wait for event" | "Awaiting time" => "⏳",
        "Postpone" | "Later" | "Until..." => "💤",
        "Drop" => "🗑️",
        "Unblock" | "Allow recovery" => "🔓",
        "Move task" => "📅",
        "Alternatives" | "Other choices" | "Something else" => "🔀",
        "Low energy" => "🪫",
        "High energy" => "⚡",
        "Interrupted" => "⏸️",
        "Running late" | "Limited time" => "⌛",
        "Changed place" => "📍",
        "Free earlier" => "🕊️",
        "Task" | "Tasks" | "Make task" => "☑️",
        "Project" | "Projects" => "📁",
        "Goal" | "Goals" => "🎯",
        "Routine" | "Routines" => "🔁",
        "Someday" => "🌱",
        "Personal" | "Personal interest" => "💛",
        "Inbox" => "📥",
        "Search" => "🔍",
        "Quick note" => "📝",
        "Preference" | "Preferences" => "🎛️",
        "Help" => "❓",
        "Ask model" | "Describe to model" => "🤖",
        "Constraints" => "🚧",
        "Timezone" => "🌐",
        "Review hour" | "Set hours" | "Set time" => "🕒",
        "Reminder" | "Remind me" | "Smart reminders on" | "Block alerts on" => "🔔",
        "Review off" | "Smart reminders off" | "Block alerts off" => "🔕",
        "Morning review on" => "🌅",
        "Review yesterday" => "⏪",
        "Participants" => "👥",
        "Unavailable" => "⛔",
        "Visiting" => "👋",
        "Birthday" => "🎂",
        "Coordination" => "🤝",
        "Flexible work" | "Weekdays" | "Guide me · work" => "💼",
        "Guide me · appointment" | "Open event" | "Any day" => "📅",
        "When will I know?" | "Choose notice" => "⏰",
        "Weekends" => "🌤️",
        "Custom days" | "Custom" => "✏️",
        "Ready to leave" => "🚗",
        "Log actual drive" => "🛣️",
        "Compatible activities" => "🧩",
        "Hands-free audio" => "🎧",
        "Free to pause and read" => "📖",
        "No extra time" | "None" => "➖",
        "Skip question" => "⏭️",
        "Back to tasks" | "Previous" | "Previous day" => "⬅️",
        "Next" | "Next day" | "More" => "➡️",
        _ => "",
    };
    format!("{icon} {}", friendly(name)).trim().to_owned()
}
pub fn friendly(text: &str) -> String {
    text.lines()
        .filter(|l| {
            !l.starts_with("Previously reviewed plan.") && !l.starts_with("Model-reviewed outlook.")
        })
        .map(|l| {
            l.split_whitespace()
                .filter(|v| {
                    let token = v.trim_matches(|c: char| !c.is_ascii_alphanumeric());
                    let mut parts = token.split('-');
                    !(matches!(
                        parts.next(),
                        Some("T" | "C" | "PRJ" | "R" | "P" | "A" | "I" | "G" | "M" | "S" | "F")
                    ) && parts
                        .next()
                        .is_some_and(|d| d.len() == 8 && d.bytes().all(|c| c.is_ascii_digit())))
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n")
        .replace(
            "Local estimate (no model review).",
            "📝 Provisional schedule",
        )
        .replace("/confirm or /cancel", "Choose Confirm or Cancel.")
        .replace("See /outlook.", "See Planning → Conflicts.")
        .replace("deadline_policy", "deadline policy")
        .replace("preferred_windows", "preferred hours")
        .replace("earliest_start", "earliest start")
        .replace("available_windows", "available hours")
        .replace("estimate_min", "estimated minutes")
        .replace("remaining_min", "remaining minutes")
        .replace("period_days", "days each month")
        .replace("notice_days", "days of notice")
        .replace("next_due", "next due")
        .replace(
            "allocation pending weekends",
            "one weekend appointment, minutes",
        )
        .replace("provisional flex weekdays", "estimated weekday minutes")
        .replace(
            "provisional pending weekends",
            "estimated weekend allowance, minutes",
        )
        .replace("allocation flex weekdays", "flexible minutes per weekday")
        .replace("allocation flex", "flexible work on")
        .replace("allocation pending", "one appointment per week on")
}

#[test]
fn model_descriptions_accept_paragraphs_but_local_fields_stay_single_line() {
    let path = Path::new(".");
    let notes = "Arrive early.\r\n\r\n/undo\nLeave after breakfast.";
    for input in ["trip C-20300512-001", "model planner item"] {
        let message = answer(path, input, notes).unwrap();
        assert!(message.contains(notes));
        assert!(!message.starts_with(['/', ':']));
    }
    assert!(
        answer(path, "trip C-20300512-001", notes)
            .unwrap()
            .contains("appointment C-20300512-001")
    );
    for input in [
        "note",
        "capture T",
        "depart C-20300512-001",
        "due T-20300512-001",
    ] {
        assert!(answer(path, input, notes).is_err());
    }
}

#[test]
fn guided_hours_override_late_routine_hint() {
    let tmp = tempfile::tempdir().unwrap();
    let mut a = Repo::open(tmp.path()).unwrap().read().unwrap();
    command(&mut a, "/profile Typical sleep time=23:30").unwrap();
    command(
        &mut a,
        "/add R Pottery | cadence=every day | estimate_min=20 | preferred_windows=22:00-23:00",
    )
    .unwrap();
    let id = rows(&a)[0].id.to_string();
    let input = answer(tmp.path(), &format!("hours {id}"), "09:00-21:00").unwrap();
    command(&mut a, &input).unwrap();
    let day = clock(&a).unwrap().date_naive().succ_opt().unwrap();
    let mut advice = planning::Advice::default();
    advice.anchors.insert(id.clone(), vec![(day, 1320, 1340)]);
    let plan = rolling::Timeline::build(&a, &advice).unwrap();
    let slots = plan.slots();
    assert!(slots[&id].iter().any(|(d, _, _)| *d == day));
    assert!(slots[&id].iter().all(|(_, s, e)| *s >= 540 && *e <= 1260));
}

#[test]
fn common_menu_actions_have_one_icon_and_accessible_text() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path();
    Repo::open(path).unwrap();
    for cmd in [
        "/menu",
        ":tasks",
        ":adjust",
        ":plan",
        ":review",
        ":settings",
        ":capture",
        ":options",
        ":reminders",
        ":people",
        ":diagnostics",
        ":rebuild",
    ] {
        let (_, keys) = route(&mut Session::default(), path, cmd, "", || Ok(true)).unwrap();
        assert!(!keys.is_empty());
        for (label, _) in keys.into_iter().flatten() {
            let display = button(&label);
            assert!(
                !display.starts_with(|c: char| c.is_ascii()),
                "{cmd} - {label}"
            );
            assert!(display.ends_with(&label));
            assert_eq!(button(&display), display);
        }
    }
    assert_eq!(button("Exhibition catalogue"), "Exhibition catalogue");
}
