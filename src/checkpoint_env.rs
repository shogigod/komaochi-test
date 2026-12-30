//! Mandatory checkpoint gate for long programs: exact search
//! and strategy probes refuse to start without a checkpoint
//! path, because the machine may restart at any time and a
//! checkpoint-free long run loses everything. The gate is
//! mechanical, not a convention: entry points call
//! `require_checkpoint_or_exit` before any search starts, and
//! the architecture test pins every binary to the gate or to
//! an explicit short-program exemption.

use std::path::PathBuf;

// Widest allowed save interval: a larger interval is a
// checkpoint in name only, so it is refused like a missing one.
pub const MAX_CHECKPOINT_INTERVAL: u64 = 50_000_000;

// Checkpoint configuration parsed from the environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckpointEnv {
    pub path: PathBuf,
    pub interval: u64,
}

// Parse CHECKPOINT / CHECKPOINT_NODES values. Missing or
// empty CHECKPOINT, a non-numeric or zero interval, and an
// interval over the maximum are all errors, never defaults:
// silently repairing the configuration is how a long run
// ends up checkpoint-free while looking configured.
pub fn parse_checkpoint_env(
    checkpoint: Option<&str>,
    nodes: Option<&str>,
    default_interval: u64,
) -> Result<CheckpointEnv, String> {
    let Some(path) = checkpoint.map(str::trim).filter(|p| !p.is_empty()) else {
        return Err("CHECKPOINT is required: long programs must checkpoint and \
             resume, because the machine may restart at any time. Set \
             CHECKPOINT=<path outside the repo and outside /tmp>, \
             optionally CHECKPOINT_NODES=<save interval in nodes>."
            .to_string());
    };
    let interval = match nodes {
        None => default_interval,
        Some(raw) => raw
            .trim()
            .parse::<u64>()
            .map_err(|_| format!("CHECKPOINT_NODES must be a positive integer, got {raw:?}"))?,
    };
    if interval == 0 || interval > MAX_CHECKPOINT_INTERVAL {
        return Err(format!(
            "CHECKPOINT_NODES must be between 1 and \
             {MAX_CHECKPOINT_INTERVAL}, got {interval}"
        ));
    }
    Ok(CheckpointEnv {
        path: PathBuf::from(path),
        interval,
    })
}

// Filesystem checks the pure parser cannot do: the parent
// directory must already exist (a typo must fail at startup,
// not at the first periodic save), the path must not be a
// directory, must not live on the small /tmp tmpfs, and must
// not live inside the current git worktree, where checkpoint
// state would dirty the repo and risk being committed.
fn validate_checkpoint_path(path: &std::path::Path) -> Result<(), String> {
    if path.is_dir() {
        return Err(format!("CHECKPOINT is a directory: {}", path.display()));
    }
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => std::path::Path::new("."),
    };
    let parent = parent.canonicalize().map_err(|_| {
        format!(
            "CHECKPOINT parent directory does not exist: {}",
            parent.display()
        )
    })?;
    if parent.starts_with("/tmp") {
        return Err(format!(
            "CHECKPOINT must not be under /tmp (small tmpfs): {}",
            path.display()
        ));
    }
    // Nearest ancestor of the working directory holding .git
    // is the worktree root; checkpoint state stays outside it.
    let mut dir = std::env::current_dir().unwrap_or_default();
    loop {
        if dir.join(".git").exists() {
            if parent.starts_with(&dir) {
                return Err(format!(
                    "CHECKPOINT must be outside the repo worktree: {}",
                    path.display()
                ));
            }
            break;
        }
        if !dir.pop() {
            break;
        }
    }
    Ok(())
}

// Entry-point gate: parse and validate, print the enabled
// configuration as startup evidence, or exit(2) before any
// search work starts.
pub fn require_checkpoint_or_exit(default_interval: u64) -> CheckpointEnv {
    let checkpoint = std::env::var("CHECKPOINT").ok();
    let nodes = std::env::var("CHECKPOINT_NODES").ok();
    let parsed = parse_checkpoint_env(checkpoint.as_deref(), nodes.as_deref(), default_interval)
        .and_then(|env| validate_checkpoint_path(&env.path).map(|()| env));
    match parsed {
        Ok(env) => {
            eprintln!(
                "checkpoint enabled: path={} interval_nodes={}",
                env.path.display(),
                env.interval
            );
            env
        }
        Err(message) => {
            eprintln!("refusing to start: {message}");
            std::process::exit(2);
        }
    }
}
