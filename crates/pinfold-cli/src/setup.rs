//! `pinfold setup claude|codex`: puts PinFold's agent hooks (docs/hooks) into the agent CLI's
//! own settings file, after showing the change and asking.

use std::fs;
use std::io::{BufRead, ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

/// The hooks for Claude Code's settings.json, as docs/hooks/README.md shows them.
pub const CLAUDE: &str = include_str!("../../../docs/hooks/claude-code.json");
/// The `notify` line for Codex's config.toml, with its comment.
pub const CODEX: &str = include_str!("../../../docs/hooks/codex.toml");

/// What a PinFold hook runs, so an older copy of the docs' hooks counts as set up too.
const OURS: &str = "pinfold ctl status";

/// Which agent CLI to set up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    /// Claude Code: hooks in settings.json.
    Claude,
    /// Codex: `notify` in config.toml.
    Codex,
}

impl Agent {
    /// The settings file under `home`, honouring `CLAUDE_CONFIG_DIR` or `CODEX_HOME` if set.
    ///
    /// ```
    /// use pinfold_cli::setup::Agent;
    /// let path = Agent::Codex.path(std::path::Path::new("/home/me"), None);
    /// assert_eq!(path, std::path::Path::new("/home/me/.codex/config.toml"));
    /// ```
    #[must_use]
    pub fn path(self, home: &Path, dir: Option<PathBuf>) -> PathBuf {
        let (default, file) = match self {
            Self::Claude => (".claude", "settings.json"),
            Self::Codex => (".codex", "config.toml"),
        };
        dir.unwrap_or_else(|| home.join(default)).join(file)
    }

    /// The environment variable that moves the agent's settings directory.
    #[must_use]
    pub fn dir_variable(self) -> &'static str {
        match self {
            Self::Claude => "CLAUDE_CONFIG_DIR",
            Self::Codex => "CODEX_HOME",
        }
    }

    /// `text` with PinFold's hooks added, or `None` if they are there already.
    ///
    /// # Errors
    ///
    /// Why the file can't be changed safely: it does not parse, or Codex has another `notify`.
    pub fn merge(self, text: &str) -> Result<Option<String>, String> {
        match self {
            Self::Claude => merge_claude(text),
            Self::Codex => merge_codex(text),
        }
    }
}

/// Appends each of PinFold's hook entries to its event's array, unless that event already runs
/// a PinFold hook. No hook of the user's is removed or reordered; serde_json sorts the keys.
fn merge_claude(text: &str) -> Result<Option<String>, String> {
    let mut settings: Value = match text.trim() {
        "" => json!({}),
        _ => {
            serde_json::from_str(text).map_err(|error| format!("it is not valid JSON: {error}"))?
        }
    };
    let ours: Value = serde_json::from_str(CLAUDE).map_err(|error| error.to_string())?;
    let settings_map = settings
        .as_object_mut()
        .ok_or("its top level is not a JSON object")?;
    let hooks = settings_map.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks
        .as_object_mut()
        .ok_or("its \"hooks\" is not an object")?;
    let mut added = false;
    for (event, entries) in ours["hooks"].as_object().into_iter().flatten() {
        let list = hooks.entry(event.as_str()).or_insert_with(|| json!([]));
        let list = list
            .as_array_mut()
            .ok_or_else(|| format!("its \"hooks\".\"{event}\" is not an array"))?;
        let set_up = |entry: &Value| {
            let hooks = entry["hooks"].as_array().into_iter().flatten();
            hooks
                .filter_map(|hook| hook["command"].as_str())
                .any(|c| c.starts_with(OURS))
        };
        if !list.iter().any(set_up) {
            list.extend(entries.as_array().into_iter().flatten().cloned());
            added = true;
        }
    }
    if !added {
        return Ok(None);
    }
    let text = serde_json::to_string_pretty(&settings).map_err(|error| error.to_string())?;
    Ok(Some(text + "\n"))
}

/// Puts the `notify` line first, where a top-level key must go, and keeps the rest as it is.
fn merge_codex(text: &str) -> Result<Option<String>, String> {
    let parse = |text: &str| {
        text.parse::<toml::Table>()
            .map_err(|error| error.to_string())
    };
    let config = parse(text).map_err(|error| format!("it is not valid TOML: {error}"))?;
    let line = CODEX.lines().find(|line| line.starts_with("notify = "));
    let line = line.ok_or("docs/hooks/codex.toml has no notify line")?;
    match config.get("notify") {
        None => {}
        Some(notify) if notify.to_string().contains(OURS) => return Ok(None),
        Some(notify) => {
            return Err(format!(
                "it already has notify = {notify}, which is not PinFold's. Codex runs one \
                 notify program, so PinFold won't replace it. Have yours also run \
                 'pinfold ctl status done >/dev/null 2>&1 || true', or replace the line \
                 with:\n  {line}"
            ));
        }
    }
    let merged = match text.trim() {
        "" => CODEX.to_owned(),
        _ => format!("{CODEX}\n{text}"),
    };
    parse(&merged).map_err(|error| format!("the result would not parse: {error}"))?;
    Ok(Some(merged))
}

/// A line diff of `old` and `new`: `+ ` added, `- ` removed, and up to two lines of context
/// around each change.
///
/// ```
/// let diff = pinfold_cli::setup::diff("a\nb\n", "a\nx\nb\n");
/// assert_eq!(diff, "  a\n+ x\n  b\n");
/// ```
#[must_use]
pub fn diff(old: &str, new: &str) -> String {
    let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    // shortcut: a quadratic table, fine for a settings file; upgrade if files reach ~10k lines.
    let mut common = vec![vec![0_u32; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            common[i][j] = match a[i] == b[j] {
                true => common[i + 1][j + 1] + 1,
                false => common[i + 1][j].max(common[i][j + 1]),
            };
        }
    }
    let (mut i, mut j, mut lines) = (0, 0, Vec::new());
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            lines.push((' ', a[i]));
            (i, j) = (i + 1, j + 1);
        } else if j < b.len() && (i == a.len() || common[i][j + 1] >= common[i + 1][j]) {
            lines.push(('+', b[j]));
            j += 1;
        } else {
            lines.push(('-', a[i]));
            i += 1;
        }
    }
    let changed: Vec<usize> = (0..lines.len()).filter(|&n| lines[n].0 != ' ').collect();
    let near = |n: usize| changed.iter().any(|&c| c.abs_diff(n) <= 2);
    let (mut text, mut skipped) = (String::new(), false);
    for (n, (mark, line)) in lines.iter().enumerate() {
        if near(n) {
            text += &format!("{mark} {line}\n");
            skipped = false;
        } else if !skipped {
            text += "  ...\n";
            skipped = true;
        }
    }
    text
}

/// Sets up `agent` in the file at `path`: shows the diff on `out`, asks on `input` unless `yes`,
/// keeps a timestamped backup beside the file and replaces it atomically.
///
/// # Errors
///
/// Why nothing was written: the file can't be read or merged, the user said no, or a write
/// failed.
pub fn run(
    agent: Agent,
    path: &Path,
    yes: bool,
    input: &mut impl BufRead,
    out: &mut impl Write,
) -> Result<(), String> {
    // A symlinked settings file, as in a dotfiles repo, stays a symlink: write its target.
    let path = path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let shown = path.display();
    let (text, exists) = match fs::read_to_string(&path) {
        Ok(text) => (text, true),
        Err(error) if error.kind() == ErrorKind::NotFound => (String::new(), false),
        Err(error) => return Err(format!("can't read {shown}: {error}")),
    };
    let merged = agent
        .merge(&text)
        .map_err(|why| format!("{shown} is unchanged: {why}"))?;
    let say = |out: &mut dyn Write, text: &str| {
        out.write_all(text.as_bytes())
            .and_then(|()| out.flush())
            .map_err(|error| error.to_string())
    };
    let Some(merged) = merged else {
        return say(out, &format!("PinFold's hooks are already in {shown}.\n"));
    };
    say(out, &format!("{shown}:\n{}", diff(&text, &merged)))?;
    if !yes {
        say(out, "Write this? [y/N] ")?;
        let mut answer = String::new();
        input
            .read_line(&mut answer)
            .map_err(|error| error.to_string())?;
        if !matches!(answer.trim(), "y" | "Y" | "yes") {
            return Err("nothing written".to_owned());
        }
    }
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH);
    let seconds = seconds.map(|time| time.as_secs()).unwrap_or_default();
    let backup = PathBuf::from(format!("{shown}.pinfold-backup-{seconds}"));
    if exists {
        fs::copy(&path, &backup)
            .map_err(|error| format!("nothing written: can't back up {shown}: {error}"))?;
    }
    write_atomically(&path, &merged).map_err(|error| format!("can't write {shown}: {error}"))?;
    let kept = match exists {
        true => format!("; the old file is {}", backup.display()),
        false => String::new(),
    };
    say(out, &format!("Wrote {shown}{kept}.\n"))
}

/// Writes a temporary file beside `path` and renames it over `path`, keeping its permissions.
fn write_atomically(path: &Path, text: &str) -> std::io::Result<()> {
    let parent = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temporary = parent.join(format!(".{name}.pinfold-{}", std::process::id()));
    let written = (|| {
        // Settings can hold API keys: owner-only from the start, never through a planted file.
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?;
        if let Ok(metadata) = fs::metadata(path) {
            file.set_permissions(metadata.permissions())?;
        }
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commands(text: &str, event: &str) -> Vec<String> {
        let settings: Value = serde_json::from_str(text).unwrap();
        let entries = settings["hooks"][event].as_array().unwrap().iter();
        let hooks = entries.flat_map(|entry| entry["hooks"].as_array().unwrap().iter());
        hooks
            .map(|hook| hook["command"].as_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn an_empty_file_gets_the_docs_hooks() {
        for empty in ["", "\n", "{}"] {
            let merged = Agent::Claude.merge(empty).unwrap().unwrap();
            let docs: Value = serde_json::from_str(CLAUDE).unwrap();
            assert_eq!(serde_json::from_str::<Value>(&merged).unwrap(), docs);
        }
    }

    #[test]
    fn the_users_settings_and_hooks_stay_and_come_first() {
        let user = r#"{"model": "opus", "hooks": {
            "Stop": [{"hooks": [{"type": "command", "command": "say done"}]}],
            "PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "a"}]}]
        }, "alwaysThinkingEnabled": true}"#;
        let merged = Agent::Claude.merge(user).unwrap().unwrap();
        let settings: Value = serde_json::from_str(&merged).unwrap();
        assert_eq!(settings["model"], "opus");
        assert_eq!(settings["alwaysThinkingEnabled"], true);
        let stop = commands(&merged, "Stop");
        assert_eq!(stop[0], "say done");
        assert!(stop[1].starts_with("pinfold ctl status done"));
        assert_eq!(commands(&merged, "PreToolUse"), ["a"]);
    }

    #[test]
    fn running_twice_adds_nothing() {
        let once = Agent::Claude.merge("").unwrap().unwrap();
        assert_eq!(Agent::Claude.merge(&once).unwrap(), None);
        let once = Agent::Codex.merge("model = \"o3\"\n").unwrap().unwrap();
        assert!(once.ends_with("\nmodel = \"o3\"\n"));
        assert_eq!(Agent::Codex.merge(&once).unwrap(), None);
    }

    #[test]
    fn an_older_hand_pasted_hook_counts_as_set_up() {
        let old = r#"{"hooks": {"Stop": [{"hooks": [{"command": "pinfold ctl status done"}]}]}}"#;
        let merged = Agent::Claude.merge(old).unwrap().unwrap();
        assert_eq!(commands(&merged, "Stop"), ["pinfold ctl status done"]);
        let old = "notify = [\"sh\", \"-c\", \"pinfold ctl status done\", \"x\"]\n";
        assert_eq!(Agent::Codex.merge(old).unwrap(), None);
    }

    #[test]
    fn a_malformed_file_is_refused() {
        for bad in ["{", "[]", r#"{"hooks": []}"#, r#"{"hooks": {"Stop": {}}}"#] {
            assert!(Agent::Claude.merge(bad).is_err(), "{bad}");
        }
        let error = Agent::Codex.merge("model = ").unwrap_err();
        assert!(error.contains("not valid TOML"), "{error}");
    }

    #[test]
    fn another_codex_notify_is_never_replaced() {
        let error = Agent::Codex
            .merge("notify = [\"my-notifier\"]\n")
            .unwrap_err();
        assert!(
            error.contains("my-notifier") && error.contains("notify = ["),
            "{error}"
        );
    }

    #[test]
    fn run_shows_backs_up_and_writes_only_once_confirmed() {
        let dir = std::env::temp_dir().join(format!("pinfold-setup-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, "{\"model\": \"opus\"}").unwrap();

        let mut out = Vec::new();
        let declined = run(Agent::Claude, &path, false, &mut &b"n\n"[..], &mut out);
        assert!(declined.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"model\": \"opus\"}");
        let shown = String::from_utf8(out).unwrap();
        assert!(shown.contains("- {\"model\": \"opus\"}") && shown.contains("+ "));

        run(
            Agent::Claude,
            &path,
            false,
            &mut &b"y\n"[..],
            &mut Vec::new(),
        )
        .unwrap();
        assert!(commands(&fs::read_to_string(&path).unwrap(), "Stop").len() == 1);
        let backups: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(backups.len(), 2, "{backups:?}");
        let backup = backups
            .iter()
            .find(|p| p.to_string_lossy().contains("backup-"));
        let backup = fs::read_to_string(backup.unwrap()).unwrap();
        assert_eq!(backup, "{\"model\": \"opus\"}");

        let mut out = Vec::new();
        run(Agent::Claude, &path, true, &mut &b""[..], &mut out).unwrap();
        assert!(String::from_utf8(out).unwrap().contains("already"));
        let missing = dir.join("new/config.toml");
        run(Agent::Codex, &missing, true, &mut &b""[..], &mut Vec::new()).unwrap();
        assert_eq!(fs::read_to_string(&missing).unwrap(), CODEX);
        let mode = fs::metadata(&missing).unwrap().permissions();
        assert_eq!(
            std::os::unix::fs::PermissionsExt::mode(&mode) & 0o777,
            0o600
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
