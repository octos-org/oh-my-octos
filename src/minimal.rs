//! `oh-my-octos setup` for `octos-minimal`, the default: one executable in
//! `~/.local/bin`, no service, no configuration directory. An existing one is
//! used as it is. Otherwise the release archive for this platform is fetched
//! and its SHA-256 checked; without one, the minimal sources are exported
//! from the octos repository and built with cargo.

use crate::run::{find_minimal, local_bin, supports_hooks};
use crate::setup::{capture, fail, note, ok, step, verify_archive};
use crate::util::which;
use std::path::{Path, PathBuf};

pub const OCTOS_REPO: &str = "https://github.com/octos-org/octos";

/// The release target of the `octos-minimal-<target>.tar.gz` archive.
pub fn release_target() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Some("aarch64-apple-darwin"),
        ("macos", "x86_64") => Some("x86_64-apple-darwin"),
        ("linux", "x86_64") => Some("x86_64-unknown-linux-musl"),
        ("linux", "aarch64") => Some("aarch64-unknown-linux-musl"),
        _ => None,
    }
}

/// Copy `src` to `<bin_dir>/octos-minimal`, executable.
fn place(src: &Path, bin_dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(bin_dir).map_err(|e| e.to_string())?;
    let dest = bin_dir.join("octos-minimal");
    // A new file, not an overwrite: a running copy keeps its own.
    let staged = bin_dir.join(".octos-minimal.new");
    std::fs::copy(src, &staged).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
    }
    std::fs::rename(&staged, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// Unpack a verified release archive and install the `octos-kernel` inside it.
pub fn install_archive(dir: &Path, asset: &str, bin_dir: &Path) -> Result<PathBuf, String> {
    verify_archive(dir, asset)?;
    let (unpacked, out) = capture(&["tar", "-xzf", asset], Some(dir), 120);
    if !unpacked {
        return Err(format!("unpack failed: {}", out.trim()));
    }
    let name = asset.trim_end_matches(".tar.gz");
    let exe = dir.join(name).join("octos-kernel");
    if !exe.is_file() {
        return Err(format!("{asset} has no {name}/octos-kernel"));
    }
    place(&exe, bin_dir)
}

fn from_release(target: &str, bin_dir: &Path) -> Result<PathBuf, String> {
    let asset = format!("octos-minimal-{target}.tar.gz");
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    for name in [asset.clone(), format!("{asset}.sha256")] {
        let url = format!("{OCTOS_REPO}/releases/latest/download/{name}");
        let (fetched, out) = capture(&["curl", "-fsSL", &url, "-o", &name], Some(tmp.path()), 300);
        if !fetched {
            return Err(format!("no {name} in the latest release ({})", out.trim()));
        }
    }
    install_archive(tmp.path(), &asset, bin_dir)
}

/// Export the minimal workspace from a shallow clone of `git_ref` and build it.
fn octos_repo() -> String {
    std::env::var("OMO_OCTOS_REPO").unwrap_or_else(|_| OCTOS_REPO.into())
}

fn from_source(git_ref: &str, bin_dir: &Path) -> Result<PathBuf, String> {
    for tool in ["git", "python3", "cargo"] {
        if which(tool).is_none() {
            return Err(format!("building from source needs {tool} on PATH"));
        }
    }
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let repo = octos_repo();
    let clone = tmp.path().join("octos");
    let src = tmp.path().join("minimal-src");
    let (cloned, out) = capture(
        &[
            "git",
            "clone",
            "--depth",
            "1",
            "--branch",
            git_ref,
            &repo,
            clone.to_str().unwrap(),
        ],
        None,
        600,
    );
    if !cloned {
        return Err(format!("git clone failed: {}", out.trim()));
    }
    let export = clone.join("scripts").join("export-minimal.py");
    let (exported, out) = capture(
        &["python3", export.to_str().unwrap(), src.to_str().unwrap()],
        None,
        120,
    );
    if !exported {
        return Err(format!("export-minimal.py failed: {}", out.trim()));
    }
    println!("    building (about a minute)");
    let (built, out) = capture(
        &[
            "cargo",
            "build",
            "--release",
            "-p",
            "octos-drivers",
            "--features",
            "minimal",
        ],
        Some(&src),
        1800,
    );
    if !built {
        let tail: Vec<&str> = out.lines().rev().take(15).collect();
        let tail: Vec<&str> = tail.into_iter().rev().collect();
        return Err(format!("cargo build failed:\n{}", tail.join("\n")));
    }
    place(&src.join("target/release/octos-kernel"), bin_dir)
}

/// The protocols whose key and model are set in the environment, as
/// `octos-minimal` reads them (`--api-type openai` is its default).
fn endpoints() -> Vec<&'static str> {
    let set = |name: String| std::env::var(name).is_ok_and(|v| !v.is_empty());
    [("openai", "OPENAI"), ("anthropic", "ANTHROPIC")]
        .into_iter()
        .filter(|(_, api)| {
            set(format!("{api}_API_KEY"))
                && (set(format!("{api}_MODEL")) || set("OCTOS_MODEL".into()))
        })
        .map(|(name, _)| name)
        .collect()
}

pub struct Options {
    pub reinstall: bool,
    pub octos_ref: String,
}

pub fn run(o: &Options) -> i32 {
    step("octos-minimal");
    let found = find_minimal().filter(|m| !o.reinstall && supports_hooks(m));
    let minimal = match found {
        Some(m) => m,
        None => {
            if let Some(old) = find_minimal().filter(|_| !o.reinstall) {
                note(&format!(
                    "{} predates --append-system; installing a current one",
                    old.join(" ")
                ));
            }
            let bin_dir = local_bin();
            // A release archive only for the default ref; a given ref is built.
            let release = match release_target() {
                Some(target) if o.octos_ref == "main" => Some(from_release(target, &bin_dir)),
                _ => None,
            };
            let installed = match release {
                Some(Ok(dest)) if supports_hooks(&[dest.to_string_lossy().into_owned()]) => {
                    Ok(dest)
                }
                other => {
                    match other {
                        Some(Ok(_)) => note("the release archive predates --append-system"),
                        Some(Err(e)) => note(&e),
                        None => {}
                    }
                    println!(
                        "    building octos-minimal from {} ({})",
                        octos_repo(),
                        o.octos_ref
                    );
                    from_source(&o.octos_ref, &bin_dir)
                }
            };
            match installed {
                Ok(dest) => vec![dest.to_string_lossy().into_owned()],
                Err(e) => return fail(&e),
            }
        }
    };
    let (_, version) = capture(
        &minimal
            .iter()
            .map(String::as_str)
            .chain(["--version"])
            .collect::<Vec<_>>(),
        None,
        30,
    );
    ok(&format!("{} ({})", minimal.join(" "), version.trim()));
    if !supports_hooks(&minimal) {
        return fail("this octos-minimal does not take --append-system");
    }
    if minimal[0].starts_with(&*local_bin().to_string_lossy()) && which("octos-minimal").is_none() {
        note("~/.local/bin is not on PATH; add it to your shell profile");
    }

    step("model endpoint");
    let apis = endpoints();
    if apis.is_empty() {
        note(
            "no key and model in the environment yet; octos-minimal reads its endpoint from variables only:",
        );
        println!(
            "      export OPENAI_API_KEY=... OPENAI_BASE_URL=https://your-endpoint/v1 OPENAI_MODEL=your-model"
        );
        println!(
            "      (an Anthropic endpoint: ANTHROPIC_API_KEY, ANTHROPIC_BASE_URL, ANTHROPIC_MODEL, and --api-type anthropic)"
        );
    } else {
        ok(&format!("key and model set for: {}", apis.join(", ")));
        if apis == ["anthropic"] {
            note("pass --api-type anthropic to oh-my-octos run");
        }
    }

    step("next");
    println!(
        "    oh-my-octos run                             # a conversation, one message per line"
    );
    println!("    oh-my-octos run -m \"fix the failing test\"   # one message, then exit");
    println!(
        "    oh-my-octos setup --full                    # the full octos instead (server, skills, packs)"
    );
    0
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;

    #[test]
    fn a_verified_archive_installs_its_octos_kernel_as_octos_minimal() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let asset = "octos-minimal-test.tar.gz";
        std::fs::create_dir(dir.join("octos-minimal-test")).unwrap();
        std::fs::write(dir.join("octos-minimal-test/octos-kernel"), "fixture").unwrap();
        assert!(capture(&["tar", "-czf", asset, "octos-minimal-test"], Some(dir), 30).0);
        std::fs::remove_dir_all(dir.join("octos-minimal-test")).unwrap();
        let bin = dir.join("bin");

        let sidecar = format!("{asset}.sha256");
        std::fs::write(dir.join(&sidecar), format!("{}  {asset}\n", "0".repeat(64))).unwrap();
        assert!(install_archive(dir, asset, &bin).is_err());
        assert!(!bin.join("octos-minimal").exists());

        let sum = crate::setup::archive_sha256(dir, asset).unwrap();
        std::fs::write(dir.join(&sidecar), sum).unwrap();
        let dest = install_archive(dir, asset, &bin).unwrap();
        assert_eq!(dest, bin.join("octos-minimal"));
        assert_eq!(std::fs::read(dest).unwrap(), b"fixture");
    }
}
