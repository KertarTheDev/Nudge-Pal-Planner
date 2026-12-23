//! Private-chat navigation. The transport replaces every command with an
//! opaque one-use token. Only the planner session can commit changes.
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
        ("Review", ":review"),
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
fn guard(a: &Files, command: &str) -> String {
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
        "allocation",
        "start",
        "end",
        "repeats",
        "remind",
    ] {
        if !r.f(k).is_empty() {
            info += &format!("\n{k} {}", r.f(k))
        }
    }
    let mut keys = Vec::new();
    let pair = |label: &str, cmd: String| (label.into(), guard(a, &cmd));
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
        keys.push(vec![pair("Set one date", format!(":ask occurrence {id}"))]);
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
        if id.starts_with("T-") || key.contains('@') {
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
                ("Limited time".into(), ":duration now".into()),
            ]);
        }
        keys.push(vec![
            ("Low energy".into(), ":duration low".into()),
            pair("Remind me", format!(":duration snooze {id}")),
        ]);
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
                "active" => r.active() && r.id.starts_with("T-"),
                "waiting" => r.f("status") == "blocked",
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
    if text.contains(['\n', '\r']) || text.is_empty() {
        return fail("One line required");
    }
    match kind {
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
        "model" => Ok(format!(
            "Capture a {target} from this description. Check for duplicates first. {text}"
        )),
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
        ":plan" => Some(page(
            "Planning",
            &[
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
                ("Weekly review", "/review"),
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
                ("Task", ":ask capture T"),
                ("Project", ":ask capture PRJ"),
                ("Goal", ":ask capture G"),
                ("Event", ":ask capture C"),
                ("Routine", ":ask capture R"),
                ("Reminder", ":ask capture reminder"),
                ("Preference", ":ask capture M"),
                ("Someday", ":ask capture S"),
                ("Describe to model", ":ask model planner item"),
            ],
        )),
        ":ask" => Some(ask(
            session,
            arg,
            match arg {
                s if s.starts_with("due ") => "Enter YYYY-MM-DD or YYYY-MM-DD HH:MM.",
                s if s.starts_with("flex ") => {
                    "Send days and minutes per day, e.g. weekdays 180 or Mon/Wed 60."
                }
                s if s.starts_with("pending ") => {
                    "Send possible days and total minutes including travel for one externally assigned session per week, e.g. weekends 75."
                }
                s if s.starts_with("occurrence ") => {
                    "Send YYYY-MM-DD HH:MM-HH:MM including travel, or YYYY-MM-DD followed by remaining minutes for flexible work. Use 0 to skip or clear to remove the override."
                }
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
        ":conflicts" => {
            let a = read(path)?;
            let risks = planning::risks(path, &a)?;
            Some(page(
                if risks.is_empty() {
                    "No current warnings."
                } else {
                    &risks
                },
                &[("Adjust", ":adjust"), ("Reconsider", "/reconsider")],
            ))
        }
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
    session.guard = expected;
    let mut answer = session.run_checked(path, &cmd, receipt, authorized)?;
    if session.pending.is_some() && answer.ends_with("/confirm or /cancel") {
        return Ok((
            answer,
            grid(&[("Confirm", "/confirm"), ("Cancel", "/cancel")]),
        ));
    }
    if cmd.starts_with("/now") || cmd.starts_with("/track ") || cmd.starts_with("/adjust ") {
        let data = read(path)?;
        if cmd.starts_with("/adjust ") {
            let mut snapshot = data.clone();
            if let Ok(action) = planning::local_view(path, &mut snapshot, "/now") {
                answer = format!("{action}\n\n{answer}");
            }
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
    Ok((answer, home()))
}
