use super::*;
fn sample() -> (tempfile::TempDir, Files) {
    let tmp = tempfile::tempdir().unwrap();
    let repo = Repo::open(tmp.path()).unwrap();
    (tmp, repo.read().unwrap())
}
fn go(a: &mut Files, cmd: &str) -> String {
    command(a, cmd).unwrap()
}
#[test]
fn private_git_and_replay() {
    let (t, _) = sample();
    let mut s = Session::default();
    s.run(t.path(), "/add T Write report", "[tg:7:100]")
        .unwrap();
    s.run(t.path(), "/add T Replay", "[tg:7:100]").unwrap();
    s.run(t.path(), "/list", "").unwrap();
    let r = Repo::open(t.path()).unwrap();
    assert_eq!(r.git(&["rev-list", "--count", "HEAD"]).unwrap(), "2");
    assert_eq!(rows(&r.read().unwrap()).len(), 1);
    r.git(&["config", "remote.test.url", "invalid"]).unwrap();
    assert!(r.read().is_err());
}
#[test]
fn preserve_legacy() {
    let (_, mut a) = sample();
    a.insert(
        "data/tasks.md".into(),
        include_str!("../package/templates/data/tasks.md").to_string()
            + "\n### T-20000101-001 - Legacy\n- status: active\n- mystery: preserve\n",
    );
    assert_eq!(rows(&a).len(), 1);
    go(&mut a, "/edit T-20000101-001 priority P1");
    assert_eq!(rows(&a)[0].f("mystery"), "preserve");
}
#[test]
fn duplicates_and_search() {
    let (_, mut a) = sample();
    go(&mut a, "/add T Write notes");
    assert!(go(&mut a, "/add T write notes").contains("Existing"));
    assert!(go(&mut a, "/find writing notes").contains("Write notes"));
    assert!(command(&mut a, "/add T Write\n### injection").is_err());
}
#[test]
fn checklist() {
    let (_, mut a) = sample();
    go(&mut a, "/add T Pack | checklist=charger;ticket");
    let id = rows(&a)[0].id.to_owned();
    go(&mut a, &format!("/edit {id} check charger"));
    assert!(command(&mut a, &format!("/done {id}")).is_err());
    go(&mut a, &format!("/edit {id} check ticket"));
    go(&mut a, &format!("/done {id} 40"));
    assert!(a["data/completed.md"].contains("actual_min: 40"))
}
#[test]
fn project_rhythm() {
    let (_, mut a) = sample();
    go(&mut a, "/add PRJ Display");
    let p = rows(&a)[0].id.to_owned();
    go(
        &mut a,
        &format!("/add T Sketch | project={p} | estimate_min=90"),
    );
    let t = rows(&a).last().unwrap().id.to_owned();
    go(&mut a, &format!("/edit {p} next_action_id {t}"));
    go(
        &mut a,
        &format!("/add R Focus | project={p} | target_frequency=2/week | estimate_min=45"),
    );
    let plan = go(&mut a, "/plan week");
    assert_eq!(plan.matches("Sketch").count(), 2);
    assert_eq!(go(&mut a, "/plan week"), plan);
}
#[test]
fn dependencies_and_overload() {
    let (_, mut a) = sample();
    go(&mut a, "/add T Charger | estimate_min=30");
    let id = rows(&a)[0].id.to_owned();
    go(
        &mut a,
        &format!("/add T Pack | priority=P0 | depends_on={id}"),
    );
    go(
        &mut a,
        "/add C Work | repeats=daily | start=10:00 | end=21:00",
    );
    let original = a.clone();
    let text = go(&mut a, "/preview tomorrow");
    assert!(text.contains("P0 overflow"));
    assert_eq!(original, a);
}
#[test]
fn skip_is_not_completion() {
    let (_, mut a) = sample();
    let d = clock(&a).unwrap().date_naive();
    go(
        &mut a,
        &format!("/add R Plants | cadence=daily | last_done={d} | skip_policy=previous 2 days"),
    );
    let plan = go(&mut a, "/plan tomorrow");
    assert!(plan.contains("Skipped"));
    assert_eq!(rows(&a)[0].f("last_done"), d.to_string());
    assert!(!a["data/completed.md"].contains("Plants"));
}
#[test]
fn completion_is_one_occurrence() {
    let (_, mut a) = sample();
    go(&mut a, "/add R Plants | cadence=every 14 days");
    let id = rows(&a)[0].id.to_owned();
    let cmd = format!("/done {id}@2020-01-01-01");
    go(&mut a, &cmd);
    assert!(command(&mut a, &cmd).is_err());
    assert!(rows(&a)[0].active());
    assert_eq!(rows(&a)[0].f("next_due"), "2020-01-15");
}
#[test]
fn recommendation() {
    let (_, mut a) = sample();
    go(&mut a, "/add T Stretch | energy=low | estimate_min=7");
    let initial = a.clone();
    assert!(go(&mut a, "/now 8 low").contains("Stretch"));
    assert_eq!(initial, a)
}
#[test]
fn local_dates() {
    let (_, mut a) = sample();
    go(&mut a, "/profile Timezone=Pacific/Auckland");
    let d = clock(&a).unwrap().date_naive() + chrono::Duration::days(1);
    assert!(go(&mut a, "/plan tomorrow").contains(&d.to_string()));
    assert!(command(&mut a, "/profile Timezone=unknown").is_err())
}
#[test]
fn manual_edits() {
    let (t, _) = sample();
    fs::write(t.path().join("data/tasks.md"), "## Records\n").unwrap();
    assert!(
        Session::default()
            .run(t.path(), "/add T Example", "")
            .is_err()
    )
}
#[test]
fn stale_confirmation() {
    let (t, _) = sample();
    let mut s = Session::default();
    s.run(t.path(), "/add T Example", "").unwrap();
    s.run(t.path(), "/undo", "").unwrap();
    Session::default()
        .run(t.path(), "/add T Second", "")
        .unwrap();
    assert!(s.run(t.path(), "/confirm", "").is_err())
}
#[test]
fn isolated_accounts() {
    let (a, _) = sample();
    let (b, _) = sample();
    Session::default()
        .run(a.path(), "/inbox Visible only to A", "")
        .unwrap();
    assert!(
        !Session::default()
            .run(b.path(), "/list", "")
            .unwrap()
            .contains("Visible")
    )
}

#[test]
fn fragmented_days_keep_buffer_and_fixed_blocks() {
    let (_, mut a) = sample();
    for start in 9..19 {
        for n in [5, 30, 45, 75, 90, 120, 260] {
            let mut day = a.clone();
            go(
                &mut day,
                &format!(
                    "/add C Event | repeats=daily | start={start:02}:00 | end={:02}:00",
                    start + 1
                ),
            );
            go(&mut day, &format!("/add T Research | estimate_min={n}"));
            let plan = go(&mut day, "/preview tomorrow");
            assert!(plan.contains("99 min buffer"), "{plan}");
            assert_eq!(plan.matches("Event").count(), 1);
        }
    }
    go(
        &mut a,
        "/add C First | repeats=daily | start=10:00 | end=12:00",
    );
    go(
        &mut a,
        "/add C Second | repeats=daily | start=11:00 | end=12:00",
    );
    let old = a.clone();
    assert!(command(&mut a, "/plan tomorrow").is_err());
    assert_eq!(a, old);
}

#[test]
fn recovery_replays_changed_files_only() {
    let (t, mut a) = sample();
    let repo = Repo::open(t.path()).unwrap();
    let before = a.clone();
    go(&mut a, "/add T Resume");
    let changes = Files::from([("data/tasks.md".into(), a["data/tasks.md"].clone())]);
    atomic(
        &t.path().join(".git/np-pending"),
        serde_json::to_vec(&(
            repo.git(&["rev-parse", "HEAD"]).unwrap(),
            before,
            changes,
            "Recovery",
        ))
        .unwrap(),
    )
    .unwrap();
    drop(repo);
    let repo = Repo::open(t.path()).unwrap();
    assert_eq!(repo.read().unwrap(), a);
    assert_eq!(repo.git(&["rev-list", "--count", "HEAD"]).unwrap(), "2");
}

#[test]
fn cycle_and_month_preview() {
    let (_, mut a) = sample();
    go(&mut a, "/add T First | due=2030-02-01");
    assert!(go(&mut a, "/month 2030-02").contains("First"));
    let id = rows(&a)[0].id.to_string();
    go(&mut a, &format!("/edit {id} depends_on {id}"));
    assert!(command(&mut a, "/plan tomorrow").is_err());
}

#[test]
fn overlap_does_not_repeat_task() {
    let (_, mut a) = sample();
    go(&mut a, "/add T Read");
    go(&mut a, "/plan tomorrow");
    let d = clock(&a).unwrap().date_naive() + chrono::Duration::days(2);
    assert!(!go(&mut a, &format!("/plan {d}")).contains("Read"))
}

#[test]
fn large_inventory_retrieves_old_and_new() {
    let (_, mut a) = sample();
    let file = a.get_mut("data/tasks.md").unwrap();
    for i in 1..=5000 {
        file.push_str(&format!(
            "\n### T-20251001-{i:04} - Document chapter {i}\n- status: active\n- estimate_min: 35\n"
        ));
    }
    assert!(search(&a, "4999").unwrap().contains("chapter 4999"));
    let initial = a.clone();
    assert!(go(&mut a, "/add T Document chapter 2").contains("Existing"));
    assert_eq!(initial, a);
}

#[test]
fn review_uses_actuals_without_rewriting_estimates() {
    let (_, mut a) = sample();
    for minutes in [12, 15, 75] {
        let added = go(&mut a, "/add T Clean desk | estimate_min=10");
        let id = added.split_whitespace().nth(1).unwrap();
        go(&mut a, &format!("/done {id} {minutes}"));
    }
    go(&mut a, "/add T Clean desk | estimate_min=10");
    let before = a.clone();
    assert!(go(&mut a, "/review").contains("consider 15 min (3 observations)"));
    assert_eq!(before, a);
}

#[test]
fn unavailable_time_is_counted_once() {
    let (_, mut a) = sample();
    go(&mut a, "/profile Meals=12:00-13:00");
    go(&mut a, "/profile Recovery=12:30-13:30");
    go(&mut a, "/profile Typical wake time=08:00");
    go(&mut a, "/profile Typical sleep time=20:00");
    let plan = go(&mut a, "/preview tomorrow");
    assert!(plan.contains("95 min buffer"));
}

#[test]
fn capture_fields_cannot_bleed_into_title() {
    let (_, mut a) = sample();
    let arg = agent::capture(
        &json!({"kind":"T","title":"Buy suitcase","estimate_min":15,"priority":"P1"}),
    )
    .unwrap();
    go(&mut a, &format!("/add {arg}"));
    let r = rows(&a)[0];
    assert_eq!(r.title, "Buy suitcase");
    assert_eq!(r.minutes(), 15);
    assert_eq!(r.f("priority"), "P1");
    assert!(
        agent::capture(&json!({"kind":"T","title":"task=Buy suitcase estimate_min=15"})).is_err()
    );
}

#[test]
fn reject_late_stream_changes() {
    for (reason, delta) in [
        ("tool_calls", json!({})),
        ("stop", json!({"content":"extra"})),
        ("stop", json!({"tool_calls":[{}]})),
    ] {
        let start =
            json!({"choices":[{"index":0,"delta":{"content":"OK"},"finish_reason":"stop"}]});
        let tail = json!({"choices":[{"index":0,"delta":delta,"finish_reason":reason}],"usage":{"prompt_tokens":5}});
        let input = format!("data: {start}\n\ndata: {tail}\n\ndata: [DONE]\n\n");
        assert!(ruste::chat::parse_stream(input.as_bytes(), &mut |_| Ok(())).is_err());
    }
}

#[test]
fn reject_goals_as_project_or_next_action() {
    let (_, mut a) = sample();
    go(&mut a, "/add G Autumn trip");
    let goal = rows(&a)[0].id.to_owned();
    let original = a.clone();
    for attr in [
        "project=Autumn trip".to_string(),
        format!("next_action_id={goal}"),
        format!("project={goal}"),
    ] {
        assert!(command(&mut a, &format!("/add T Buy suitcase | {attr}")).is_err());
    }
    assert!(command(&mut a, &format!("/edit {goal} project {goal}")).is_err());
    assert_eq!(a, original);
}

#[test]
fn background_retains_goals_without_review_questions() {
    let (_, mut a) = sample();
    go(&mut a, "/add G Autumn trip");
    let facts = review_facts(&a, None).unwrap();
    assert!(facts.contains("Autumn trip"));
    assert!(!facts.contains("Was recovery") && !facts.contains("Weekly review"));
    assert!(go(&mut a, "/review").contains("Was recovery"));
}
