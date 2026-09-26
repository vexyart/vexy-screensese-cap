//! this_file: tools/overlay/apps/desktop/src-tauri/src/vexy_exporter.rs
//!
//! The editor's way to the exporter (`screensese`): keystroke, click and caption overlays, and
//! Timeflex. The exporter is a separate program under its own licence; this file only finds it and
//! runs it as a child process, passing a recording's path and reading what it prints. Nothing of it
//! is linked or copied into the app, which is where `LICENSING.md` draws the line.
//!
//! It is not bundled yet, so it has to be installed (`uv tool install vexy-screensese`). A GUI app
//! on macOS starts with a bare PATH, so the usual places are looked in by name, and the same places
//! are put on the child's PATH, because the exporter in turn needs `ffmpeg`.

use std::path::{Path, PathBuf};
use std::process::Stdio;

const EXPORTER_ENV: &str = "SCREENSESE_EXPORTER";
const NOT_FOUND: &str = "The screensese exporter is not installed. Install it with `uv tool install vexy-screensese` \
    (and ffmpeg, e.g. `brew install ffmpeg`), or point SCREENSESE_EXPORTER at it.";

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// Directories a command-line tool is usually installed into, which a GUI app's PATH leaves out.
fn usual_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = home() {
        dirs.push(home.join(".local").join("bin"));
        dirs.push(home.join(".cargo").join("bin"));
    }
    // Homebrew's ffmpeg variants are "keg-only": not linked into /opt/homebrew/bin.
    for dir in [
        "/opt/homebrew/bin",
        "/opt/homebrew/opt/ffmpeg/bin",
        "/opt/homebrew/opt/ffmpeg-full/bin",
        "/usr/local/bin",
        "/usr/local/opt/ffmpeg/bin",
        "/usr/bin",
        "/bin",
    ] {
        dirs.push(PathBuf::from(dir));
    }
    dirs
}

/// Settings > CLI installs a `screensese` of its own there: the recorder's half, which has none of
/// the exporter's commands. It must not be mistaken for the exporter.
fn is_recorder_shim(path: &Path) -> bool {
    path.components().any(|part| part.as_os_str() == ".screensese")
}

pub fn candidates() -> Vec<PathBuf> {
    let name = if cfg!(windows) { "screensese.exe" } else { "screensese" };
    let mut found: Vec<PathBuf> = std::env::var_os(EXPORTER_ENV).map(PathBuf::from).into_iter().collect();
    let on_path = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default();
    found.extend(usual_dirs().into_iter().chain(on_path).map(|dir| dir.join(name)));
    found.retain(|path| !is_recorder_shim(path));
    found
}

pub fn find() -> Result<PathBuf, String> {
    candidates().into_iter().find(|path| path.is_file()).ok_or_else(|| NOT_FOUND.to_string())
}

fn child_path() -> std::ffi::OsString {
    let current = std::env::var_os("PATH").unwrap_or_default();
    let all = usual_dirs().into_iter().chain(std::env::split_paths(&current));
    std::env::join_paths(all).unwrap_or(current)
}

/// Kill a process and everything it started. The exporter runs ffmpeg; killing only the exporter
/// would leave ffmpeg encoding, re-parented, into the file the user chose. On Unix the child leads
/// a process group of its own and the group is signalled; on Windows `taskkill /T` walks the tree.
fn kill_tree(pid: u32) {
    let mut killer = if cfg!(windows) {
        let mut command = std::process::Command::new("taskkill");
        command.args(["/T", "/F", "/PID", &pid.to_string()]);
        command
    } else {
        let mut command = std::process::Command::new("/bin/kill");
        command.args(["-KILL", "--", &format!("-{pid}")]);
        command
    };
    let _ = killer.stdout(Stdio::null()).stderr(Stdio::null()).status();
}

/// Kills the tree when dropped, unless told the process ended by itself: if the task that waits
/// is dropped (the window closed, the app quit), nothing is left running.
struct Tree {
    pid: Option<u32>,
}

impl Tree {
    fn ended(&mut self) {
        self.pid = None;
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        if let Some(pid) = self.pid {
            kill_tree(pid);
        }
    }
}

/// The exporters that editor windows are waiting for, by window: each window has its own menu,
/// its own progress and its own Cancel, and one window's Cancel must not reach another's export.
struct Job {
    /// Which run this entry belongs to: only that run may take it out again.
    id: u64,
    /// None until the process exists. A Cancel in between is remembered and acted on at once.
    pid: Option<u32>,
    cancelled: bool,
}

static JOBS: std::sync::Mutex<Option<std::collections::HashMap<String, Job>>> = std::sync::Mutex::new(None);
static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn jobs<T>(work: impl FnOnce(&mut std::collections::HashMap<String, Job>) -> T) -> T {
    let mut guard = JOBS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    work(guard.get_or_insert_with(Default::default))
}

pub const CANCELLED_MESSAGE: &str = "cancelled";
const BUSY_MESSAGE: &str = "this window is already running the exporter";

/// A window's place in `JOBS`. Taken under the lock before anything is started, so that two
/// requests from one window cannot both find it free; given back however the run ends (finished,
/// failed, or dropped half way when the window closes), and only by the run that took it.
struct Reserved {
    window: String,
    id: u64,
}

impl Reserved {
    fn take(window: &str) -> Result<Self, String> {
        let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        jobs(|all| {
            if all.contains_key(window) {
                return Err(BUSY_MESSAGE.to_string());
            }
            all.insert(window.to_string(), Job { id, pid: None, cancelled: false });
            Ok(Self { window: window.to_string(), id })
        })
    }

    /// The process exists now. True when a Cancel arrived while it was being started.
    fn started(&self, pid: Option<u32>) -> bool {
        jobs(|all| match all.get_mut(&self.window) {
            Some(job) if job.id == self.id => {
                job.pid = pid;
                job.cancelled
            }
            _ => false,
        })
    }

    fn cancelled(&self) -> bool {
        jobs(|all| all.get(&self.window).is_some_and(|job| job.id == self.id && job.cancelled))
    }
}

impl Drop for Reserved {
    fn drop(&mut self) {
        jobs(|all| {
            if all.get(&self.window).is_some_and(|job| job.id == self.id) {
                all.remove(&self.window);
            }
        });
    }
}

/// Stop the exporter this window started, and what it started. True when there was one.
pub fn cancel(window: &str) -> bool {
    let found = jobs(|all| {
        all.get_mut(window).map(|job| {
            job.cancelled = true;
            job.pid
        })
    });
    if let Some(Some(pid)) = found {
        kill_tree(pid);
    }
    found.is_some()
}

/// `PROGRESS done total`, which the exporter prints on stderr with `--progress`, as a fraction.
pub fn progress_of(line: &str) -> Option<f64> {
    let mut parts = line.strip_prefix("PROGRESS ")?.split_whitespace();
    let (done, total): (f64, f64) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    (total > 0.0 && done >= 0.0 && done.is_finite()).then(|| (done / total).min(1.0))
}

/// Run the exporter to the end and return what it printed. `progress` hears every fraction it
/// reports. Its own error text is passed on: it is written for people.
pub async fn run(window: &str, args: &[String], progress: impl Fn(f64)) -> Result<String, String> {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt};
    let reserved = Reserved::take(window)?;
    let exporter = find()?;
    let mut command = tokio::process::Command::new(&exporter);
    command
        .args(args)
        .env("PATH", child_path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command
        .spawn()
        .map_err(|error| format!("cannot run {}: {error}", exporter.display()))?;
    let mut tree = Tree { pid: child.id() };
    if reserved.started(child.id()) {
        drop(tree); // cancelled while starting: kill it now
        return Err(CANCELLED_MESSAGE.to_string());
    }

    let mut said = Vec::new();
    let mut lines = tokio::io::BufReader::new(child.stderr.take().expect("stderr was piped")).lines();
    let mut printed = String::new();
    let mut stdout = child.stdout.take().expect("stdout was piped");
    let (_, status) = tokio::join!(
        async {
            while let Ok(Some(line)) = lines.next_line().await {
                match progress_of(&line) {
                    Some(fraction) => progress(fraction),
                    None => said.push(line),
                }
            }
        },
        async {
            let _ = stdout.read_to_string(&mut printed).await;
            child.wait().await
        }
    );
    let cancelled = reserved.cancelled();
    drop(reserved);
    tree.ended();
    let status = status.map_err(|error| format!("cannot run {}: {error}", exporter.display()))?;
    if cancelled {
        return Err(CANCELLED_MESSAGE.to_string());
    }
    if status.success() {
        return Ok(printed.trim().to_string());
    }
    let last = said.iter().rev().find(|line| !line.trim().is_empty()).map_or("it gave no reason", |l| l.as_str());
    Err(format!("screensese failed: {}", last.trim()))
}

/// A name for one render, given to the exporter as `--job`, which then renders into exactly
/// `.<name>.<job>.partial.<ext>` beside the target (and refuses if that exists).
pub fn job_name() -> String {
    format!("app-{}-{}", std::process::id(), NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}

pub fn partial_path(output: &Path, job: &str) -> Option<PathBuf> {
    let (dir, stem) = (output.parent()?, output.file_stem()?.to_str()?);
    let extension = output.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    Some(dir.join(format!(".{stem}.{job}.partial{extension}")))
}

/// A killed exporter cannot tidy up after itself, so the app does: exactly the one file this run
/// was told to use, if it is a regular file. Never by pattern: another render aimed at the same
/// name (another window, a terminal) has a partial file of its own, which looks just the same.
pub fn remove_partial(output: &Path, job: &str) -> bool {
    partial_path(output, job).is_some_and(|path| {
        std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_file()) && std::fs::remove_file(&path).is_ok()
    })
}

/// The arguments for one of the editor's three requests. `kind` is "timeflex", "burn" or "overlay".
pub fn arguments(kind: &str, bundle: &Path, output: Option<&str>, job: &str) -> Result<Vec<String>, String> {
    let bundle = bundle.to_string_lossy().to_string();
    match (kind, output) {
        ("timeflex", _) => Ok(vec!["timeflex".into(), bundle, "--plan".into()]),
        // The bundle's screensese.toml. For "settings-set", `output` carries the JSON to save; the
        // exporter checks it as strictly as it checks the file when it reads it.
        ("settings", _) => Ok(vec!["settings".into(), bundle]),
        ("settings-set", Some(json)) => Ok(vec!["settings".into(), bundle, format!("--set={json}")]),
        ("settings-set", None) => Err("settings-set needs the settings to save".into()),
        ("burn" | "overlay", Some(output)) => Ok(vec![
            kind.into(),
            bundle,
            format!("--output={output}"),
            format!("--job={job}"),
            "--progress".into(),
        ]),
        ("burn" | "overlay", None) => Err(format!("{kind} needs somewhere to write to")),
        (other, _) => Err(format!("unknown request {other:?}; use timeflex, burn, overlay, settings or settings-set")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recorders_own_shim_is_never_taken_for_the_exporter() {
        assert!(is_recorder_shim(Path::new("/Users/someone/.screensese/bin/screensese")));
        assert!(!is_recorder_shim(Path::new("/Users/someone/.local/bin/screensese")));
        assert!(candidates().iter().all(|path| !is_recorder_shim(path)));
    }

    #[test]
    fn the_usual_install_places_are_looked_in_whatever_path_the_app_was_given() {
        let looked: Vec<String> = candidates().iter().map(|p| p.to_string_lossy().to_string()).collect();
        assert!(looked.iter().any(|p| p.ends_with(".local/bin/screensese") || p.ends_with(".local\\bin\\screensese.exe")));
        assert!(child_path().to_string_lossy().contains("homebrew"), "ffmpeg lives there on most Macs");
    }

    #[test]
    fn requests_become_the_exporters_own_command_lines() {
        let bundle = Path::new("/r/Demo.cap");
        assert_eq!(arguments("timeflex", bundle, None, "j").unwrap(), ["timeflex", "/r/Demo.cap", "--plan"]);
        assert_eq!(
            arguments("burn", bundle, Some("/out/a.mp4"), "app-1-2").unwrap(),
            ["burn", "/r/Demo.cap", "--output=/out/a.mp4", "--job=app-1-2", "--progress"]
        );
        assert!(arguments("overlay", bundle, None, "j").unwrap_err().contains("somewhere to write"));
        assert!(arguments("upload", bundle, None, "j").unwrap_err().contains("unknown request"));
        assert_eq!(arguments("settings", bundle, None, "j").unwrap(), ["settings", "/r/Demo.cap"]);
        assert_eq!(
            arguments("settings-set", bundle, Some(r#"{"options":{"keys":false}}"#), "j").unwrap(),
            ["settings", "/r/Demo.cap", r#"--set={"options":{"keys":false}}"#],
            "one argument, never through a shell: quotes and spaces in it are data"
        );
        assert!(arguments("settings-set", bundle, None, "j").is_err());
    }

    #[cfg(unix)]
    fn alive(pid: &str) -> bool {
        std::process::Command::new("/bin/kill")
            .args(["-0", pid])
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    /// One test, because both set the same environment variable and tests run side by side.
    #[cfg(unix)]
    #[tokio::test]
    async fn dropping_the_wait_kills_the_exporter_and_what_it_started() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("vexy-exporter-tree-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (fake, pids) = (dir.join("screensese"), dir.join("pids"));
        // Stands in for the exporter with ffmpeg under it: a child that would run for a minute.
        let script = format!("#!/bin/sh\nsleep 60 &\necho $$ $! > {}\nwait\n", pids.display());
        std::fs::write(&fake, script).unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        // SAFETY: tests of this module that set this variable are this one and the next, in turn.
        unsafe { std::env::set_var(EXPORTER_ENV, &fake) };
        let waited = tokio::time::timeout(std::time::Duration::from_millis(1500), run("editor-1", &["burn".into()], |_| {})).await;
        assert!(waited.is_err(), "the stand-in never ends by itself: the wait was dropped");
        let written = std::fs::read_to_string(&pids).expect("the stand-in did start");
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        for pid in written.split_whitespace() {
            assert!(!alive(pid), "process {pid} outlived the request");
        }
        assert!(!cancel("editor-1"), "and the window is free again, not busy for ever");
        failing_exporter_is_reported(&dir).await;
        cancelling_stops_it_and_says_so(&dir).await;
        unsafe { std::env::remove_var(EXPORTER_ENV) };
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn after_a_cancel_exactly_this_runs_partial_file_is_removed() {
        let dir = std::env::temp_dir().join(format!("vexy-exporter-partials-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Two renders aimed at one name at the same time, whichever started first, and a good export.
        for name in [".talk.app-1-7.partial.mp4", ".talk.app-1-8.partial.mp4", ".talk.x9y.partial.mp4", "talk.mp4"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let output = dir.join("talk.mp4");
        assert_eq!(partial_path(&output, "app-1-7").unwrap(), dir.join(".talk.app-1-7.partial.mp4"));
        assert!(remove_partial(&output, "app-1-7"));
        assert!(!remove_partial(&output, "app-1-7"), "already gone");
        let mut left: Vec<String> =
            std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        left.sort();
        assert_eq!(left, [".talk.app-1-8.partial.mp4", ".talk.x9y.partial.mp4", "talk.mp4"], "the others are not ours");
        std::fs::create_dir(dir.join(".talk.app-1-9.partial.mp4")).unwrap();
        assert!(!remove_partial(&output, "app-1-9"), "only a regular file");
        assert_ne!(job_name(), job_name());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn two_requests_from_one_window_at_once_reserve_it_exactly_once() {
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(8));
        let won: usize = (0..8)
            .map(|_| {
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    let taken = Reserved::take("editor-race");
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    taken.is_ok()
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .filter_map(|thread| thread.join().ok())
            .filter(|won| *won)
            .count();
        assert_eq!(won, 1, "released together, exactly one finds the window free");
        assert!(Reserved::take("editor-race").is_ok(), "and it is free again once that one is done");
    }

    #[test]
    fn a_cancel_that_arrives_while_the_process_is_being_started_is_not_lost() {
        let reserved = Reserved::take("editor-early").unwrap();
        assert!(cancel("editor-early"), "there is a job, though no process yet");
        assert!(reserved.started(Some(4_000_000)), "so the run learns of it the moment the process exists");
        let stale = Reserved { window: "editor-early".into(), id: reserved.id + 1_000 };
        drop(stale);
        assert!(cancel("editor-early"), "an entry is given back only by the run that took it");
    }

    #[test]
    fn progress_lines_are_fractions_and_anything_else_is_not() {
        assert_eq!(progress_of("PROGRESS 30 120"), Some(0.25));
        assert_eq!(progress_of("PROGRESS 500 120"), Some(1.0), "never past the end");
        for not in ["INFO    rendering 120 frames", "PROGRESS", "PROGRESS 1", "PROGRESS a b", "PROGRESS 1 0", "PROGRESS -1 5"] {
            assert_eq!(progress_of(not), None, "{not}");
        }
    }

    #[cfg(unix)]
    async fn cancelling_stops_it_and_says_so(dir: &Path) {
        use std::os::unix::fs::PermissionsExt;
        let fake = dir.join("screensese");
        std::fs::write(&fake, "#!/bin/sh\necho 'PROGRESS 5 10' >&2\nsleep 60 &\nwait\n").unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let heard = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let hears = heard.clone();
        let running =
            tokio::spawn(async move { run("editor-1", &["burn".into()], move |f| hears.lock().unwrap().push(f)).await });
        tokio::time::sleep(std::time::Duration::from_millis(700)).await;
        assert_eq!(
            run("editor-1", &["burn".into()], |_| {}).await,
            Err(BUSY_MESSAGE.to_string()),
            "one at a time per window"
        );
        assert!(!cancel("editor-2"), "another window's Cancel does not reach this export");
        assert!(cancel("editor-1"), "its own does");
        let outcome = tokio::time::timeout(std::time::Duration::from_secs(5), running).await;
        assert_eq!(outcome.unwrap().unwrap(), Err(CANCELLED_MESSAGE.to_string()));
        assert_eq!(*heard.lock().unwrap(), vec![0.5], "and its progress had been heard");
        assert!(!cancel("editor-1"), "nothing is left to cancel");
    }

    #[cfg(unix)]
    async fn failing_exporter_is_reported(dir: &Path) {
        use std::os::unix::fs::PermissionsExt;
        let fake = dir.join("screensese");
        std::fs::write(&fake, "#!/bin/sh\necho 'INFO    working' >&2\necho 'no such bundle: /nope' >&2\nexit 2\n").unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let error = run("editor-1", &["info".into(), "/nope".into()], |_| {}).await.unwrap_err();
        assert_eq!(error, "screensese failed: no such bundle: /nope", "in its own last words");
    }
}
