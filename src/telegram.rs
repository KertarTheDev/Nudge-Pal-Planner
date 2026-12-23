use super::*;
use rusqlite::{Connection, OptionalExtension, params};
use std::{collections::HashMap, time::Duration};
struct Bot {
    home: PathBuf,
    db: Connection,
    token: String,
    sessions: HashMap<i64, (i64, Session)>,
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
        let url = format!("https://api.telegram.org/bot{}/{name}", self.token);
        let result: Value = ureq::post(url)
            .config()
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(45)))
            .build()
            .send_json(payload)
            .map_err(|_| "Telegram unavailable")?
            .body_mut()
            .read_json()
            .map_err(|_| "Telegram response unavailable")?;
        if result["ok"] != true {
            return fail("Telegram rejected request");
        }
        Ok(result["result"].clone())
    }
    fn buttons(&self, id: i64, rev: i64, msg: &str) -> Result<Value> {
        let mut buttons = vec![];
        for (name, cmd) in if msg.contains("/confirm or /cancel") {
            vec![("Confirm", "/confirm"), ("Cancel", "/cancel")]
        } else {
            vec![
                ("Now", "/now"),
                ("Today", "/today"),
                ("Review", "/review"),
                ("Help", "/help"),
            ]
        } {
            let token:String=self.db.query_row("INSERT INTO buttons VALUES(lower(hex(randomblob(16))),?,?,?,unixepoch()+600) RETURNING token",params![id,rev,cmd],|r|r.get(0))?;
            buttons.push(json!({"text":name,"callback_data":token}));
        }
        Ok(json!({"inline_keyboard":[buttons]}))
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
    fn send(&self, id: i64, revision: i64, msg: &str) -> Result<()> {
        let text: Vec<_> = msg.chars().collect();
        for (index, chunk) in text.chunks(2000).enumerate() {
            if self.account(id)?.is_none_or(|(_, rev)| rev != revision) {
                return fail("Approval changed");
            }
            let mut payload = json!({"chat_id":id,"text":chunk.iter().collect::<String>(),"protect_content":true,"link_preview_options":{"is_disabled":true}});
            if (index + 1) * 2000 >= text.len() {
                payload["reply_markup"] = self.buttons(id, revision, msg)?;
            }
            self.call("sendMessage", payload)?;
        }
        Ok(())
    }
    fn process(&mut self, event: &Value) -> Result<()> {
        let update = event["update_id"].as_i64().ok_or("Bad update")?;
        let cb = &event["callback_query"];
        let mapped = self.callback(cb)?;
        if let Some(q) = cb["id"].as_str() {
            let _ = self.call("answerCallbackQuery", json!({"callback_query_id":q}));
        }
        if let Some((id, text)) = verified(mapped.as_ref().unwrap_or(event)) {
            if let Some((path, rev)) = self.account(id)? {
                let entry = self.sessions.entry(id).or_default();
                if entry.0 != rev {
                    *entry = (rev, Session::default())
                }
                let age =
                    chrono::Utc::now().timestamp() - event["message"]["date"].as_i64().unwrap_or(0);
                let reply = if text == "/start" {
                    "Welcome to NudgePal. This is a cloud chat. Send a planning request or /help. Set /profile Timezone=Area/City.".into()
                } else if age > 900 && !text.starts_with("/inbox ") {
                    "Old request expired. Please send again.".into()
                } else {
                    entry.1.run(&path,text,&format!("[tg:{id}:{update}]")).unwrap_or_else(|_|"Request could not be completed. Check the command or contact the local administrator.".into())
                };
                if reply.contains("/confirm or /cancel") || matches!(text, "/confirm" | "/cancel") {
                    self.db.execute(
                        "DELETE FROM buttons WHERE id=? AND command IN ('/confirm','/cancel')",
                        [id],
                    )?;
                }
                self.db.execute(
                    "INSERT OR IGNORE INTO deliveries VALUES(?,?,?,?,'ready')",
                    params![update, id, rev, reply],
                )?;
            } else if text == "/start" {
                self.db
                    .execute("INSERT OR IGNORE INTO requests VALUES(?)", [id])?;
            }
        }
        self.db.execute(
            "INSERT OR REPLACE INTO cursor VALUES(1,?,unixepoch())",
            [update + 1],
        )?;
        Ok(())
    }
    fn flush(&self) -> Result<()> {
        let mut q = self
            .db
            .prepare("SELECT uid,id,revision,body FROM deliveries WHERE status='ready'")?;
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
        for (uid, id, rev, body) in jobs {
            self.db.execute(
                "UPDATE deliveries SET status='uncertain' WHERE uid=?",
                [uid],
            )?;
            if self.send(id, rev, &body).is_ok() {
                self.db
                    .execute("DELETE FROM deliveries WHERE uid=?", [uid])?;
            } else {
                eprintln!("Check uncertain delivery {uid}")
            }
        }
        Ok(())
    }
    fn reminders(&self) -> Result<()> {
        let mut q = self.db.prepare("SELECT id FROM accounts WHERE active=1")?;
        for id in q.query_map([], |r| r.get::<_, i64>(0))? {
            let id = id?;
            let Some((path, rev)) = self.account(id)? else {
                continue;
            };
            let Ok(repo) = Repo::open(&path) else {
                continue;
            };
            let a = repo.read()?;
            drop(repo);
            let Ok(now) = clock(&a) else { continue };
            let hour = now.format("%H").to_string().parse::<u32>()?;
            let profile = a.get("data/profile.md").map(String::as_str).unwrap_or("");
            let start = field(profile, "notify_from").parse::<u32>().unwrap_or(8);
            let end = field(profile, "notify_until").parse::<u32>().unwrap_or(22);
            if !(start..end).contains(&hour) {
                continue;
            }
            let day = now.date_naive();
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
                    notices.push((key.to_owned(), stamp, command(&mut snapshot, cmd)?));
                }
            }
            if field(profile, "notify_blocks") == "yes"
                && let Some(schedule) = a.get(&format!("schedule/{day}.md"))
            {
                for line in schedule.lines() {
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
                if self.db.execute(
                    "INSERT OR IGNORE INTO sent VALUES(?,?,?,?)",
                    params![id, rev, key, stamp],
                )? == 1
                {
                    self.send(id, rev, &body)?
                }
            }
            for r in rows(&a) {
                if !r.active() {
                    continue;
                }
                let when = r.f("remind");
                let Ok(t) = chrono::NaiveDateTime::parse_from_str(when, "%Y-%m-%d %H:%M") else {
                    continue;
                };
                if (0..5).contains(&(now.naive_local() - t).num_seconds().div_euclid(60))
                    && self.db.execute(
                        "INSERT OR IGNORE INTO sent VALUES(?,?,?,?)",
                        params![id, rev, r.id, when],
                    )? == 1
                {
                    self.send(id, rev, &format!("Reminder: {} ({})", r.title, r.id))?;
                }
            }
        }
        Ok(())
    }
    fn poll(&mut self) -> Result<()> {
        self.db
            .execute("DELETE FROM buttons WHERE expires<=unixepoch()", [])?;
        self.flush()?;
        if self.reminders().is_err() {
            eprintln!("Reminder check interrupted")
        }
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
            self.process(event)?;
            self.flush()?
        }
        Ok(())
    }
}
fn database(root: &Path) -> Result<Connection> {
    plain(&root.join("accounts.sqlite"))?;
    let db = Connection::open(root.join("accounts.sqlite"))?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS accounts(id INTEGER PRIMARY KEY,path TEXT UNIQUE,active INTEGER,revision INTEGER);
 CREATE TABLE IF NOT EXISTS buttons(token TEXT PRIMARY KEY,id INTEGER,revision INTEGER,command TEXT,expires INTEGER);
 CREATE TABLE IF NOT EXISTS requests(id INTEGER PRIMARY KEY);
 CREATE TABLE IF NOT EXISTS cursor(slot INTEGER PRIMARY KEY,offset INTEGER,stamp INTEGER);
 CREATE TABLE IF NOT EXISTS deliveries(uid INTEGER PRIMARY KEY,id INTEGER,revision INTEGER,body TEXT,status TEXT);
 CREATE TABLE IF NOT EXISTS sent(id INTEGER,revision INTEGER,item TEXT,stamp TEXT,PRIMARY KEY(id,revision,item,stamp));")?;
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
        sessions: HashMap::new(),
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
        b.token = env::var("TELEGRAM_BOT_TOKEN").map_err(|_| "Set TELEGRAM_BOT_TOKEN")?;
        loop {
            if b.poll().is_err() {
                eprintln!("Polling interrupted");
                std::thread::sleep(Duration::from_secs(5))
            }
        }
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
            b.db.execute("DELETE FROM deliveries WHERE id=?", [id])?;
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
    let mut bot = Bot {
        home: temp.path().into(),
        db: database(temp.path()).unwrap(),
        token: String::new(),
        sessions: HashMap::new(),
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
    let buttons = bot.buttons(1, 1, "Ready").unwrap();
    let cb = |id| json!({"from":{"id":id,"is_bot":false},"message":{"chat":{"id":id,"type":"private"}},"data":buttons["inline_keyboard"][0][0]["callback_data"]});
    assert!(bot.callback(&cb(2)).unwrap().is_none());
    assert!(bot.callback(&cb(1)).unwrap().is_some());
    assert!(bot.callback(&cb(1)).unwrap().is_none());
}
