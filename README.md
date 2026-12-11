# oh-my-octos

Curated defaults for [Octos](https://github.com/octos-org/octos) as a coding agent:
work rules, the project's own instructions, and a deterministic check of every
file the agent writes. One Rust binary, nothing to configure.

It runs on either Octos runtime:

- **`octos-minimal`** (default). The Octos kernel as one executable of about
  3 MB: the agent loop, one model endpoint, a shell tool and three file tools.
  No server, no configuration directory, no service; it reads its endpoint
  from environment variables. `oh-my-octos run` starts it with the defaults
  below.
- **The full `octos`** (`octos chat`, `octos serve`, octoscode). oh-my-octos
  installs as a skill and the same defaults arrive through skill hooks.

## Quick start (octos-minimal)

```bash
# 1. get oh-my-octos (pick one)
cargo install --git https://github.com/octos-org/oh-my-octos
curl -fsSL https://github.com/octos-org/oh-my-octos/releases/latest/download/oh-my-octos-darwin-aarch64.tar.gz | tar xz

# 2. install octos-minimal into ~/.local/bin, or find the one you have
oh-my-octos setup

# 3. point it at a model and work
export OPENAI_API_KEY=... OPENAI_BASE_URL=https://your-endpoint/v1 OPENAI_MODEL=your-model
cd <project>
oh-my-octos run                                # a conversation, one message per line
oh-my-octos run -m "fix the failing test"      # one message, then exit
```

`setup` uses an `octos-minimal` that is already installed (`$OMO_MINIMAL`,
`PATH`, `~/.local/bin`, or `octos --minimal` from a full install). Otherwise it
downloads the `octos-minimal-<target>.tar.gz` archive for this platform from the
latest Octos release and checks its SHA-256. Where no such archive exists yet,
it clones Octos, exports the minimal sources with `scripts/export-minimal.py`
and builds them with cargo (about a minute; needs `git`, `python3`, `cargo`).
`--reinstall` replaces an existing one; `--octos-ref <branch or tag>` builds
that ref. Nothing outside `~/.local/bin/octos-minimal` is written, and no key
is stored.

For an Anthropic endpoint, set `ANTHROPIC_API_KEY`, `ANTHROPIC_BASE_URL` and
`ANTHROPIC_MODEL` and add `--api-type anthropic`. Every argument after `run` is
passed to `octos-minimal` as it is: `--effort low`, `--ext approve` (confirm each
tool call), `--ext turns=30`, `--json`, `--model`. `oh-my-octos run --help`
lists them.

### What `run` adds

`octos-minimal` has no skill or hook configuration, so `run` passes the defaults
as flags (it needs an `octos-minimal` built from Octos main with
[#4191](https://github.com/octos-org/octos/pull/4191) or later; `setup` checks):

| Flag | Content |
|---|---|
| `--tools bash,read,write,edit` | the shell and the three file tools, unless you pass `--tools` |
| `--append-system` | the work rules below, the project's `.octos/AGENTS.md`, `AGENTS.md` or `CLAUDE.md` (first found, capped at 6,000 characters), and one line of git state. Added after the built-in prompt, which is kept. Your own `--append-system` goes after these. |
| `--ext check=oh-my-octos hook edit-check` | after each `write` or `edit`, the file is checked on disk; problems come back in the tool result as `[hook] ...` |

The context is read once, when the session starts, and sits in the system
prompt, so it is part of the cached prefix and stays in place when the session
is compacted. The rest of `octos-minimal` is unchanged: commands that run long
continue in the background, repeated identical calls are stopped, and a failed
model request is retried.

## Full octos

```bash
# octos serve, octoscode, octoscode-web (installs into a profile)
octos skills --profile <profile-id> install octos-org/oh-my-octos

# octos chat in a single project
cd <project> && octos skills install octos-org/oh-my-octos
```

Then keep using Octos exactly as before. Remove with `octos skills remove oh-my-octos`.

Octos fetches the prebuilt `oh-my-octos` binary for your platform from the GitHub release (macOS arm64, Linux x86_64 and arm64); with no match it runs `cargo build --release` in place. There are no scripts and no runtime dependencies. `python3` and `node` are used only if present, for Python and JavaScript syntax checks.

## What you get

Items 1–3 apply to both runtimes; item 4 needs the full octos.

1. **Work discipline** (`prompts/discipline.md`). Nine rules appended to the system prompt: verify before claiming, report what happened, smallest diff, act on hook feedback, unique match text, stop when done.
2. **Project instructions** (`hook project-context` on the full octos, every turn; `run` on octos-minimal, once per session). The repo-root `AGENTS.md` or `CLAUDE.md` is injected at the start of each turn when the workspace has no `.octos/AGENTS.md`, plus one line of git state. Git gets a 2.5 s budget so a huge repo can never stall a turn.
3. **Deterministic edit checks** (`hook edit-check`). After every `write_file` / `edit_file` / `diff_edit` (`write` / `edit` on octos-minimal), the file is re-read from disk and checked: Python, JSON (comments and trailing commas tolerated), TOML, shell (by shebang) and JavaScript syntax, merge-conflict markers, empty file. Problems come back to the model as `[hook] ...` in the tool result. Clean files produce nothing.
4. **Session budget guard** (`hook cost-guard`, full octos only; on octos-minimal, `--ext turns=N` limits a run instead). Spend is recorded from Octos's own cost accounting; once it passes `OMO_SESSION_BUDGET_USD` (default 10) further model calls are denied with a message telling the agent to summarize and stop. One bucket per `octos chat` process; under `octos serve` one bucket per server process, because Octos does not yet pass the session id to LLM hooks (upstream [#2246](https://github.com/octos-org/octos/issues/2246)). A new session in the same process resets the bucket; spend idle for four hours is forgotten.

## Guided setup (full octos)

For a machine that has nothing yet, `oh-my-octos setup --full` walks the whole path in order and checks each step: octos binary, config, provider sign-in, this skill, optional packs, the [octoscode](https://github.com/octos-org/octoscode) terminal client, `octos doctor`. It stores no keys and does not replace `octos init`.

```bash
# get the binary (pick one)
cargo install --git https://github.com/octos-org/oh-my-octos          # with a Rust toolchain
curl -fsSL https://github.com/octos-org/oh-my-octos/releases/latest/download/oh-my-octos-darwin-aarch64.tar.gz | tar xz   # prebuilt

oh-my-octos setup --full                            # asks which optional packs you want
oh-my-octos setup --profile <id> --with slides      # no questions (--profile, --project, --with imply --full)
```

## Optional packs

These are skills for the full octos; octos-minimal does not load skills. Nothing below is bundled. Each line is one existing `octos skills install` command; `oh-my-octos setup --full` asks which ones you want when run in a terminal (or takes `--with slides,phonefarm`).

| Pack | Command | What it is |
|---|---|---|
| slides | `octos skills install mofa-org/mofa-skills/mofa-slides` | PPT decks with generated images (~11 MB). Needs `GEMINI_API_KEY` and the `mofa` CLI (the skill ships it as `mofa-slides/main`; `setup` prints the symlink line). |
| mofa | `octos skills install mofa-org/mofa-skills` | The whole mofa suite: slides, cards, comics, podcast, PDF, XLSX, site, and more (20 skills, ~540 MB). |
| phonefarm | `octos skills install BH3GEI/phonefarm/skills/phonefarm` | Android / OpenHarmony device automation, testing and telemetry. |

Add `--profile <id>` after `skills` for `octos serve` / octoscode; run it inside the project for `octos chat`. The agent knows this table too: ask it for slides and it will tell you the exact command if the pack is missing.

## For AI agents

Copy one of these to your agent (Claude Code, Codex, Cindy, octoscode, ...).

octos-minimal:

```
Set up oh-my-octos with octos-minimal on this machine. Read https://github.com/octos-org/oh-my-octos. Install the oh-my-octos binary (prebuilt archive from the latest release, or `cargo install --git https://github.com/octos-org/oh-my-octos`), run `oh-my-octos setup` and report its output, then tell me which environment variables I still need to set for the model endpoint.
```

Full octos:

```
Install Octos and oh-my-octos on this machine. Read https://github.com/octos-org/oh-my-octos and follow the steps `oh-my-octos setup` performs, using the octos commands directly: check for an existing octos binary, run `octos init` if there is no config, sign in with `octos auth login --provider <name>`, install the skill with `octos skills --profile <id> install octos-org/oh-my-octos` (and plainly `octos skills install octos-org/oh-my-octos` inside my project for `octos chat`), ask me which optional packs I want (slides, mofa, phonefarm; see the Optional packs table) and install those the same way, install octoscode, then run `octos doctor` and report what it says.
```

## Local web stack

A reference single-entry deployment of the whole local Octos surface — launcher
page, embedded `/app` + `/admin`, production builds of octoscode-web and
octos-learn, a one-click local Matrix room, launchd supervision, and a real
browser end-to-end check — lives in [docs/local-web-stack.md](docs/local-web-stack.md)
with templates under [examples/local-web-stack/](examples/local-web-stack/).
It documents the deployment caveats (loopback-only Caddy, Origin handling on
octos 2.0.2, typed profile channels, launchd PATH, Synapse packaging) so the
next machine can follow it without rediscovering them.

## Measured (full octos)

`cargo run --example bench -- --octos <bin>`, 2026-09-04, octos 2.0.3-rc.10, deepseek-v4-flash, six small graded coding tasks, two repeats each, same binary and flags in both arms. Medians per run:

| | bare octos | with oh-my-octos |
|---|---|---|
| tasks passed | 12 / 12 | 12 / 12 |
| model calls per task | 5 | 5 |
| context tokens per call | 5,640 | 6,178 (+10%) |
| wall time per task | 8.5 s | 8.4 s |
| prefix cache hit rate | 97% | 96% |

Reading: on tasks this easy the pass rate cannot move, so the honest number is the cost. The fixed overhead is about 540 tokens per call (the discipline text, the skill card, the per-turn project context). The hooks themselves are free when the file is clean. One run in the oh-my-octos arm took 15 calls instead of 7 because the discipline text made the model test its shell script under two shells and fix a real bug it found; that is the intended behaviour and it is the reason the arc-bench score, not this table, is the real gate. Results land in `tests/bench/results.json`.

## Requirements

- octos-minimal: built from Octos main with #4191 or later (`--append-system`, `--ext check=`). `oh-my-octos setup` installs one.
- Full octos: 2.0.3-rc.10 or newer (skill-declared hooks, `after_tool_call` feedback, `user_prompt_submit` context injection).
- macOS or Linux. Windows is untested.

## Layout

```
oh-my-octos/
  SKILL.md               skill card and frontmatter
  manifest.json          prompt include, four hook registrations (`./main hook <name>`), prebuilt binary URLs, no tools
  prompts/               the rules (discipline.md) and the budget note for the full octos (session-budget.md)
  src/                   the binary: run.rs and minimal.rs (octos-minimal), hooks/{cost_guard,edit_check,project_context}.rs, setup.rs (full octos)
  tests/hooks.rs         hook contract tests against the built binary (no octos needed)
  tests/minimal.rs       `run` and `setup` with a stand-in octos-minimal; live cases with a real one
  tests/e2e.rs           real octos + octoscode, skipped without OCTOS_BIN and a provider key
  examples/bench.rs      the benchmark
  docs/                  octos behaviour notes, upstream issue drafts
```

## Testing

```bash
cargo test                                      # unit, hook contract and octos-minimal stand-in tests, offline
OMO_MINIMAL_BIN=/path/to/octos-minimal OPENAI_API_KEY=... OPENAI_BASE_URL=... OPENAI_MODEL=... \
  cargo test --test minimal                     # adds the live octos-minimal cases
OMO_E2E_BUILD=1 cargo test --test minimal live_setup   # setup in an empty HOME, building octos-minimal from source
OCTOS_BIN=/path/to/octos DEEPSEEK_API_KEY=... cargo test --test e2e -- --test-threads=1
OCTOSCODE_BIN=/path/to/octoscode ...             # adds the real-TUI case
```

The live octos-minimal cases check, from the saved session rather than the model's wording, that the edit check's `[hook]` feedback reached the model and the broken file was fixed, that the project's `AGENTS.md` reached it, and that a small failing test suite passes afterwards. The full-octos e2e suite installs the skill into a throwaway home and asserts each hook fired and each prompt fragment reached the model, using octos's own log lines as evidence rather than the model's wording. It covers `octos chat`, `octos serve --stdio`, the real octoscode TUI driven through a pseudo-terminal, the guided setup (non-interactive, `--with`, and the interactive menu in a pty), installing from this GitHub repository, and two realistic sessions: a five-turn create/test/break/fix/verify session under `serve`, and a bug fix in an existing git repo under `chat`. It never touches `~/.octos`.

## License

Apache-2.0, same as Octos.
