//! RL seats (ARCHITECTURE.md §14.14): a trained checkpoint plays a seat. The game builds each
//! decision's observation with `aok_rl::PolicySeat` (exactly as in training) and sends it to a
//! Python sidecar (`python -m aokrl.serve`), which runs the checkpoint on the GPU and answers
//! with the chosen action. To the engine the seat is a human seat; the game plays its commands
//! one per frame, like an AI seat's, without waiting on the sidecar.
//!
//! Wire format, one decision: a JSON header line `{"model", "cat": [C, H, W], "num": [N, H, W],
//! "globals": G, "actions": A, "ints": I, "floats": F}`, then the arrays back to back (`cat` and
//! `num` as bytes, `globals` and `action_floats` as little-endian f32, `action_ints` as
//! little-endian i16). The answer is a JSON line `{"action": k}` or `{"error": "..."}`; before it
//! may come any number of `{"progress": 0..1}` lines, how far a turn search has got. With the action
//! come `"seconds"`, how long it took to compute, and `"plan"` when the turn was planned (or planned
//! again) for it: `{"reason", "seconds", ...}`.

use aok_engine::command::Command;
use aok_engine::data::GameData;
use aok_engine::state::{GameState, PlayerId};
use aok_rl::encode::Extras;
use aok_rl::{Decision, PolicySeat, SeatSettings};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::process::{Child, Command as Process, Stdio};
use std::time::{Duration, Instant};

/// How long the sidecar may take to start (importing torch, loading CUDA).
const START_TIMEOUT: Duration = Duration::from_secs(60);

/// One RL seat as the frontend describes it.
#[derive(Clone, Debug, Deserialize)]
pub struct RlSeatSpec {
    pub player: u8,
    /// The checkpoint's absolute path.
    pub model: String,
    /// The round limit it was trained with (it scales the round in the observation).
    pub max_rounds: u32,
    #[serde(default = "default_version")]
    pub obs_version: u8,
    #[serde(default = "yes")]
    pub score_globals: bool,
    #[serde(default = "yes")]
    pub mode_globals: bool,
    #[serde(default)]
    pub option_globals: bool,
}

fn default_version() -> u8 {
    2
}

fn yes() -> bool {
    true
}

struct Seat {
    policy: PolicySeat,
    model: String,
}

/// The sidecar and the RL seats it plays.
pub struct RlLink {
    child: Child,
    addr: SocketAddr,
    started: Instant,
    stream: Option<TcpStream>,
    /// The answer read so far.
    buf: Vec<u8>,
    seats: BTreeMap<PlayerId, Seat>,
    /// A decision has been sent and its answer is awaited.
    waiting: bool,
    /// How far (0 to 1) the search for that answer has got, once it says.
    progress: Option<f32>,
    /// How long the sidecar computed for its last answer, until `take_compute`.
    computed: Duration,
    /// The planning that answer took, if any, until `take_plan`.
    plan: Option<serde_json::Value>,
}

/// One frame of an RL seat's turn.
pub enum RlStep {
    /// The policy chose `Command` (or the turn's command limit ended it): submit it.
    Play(Command),
    /// Still starting the sidecar or waiting for its answer.
    Thinking,
}

impl RlLink {
    /// Starts `python -m aokrl.serve` in `package_dir` (aok-rl/python) on a free local port.
    pub fn start(
        python: &str,
        package_dir: &str,
        specs: &[RlSeatSpec],
        seed: u64,
    ) -> Result<Self, String> {
        if specs.is_empty() {
            return Err("no RL seats".into());
        }
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .map_err(|e| format!("no free port: {e}"))?
            .port();
        let child = Process::new(python)
            .args(["-u", "-m", "aokrl.serve", "--port", &port.to_string()])
            .current_dir(package_dir)
            .stdin(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot start {python}: {e}"))?;
        let seats = specs
            .iter()
            .map(|s| {
                let settings = SeatSettings {
                    obs_version: s.obs_version,
                    obs_size: 32,
                    max_rounds: s.max_rounds,
                    max_commands_per_turn: 200,
                    extras: Extras {
                        score_globals: s.score_globals,
                        mode_globals: s.mode_globals,
                        option_globals: s.option_globals,
                    },
                };
                let p = PlayerId(s.player);
                let policy = PolicySeat::new(p, settings, seed ^ u64::from(s.player));
                (
                    p,
                    Seat {
                        policy,
                        model: s.model.clone(),
                    },
                )
            })
            .collect();
        Ok(Self {
            child,
            addr: SocketAddr::from(([127, 0, 0, 1], port)),
            started: Instant::now(),
            stream: None,
            buf: Vec::new(),
            seats,
            waiting: false,
            progress: None,
            computed: Duration::ZERO,
            plan: None,
        })
    }

    pub fn has_seat(&self, player: PlayerId) -> bool {
        self.seats.contains_key(&player)
    }

    /// The sidecar is up and connected.
    pub fn connected(&self) -> bool {
        self.stream.is_some()
    }

    /// How far (0 to 1) the seat to act has got with looking ahead; `None` when it is not.
    pub fn progress(&self) -> Option<f32> {
        self.progress
    }

    /// How long the sidecar computed for the answer just read (zero if there was none).
    pub fn take_compute(&mut self) -> Duration {
        std::mem::take(&mut self.computed)
    }

    /// Why and how long the sidecar planned the turn for the answer just read, if it did.
    pub fn take_plan(&mut self) -> Option<serde_json::Value> {
        self.plan.take()
    }

    /// One frame of the active RL seat's turn: sends its next decision, or reads the answer.
    pub fn step(&mut self, state: &GameState, data: &GameData) -> Result<RlStep, String> {
        let player = state.active_player;
        if !self.connect()? {
            return Ok(RlStep::Thinking);
        }
        if self.waiting {
            let Some(answer) = self.read_answer()? else {
                return Ok(RlStep::Thinking);
            };
            self.waiting = false;
            self.progress = None;
            let seat = self.seats.get_mut(&player).ok_or("not an RL seat")?;
            return seat.policy.take(answer).map(RlStep::Play);
        }
        let seat = self.seats.get_mut(&player).ok_or("not an RL seat")?;
        let Some(d) = seat.policy.decide(state, data) else {
            return Ok(RlStep::Play(Command::EndTurn));
        };
        let msg = message(&seat.model, &d);
        let stream = self.stream.as_mut().expect("connected");
        stream
            .set_nonblocking(false)
            .and_then(|()| stream.write_all(&msg))
            .and_then(|()| stream.set_nonblocking(true))
            .map_err(|e| format!("RL sidecar: {e}"))?;
        self.waiting = true;
        Ok(RlStep::Thinking)
    }

    /// The engine refused the seat's last command.
    pub fn refused(&mut self, player: PlayerId, cmd: Command) {
        if let Some(s) = self.seats.get_mut(&player) {
            s.policy.refused(cmd);
        }
    }

    /// Connects once the sidecar listens; false while it is still starting.
    fn connect(&mut self) -> Result<bool, String> {
        if self.stream.is_some() {
            return Ok(true);
        }
        if let Ok(Some(status)) = self.child.try_wait() {
            return Err(format!(
                "the RL sidecar exited ({status}); see the game's console"
            ));
        }
        match TcpStream::connect_timeout(&self.addr, Duration::from_millis(5)) {
            Ok(s) => {
                s.set_nodelay(true).ok();
                self.stream = Some(s);
                Ok(true)
            }
            Err(_) if self.started.elapsed() < START_TIMEOUT => Ok(false),
            Err(e) => Err(format!("the RL sidecar did not start: {e}")),
        }
    }

    /// The answer's action, once its whole line has arrived.
    fn read_answer(&mut self) -> Result<Option<usize>, String> {
        let stream = self.stream.as_mut().expect("connected");
        let mut chunk = [0u8; 256];
        loop {
            match stream.read(&mut chunk) {
                Ok(0) => return Err("the RL sidecar closed the connection".into()),
                Ok(n) => self.buf.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) => return Err(format!("RL sidecar: {e}")),
            }
        }
        let v = loop {
            let Some(end) = self.buf.iter().position(|b| *b == b'\n') else {
                return Ok(None);
            };
            let line: Vec<u8> = self.buf.drain(..=end).collect();
            let v: serde_json::Value =
                serde_json::from_slice(&line).map_err(|e| format!("RL sidecar answer: {e}"))?;
            match v.get("progress").and_then(serde_json::Value::as_f64) {
                Some(p) => self.progress = Some(p as f32),
                None => break v,
            }
        };
        if let Some(e) = v.get("error").and_then(|e| e.as_str()) {
            return Err(format!("RL sidecar: {e}"));
        }
        self.computed = v
            .get("seconds")
            .and_then(serde_json::Value::as_f64)
            .and_then(|s| Duration::try_from_secs_f64(s).ok())
            .unwrap_or_default();
        self.plan = v.get("plan").filter(|p| !p.is_null()).cloned();
        v.get("action")
            .and_then(serde_json::Value::as_u64)
            .map(|a| Some(a as usize))
            .ok_or_else(|| format!("RL sidecar answer without an action: {v}"))
    }
}

impl Drop for RlLink {
    fn drop(&mut self) {
        self.child.kill().ok();
        self.child.wait().ok();
    }
}

/// One decision on the wire (the module docs).
fn message(model: &str, d: &Decision) -> Vec<u8> {
    let p = &d.planes;
    let hw = (p.width * p.height).max(1);
    let a = d.num_actions.max(1);
    let header = serde_json::json!({
        "model": model,
        "cat": [p.cat.len() / hw, p.height, p.width],
        "num": [p.num.len() / hw, p.height, p.width],
        "globals": p.globals.len(),
        "actions": d.num_actions,
        "ints": d.action_ints.len() / a,
        "floats": d.action_floats.len() / a,
    });
    let mut out = serde_json::to_vec(&header).expect("a JSON value");
    out.push(b'\n');
    out.extend_from_slice(&p.cat);
    out.extend_from_slice(&p.num);
    out.extend(p.globals.iter().flat_map(|x| x.to_le_bytes()));
    out.extend(d.action_ints.iter().flat_map(|x| x.to_le_bytes()));
    out.extend(d.action_floats.iter().flat_map(|x| x.to_le_bytes()));
    out
}
