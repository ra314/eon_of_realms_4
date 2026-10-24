//! The game's side of the connection: a TCP server on 127.0.0.1 that the game polls once per
//! frame, as it steps the scripted AI. It never blocks. A request is one line of JSON; so is
//! each answer. `wait_for_turn` is held open until the seat's turn comes, the match ends or the
//! request's deadline passes.
//!
//! ```text
//! → {"hello": 1, "seat": 2}                     ← {"hello": 1, "seat": 2, "seats": [2], "error": null}
//! → {"id": 7, "tool": "act", "args": {…}}       ← {"id": 7, "text": "…", "is_error": false}
//! → {"id": 8, "tool": "wait_for_turn", "timeout_ms": 45000}
//!                                               ← {"id": 8, "text": "…", "is_error": false, "state": "ready"}
//! ```
//!
//! Seats are numbered as the game shows them: Player 1 is seat 1.

use crate::PROTOCOL;
use crate::seat::{Seat, player_name};
use crate::tools::{self, Outcome};
use aok_engine::data::GameData;
use aok_engine::events::GameEvent;
use aok_engine::replay::GameSession;
use aok_engine::state::PlayerId;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

/// A request line longer than this closes the connection.
const MAX_LINE: usize = 1 << 20;
/// The longest a `wait_for_turn` is held without a deadline from the client.
const DEFAULT_WAIT: Duration = Duration::from_secs(45);

pub struct Link {
    listener: TcpListener,
    conns: Vec<Conn>,
    pub seats: BTreeMap<PlayerId, Seat>,
}

struct Conn {
    stream: TcpStream,
    inbuf: Vec<u8>,
    outbuf: Vec<u8>,
    seat: Option<PlayerId>,
    /// Only waits for turns (the autoplay launcher): does not hold the seat.
    passive: bool,
    wait: Option<(Value, Instant)>,
    dead: bool,
}

/// What one poll did, for the game to show.
#[derive(Debug, Default)]
pub struct Polled {
    pub events: Vec<GameEvent>,
    /// (seat, words for the opponents).
    pub said: Vec<(PlayerId, String)>,
    /// One line per request served: who called what, and for orders what happened.
    pub log: Vec<String>,
}

impl Link {
    /// Listens on 127.0.0.1:`port` (0: any free port) for the Claude seats `seats`.
    pub fn listen(port: u16, seats: &[PlayerId], match_id: u64) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", port))?;
        listener.set_nonblocking(true)?;
        Ok(Self {
            listener,
            conns: Vec::new(),
            seats: seats
                .iter()
                .map(|p| (*p, Seat::new(*p, match_id)))
                .collect(),
        })
    }

    pub fn port(&self) -> u16 {
        self.listener.local_addr().map_or(0, |a| a.port())
    }

    pub fn is_seat(&self, p: PlayerId) -> bool {
        self.seats.contains_key(&p)
    }

    /// Whether Claude Code is connected for seat `p`.
    pub fn connected(&self, p: PlayerId) -> bool {
        self.conns.iter().any(|c| c.seat == Some(p) && !c.dead)
    }

    /// Serves every pending request. Call once per frame (or more often) while the match runs.
    pub fn poll(&mut self, session: &mut GameSession, data: &GameData) -> Polled {
        let mut out = Polled::default();
        while let Ok((stream, _)) = self.listener.accept() {
            if stream.set_nonblocking(true).is_ok() {
                let _ = stream.set_nodelay(true);
                self.conns.push(Conn {
                    stream,
                    inbuf: Vec::new(),
                    outbuf: Vec::new(),
                    seat: None,
                    passive: false,
                    wait: None,
                    dead: false,
                });
            }
        }
        let log_len = session.log.entries.len();
        for seat in self.seats.values_mut() {
            seat.observe(&session.state, data, log_len);
        }
        let mut conns = std::mem::take(&mut self.conns);
        for i in 0..conns.len() {
            conns[i].read();
            while let Some(line) = conns[i].take_line() {
                let reply = self.handle(&mut conns, i, &line, session, data, &mut out);
                if let Some(r) = reply {
                    conns[i].send(&r);
                }
            }
        }
        // Waits whose turn came, or whose time ran out.
        for c in &mut conns {
            let Some((id, deadline)) = c.wait.clone() else {
                continue;
            };
            let Some(p) = c.seat else { continue };
            let reply = if let Some(state) = turn_state(session, p) {
                let seat = self.seats.get_mut(&p).expect("a seat of the link");
                let mut text = seat.briefing(&session.state, data);
                if state == "over" {
                    text.insert_str(0, "The match is over.\n");
                }
                out.log.push(format!("P{} wait_for_turn: {state}", p.0 + 1));
                Some(json!({"id": id, "text": text, "is_error": false, "state": state}))
            } else if Instant::now() >= deadline {
                let s = &session.state;
                Some(json!({
                    "id": id,
                    "text": format!(
                        "Still waiting: round {}, {} is playing. Call wait_for_turn again.",
                        s.round_number,
                        player_name(s, s.active_player)
                    ),
                    "is_error": false,
                    "state": "waiting",
                }))
            } else {
                None
            };
            if let Some(r) = reply {
                c.wait = None;
                c.send(&r);
            }
        }
        for c in &mut conns {
            c.flush();
        }
        conns.retain(|c| !c.dead);
        self.conns = conns;
        out
    }

    fn handle(
        &mut self,
        conns: &mut [Conn],
        i: usize,
        line: &str,
        session: &mut GameSession,
        data: &GameData,
        out: &mut Polled,
    ) -> Option<Value> {
        let msg: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                return Some(
                    json!({"id": null, "text": format!("bad request: {e}"), "is_error": true}),
                );
            }
        };
        if let Some(v) = msg.get("hello") {
            if v.as_u64() != Some(u64::from(PROTOCOL)) {
                return Some(json!({"hello": PROTOCOL, "seat": null, "error": format!(
                    "the game speaks protocol {PROTOCOL}, this client {v}: rebuild both (cargo build -p aok-gdext -p aok-claude)"
                )}));
            }
            let passive = msg.get("passive").and_then(Value::as_bool).unwrap_or(false);
            let asked = msg.get("seat").and_then(Value::as_u64);
            let seats: Vec<u64> = self.seats.keys().map(|p| u64::from(p.0) + 1).collect();
            let chosen = match asked {
                Some(n) => {
                    let p = PlayerId(n.saturating_sub(1).min(255) as u8);
                    if !self.seats.contains_key(&p) {
                        return Some(
                            json!({"hello": PROTOCOL, "seat": null, "seats": seats, "error": format!(
                                "Player {n} is not a Claude seat in this match; Claude seats: {seats:?}"
                            )}),
                        );
                    }
                    p
                }
                None => {
                    let taken = |p: &PlayerId| {
                        conns
                            .iter()
                            .enumerate()
                            .any(|(j, c)| j != i && !c.passive && !c.dead && c.seat == Some(*p))
                    };
                    let Some(first) = self.seats.keys().next().copied() else {
                        return Some(
                            json!({"hello": PROTOCOL, "seat": null, "seats": seats, "error": "this match has no Claude seat"}),
                        );
                    };
                    self.seats
                        .keys()
                        .copied()
                        .find(|p| !taken(p))
                        .unwrap_or(first)
                }
            };
            conns[i].seat = Some(chosen);
            conns[i].passive = passive;
            return Some(
                json!({"hello": PROTOCOL, "seat": u64::from(chosen.0) + 1, "seats": seats, "error": null}),
            );
        }
        let id = msg.get("id").cloned().unwrap_or(Value::Null);
        let Some(p) = conns[i].seat else {
            return Some(json!({"id": id, "text": "say hello first", "is_error": true}));
        };
        let tool = msg.get("tool").and_then(Value::as_str).unwrap_or_default();
        let args = msg.get("args").cloned().unwrap_or(Value::Null);
        if tool == "wait_for_turn" {
            let ms = msg.get("timeout_ms").and_then(Value::as_u64);
            let wait = ms.map_or(DEFAULT_WAIT, Duration::from_millis);
            conns[i].wait = Some((id, Instant::now() + wait));
            // Answered in the same poll if the turn is already here.
            return None;
        }
        let seat = self.seats.get_mut(&p).expect("a seat of the link");
        let Outcome {
            text,
            is_error,
            events,
            said,
        } = tools::call(seat, session, data, tool, &args);
        out.log.push(match tool {
            "act" | "end_turn" => format!("P{} {tool}:\n{text}", p.0 + 1),
            _ => format!(
                "P{} {tool} {}",
                p.0 + 1,
                if args.is_null() {
                    String::new()
                } else {
                    args.to_string()
                }
            ),
        });
        if let Some(s) = said {
            out.said.push((p, s));
        }
        out.events.extend(events);
        Some(json!({"id": id, "text": text, "is_error": is_error}))
    }
}

/// "ready" on the seat's turn, "over" once the match is over or the seat is out; `None` while
/// others play.
fn turn_state(session: &GameSession, p: PlayerId) -> Option<&'static str> {
    let s = &session.state;
    if s.outcome.is_some() || s.player(p).defeated_round.is_some() {
        Some("over")
    } else if s.active_player == p {
        Some("ready")
    } else {
        None
    }
}

impl Conn {
    fn read(&mut self) {
        let mut buf = [0u8; 8192];
        loop {
            match self.stream.read(&mut buf) {
                Ok(0) => {
                    self.dead = true;
                    return;
                }
                Ok(n) => {
                    self.inbuf.extend_from_slice(&buf[..n]);
                    if self.inbuf.len() > MAX_LINE {
                        self.dead = true;
                        return;
                    }
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => {
                    self.dead = true;
                    return;
                }
            }
        }
    }

    fn take_line(&mut self) -> Option<String> {
        let at = self.inbuf.iter().position(|b| *b == b'\n')?;
        let line: Vec<u8> = self.inbuf.drain(..=at).collect();
        let text = String::from_utf8_lossy(&line).trim().to_owned();
        if text.is_empty() {
            return self.take_line();
        }
        Some(text)
    }

    fn send(&mut self, v: &Value) {
        self.outbuf.extend_from_slice(v.to_string().as_bytes());
        self.outbuf.push(b'\n');
    }

    fn flush(&mut self) {
        while !self.outbuf.is_empty() {
            match self.stream.write(&self.outbuf) {
                Ok(0) => {
                    self.dead = true;
                    return;
                }
                Ok(n) => {
                    self.outbuf.drain(..n);
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => {
                    self.dead = true;
                    return;
                }
            }
        }
    }
}
