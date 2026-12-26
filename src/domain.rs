use super::*;
pub const TYPES: [(&str, &str); 11] = [
    ("P", "people"),
    ("T", "tasks"),
    ("C", "calendar"),
    ("R", "recurring"),
    ("A", "activities"),
    ("I", "inbox"),
    ("PRJ", "projects"),
    ("G", "goals"),
    ("S", "someday"),
    ("F", "feedback"),
    ("M", "preferences"),
];
pub fn field<'a>(s: &'a str, k: &str) -> &'a str {
    s.lines()
        .filter_map(|l| l.trim().strip_prefix("- ")?.split_once(':'))
        .find(|(key, _)| key.eq_ignore_ascii_case(k))
        .map(|(_, v)| v.trim())
        .unwrap_or("")
}
pub fn set(s: &str, k: &str, v: &str) -> String {
    let mut out = String::new();
    let mut seen = false;
    for l in s.split_inclusive('\n') {
        if l.trim()
            .strip_prefix("- ")
            .and_then(|x| x.split_once(':'))
            .is_some_and(|(x, _)| x.eq_ignore_ascii_case(k))
        {
            out += &format!("- {k}: {v}\n");
            seen = true
        } else {
            out += l
        }
    }
    if !seen {
        out += &format!("\n- {k}: {v}\n")
    }
    out
}
#[derive(Clone, Copy)]
pub struct Row<'a> {
    pub key: &'a str,
    pub id: &'a str,
    pub title: &'a str,
    pub raw: &'a str,
}
impl<'a> Row<'a> {
    pub fn f(&self, k: &str) -> &'a str {
        let value = field(self.raw, k);
        match k {
            "preferred_windows" if value.is_empty() => field(self.raw, "preferred_window"),
            "work_date" if value.is_empty() => field(self.raw, "do_on"),
            _ => value,
        }
    }
    pub fn active(&self) -> bool {
        matches!(self.f("status"), "active" | "")
    }
    pub fn project_focus(&self) -> bool {
        if !self.id.starts_with("R-") || self.f("project").is_empty() {
            return false;
        }
        match self.f("session_type") {
            "focus" => true,
            "" => {
                // Legacy focus records had only their title to distinguish them.
                let title = self.title.trim().to_lowercase();
                title == "focus" || title == "focus session" || title.ends_with(" focus session")
            }
            _ => false,
        }
    }
    pub fn minutes(&self) -> usize {
        self.f("remaining_min")
            .parse()
            .or_else(|_| self.f("estimate_min").parse())
            .or_else(|_| self.f("min_duration").parse())
            .unwrap_or(30)
    }
}
pub fn rows(a: &Files) -> Vec<Row<'_>> {
    let mut out = vec![];
    for (k, s) in a {
        if !k.starts_with("data/") || k.ends_with("/completed.md") {
            continue;
        }
        if let Some((_, body)) = s.split_once("## Records") {
            for raw in body.split("\n### ").skip(1) {
                if let Some((id, title)) = raw.lines().next().and_then(|x| x.split_once(" - "))
                    && !id.contains("YYYY")
                {
                    out.push(Row {
                        key: k,
                        id,
                        title,
                        raw,
                    });
                }
            }
        }
    }
    out
}
fn words(t: &str) -> Vec<String> {
    t.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !matches!(*w, "the" | "my" | "to" | "for"))
        .map(String::from)
        .collect()
}
pub fn search(a: &Files, q: &str) -> Result<String> {
    Ok(matches_for(a, q)?.join("\n").chars().take(12000).collect())
}
pub fn matches_for(a: &Files, q: &str) -> Result<Vec<String>> {
    let db = rusqlite::Connection::open_in_memory()?;
    db.execute_batch("create virtual table idx using fts5(body,tokenize='porter unicode61')")?;
    let query = words(q)
        .into_iter()
        .take(80)
        .map(|w| format!("\"{w}\""))
        .collect::<Vec<_>>()
        .join(" OR ");
    if query.is_empty() {
        return Ok(vec![]);
    }
    let tx = db.unchecked_transaction()?;
    {
        let mut insert = tx.prepare("insert into idx values(?)")?;
        for r in rows(a) {
            insert.execute([r.raw])?;
        }
    }
    tx.commit()?;
    let mut stmt = db.prepare("select body from idx where idx match ? order by rank limit 12")?;
    let items = stmt
        .query_map([query], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(items)
}
fn validate_link(all: &[Row<'_>], owner: &str, key: &str, value: &str) -> Result<()> {
    if !agent::FIELDS.contains(&key) {
        return fail(
            "Unknown field. Use available_windows for hard limits or preferred_windows for preferences. Existing Markdown is preserved.",
        );
    }
    let target = value.trim();
    journey::validate(owner, key, target)?;
    if key == "allocation"
        && (!owner.starts_with("C-")
            || calendar::rule(target).is_none()
            || all
                .iter()
                .any(|r| r.id == owner && !r.f("start").is_empty()))
    {
        return fail("Use an untimed calendar item and a valid allocation");
    }
    if key == "occurrence" {
        let (date, spec) = calendar::occurrence(target).ok_or("Invalid occurrence override")?;
        let record = all
            .iter()
            .find(|r| r.id == owner && owner.starts_with("C-") && r.f("start").is_empty())
            .ok_or("Select an existing untimed calendar item")?;
        if spec != "clear"
            && schedule::window(spec).is_none()
            && spec != "0"
            && !calendar::allows_effort(*record, date)
        {
            return fail("Select a flexible work date");
        }
    }
    if !target.is_empty() {
        let day = |d: &str| d.trim().parse::<NaiveDate>().is_ok();
        let valid = match key.to_lowercase().as_str() {
            "trigger" | "released" if !(owner.starts_with("R-") || owner.starts_with("T-")) => {
                false
            }
            "deadline_policy" => owner.starts_with("T-") && matches!(target, "hard" | "soft"),
            "allows" => {
                matches!(owner.split('-').next(), Some("T" | "A" | "R" | "C"))
                    && matches!(target, "audio" | "waiting" | "none")
            }
            "kind" => matches!(target, "optional" | "obligation" | "routine" | "workload"),
            "effect" => {
                owner.starts_with("P-")
                    && matches!(
                        target,
                        "available" | "unavailable" | "opportunity" | "birthday" | "coordinate"
                    )
            }
            "period_days" => owner.starts_with("R-") && intent::period(target).is_some(),
            "notice_days" => target.parse::<u16>().is_ok_and(|n| n <= 365),
            "released" => day(target),
            "session_type" => owner.starts_with("R-") && matches!(target, "focus" | "routine"),
            "available_windows" => target
                .split(',')
                .all(|w| constraints::availability_window(w).is_some()),
            "priority" => matches!(target, "P0" | "P1" | "P2" | "P3"),
            "estimate_min" | "remaining_min" => target
                .parse::<u32>()
                .is_ok_and(|n| n <= 525600 && (n > 0 || key == "remaining_min")),
            "date" | "next_due" | "repeat_until" | "work_date" | "earliest_start" => day(target),
            "due" => {
                day(target)
                    || chrono::NaiveDateTime::parse_from_str(target, "%Y-%m-%d %H:%M").is_ok()
            }
            "remind" => chrono::NaiveDateTime::parse_from_str(target, "%Y-%m-%d %H:%M").is_ok(),
            "start" | "end" => {
                (key == "end" && target == "24:00")
                    || chrono::NaiveTime::parse_from_str(target, "%H:%M").is_ok()
            }
            "except" => target.split(',').all(day),
            "postpone" => target.split(',').all(|x| {
                x.split_once('>')
                    .is_some_and(|(a, b)| day(a) && day(b) && a.trim() < b.trim())
            }),
            "target_frequency" if target.ends_with("/day") => target
                .trim_end_matches("/day")
                .parse::<u8>()
                .is_ok_and(|n| (1..=24).contains(&n)),
            _ => true,
        };
        if !valid {
            return fail(format!("Invalid {key}"));
        }
    }
    if target.is_empty() {
        return Ok(());
    }
    let prefix = match key.to_ascii_lowercase().as_str() {
        "project" => "PRJ-",
        "next_action_id" if owner.starts_with("PRJ-") => "T-",
        "next_action_id" => return fail("Only projects have a next_action_id. Omit this field."),
        _ => return Ok(()),
    };
    if target == owner
        || !target.starts_with(prefix)
        || all.iter().filter(|r| r.id == target).count() != 1
    {
        return fail(format!(
            "Use an existing {prefix} ID for {key} or omit that field"
        ));
    }
    Ok(())
}
pub fn edit(a: &mut Files, id: &str, k: &str, v: &str) -> Result<()> {
    if !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        || k.is_empty()
        || v.contains(['\r', '\n'])
    {
        return fail("Bad field");
    }
    let all = rows(a);
    validate_link(&all, id, k, v)?;
    let mut found = all.iter().filter(|r| r.id == id);
    let r = found.next().ok_or("Unknown ID")?;
    if found.next().is_some() {
        return fail("Ambiguous ID");
    }
    let key = r.key.to_string();
    if k == "start" && !r.f("allocation").is_empty() {
        return fail("Set a dated occurrence instead of changing every start");
    }
    let new = if k == "occurrence" {
        let (date, spec) = calendar::occurrence(v.trim()).ok_or("Invalid occurrence override")?;
        if spec != "clear" && calendar::replaces_assignment(*r, date) {
            return fail("Clear the previous weekly assignment first");
        }
        set(
            r.raw,
            &calendar::override_key(date),
            if spec == "clear" { "" } else { spec },
        )
    } else if k == "check" {
        let target = format!("- [ ] {v}");
        if !r.raw.lines().any(|l| l.trim() == target) {
            return fail("Unknown checklist entry");
        }
        r.raw.replacen(&target, &format!("- [x] {v}"), 1)
    } else {
        set(r.raw, k, v)
    };
    if matches!(k, "journey" | "start" | "allocation")
        && !field(&new, "journey").is_empty()
        && field(&new, "start").is_empty()
    {
        return fail("Journey needs a timed appointment");
    }
    let text = a[&key].replacen(&format!("\n### {}", r.raw), &format!("\n### {new}"), 1);
    a.insert(key, text);
    Ok(())
}
pub fn add(a: &mut Files, arg: &str, d: NaiveDate) -> Result<String> {
    let mut parts = arg.split('|').map(str::trim);
    let (ty, title) = parts
        .next()
        .unwrap()
        .split_once(' ')
        .ok_or("Use /add T title")?;
    let name = TYPES.iter().find(|x| x.0 == ty).ok_or("Unknown type")?.1;
    if title.trim().is_empty() || arg.contains(['\n', '\r']) {
        return fail("Invalid title");
    }
    let prefix = format!("{ty}-{}-", d.format("%Y%m%d"));

    let all = rows(a);
    let n = all
        .iter()
        .filter_map(|r| r.id.strip_prefix(&prefix)?.parse::<usize>().ok())
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or("ID overflow")?;
    let id = format!("{prefix}{n:03}");
    let mut record = format!(
        "{id} - {title}\n- status: {}\n- priority: P2\n",
        if matches!(ty, "I" | "S") {
            "inbox"
        } else {
            "active"
        }
    );
    for attr in parts {
        let (k, v) = attr.split_once('=').ok_or("Use field=value")?;
        if !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || k.is_empty()
            || k.eq_ignore_ascii_case("status")
        {
            return fail("Invalid field");
        }
        validate_link(&all, &id, k, v)?;
        if k == "checklist" {
            for item in v.split(';') {
                record += &format!("  - [ ] {}\n", item.trim())
            }
        } else {
            record = set(&record, k, v)
        }
    }
    if !field(&record, "journey").is_empty() && field(&record, "start").is_empty() {
        return fail("Journey needs a timed appointment");
    }
    if !field(&record, "allocation").is_empty() && !field(&record, "start").is_empty() {
        return fail("Choose fixed or flexible timing");
    }
    if let Some(r) = all.iter().find(|r| {
        r.id.starts_with(&format!("{ty}-"))
            && !matches!(r.f("status"), "done" | "dropped")
            && r.title.trim().eq_ignore_ascii_case(title.trim())
            && [
                "due",
                "date",
                "project",
                "start",
                "cadence",
                "participants",
                "effect",
                "period_days",
            ]
            .iter()
            .all(|k| r.f(k) == field(&record, k))
    }) {
        return Ok(format!("Existing {} {}", r.id, r.title));
    }
    let dest = a
        .entry(format!("data/{name}.md"))
        .or_insert_with(|| format!("# {name}\n\n## Records\n"));
    if !dest.contains("## Records") {
        return fail("Missing Records heading");
    }
    dest.push_str(&format!("\n### {record}\n"));
    Ok(format!("Added {id} {title}"))
}
pub fn done(a: &mut Files, arg: &str, d: NaiveDate) -> Result<String> {
    let (key, actual) = arg.split_once(' ').unwrap_or((arg, ""));
    let id = key.split('@').next().unwrap();
    let all = rows(a);
    let r = all.iter().find(|x| x.id == id).ok_or("Unknown ID")?;
    if !r.active() {
        return fail("Item is not active");
    }
    let title = r.title.to_owned();
    let related: Vec<_> = all
        .iter()
        .filter(|t| t.f("next_action_id") == id || t.f("project") == id && t.project_focus())
        .map(|r| r.id.to_owned())
        .collect();
    if id.starts_with("R-") || id.starts_with("A-") {
        let (_, occ) = key
            .split_once('@')
            .ok_or("Specify occurrence ID@YYYY-MM-DD-01")?;
        let day: NaiveDate = occ.get(..10).ok_or("Bad occurrence")?.parse()?;
        if let Some((start, end)) = intent::bounds(*r, day)
            && (day < start || day > end || intent::fulfilled(a, *r, day))
        {
            return fail("Already complete or outside this window");
        }
        let times = schedule::daily_count(*r);
        if !(1..=times).any(|n| occ == format!("{day}-{n:02}")) || day > d {
            return fail("Invalid occurrence");
        }
        if a.get("data/completed.md")
            .is_some_and(|x| x.contains(&format!(" - {key} - ")))
        {
            return fail("Already done");
        }
        let completed = a.get("data/completed.md").map_or("", String::as_str);
        let all_done = (1..=times).all(|n| {
            let other = format!("{id}@{day}-{n:02}");
            other == key || completed.contains(&other)
        });
        let next = schedule::next(r.f("cadence"), day).filter(|n| {
            if !r.f("period_days").is_empty() {
                return false;
            }
            all_done
                && !r
                    .f("next_due")
                    .parse::<NaiveDate>()
                    .is_ok_and(|old| old > *n)
        });
        edit(a, id, "last_done", &d.to_string())?;
        if let Some(next) = next {
            edit(a, id, "next_due", &next.to_string())?
        }
    } else {
        if !matches!(id.split('-').next(), Some("PRJ" | "T" | "G"))
            || id != key
            || r.raw.contains("- [ ]")
        {
            return fail("Check required components first");
        }
        edit(a, id, "status", "done")?;
        for x in related {
            if x.starts_with("R-") {
                edit(a, &x, "status", "blocked")?
            } else {
                edit(a, &x, "next_action_id", "")?
            }
        }
    }
    let log = a.entry("data/completed.md".into()).or_default();
    log.push_str(&format!("\n### {d} - {key} - {title}\n"));
    if !actual.is_empty() {
        log.push_str(&format!("- actual_min: {}\n", actual.parse::<u32>()?))
    }
    for (path, text) in a.iter_mut().filter(|(p, _)| p.starts_with("schedule/")) {
        let _ = path;
        *text = text
            .split_inclusive('\n')
            .map(|l| {
                if l.split_whitespace().any(|w| w == key) && !l.starts_with("[done]") {
                    format!("[done] {l}")
                } else {
                    l.into()
                }
            })
            .collect();
    }
    Ok(format!("Completed {title}"))
}
pub fn timezone(value: &str) -> Result<chrono_tz::Tz> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(chrono_tz::UTC);
    }
    // Bare GMT/UTC offsets in legacy profiles use east-positive notation.
    // IANA Etc/GMT names use the opposite sign and must pass through unchanged.
    let upper = value.to_ascii_uppercase();
    if let Some(offset) = upper
        .strip_prefix("GMT")
        .or_else(|| upper.strip_prefix("UTC"))
        && let Some(sign) = offset
            .trim()
            .chars()
            .next()
            .filter(|c| matches!(c, '+' | '-'))
    {
        let hours = offset.trim()[1..].trim();
        let hours = hours.strip_suffix(":00").unwrap_or(hours);
        if (1..=2).contains(&hours.len()) && hours.bytes().all(|b| b.is_ascii_digit()) {
            let h = hours.parse::<i16>()?;
            if h == 0 {
                return Ok(chrono_tz::UTC);
            }
            let west = if sign == '+' { -h } else { h };
            if let Ok(zone) = format!("Etc/GMT{west:+}").parse() {
                return Ok(zone);
            }
        }
    } else if let Ok(zone) = value.parse() {
        return Ok(zone);
    }
    fail(
        "Invalid profile timezone. Use /profile Timezone=Area/City or a whole-hour offset such as UTC+3",
    )
}

pub fn clock(a: &Files) -> Result<chrono::DateTime<chrono_tz::Tz>> {
    let tz = field(
        a.get("data/profile.md").map_or("", String::as_str),
        "Timezone",
    );
    Ok(chrono::Utc::now().with_timezone(&timezone(tz)?))
}

// Optional loopback-only semantic candidate ranking. Never merge on this score.
pub fn similar(a: &Files, query: &str) -> Result<Vec<String>> {
    let Ok(model) = env::var("NUDGEPAL_EMBED_MODEL") else {
        return Ok(vec![]);
    };
    let mut scores = Vec::new();
    let agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .proxy(None)
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .build()
        .new_agent();
    for chunk in rows(a).chunks(64) {
        let input: Vec<_> = std::iter::once(query)
            .chain(chunk.iter().map(|r| r.title))
            .collect();
        let response: Value = agent
            .post("http://127.0.0.1:11434/api/embed")
            .send_json(json!({"input":input,"model":model}))?
            .body_mut()
            .read_json()?;
        let vecs: Vec<Vec<f32>> = serde_json::from_value(response["embeddings"].clone())?;
        if vecs.len() != input.len() {
            return fail("Incomplete embedding response");
        }
        for (r, v) in chunk.iter().zip(vecs.iter().skip(1)) {
            let score: f32 = vecs[0].iter().zip(v).map(|(x, y)| x * y).sum();
            scores.push((score, r.raw));
        }
    }
    scores.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(scores
        .into_iter()
        .take(6)
        .map(|(_, s)| s.to_owned())
        .collect())
}

pub fn review(a: &Files, month: Option<&str>) -> Result<String> {
    let heading = month.map_or_else(|| "Weekly review".into(), |m| format!("Monthly focus {m}"));
    let mut facts = review_facts(a, month)?;
    let tracked = activity::review(a);
    if !tracked.is_empty() {
        facts += &format!("\n{tracked}")
    }
    Ok(format!(
        "{heading}\n{facts}\nWas recovery protected? Choose one outcome for next week."
    ))
}
pub fn review_facts(a: &Files, month: Option<&str>) -> Result<String> {
    let now = clock(a)?.date_naive();
    if let Some(m) = month {
        format!("{m}-01").parse::<NaiveDate>()?;
    }
    let mut lines = Vec::new();
    let all = rows(a);
    let history = a.get("data/completed.md").map_or("", String::as_str);
    let mut samples = std::collections::BTreeMap::<String, Vec<u32>>::new();
    let mut finished = 0;
    for entry in history.split("\n### ").skip(1) {
        let Some((heading, _)) = entry.split_once('\n') else {
            continue;
        };
        let Some(day) = heading
            .split_whitespace()
            .next()
            .and_then(|s| s.parse::<NaiveDate>().ok())
        else {
            continue;
        };
        if month.map_or((0..7).contains(&(now - day).num_days()), |m| {
            heading.starts_with(m)
        }) {
            finished += 1
        }
        if let Some(title) = heading.splitn(3, " - ").nth(2)
            && let Ok(n) = field(entry, "actual_min").parse()
        {
            samples.entry(title.to_lowercase()).or_default().push(n)
        }
    }
    lines.push(format!("{finished} recorded completions"));
    for r in &all {
        if r.f("status") == "done" || r.f("status") == "dropped" {
            continue;
        }
        if r.id.starts_with("I-") {
            lines.push(format!("Inbox: {}", r.title));
            continue;
        }
        if r.f("status") == "blocked" {
            lines.push(format!("Waiting: {} {}", r.title, r.f("blocked_by")));
            continue;
        }
        if r.id.starts_with("G-") {
            lines.push(format!("Goal: {}", r.title))
        }
        if r.id.starts_with("PRJ-") {
            let action = all
                .iter()
                .find(|t| t.id == r.f("next_action_id") && t.active())
                .map_or("needs a next action", |t| t.title);
            lines.push(format!("{} - {action}", r.title))
        }
        for date in [r.f("due"), r.f("deadline"), r.f("next_due"), r.f("date")] {
            if !date.is_empty() && month.is_none_or(|m| date.starts_with(m)) {
                lines.push(format!("{date} {}", r.title))
            }
        }
        if !r.f("target_frequency").is_empty() {
            lines.push(format!("Target: {} {}", r.title, r.f("target_frequency")))
        }
        let repeated = a
            .iter()
            .rev()
            .filter(|(k, _)| {
                k.starts_with("schedule/") && k.as_str() < format!("schedule/{now}.md").as_str()
            })
            .take(7)
            .filter(|(_, text)| {
                text.lines()
                    .any(|l| !l.starts_with("[done]") && l.split_whitespace().any(|w| w == r.id))
            })
            .count();
        if repeated >= 2 && r.id.starts_with("T-") {
            lines.push(format!(
                "{} remains open after {repeated} planned days",
                r.title
            ))
        }
        if let Some(times) = samples.get_mut(&r.title.to_lowercase())
            && times.len() >= 3
        {
            times.sort_unstable();
            let n = times.len();
            let median = (times[(n - 1) / 2] as u64 + times[n / 2] as u64) / 2;
            lines.push(format!(
                "{}: consider {median} min ({n} observations)",
                r.title
            ))
        }
    }
    Ok(lines.join("\n"))
}

// Use lexical similarity as a reason to ask, never as permission to merge.
pub fn possible_match(a: &Files, title: &str) -> Option<String> {
    fn tokens(s: &str) -> std::collections::BTreeSet<String> {
        words(s)
            .into_iter()
            .filter(|s| {
                !matches!(
                    s.as_str(),
                    "a" | "an" | "please" | "before" | "new" | "get" | "on" | "at" | "and"
                )
            })
            .map(|s| match s.as_str() {
                "purchase" | "order" => "buy".into(),
                "replace" | "renewal" => "renew".into(),
                "telephone" | "phone" => "call".into(),
                "luggage" => "suitcase".into(),
                _ => s,
            })
            .collect()
    }
    let wanted = tokens(title);
    rows(a)
        .into_iter()
        .filter(|r| !matches!(r.f("status"), "done" | "dropped"))
        .find(|r| {
            let other = tokens(r.title);
            let overlap = wanted.intersection(&other).count();
            overlap > 0
                && (overlap == wanted.len().min(other.len())
                    || overlap * 3 >= wanted.len().max(other.len()) * 2)
        })
        .map(|r| r.id.to_owned())
}
