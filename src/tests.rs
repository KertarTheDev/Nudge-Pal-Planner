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

#[test]
fn daily_instances_and_exceptions() {
    let (_, mut a) = sample();
    let today = clock(&a).unwrap().date_naive();
    let tomorrow = today.succ_opt().unwrap();
    let added = go(
        &mut a,
        &format!("/add R Water | target_frequency=2/day | except={tomorrow} | estimate_min=5"),
    );
    let id = added.split_whitespace().nth(1).unwrap();
    let plan = go(&mut a, "/plan tomorrow 2");
    let next = tomorrow.succ_opt().unwrap();
    assert!(!plan.contains(&format!("@{tomorrow}")));
    for n in 1..=2 {
        assert_eq!(plan.matches(&format!("{id}@{next}-{n:02}")).count(), 1);
        go(&mut a, &format!("/done {id}@{today}-{n:02}"));
    }
    assert!(command(&mut a, &format!("/done {id}@{today}-03")).is_err());
    assert!(!go(&mut a, "/preview today").contains("Water"));
}

#[test]
fn overnight_postponement_and_replan() {
    let (_, mut a) = sample();
    let day = clock(&a).unwrap().date_naive().succ_opt().unwrap();
    let next = day.succ_opt().unwrap();
    go(
        &mut a,
        &format!("/add C Night | date={day} | start=20:00 | end=10:00"),
    );
    go(
        &mut a,
        &format!(
            "/add R Yoga | cadence=weekly | next_due={day} | postpone={day}>{next} | estimate_min=15"
        ),
    );
    let plan = go(&mut a, "/plan tomorrow 2");
    assert!(plan.contains("20:00-24:00") && plan.contains("00:00-10:00"));
    assert_eq!(plan.matches("Yoga").count(), 1);
    assert!(plan.contains("10:00-10:15"));
    go(&mut a, "/add T Reading | estimate_min=15");
    let id = rows(&a)
        .into_iter()
        .find(|r| r.title == "Reading")
        .unwrap()
        .id
        .to_owned();
    a.insert(
        format!("schedule/{day}.md"),
        format!("[locked] 11:00-11:15 {id} Reading\n[done] 09:00-09:30 Past"),
    );
    let result = go(&mut a, "/plan tomorrow");
    assert!(result.contains("[done]") && result.contains("[locked]"));
    assert_eq!(result.matches("Reading").count(), 1);
}

#[test]
fn energy_and_learned_duration() {
    let (_, mut a) = sample();
    for n in [10, 20, 80] {
        let added = go(&mut a, "/add T Read");
        go(
            &mut a,
            &format!("/done {} {n}", added.split_whitespace().nth(1).unwrap()),
        );
    }
    go(&mut a, "/profile Afternoon=high");
    go(&mut a, "/add T Read | energy=high");
    assert!(go(&mut a, "/preview tomorrow").contains("12:00-12:20"));
}

#[test]
fn privacy_and_duplicate_controls() {
    let (_, mut a) = sample();
    for title in ["Buy suitcase", "Call dentist", "Renew passport"] {
        go(&mut a, &format!("/add T {title}"));
    }
    for query in ["Purchase luggage", "Phone the dentist", "Passport renewal"] {
        assert!(possible_match(&a, query).is_some());
    }
    assert!(possible_match(&a, "Buy a ticket").is_none());
    for text in [
        "- notes: hidden",
        "Buy suitcase, Call dentist, Renew passport",
        "<think>hidden",
    ] {
        assert!(telegram::final_answer(&a, "Hello", text).contains("withheld"));
    }
    assert_eq!(
        telegram::final_answer(&a, "I decided against it", "Buy suitcase"),
        "Nothing saved."
    );
}

#[test]
fn context_pressure_preserves_goal_and_tail_match() {
    let (_, mut a) = sample();
    go(&mut a, "/add G Protect family time");
    let file = a.get_mut("data/tasks.md").unwrap();
    for n in 1..=8000 {
        file.push_str(&format!(
            "\n### T-20251001-{n:04} - Document chapter {n}\n- status: active\n- estimate_min: 35\n"
        ));
    }
    for window in [32000, 64000, 100000, 256000] {
        let budget = (window - 6500) * 3 / 2;
        let result = agent::background(&a, "chapter 8000", budget, &mut vec![]).unwrap();
        assert!(result.contains("Protect family time") && result.contains("chapter 8000"));
        assert!(result.len() <= budget + 64 && result.contains("Inventory incomplete"));
    }
}

#[test]
fn lock_and_unlock() {
    let (_, mut a) = sample();
    go(&mut a, "/add T Sketch | estimate_min=30");
    let day = clock(&a).unwrap().date_naive().succ_opt().unwrap();
    go(&mut a, "/plan tomorrow");
    go(&mut a, &format!("/lock {day} 09:00"));
    go(&mut a, "/add T Urgent | priority=P0");
    let locked = go(&mut a, "/plan tomorrow");
    assert!(locked.contains("[locked] 09:00-09:30"));
    assert_eq!(locked.matches("Sketch").count(), 1);
    go(&mut a, &format!("/unlock {day} 09:00"));
    assert!(!go(&mut a, "/preview tomorrow").contains("[locked]"));
}

#[test]
fn isolated_selection_only_returns_source_titles() {
    let titles = vec![
        "T-123 Renew passport".to_string(),
        "T-456 Train tickets".to_string(),
    ];
    assert_eq!(
        agent::select_titles(&titles, r#"["T-456","T-456"]"#).unwrap(),
        [titles[1].clone()]
    );
    for bad in [
        r#"["T-999"]"#,
        r#"["T-123 /done"]"#,
        r#"{"command":"save"}"#,
    ] {
        assert!(agent::select_titles(&titles, bad).is_err());
    }
}

#[test]
fn overflow_is_separate_and_contains_no_retrieved_ids() {
    let (_, mut a) = sample();
    let f = a.get_mut("data/tasks.md").unwrap();
    for i in 0..1000 {
        f.push_str(&format!("\n### T-20251001-{i:04} - Catalogue specimen {i}\n- status: active\n- priority: P3\n- estimate_min: 35\n"));
    }
    f.push_str("\n### T-20251001-6001 - Renew passport\n- status: active\n- priority: P1\n- estimate_min: 15\n");
    let mut overflow = vec![];
    let prompt = agent::background(
        &a,
        "Is replacing my expiring travel document already captured?",
        38250,
        &mut overflow,
    )
    .unwrap();
    assert!(!prompt.contains("Renew passport"));
    assert!(overflow.iter().any(|r| r.title == "Renew passport"));
    overflow.clear();
    let prompt = agent::background(&a, "Renew passport", 38250, &mut overflow).unwrap();
    assert_eq!(prompt.matches("Renew passport").count(), 1);
    assert!(!overflow.iter().any(|r| r.title == "Renew passport"));
}

#[test]
fn legacy_timezone_direction_and_repair() {
    use chrono::Offset;
    for (name, hours) in [
        ("GMT+7", 7),
        ("utc-05:00", -5),
        ("Etc/GMT+7", -7),
        ("UTC+14", 14),
        ("GMT-12", -12),
        ("", 0),
    ] {
        let local = chrono::Utc::now().with_timezone(&timezone(name).unwrap());
        assert_eq!(local.offset().fix().local_minus_utc(), hours * 3600);
    }
    for name in ["GMT+24", "UTC-13", "GMT++7", "UTC+07:30"] {
        assert!(timezone(name).is_err());
    }
    let (_, mut a) = sample();
    go(&mut a, "/add T Example");
    a.insert(
        "data/profile.md".into(),
        "- Timezone: GMT+7\n- Custom: keep\n".into(),
    );
    let before = a.clone();
    assert!(go(&mut a, "/preview tomorrow").contains("Example"));
    assert_eq!(a, before);
    a.insert("data/profile.md".into(), "- Timezone: unsupported\n".into());
    assert!(go(&mut a, "/list").contains("Example"));
    assert!(
        command(&mut a, "/today")
            .unwrap_err()
            .to_string()
            .contains("Invalid profile timezone")
    );
    go(&mut a, "/profile Timezone=UTC+3");
    assert!(clock(&a).is_ok());
}

#[test]
fn project_routine_is_independent_and_respects_shared_availability() {
    let (_, mut a) = sample();
    go(&mut a, "/profile Typical wake time=07:00");
    go(&mut a, "/profile Typical sleep time=22:00");
    go(
        &mut a,
        "/add PRJ Music club | available_windows=weekdays 17:00-21:00, weekends 14:00-21:00",
    );
    let p = rows(&a)[0].id.to_owned();
    go(
        &mut a,
        &format!("/add T Rehearse concert | project={p} | estimate_min=60"),
    );
    let t = rows(&a)
        .into_iter()
        .find(|r| r.id.starts_with("T-"))
        .unwrap()
        .id
        .to_owned();
    go(&mut a, &format!("/edit {p} next_action_id {t}"));
    go(
        &mut a,
        &format!(
            "/add R Tune instruments | project={p} | cadence=every day | estimate_min=20 | preferred_windows=evening before bed"
        ),
    );
    let before = a.clone();
    let plan = go(&mut a, "/preview 2030-01-07");
    assert_eq!(before, a);
    assert!(
        plan.lines()
            .any(|l| l.starts_with("17:00-18:00") && l.contains("Rehearse concert")),
        "{plan}"
    );
    assert!(
        plan.lines().any(|l| l.starts_with("20:00-20:20")
            && l.contains("Tune instruments")
            && !l.contains(&t)),
        "{plan}"
    );
    assert_eq!(plan.matches("Rehearse concert").count(), 1);
    assert!(go(&mut a, "/preview 2030-01-12").contains("14:00-15:00"));
    go(&mut a, &format!("/edit {t} available_windows 08:00-09:00"));
    assert!(go(&mut a, "/preview 2030-01-07").contains("overflow Rehearse concert"));
    go(&mut a, &format!("/done {p}"));
    assert!(
        rows(&a)
            .iter()
            .any(|r| r.id.starts_with("R-") && r.active())
    );
}

#[test]
fn profile_commitments_are_day_specific_and_do_not_guess_durations() {
    let (_, mut a) = sample();
    go(
        &mut a,
        "/profile People who affect scheduling=Club (choir Tue/Thu 09-10, socials weekends, maybe concert Fri 14-16)",
    );
    go(
        &mut a,
        "/profile Commute or travel constraints=arrive before 08:30 weekdays, leave before 16:30 weekdays",
    );
    go(&mut a, "/profile Busy=Tue/Thu 10:00-11:00");
    let summary = go(&mut a, "/constraints");
    assert!(summary.contains("Tue/Thu 09:00-10:00") && summary.contains("What exact days"));
    assert!(!summary.contains("08:30") && !summary.contains("14:00"));
    go(&mut a, "/add T Practice | estimate_min=45");
    let before = a.clone();
    for (date, period) in [
        ("2030-01-08", "11:00-11:45"),
        ("2030-01-09", "09:00-09:45"),
        ("2030-01-10", "11:00-11:45"),
    ] {
        assert!(go(&mut a, &format!("/preview {date}")).contains(period));
    }
    assert_eq!(a, before);
    assert!(command(&mut a, "/profile Busy=weekdays before 12:00").is_err());
    assert_eq!(a, before);
}

#[test]
fn soft_project_preference_never_prevents_fallback_or_changes_hard_constraints() {
    let (_, mut a) = sample();
    go(&mut a, "/profile Evening=lower energy, pottery first");
    let p = go(&mut a, "/add PRJ Pottery");
    let id = p.split_whitespace().nth(1).unwrap();
    go(
        &mut a,
        &format!("/add T Glaze bowl | project={id} | energy=medium | estimate_min=40"),
    );
    let before = a.clone();
    let answer = json!({"preferences":[{"id":id,"period":"evening","available_windows":"10:00-10:15"}],"question":"When is the studio open?"});
    let (question, actions) = constraints::interpret(&mut a, &answer.to_string()).unwrap();
    assert_eq!(question, "When is the studio open?");
    assert_eq!(actions.len(), 1);
    assert!(!a["data/projects.md"].contains("available_windows"));
    assert_eq!(a["data/tasks.md"], before["data/tasks.md"]);
    assert!(go(&mut a, "/preview tomorrow").contains("17:00-17:40"));
    go(&mut a, "/profile Busy=17:00-21:00");
    let plan = go(&mut a, "/preview tomorrow");
    assert!(plan.contains("09:00-09:40") && plan.contains("Outside preferred time"));
    let old = a.clone();
    for period in [
        "09:00-10:00",
        "morning",
        "evening",
        "evening\n- status: done",
    ] {
        let bad = json!({"preferences":[{"id":id,"period":period}],"question":""});
        assert!(
            constraints::interpret(&mut a, &bad.to_string())
                .unwrap()
                .1
                .is_empty()
        );
        assert_eq!(a, old);
    }
}

#[test]
fn busy_excludes_now_and_calendar_remains_visible() {
    let (_, mut a) = sample();
    go(&mut a, "/add T Brief | estimate_min=1");
    go(&mut a, "/profile Busy=00:00-24:00");
    assert!(go(&mut a, "/now 20").contains("No ready"));
    go(
        &mut a,
        "/add C Visit | repeats=daily | start=09:00 | end=09:30",
    );
    let plan = go(&mut a, "/preview tomorrow");
    assert!(
        plan.contains("Visit")
            && plan.contains("Fixed conflict")
            && plan.contains("overflow Brief")
    );
}

#[test]
fn recover_all_six_before_discretionary_work() {
    let (_, mut a) = sample();
    go(&mut a, "/profile Typical wake time=09:00");
    go(&mut a, "/profile Typical sleep time=12:00");
    go(
        &mut a,
        "/add T Nice to have | priority=P3 | estimate_min=60",
    );
    let today = clock(&a).unwrap().date_naive();
    for n in 0..6 {
        let due = if n == 0 {
            today.to_string()
        } else {
            "2001-01-01 08:30".into()
        };
        go(
            &mut a,
            &format!(
                "/add T Recovery {n} | due={due} | priority=P{} | estimate_min=20",
                n % 2
            ),
        );
    }
    let before = a.clone();
    let p = go(&mut a, "/preview tomorrow");
    assert_eq!(a, before);
    assert_eq!(
        p.lines().filter(|s| s.contains(" Recovery ")).count(),
        6,
        "{p}"
    );
    assert!(!p.contains("Outstanding"));
    assert!(
        !p.lines()
            .any(|l| l.starts_with(|c: char| c.is_ascii_digit()) && l.contains("Nice to have"))
    );
}

#[test]
fn pressure_does_not_erase_prerequisites_or_confirmed_limits() {
    let (_, mut a) = sample();
    go(&mut a, "/add T Prep | priority=P3");
    let first = rows(&a)[0].id.to_owned();
    go(
        &mut a,
        &format!("/add T Deliver | due=2000-01-01 | priority=P1 | depends_on={first}"),
    );
    go(
        &mut a,
        "/add T Wait | due=2000-01-01 | priority=P0 | earliest_start=9900-02-02",
    );
    let p = go(&mut a, "/preview tomorrow");
    assert!(
        p.find(" Prep").unwrap() < p.find(" Deliver").unwrap(),
        "{p}"
    );
    assert!(p.contains("Outstanding P0") && p.contains("future start"));
}

#[test]
fn typed_edits_and_shared_rules() {
    let (_, mut a) = sample();
    go(
        &mut a,
        "/add M Shared workshop | environment=studio | available_windows=15:00-18:00",
    );
    go(
        &mut a,
        "/add M Group hours | participants=choir | available_windows=16:00-20:00",
    );
    go(
        &mut a,
        "/add T Rehearse | environment=Studio | participants=choir",
    );
    let id = rows(&a)
        .into_iter()
        .find(|r| r.title == "Rehearse")
        .unwrap()
        .id
        .to_owned();
    let old = a.clone();
    assert!(command(&mut a, &format!("/edit {id} vailable_windows 10:00-12:00")).is_err());
    assert_eq!(old, a);
    let (name, arg) = agent::operation(
        "edit",
        &json!({"id":id,"field":"available_windows","value":"17:00-19:00"}),
    )
    .unwrap();
    go(&mut a, &format!("/{name} {arg}"));
    let p = go(&mut a, "/preview tomorrow");
    assert!(p.contains("17:00-17:30"), "{p}");
}

#[test]
fn outlook_is_rolling_and_read_only() {
    let (_, mut a) = sample();
    go(&mut a, "/add T Boundary | due=2031-02-13");
    go(&mut a, "/add T Outside | due=2031-02-14");
    let view = planning::outlook(&a, "2031-01-15".parse().unwrap()).unwrap();
    assert!(view.contains("Boundary") && !view.contains("Outside"));
}

#[test]
fn advice_is_transient_and_cannot_veto_recovery_or_override_hard_windows() {
    let (_, mut a) = sample();
    go(
        &mut a,
        "/add T Recover | priority=P1 | due=2021-02-01 | available_windows=11:00-12:00",
    );
    go(&mut a, "/add T Flexible | priority=P3 | estimate_min=30");
    let before = a.clone();
    let first = clock(&a).unwrap().date_naive().succ_opt().unwrap();
    let ids = rows(&a);
    let mut advice = planning::Advice::default();
    let reply = json!({"focus":[ids[1].id,"invalid"],"adjust":[
        {"id":ids[0].id,"hours":"15:00-17:00","from":first.succ_opt().unwrap().to_string()},
        {"id":ids[1].id,"from":first.succ_opt().unwrap().to_string()},
        {"id":"invalid","hours":"01:00-02:00"}
    ]});
    advice.apply(&a, first, &reply.to_string()).unwrap();
    let p = schedule::guided(&mut a, "tomorrow 2", false, &advice).unwrap();
    let (day1, day2) = p.split_once("\n\n# ").unwrap();
    assert!(
        day1.contains("11:00-11:30") && day1.contains("Check timing for urgent"),
        "{p}"
    );
    assert!(!day1.contains("Flexible") && day2.contains("Flexible"));
    assert_eq!(a, before);
    assert!(advice.apply(&a, first, "not JSON").is_err());
}

fn live_sample() -> (tempfile::TempDir, Files) {
    let (path, mut a) = sample();
    // Pick a local morning independent of the CI host's time.
    use chrono::Timelike;
    let hour = chrono::Utc::now().hour() as i32;
    let offset = (10 - hour + 12).rem_euclid(24) - 12;
    go(&mut a, &format!("/profile Timezone=GMT{offset:+}"));
    go(&mut a, "/profile Typical wake time=08:00");
    go(&mut a, "/profile Typical sleep time=20:00");
    (path, a)
}

#[test]
fn rolling_short_views_read_the_same_allocation_and_reflow() {
    let (_, mut a) = live_sample();
    let d = clock(&a).unwrap().date_naive();
    go(
        &mut a,
        &format!("/add T Review exhibit | estimate_min=45 | priority=P1 | energy=high | due={d}"),
    );
    go(
        &mut a,
        "/add T Tidy desk | estimate_min=15 | priority=P3 | energy=low",
    );
    let original = a.clone();
    let advice = planning::Advice::default();
    let t = rolling::Timeline::build(&a, &advice).unwrap();
    for cmd in [
        "/now 5",
        "/hour",
        "/today",
        "/preview today",
        "/horizon",
        "/outlook",
    ] {
        let view = t.view(&mut a, cmd, &advice).unwrap();
        assert!(view.contains("Review exhibit"), "{cmd}: {view}");
    }
    assert_eq!(t.week().matches("Review exhibit").count(), 1);
    assert!(
        t.view(&mut a, "/now 30 low", &advice)
            .unwrap()
            .contains("Tidy desk")
    );
    assert_eq!(a, original);
    go(&mut a, "/adjust low 60");
    let t = rolling::Timeline::build(&a, &advice).unwrap();
    assert!(
        t.view(&mut a, "/now 5", &advice)
            .unwrap()
            .contains("Tidy desk")
    );
    assert!(t.days[0].contains("Review exhibit"));
    go(&mut a, "/adjust busy 720");
    let t = rolling::Timeline::build(&a, &advice).unwrap();
    assert!(
        !t.days[0]
            .lines()
            .any(|s| s.contains(" T-") && s.starts_with(|c: char| c.is_ascii_digit()))
    );
    assert!(t.days[1].contains("Review exhibit"));
    assert!(t.summary.contains("Deadline missed"));
    assert!(
        t.view(&mut a, "/now 5", &advice)
            .unwrap()
            .contains("Unavailable")
    );
    assert_eq!(a["data/tasks.md"], original["data/tasks.md"]);
    go(&mut a, "/adjust clear");
    assert!(rolling::Timeline::build(&a, &advice).unwrap().days[0].contains("Review exhibit"));
}

#[test]
fn thirty_days_protect_locks_and_surface_impossible_work() {
    let (_, mut a) = live_sample();
    let day = clock(&a).unwrap().date_naive() + chrono::Duration::days(16);
    go(
        &mut a,
        &format!("/add T Loan return | priority=P1 | due={day} | estimate_min=30"),
    );
    let id = rows(&a)[0].id.to_owned();
    a.insert(
        format!("schedule/{day}.md"),
        format!("[locked] 15:00-15:30 {id} Loan return"),
    );
    go(
        &mut a,
        &format!("/add T Unavailable | available_windows=01:00-02:00 | priority=P1 | due={day}"),
    );
    let advice = planning::Advice::default();
    let plan = rolling::Timeline::build(&a, &advice).unwrap();
    assert_eq!(plan.days.join("\n").matches("Loan return").count(), 1);
    assert!(plan.days[16].contains("[locked]"));
    assert!(plan.summary.contains("Unplaced P1"));
    let preview = plan.view(&mut a, "/preview tomorrow", &advice).unwrap();
    assert_eq!(
        preview,
        plan.view(&mut a, "/plan tomorrow", &advice).unwrap()
    );
    assert_eq!(a.keys().filter(|k| k.starts_with("schedule/")).count(), 2);
}

#[test]
fn rotate_equal_optional_routines_and_space_targets() {
    let (_, mut a) = live_sample();
    go(&mut a, "/profile Typical wake time=09:00");
    go(&mut a, "/profile Typical sleep time=10:00");
    for name in ["Sketch", "Stretch", "Crochet"] {
        go(
            &mut a,
            &format!("/add R {name} | cadence=daily | estimate_min=40 | priority=P3"),
        );
    }
    let plan = rolling::Timeline::build(&a, &planning::Advice::default()).unwrap();
    for title in ["Sketch", "Stretch", "Crochet"] {
        let count = plan
            .days
            .iter()
            .flat_map(|d| d.lines())
            .filter(|s| s.starts_with("09:00-") && s.contains(title))
            .count();
        assert!((9..=10).contains(&count), "{title} served {count} times");
    }
}

#[test]
fn rolling_session_adjusts_with_one_commit_and_undo() {
    let (temp, a) = live_sample();
    let path = temp.path();
    let repo = Repo::open(path).unwrap();
    repo.save(&repo.read().unwrap(), &a, "Fixture").unwrap();
    drop(repo);
    let mut session = Session::default();
    let mut run = |s: &str| session.run(path, s, "").unwrap();
    run("/add T Print tickets | priority=P0 | estimate_min=30");
    let first = run("/now 5");
    assert!(first.contains("Print tickets"));
    let repo = Repo::open(path).unwrap();
    let initial = repo.git(&["rev-parse", "HEAD"]).unwrap();
    drop(repo);
    let changed = run("/adjust busy 720");
    assert!(changed.contains("moved to"), "{changed}");
    assert!(run("/preview tomorrow").contains("Print tickets"));
    assert!(run("/hour").contains("Unavailable"));
    let repo = Repo::open(path).unwrap();
    assert_eq!(initial, repo.git(&["rev-parse", "HEAD^"]).unwrap());
    drop(repo);
    run("/undo");
    run("/confirm");
    assert!(run("/now 5").contains("Print tickets"));
}

#[test]
fn rolling_spaces_weekly_practice_and_reports_incomplete_estimates() {
    let (_, mut a) = live_sample();
    go(
        &mut a,
        "/add R Workshop | priority=P1 | estimate_min=30 | target_frequency=2/week",
    );
    go(
        &mut a,
        "/add T Large assignment | priority=P1 | estimate_min=40000",
    );
    let t = rolling::Timeline::build(&a, &planning::Advice::default()).unwrap();
    let dates: Vec<_> = t
        .days
        .iter()
        .enumerate()
        .filter(|(_, text)| {
            text.lines()
                .any(|line| line.contains(" R-") && line.contains("Workshop"))
        })
        .map(|(i, _)| i)
        .collect();
    assert!(
        dates.len() >= 7 && dates.windows(2).all(|v| v[1] - v[0] >= 3),
        "{dates:?}"
    );
    assert!(t.summary.contains("Partial: Large assignment"));
}

#[test]
fn tracking_is_explicit_and_counts_only_active_time() {
    let (_t, mut a) = live_sample();
    go(&mut a, "/add T Sort beads | estimate_min=40");
    let id = rows(&a)[0].id.to_owned();
    go(&mut a, &format!("/track start {id}"));
    assert!(command(&mut a, &format!("/track start {id}")).is_err());
    let start = chrono::Utc::now() - chrono::Duration::minutes(10);
    a.insert(
        "data/activity-log.md".into(),
        format!(
            "- {} start {id}\n",
            start.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
        ),
    );
    go(&mut a, "/adjust busy 30");
    assert!(activity::history(&a)[id.as_str()].paused);
    go(&mut a, "/adjust clear");
    go(&mut a, &format!("/track resume {id}"));
    go(&mut a, &format!("/track extend {id}"));
    assert_eq!(activity::history(&a)[id.as_str()].extra, 15);
    go(&mut a, &format!("/done {id}"));
    assert!(activity::running(&a).is_none());
    let c = &a["data/completed.md"];
    assert!(c.contains("actual_min: 10") || c.contains("actual_min: 11"));
}

#[test]
fn telegram_local_pages_and_captures() {
    let (temp, a) = live_sample();
    let path = temp.path();
    let repo = Repo::open(path).unwrap();
    repo.save(&repo.read().unwrap(), &a, "Menu fixture")
        .unwrap();
    drop(repo);
    let mut s = Session::default();
    let mut update = 0;
    let mut send = |cmd: &str| {
        update += 1;
        menu::route(&mut s, path, cmd, &format!("[tg:1:{update}]"), || Ok(true)).unwrap()
    };
    for view in [
        ":plan",
        ":adjust",
        ":review",
        ":settings",
        ":tasks",
        ":capture",
    ] {
        for (_, cmd) in send(view).1.into_iter().flatten() {
            if cmd.starts_with("/profile")
                || matches!(
                    cmd.as_str(),
                    "/undo" | "/constraints review" | "/reconsider"
                )
            {
                continue;
            }
            assert!(!send(&cmd).0.is_empty(), "{cmd}");
        }
    }
    for (kind, text) in [
        ("C", "2030-08-11 09:00 10:00 Photo class"),
        ("reminder", "2030-08-11 07:00 Pack camera"),
        ("R", "weekly Visit gallery"),
        ("G", "Finish album"),
        ("PRJ", "Collect landscapes"),
        ("S", "Explore hillside"),
        ("M", "Morning light"),
    ] {
        send(&format!(":ask capture {kind}"));
        let result = send(text);
        assert!(result.0.contains("/confirm or /cancel"), "{text}");
        send("/cancel");
    }
}

#[test]
fn untimed_calendar_is_recoverable_and_model_hints_are_provisional() {
    let (_temp, mut a) = live_sample();
    go(
        &mut a,
        "/add C Studio session | date=2023-01-07 | repeats=organizer sets a weekend time",
    );
    go(
        &mut a,
        "/add C Archive shift | date=2023-01-09 | repeats=weekdays flexible three hours daily",
    );
    go(&mut a, "/add T Renew permit | due=2022-01-01 | priority=P0");
    let before = a.clone();
    let first = clock(&a).unwrap().date_naive();
    let mut advice = planning::Advice::default();
    let live = rolling::Timeline::build(&a, &advice).unwrap();
    assert!(
        live.summary.contains("Studio session has no usable start")
            && live.days[0].contains("Renew permit")
    );
    assert!(
        live.view(&mut a, "/preview tomorrow", &advice)
            .unwrap()
            .contains("Calendar:")
    );
    let ids = rows(&a)
        .into_iter()
        .filter(|r| r.id.starts_with("C-"))
        .map(|r| r.id.to_string())
        .collect::<Vec<_>>();
    let hints = json!({"focus":[],"adjust":[{"id":ids[0],"allocation":"invalid"},{"id":ids[1],"allocation":"flex weekdays 180"},{"id":"C-missing","allocation":"pending daily 1"}]});
    advice.apply(&a, first, &hints.to_string()).unwrap();
    assert_eq!(advice.calendar.len(), 1);
    let live = rolling::Timeline::build(&a, &advice).unwrap();
    assert!(live.week().contains("[provisional] Archive shift"));
    assert!(live.summary.contains("Studio session has no usable start"));
    assert_eq!(before, a);
}
#[test]
fn pending_capacity_is_weekly_and_confirmed_time_replaces_it() {
    use chrono::Datelike;
    let (_t, mut a) = live_sample();
    go(
        &mut a,
        "/add C Gallery visit | date=2020-01-04 | allocation=pending weekends 80",
    );
    let id = rows(&a)[0].id.to_string();
    let advice = planning::Advice::default();
    let next = rolling::Timeline::build(&a, &advice).unwrap();
    let sat = next.first
        + chrono::Duration::days(8 - next.first.weekday().number_from_monday() as i64 + 5);
    let i = (sat - next.first).num_days() as usize;
    assert!(next.summary.contains("80 pending min"));
    let week = next.days[i..i + 2].join("\n");
    assert_eq!(week.matches("Awaiting time:").count(), 1);
    assert!(!week.contains(&format!("{id}@")));
    let sun = sat + chrono::Duration::days(1);
    go(&mut a, &format!("/edit {id} occurrence {sun} 12:00-13:20"));
    assert!(command(&mut a, &format!("/edit {id} occurrence {sat} 09:00-10:30")).is_err());
    let fixed = rolling::Timeline::build(&a, &advice).unwrap();
    assert!(!fixed.days[i].contains("Awaiting time:"));
    assert_eq!(fixed.days[i + 1].matches("12:00-13:20").count(), 1);
    assert!(fixed.days[i + 7].contains("Awaiting time:"));
    go(&mut a, &format!("/edit {id} occurrence {sun} clear"));
    assert!(rolling::Timeline::build(&a, &advice).unwrap().days[i].contains("Awaiting time:"));
}
#[test]
fn flexible_effort_fits_around_commitments_and_respects_single_date_changes() {
    let (_t, mut a) = live_sample();
    go(
        &mut a,
        "/add C Archive shift | allocation=flex daily 180 | available_windows=09:00-14:00",
    );
    let id = rows(&a)[0].id.to_string();
    let day = clock(&a).unwrap().date_naive() + chrono::Duration::days(1);
    go(
        &mut a,
        &format!("/add C Meeting | date={day} | start=10:00 | end=11:00"),
    );
    let advice = planning::Advice::default();
    let original = rolling::Timeline::build(&a, &advice).unwrap();
    assert!(original.summary.contains("1260 allocated work min"));
    assert!(
        original.days[1].contains("09:00-10:00") && original.days[1].contains("11:00-13:00"),
        "{}",
        original.days[1]
    );
    go(&mut a, &format!("/edit {id} occurrence {day} 45"));
    let edited = rolling::Timeline::build(&a, &advice).unwrap();
    assert!(edited.days[1].contains("09:00-09:45") && edited.days[2].contains("09:00-12:00"));
    assert!(command(&mut a, &format!("/edit {id} occurrence {day} 17:00-12:30")).is_err());
    go(&mut a, &format!("/edit {id} occurrence {day} 420"));
    assert!(
        rolling::Timeline::build(&a, &advice)
            .unwrap()
            .summary
            .contains("Calendar shortfall")
    );
}

#[test]
fn calendar_buttons_confirm_and_undo_one_decision() {
    let (tmp, mut data) = live_sample();
    go(
        &mut data,
        "/add C Shared studio | repeats=one weekend session",
    );
    let id = rows(&data)[0].id.to_string();
    let path = tmp.path();
    let repo = Repo::open(path).unwrap();
    repo.save(&repo.read().unwrap(), &data, "Fixture").unwrap();
    let initial = repo.git(&["rev-parse", "HEAD"]).unwrap();
    drop(repo);
    let mut user = Session::default();
    let mut n = 0;
    let mut send = |input: &str| {
        n += 1;
        menu::route(&mut user, path, input, &format!("[tg:1:{n}]"), || Ok(true)).unwrap()
    };
    let (reply, _) = send("/preview tomorrow");
    assert!(reply.contains("Shared studio"));
    let (_, keys) = send(&format!(":item {id}"));
    let cmd = keys
        .iter()
        .flatten()
        .find(|(label, _)| label == "Awaiting time")
        .unwrap();
    send(&cmd.1);
    assert!(send("weekends 70").0.contains("/confirm or /cancel"));
    assert_eq!(Repo::open(path).unwrap().read().unwrap(), data);
    send("/confirm");
    let repo = Repo::open(path).unwrap();
    assert_eq!(repo.git(&["rev-parse", "HEAD^"]).unwrap(), initial);
    assert_eq!(
        rows(&repo.read().unwrap())[0].f("allocation"),
        "pending weekends 70"
    );
    drop(repo);
    send("/undo");
    send("/confirm");
    assert_eq!(Repo::open(path).unwrap().read().unwrap(), data);
}

#[test]
fn external_events_constrain_only_matching_people() {
    let (_temp, mut a) = live_sample();
    let day = clock(&a).unwrap().date_naive() + chrono::Duration::days(1);
    go(
        &mut a,
        &format!(
            "/add P Studio unavailable | participants=band | date={day} | effect=unavailable | start=08:00 | end=15:00"
        ),
    );
    go(
        &mut a,
        &format!(
            "/add P Visitor | participants=band | date={day} | effect=opportunity | start=17:00 | end=19:00"
        ),
    );
    go(
        &mut a,
        "/add T Rehearse | participants=band | estimate_min=30",
    );
    go(&mut a, "/add T Solo | estimate_min=30");
    let plan = go(&mut a, "/preview tomorrow");
    assert!(
        plan.contains("17:00-17:30")
            && plan.contains("08:00-08:30")
            && !plan.contains("Visitor")
            && !plan.contains("unavailable"),
        "{plan}"
    );
}
#[test]
fn missed_weekday_routine_never_forces_weekend_work() {
    let (_temp, mut a) = live_sample();
    go(
        &mut a,
        "/add R Office | cadence=weekdays | next_due=2020-01-01 | kind=workload",
    );
    go(&mut a, "/add C Shift | allocation=flex weekdays 180");
    go(&mut a, "/add T File claim | priority=P0 | due=2020-01-01");
    let f = rolling::Timeline::build(&a, &planning::Advice::default()).unwrap();
    for (i, page) in f.days.iter().enumerate() {
        let weekday = constraints::applies("weekdays", f.first + chrono::Duration::days(i as i64));
        assert_eq!(page.contains("Office"), weekday, "{page}");
        assert_eq!(
            page.contains("[flexible] Shift") || page.contains("Shift needs"),
            weekday,
            "{page}"
        );
    }
    assert!(f.days[0].contains("File claim"));
}
#[test]
fn monthly_trigger_completion_resets_and_quiet_hours_apply() {
    use chrono::Datelike;
    let (temp, mut a) = live_sample();
    let day = clock(&a).unwrap().date_naive();
    let period = format!("{}-{}", day.day(), day.day());
    go(
        &mut a,
        &format!("/add R Send form | trigger=receipt | period_days={period} | estimate_min=10"),
    );
    let id = rows(&a)[0].id.to_string();
    go(&mut a, "/profile smart_alerts=yes");
    let notices = |a: &Files, d: NaiveDate, h| {
        intent::alerts(temp.path(), a, d.and_hms_opt(h, 0, 0).unwrap()).unwrap()
    };
    assert!(notices(&a, day, 3).is_empty());
    assert!(
        notices(&a, day, 9)
            .iter()
            .any(|n| n.text.contains("receipt"))
    );
    assert!(
        !planning::today(temp.path(), &a)
            .unwrap()
            .contains("Send form")
    );
    go(&mut a, &format!("/edit {id} released {day}"));
    assert!(
        planning::today(temp.path(), &a)
            .unwrap()
            .contains("Send form")
    );
    assert!(
        notices(&a, day, 9)
            .iter()
            .any(|n| n.text.contains("Last day"))
    );
    go(&mut a, &format!("/done {id}@{day}-01"));
    assert!(notices(&a, day, 9).is_empty());
    assert!(!intent::ready(
        rows(&a)[0],
        day + chrono::Duration::days(32)
    ));
}
#[test]
fn morning_answers_resume_from_local_evidence() {
    let (temp, mut a) = live_sample();
    let yesterday = clock(&a).unwrap().date_naive().pred_opt().unwrap();
    go(&mut a, "/add T Label parcels");
    go(&mut a, "/add T Choose stamps | kind=optional");
    let id = rows(&a)[0].id.to_string();
    let other = rows(&a)[1].id.to_string();
    a.insert(
        format!("schedule/{yesterday}.md"),
        format!("10:00-10:30 {id} Label parcels\n11:00-11:20 {other} Choose stamps"),
    );
    go(&mut a, "/profile daily_review=yes");
    let p = temp.path();
    let repo = Repo::open(p).unwrap();
    repo.save(&repo.read().unwrap(), &a, "Fixture").unwrap();
    drop(repo);
    assert_eq!(intent::outstanding(p, &a).unwrap().len(), 1);
    let mut session = Session::default();
    let (_, keys) = menu::route(&mut session, p, ":yesterday", "[tg:1:1]", || Ok(true)).unwrap();
    let done = &keys[0][0].1;
    menu::route(&mut session, p, done, "[tg:1:2]", || Ok(true)).unwrap();
    let updated = Repo::open(p).unwrap().read().unwrap();
    assert!(intent::outstanding(p, &updated).unwrap().is_empty());
    assert!(updated["data/completed.md"].contains(&yesterday.to_string()));
    assert!(!menu::friendly(&format!("Added {id} Label parcels")).contains(&id));
}
#[test]
fn delayed_notice_and_birthday() {
    let (_temp, mut a) = live_sample();
    go(
        &mut a,
        "/add C Session | allocation=pending weekends 75 | notice_days=1",
    );
    let d: NaiveDate = "2030-05-04".parse().unwrap();
    assert!(!calendar::due_question(
        rows(&a)[0],
        d - chrono::Duration::days(2)
    ));
    assert!(calendar::due_question(
        rows(&a)[0],
        d - chrono::Duration::days(1)
    ));
    go(&mut a, "/add P Rowan | date=2000-05-04 | effect=birthday");
    go(&mut a, "/profile smart_alerts=yes");
    let alerts = intent::alerts(_temp.path(), &a, d.and_hms_opt(10, 0, 0).unwrap()).unwrap();
    assert!(alerts.iter().any(|n| n.text.contains("Birthday")));
}

#[test]
fn short_queue_checks_present_availability_and_move_preserves_deadline() {
    let (tmp, mut a) = live_sample();
    let today = clock(&a).unwrap().date_naive();
    go(
        &mut a,
        &format!("/add T Quick sketch | estimate_min=5 | energy=low | due={today}"),
    );
    go(
        &mut a,
        "/add T Evening call | estimate_min=5 | energy=low | available_windows=17:00-19:00",
    );
    let p = tmp.path();
    let repo = Repo::open(p).unwrap();
    repo.save(&repo.read().unwrap(), &a, "Fixture").unwrap();
    drop(repo);
    let mut session = Session::default();
    let mut tap = |input: &str, n| {
        menu::route(&mut session, p, input, &format!("[tg:1:{n}]"), || Ok(true))
            .unwrap()
            .1
    };
    let keys = tap(":queue 5", 1);
    assert!(keys[0][0].0.contains("Quick sketch"));
    assert!(
        !keys
            .iter()
            .flatten()
            .any(|(name, _)| name.contains("Evening call"))
    );
    let item = tap(&keys[0][0].1, 2);
    let change = &item
        .iter()
        .flatten()
        .find(|(label, _)| label == "Move task")
        .unwrap()
        .1;
    let dates = tap(change, 3);
    tap(&dates[0][1].1, 4);
    let updated = Repo::open(p).unwrap().read().unwrap();
    let r = rows(&updated)[0];
    assert_eq!(r.f("work_date"), today.succ_opt().unwrap().to_string());
    assert_eq!(r.f("due"), today.to_string());
}

#[test]
fn refresh_questions_and_schedule_are_separate_and_restartable() {
    let (tmp, mut a) = live_sample();
    go(&mut a, "/profile Meals=varies, daily 12:00-12:30");
    go(
        &mut a,
        "/add C Museum class | allocation=pending weekends 75",
    );
    go(
        &mut a,
        "/add T Write notes | preferred_windows=after tea | estimate_min=10 | priority=P0",
    );
    let p = tmp.path();
    let repo = Repo::open(p).unwrap();
    repo.save(&repo.read().unwrap(), &a, "Fixture").unwrap();
    drop(repo);
    let tap = |input: &str, n| {
        menu::route(
            &mut Session::default(),
            p,
            input,
            &format!("[tg:1:{n}]"),
            || Ok(true),
        )
        .unwrap()
    };
    let (body, buttons) = tap("/reconsider", 1);
    assert!(body.contains("Questions · 3"), "{body}");
    assert!(!body.contains("Write notes") && !body.contains("planning risk"));
    assert!(buttons.iter().flatten().any(|(_, v)| v == ":questions"));
    let (day, _) = tap("/today", 2);
    let text = menu::friendly(&day);
    assert!(
        text.contains("📅") && text.contains("🔴 Write notes"),
        "{text}"
    );
    for s in [
        "Check preferred",
        "What exact",
        "Deferred",
        "How many days",
        "planning risk",
        "T-20",
    ] {
        assert!(!text.contains(s), "{text}")
    }
    let (first, buttons) = tap(":questions", 3);
    assert!(first.contains("Museum class") && !first.contains("Meals"));
    let button = |keys: menu::Keys, label: &str| {
        keys.into_iter()
            .flatten()
            .find(|(name, _)| name == label)
            .unwrap()
            .1
    };
    let old = button(buttons, "Tomorrow");
    let (second, buttons) = tap(&old, 4);
    assert!(second.contains("Meals"), "{second}");
    assert!(tap(&old, 5).0.contains("Plan changed"));
    let (third, buttons) = tap(&button(buttons, "No extra time"), 6);
    assert!(third.contains("Write notes"), "{third}");
    let (done, _) = tap(&button(buttons, "Afternoon"), 7);
    assert!(done.contains("No questions"), "{done}");
    assert!(tap(":questions", 8).0.contains("No questions"));
    let data = Repo::open(p).unwrap().read().unwrap();
    let profile = &data["data/profile.md"];
    assert!(profile.contains("varies"));
    assert!(
        constraints::Constraints::read(profile)
            .on(clock(&a).unwrap().date_naive())
            .any(|w| w == (720, 750))
    );
    assert_eq!(
        rows(&data)
            .iter()
            .find(|r| r.title == "Write notes")
            .unwrap()
            .f("preferred_windows"),
        "afternoon"
    );
}

#[test]
fn telegram_question_reservations_keep_source_notes() {
    let (tmp, mut a) = live_sample();
    go(&mut a, "/profile Recovery=needs downtime");
    let p = tmp.path();
    let repo = Repo::open(p).unwrap();
    repo.save(&repo.read().unwrap(), &a, "Fixture").unwrap();
    drop(repo);
    let mut s = Session::default();
    let mut tap = |input: &str| menu::route(&mut s, p, input, "", || Ok(true)).unwrap();
    let (_, buttons) = tap(":questions");
    tap(&buttons[0][0].1);
    let (done, _) = tap("daily 14:00-14:30");
    assert!(done.contains("No questions"), "{done}");
    let data = Repo::open(p).unwrap().read().unwrap();
    let p = &data["data/profile.md"];
    assert!(p.contains("needs downtime"));
    assert!(
        constraints::Constraints::read(p)
            .on(clock(&a).unwrap().date_naive())
            .any(|w| w == (840, 870))
    );
}

const TRIP: &str = "soft 10; step 10 10:30-12:00 Prepare; wait 5 11:00-11:45 Collect badge; drive 11:05-11:45 11:05 15/20/25,11:30 25/35/45; stop 15 Cafe";
#[test]
fn trip_segments_reserve_capacity_and_change_only_one_day() {
    let (_, mut a) = live_sample();
    let today = clock(&a).unwrap().date_naive();
    let day = today.succ_opt().unwrap();
    go(
        &mut a,
        &format!(
            "/add C Lecture | date={day} | repeats=daily | start=12:00 | end=13:00 | journey={TRIP}"
        ),
    );
    let id = rows(&a)[0].id.to_owned();
    go(&mut a, "/add S Space podcast | alongside=audio 10");
    go(&mut a, "/add S Read invitations | alongside=waiting 5");
    go(
        &mut a,
        "/add T Sort exhibits | estimate_min=50 | available_windows=11:00-12:00",
    );
    let mut plan = go(&mut a, "/preview tomorrow");
    assert!(
        plan.contains("11:15-11:35")
            && plan.contains("Cafe only if there by 11:35")
            && plan.contains("11:00-11:10"),
        "{plan}"
    );
    assert!(
        plan.contains("hands-free audio: Space podcast")
            && plan.contains("while free: Read invitations")
    );
    assert!(!plan.contains(" Sort exhibits\n"));
    let rendered = menu::friendly(&menu::schedule_page(&a, &plan).0);
    assert!(
        !rendered.contains(&id)
            && rendered.contains("Drive to Lecture")
            && rendered.contains("Optional · Cafe"),
        "{rendered}"
    );
    go(&mut a, &format!("/depart {id} {day} 11:34"));
    plan = go(&mut a, "/preview tomorrow");
    assert!(
        plan.contains("late arrival")
            && plan.contains("ETA 12:09")
            && plan.contains("go directly")
            && !plan.contains("Cafe")
            && !plan.contains("Prepare"),
        "{plan}"
    );
    assert!(plan.contains("12:00-13:00"));
    assert!(go(&mut a, &format!("/preview {}", day.succ_opt().unwrap())).contains("Cafe"));
    go(&mut a, &format!("/depart {id} {day} clear"));
    assert!(go(&mut a, "/preview tomorrow").contains("Cafe"));
    go(
        &mut a,
        &format!("/edit {id} journey {}", TRIP.replace("soft", "hard")),
    );
    go(&mut a, &format!("/depart {id} {day} 11:34"));
    assert!(go(&mut a, "/preview tomorrow").contains("Travel conflict"));
}
#[test]
fn journey_validation_and_learning_are_scoped() {
    let (_, mut a) = live_sample();
    for input in [
        "/add T Wrong | journey=soft 10; drive 11:00-11:10 11:00 5/10/15",
        "/add C Wrong | start=12:00 | journey=hard 0; drive 11:00-11:15 11:00 30/25/35",
        "/add S Wrong | alongside=typing 5",
        "/add C Wrong | journey=hard 0; drive 11:00-11:15 11:00 20/25/30",
    ] {
        assert!(command(&mut a, input).is_err(), "{input}")
    }
    let day = clock(&a).unwrap().date_naive();
    go(
        &mut a,
        &format!(
            "/add C Talk | date=2010-01-01 | repeats=daily | start=12:00 | end=13:00 | journey={TRIP}"
        ),
    );
    let id = rows(&a)[0].id.to_owned();
    for (i, n) in [25, 28, 45].iter().enumerate() {
        let date = day - chrono::Duration::days(i as i64 + 1);
        let input = format!("/travel {id} {date} 11:12 {n}");
        go(&mut a, &input);
        assert!(command(&mut a, &input).is_err());
    }
    let plan = go(&mut a, "/preview tomorrow");
    assert!(plan.contains("15/28/45 min (learned)"), "{plan}");
    let next = day.succ_opt().unwrap();
    go(&mut a, &format!("/depart {id} {next} 11:33"));
    assert!(go(&mut a, "/preview tomorrow").contains("25/35/45 min"));
    assert!(command(&mut a, &format!("/travel {id} {next} 11:12 30")).is_err());
}

#[test]
fn hard_cutoff_and_compatible_ideas() {
    let (_, mut a) = live_sample();
    go(
        &mut a,
        "/add T Submit entry | priority=P0 | due=2010-01-01 | deadline_policy=hard",
    );
    go(
        &mut a,
        "/add T Return supplies | priority=P1 | due=2010-01-01 | deadline_policy=soft",
    );
    go(&mut a, "/add S Audio essay | alongside=audio 10");
    go(&mut a, "/add S Check post | alongside=waiting 5");
    go(
        &mut a,
        "/add T Sweep porch | estimate_min=20 | allows=audio",
    );
    let plan = go(&mut a, "/preview tomorrow");
    let slots = plan
        .lines()
        .filter(|l| rolling::block(l).is_some())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        slots.contains("Return supplies") && !slots.contains("Submit entry"),
        "{plan}"
    );
    assert!(
        slots.contains("Sweep porch · optional hands-free audio: Audio essay")
            && !slots.contains("Check post"),
        "{plan}"
    );
    assert!(
        !schedule::recommend(&a, "60")
            .unwrap()
            .contains("Submit entry")
    );
}

#[test]
fn trip_review_is_explicit_and_undoable() {
    let (tmp, mut a) = live_sample();
    let day = clock(&a).unwrap().date_naive().pred_opt().unwrap();
    go(
        &mut a,
        &format!("/add C Talk | date={day} | start=12:00 | end=13:00 | journey={TRIP}"),
    );
    let id = rows(&a)[0].id.to_owned();
    a.insert(format!("schedule/{day}.md"),format!("11:15-11:35 {id}@{day}-drive Drive to Talk\n11:35-11:50 {id}@{day}-stop Optional\n12:00-13:00 {id}@{day}-01 Talk"));
    let p = tmp.path();
    let repo = Repo::open(p).unwrap();
    repo.save(&repo.read().unwrap(), &a, "Fixture").unwrap();
    drop(repo);
    let mut user = Session::default();
    let mut tap = |input: &str| menu::route(&mut user, p, input, "", || Ok(true)).unwrap();
    let (prompt, keys) = tap(":yesterday");
    assert!(prompt.contains("11:15"), "{prompt}");
    let key = &keys
        .iter()
        .flatten()
        .find(|(name, _)| name == "30 min")
        .unwrap()
        .1;
    tap(key);
    let data = Repo::open(p).unwrap().read().unwrap();
    assert!(intent::outstanding(p, &data).unwrap().is_empty());
    assert!(data["data/travel.md"].contains("11:15 30"));
    tap("/undo");
    tap("/confirm");
    let data = Repo::open(p).unwrap().read().unwrap();
    assert_eq!(intent::outstanding(p, &data).unwrap().len(), 1);
}

#[test]
fn early_trip_without_wake_time_and_fixed_conflicts() {
    let (_, mut a) = live_sample();
    go(&mut a, "/profile Typical wake time=");
    let next = clock(&a).unwrap().date_naive().succ_opt().unwrap();
    go(
        &mut a,
        &format!(
            "/add C Ferry | date={next} | start=08:00 | end=09:00 | journey=hard 10; drive 07:00-07:45 07:00 15/20/35"
        ),
    );
    let plan = go(&mut a, "/preview tomorrow");
    assert!(plan.contains("07:25-07:45"), "{plan}");
    go(&mut a, "/profile Typical wake time=07:30");
    let plan = go(&mut a, "/preview tomorrow");
    assert!(plan.contains("Travel conflict") && !plan.contains("Drive to Ferry"));
    go(&mut a, "/profile Typical wake time=06:00");
    go(
        &mut a,
        &format!("/add C Phone call | date={next} | start=07:20 | end=07:40"),
    );
    let plan = go(&mut a, "/preview tomorrow");
    assert!(plan.contains("Travel conflict") && plan.contains("Phone call"));
}

#[test]
fn confirmed_assignment_continues_with_relevant_questions() {
    let (tmp, mut a) = live_sample();
    let day = clock(&a).unwrap().date_naive();
    go(
        &mut a,
        "/add C Studio class | allocation=pending daily 45 | notice_days=0",
    );
    go(
        &mut a,
        "/profile Commute or travel constraints=leave by 08:20 weekdays",
    );
    let id = rows(&a)[0].id.to_owned();
    let p = tmp.path();
    let repo = Repo::open(p).unwrap();
    repo.save(&repo.read().unwrap(), &a, "Fixture").unwrap();
    drop(repo);
    let mut user = Session::default();
    let mut tap = |input: &str| menu::route(&mut user, p, input, "", || Ok(true)).unwrap();
    assert!(tap(":questions").0.contains("organizer"));
    tap(&format!(
        "/propose-calendar {id} occurrence {day} 14:00-14:45"
    ));
    let next = tap("/confirm").0;
    assert!(
        next.contains("Assignment saved")
            && next.contains("08:20")
            && next.contains("already included"),
        "{next}"
    );
}

#[test]
fn changing_model_focus_keeps_equal_peers_but_yields_to_a_deadline() {
    for level in ["P1", "P2"] {
        let (_, mut a) = live_sample();
        let first = clock(&a).unwrap().date_naive();
        let day = first.succ_opt().unwrap();
        for title in [
            "Prepare exhibit",
            "Outline lecture",
            "Catalogue books",
            "Sort donations",
        ] {
            go(
                &mut a,
                &format!(
                    "/add T {title} | priority={level} | earliest_start={day} | estimate_min=60 | available_windows=13:00-15:30"
                ),
            );
        }
        let initial = rolling::Timeline::build(&a, &planning::Advice::default()).unwrap();
        let slots = initial.slots();
        assert_eq!(
            slots
                .values()
                .flatten()
                .filter(|(d, _, _)| *d == day)
                .count(),
            2
        );
        let next = rows(&a)
            .into_iter()
            .filter(|r| slots[r.id][0].0 > day)
            .map(|r| r.id.to_owned())
            .collect::<Vec<_>>();
        let mut advice = planning::Advice::default();
        advice
            .apply(&a, first, &json!({"focus":next,"adjust":[]}).to_string())
            .unwrap();
        let fresh = rolling::Timeline::build(&a, &advice).unwrap();
        assert_ne!(fresh.days[1], initial.days[1]);
        advice.anchors = slots;
        let kept = rolling::Timeline::build(&a, &advice).unwrap();
        assert_eq!(kept.days[1], initial.days[1]);
        go(
            &mut a,
            &format!(
                "/add T File grant | priority=P0 | due={day} | earliest_start={day} | estimate_min=60 | available_windows=13:00-15:30"
            ),
        );
        let urgent = rolling::Timeline::build(&a, &advice).unwrap();
        assert!(urgent.days[1].contains("File grant"), "{}", urgent.days[1]);
    }
}

#[test]
fn new_reservation_displaces_only_the_conflicting_peer() {
    let (_, mut a) = live_sample();
    let day = clock(&a).unwrap().date_naive().succ_opt().unwrap();
    for title in ["Hang pictures", "Catalogue frames"] {
        go(
            &mut a,
            &format!(
                "/add T {title} | priority=P1 | estimate_min=30 | earliest_start={day} | available_windows=13:00-17:00"
            ),
        );
    }
    let first = rolling::Timeline::build(&a, &planning::Advice::default()).unwrap();
    let mut advice = planning::Advice::default();
    advice.anchors = first.slots();
    let mut peers = advice
        .anchors
        .iter()
        .map(|(k, v)| (v[0].1, k.clone()))
        .collect::<Vec<_>>();
    peers.sort();
    let (start, blocked) = peers[0].clone();
    let (_, kept) = peers[1].clone();
    go(
        &mut a,
        &format!(
            "/add C Delivery | date={day} | start={} | end={}",
            schedule::time(start),
            schedule::time(start + 30)
        ),
    );
    let updated = rolling::Timeline::build(&a, &advice).unwrap().slots();
    assert_eq!(updated[&kept], advice.anchors[&kept]);
    assert_ne!(updated[&blocked], advice.anchors[&blocked]);
}
