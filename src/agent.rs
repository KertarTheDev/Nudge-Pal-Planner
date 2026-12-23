// Volatile journal adapted from RustE v0.1.1 echo (MIT, see RUSTE-LICENSE).
use super::*;
use ruste::{approval::ApprovalStore, authority::*, chat::ToolCall, harness::*, openai::*};
struct VolatileJournal<'a> {
    registry: &'a Registry,
    identity: Value,
    messages: Vec<ContextMessage>,
    events: Vec<Event>,
    pending: Option<String>,
    sequence: usize,
}
impl Journal for VolatileJournal<'_> {
    fn identity(&self) -> &Value {
        &self.identity
    }
    fn context(&self) -> Result<Vec<ContextMessage>> {
        Ok(self.messages.clone())
    }
    fn recover_pending(&mut self) -> Result<()> {
        if self.pending.is_some() {
            return fail("Cannot resume an interrupted action");
        }
        Ok(())
    }
    fn tool_definitions(&self) -> Result<Vec<Value>> {
        Ok(self.registry.definitions())
    }
    fn resolve_tool_call(&self, call: &ToolCall) -> Result<ToolCall> {
        self.registry.validate_call(call)?;
        Ok(call.clone())
    }
    fn append(&mut self, event: Event) -> Result<()> {
        let id = format!("event-{}", self.sequence);
        self.sequence += 1;
        let saved = event.clone();
        let (wire, request_id) = match event {
            Event::User { text } => (json!({"role":"user","content":text}), Some(id.clone())),
            Event::Assistant { message } => (message.wire(), None),
            Event::ToolStarted { call_id } => {
                if self.pending.is_some() {
                    return fail("Planner action is already pending");
                }
                self.pending = Some(call_id);
                self.events.push(saved);
                return Ok(());
            }
            Event::ToolResult {
                call_id,
                result,
                is_error,
                ..
            } => {
                if self
                    .pending
                    .as_ref()
                    .is_some_and(|pending| pending != &call_id)
                {
                    return fail("Mismatched planner tool result");
                }
                if self.pending.is_none() && !is_error {
                    return fail("Successful planner tool result has no recorded intent");
                }
                self.pending = None;
                (
                    json!({"role":"tool","tool_call_id":call_id,"content":json!({"is_error":is_error,"result":result}).to_string()}),
                    None,
                )
            }
            Event::Interrupted { .. } | Event::ReplyFailed { .. } => {
                self.events.push(saved);
                return Ok(());
            }
            Event::Compaction {
                summary,
                first_kept,
                request,
                ..
            } => {
                let cut = if first_kept.is_empty() {
                    self.messages.len()
                } else {
                    self.messages
                        .iter()
                        .position(|m| m.entry_id == first_kept)
                        .ok_or("Missing compaction boundary")?
                };
                let mut next = vec![ContextMessage {
                    wire: summary_wire(&summary, request.is_some()),
                    entry_id: id,
                    request_id: None,
                    usage: None,
                }];
                if let Some(req) = request {
                    next.push(
                        self.messages[..cut]
                            .iter()
                            .find(|m| m.request_id.as_ref() == Some(&req))
                            .ok_or("Missing original request")?
                            .clone(),
                    );
                }
                next.extend_from_slice(&self.messages[cut..]);
                self.messages = next;
                self.events.push(saved);
                return Ok(());
            }
        };
        self.messages.push(ContextMessage {
            entry_id: id,
            wire,
            usage: None,
            request_id,
        });
        self.events.push(saved);
        Ok(())
    }
}
const ADD_FIELDS: &[&str] = &[
    "priority",
    "estimate_min",
    "due",
    "date",
    "start",
    "end",
    "work_date",
    "repeats",
    "repeat_until",
    "cadence",
    "next_due",
    "target_frequency",
    "preferred_windows",
    "skip_policy",
    "project",
    "next_action_id",
    "depends_on",
    "energy",
    "context",
    "checklist",
    "remind",
    "minimum_viable_progress",
    "notes",
];
fn schema(name: &str) -> Value {
    if name != "add" {
        return json!({"type":"object","properties":{"argument":{"type":"string","maxLength":2000}},"required":["argument"],"additionalProperties":false});
    }
    let mut props = json!({"kind":{"type":"string","enum":TYPES.map(|(k,_)|k)},"title":{"type":"string","maxLength":256}});
    for &field in ADD_FIELDS {
        props[field] = json!({"type":"string","maxLength":500})
    }
    props["project"]["description"] = json!("Existing PRJ- ID only. Omit for goals.");
    props["next_action_id"]["description"] = json!("Only for kind PRJ. Must be an existing T- ID.");
    props["estimate_min"] = json!({"type":"integer","minimum":1,"maximum":525600});
    props["priority"] = json!({"type":"string","enum":["P0","P1","P2","P3"]});
    json!({"type":"object","properties":props,"required":["kind","title"],"additionalProperties":false})
}
pub(crate) fn capture(args: &Value) -> Result<String> {
    let title = args["title"].as_str().ok_or("Missing title")?;
    if title.contains(['|', '=', '\n', '\r']) {
        return fail("Use separate fields for metadata");
    }
    let mut arg = format!("{} {title}", args["kind"].as_str().ok_or("Missing type")?);
    for &k in ADD_FIELDS {
        if let Some(v) = args.get(k) {
            let value = v
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| v.to_string());
            if value.contains(['|', '\n', '\r']) {
                return fail("Invalid field separator");
            }
            if !value.trim().is_empty() {
                arg += &format!(" | {k}={value}")
            }
        }
    }
    Ok(arg)
}
struct Tools<'a> {
    a: &'a mut Files,
    actions: Vec<String>,
}
impl Executor for Tools<'_> {
    fn execute(&mut self, c: &ToolCall, _: &mut dyn FnMut(Value) -> Result<()>) -> Result<Value> {
        let args = c.params()?;
        let captured;
        let arg = if c.name == "add" {
            captured = capture(&args)?;
            captured.as_str()
        } else {
            args["argument"].as_str().ok_or("Missing argument")?
        };
        let cmd = format!("/{} {}", c.name, arg);
        let before = self.a.clone();
        match command(self.a, cmd.trim()) {
            Ok(msg) => {
                if *self.a != before {
                    self.actions.push(match c.name.as_str() {
                        "add" => format!(
                            "{msg}{}",
                            arg.split_once('|')
                                .map(|(_, fields)| format!(" | {}", fields.trim()))
                                .unwrap_or_default()
                        ),
                        "plan" => format!("Save schedule {}", arg),
                        "edit" => format!("Change {arg}"),
                        "profile" => format!("Profile {arg}"),
                        _ => msg.clone(),
                    })
                }
                Ok(json!(msg))
            }
            Err(e) => {
                *self.a = before;
                Ok(json!({"error":e.to_string()}))
            }
        }
    }
}
pub fn ask(
    path: &Path,
    a: &mut Files,
    input: &str,
    history: &str,
) -> Result<(String, Vec<String>)> {
    let url = env::var("NUDGEPAL_URL").unwrap_or("http://127.0.0.1:11434/v1".into());
    let model = env::var("NUDGEPAL_MODEL")
        .map_err(|_| "Set NUDGEPAL_MODEL for conversation or use /help")?;
    let context_window = env::var("NUDGEPAL_CONTEXT")
        .unwrap_or("100000".into())
        .parse::<u32>()?;
    if context_window < 8192 {
        return fail("Need at least 8192 tokens");
    }
    let remote = env::var("NUDGEPAL_REMOTE").as_deref() == Ok("yes");
    if !remote
        && !matches!(
            ruste::openai::parse_endpoint(&url)?.host(),
            Some("127.0.0.1" | "[::1]")
        )
    {
        return fail("Nonlocal model needs NUDGEPAL_REMOTE=yes");
    }
    let cfg = Config {
        base_url: url.clone(),
        model: model.clone(),
        api_key_env: "NUDGEPAL_KEY".into(),
        allow_remote: remote,
        timeout: 120.,
        retries: 1,
        max_tokens: 2048,
        request_limit: 16,
        context_window,
        pricing: Default::default(),
    };
    let mut client = Client::new(&cfg)?;
    let mut registry = Registry::default();
    for (name, desc) in COMMANDS {
        registry.register(ToolSpec{
 name:name.into(),
 description:if name=="add"{"Stage one item. Use kind T for a task, G goal, PRJ project, C calendar, R routine, A activity, I inbox, S someday, M preference or F feedback. Use a plain title. Omit unknown fields. Use YYYY-MM-DD dates, HH:MM times and semicolons between checklist entries.".into()}else{desc.into()},
 schema:schema(name),
 permission:Permission{scope:Scope::Project,writes:!matches!(name,"find"|"now"|"preview"|"list"|"review"|"month"|"today"|"history"),direct_network:false,purpose:"Planner only, changes staged for confirmation".into(),resources:vec![],expected_destinations:vec![]}})?;
    }
    let policy = include_str!("../package/AGENTS.md");
    let manifest = Manifest::new(
        "nudgepal",
        json!({"root":path.canonicalize()?}),
        json!({"model":model,"url":url,"context":context_window,"policy":policy,"embeddings":env::var("NUDGEPAL_EMBED_MODEL").ok(),"remote":remote}),
        &registry,
    )?;
    let store = ApprovalStore::open(path, true)?.ok_or("Approval unavailable")?;
    let approved = match store.find(&manifest)? {
        Some(x) => x,
        None => store.confirm(&manifest)?,
    };
    let mut journal = VolatileJournal {
        registry: &registry,
        identity: client.identity(),
        messages: vec![],
        events: vec![],
        pending: None,
        sequence: 0,
    };
    let mut overview = String::from("Planner data\n");
    overview.extend(review_facts(a, None)?.chars().take(4000));
    overview.push('\n');
    overview += &format!("Local time {}.\n", clock(a)?);
    for (k, v) in a.iter().filter(|(k, _)| {
        k.starts_with("memory/") || k.ends_with("profile.md") || k.ends_with("planning-rules.md")
    }) {
        overview += &format!("{k} {v}\n")
    }
    for r in rows(a)
        .iter()
        .filter(|r| r.active() || r.f("status") == "blocked")
    {
        overview += &format!(
            "{} {} {} {} {}\n",
            r.id,
            r.title,
            r.f("due"),
            r.f("priority"),
            r.f("project")
        )
    }
    for r in rows(a)
        .iter()
        .filter(|r| r.active() || r.f("status") == "blocked")
    {
        overview += r.raw;
        overview.push('\n')
    }
    let details = search(a, input)? + "\n" + &similar(a, input).unwrap_or_default();
    let today = clock(a)?.date_naive();
    let upcoming = (0..7)
        .filter_map(|i| {
            a.get(&format!(
                "schedule/{}.md",
                today + chrono::Duration::days(i)
            ))
        })
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    let evidence = format!("{details}\n{upcoming}");
    let overview = overview
        .chars()
        .take(context_window as usize)
        .chain(evidence.chars().take(context_window as usize / 3))
        .collect::<String>();
    let mut tools = Tools { a, actions: vec![] };
    let mut executor = GuardedExecutor::new(&registry, &manifest, &approved, &mut tools, None)?;

    let rt = Runtime {
        prompts: Prompts {
            system: policy,
            summary: "Preserve decisions and goals",
        },
        limits: &Limits {
            max_turns: 16,
            context_window: context_window as usize,
            max_output: 2048,
        },
    };
    let reply = rt.run(
        &mut journal,
        Some(&format!(
            "{overview}\nConversation: {history}\nCurrent request: {input}"
        )),
        &mut client,
        &mut executor,
        &mut |_| Ok(()),
    )?;
    Ok((reply.text, tools.actions))
}
