//! The MCP server Claude Code starts (`aok-claude mcp`, see `.mcp.json`): JSON-RPC 2.0 over
//! stdio, one message per line, with just the methods a tools-only server needs. Every tool
//! call is relayed to the game's `Link`; the game may start, stop or restart while this runs.

use crate::PROTOCOL;
use crate::tools;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

pub const INSTRUCTIONS: &str = "\
These tools seat you as a player in a match of Eon of Realms (a remake of Age of Empires: The Age \
of Kings for the Nintendo DS) running on this machine, usually against the user. Play to win, and \
play fair: the tools show exactly what your seat can see, and nothing else about the match may be \
read. The loop: wait_for_turn → read the briefing (catalog \"rules\" on your first turn, map when \
terrain matters) → inspect what you plan with → act in batches of orders → end_turn with notes for \
your next turn → wait_for_turn again, until the match is over. Use the /play skill for strategy.";

pub struct Relay {
    addr: SocketAddr,
    /// Player number to ask for (1-based); `None` lets the game choose.
    seat: Option<u64>,
    wait: Duration,
    conn: Option<(TcpStream, BufReader<TcpStream>)>,
    next_id: u64,
    /// Serve one turn only (autoplay): after end_turn every call says to stop.
    one_turn: bool,
    turn_over: bool,
}

impl Relay {
    pub fn new(port: u16, seat: Option<u64>, wait: Duration) -> Self {
        Self {
            addr: SocketAddr::from(([127, 0, 0, 1], port)),
            seat,
            wait,
            conn: None,
            next_id: 1,
            one_turn: false,
            turn_over: false,
        }
    }

    /// After the turn ends, refuse further calls: the session is for one turn.
    pub fn one_turn(mut self) -> Self {
        self.one_turn = true;
        self
    }

    fn connect(&mut self) -> Result<u64, String> {
        let stream = TcpStream::connect_timeout(&self.addr, Duration::from_secs(2))
            .map_err(|e| format!("nothing is listening on {} ({e})", self.addr))?;
        let _ = stream.set_nodelay(true);
        let reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
        self.conn = Some((stream, reader));
        let hello = json!({"hello": PROTOCOL, "seat": self.seat});
        let r = self.exchange(&hello, Duration::from_secs(10))?;
        if let Some(e) = r.get("error").and_then(Value::as_str) {
            self.conn = None;
            return Err(e.to_owned());
        }
        r.get("seat")
            .and_then(Value::as_u64)
            .ok_or_else(|| "the game named no seat".to_owned())
    }

    fn exchange(&mut self, msg: &Value, timeout: Duration) -> Result<Value, String> {
        let Some((stream, reader)) = self.conn.as_mut() else {
            return Err("not connected".into());
        };
        let sent = stream
            .write_all(format!("{msg}\n").as_bytes())
            .and_then(|_| stream.flush());
        let line = sent.and_then(|_| {
            reader.get_ref().set_read_timeout(Some(timeout))?;
            let mut line = String::new();
            let n = reader.read_line(&mut line)?;
            if n == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "the game closed the connection",
                ));
            }
            Ok(line)
        });
        match line {
            Ok(l) => serde_json::from_str(&l).map_err(|e| format!("bad answer from the game: {e}")),
            Err(e) => {
                self.conn = None;
                Err(e.to_string())
            }
        }
    }

    /// Relays one tool call; returns (text, is_error).
    pub fn call(&mut self, tool: &str, args: &Value) -> (String, bool) {
        if self.turn_over {
            return (
                "Your turn is over and this session is done: stop now, without further calls. The next turn starts a new session.".into(),
                true,
            );
        }
        let (text, err) = self.relay(tool, args);
        if self.one_turn && tool == "end_turn" && !err {
            self.turn_over = true;
        }
        (text, err)
    }

    fn relay(&mut self, tool: &str, args: &Value) -> (String, bool) {
        let waiting = tool == "wait_for_turn";
        let start = Instant::now();
        loop {
            if self.conn.is_none() {
                match self.connect() {
                    Ok(_) => {}
                    Err(e) if waiting && start.elapsed() < self.wait => {
                        let _ = e;
                        std::thread::sleep(Duration::from_secs(1));
                        continue;
                    }
                    Err(e) => {
                        return (
                            format!(
                                "No match is serving a Claude seat: {e}. Start Eon of Realms, set a seat's controller to Claude, start the match, then call wait_for_turn again."
                            ),
                            !waiting,
                        );
                    }
                }
            }
            let id = self.next_id;
            self.next_id += 1;
            let left = self
                .wait
                .saturating_sub(start.elapsed())
                .max(Duration::from_secs(1));
            let msg = json!({
                "id": id,
                "tool": tool,
                "args": args,
                "timeout_ms": left.as_millis() as u64,
            });
            let timeout = if waiting { left } else { Duration::ZERO } + Duration::from_secs(60);
            match self.exchange(&msg, timeout) {
                Ok(r) => {
                    let text = r
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    let err = r.get("is_error").and_then(Value::as_bool).unwrap_or(false);
                    return (text, err);
                }
                // A wait survives the game restarting; anything else is reported.
                Err(_) if waiting && start.elapsed() < self.wait => continue,
                Err(e) => {
                    return (
                        format!(
                            "Lost the connection to the game ({e}). Call the tool again once the game is running."
                        ),
                        true,
                    );
                }
            }
        }
    }
}

/// Serves MCP on `input`/`output` until `input` closes.
pub fn serve(input: impl BufRead, mut output: impl Write, mut relay: Relay) -> std::io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(Value::Array(batch)) => {
                let r: Vec<Value> = batch.iter().filter_map(|m| handle(m, &mut relay)).collect();
                (!r.is_empty()).then_some(Value::Array(r))
            }
            Ok(m) => handle(&m, &mut relay),
            Err(e) => Some(
                json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": e.to_string()}}),
            ),
        };
        if let Some(r) = reply {
            writeln!(output, "{r}")?;
            output.flush()?;
        }
    }
    Ok(())
}

fn handle(msg: &Value, relay: &mut Relay) -> Option<Value> {
    let id = msg.get("id")?.clone();
    let method = msg
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => {
            let version = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or("2025-06-18");
            json!({
                "protocolVersion": version,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "eon", "version": env!("CARGO_PKG_VERSION")},
                "instructions": INSTRUCTIONS,
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools::specs()}),
        "resources/list" => json!({"resources": []}),
        "prompts/list" => json!({"prompts": []}),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let (text, is_error) = relay.call(name, &args);
            json!({"content": [{"type": "text", "text": text}], "isError": is_error})
        }
        _ => {
            return Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {"code": -32601, "message": format!("method not found: {method}")},
            }));
        }
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}
