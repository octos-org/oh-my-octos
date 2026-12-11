//! `oh-my-octos run` and `setup` on the octos-minimal path.
//!
//! The first cases use a stand-in `octos-minimal` (a shell script that records
//! its arguments) and need nothing else. The `live_` cases run a real
//! octos-minimal against a real model and are skipped unless
//! `OMO_MINIMAL_BIN` is set together with the endpoint variables it reads
//! (`OPENAI_*`, or `ANTHROPIC_*` with `OMO_E2E_API_TYPE=anthropic`).
//! `live_setup_builds_from_source` also needs `OMO_E2E_BUILD=1`; it clones
//! octos (`OMO_OCTOS_REPO`, `OMO_E2E_OCTOS_REF`) and builds it.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_oh-my-octos");

fn dir(tag: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("omo-min-{tag}-"))
        .tempdir()
        .unwrap()
}

/// A stand-in octos-minimal that writes its arguments, one per line, to
/// `<dir>/args` and answers `--help` as a current (or an old) binary would.
fn fake_minimal(dir: &Path, current: bool) -> PathBuf {
    let help = if current {
        "--append-system <TEXT>"
    } else {
        "--system <TEXT>"
    };
    let path = dir.join("octos-minimal");
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in --help) echo '{help}'; exit 0;; --version) echo 'octos --minimal 0.0.0'; exit 0;; esac\n\
         printf '%s\\n' \"$@\" > '{}/args'\n",
        dir.display()
    );
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn omo(args: &[&str], cwd: &Path, envs: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(BIN);
    cmd.args(args).current_dir(cwd);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    cmd.output().unwrap()
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn run_passes_the_rules_the_project_and_the_edit_check() {
    let d = dir("run");
    let bin = d.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let fake = fake_minimal(&bin, true);
    let project = d.path().join("project");
    std::fs::create_dir(&project).unwrap();
    std::fs::write(project.join("AGENTS.md"), "Tests live in t/.").unwrap();
    let out = omo(
        &["run", "-m", "hello", "--effort", "low"],
        &project,
        &[("OMO_MINIMAL", fake.to_str().unwrap())],
    );
    assert!(out.status.success(), "{}", text(&out));
    let args = std::fs::read_to_string(bin.join("args")).unwrap();
    assert!(
        args.starts_with(
            "--tools\nbash,read,write,edit\n--append-system\n## oh-my-octos work discipline"
        ),
        "{args}"
    );
    assert!(
        args.contains("Project instructions from AGENTS.md"),
        "{args}"
    );
    assert!(args.contains("Tests live in t/."), "{args}");
    assert!(
        args.contains(&format!("--ext\ncheck='{BIN}' hook edit-check\n")),
        "{args}"
    );
    assert!(args.ends_with("-m\nhello\n--effort\nlow\n"), "{args}");
}

#[test]
fn run_refuses_an_octos_minimal_without_append_system() {
    let d = dir("old");
    let fake = fake_minimal(d.path(), false);
    let out = omo(
        &["run", "-m", "hi"],
        d.path(),
        &[("OMO_MINIMAL", fake.to_str().unwrap())],
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out).contains("setup --reinstall"), "{}", text(&out));
    assert!(!d.path().join("args").exists());
}

#[test]
fn the_edit_check_reads_the_minimal_payload() {
    let d = dir("check");
    std::fs::write(d.path().join("a.json"), "{\"a\": }").unwrap();
    let payload = serde_json::json!({
        "tool_name": "write",
        "arguments": {"path": "a.json", "content": "{\"a\": }"},
        "success": true,
        "cwd": d.path(),
    });
    let mut child = Command::new(BIN)
        .args(["hook", "edit-check"])
        .current_dir(d.path())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("edit_check a.json:"));
}

#[test]
fn setup_uses_an_installed_octos_minimal() {
    let d = dir("setup");
    let fake = fake_minimal(d.path(), true);
    let out = omo(
        &["setup"],
        d.path(),
        &[
            ("OMO_MINIMAL", fake.to_str().unwrap()),
            ("HOME", d.path().to_str().unwrap()),
            ("OPENAI_API_KEY", "x"),
            ("OPENAI_MODEL", "m"),
        ],
    );
    let t = text(&out);
    assert!(out.status.success(), "{t}");
    assert!(t.contains("octos --minimal 0.0.0"), "{t}");
    assert!(t.contains("key and model set for: openai"), "{t}");
    assert!(!d.path().join(".local/bin/octos-minimal").exists());
}

// ---------------------------------------------------------------- live

fn live() -> Option<(String, Vec<&'static str>)> {
    let bin = std::env::var("OMO_MINIMAL_BIN").ok()?;
    let anthropic = std::env::var("OMO_E2E_API_TYPE").is_ok_and(|t| t == "anthropic");
    let key = if anthropic {
        "ANTHROPIC_API_KEY"
    } else {
        "OPENAI_API_KEY"
    };
    std::env::var(key).ok()?;
    let api = if anthropic {
        vec!["--api-type", "anthropic"]
    } else {
        vec![]
    };
    Some((bin, api))
}

/// `oh-my-octos run -m <task>` in `project`; returns the output and the
/// session as saved by `--ext save=`.
fn live_run(bin: &str, api: &[&str], project: &Path, task: &str) -> (Output, String) {
    let save = project.join(".session.jsonl");
    let save_ext = format!("save={}", save.display());
    let mut args = vec!["run", "--ext", save_ext.as_str(), "--json", "-m", task];
    args.splice(1..1, api.iter().copied());
    let out = omo(&args, project, &[("OMO_MINIMAL", bin)]);
    let session = std::fs::read_to_string(&save).unwrap_or_default();
    (out, session)
}

#[test]
fn live_edit_check_feedback_and_project_rules_reach_the_model() {
    let Some((bin, api)) = live() else {
        eprintln!("skipped: OMO_MINIMAL_BIN and an endpoint are not set");
        return;
    };
    let d = dir("live1");
    std::fs::write(
        d.path().join("AGENTS.md"),
        "When you finish a task, end your answer with the line: codeword PERIWINKLE-42",
    )
    .unwrap();
    let (out, session) = live_run(
        &bin,
        &api,
        d.path(),
        "Use the write tool to create config.json with exactly this content: {\"port\": }  \
         Then read the tool result. If it reports a problem, fix the file with the edit tool.",
    );
    assert!(out.status.success(), "{}", text(&out));
    // Evidence from the session, not from the model's wording.
    assert!(
        session.contains("[hook] "),
        "no hook feedback in the session:\n{session}"
    );
    assert!(session.contains("edit_check config.json"), "{session}");
    let fixed = std::fs::read_to_string(d.path().join("config.json")).unwrap();
    assert!(
        serde_json::from_str::<serde_json::Value>(&fixed).is_ok(),
        "still broken: {fixed}"
    );
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("PERIWINKLE-42"),
        "{}",
        text(&out)
    );
}

#[test]
fn live_fixes_a_bug_in_a_small_project() {
    let Some((bin, api)) = live() else {
        eprintln!("skipped: OMO_MINIMAL_BIN and an endpoint are not set");
        return;
    };
    let d = dir("live2");
    let p = d.path();
    std::fs::write(
        p.join("stats.py"),
        "def mean(xs):\n    return sum(xs) / (len(xs) + 1)\n\n\ndef median(xs):\n    s = sorted(xs)\n    return s[len(s) // 2]\n",
    )
    .unwrap();
    std::fs::write(
        p.join("test_stats.py"),
        "from stats import mean, median\n\nassert mean([1, 2, 3]) == 2\nassert median([3, 1, 2]) == 2\nassert median([4, 1, 3, 2]) == 2.5\nprint('ok')\n",
    )
    .unwrap();
    std::fs::write(
        p.join("AGENTS.md"),
        "Run the tests with: python3 test_stats.py\n",
    )
    .unwrap();
    let (out, _) = live_run(
        &bin,
        &api,
        p,
        "The tests fail. Fix stats.py so they pass, without changing the tests.",
    );
    assert!(out.status.success(), "{}", text(&out));
    let test = Command::new("python3")
        .arg("test_stats.py")
        .current_dir(p)
        .output()
        .unwrap();
    assert!(test.status.success(), "tests still fail: {}", text(&test));
}

#[test]
fn live_setup_builds_from_source() {
    if std::env::var("OMO_E2E_BUILD").as_deref() != Ok("1") {
        eprintln!("skipped: OMO_E2E_BUILD=1 is not set");
        return;
    }
    let d = dir("build");
    let git_ref = std::env::var("OMO_E2E_OCTOS_REF").unwrap_or_else(|_| "main".into());
    // A PATH with the build tools and no octos.
    let path = "/usr/bin:/bin:/usr/sbin:/sbin";
    let cargo_home = std::env::var("CARGO_HOME")
        .unwrap_or_else(|_| format!("{}/.cargo", std::env::var("HOME").unwrap()));
    let path = format!("{cargo_home}/bin:{path}");
    let mut envs = vec![
        ("HOME", d.path().to_str().unwrap().to_string()),
        ("PATH", path),
        ("CARGO_HOME", cargo_home),
    ];
    for k in [
        "RUSTUP_HOME",
        "OMO_OCTOS_REPO",
        "CARGO_HTTP_PROXY",
        "HTTPS_PROXY",
    ] {
        if let Ok(v) = std::env::var(k) {
            envs.push((k, v));
        }
    }
    if std::env::var("RUSTUP_HOME").is_err() {
        envs.push((
            "RUSTUP_HOME",
            format!("{}/.rustup", std::env::var("HOME").unwrap()),
        ));
    }
    let envs: Vec<(&str, &str)> = envs.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let out = omo(&["setup", "--octos-ref", &git_ref], d.path(), &envs);
    let t = text(&out);
    assert!(out.status.success(), "{t}");
    let installed = d.path().join(".local/bin/octos-minimal");
    assert!(installed.is_file(), "{t}");
    let help = Command::new(&installed).arg("--help").output().unwrap();
    assert!(String::from_utf8_lossy(&help.stdout).contains("--append-system"));
    // The new binary is found where setup put it, with no OMO_MINIMAL.
    let again = omo(&["setup"], d.path(), &envs);
    assert!(
        text(&again).contains(installed.to_str().unwrap()),
        "{}",
        text(&again)
    );
}
