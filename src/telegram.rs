use super::*;
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
fn pulse(
    cancelled: std::sync::mpsc::Receiver<()>,
    interval: Duration,
    mut send: impl FnMut() -> bool,
) {
    use std::sync::mpsc::{RecvTimeoutError, TryRecvError};
    while cancelled.try_recv() == Err(TryRecvError::Empty) && send() {
        if cancelled.recv_timeout(interval) != Err(RecvTimeoutError::Timeout) {
            break;
        }
    }
}
type Sessions = Arc<Mutex<HashMap<i64, (i64, Session)>>>;
pub fn final_answer(a: &Files, input: &str, reply: &str) -> String {
    let q = input.to_lowercase();
    let text = reply.to_lowercase();
    if ["decided against", "never mind", "forget it"]
        .iter()
        .any(|s| q.contains(s))
    {
        return "Nothing saved.".into();
    }
    let broad = [
        "review", "list", "schedule", "plan", "today", "tomorrow", "week", "month", "preview",
        "compare", "summary",
    ]
    .iter()
    .any(|s| q.split(|c: char| !c.is_alphanumeric()).any(|w| w == *s));
    let mentions = rows(a)
        .into_iter()
        .filter(|r| {
            text.contains(&r.id.to_lowercase())
                || (r.title.len() > 4 && text.contains(&r.title.to_lowercase()))
        })
        .count();
    let private_text = rows(a).into_iter().any(|r| {
        ["notes", "blocked_by"].iter().any(|key| {
            let value = r.f(key).to_lowercase();
            value.len() >= 8 && text.contains(&value) && !q.contains(&value)
        })
    });
    if private_text
        || [
            "tool_calls",
            "<think",
            "</think",
            "planner data",
            "current request:",
            "## records",
            "- notes:",
            "- status:",
            "role\":",
            "/confirm or /cancel",
        ]
        .iter()
        .any(|s| text.contains(s))
        || (!broad && mentions > 2)
    {
        return "I withheld a reply containing extra planner details. Ask for a specific item or use /now, /today or /list.".into();
    }
    reply.into()
}
#[derive(Default)]
struct Signals {
    jobs: Mutex<Vec<thread::Thread>>,
    delivery: Mutex<Option<thread::Thread>>,
}
impl Signals {
    fn send(&self) {
        if let Some(worker) = self.delivery.lock().unwrap().as_ref() {
            worker.unpark()
        }
    }
    fn work(&self) {
        for worker in self.jobs.lock().unwrap().iter() {
            worker.unpark()
        }
    }
}
struct Bot {
    signals: Arc<Signals>,
    http: ureq::Agent,
    home: PathBuf,
    db: Connection,
    token: String,
    sessions: Sessions,
}
fn verified(event: &Value) -> Option<(i64, &str)> {
    let m = &event["message"];
    let id = m["from"]["id"].as_i64()?;
    if id <= 0
        || m["chat"]["type"] != "private"
        || m["chat"]["id"] != id
        || m["from"]["is_bot"] != false
        || !m["forward_origin"].is_null()
        || !m["via_bot"].is_null()
    {
        return None;
    }
    Some((id, m["text"].as_str()?.trim()))
}
impl Bot {
    fn account(&self, id: i64) -> Result<Option<(PathBuf, i64)>> {
        Ok(self
            .db
            .query_row(
                "SELECT path,revision FROM accounts WHERE id=? AND active=1",
                [id],
                |r| Ok((PathBuf::from(r.get::<_, String>(0)?), r.get(1)?)),
            )
            .optional()?)
    }
    fn call(&self, name: &str, payload: Value) -> Result<Value> {
        #[cfg(test)]
        assert!(!self.token.is_empty(), "Unexpected Telegram call {name}");
        let url = format!("https://api.telegram.org/bot{}/{name}", self.token);
        let result: Value = self
            .http
            .post(url)
            .config()
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(45)))
            .build()
            .send_json(payload)
            .map_err(|err| match err {
                ureq::Error::HostNotFound => "retry:10",
                ureq::Error::Io(ref e) if e.kind() == std::io::ErrorKind::ConnectionRefused => {
                    "retry:10"
                }
                _ => "Telegram unavailable",
            })?
            .body_mut()
            .read_json()
            .map_err(|_| "Telegram response unavailable")?;
        if result["ok"] != true {
            if let Some(429 | 500..=599) = result["error_code"].as_u64() {
                return fail(format!(
                    "retry:{}",
                    result["parameters"]["retry_after"]
                        .as_u64()
                        .unwrap_or(10)
                        .clamp(1, 86400)
                ));
            }
            return fail("Telegram rejected request");
        }
        Ok(result["result"].clone())
    }
    fn buttons(&self, id: i64, rev: i64, msg: &str, uid: i64) -> Result<Value> {
        let layout = self
            .db
            .query_row(
                "SELECT layout FROM deliveries WHERE uid=? AND id=? AND revision=?",
                params![uid, id, rev],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten();
        let keys: menu::Keys = if let Some(raw) = layout {
            serde_json::from_str(&raw)?
        } else if msg.contains("/confirm or /cancel") {
            vec![vec![
                ("Confirm".into(), "/confirm".into()),
                ("Cancel".into(), "/cancel".into()),
            ]]
        } else {
            menu::home()
        };
        let mut buttons = vec![];
        for row in keys {
            let mut items = vec![];
            for (name, cmd) in row {
                let cmd = if matches!(cmd.as_str(), "/confirm" | "/cancel") {
                    format!("{cmd}@{uid}")
                } else {
                    cmd
                };
                let token:String=self.db.query_row("INSERT INTO buttons VALUES(lower(hex(randomblob(16))),?,?,?,unixepoch()+600) RETURNING token",params![id,rev,cmd],|r|r.get(0))?;
                items.push(json!({"text":menu::button(&name),"callback_data":token}));
            }
            buttons.push(items)
        }
        Ok(json!({"inline_keyboard":buttons}))
    }
    fn callback(&self, cb: &Value) -> Result<Option<Value>> {
        let Some(id) = cb["from"]["id"].as_i64() else {
            return Ok(None);
        };
        if cb["from"]["is_bot"] != false
            || cb["message"]["chat"]["type"] != "private"
            || cb["message"]["chat"]["id"] != id
        {
            return Ok(None);
        }
        let Some((_, rev)) = self.account(id)? else {
            return Ok(None);
        };
        let Some(token) = cb["data"].as_str() else {
            return Ok(None);
        };
        let cmd:Option<String>=self.db.query_row("DELETE FROM buttons WHERE token=? AND id=? AND revision=? AND expires>unixepoch() RETURNING command",params![token,id,rev],|r|r.get(0)).optional()?;
        Ok(cmd.map(|c|json!({"message":{"from":cb["from"],"chat":cb["message"]["chat"],"date":chrono::Utc::now().timestamp(),"text":c}})))
    }
    fn send(&self, uid: i64, id: i64, revision: i64, msg: &str) -> Result<()> {
        let text: Vec<_> = menu::friendly(msg).chars().collect();
        let sent = self.db.query_row(
            "SELECT sent_chunks FROM deliveries WHERE uid=?",
            [uid],
            |r| r.get::<_, u32>(0),
        )?;
        for (index, chunk) in text.chunks(2000).enumerate().skip(sent as usize) {
            if self.account(id)?.is_none_or(|(_, rev)| rev != revision) {
                return fail("Approval changed");
            }
            let mut payload = json!({"chat_id":id,"text":chunk.iter().collect::<String>(),"protect_content":true,"link_preview_options":{"is_disabled":true}});
            if (index + 1) * 2000 >= text.len() {
                payload["reply_markup"] = self.buttons(id, revision, msg, uid)?;
            }
            let origin: Option<i64> = self
                .db
                .query_row(
                    "SELECT mid FROM navigation WHERE uid=? AND id=? AND revision=?",
                    params![uid, id, revision],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(mid) = origin.filter(|_| text.len() <= 2000) {
                let mut edit = payload.clone();
                edit["message_id"] = json!(mid);
                edit.as_object_mut().unwrap().remove("protect_content");
                if self.call("editMessageText", edit).is_err() {
                    self.call("sendMessage", payload)?;
                }
            } else {
                self.call("sendMessage", payload)?;
            }
            self.db.execute(
                "UPDATE deliveries SET sent_chunks=sent_chunks+1 WHERE uid=?",
                [uid],
            )?;
        }
        Ok(())
    }
    fn enqueue(&self, event: &Value) -> Result<()> {
        let update = event["update_id"].as_i64().ok_or("Bad update")?;
        let cb = &event["callback_query"];
        let mut mapped = self.callback(cb)?;
        let expired = mapped.is_none();
        if expired && cb["data"].is_string() {
            let refresh = json!({"message":{"from":cb["from"],"chat":cb["message"]["chat"],"date":chrono::Utc::now().timestamp(),"text":"/menu"}});
            if let Some((id, _)) = verified(&refresh)
                && self.account(id)?.is_some()
            {
                mapped = Some(refresh)
            }
        }
        if let Some((id, text)) = verified(mapped.as_ref().unwrap_or(event)) {
            if let Some((_, rev)) = self.account(id)? {
                let stamp = mapped.as_ref().unwrap_or(event)["message"]["date"]
                    .as_i64()
                    .unwrap_or(0);
                if !expired
                    && let Some(mid) = cb["message"]["message_id"].as_i64()
                    && matches!(
                        text.split_whitespace().next(),
                        Some(
                            ":plan"
                                | ":tasks"
                                | ":people"
                                | ":reminders"
                                | ":settings"
                                | ":options"
                                | ":queue"
                                | ":list"
                                | ":review"
                                | ":capture"
                                | ":adjust"
                                | "/menu"
                        )
                    )
                    && cb["message"]["text"].as_str().is_some_and(|s| {
                        [
                            "NudgePal.",
                            "Planning",
                            "My tasks",
                            "👥 People",
                            "🔔 Choose",
                            "Settings",
                            "What suits",
                            "Review",
                            "Capture locally",
                            "What changed",
                        ]
                        .iter()
                        .any(|title| s.starts_with(title))
                            || s.contains("matching items. Select one.")
                            || s.contains("before flexible work and buffers")
                    })
                {
                    self.db.execute(
                        "INSERT OR IGNORE INTO navigation VALUES(?,?,?,?,unixepoch())",
                        params![update, id, rev, mid],
                    )?;
                }
                self.db.execute("INSERT OR IGNORE INTO jobs(uid,id,revision,stamp,body) SELECT ?,?,?,?,? WHERE NOT EXISTS(SELECT 1 FROM deliveries WHERE uid=?)",params![update,id,rev,stamp,text,update])?;
                self.signals.work();
            } else if text == "/start" {
                self.db
                    .execute("INSERT OR IGNORE INTO requests VALUES(?)", [id])?;
            }
        }
        self.db.execute(
            "INSERT OR REPLACE INTO cursor VALUES(1,?,unixepoch())",
            [update + 1],
        )?;
        if let Some(q) = cb["id"].as_str() {
            let mut payload = json!({"callback_query_id":q});
            if expired {
                payload["text"] = json!("This button expired. Refreshing the menu.")
            }
            let _ = self.call("answerCallbackQuery", payload);
        }
        Ok(())
    }
    fn work(&self) -> Result<bool> {
        // Claim one account at a time. Other workers can serve different accounts.
        let job=self.db.query_row("UPDATE jobs SET busy=1 WHERE uid=(
          SELECT j.uid FROM jobs j WHERE NOT EXISTS(SELECT 1 FROM jobs b WHERE b.id=j.id AND b.busy=1)
          ORDER BY j.uid LIMIT 1) RETURNING uid,id,revision,stamp,body",[],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?,r.get::<_,i64>(3)?,r.get::<_,String>(4)?))).optional()?;
        let Some((update, id, rev, stamp, text)) = job else {
            return Ok(false);
        };
        let result = (|| -> Result<()> {
            if let Some((path, current)) = self.account(id)?
                && current == rev
            {
                let mut session = self
                    .sessions
                    .lock()
                    .unwrap()
                    .remove(&id)
                    .filter(|(v, _)| *v == rev)
                    .map(|(_, s)| s)
                    .unwrap_or_default();
                let age = chrono::Utc::now().timestamp() - stamp;
                let mut keys = menu::home();
                let reply = if age > 900 && !text.starts_with("/inbox ") {
                    "Old request expired. Choose an action.".into()
                } else {
                    let (cmd, proposal) = text
                        .split_once('@')
                        .filter(|(c, _)| matches!(*c, "/confirm" | "/cancel"))
                        .map_or((text.as_str(), None), |(cmd, uid)| (cmd, Some(uid)));
                    if let Some(uid) = proposal
                        && uid
                            .parse::<i64>()
                            .ok()
                            .is_none_or(|id| Some(id) != session.proposal_id)
                    {
                        "That proposal expired. Check the latest request.".into()
                    } else {
                        let receipt = format!("[tg:{id}:{update}]");
                        let authorized = || Ok(self.account(id)?.is_some_and(|(_, v)| v == rev));
                        let (_finished, cancelled) = std::sync::mpsc::channel::<()>();
                        if !self.token.is_empty()
                            && (matches!(cmd, "/reconsider" | "/rebuild")
                                || cmd == "/constraints review"
                                || !cmd.starts_with([':', '/'])
                                || planning::is_request(cmd))
                            && let Ok(sender) = self.worker()
                        {
                            thread::spawn(move || {
                                pulse(cancelled, Duration::from_secs(4), || {
                                    matches!(sender.account(id),Ok(Some((_,current))) if current==rev)
                                        && sender
                                            .call(
                                                "sendChatAction",
                                                json!({"chat_id":id,"action":"typing"}),
                                            )
                                            .is_ok()
                                })
                            });
                        }
                        match menu::route(&mut session,&path,cmd,&receipt,authorized){
                            Ok((reply,layout))=>{keys=layout;reply},
                            Err(err)=>match err.to_string().as_str(){
                                agent::OFFLINE=>agent::OFFLINE.into(),
                                agent::SETUP=>agent::SETUP.into(),
                                "No pending decision"=>"No pending decision. Send the request again.".into(),
                                "Pause the running activity first"=>"Pause the running activity first.".into(),
                                "Confirm or cancel the pending decision first"=>"Confirm or cancel the pending change first.".into(),
                                "Clear the previous weekly assignment first"=>"This week already has an assignment. Clear that date first from My tasks > Calendar > Set one date using YYYY-MM-DD clear.".into(),
                                "Invalid occurrence override"|"Select a flexible work date"|"Use an untimed calendar item and a valid allocation"=>"Check the date and duration in My tasks > Calendar. No change saved.".into(),
                                "Stale action"|"Expired review"=>"This plan changed. Please open the latest item.".into(),
                                "Invalid journey"|"Journey needs a timed appointment"=>"Open a timed appointment and check the departure window and drive estimates.".into(),
                                "Invalid companion"=>"Use a minimum of 1 to 720 minutes for this idea.".into(),
                                "Check travel date and departure"|"Invalid departure"|"Invalid duration"=>"Check the event date, departure time and actual driving minutes.".into(),
                                "Already recorded"=>"This drive has already been recorded.".into(),
                                "Dependency cycle"=>"Planning stopped. Check tasks for circular dependencies.".into(),
                                "Calendar time ambiguous or missing at clock change"=>"Check event hours at the clock change.".into(),
                                _ if planning::is_request(cmd)=>"Unable to build this view. Check Calendar and try again, or use the local terminal for details.".into(),
                                _=>"Invalid input or unavailable action. Choose an option to try again.".into()
                            }
                        }
                    }
                };
                if reply.ends_with("/confirm or /cancel") && session.pending.is_some() {
                    session.proposal_id = Some(update)
                }
                if session.pending.is_none() {
                    session.proposal_id = None
                }
                if self.account(id)?.is_some_and(|(_, v)| v == rev) {
                    if reply.contains("/confirm or /cancel")
                        || matches!(text.as_str(), "/confirm" | "/cancel")
                    {
                        self.db.execute(
                            "DELETE FROM buttons WHERE id=? AND (command LIKE '/confirm@%' OR command LIKE '/cancel@%')",
                            [id],
                        )?;
                    }
                    self.sessions.lock().unwrap().insert(id, (rev, session));
                    self.db.execute("INSERT OR IGNORE INTO deliveries(uid,id,revision,body,status,layout) VALUES(?,?,?,?,'ready',?)",params![update,id,rev,reply,serde_json::to_string(&keys)?])?;
                }
            }
            Ok(())
        })();
        if result.is_ok() {
            self.db.execute("DELETE FROM jobs WHERE uid=?", [update])?;
        } else {
            self.db
                .execute("UPDATE jobs SET busy=0 WHERE uid=?", [update])?;
        }
        result?;
        self.signals.send();
        Ok(true)
    }
    fn worker(&self) -> Result<Self> {
        Ok(Self {
            home: self.home.clone(),
            token: self.token.clone(),
            db: database(&self.home)?,
            sessions: self.sessions.clone(),
            signals: self.signals.clone(),
            http: self.http.clone(),
        })
    }
    fn background(&self) -> Result<()> {
        self.db.execute_batch(
            "UPDATE deliveries SET status='uncertain' WHERE status='sending'; UPDATE jobs SET busy=0; DELETE FROM jobs WHERE uid IN (SELECT uid FROM deliveries);",
        )?;
        let workers = env::var("NUDGEPAL_WORKERS")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(2)
            .clamp(1, 8);
        for _ in 0..workers {
            let bot = self.worker()?;
            thread::spawn(move || {
                bot.signals.jobs.lock().unwrap().push(thread::current());
                loop {
                    match bot.work() {
                        Ok(true) => continue,
                        Ok(false) => (),
                        Err(_) => eprintln!("Job interrupted"),
                    }
                    thread::park_timeout(Duration::from_secs(2));
                }
            });
        }
        let delivery = self.worker()?;
        thread::spawn(move || {
            *delivery.signals.delivery.lock().unwrap() = Some(thread::current());
            loop {
                if delivery.flush().is_err() {
                    eprintln!("Delivery interrupted")
                }
                thread::park_timeout(Duration::from_secs(1))
            }
        });
        {
            let forecasts = self.worker()?;
            thread::spawn(move || {
                loop {
                    if forecasts.refresh().is_err() {
                        eprintln!("Forecast refresh interrupted")
                    }
                    thread::sleep(Duration::from_secs(60));
                }
            });
        }
        let reminders = self.worker()?;
        thread::spawn(move || {
            loop {
                if reminders.reminders().is_err() {
                    eprintln!("Reminder check interrupted")
                }
                thread::sleep(Duration::from_secs(45))
            }
        });
        Ok(())
    }
    #[cfg(test)]
    fn process(&self, event: &Value) -> Result<()> {
        self.enqueue(event)?;
        self.work()?;
        Ok(())
    }
    fn flush(&self) -> Result<()> {
        self.db.execute("DELETE FROM deliveries WHERE (expires>0 AND expires<=unixepoch()) OR NOT EXISTS(SELECT 1 FROM accounts a WHERE a.id=deliveries.id AND a.active=1 AND a.revision=deliveries.revision)",[])?;
        let mut q=self.db.prepare("SELECT uid,id,revision,body FROM deliveries WHERE status='ready' AND retry_at<=unixepoch() ORDER BY uid LIMIT 32")?;
        let jobs = q
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get::<_, String>(3)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (uid, id, rev, mut body) in jobs {
            let version: Option<Vec<u8>> =
                self.db
                    .query_row("SELECT source FROM deliveries WHERE uid=?", [uid], |r| {
                        r.get(0)
                    })?;
            if let Some(version) = version {
                let Some((path, _)) = self.account(id)? else {
                    continue;
                };
                let Ok(repo) = Repo::open(&path) else {
                    continue;
                };
                let data = repo.read()?;
                drop(repo);
                if version != planning::revision(&data) {
                    let now = clock(&data)?.naive_local();
                    let replacement = intent::alerts(&path, &data, now)?
                        .into_iter()
                        .find(|alert| alert.text == body);
                    if let Some(alert) = replacement {
                        body = alert.text;
                        self.db.execute(
                            "UPDATE deliveries SET layout=?,source=? WHERE uid=?",
                            params![
                                serde_json::to_string(&alert.buttons)?,
                                planning::revision(&data).to_vec(),
                                uid
                            ],
                        )?;
                    } else {
                        self.db
                            .execute("DELETE FROM deliveries WHERE uid=?", [uid])?;
                        continue;
                    }
                }
            }
            if self.db.execute("UPDATE deliveries SET status='sending', attempts=attempts+1 WHERE uid=? AND status='ready'",[uid])?==0{continue}
            match self.send(uid, id, rev, &body) {
                Ok(()) => {
                    self.db
                        .execute("DELETE FROM deliveries WHERE uid=?", [uid])?;
                }
                Err(e) => {
                    self.retry(uid, &e.to_string())?;
                }
            }
        }
        Ok(())
    }
    fn retry(&self, uid: i64, error: &str) -> Result<()> {
        if let Some(delay) = error
            .strip_prefix("retry:")
            .and_then(|v| v.parse::<i64>().ok())
        && self.db.execute("UPDATE deliveries SET status='ready',retry_at=unixepoch()+max(?,5*(1<<attempts)) WHERE uid=? AND attempts<5",params![delay,uid])?==1{return Ok(())}
        self.db.execute(
            "UPDATE deliveries SET status='uncertain' WHERE uid=?",
            [uid],
        )?;
        eprintln!("Review delivery {uid} using accounts deliveries");
        Ok(())
    }
    fn notify(
        &self,
        id: i64,
        rev: i64,
        key: &str,
        stamp: &str,
        body: &str,
        ttl: i64,
    ) -> Result<()> {
        let tx = self.db.unchecked_transaction()?;
        if tx.execute(
            "INSERT OR IGNORE INTO sent VALUES(?,?,?,?)",
            params![id, rev, key, stamp],
        )? == 1
        {
            tx.execute("INSERT INTO deliveries(uid,id,revision,body,status,expires) VALUES(-abs(random()),?,?,?,'ready',unixepoch()+?)",params![id,rev,body,ttl])?;
        }
        tx.commit()?;
        self.signals.send();
        Ok(())
    }
    fn refresh(&self) -> Result<()> {
        let ids = self
            .db
            .prepare("SELECT id FROM accounts WHERE active=1")?
            .query_map([], |r| r.get::<_, i64>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for id in ids {
            let Some((path, revision)) = self.account(id)? else {
                continue;
            };
            let Ok(repo) = Repo::open(&path) else {
                continue;
            };
            let Ok(mut data) = repo.read() else { continue };
            drop(repo);
            if self.account(id)? == Some((path.clone(), revision)) {
                let _ = planning::today(&path, &data);
                if planning::automatic() && env::var_os("NUDGEPAL_MODEL").is_some() {
                    let _ = agent::ask(&path, &mut data, "/horizon", "", true);
                }
            }
        }
        Ok(())
    }
    fn reminders(&self) -> Result<()> {
        use chrono::Timelike;
        let ids = self
            .db
            .prepare("SELECT id FROM accounts WHERE active=1")?
            .query_map([], |r| r.get::<_, i64>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for id in ids {
            let Some((path, rev)) = self.account(id)? else {
                continue;
            };
            let Ok(repo) = Repo::open(&path) else {
                continue;
            };
            let Ok(a) = repo.read() else { continue };
            drop(repo);
            let Ok(now) = clock(&a) else { continue };
            let hour = now.format("%H").to_string().parse::<u32>()?;
            let profile = a.get("data/profile.md").map(String::as_str).unwrap_or("");
            let start = field(profile, "notify_from").parse::<u32>().unwrap_or(8);
            let end = field(profile, "notify_until")
                .parse::<u32>()
                .unwrap_or(22)
                .min(24);
            if !(start..end).contains(&hour) {
                continue;
            }
            let day = now.date_naive();
            for alert in intent::alerts(&path, &a, now.naive_local()).unwrap_or_default() {
                let tx = self.db.unchecked_transaction()?;
                let stamp = day.to_string();
                let key = format!("smart:{}", alert.key);
                if tx.execute(
                    "INSERT OR IGNORE INTO sent VALUES(?,?,?,?)",
                    params![id, rev, key, stamp],
                )? == 1
                {
                    let ttl = ((end - hour) * 3600 - now.minute() * 60 - now.second()).min(900);
                    tx.execute("INSERT INTO deliveries(uid,id,revision,body,status,expires,layout,source) VALUES(-abs(random()),?,?,?,'ready',unixepoch()+?,?,?)",params![id,rev,alert.text,ttl,serde_json::to_string(&alert.buttons)?,planning::revision(&a).to_vec()])?;
                    tx.commit()?;
                    self.signals.send();
                }
            }
            let mut notices = Vec::new();
            for (key, cmd) in [
                ("morning", "/today"),
                ("evening", "/review"),
                ("weekly", "/review"),
            ] {
                use chrono::Datelike;
                if key == "weekly" && day.weekday() != chrono::Weekday::Sun {
                    continue;
                }
                let at = field(profile, key);
                if at.is_empty() {
                    continue;
                }
                let stamp = format!("{day} {at}");
                if let Ok(t) = chrono::NaiveDateTime::parse_from_str(&stamp, "%Y-%m-%d %H:%M")
                    && (0..300).contains(&(now.naive_local() - t).num_seconds())
                {
                    let mut snapshot = a.clone();
                    let message = if cmd == "/today" {
                        menu::schedule_page(&a, &planning::today(&path, &a)?).0
                    } else {
                        command(&mut snapshot, cmd)?
                    };
                    notices.push((key.to_owned(), stamp, message));
                }
            }
            if field(profile, "notify_blocks") == "yes"
                && let Ok(schedule) = planning::today(&path, &a)
            {
                for line in schedule.lines() {
                    if rolling::block(line).is_some_and(|(_, _, key)| journey::segment(key)) {
                        continue;
                    }
                    let line = line.trim_start_matches("[locked] ");
                    let Some(at) = line.get(..5) else { continue };
                    if line.as_bytes().get(5) != Some(&b'-') {
                        continue;
                    }
                    let stamp = format!("{day} {at}");
                    if let Ok(t) = chrono::NaiveDateTime::parse_from_str(&stamp, "%Y-%m-%d %H:%M")
                        && (0..300).contains(&(now.naive_local() - t).num_seconds())
                    {
                        notices.push(("block".to_owned(), stamp, format!("Starting now: {line}")));
                    }
                }
            }
            for (key, stamp, body) in notices {
                let t = chrono::NaiveDateTime::parse_from_str(&stamp, "%Y-%m-%d %H:%M")?;
                self.notify(
                    id,
                    rev,
                    &key,
                    &stamp,
                    &body,
                    300 - (now.naive_local() - t).num_seconds(),
                )?;
            }
            for r in rows(&a) {
                if !r.active() {
                    continue;
                }
                if intent::bounds(r, day).is_some() && intent::fulfilled(&a, r, day) {
                    continue;
                }
                let when = r.f("remind");
                let Ok(t) = chrono::NaiveDateTime::parse_from_str(when, "%Y-%m-%d %H:%M") else {
                    continue;
                };
                if (0..5).contains(&(now.naive_local() - t).num_seconds().div_euclid(60)) {
                    self.notify(
                        id,
                        rev,
                        r.id,
                        when,
                        &format!("Reminder: {} ({})", r.title, r.id),
                        300 - (now.naive_local() - t).num_seconds(),
                    )?;
                }
            }
        }
        Ok(())
    }
    fn poll(&mut self) -> Result<()> {
        self.db
            .execute("DELETE FROM navigation WHERE stamp<unixepoch()-900", [])?;
        self.db
            .execute("DELETE FROM buttons WHERE expires<=unixepoch()", [])?;

        let cursor = self
            .db
            .query_row(
                "SELECT offset FROM cursor WHERE stamp>unixepoch()-604800",
                [],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .unwrap_or(0);
        let events = self.call(
            "getUpdates",
            json!({"offset":cursor,"timeout":20,"allowed_updates":["message","callback_query"]}),
        )?;
        for event in events.as_array().ok_or("Invalid update list")? {
            self.enqueue(event)?
        }
        Ok(())
    }
}
fn database(root: &Path) -> Result<Connection> {
    plain(&root.join("accounts.sqlite"))?;
    let db = Connection::open(root.join("accounts.sqlite"))?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS accounts(id INTEGER PRIMARY KEY,path TEXT UNIQUE,active INTEGER,revision INTEGER);
 CREATE TABLE IF NOT EXISTS navigation(uid INTEGER PRIMARY KEY,id INTEGER,revision INTEGER,mid INTEGER,stamp INTEGER);
 CREATE TABLE IF NOT EXISTS jobs(uid INTEGER PRIMARY KEY,id INTEGER,revision INTEGER,stamp INTEGER,body TEXT,busy INTEGER DEFAULT 0);
 CREATE INDEX IF NOT EXISTS jobs_by_user ON jobs(id,busy);
 CREATE TABLE IF NOT EXISTS buttons(token TEXT PRIMARY KEY,id INTEGER,revision INTEGER,command TEXT,expires INTEGER);
 CREATE TABLE IF NOT EXISTS requests(id INTEGER PRIMARY KEY);
 CREATE TABLE IF NOT EXISTS cursor(slot INTEGER PRIMARY KEY,offset INTEGER,stamp INTEGER);
 CREATE TABLE IF NOT EXISTS deliveries(uid INTEGER PRIMARY KEY,id INTEGER,revision INTEGER,body TEXT,status TEXT);
 CREATE TABLE IF NOT EXISTS sent(id INTEGER,revision INTEGER,item TEXT,stamp TEXT,PRIMARY KEY(id,revision,item,stamp));")?;
    if !db.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('deliveries') WHERE name='layout')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        db.execute("ALTER TABLE deliveries ADD COLUMN layout TEXT", [])?;
    }
    if !db.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('deliveries') WHERE name='source')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        db.execute("ALTER TABLE deliveries ADD COLUMN source BLOB", [])?;
    }
    for column in ["attempts", "retry_at", "sent_chunks", "expires"] {
        if !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('deliveries') WHERE name=?)",
            [column],
            |r| r.get::<_, bool>(0),
        )? {
            db.execute(
                &format!("ALTER TABLE deliveries ADD COLUMN {column} INTEGER DEFAULT 0"),
                [],
            )?;
        }
    }
    Ok(db)
}
pub fn run(args: &[String]) -> Result<()> {
    let home = PathBuf::from(
        env::var("NUDGEPAL_HOME").map_err(|_| "Set NUDGEPAL_HOME outside the checkout")?,
    );
    folder(&home)?;
    let db = database(&home)?;
    let mut b = Bot {
        db,
        home,
        token: String::new(),
        sessions: Default::default(),
        signals: Default::default(),
        http: ureq::Agent::new_with_defaults(),
    };
    let action = args.get(2).map(String::as_str).unwrap_or("list");
    if args[1] == "telegram" {
        if action != "start" {
            return fail("Use telegram start");
        }
        let p = b.home.join("bot.lock");
        plain(&p)?;
        let lock = fs::File::create(p)?;
        fs2::FileExt::try_lock_exclusive(&lock)?;
        b.db.execute("DELETE FROM buttons", [])?;
        b.token = env::var("PLANNER_BOT_KEY")
            .or_else(|_| env::var("TELEGRAM_BOT_TOKEN"))
            .map_err(|_| "Set PLANNER_BOT_KEY")?
            .trim()
            .into();
        if b.token.is_empty() {
            return fail("Empty bot token");
        }
        b.background()?;
        loop {
            if b.poll().is_err() {
                eprintln!("Polling interrupted");
                std::thread::sleep(Duration::from_secs(5))
            }
        }
    }
    if action == "deliveries" {
        let mut stmt =
            b.db.prepare("SELECT uid,id,status,attempts FROM deliveries ORDER BY uid")?;
        for row in stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, u32>(3)?,
            ))
        })? {
            let (uid, id, state, attempts) = row?;
            println!("{uid} user {id} {state} attempts {attempts}")
        }
        return Ok(());
    }
    if matches!(action, "retry" | "dismiss") {
        let uid = args.get(3).ok_or("Specify delivery ID")?.parse::<i64>()?;
        let sql = if action == "retry" {
            "UPDATE deliveries SET status='ready',attempts=0,retry_at=0 WHERE uid=? AND status='uncertain'"
        } else {
            "DELETE FROM deliveries WHERE uid=? AND status='uncertain'"
        };
        if b.db.execute(sql, [uid])? != 1 {
            return fail("No matching uncertain delivery");
        }
        return Ok(());
    }
    if action == "list" {
        let mut q =
            b.db.prepare("SELECT id,active FROM accounts UNION SELECT id,-1 FROM requests")?;
        for row in q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
            let (id, status) = row?;
            println!(
                "{id} {}",
                match status {
                    1 => "approved",
                    0 => "revoked",
                    _ => "requested",
                }
            )
        }
        return Ok(());
    }
    let id = args.get(3).ok_or("Specify numeric ID")?.parse::<i64>()?;
    if id <= 0 {
        return fail("Invalid ID");
    }
    match action {
        "approve" | "bind" => {
            let path = if action == "bind" {
                PathBuf::from(args.get(4).ok_or("Specify existing private Git root")?)
            } else {
                b.home.join(format!("user-{id}/private"))
            };
            if action == "bind" && !path.join(".git").is_dir() {
                return fail("Missing private repository");
            }
            let repo = Repo::open(&path)?;
            repo.read()?;
            b.db.execute("INSERT INTO accounts VALUES(?,?,1,1) ON CONFLICT(id) DO UPDATE SET active=1,revision=revision+1,path=excluded.path",params![id,repo.path.to_str().ok_or("Invalid path")?])?;
            b.db.execute("DELETE FROM requests WHERE id=?", [id])?;
        }
        "revoke" => {
            b.db.execute(
                "UPDATE accounts SET active=0,revision=revision+1 WHERE id=?",
                [id],
            )?;
            for table in ["deliveries", "jobs", "buttons"] {
                b.db.execute(&format!("DELETE FROM {table} WHERE id=?"), [id])?;
            }
        }
        _ => return fail("Use list, approve, bind or revoke"),
    }
    Ok(())
}
#[test]
fn rejects_other_chats() {
    let mut m = json!({"message":{"from":{"is_bot":false,"id":42},"chat":{"type":"private","id":42},"text":"/now"}});
    assert!(verified(&m).is_some());
    m["message"]["chat"]["id"] = json!(13);
    assert!(verified(&m).is_none())
}
#[test]
fn private_delivery() {
    let temp = tempfile::tempdir().unwrap();
    let bot = Bot {
        home: temp.path().into(),
        db: database(temp.path()).unwrap(),
        token: String::new(),
        sessions: Default::default(),
        signals: Default::default(),
        http: ureq::Agent::new_with_defaults(),
    };
    for id in [1, 2] {
        let path = temp.path().join(id.to_string());
        drop(Repo::open(&path).unwrap());
        bot.db
            .execute(
                "INSERT INTO accounts VALUES(?,?,1,1)",
                params![id, path.to_str()],
            )
            .unwrap();
    }
    let event = |id: i64, n: i64, text: &str| json!({"update_id":n,"message":{"from":{"id":id,"is_bot":false},"chat":{"id":id,"type":"private"},"date":chrono::Utc::now().timestamp(),"text":text}});
    bot.process(&event(3, 1, "/add T Unapproved")).unwrap();
    use chrono::Timelike;
    let offset = (10 - chrono::Utc::now().hour() as i32 + 12).rem_euclid(24) - 12;
    bot.process(&event(1, 0, &format!("/profile Timezone=GMT{offset:+}")))
        .unwrap();
    bot.process(&event(1, 2, "/add T Private | notes=HIDDEN"))
        .unwrap();
    bot.process(&event(2, 3, "/list")).unwrap();
    bot.process(&event(1, 4, "/find Private")).unwrap();
    let replies: String = bot
        .db
        .query_row("SELECT group_concat(body) FROM deliveries", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert!(
        !replies.contains("HIDDEN")
            && !replies.contains("Unapproved")
            && replies.contains("No matching")
    );
    let buttons = bot.buttons(1, 1, "Ready", 5).unwrap();
    let cb = |id| json!({"from":{"id":id,"is_bot":false},"message":{"chat":{"id":id,"type":"private"}},"data":buttons["inline_keyboard"][0][0]["callback_data"]});
    assert!(bot.callback(&cb(2)).unwrap().is_none());
    bot.process(&json!({"update_id":5,"callback_query":cb(1)}))
        .unwrap();
    let body: String = bot
        .db
        .query_row("SELECT body FROM deliveries WHERE uid=5", [], |r| r.get(0))
        .unwrap();
    assert!(
        body.contains("Private") && !body.contains("expired"),
        "{body}"
    );
    assert!(bot.callback(&cb(1)).unwrap().is_none());
    bot.process(&event(1, 10, "/undo")).unwrap();
    bot.process(&event(1, 11, "/confirm@9")).unwrap();
    let body: String = bot
        .db
        .query_row("SELECT body FROM deliveries WHERE uid=11", [], |r| r.get(0))
        .unwrap();
    assert!(body.contains("expired"));
    let question = bot.buttons(1, 1, "/confirm or /cancel", 10).unwrap();
    let confirm = json!({"from":{"id":1,"is_bot":false},"message":{"chat":{"id":1,"type":"private"}},"data":question["inline_keyboard"][0][0]["callback_data"]});
    bot.process(&json!({"update_id":12,"callback_query":confirm}))
        .unwrap();
    let body: String = bot
        .db
        .query_row("SELECT body FROM deliveries WHERE uid=12", [], |r| r.get(0))
        .unwrap();
    assert_eq!(body, "Reverted");
    bot.enqueue(&event(1, 6, "/now")).unwrap();
    bot.db
        .execute("UPDATE jobs SET busy=1 WHERE uid=6", [])
        .unwrap();
    bot.enqueue(&event(1, 7, "/today")).unwrap();
    bot.enqueue(&event(2, 8, "/review")).unwrap();
    assert!(bot.work().unwrap());
    assert!(!bot.work().unwrap());
    assert!(
        bot.db
            .query_row("SELECT count(*) FROM deliveries WHERE uid=8", [], |r| r
                .get::<_, i64>(0))
            .unwrap()
            == 1
    );
    bot.retry(8, "retry:30").unwrap();
    let retry: i64 = bot
        .db
        .query_row(
            "SELECT retry_at-unixepoch() FROM deliveries WHERE uid=8",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(retry >= 29);
    bot.retry(8, "unknown").unwrap();
    assert!(
        bot.db
            .query_row(
                "SELECT status='uncertain' FROM deliveries WHERE uid=8",
                [],
                |r| r.get::<_, bool>(0)
            )
            .unwrap()
    );
    for _ in 0..2 {
        bot.notify(1, 1, "test", "test", "Test", 200).unwrap();
    }
    assert_eq!(
        bot.db
            .query_row("SELECT count(*) FROM deliveries WHERE uid<0", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        1
    );
    let buttons = bot.buttons(1, 1, "Ready", 5).unwrap();
    bot.db
        .execute("UPDATE accounts SET active=0 WHERE id=1", [])
        .unwrap();
    assert!(bot.callback(&json!({"from":{"id":1,"is_bot":false},"message":{"chat":{"id":1,"type":"private"}},"data":buttons["inline_keyboard"][0][0]["callback_data"]})).unwrap().is_none());
}

#[test]
fn private_navigation() {
    let temp = tempfile::tempdir().unwrap();
    let bot = Bot {
        home: temp.path().into(),
        db: database(temp.path()).unwrap(),
        token: String::new(),
        sessions: Default::default(),
        signals: Default::default(),
        http: ureq::Agent::new_with_defaults(),
    };
    for id in [1, 2] {
        let path = temp.path().join(id.to_string());
        drop(Repo::open(&path).unwrap());
        bot.db
            .execute(
                "INSERT INTO accounts VALUES(?,?,1,1)",
                params![id, path.to_str()],
            )
            .unwrap();
    }
    let send = |id: i64, n: i64, text: &str| {
        let user = json!({"id":id,"is_bot":false});
        let chat = json!({"id":id,"type":"private"});
        let event = if let Some(token) = text.strip_prefix('#') {
            json!({"update_id":n,"callback_query":{"from":user,"message":{"chat":chat},"data":token}})
        } else {
            json!({"update_id":n,"message":{"from":user,"chat":chat,"date":chrono::Utc::now().timestamp(),"text":text}})
        };
        bot.process(&event).unwrap();
        let body: String = bot
            .db
            .query_row("SELECT body FROM deliveries WHERE uid=?", [n], |r| r.get(0))
            .unwrap();
        let keys = bot.buttons(id, 1, &body, n).unwrap();
        (body, keys)
    };
    let token = |(body, keys): &(String, Value), label: &str| {
        for row in keys["inline_keyboard"].as_array().unwrap() {
            for key in row.as_array().unwrap() {
                if key["text"].as_str().unwrap().contains(label) {
                    return format!("#{}", key["callback_data"].as_str().unwrap());
                }
            }
        }
        panic!("Missing {label} on {body}");
    };
    let mut page = send(1, 1, "/start");
    assert!(page.1.to_string().contains("📅 Today"));
    assert!(page.1.to_string().contains("⚙️ Settings"));
    for (n, label) in [
        "Capture",
        "Task",
        "=Polish lantern",
        "Confirm",
        "My tasks",
        "Active",
        "Polish lantern",
        "Start",
        "Pause",
        "Resume",
        "Postpone",
        "15 min",
    ]
    .iter()
    .enumerate()
    {
        let value = label
            .strip_prefix('=')
            .map(str::to_string)
            .unwrap_or_else(|| token(&page, label));
        if *label == "Start" {
            assert!(send(2, 50, &value).0.contains("Choose an action"));
        }
        page = send(1, n as i64 + 2, &value);
        if *label == "Start" {
            assert!(send(1, 51, &value).0.contains("Choose an action"));
        }
    }
    let a = Repo::open(&temp.path().join("1")).unwrap().read().unwrap();
    assert!(activity::running(&a).is_none());
    assert_eq!(activity::history(&a).values().next().unwrap().deferred, 1);
    assert!(rows(&Repo::open(&temp.path().join("2")).unwrap().read().unwrap()).is_empty());
    let mut page = send(1, 52, "/menu");
    for (i, label) in ["My tasks", "Active", "Polish lantern"].iter().enumerate() {
        page = send(1, 53 + i as i64, &token(&page, label));
    }
    let stale = token(&page, "Done");
    send(1, 56, "/inbox spare bulb");
    assert!(send(1, 57, &stale).0.contains("Plan changed"));
    let old = token(&page, "Resume");
    bot.db.execute("UPDATE buttons SET expires=0", []).unwrap();
    assert!(send(1, 58, &old).0.contains("Choose an action"));
}

#[test]
fn queued_updates_signal_both_workers() {
    let tmp = tempfile::tempdir().unwrap();
    let db = database(tmp.path()).unwrap();
    let path = tmp.path().join("test");
    drop(Repo::open(&path).unwrap());
    db.execute(
        "INSERT INTO accounts VALUES(?,?,1,1)",
        params![1, path.to_str()],
    )
    .unwrap();
    let bot = Bot {
        signals: Default::default(),
        http: ureq::Agent::new_with_defaults(),
        home: tmp.path().into(),
        db,
        token: String::new(),
        sessions: Default::default(),
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let waiter = |name: &'static str| {
        let tx = tx.clone();
        thread::spawn(move || {
            thread::park();
            tx.send(name).unwrap();
        })
    };
    let jobs = waiter("job");
    let delivery = waiter("reply");
    bot.signals.jobs.lock().unwrap().push(jobs.thread().clone());
    *bot.signals.delivery.lock().unwrap() = Some(delivery.thread().clone());
    bot.enqueue(&json!({"update_id":1,"message":{"from":{"id":1,"is_bot":false},"chat":{"id":1,"type":"private"},"date":chrono::Utc::now().timestamp(),"text":"/start"}})).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), "job");
    assert!(bot.work().unwrap());
    assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), "reply");
    jobs.join().unwrap();
    delivery.join().unwrap();
}

#[test]
fn smart_delivery_is_opt_in_deduplicated_and_cancelled_on_completion() {
    let tmp = tempfile::tempdir().unwrap();
    let db = database(tmp.path()).unwrap();
    let path = tmp.path().join("example");
    let repo = Repo::open(&path).unwrap();
    let mut a = repo.read().unwrap();
    for cmd in [
        "/profile notify_from=0",
        "/profile notify_until=24",
        "/add T Return exhibit | due=2020-01-01",
    ] {
        command(&mut a, cmd).unwrap();
    }
    repo.save(&repo.read().unwrap(), &a, "Fixture").unwrap();
    drop(repo);
    db.execute(
        "INSERT INTO accounts VALUES(?,?,1,1)",
        params![1, path.to_str()],
    )
    .unwrap();
    let bot = Bot {
        signals: Default::default(),
        http: ureq::Agent::new_with_defaults(),
        home: tmp.path().into(),
        db,
        token: String::new(),
        sessions: Default::default(),
    };
    let count = || {
        bot.db
            .query_row(
                "SELECT count(*) FROM deliveries WHERE source IS NOT NULL",
                [],
                |r| r.get::<_, i32>(0),
            )
            .unwrap()
    };
    bot.reminders().unwrap();
    assert_eq!(count(), 0);
    let mut user = Session::default();
    user.run(&path, "/profile smart_alerts=yes", "").unwrap();
    bot.reminders().unwrap();
    bot.reminders().unwrap();
    assert_eq!(count(), 1);
    user.run(&path, &format!("/done {}", rows(&a)[0].id), "")
        .unwrap();
    bot.flush().unwrap();
    assert_eq!(count(), 0);
}

#[test]
fn indicator_repeats_and_stops_with_the_request() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut token = Some(tx);
    let mut n = 0;
    pulse(rx, Duration::from_millis(1), || {
        n += 1;
        if n == 3 {
            drop(token.take())
        }
        n < 5
    });
    assert_eq!(n, 3);
}
