//! Rebuild each question from the current workspace. Only answers and explicit
//! postponements persist, through the same guarded decisions as other edits.
use super::*;
use std::collections::BTreeMap;

struct Question {
    prompt: String,
    keys: Keys,
}

fn questions(a: &Files, advice: &planning::Advice, live: &rolling::Timeline) -> Vec<Question> {
    let mut pending = vec![];
    let p = a.get("data/profile.md").map_or("", String::as_str);
    let day = live.first;
    let mut add = |id: &str, prompt: String, actions: Vec<(&str, String)>| {
        let key = format!("Ask tomorrow {id}");
        if field(p, &key) == day.to_string() {
            return;
        }
        let mut keys = actions
            .chunks(2)
            .map(|row| {
                row.iter()
                    .map(|(name, cmd)| (name.to_string(), guard(a, cmd)))
                    .collect()
            })
            .collect::<Keys>();
        keys.push(vec![
            (
                "Tomorrow".into(),
                guard(a, &format!("/profile {key}={day}")),
            ),
            ("Menu".into(), "/menu".into()),
        ]);
        pending.push(Question { prompt, keys });
    };
    let all = rows(a);
    for r in all
        .iter()
        .filter(|r| r.active() && r.id.starts_with("C-") && r.f("start").is_empty())
    {
        let id = r.id;
        let title = r.title;
        if r.f("repeat_until")
            .parse::<NaiveDate>()
            .is_ok_and(|end| end < day)
            || r.f("date").parse::<NaiveDate>().is_ok_and(|start| {
                start >= day + Duration::days(30)
                    || (start < day - Duration::days(1)
                        && r.f("repeats").is_empty()
                        && r.f("allocation").is_empty())
            })
        {
            continue;
        }
        if let Some(rule) = calendar::rule(r.f("allocation")) {
            if !rule.pending {
                continue;
            }
            if intent::notice(*r).is_none() {
                add(
                    id,
                    format!("🗓 {title}\n\nHow far ahead will you know the time?"),
                    vec![
                        ("Same day", format!("/edit {id} notice_days 0")),
                        ("1 day", format!("/edit {id} notice_days 1")),
                        ("2 days", format!("/edit {id} notice_days 2")),
                        ("Other", format!(":lead {id}")),
                    ],
                );
            } else if calendar::due_question(*r, day) {
                add(
                    id,
                    format!("🗓 {title}\n\nHas the organizer confirmed the time?"),
                    vec![("Set time", format!(":dates {id}"))],
                );
            }
        } else {
            let mut actions = vec![];
            let mut prompt = format!("🗓 {title}\n\nHow should I reserve time for this?");
            if let Some(pattern) = advice.calendar.get(id) {
                prompt += &format!("\nSuggested allocation {pattern}");
                actions.push((
                    "Review estimate",
                    format!("/propose-calendar {id} allocation {pattern}"),
                ));
            }
            actions.extend([
                ("Flexible work", format!(":days flex {id}")),
                ("Awaiting time", format!(":days pending {id}")),
                ("Open event", format!(":item {id}")),
            ]);
            add(id, prompt, actions);
        }
    }
    for &key in constraints::Constraints::read(p).unresolved() {
        if advice
            .ask_profile
            .as_ref()
            .is_some_and(|v| !v.iter().any(|k| k == key))
        {
            continue;
        }
        let times = field(p, key)
            .split_whitespace()
            .map(|v| v.trim_matches(|c: char| !c.is_ascii_digit()))
            .filter(|v| schedule::minute(v).is_some())
            .take(4)
            .collect::<Vec<_>>();
        let mut prompt = format!("🕒 {key}");
        if !times.is_empty() {
            prompt += &format!(" · {}", times.join(", "));
        }
        prompt += match key {
            "Commute or travel constraints" => {
                "\n\nAre there regular trips outside your existing activities? Choose No extra time if travel is already included. For variable travel, open a calendar item and choose Plan journey."
            }
            "Work or study hours" => {
                "\n\nDo you need fixed hours outside your existing shifts? Choose No extra time for work already scheduled."
            }
            _ => "\n\nReserve additional time for this? Existing explicit blocks stay in place.",
        };
        add(
            key,
            prompt,
            vec![
                ("Set hours", format!(":ask reserved {key}")),
                ("No extra time", format!("/profile Reserved {key}=none")),
            ],
        );
    }
    let mut relevant = std::collections::HashSet::new();
    for line in live.days.iter().take(7).flat_map(|s| s.lines()) {
        if let Some((_, _, k)) = rolling::block(line) {
            relevant.insert(activity::base(k));
        }
    }
    for r in &all {
        if relevant.contains(r.id) {
            relevant.insert(r.f("project"));
        }
    }
    for r in all
        .iter()
        .filter(|r| r.active() && matches!(r.id.split('-').next(), Some("T" | "A" | "R" | "PRJ")))
    {
        let raw = r.f("preferred_windows");
        if raw.is_empty()
            || raw.to_ascii_lowercase().starts_with("any free window >=")
            || raw
                .split(',')
                .any(|v| schedule::preference(v, 1260).is_some())
            || (0..7).any(|i| {
                advice
                    .windows(*r, day + Duration::days(i))
                    .iter()
                    .any(|w| !w.is_empty())
            })
        {
            continue;
        }
        let id = r.id;
        if !relevant.contains(id) {
            continue;
        }
        let actions = ["Morning", "Afternoon", "Evening", "Any time"]
            .into_iter()
            .map(|name| {
                (
                    name,
                    format!(
                        "/edit {id} preferred_windows {}",
                        if name == "Any time" {
                            "00:00-24:00".into()
                        } else {
                            name.to_lowercase()
                        }
                    ),
                )
            })
            .collect();
        add(
            id,
            format!(
                "🌤 {}\n\nWhich time should replace the unclear preference “{}”? This is a preference only.",
                r.title,
                raw.chars().take(120).collect::<String>()
            ),
            actions,
        );
    }
    pending
}
pub(super) fn next(path: &Path, a: &Files) -> Result<Page> {
    let (advice, live, _) = planning::assessment(path, a)?;
    let pending = questions(a, &advice, &live);
    let count = pending.len();
    if let Some(q) = pending.into_iter().next() {
        Ok((
            format!("💬 Questions remaining · {count}\n\n{}", q.prompt),
            q.keys,
        ))
    } else {
        Ok(page(
            "✅ No questions waiting right now.",
            &[("Today", "/today"), ("Conflicts", ":conflicts")],
        ))
    }
}

fn issues(a: &Files, live: &rolling::Timeline) -> Vec<String> {
    let all = rows(a);
    let mut groups = BTreeMap::<String, Vec<String>>::new();
    for line in &live.alerts {
        if line.starts_with("Calendar:") && !line.contains("invalid hours") {
            continue;
        }
        let (date, body) = line
            .split_once(' ')
            .filter(|(d, _)| d.parse::<NaiveDate>().is_ok())
            .unwrap_or(("", line));
        let mut title = body.to_string();
        for r in &all {
            if title.contains(r.id) {
                title = title.replace(r.id, if body.contains(r.title) { "" } else { r.title });
            }
        }
        let dates = groups.entry(title).or_default();
        if !date.is_empty() && !dates.iter().any(|d| d == date) {
            dates.push(date.into());
        }
    }
    groups
        .into_iter()
        .map(|(mut title, dates)| {
            if let Some(day) = dates.first() {
                title += &format!(" · {day}");
                if dates.len() == 2 {
                    title += " and 1 more day"
                } else if dates.len() > 2 {
                    title += &format!(" and {} more days", dates.len() - 1)
                }
            }
            title
        })
        .collect()
}
pub(super) fn summary(path: &Path, a: &Files, view: &str, arg: &str) -> Result<Page> {
    let (advice, live, reviewed) = planning::assessment(path, a)?;
    let n = questions(a, &advice, &live).len();
    let warnings = issues(a, &live);
    let mut keys = vec![];
    let text = if view == ":conflicts" {
        let index = arg
            .parse::<usize>()
            .unwrap_or(0)
            .min(warnings.len().saturating_sub(1));
        let mut nav = vec![];
        if index > 0 {
            nav.push(("Previous".into(), format!(":conflicts {}", index - 1)))
        }
        if index + 1 < warnings.len() {
            nav.push(("Next".into(), format!(":conflicts {}", index + 1)))
        }
        if !nav.is_empty() {
            keys.push(nav)
        }
        keys.push(vec![
            ("Adjust".into(), ":adjust".into()),
            ("Reconsider".into(), "/reconsider".into()),
        ]);
        warnings.get(index).map_or_else(
            || "✅ No current conflicts or shortfalls.".into(),
            |w| {
                format!(
                    "⚠️ Planning issues · {} of {}\n\n{w}",
                    index + 1,
                    warnings.len()
                )
            },
        )
    } else {
        let blocks = live.days[0]
            .lines()
            .filter_map(rolling::block)
            .collect::<Vec<_>>();
        let count = blocks.len();
        let overdue = rows(a)
            .iter()
            .filter(|r| {
                r.active()
                    && r.id.starts_with("T-")
                    && r.f("due")
                        .split_whitespace()
                        .next()
                        .is_some_and(|v| v.parse::<NaiveDate>().is_ok_and(|d| d < live.first))
                    && blocks.iter().any(|(_, _, key)| activity::base(key) == r.id)
            })
            .count();
        let status = if reviewed {
            "✅ Plan reviewed"
        } else {
            "📝 Local plan updated · model review unavailable"
        };
        format!(
            "{status}\n\n📅 Today · {count} scheduled blocks\n🔴 Overdue tasks scheduled today · {overdue}\n💬 Questions · {n}\n⚠️ Planning issues over 30 days · {}",
            warnings.len()
        )
    };
    keys.push(vec![
        ("Today".into(), "/today".into()),
        ("This week".into(), ":week".into()),
    ]);
    keys.push(vec![
        (format!("💬 Questions ({n})"), ":questions".into()),
        ("Conflicts".into(), ":conflicts".into()),
    ]);
    keys.push(vec![("Menu".into(), "/menu".into())]);
    Ok((text, keys))
}

#[test]
fn repeated_conflicts_keep_names_and_distinct_counts() {
    let mut a = Files::new();
    let day = "2031-03-11".parse().unwrap();
    domain::add(
        &mut a,
        "C Art fair | date=2031-03-11 | start=09:00 | end=10:00",
        day,
    )
    .unwrap();
    let id = rows(&a)[0].id;
    let mut live = rolling::Timeline::build(&a, &planning::Advice::default()).unwrap();
    live.alerts = vec![
        format!("2031-03-11 Fixed conflict {id}"),
        format!("2031-03-12 Fixed conflict {id}"),
        format!("Calendar: {id} Art fair awaiting assignment"),
    ];
    let groups = issues(&a, &live);
    assert_eq!(groups.len(), 1);
    assert!(groups[0].contains("Art fair") && groups[0].contains("1 more day"));
    assert!(!groups[0].contains(id));
}

#[test]
fn review_suggestions_filter_questions_without_creating_reservations() {
    let mut a = Files::new();
    a.insert(
        "data/profile.md".into(),
        "- Meals: varies\n- Recovery: varies\n".into(),
    );
    let day = clock(&a).unwrap().date_naive();
    let mut advice = planning::Advice::default();
    let live = rolling::Timeline::build(&a, &advice).unwrap();
    assert_eq!(questions(&a, &advice, &live).len(), 2);
    advice
        .apply(
            &a,
            day,
            r#"{"focus":[],"adjust":[],"ask_profile":["Recovery"]}"#,
        )
        .unwrap();
    let prompts = questions(&a, &advice, &live);
    assert_eq!(prompts.len(), 1);
    assert!(prompts[0].prompt.contains("Recovery"));
    assert_eq!(
        constraints::Constraints::read(&a["data/profile.md"])
            .on(day)
            .count(),
        0
    );
}
