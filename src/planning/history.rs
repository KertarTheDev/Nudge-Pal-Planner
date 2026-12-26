//! Version the working week independently of user decisions and their undo stack.
use super::*;

const BRANCH: &str = "refs/heads/nudgepal-plans";
const FILE: &str = "nudgepal-v1.json";

#[derive(serde::Serialize, serde::Deserialize)]
struct Plan {
    first: NaiveDate,
    days: [String; 7],
    month: String,
    evidence: String,
    reason: String,
    source: String,
    saved: i64,
    strategy: Revision,
    projection: Revision,
    reviewed_at: Option<i64>,
    advice: Advice,
}

pub(super) fn head(repo: &Repo) -> Result<String> {
    let line = repo.git(&[
        "for-each-ref",
        "--format=%(refname) %(objectname) %(symref)",
        BRANCH,
    ])?;
    if line.is_empty() {
        return Ok(String::new());
    }
    let mut fields = line.split_whitespace();
    if fields.next() != Some(BRANCH) {
        return fail("Schedule branch conflict");
    }
    let oid = fields.next().ok_or("Missing schedule revision")?;
    if fields.next().is_some() {
        return fail("Schedule branch conflict");
    }
    Ok(oid.into())
}

fn load(repo: &Repo, id: &str) -> Result<Plan> {
    Ok(serde_json::from_str(
        &repo.git(&["show", &format!("{id}:{FILE}")])?,
    )?)
}
fn latest(repo: &Repo) -> Result<Option<Plan>> {
    let id = head(repo)?;
    if id.is_empty() {
        Ok(None)
    } else {
        Ok(Some(load(repo, &id)?))
    }
}
impl Plan {
    fn timeline(&self) -> rolling::Timeline {
        rolling::Timeline {
            first: self.first,
            days: self.days.to_vec(),
            summary: self.month.clone(),
            capacity: vec![],
            alerts: vec![],
            queues: vec![],
        }
    }
    fn stamp(&self, a: &Files) -> Result<String> {
        let tz = clock(a)?.timezone();
        let time = chrono::DateTime::from_timestamp(self.saved, 0)
            .ok_or("Invalid revision time")?
            .with_timezone(&tz);
        Ok(format!(
            "{} · {}",
            time.format("%d %b %Y %H:%M"),
            self.reason
        ))
    }
}
pub(super) fn recover(path: &Path) -> Option<Forecast> {
    let repo = Repo::open(path).ok()?;
    let prior = latest(&repo).ok()??;
    Some(recover_from_plan(&prior))
}
fn recover_from_plan(prior: &Plan) -> Forecast {
    // Always simulate from current records. Never serve historical text as live.
    Forecast {
        live: prior.timeline(),
        key: [0; 32],
        strategy: prior.strategy,
        projection: prior.projection,
        created: 0,
        reviewed_at: prior.reviewed_at,
        advice: prior.advice.clone(),
    }
}
fn blocks(day: &str) -> String {
    day.lines()
        .filter(|line| rolling::block(line).is_some())
        .collect::<Vec<_>>()
        .join("\n")
}
pub(super) fn write(
    repo: &Repo,
    a: &Files,
    f: &Forecast,
    evidence: &str,
    trigger: &str,
) -> Result<()> {
    let parent = head(repo)?;
    let previous = if parent.is_empty() {
        None
    } else {
        Some(load(repo, &parent)?)
    };
    let days = std::array::from_fn(|i| blocks(&f.live.days[i]));
    let mut month = outlook(a, f.live.first)?;
    for line in f
        .live
        .summary
        .lines()
        .filter(|v| v.starts_with("From "))
        .take(5)
    {
        month.push_str(line);
        month.push('\n');
    }
    let reason = match &previous {
        None => "First working plan",
        Some(old) if old.first != f.live.first => "New local day",
        Some(old) if old.days == days && old.month == month => return Ok(()),
        Some(old) if trigger == "Automatic" && old.projection == f.projection => return Ok(()),
        Some(_) if trigger == "Automatic" => "Planning inputs changed",
        _ => trigger,
    };
    let mut reason = reason.to_owned();
    if let Some(previous) = &previous
        && reason == "Planning inputs changed"
        && matches!(previous.source.len(), 40 | 64)
        && previous.source.bytes().all(|b| b.is_ascii_hexdigit())
    {
        let diff = repo
            .git(&[
                "diff",
                "--no-ext-diff",
                "--name-only",
                &previous.source,
                "HEAD",
                "--",
                "data",
                "schedule",
            ])
            .unwrap_or_default();
        let categories = [
            ("data/completed.md", "completion"),
            ("data/review-log.md", "daily review"),
            ("data/profile.md", "availability or profile"),
            ("data/tasks.md", "tasks"),
            ("data/calendar.md", "calendar"),
            ("data/recurring.md", "routines"),
            ("data/activity-log.md", "progress"),
            ("schedule/", "saved schedule"),
        ]
        .into_iter()
        .filter(|(file, _)| diff.lines().any(|l| l.starts_with(file)))
        .map(|(_, name)| name)
        .collect::<Vec<_>>();
        if !categories.is_empty() {
            reason = format!("Updated {}", categories.join(", "));
        }
    }
    repo.clean()?;
    if repo
        .git(&["worktree", "list", "--porcelain"])?
        .lines()
        .any(|l| l == format!("branch {BRANCH}"))
    {
        return fail("Schedule branch checked out");
    }
    let plan = Plan {
        first: f.live.first,
        days,
        month,
        evidence: evidence.into(),
        reason: reason.clone(),
        source: repo.git(&["rev-parse", "HEAD"])?,
        saved: now(),
        strategy: f.strategy,
        projection: f.projection,
        reviewed_at: f.reviewed_at,
        advice: f.advice.clone(),
    };
    let mut week = String::new();
    for (i, day) in plan.days.iter().enumerate() {
        week += &format!("# {}\n\n{day}\n\n", plan.first + Duration::days(i as i64));
    }
    let mut tree = String::new();
    for (name, content) in [
        ("week.md", week),
        ("month.md", plan.month.clone()),
        (FILE, serde_json::to_string(&plan)?),
    ] {
        let blob = repo.git_input(&["hash-object", "-w", "--stdin"], &content)?;
        tree += &format!("100644 blob {blob}\t{name}\n");
    }
    let root = repo.git_input(&["mktree"], &tree)?;
    let mut args = vec!["commit-tree", &root];
    if !parent.is_empty() {
        args.extend(["-p", &parent]);
    }
    let msg = format!("{} · {}\n\nWorkspace {}\n", plan.first, reason, plan.source);
    let id = repo.git_input(&args, &msg)?;
    repo.git(&["update-ref", "--no-deref", BRANCH, &id, &parent])?;
    Ok(())
}

pub(super) fn evidence(repo: &Repo, day: NaiveDate) -> Result<Option<String>> {
    let tip = head(repo)?;
    if tip.is_empty() {
        return Ok(None);
    }
    let pattern = format!("--grep=^{day} · ");
    let id = repo.git(&["log", "-1", "--format=%H", &pattern, &tip])?;
    if id.is_empty() {
        return Ok(None);
    }
    let plan = load(repo, &id)?;
    Ok((plan.first == day).then_some(plan.evidence))
}
// Only compare explicit same-day outcomes. An elapsed block is never evidence
// that the work happened, and a split task counts once across its sessions.
pub(super) fn feedback(path: &Path, a: &Files, today: NaiveDate) -> Result<String> {
    let Some(log) = a
        .get("data/completed.md")
        .filter(|s| s.contains("actual_min"))
    else {
        return Ok(String::new());
    };
    let repo = Repo::open(path)?;
    let mut days = std::collections::BTreeMap::new();
    let (mut planned, mut actual, mut samples) = (0usize, 0usize, 0usize);
    for entry in log.split("\n### ").skip(1) {
        let Some((date, rest)) = entry.split_once(" - ") else {
            continue;
        };
        let Ok(d) = date.parse::<NaiveDate>() else {
            continue;
        };
        let Some((id, _)) = rest.split_once(" - ") else {
            continue;
        };
        let Ok(minutes) = field(entry, "actual_min").parse::<usize>() else {
            continue;
        };
        if !(1..=7).contains(&(today - d).num_days()) || !(1..=525600).contains(&minutes) {
            continue;
        }
        let day = match days.entry(d) {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => {
                e.insert(evidence(&repo, d)?.unwrap_or_default())
            }
        };
        let total = day
            .lines()
            .filter_map(rolling::block)
            .filter(|(_, _, key)| *key == id)
            .map(|(s, e, _)| e.saturating_sub(s))
            .sum::<usize>();
        if total > 0 {
            planned += total;
            actual += minutes;
            samples += 1;
        }
    }
    if samples == 0 {
        return Ok(String::new());
    }
    Ok(format!(
        "Last 7 days, {samples} same-day completions with durations: {planned} scheduled minutes, {actual} actual. Use for capacity judgment only.\n"
    ))
}
pub(super) fn status(path: &Path) -> String {
    (|| -> Result<String> {
        let repo = Repo::open(path)?;
        repo.clean()?;
        let cache = if database(path).is_ok() {
            ""
        } else {
            " · SQLite unavailable"
        };
        Ok(if let Some(plan) = latest(&repo)? {
            format!("Git baseline · {}{cache}", plan.first)
        } else {
            "No Git baseline yet".into()
        })
    })()
    .unwrap_or_else(|_| "Git baseline unavailable · check workspace".into())
}
fn revision_at(repo: &Repo, selector: &str) -> Result<(String, String, Plan)> {
    let tip = head(repo)?;
    let (n, expected) = selector.split_once(':').unwrap_or((selector, ""));
    let n = n.parse::<usize>()?;
    if n == 0 || tip.is_empty() || (!expected.is_empty() && expected != tip) {
        return fail("Stale action");
    }
    let id = repo.git(&[
        "rev-list",
        "--first-parent",
        "-1",
        &format!("--skip={}", n - 1),
        &tip,
    ])?;
    if id.is_empty() {
        return fail("Stale action");
    }
    let plan = load(repo, &id)?;
    Ok((tip, id, plan))
}
type Page = (String, menu::Keys);
fn report(a: &Files, plan: &Plan, i: usize) -> String {
    let day = plan.first + Duration::days(i as i64);
    let completed = a.get("data/completed.md").map_or("", String::as_str);
    let reviews = a.get("data/review-log.md").map_or("", String::as_str);
    let mut out = format!("📅 {day} · planned and recorded\n");
    let history = activity::history(a);
    for line in plan.days[i].lines() {
        let Some((s, e, key)) = rolling::block(line) else {
            continue;
        };
        let mut status = String::new();
        if !key.starts_with("C-") {
            if let Some(entry) = completed.split("\n### ").find(|v| {
                v.lines()
                    .next()
                    .is_some_and(|h| h.contains(&format!(" - {key} - ")))
            }) {
                let date = entry.split_whitespace().next().unwrap_or("");
                status = format!(" · done {date}");
                if let Ok(n) = field(entry, "actual_min").parse::<usize>() {
                    status += &format!(" · {} planned / {n} actual min", e - s);
                }
            } else if let Some(answer) = reviews
                .lines()
                .find_map(|l| l.strip_prefix(&format!("- {day} {key} ")))
            {
                status = format!(" · {answer}");
            } else if let Some(item) = history.get(key).filter(|h| h.deferred > 0) {
                status = format!(" · {} postponements recorded", item.deferred)
            }
        }
        out += &format!("\n{line}{status}");
    }
    out
}
fn compare(old: &Plan, new: &Plan) -> String {
    let mut details = Vec::new();
    let shared = (7 - (old.first - new.first).num_days().abs()).max(0);
    for (left, right, sign) in [(old, new, "−"), (new, old, "+")] {
        for (i, text) in left.days.iter().enumerate() {
            let d = left.first + Duration::days(i as i64);
            let j = (d - right.first).num_days();
            if !(0..7).contains(&j) {
                continue;
            }
            for line in text
                .lines()
                .filter(|l| !right.days[j as usize].lines().any(|x| x == *l))
            {
                details.push(format!("{} {d} {line}", sign));
            }
        }
    }
    let n = details.len();
    details.truncate(16);
    format!(
        "Older → newer · {n} block differences over {shared} shared dates\nMonthly outlook {}\n{}",
        if old.month == new.month {
            "unchanged"
        } else {
            "changed"
        },
        details.join("\n")
    )
}
pub fn page(repo: &Repo, a: &Files, args: &str) -> Result<Page> {
    let mut args = args.split_whitespace();
    let selector = args.next().unwrap_or("1");
    let mut keys = vec![];
    let tip = head(repo)?;
    if tip.is_empty() {
        return Ok((
            "No saved baseline yet. Open Today to start.".into(),
            vec![vec![("Today".into(), "/today".into())]],
        ));
    }
    let (_, id, plan) = revision_at(repo, selector)?;
    let n = selector.split(':').next().unwrap().parse::<usize>()?;
    let tag = format!("{n}:{tip}");
    let mode = args.next().unwrap_or("summary");
    let mut body = format!(
        "🗂 Schedule history · revision {n} from latest\n{}\n",
        plan.stamp(a)?
    );
    let older = repo.git(&["log", "-1", "--format=%P", &id])?;
    match mode {
        "compare" if !older.is_empty() => {
            let prior = load(repo, &older)?;
            body += &format!(
                "Compared with {}\n{}",
                prior.stamp(a)?,
                compare(&prior, &plan)
            );
        }
        "month" => body += &plan.month,
        "day" => {
            let i = args.next().unwrap_or("1").parse::<usize>()?;
            if !(1..=7).contains(&i) {
                return fail("Stale action");
            }
            body += &report(a, &plan, i - 1);
            let mut nav = vec![];
            if i > 1 {
                nav.push(("Previous day".into(), format!("/plans {tag} day {}", i - 1)));
            }
            if i < 7 {
                nav.push(("Next day".into(), format!("/plans {tag} day {}", i + 1)));
            }
            keys.push(nav);
        }
        "summary" => {
            for (i, day) in plan.days.iter().enumerate() {
                let date = plan.first + Duration::days(i as i64);
                body += &format!(
                    "\n{} · {} blocks",
                    date.format("%a %d %b"),
                    day.lines().count()
                );
            }
            let mut nav = vec![];
            if !older.is_empty() {
                nav.push(("⬅️ Older".into(), format!("/plans {}:{tip}", n + 1)))
            }
            if n > 1 {
                nav.push(("Newer ➡️".into(), format!("/plans {}:{tip}", n - 1)))
            }
            if !nav.is_empty() {
                keys.push(nav)
            }
            keys.push(vec![
                ("📋 Plan & actuals".into(), format!("/plans {tag} day 1")),
                ("Month".into(), format!("/plans {tag} month")),
            ]);
            if !older.is_empty() {
                keys.push(vec![(
                    "🔍 Compare revisions".into(),
                    format!("/plans {tag} compare"),
                )]);
            }
            if n > 1 && plan.first + Duration::days(7) > clock(a)?.date_naive() {
                keys.push(vec![(
                    "↩️ Restore schedule".into(),
                    menu::guard(a, &format!("/restore-plan {tag}")),
                )]);
            }
        }
        _ => return fail("Stale action"),
    }
    if mode != "summary" {
        keys.push(vec![("🗂 Revision".into(), format!("/plans {tag}"))])
    }
    keys.push(vec![("Menu".into(), "/menu".into())]);
    Ok((body, keys))
}

pub fn restore(repo: &Repo, a: &Files, selector: &str, confirm: bool) -> Result<(String, String)> {
    let (selector, expected) = selector.split_once('/').unwrap_or((selector, ""));
    let (tip, _, old) = revision_at(repo, selector)?;
    let day = clock(a)?.date_naive();
    if old.first > day || old.first + Duration::days(7) <= day {
        return fail("Stale action");
    }
    let mut advice = seed(
        Some(recover_from_plan(&old)),
        a,
        old.strategy == strategy(a) && old.first == day,
    );
    advice.anchors = old.timeline().slots();
    let live = rolling::Timeline::build(a, &advice)?;
    let current = latest(repo)?.ok_or("Stale action")?;
    let preview = changes(&current.timeline(), &live, a);
    let overlaps = old
        .days
        .iter()
        .enumerate()
        .filter(|(i, _)| old.first + Duration::days(*i as i64) >= day)
        .flat_map(|(i, text)| {
            let date = old.first + Duration::days(i as i64);
            text.lines()
                .filter_map(rolling::block)
                .filter(|(_, _, key)| !key.starts_with("C-"))
                .map(move |block| (date, block))
        })
        .collect::<Vec<_>>();
    let kept = overlaps
        .iter()
        .filter(|(date, slot)| {
            live.days[(*date - day).num_days() as usize]
                .lines()
                .filter_map(rolling::block)
                .any(|b| b == *slot)
        })
        .count();
    let preview = format!(
        "{kept} of {} original task and routine slots match exactly on overlapping dates.\n{preview}",
        overlaps.len()
    );
    let f = Forecast {
        key: revision(a),
        projection: projection(a),
        strategy: strategy(a),
        created: now(),
        reviewed_at: None,
        live,
        advice,
    };
    use sha2::{Digest, Sha256};
    let fingerprint = Sha256::digest(
        f.live.days[..7]
            .iter()
            .map(|d| blocks(d))
            .collect::<Vec<_>>()
            .join("|")
            .as_bytes(),
    )
    .iter()
    .map(|b| format!("{b:02x}"))
    .collect::<String>();
    let tag = format!(
        "{}:{tip}/{day}-{fingerprint}",
        selector.split(':').next().unwrap()
    );
    if confirm {
        if format!("{day}-{fingerprint}") != expected {
            return fail("Stale action");
        }
        persist_locked(repo, a, &f, "Restored schedule")?;
        cache_plan(index(&repo.path, a)?, f);
        return Ok((format!("Restored feasible placements.\n{preview}"), tag));
    }
    Ok((
        format!(
            "Reuse feasible slots from {}? Current commitments, availability and completions stay in force.\n{preview}/confirm or /cancel",
            old.stamp(a)?
        ),
        tag,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (tempfile::TempDir, Files, String) {
        let t = tempfile::tempdir().unwrap();
        let repo = Repo::open(t.path()).unwrap();
        let before = repo.read().unwrap();
        let mut a = before.clone();
        let day = clock(&a).unwrap().date_naive().succ_opt().unwrap();
        command(
            &mut a,
            &format!("/add T Prepare display | earliest_start={day} | estimate_min=30"),
        )
        .unwrap();
        let id = rows(&a)[0].id.to_string();
        repo.save(&before, &a, "Fixture").unwrap();
        (t, a, id)
    }
    fn count(path: &Path) -> String {
        Repo::open(path)
            .unwrap()
            .git(&["rev-list", "--count", BRANCH])
            .unwrap()
    }
    fn shift(path: &Path, a: &Files, id: &str) {
        let mut f = current(path, a).unwrap();
        f.advice
            .apply(
                a,
                f.live.first,
                &json!({"focus":[id],"adjust":[{"id":id,"hours":"16:00-18:00"}]}).to_string(),
            )
            .unwrap();
        f.live = rolling::Timeline::build(a, &f.advice).unwrap();
        f.reviewed_at = Some(now());
        remember(index(path, a).unwrap(), a, f, "Requested review");
    }
    #[test]
    fn git_baseline_survives_cache_loss_without_changing_decision_history() {
        let (tmp, a, id) = fixture();
        let p = tmp.path();
        let original = current(p, &a).unwrap();
        assert_eq!(count(p), "1");
        shift(p, &a, &id);
        let later = current(p, &a).unwrap();
        assert_ne!(original.live.days[1], later.live.days[1]);
        shift(p, &a, &id);
        let mut draft = a.clone();
        command(
            &mut draft,
            &format!("/edit {id} available_windows 10:00-11:00"),
        )
        .unwrap();
        current(p, &draft).unwrap();
        assert_eq!(count(p), "2");
        let db = database(p).unwrap();
        let file = PathBuf::from(db.path().unwrap());
        drop(db);
        fs::remove_file(file).unwrap();
        CACHE.lock().unwrap().remove(&index(p, &a).unwrap());
        let recovered = current(p, &a).unwrap();
        assert_eq!(&recovered.live.days[..7], &later.live.days[..7]);
        assert_eq!(count(p), "2");
        let repo = Repo::open(p).unwrap();
        repo.clean().unwrap();
        assert_eq!(repo.git(&["rev-list", "--count", "HEAD"]).unwrap(), "2");
        assert!(
            repo.git(&["show", "nudgepal-plans:week.md"])
                .unwrap()
                .contains("Prepare display")
        );
        assert!(page(&repo, &a, "1 compare").unwrap().0.contains("16:00"));
        assert!(page(&repo, &a, "1 month").unwrap().0.contains("30-day"));
    }
    #[test]
    fn restore_is_confirmed_scoped_and_revalidated() {
        let (tmp, a, id) = fixture();
        let p = tmp.path();
        let first = current(p, &a).unwrap();
        shift(p, &a, &id);
        let mut s = Session::default();
        let (_, keys) = menu::route(&mut s, p, "/plans 2", "", || Ok(true)).unwrap();
        let action = keys
            .into_iter()
            .flatten()
            .find(|(name, _)| name.contains("Restore"))
            .unwrap()
            .1;
        let (proposal, buttons) = menu::route(&mut s, p, &action, "", || Ok(true)).unwrap();
        assert!(
            proposal.contains("/confirm")
                && buttons.iter().flatten().any(|(_, cmd)| cmd == "/confirm")
        );
        s.run(p, "/cancel", "").unwrap();
        assert_eq!(count(p), "2");
        s.run(p, "/restore-plan 2", "").unwrap();
        s.run(p, "/confirm", "").unwrap();
        assert_eq!(count(p), "3");
        assert_eq!(current(p, &a).unwrap().live.days[1], first.live.days[1]);
        assert!(menu::route(&mut s, p, &action, "", || Ok(true)).is_err());
        let repo = Repo::open(p).unwrap();
        let mut changed = a.clone();
        command(
            &mut changed,
            &format!("/edit {id} available_windows 11:00-11:30"),
        )
        .unwrap();
        repo.save(&a, &changed, "Narrow hours").unwrap();
        drop(repo);
        current(p, &changed).unwrap();
        s.run(p, "/restore-plan 3", "").unwrap();
        s.run(p, "/confirm", "").unwrap();
        assert!(current(p, &changed).unwrap().live.days[1].contains("11:00-11:30"));
        s.run(p, &format!("/done {id} 45"), "").unwrap();
        let latest = Repo::open(p).unwrap().read().unwrap();
        assert!(!current(p, &latest).unwrap().live.days[1].contains(&id));
        assert!(
            s.run(p, "/plans 2 day 2", "")
                .unwrap()
                .contains("45 actual min")
        );
        s.run(p, "/restore-plan 2", "").unwrap();
        s.run(p, "/confirm", "").unwrap();
        assert!(!current(p, &latest).unwrap().live.days[1].contains(&id));
        assert!(s.run(p, "/undo", "").unwrap().contains("Revert"));
        s.run(p, "/confirm", "").unwrap();
        assert_eq!(Repo::open(p).unwrap().read().unwrap(), changed);
    }

    #[test]
    fn rollover_recovers_review_evidence_and_only_learns_from_confirmed_minutes() {
        let (tmp, a, id) = fixture();
        let p = tmp.path();
        let mut f = current(p, &a).unwrap();
        let today = f.live.first;
        let day = today.pred_opt().unwrap();
        f.live.first = day;
        let line = format!("13:00-13:30 {id} Prepare display");
        let repo = Repo::open(p).unwrap();
        write(&repo, &a, &f, &line, "Automatic").unwrap();
        drop(repo);
        assert!(feedback(p, &a, today).unwrap().is_empty());
        let mut session = Session::default();
        session
            .run(p, &format!("/answer {day} {id} missed"), "")
            .unwrap();
        let reviewed = Repo::open(p).unwrap().read().unwrap();
        assert!(reviewed["data/review-log.md"].contains("missed"));
        assert_eq!(snapshot(p, day).unwrap(), line);
        let mut log = a.clone();
        done(&mut log, &format!("{id} 42"), day).unwrap();
        assert!(
            feedback(p, &log, today)
                .unwrap()
                .contains("30 scheduled minutes, 42 actual")
        );
        let repo = Repo::open(p).unwrap();
        assert_eq!(latest(&repo).unwrap().unwrap().first, today);
    }
    #[test]
    fn unrelated_branch_and_dirty_files_are_never_overwritten() {
        let (tmp, a, _) = fixture();
        let p = tmp.path();
        let repo = Repo::open(p).unwrap();
        let orig = repo.git(&["rev-parse", "HEAD"]).unwrap();
        fs::write(p.join("untracked"), "Manual work").unwrap();
        drop(repo);
        current(p, &a).unwrap();
        let repo = Repo::open(p).unwrap();
        assert!(head(&repo).unwrap().is_empty());
        assert_eq!(
            fs::read_to_string(p.join("untracked")).unwrap(),
            "Manual work"
        );
        fs::remove_file(p.join("untracked")).unwrap();
        repo.git(&["branch", "nudgepal-plans"]).unwrap();
        drop(repo);
        current(p, &a).unwrap();
        let repo = Repo::open(p).unwrap();
        assert_eq!(head(&repo).unwrap(), orig);
    }
}
