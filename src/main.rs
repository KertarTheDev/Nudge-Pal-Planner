use chrono::NaiveDate;
use ruste::{Result, fail};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::IsTerminal,
    path::{Path, PathBuf},
};
mod activity;
mod agent;
mod calendar;
mod constraints;
mod domain;
mod intent;
mod journey;
mod menu;
mod planning;
mod rolling;
mod schedule;
mod store;
mod telegram;
use domain::*;
use store::*;
const COMMANDS: [(&str, &str); 15] = [
    (
        "add",
        "TYPE title | field=value | field=value. T task, P external event, C calendar, G goal, PRJ project, A activity, R recurring, I inbox, S someday, M preference, F feedback. Fields priority P0-P3, due, work_date, date YYYY-MM-DD, start/end HH:MM, repeats, cadence, next_due, target_frequency, estimate_min, project, depends_on, next_action_id, energy, context, checklist separated by semicolons, remind YYYY-MM-DD HH:MM",
    ),
    (
        "edit",
        "ID field value. Use check for a checklist entry, remaining_min for progress, status blocked or dropped only on request",
    ),
    (
        "profile",
        "Key=value e.g. Timezone=Europe/London, Typical wake time=08:00",
    ),
    (
        "done",
        "ID or ID@YYYY-MM-DD-01 followed optionally by actual minutes",
    ),
    (
        "history",
        "Search schedule, memory and completion history by literal date, ID or keyword",
    ),
    ("find", "Search related records by keywords or ID"),
    ("list", "List records by optional status"),
    (
        "preview",
        "Preview schedule for today, tomorrow, week or YYYY-MM-DD [days]",
    ),
    (
        "plan",
        "Stage schedule for today, tomorrow, week or YYYY-MM-DD [days]",
    ),
    ("now", "Recommend by minutes [energy] [context]"),
    (
        "month",
        "Strategic overview for YYYY-MM without exact times",
    ),
    ("review", "Review blockers and goals"),
    ("today", "Show today in the live plan"),
    ("snooze", "ID minutes. Set a reminder from now."),
    ("inbox", "Capture rough text"),
];
fn command(a: &mut Files, input: &str) -> Result<String> {
    if input.contains(['\n', '\r']) {
        return fail("One operation per line");
    }
    let (cmd, arg) = input.split_once(' ').unwrap_or((input, ""));
    let date = || clock(a).map(|now| now.date_naive());
    match cmd {
        "/help" => Ok(COMMANDS.map(|(n, h)| format!("/{n} {h}")).join("\n")
            + "\n/track start, pause, resume or extend followed by ID\n/hour (next hour) /adjust busy|low|high MINUTES, place MINUTES CONTEXT, defer MINUTES ID or clear\n/plans [revision] [day N|month|compare] (1 is newest) /restore-plan N\n/reconsider (review current plan) /rebuild (reallocate flexible work)\n/horizon (rolling week) /outlook (30 days)\n/constraints (offline profile blocks) /constraints review (model-assisted)\n/lock or /unlock YYYY-MM-DD HH:MM\n/travel EVENT YYYY-MM-DD HH:MM actual_minutes\n/depart EVENT YYYY-MM-DD HH:MM or clear\n/undo /confirm /cancel /exit"),
        "/travel" => journey::log(a, arg),
        "/depart" => journey::depart(a, arg),
        "/lock" | "/unlock" => schedule::lock(a, arg, cmd == "/lock"),
        "/add" => add(a, arg, date()?),
        "/inbox" => add(a, &format!("I {arg}"), date()?),
        "/history" if !arg.is_empty() => Ok(a
            .iter()
            .filter(|(k, _)| !k.starts_with("data/") || k.ends_with("completed.md"))
            .flat_map(|(_, v)| {
                v.lines()
                    .filter(|l| l.to_lowercase().contains(&arg.to_lowercase()))
            })
            .take(80)
            .collect::<Vec<_>>()
            .join("\n")),
        "/find" => search(a, arg),
        "/constraints" if arg.is_empty() => Ok(constraints::Constraints::read(
            a.get("data/profile.md").map_or("", String::as_str),
        )
        .report()),
        "/adjust" => rolling::adjust(a, arg),
        "/profile" => {
            let (k, v) = arg.split_once('=').ok_or("Expected key=value")?;
            if k.eq_ignore_ascii_case("Adjustment") {
                return rolling::adjust(a, v);
            }
            if (k.eq_ignore_ascii_case("busy") || (k.starts_with("Reserved ") && v != "none"))
                && !v.trim().is_empty()
                && !v
                    .split(',')
                    .all(|s| constraints::availability_window(s).is_some())
            {
                return fail("Use Busy=Tue/Thu 17:00-18:00, weekends 12:00-13:00");
            }
            if k.eq_ignore_ascii_case("timezone") {
                timezone(v)?;
            }
            let p = a.entry("data/profile.md".into()).or_default();
            *p = set(p, k, v);
            Ok(format!("Updated {k}"))
        }
        "/edit" => {
            let mut args = arg.splitn(3, ' ');
            let id = args.next().unwrap();
            let k = args.next().ok_or("Missing field")?;
            let v = args.next().ok_or("Missing value")?;
            if k.eq_ignore_ascii_case("status") && !matches!(v, "active" | "blocked" | "dropped") {
                return fail("Use /done for completion");
            }
            edit(a, id, k, v)?;
            if k.eq_ignore_ascii_case("status")
                && v != "active"
                && let Some(key) = activity::running(a).filter(|s| activity::base(s) == id)
            {
                activity::log(a, &key, "pause");
            }
            Ok(format!("Updated {id}"))
        }
        "/answer" => intent::answer(a, arg),
        "/track" => activity::track(a, arg),
        "/done" => activity::finish(a, arg, date()?),
        "/review" => review(a, None),
        "/month" if arg.is_empty() => review(a, Some(&date()?.format("%Y-%m").to_string())),
        "/month" => review(a, Some(arg)),
        "/list" => {
            let items = rows(a)
                .into_iter()
                .filter(|r| arg.is_empty() || r.f("status") == arg)
                .map(|r| format!("{} {} {} {}", r.id, r.f("status"), r.title, r.f("due")))
                .collect::<Vec<_>>();
            Ok(if items.is_empty() {
                "No matching items".into()
            } else {
                items.join("\n")
            })
        }
        "/snooze" => {
            let (id, n) = arg.split_once(' ').ok_or("Use /snooze ID minutes")?;
            let mins = n.parse::<u16>()?;
            if mins == 0 {
                return fail("Choose a positive delay");
            }
            let time = (clock(a)? + chrono::Duration::minutes(mins.into()))
                .format("%Y-%m-%d %H:%M")
                .to_string();
            edit(a, id, "remind", &time)?;
            Ok(format!("Reminder {id} at {time}"))
        }
        "/now" => schedule::recommend(a, arg),
        "/today" => Ok(a
            .get(&format!("schedule/{}.md", date()?))
            .cloned()
            .unwrap_or("No saved plan. Use /plan today".into())),
        "/preview" | "/plan" => schedule::plan(a, arg, cmd == "/plan"),
        _ => fail("Unknown command. Use /help"),
    }
}
#[derive(Default)]
struct Session {
    prompt: Option<(String, i64, Option<[u8; 32]>)>,
    guard: Option<[u8; 32]>,
    history: String,
    proposal_id: Option<i64>,
    pending: Option<(Files, Files, String)>,
}
impl Session {
    fn run(&mut self, path: &Path, input: &str, receipt: &str) -> Result<String> {
        self.run_checked(path, input, receipt, || Ok(true))
    }
    fn run_checked(
        &mut self,
        path: &Path,
        input: &str,
        receipt: &str,
        authorized: impl Fn() -> Result<bool>,
    ) -> Result<String> {
        let guard = self.guard.take();
        let repo = Repo::open(path)?;
        let before = repo.read()?;
        if guard.is_some_and(|key| key != planning::revision(&before)) {
            return fail("Stale action");
        }
        if !receipt.is_empty()
            && !repo
                .git(&[
                    "log",
                    "-1",
                    "--format=%H",
                    "--fixed-strings",
                    "--grep",
                    receipt,
                ])?
                .is_empty()
        {
            return Ok("Already recorded".into());
        }
        let msg = format!("Planner decision {receipt}").trim().to_owned();
        if input == "/cancel" {
            self.history.push_str("\nProposal cancelled.");
            self.pending = None;
            return Ok("Cancelled".into());
        }
        if input == "/confirm" {
            let (old, new, action) = self.pending.take().ok_or("No pending decision")?;
            if old != before {
                return fail("Workspace changed. Request again");
            }
            if !authorized()? {
                return fail("Approval changed");
            }
            if let Some(selector) = action.strip_prefix("restore:") {
                return Ok(planning::history::restore(&repo, &before, selector, true)?.0);
            }
            if let Some(head) = action.strip_prefix("undo:") {
                repo.clean()?;
                if repo.git(&["rev-parse", "HEAD"])? != head {
                    return fail("Stale undo");
                }
                repo.git(&["revert", "--no-edit", "HEAD"])?;
                let reverted = repo.read()?;
                drop(repo);
                planning::after_commit(path, &reverted);
                return Ok("Reverted".into());
            }
            repo.save(&old, &new, &msg)?;
            drop(repo);
            planning::after_commit(path, &new);
            if field(
                new.get("data/profile.md").map_or("", String::as_str),
                "Temporary adjustments",
            ) != field(
                old.get("data/profile.md").map_or("", String::as_str),
                "Temporary adjustments",
            ) {
                self.history.push_str("\nTemporary change saved.");
                return Ok(format!(
                    "Saved\n{}",
                    planning::today(path, &new)
                        .unwrap_or_else(|_| "Schedule requires review".into())
                ));
            }
            self.history.push_str("\nDecision confirmed and saved.");
            return Ok("Saved".into());
        }
        if input.split_whitespace().next() == Some("/plans") {
            return Ok(planning::history::page(
                &repo,
                &before,
                input.trim_start_matches("/plans"),
            )?
            .0);
        }
        if let Some(selector) = input.strip_prefix("/restore-plan ") {
            if self.pending.is_some() {
                return fail("Confirm or cancel the pending decision first");
            }
            let (preview, tag) = planning::history::restore(&repo, &before, selector, false)?;
            self.pending = Some((before.clone(), before, format!("restore:{tag}")));
            return Ok(preview);
        }
        if input == "/undo" && self.pending.is_some() {
            return fail("Cancel the pending change before undo");
        }
        if input == "/undo" {
            let head = repo.git(&["rev-parse", "HEAD"])?;
            repo.git(&["rev-parse", "HEAD^"])?;
            self.pending = Some((before.clone(), before, format!("undo:{head}")));
            return Ok(format!("Revert {}? /confirm or /cancel", &head[..10]));
        }
        if let Some(raw) = input.strip_prefix("/answer ") {
            let mut words = raw.split_whitespace();
            if !intent::outstanding_with(path, &before, Some(&repo))?
                .iter()
                .any(|(day, id)| raw.starts_with(&format!("{day} {id} ")))
                || words.nth(2).is_none()
            {
                return fail("Expired review");
            }
        }
        let mut a = before.clone();
        if !receipt.is_empty() && input.starts_with("/history") {
            return fail("Use the local terminal for source history");
        }

        let remote = !receipt.is_empty();
        let view = if remote && planning::automatic() {
            planning::local_view
        } else {
            planning::serve
        };
        let mut repo = Some(repo);
        let (reply, actions) = if let Some(fields) = input.strip_prefix("/propose-add ") {
            let msg = command(&mut a, &format!("/add {fields}"))?;
            let mut actions = vec![format!("Create {fields}")];
            if let Some(title) = fields
                .split_once(' ')
                .map(|(_, v)| v.split('|').next().unwrap().trim())
                && let Some(id) = possible_match(&before, title)
            {
                actions.push(format!(
                    "Possible duplicate of {id}. Confirm only for a separate item."
                ))
            }
            (msg, actions)
        } else if let Some(change) = input.strip_prefix("/propose-calendar ") {
            let mut parts = change.splitn(3, ' ');
            let id = parts.next().unwrap_or("");
            let field = parts.next().unwrap_or("");
            let value = parts.next().unwrap_or("");
            let title = rows(&a)
                .into_iter()
                .find(|r| {
                    r.id == id
                        && r.active()
                        && r.id.starts_with("C-")
                        && matches!(field, "allocation" | "occurrence")
                })
                .ok_or("Select calendar item")?
                .title
                .to_string();
            let msg = command(&mut a, &format!("/edit {change}"))?;
            (msg, vec![format!("{title} ({id}): {field} {value}")])
        } else if let Some(id) = input.strip_prefix("/propose-done ") {
            let msg = command(&mut a, &format!("/done {id}"))?;
            (msg.clone(), vec![format!("Complete {id}?")])
        } else if let Some(id) = input.strip_prefix("/promote ") {
            let title = rows(&a)
                .into_iter()
                .find(|r| r.id == id && matches!(r.id.split('-').next(), Some("I" | "S")))
                .ok_or("Unknown note")?
                .title
                .to_owned();
            if title.contains('|') {
                return fail("Choose a plain title");
            }
            let msg = command(&mut a, &format!("/add T {title}"))?;
            if msg.starts_with("Added") {
                edit(&mut a, id, "status", "dropped")?;
            }
            (msg, vec![format!("Create task {title} and archive {id}")])
        } else if input.starts_with("/adjust ") {
            let old = planning::today(path, &before).unwrap_or_default();
            let change = command(&mut a, input)?;
            drop(repo.take());
            let next = view(path, &mut a, "/today")?;
            let moved = planning::moved(path, &old, &a);
            (format!("{change}\n{moved}\n{next}"), vec![])
        } else if matches!(input, "/reconsider" | "/rebuild") {
            if !authorized()? {
                return fail("Approval changed");
            }
            drop(repo.take());
            (planning::serve(path, &mut a, input)?, vec![])
        } else if planning::is_request(input) {
            drop(repo.take());
            (view(path, &mut a, input)?, vec![])
        } else if input.starts_with('/')
            && input != "/constraints review"
            && (input != "/approve-model" || remote)
        {
            (
                if remote && matches!(input.split_whitespace().next(), Some("/find")) {
                    let q = input.get(6..).unwrap_or("").trim().to_lowercase();
                    if q.is_empty() {
                        return fail("Specify a search term");
                    }
                    rows(&a)
                        .into_iter()
                        .filter(|r| r.raw.to_lowercase().contains(&q))
                        .map(|r| format!("{} {} {}", r.id, r.title, r.f("status")))
                        .collect::<Vec<_>>()
                        .join("\n")
                } else {
                    command(&mut a, input)?
                },
                vec![],
            )
        } else {
            drop(repo.take());
            match agent::ask(path, &mut a, input, &self.history, remote) {
                Ok(x) => x,
                Err(error) => {
                    if let Some(message) = agent::user_error(error.as_ref()) {
                        return fail(message);
                    } else {
                        return Err(error);
                    }
                }
            }
        };
        if a != before && self.pending.is_some() {
            return fail("Confirm or cancel the pending decision first");
        }
        let reply = if reply.is_empty() && actions.is_empty() {
            "No matching results.".into()
        } else {
            reply
        };
        let mut proposed = actions.join("\n");
        if input == "/constraints review" && !actions.is_empty() && !reply.is_empty() {
            let question = if remote {
                telegram::final_answer(&a, input, &reply)
            } else {
                reply.clone()
            };
            proposed += &format!("\nAfter confirming or cancelling: {question}");
        }
        let mut routine = false;
        if actions.len() == 1
            && let Some(r) = rows(&a).into_iter().find(|r| {
                r.id.starts_with("T-") && actions[0].starts_with(&format!("Added {} ", r.id))
            })
        {
            let request = input.trim_end_matches('.').to_lowercase();
            let request = request.strip_prefix("please ").unwrap_or(&request);
            let title = r.title.to_lowercase();
            routine = ["add task ", "add a task to ", "add a task ", "add task: "]
                .iter()
                .any(|prefix| request.strip_prefix(prefix) == Some(&title))
                && actions[0]
                    .split('|')
                    .skip(1)
                    .all(|s| s.trim() == "priority=P2")
                && !["maybe ", "if ", "consider ", "do not ", "don't "]
                    .iter()
                    .any(|s| title.starts_with(s))
                && !title.contains(['?', '\n'])
                && !title.contains(" or ");
            if let Some(id) = possible_match(&before, r.title) {
                routine = false;
                proposed +=
                    &format!("\nPossible duplicate of {id}. Confirm only for a separate task.");
            }
        }
        let reply =
            if a != before && ((!actions.is_empty() && !routine) || input.ends_with(" dropped")) {
                self.pending = Some((before, a, "save".into()));
                format!(
                    "Proposed changes:\n{}\n/confirm or /cancel",
                    if actions.is_empty() {
                        input.into()
                    } else {
                        proposed
                    }
                )
            } else {
                if a != before {
                    let repo = match repo {
                        Some(r) => r,
                        None => Repo::open(path)?,
                    };
                    if !authorized()? {
                        return fail("Approval changed");
                    }
                    repo.save(&before, &a, &msg)?;
                    drop(repo);
                    planning::after_commit(path, &a);
                }
                if routine {
                    format!("Saved. {proposed}\nUse /undo to revert.")
                } else if remote && (!input.starts_with('/') || input == "/constraints review") {
                    telegram::final_answer(&a, input, &reply)
                } else {
                    reply
                }
            };
        self.history += &format!("\n{input}\n{reply}");
        if self.history.chars().count() > 12000 {
            self.history = self
                .history
                .chars()
                .rev()
                .take(10000)
                .collect::<String>()
                .chars()
                .rev()
                .collect()
        }
        Ok(reply)
    }
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("telegram" | "accounts") => telegram::run(&args),
        Some("open" | "init") => {
            let mut path = PathBuf::from(args.get(2).ok_or("Specify a private directory")?);
            if path.join("private/.git").exists() {
                path.push("private")
            }
            drop(Repo::open(&path)?);
            let mut s = Session::default();
            if args.len() > 3 {
                let reply = s.run(&path, &args[3..].join(" "), "")?;
                if s.pending.is_none() {
                    println!("{reply}");
                    return Ok(());
                }
                if !std::io::stdin().is_terminal() {
                    println!("{}", reply.trim_end_matches("/confirm or /cancel"));
                    return fail("Proposal discarded. Run interactively to confirm changes.");
                }
                println!("{reply}");
            }
            println!(
                "NudgePal · /help for commands · /exit to quit\nSet /profile Timezone=Area/City (default UTC)."
            );
            loop {
                let mut l = String::new();
                if std::io::stdin().read_line(&mut l)? == 0 {
                    break;
                }
                let l = l.trim();
                if l == "/exit" {
                    break;
                }
                match s.run(&path, l.trim(), "") {
                    Ok(r) => println!("{r}"),
                    Err(e) => eprintln!("{e}"),
                }
            }
            Ok(())
        }
        _ => {
            println!(
                "nudgepal init|open DIRECTORY [REQUEST]\nnudgepal accounts approve|revoke ID\nnudgepal telegram start"
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests;
