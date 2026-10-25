//! `aok-claude mcp` (the MCP server Claude Code starts), `aok-claude host` (a match without
//! Godot) and `aok-claude autoplay` (plays a Claude seat with a fresh `claude -p` each turn).

use aok_claude::host::{HostOptions, run};
use aok_claude::mcp::{Relay, serve};
use aok_claude::{DEFAULT_PORT, PROTOCOL};
use aok_engine::data::{Age, ExperimentFlags, GameData};
use aok_engine::state::VictoryCondition;
use aok_sim::MatchOptions;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::process::Command;
use std::time::Duration;

fn usage() -> ! {
    eprintln!(
        "usage:
  aok-claude mcp [--port P] [--seat N] [--wait-secs S] [--one-turn]
      The MCP server for Claude Code (.mcp.json starts it). N is the player number to play.
      --one-turn (autoplay) refuses every call after end_turn.
  aok-claude host --players claude,attila:hard[:civ] [--map NAME|random:STYLE[:SIDE]] [--seed N]
      [--port P] [--max-rounds R] [--age dark|feudal|castle|imperial] [--victory conquest|wonder|time:R]
      [--options garrison,fire,walls,wrap,convert] [--maps-dir DIR] [--save FILE]
      Runs a match without Godot; scripted AIs play inline and Claude seats over the port.
  aok-claude autoplay [--port P] [--seat N] [--model M] [--claude PATH] [--log FILE]
      Plays a Claude seat of a running match, one fresh `claude -p` per turn.
      --log appends each session's JSON result (usage, cost, turns) as one line to FILE.
Environment: AOK_CLAUDE_PORT and AOK_CLAUDE_SEAT stand in for --port and --seat."
    );
    std::process::exit(2)
}

fn fail(msg: &str) -> ! {
    eprintln!("aok-claude: {msg}");
    std::process::exit(1)
}

struct Args(Vec<String>);

impl Args {
    fn take(&mut self, flag: &str) -> Option<String> {
        let i = self.0.iter().position(|a| a == flag)?;
        if i + 1 >= self.0.len() {
            fail(&format!("{flag} needs a value"));
        }
        let v = self.0.remove(i + 1);
        self.0.remove(i);
        Some(v)
    }

    fn num<T: std::str::FromStr>(&mut self, flag: &str, env: Option<&str>) -> Option<T> {
        let v = self
            .take(flag)
            .or_else(|| env.and_then(|e| std::env::var(e).ok()))?;
        Some(
            v.parse()
                .unwrap_or_else(|_| fail(&format!("bad value for {flag}: {v}"))),
        )
    }

    fn done(&self) {
        if let Some(a) = self.0.first() {
            fail(&format!("unknown argument {a}"));
        }
    }
}

fn main() {
    let mut all: Vec<String> = std::env::args().skip(1).collect();
    if all.is_empty() {
        usage();
    }
    let cmd = all.remove(0);
    let mut a = Args(all);
    let port: u16 = a
        .num("--port", Some("AOK_CLAUDE_PORT"))
        .unwrap_or(DEFAULT_PORT);
    match cmd.as_str() {
        "mcp" => {
            let seat = a.num("--seat", Some("AOK_CLAUDE_SEAT"));
            let wait = a.num("--wait-secs", None).unwrap_or(45u64);
            let one_turn = a.0.iter().any(|x| x == "--one-turn");
            a.0.retain(|x| x != "--one-turn");
            a.done();
            let mut relay = Relay::new(port, seat, Duration::from_secs(wait));
            if one_turn {
                relay = relay.one_turn();
            }
            let stdin = std::io::stdin();
            if let Err(e) = serve(stdin.lock(), std::io::stdout(), relay) {
                fail(&e.to_string());
            }
        }
        "host" => {
            let players: Vec<String> = a
                .take("--players")
                .unwrap_or_else(|| usage())
                .split(',')
                .map(str::to_owned)
                .collect();
            let opts = HostOptions {
                map: a.take("--map").unwrap_or_else(|| "arabia".into()),
                players,
                seed: a.num("--seed", None).unwrap_or(1),
                port,
                max_rounds: a.num("--max-rounds", None).unwrap_or(200),
                age: match a.take("--age").as_deref() {
                    None | Some("dark") => Age::Dark,
                    Some("feudal") => Age::Feudal,
                    Some("castle") => Age::Castle,
                    Some("imperial") => Age::Imperial,
                    Some(o) => fail(&format!("unknown age {o}")),
                },
                victory: match a.take("--victory").as_deref() {
                    None | Some("conquest") => VictoryCondition::Conquest,
                    Some("wonder") => VictoryCondition::Wonder {
                        rounds_required: 15,
                    },
                    Some(t) => match t.strip_prefix("time:").and_then(|r| r.parse().ok()) {
                        Some(rounds) => VictoryCondition::TimeLimit { rounds },
                        None => fail(&format!("unknown victory {t}")),
                    },
                },
                maps_dir: a.take("--maps-dir").unwrap_or_else(|| "Maps".into()),
                options: MatchOptions::parse(&a.take("--options").unwrap_or_default())
                    .unwrap_or_else(|e| fail(&e)),
                save: a.take("--save"),
            };
            a.done();
            let data =
                GameData::load(ExperimentFlags::EMPTY).unwrap_or_else(|e| fail(&e.to_string()));
            if let Err(e) = run(&opts, &data) {
                fail(&e);
            }
        }
        "autoplay" => {
            let seat: Option<u64> = a.num("--seat", Some("AOK_CLAUDE_SEAT"));
            let model = a.take("--model");
            let claude = a.take("--claude").unwrap_or_else(|| "claude".into());
            let log = a.take("--log");
            a.done();
            autoplay(port, seat, model.as_deref(), &claude, log.as_deref());
        }
        _ => usage(),
    }
}

/// A connection that only waits for turns.
/// The round of a briefing ("=== Round 12 — YOUR TURN ==="), if the text has one.
fn round_of(r: &Value) -> Option<u64> {
    let text = r.get("text")?.as_str()?;
    let rest = text.split("Round ").nth(1)?;
    rest.split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}

/// Waits for the seat's turn: its player number, the state, and the round of that turn.
fn wait_for_turn(port: u16, seat: Option<u64>) -> (u64, String, Option<u64>) {
    loop {
        let Ok(stream) = TcpStream::connect(("127.0.0.1", port)) else {
            std::thread::sleep(Duration::from_secs(2));
            continue;
        };
        let Ok(read) = stream.try_clone() else {
            continue;
        };
        let mut reader = BufReader::new(read);
        let mut stream = stream;
        let mut ask = |msg: Value| -> Option<Value> {
            writeln!(stream, "{msg}").ok()?;
            let mut line = String::new();
            reader.read_line(&mut line).ok().filter(|n| *n > 0)?;
            serde_json::from_str(&line).ok()
        };
        let Some(hello) = ask(json!({"hello": PROTOCOL, "seat": seat, "passive": true})) else {
            continue;
        };
        if let Some(e) = hello.get("error").and_then(Value::as_str) {
            fail(e);
        }
        let n = hello.get("seat").and_then(Value::as_u64).unwrap_or(1);
        while let Some(r) = ask(json!({"id": 1, "tool": "wait_for_turn", "timeout_ms": 600_000})) {
            match r.get("state").and_then(Value::as_str) {
                Some("waiting") => continue,
                Some(s) => return (n, s.to_owned(), round_of(&r)),
                None => break,
            }
        }
    }
}

/// Whether the seat's turn of `round` is still open; ends it if `end_it`. A later turn of the
/// seat (an opponent that plays instantly) does not count.
fn still_my_turn(port: u16, seat: u64, round: Option<u64>, end_it: bool) -> bool {
    let Ok(stream) = TcpStream::connect(("127.0.0.1", port)) else {
        return false;
    };
    let Ok(read) = stream.try_clone() else {
        return false;
    };
    let mut reader = BufReader::new(read);
    let mut stream = stream;
    let mut ask = |msg: Value| -> Option<Value> {
        writeln!(stream, "{msg}").ok()?;
        let mut line = String::new();
        reader.read_line(&mut line).ok().filter(|n| *n > 0)?;
        serde_json::from_str(&line).ok()
    };
    if ask(json!({"hello": PROTOCOL, "seat": seat, "passive": true})).is_none() {
        return false;
    }
    let ready = ask(json!({"id": 1, "tool": "wait_for_turn", "timeout_ms": 0})).is_some_and(|r| {
        r.get("state").and_then(Value::as_str) == Some("ready") && round_of(&r) == round
    });
    if ready && end_it {
        let notes = "(The turn was ended for you: last turn's session stopped before end_turn. Keep turns shorter.)";
        let _ = ask(json!({"id": 2, "tool": "end_turn", "args": {"notes": notes}}));
    }
    ready
}

fn autoplay(
    port: u16,
    seat: Option<u64>,
    model: Option<&str>,
    claude: &str,
    log: Option<&str>,
) -> ! {
    let exe = std::env::current_exe().unwrap_or_else(|e| fail(&e.to_string()));
    eprintln!("Waiting for a match serving a Claude seat on 127.0.0.1:{port}…");
    loop {
        let (n, state, round) = wait_for_turn(port, seat);
        if state == "over" {
            eprintln!("The match is over.");
            std::process::exit(0);
        }
        let mcp = json!({"mcpServers": {"eon": {
            "command": exe,
            "args": ["mcp", "--port", port.to_string(), "--seat", n.to_string(), "--one-turn"],
        }}})
        .to_string();
        let prompt = format!(
            "It is your turn in Eon of Realms: you are Player {n}. Play by the play skill \
             (.claude/skills/play/SKILL.md). Call wait_for_turn for your briefing, play this one \
             turn fully with the eon tools, then call end_turn with notes for your next turn. \
             Stop after end_turn: the next turn starts a new session."
        );
        for attempt in 0..2 {
            eprintln!(
                "Player {n}: Claude is playing its turn (attempt {}).",
                attempt + 1
            );
            let mut c = Command::new(claude);
            c.args(["-p", &prompt, "--mcp-config", &mcp, "--strict-mcp-config"])
                .args(["--allowedTools", "mcp__eon", "Read", "Grep", "Glob"]);
            if let Some(m) = model {
                c.args(["--model", m]);
            }
            if log.is_some() {
                c.args(["--output-format", "json"]);
            }
            match c.output() {
                Ok(o) => {
                    if !o.status.success() {
                        eprintln!("claude exited with {}", o.status);
                    }
                    if let Some(path) = log {
                        log_session(path, n, attempt, &o.stdout);
                    } else {
                        let _ = std::io::stdout().write_all(&o.stdout);
                    }
                }
                Err(e) => fail(&format!("cannot run {claude}: {e}")),
            }
            if !still_my_turn(port, n, round, false) {
                break;
            }
        }
        still_my_turn(port, n, round, true);
    }
}

/// Appends one session's `claude -p --output-format json` result to the log, as one line.
fn log_session(path: &str, seat: u64, attempt: u32, stdout: &[u8]) {
    let result: Value = serde_json::from_slice(stdout)
        .unwrap_or_else(|_| json!({"unparsed": String::from_utf8_lossy(stdout)}));
    let line = json!({"seat": seat, "attempt": attempt + 1, "result": result});
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path);
    match file {
        Ok(mut f) => {
            let _ = writeln!(f, "{line}");
        }
        Err(e) => eprintln!("cannot write {path}: {e}"),
    }
}
