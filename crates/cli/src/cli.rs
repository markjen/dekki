//! The `dekki` command line: argument parsing, output and `--script`.

use std::time::Duration;

use dekki_proto::prost::{Message, Name};
use dekki_proto::protojson;

use crate::{CliError, Client};

/// `dekki --help`.
pub const HELP: &str = "\
dekki: command-line test client for Dekki tables (#85)

USAGE:
    dekki [OPTIONS] <COMMAND> [ARGS]

OPTIONS:
    --endpoint <URL>   Endpoint base URL [env: DEKKI_ENDPOINT, default: http://127.0.0.1:8080]
    --token <TOKEN>    Bearer credential [env: DEKKI_TOKEN]. A test principal (test:alice)
                       against a test server, a local host's reconnect credential, or a
                       Firebase ID token for cloud endpoints.
    --json             Print one JSON object per line, for automation: ProtoJSON responses,
                       or for --script one {\"step\": N, ...} object per step.
    -h, --help         Print this help.

COMMANDS:
    create [--title <T>] [--name <N>]   Create a table owned by the caller.
    join <code> [--name <N>]            Join a table with an invite code.
    show <session>                      Show the caller's view of a table.
    play <session> <command-json>       Apply one command, for example '{\"startHand\": {}}'
                                        or '{\"act\": {\"handId\": \"hand-8\", \"hearts\": {...}}}'.
                                        Any game's move works; version and epoch are filled in.
    play <session> auto                 Play the caller's first legal action (Hearts).
    events <session> [--after <N>] [--limit <N>] [--follow]
                                        Read every event after a cursor, page by page (--limit
                                        sets the page size); --follow then keeps polling.
    replay <session> <hand>             Show a finished hand's replay.
    --script <file>                     Drive several players through a scripted hand.

SCRIPT FILE (JSON):
    {
      \"players\": [\"test:alice\", \"test:bob\"],      tokens; steps refer to them by index
      \"session\": \"<id>\",                            optional; a create step sets it
      \"steps\": [
        {\"as\": 0, \"create\": {\"title\": \"Smoke\"}},
        {\"as\": 0, \"command\": {\"startHand\": {}}},
        {\"auto_hand\": true}                           every player plays auto moves until
      ]                                                 nobody can act
    }
";

/// The parsed global options.
struct Options {
    endpoint: String,
    token: Option<String>,
    json: bool,
}

/// Run `dekki` with `args` (without the program name); returns the exit code.
#[must_use]
pub fn run(args: Vec<String>) -> i32 {
    match dispatch(args) {
        Ok(()) => 0,
        Err(CliError::Usage(message)) => {
            eprintln!("dekki: {message}\n\nRun `dekki --help` for usage.");
            2
        }
        Err(error) => {
            eprintln!("dekki: {error}");
            1
        }
    }
}

fn dispatch(args: Vec<String>) -> Result<(), CliError> {
    let mut options = Options {
        endpoint: std::env::var("DEKKI_ENDPOINT")
            .unwrap_or_else(|_| "http://127.0.0.1:8080".into()),
        token: std::env::var("DEKKI_TOKEN").ok(),
        json: false,
    };
    let mut rest = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                return Ok(());
            }
            "--endpoint" => options.endpoint = value(&mut args, "--endpoint")?,
            "--token" => options.token = Some(value(&mut args, "--token")?),
            "--json" => options.json = true,
            "--script" => {
                let path = value(&mut args, "--script")?;
                let text = std::fs::read_to_string(&path)
                    .map_err(|e| CliError::Usage(format!("cannot read {path}: {e}")))?;
                let script = serde_json::from_str(&text)
                    .map_err(|e| CliError::Usage(format!("{path} is not JSON: {e}")))?;
                let client = Client::new(&options.endpoint, options.token.clone());
                let json = options.json;
                return run_script(&client, &script, &mut |step| {
                    if json {
                        println!("{}", step.json());
                    } else {
                        println!("{step}");
                    }
                });
            }
            _ => rest.push(arg),
        }
    }
    let client = Client::new(&options.endpoint, options.token.clone());
    let mut rest = rest.into_iter();
    let command = rest
        .next()
        .ok_or_else(|| CliError::Usage("no command given".into()))?;
    let rest: Vec<String> = rest.collect();
    match command.as_str() {
        "create" => {
            let title = flag(&rest, "--title").unwrap_or_default();
            let name = flag(&rest, "--name").unwrap_or_default();
            let created = client.create(&title, &name)?;
            emit(&options, &created, || {
                created
                    .session
                    .as_ref()
                    .map_or_else(String::new, |s| format!("created {}", s.session_id))
            })
        }
        "join" => {
            let code = positional(&rest, 0, "join <code>")?;
            let name = flag(&rest, "--name").unwrap_or_default();
            let joined = client.join(&code, &name)?;
            emit(&options, &joined, || "joined".into())
        }
        "show" => {
            let session = positional(&rest, 0, "show <session>")?;
            let view = client.session(&session)?;
            emit(&options, &view, || summary(&view))
        }
        "play" => {
            let session = positional(&rest, 0, "play <session> <command-json|auto>")?;
            let command = positional(&rest, 1, "play <session> <command-json|auto>")?;
            let applied = if command == "auto" {
                client
                    .play_auto(&session)?
                    .ok_or_else(|| CliError::Usage("it is not the caller's turn".into()))?
            } else {
                let value = serde_json::from_str(&command)
                    .map_err(|e| CliError::Usage(format!("command is not JSON: {e}")))?;
                client.apply_json(&session, &value)?
            };
            emit(&options, &applied, || {
                format!("applied: version {}", applied.committed_state_version)
            })
        }
        "events" => {
            let session = positional(&rest, 0, "events <session>")?;
            let mut after = flag(&rest, "--after")
                .map(|a| {
                    a.parse()
                        .map_err(|_| CliError::Usage("--after takes a number".into()))
                })
                .transpose()?
                .unwrap_or(0);
            let limit = flag(&rest, "--limit")
                .map(|a| {
                    a.parse()
                        .map_err(|_| CliError::Usage("--limit takes a number".into()))
                })
                .transpose()?
                .unwrap_or(0);
            let follow = rest.iter().any(|a| a == "--follow");
            loop {
                let page = client.events(&session, after, limit)?;
                for event in &page.events {
                    emit(&options, event, || format!("{event:?}"))?;
                }
                if let Some(snapshot) = &page.reset_snapshot {
                    emit(&options, snapshot, || "reset: reloaded the snapshot".into())?;
                }
                after = page.next_cursor;
                if page.has_more {
                    continue;
                }
                if !follow {
                    if !options.json {
                        println!("cursor {after}");
                    }
                    return Ok(());
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        }
        "replay" => {
            let session = positional(&rest, 0, "replay <session> <hand>")?;
            let hand = positional(&rest, 1, "replay <session> <hand>")?;
            let replay = client.hand(&session, &hand)?;
            emit(&options, &replay, || format!("{replay:?}"))
        }
        other => Err(CliError::Usage(format!("unknown command `{other}`"))),
    }
}

/// What one script step did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// A `create` step made this session.
    Created {
        /// The step's index.
        step: usize,
        /// The new session.
        session_id: String,
    },
    /// A `command` step committed this state version.
    Applied {
        /// The step's index.
        step: usize,
        /// The committed state version.
        version: u64,
    },
    /// An `auto_hand` step played this many moves.
    AutoHand {
        /// The step's index.
        step: usize,
        /// Moves played before nobody could act.
        moves: u32,
    },
}

impl Step {
    /// The step as one JSON object, for `--json`.
    #[must_use]
    pub fn json(&self) -> serde_json::Value {
        match self {
            Self::Created { step, session_id } => {
                serde_json::json!({"step": step, "created": session_id})
            }
            Self::Applied { step, version } => {
                serde_json::json!({"step": step, "committedStateVersion": version.to_string()})
            }
            Self::AutoHand { step, moves } => {
                serde_json::json!({"step": step, "autoHandMoves": moves})
            }
        }
    }
}

impl std::fmt::Display for Step {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Created { step, session_id } => write!(f, "step {step}: created {session_id}"),
            Self::Applied { step, version } => write!(f, "step {step}: version {version}"),
            Self::AutoHand { step, moves } => {
                write!(f, "step {step}: auto hand played {moves} moves")
            }
        }
    }
}

/// Run a script, calling `out` once per step.
///
/// # Errors
///
/// [`CliError::Usage`] for a malformed script, or the first failing call.
pub fn run_script(
    base: &Client,
    script: &serde_json::Value,
    out: &mut dyn FnMut(Step),
) -> Result<(), CliError> {
    let players: Vec<Client> = script["players"]
        .as_array()
        .ok_or_else(|| CliError::Usage("a script needs a `players` array of tokens".into()))?
        .iter()
        .map(|token| {
            token
                .as_str()
                .map(|t| base.as_principal(t))
                .ok_or_else(|| CliError::Usage("each player is a token string".into()))
        })
        .collect::<Result<_, _>>()?;
    let mut session = script["session"].as_str().map(str::to_owned);
    let steps = script["steps"]
        .as_array()
        .ok_or_else(|| CliError::Usage("a script needs a `steps` array".into()))?;
    for (n, step) in steps.iter().enumerate() {
        let player = |key: &str| -> Result<&Client, CliError> {
            let index = step[key]
                .as_u64()
                .and_then(|i| usize::try_from(i).ok())
                .ok_or_else(|| {
                    CliError::Usage(format!("step {n} needs `{key}`: a player index"))
                })?;
            players
                .get(index)
                .ok_or_else(|| CliError::Usage(format!("step {n}: no player {index}")))
        };
        let session_id = || {
            session
                .clone()
                .ok_or_else(|| CliError::Usage(format!("step {n}: no session yet")))
        };
        if let Some(create) = step.get("create") {
            let created = player("as")?.create(
                create["title"].as_str().unwrap_or("Script"),
                create["name"].as_str().unwrap_or_default(),
            )?;
            let id = created
                .session
                .map(|s| s.session_id)
                .ok_or_else(|| CliError::Transport("create returned no session".into()))?;
            out(Step::Created {
                step: n,
                session_id: id.clone(),
            });
            session = Some(id);
        } else if let Some(command) = step.get("command") {
            let applied = player("as")?.apply_json(&session_id()?, command)?;
            out(Step::Applied {
                step: n,
                version: applied.committed_state_version,
            });
        } else if step["auto_hand"].as_bool() == Some(true) {
            let id = session_id()?;
            let mut moves = 0u32;
            'hand: loop {
                for client in &players {
                    if client.play_auto(&id)?.is_some() {
                        moves += 1;
                        continue 'hand;
                    }
                }
                break;
            }
            out(Step::AutoHand { step: n, moves });
        } else {
            return Err(CliError::Usage(format!(
                "step {n} is not create, command or auto_hand"
            )));
        }
    }
    Ok(())
}

fn value(args: &mut impl Iterator<Item = String>, name: &str) -> Result<String, CliError> {
    args.next()
        .ok_or_else(|| CliError::Usage(format!("{name} needs a value")))
}

fn flag(rest: &[String], name: &str) -> Option<String> {
    rest.iter()
        .position(|a| a == name)
        .and_then(|i| rest.get(i + 1))
        .cloned()
}

/// The `index`th argument that is neither a `--flag` nor a flag's value.
fn positional(rest: &[String], index: usize, usage: &str) -> Result<String, CliError> {
    let mut skip = false;
    rest.iter()
        .filter(|a| {
            if skip {
                skip = false;
                return false;
            }
            if a.starts_with("--") {
                skip = !matches!(a.as_str(), "--follow");
                return false;
            }
            true
        })
        .nth(index)
        .cloned()
        .ok_or_else(|| CliError::Usage(format!("usage: dekki {usage}")))
}

fn emit<M: Message + Name>(
    options: &Options,
    message: &M,
    human: impl FnOnce() -> String,
) -> Result<(), CliError> {
    if options.json {
        let bytes = protojson::encode(message)?;
        println!("{}", String::from_utf8_lossy(&bytes));
    } else {
        println!("{}", human());
    }
    Ok(())
}

fn summary(view: &dekki_proto::v1::SessionView) -> String {
    let mut lines = vec![
        format!("session {} \"{}\"", view.session_id, view.title),
        format!(
            "version {}, cursor {}, you are member {}",
            view.state_version, view.event_cursor, view.viewer_member_id
        ),
        format!("members: {}", view.members.len()),
    ];
    if let Some(hand) = &view.active_hand {
        lines.push(format!(
            "hand {} stage {}, acting {}, {} legal action(s)",
            hand.hand_id,
            hand.stage,
            hand.acting_member_id.as_deref().unwrap_or("-"),
            hand.legal_actions.len()
        ));
    }
    lines.join("\n")
}
