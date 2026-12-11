//! `oh-my-octos run`: start `octos-minimal` with the same defaults the skill
//! gives the full octos. The minimal binary has no skills and no hook
//! configuration, so they go in through its flags:
//!
//! - the work rules and the project's instructions: `--append-system`
//! - the edit check: `--ext check=<this binary> hook edit-check`
//! - the file tools: `--tools bash,read,write,edit` unless `--tools` is given
//!
//! Every other argument is passed to `octos-minimal` as it is.

use crate::hooks::project_context;
use crate::util::which;
use std::path::PathBuf;
use std::process::Command;

pub const DISCIPLINE: &str = include_str!("../prompts/discipline.md");

/// Where `octos-minimal` is looked for, in order. The first entry is the
/// program, the rest are arguments that come before the user's.
pub fn find_minimal() -> Option<Vec<String>> {
    if let Some(path) = std::env::var_os("OMO_MINIMAL").filter(|p| !p.is_empty()) {
        return Some(vec![path.to_string_lossy().into_owned()]);
    }
    if let Some(path) = which("octos-minimal") {
        return Some(vec![path.to_string_lossy().into_owned()]);
    }
    let local = local_bin().join("octos-minimal");
    if local.is_file() {
        return Some(vec![local.to_string_lossy().into_owned()]);
    }
    // The full binary carries the same entry.
    which("octos").map(|path| vec![path.to_string_lossy().into_owned(), "--minimal".into()])
}

pub fn local_bin() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join(".local")
        .join("bin")
}

/// Whether this `octos-minimal` takes `--append-system` and `--ext check=`
/// (octos main from PR #4191 on).
pub fn supports_hooks(minimal: &[String]) -> bool {
    let out = Command::new(&minimal[0])
        .args(&minimal[1..])
        .arg("--help")
        .output();
    out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("--append-system"))
}

/// The text added to the minimal binary's system prompt.
pub fn appended_prompt(root: &std::path::Path) -> String {
    let mut text = DISCIPLINE.trim_end().to_string();
    let context = project_context::render(root, true);
    if !context.is_empty() {
        text.push_str("\n\n");
        text.push_str(context.trim_end());
    }
    text
}

/// The full argument list for `octos-minimal`, from the user's arguments.
pub fn minimal_args(user: &[String], appended: String, check: Option<String>) -> Vec<String> {
    let mut args = Vec::new();
    let mut appended = appended;
    let mut tools_given = false;
    let mut i = 0;
    while i < user.len() {
        let a = &user[i];
        // A user's own --append-system goes after ours: the flag takes one value.
        if a == "--append-system" && i + 1 < user.len() {
            appended.push_str("\n\n");
            appended.push_str(&user[i + 1]);
            i += 2;
            continue;
        }
        if let Some(v) = a.strip_prefix("--append-system=") {
            appended.push_str("\n\n");
            appended.push_str(v);
            i += 1;
            continue;
        }
        tools_given |= a == "--tools" || a.starts_with("--tools=");
        args.push(a.clone());
        i += 1;
    }
    let mut out = Vec::new();
    if !tools_given {
        out.extend(["--tools".into(), "bash,read,write,edit".into()]);
    }
    out.extend(["--append-system".into(), appended]);
    if let Some(check) = check {
        out.extend(["--ext".into(), format!("check={check}")]);
    }
    out.extend(args);
    out
}

/// The `--ext check=` command that runs this binary's edit check, or `None`
/// when the path cannot be passed that way (`--ext` splits on commas).
pub fn check_command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let exe = exe.to_str()?;
    if exe.contains(',') {
        return None;
    }
    // Run through `bash -c`: quote the path, which may contain spaces.
    Some(format!("'{}' hook edit-check", exe.replace('\'', r"'\''")))
}

pub fn run(user: &[String]) -> i32 {
    let Some(minimal) = find_minimal() else {
        eprintln!(
            "oh-my-octos: octos-minimal not found (looked at $OMO_MINIMAL, PATH, ~/.local/bin, `octos --minimal`).\n\
             Install it with: oh-my-octos setup"
        );
        return 1;
    };
    if !supports_hooks(&minimal) {
        eprintln!(
            "oh-my-octos: {} does not take --append-system; it predates the octos main this needs.\n\
             Install a current one with: oh-my-octos setup --reinstall",
            minimal.join(" ")
        );
        return 1;
    }
    let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let check = check_command();
    if check.is_none() {
        eprintln!("oh-my-octos: the binary's path contains a comma; the edit check is off");
    }
    let args = minimal_args(user, appended_prompt(&root), check);
    let mut cmd = Command::new(&minimal[0]);
    cmd.args(&minimal[1..]).args(&args);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let err = cmd.exec();
        eprintln!("oh-my-octos: could not start {}: {err}", minimal[0]);
        1
    }
    #[cfg(not(unix))]
    match cmd.status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(err) => {
            eprintln!("oh-my-octos: could not start {}: {err}", minimal[0]);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn defaults_go_first_and_user_arguments_pass_through() {
        let out = minimal_args(
            &s(&["-m", "hi", "--effort", "low"]),
            "R".into(),
            Some("C".into()),
        );
        assert_eq!(
            out,
            s(&[
                "--tools",
                "bash,read,write,edit",
                "--append-system",
                "R",
                "--ext",
                "check=C",
                "-m",
                "hi",
                "--effort",
                "low"
            ])
        );
    }

    #[test]
    fn the_users_tools_and_appended_text_are_kept() {
        let out = minimal_args(
            &s(&["--tools", "bash", "--append-system", "U", "-m", "x"]),
            "R".into(),
            None,
        );
        assert_eq!(
            out,
            s(&["--append-system", "R\n\nU", "--tools", "bash", "-m", "x"])
        );
    }

    #[test]
    fn the_prompt_carries_the_rules_and_the_octos_dir_instructions() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(".octos")).unwrap();
        std::fs::write(dir.path().join(".octos/AGENTS.md"), "use tabs").unwrap();
        let text = appended_prompt(dir.path());
        assert!(text.starts_with("## oh-my-octos work discipline"));
        assert!(text.contains("Project instructions from .octos/AGENTS.md"));
        assert!(text.contains("use tabs"));
        assert!(!text.contains("budget guard"));
    }
}
