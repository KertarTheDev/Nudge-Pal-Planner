use super::*;
use std::{
    collections::BTreeMap,
    os::unix::fs::{MetadataExt, PermissionsExt},
    process::Command,
};
pub type Files = BTreeMap<String, String>;
pub struct Repo {
    pub path: PathBuf,
    _lock: fs::File,
}
pub fn folder(p: &Path) -> Result<()> {
    if !p.exists() {
        fs::create_dir_all(p)?;
        fs::set_permissions(p, fs::Permissions::from_mode(0o700))?;
    }
    if p.is_symlink() || !p.is_dir() {
        return fail("Unsafe directory");
    }
    Ok(())
}
pub fn plain(p: &Path) -> Result<()> {
    if let Ok(m) = p.symlink_metadata()
        && (!m.is_file() || m.nlink() != 1)
    {
        return fail("Expected regular single-link file");
    }
    Ok(())
}
pub fn atomic(p: &Path, data: impl AsRef<[u8]>) -> Result<()> {
    use std::io::Write;
    plain(p)?;
    let t = p.with_extension("np-new");
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&t)?;
    f.write_all(data.as_ref())?;
    f.sync_all()?;
    fs::rename(t, p)?;
    fs::File::open(p.parent().unwrap())?.sync_all()?;
    Ok(())
}
impl Repo {
    pub fn git(&self, args: &[&str]) -> Result<String> {
        self.git_input(args, "")
    }
    pub fn git_input(&self, args: &[&str], input: &str) -> Result<String> {
        use std::{io::Write, process::Stdio};
        let mut child = Command::new("git")
            .current_dir(&self.path)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "commit.gpgSign=false",
                "-c",
                "user.name=NudgePal Local",
                "-c",
                "user.email=planner@local.invalid",
            ])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let sent = child.stdin.take().unwrap().write_all(input.as_bytes());
        let out = child.wait_with_output()?;
        sent?;
        if !out.status.success() {
            return fail(format!("Local Git {} failed", args[0]));
        }
        Ok(String::from_utf8(out.stdout)?.trim().into())
    }
    pub fn open(path: &Path) -> Result<Self> {
        folder(path)?;
        let g = path.join(".git");
        if g.is_symlink() || g.exists() && !g.is_dir() {
            return fail("Invalid private repository");
        }
        let init = !g.exists();
        if init && path.read_dir()?.next().is_some() {
            return fail("Existing workspace needs its own Git repository");
        }
        let lock = path.join(if init { ".np-lock" } else { ".git/np-lock" });
        plain(&lock)?;
        let f = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock)?;
        fs2::FileExt::try_lock_exclusive(&f)?;
        let r = Self {
            path: path.canonicalize()?,
            _lock: f,
        };
        if init {
            r.git(&["init", "-q"])?;
            fs::rename(lock, g.join("np-lock"))?;
        }
        r.safe()?;
        if init {
            let mut a = Files::new();
            for (_, name) in TYPES {
                a.insert(
                    format!("data/{name}.md"),
                    format!("# {name}\n\n## Records\n"),
                );
            }
            a.insert(
                "data/profile.md".into(),
                include_str!("../package/templates/data/profile.md").into(),
            );
            a.insert(
                "data/planning-rules.md".into(),
                include_str!("../package/templates/data/planning-rules.md")
                    .replace("waking time", "full day"),
            );
            a.insert(
                "data/completed.md".into(),
                "# Completions\n\n## Records\n".into(),
            );
            r.write(&a, "Initialize planner")?;
        }
        let pending = g.join("np-pending");
        plain(&pending)?;
        if pending.exists() {
            let (head, before, changes, msg): (String, Files, Files, String) =
                serde_json::from_slice(&fs::read(&pending)?)?;
            let current = r.git(&["rev-parse", "HEAD"])?;
            if head == current {
                let disk = r.read()?;
                for (k, v) in &changes {
                    if disk.get(k) != Some(v) && disk.get(k) != before.get(k) {
                        return fail("Recovery conflict");
                    }
                }
                r.write(&changes, &msg)?;
            } else if r.git(&["log", "-1", "--format=%P"])? != head
                || r.git(&["log", "-1", "--format=%s"])? != msg
            {
                return fail("Check interrupted Git transaction");
            }
            fs::remove_file(pending)?;
        }
        Ok(r)
    }
    fn safe(&self) -> Result<()> {
        if self.git(&["rev-parse", "--show-toplevel"])? != self.path.to_string_lossy()
            || !self.git(&["remote"])?.is_empty()
        {
            return fail("Private Git root or remote check failed");
        }
        Ok(())
    }
    pub fn read(&self) -> Result<Files> {
        self.safe()?;
        let mut a = Files::new();
        for dir in ["data", "memory", "reviews", "schedule", "timetables"] {
            let d = self.path.join(dir);
            if d.is_symlink() {
                return fail("Unsafe workspace link");
            }
            if !d.exists() {
                continue;
            }
            for entry in d.read_dir()? {
                let p = entry?.path();
                if p.extension().is_some_and(|x| x == "md") {
                    plain(&p)?;
                    a.insert(
                        p.strip_prefix(&self.path)?
                            .to_str()
                            .ok_or("Invalid path")?
                            .to_owned(),
                        fs::read_to_string(p)?,
                    );
                }
            }
        }
        if !a.contains_key("data/tasks.md") {
            return fail("Not a planner workspace");
        }
        Ok(a)
    }
    pub fn clean(&self) -> Result<()> {
        self.safe()?;
        if !self.git(&["status", "--porcelain"])?.is_empty() {
            return fail("Commit manual changes separately first");
        }
        Ok(())
    }
    fn write(&self, a: &Files, msg: &str) -> Result<()> {
        for (k, v) in a {
            let parts: Vec<_> = k.split('/').collect();
            if parts.len() != 2
                || !matches!(
                    parts[0],
                    "data" | "schedule" | "memory" | "reviews" | "timetables"
                )
                || !k.ends_with(".md")
            {
                return fail("Bad destination");
            }
            let p = self.path.join(k);
            folder(p.parent().unwrap())?;
            atomic(&p, v)?;
        }
        let mut stage = vec!["--literal-pathspecs", "add", "--"];
        stage.extend(a.keys().map(String::as_str));
        self.git(&stage)?;
        let mut args = vec!["--literal-pathspecs", "commit", "--only", "-qm", msg, "--"];
        args.extend(a.keys().map(String::as_str));
        self.git(&args)?;
        Ok(())
    }
    pub fn save(&self, before: &Files, after: &Files, msg: &str) -> Result<()> {
        let changes: Files = after
            .iter()
            .filter(|(k, v)| before.get(*k) != Some(*v))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if changes.is_empty() {
            return Ok(());
        }
        self.clean()?;
        if self.read()? != *before {
            return fail("Workspace changed. Retry.");
        }
        let p = self.path.join(".git/np-pending");
        atomic(
            &p,
            serde_json::to_vec(&(
                self.git(&["rev-parse", "HEAD"])?,
                before
                    .iter()
                    .filter(|(k, _)| changes.contains_key(*k))
                    .collect::<BTreeMap<_, _>>(),
                &changes,
                msg,
            ))?,
        )?;
        self.write(&changes, msg)?;
        fs::remove_file(p)?;
        Ok(())
    }
}
impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs2::FileExt::unlock(&self._lock);
    }
}
