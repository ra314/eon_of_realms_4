//! Host/client multiplayer (REQUIREMENTS.md §14, ARCHITECTURE.md §12), independent of the
//! transport: the host's `MatchServer` turns each incoming message into addressed outgoing
//! messages, and each `MatchClient` keeps its own copy of the match in step by applying the
//! broadcast commands. Messages travel as bincode (`serial::encode`).

use crate::command::{Command, CommandError};
use crate::data::GameData;
use crate::events::GameEvent;
use crate::replay::{GameSession, replay_to};
use crate::serial::{SaveError, decode, encode};
use crate::state::{GameState, PlayerId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// xxHash64 of the bincode-encoded state (ARCHITECTURE.md §12.3).
pub fn state_hash(state: &GameState) -> u64 {
    xxhash_rust::xxh64::xxh64(&encode(state), 0)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ClientMessage {
    JoinLobby {
        lobby_id: String,
        player_name: String,
    },
    /// `round` is the round the client saw when it issued the command; a stale one is refused.
    SubmitCommand {
        round: u32,
        command: Command,
    },
    RequestResync,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ServerMessage {
    /// Full state on join only. `next_sequence` is the sequence the next broadcast will carry.
    LobbyJoined {
        player_id: PlayerId,
        state: Vec<u8>,
        next_sequence: u32,
    },
    JoinRefused {
        reason: JoinRefusal,
    },
    CommandBroadcast {
        sequence: u32,
        command: Command,
    },
    /// To the sender only; nothing changed.
    CommandRejected {
        error: CommandError,
    },
    /// Sent after every `EndTurn`; `sequence` is that of the last applied entry.
    StateHash {
        sequence: u32,
        hash: u64,
    },
    /// The answer to `RequestResync`.
    StateSnapshot {
        state: Vec<u8>,
        next_sequence: u32,
    },
    PlayerEliminated {
        player_id: PlayerId,
    },
    MatchOver {
        winner: Option<PlayerId>,
    },
    /// Every player's nickname, by player index ("" for none): after each join.
    Names {
        names: Vec<String>,
    },
}

/// The longest nickname kept, in characters.
pub const MAX_NAME_CHARS: usize = 20;

/// A nickname as kept: trimmed, without control characters, at most `MAX_NAME_CHARS`.
pub fn clean_name(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(MAX_NAME_CHARS)
        .collect::<String>()
        .trim_end()
        .to_string()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum JoinRefusal {
    WrongLobby,
    /// Every remote seat is taken.
    Full,
}

/// A connection, numbered by the transport.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ClientId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recipient {
    One(ClientId),
    All,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outgoing {
    pub to: Recipient,
    pub message: ServerMessage,
}

/// The host: the lobby and the seat of each connection. The authoritative `GameSession` stays
/// with the caller (the host's frontend, which also runs the AI and any Claude seats on it) and
/// is lent to each call.
pub struct MatchServer {
    pub lobby_id: String,
    /// Players a remote human may take, in seat order.
    remote_seats: Vec<PlayerId>,
    seats: BTreeMap<ClientId, PlayerId>,
    /// How many log entries have been broadcast.
    sent: usize,
    /// Which players were defeated at the last broadcast.
    defeated: Vec<bool>,
    over: bool,
    /// Each player's nickname, by player index ("" for none). Not part of the game state.
    names: Vec<String>,
}

impl MatchServer {
    /// `remote_seats` are the human players played from other machines; the host plays the rest
    /// on `session` directly, and only the host runs the AI. Whatever `session` has logged so far
    /// is the starting point: a joining client receives it as its state.
    pub fn new(session: &GameSession, lobby_id: String, remote_seats: Vec<PlayerId>) -> Self {
        let state = &session.state;
        Self {
            lobby_id,
            remote_seats,
            seats: BTreeMap::new(),
            sent: session.log.entries.len(),
            defeated: defeated(state),
            over: state.outcome.is_some(),
            names: vec![String::new(); state.players.len()],
        }
    }

    /// The players' nicknames, by player index ("" for none).
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Sets the nicknames the host chose (by player index); a joining player names its own seat.
    pub fn set_names(&mut self, names: &[String]) {
        for (i, n) in self.names.iter_mut().enumerate() {
            *n = names.get(i).map_or(String::new(), |n| clean_name(n));
        }
    }

    pub fn remote_seats(&self) -> &[PlayerId] {
        &self.remote_seats
    }

    pub fn seat_of(&self, client: ClientId) -> Option<PlayerId> {
        self.seats.get(&client).copied()
    }

    /// The connection holding `seat`, if any.
    pub fn client_of(&self, seat: PlayerId) -> Option<ClientId> {
        self.seats
            .iter()
            .find(|(_, s)| **s == seat)
            .map(|(c, _)| *c)
    }

    /// Whether the player to act now is played from another machine (connected or not): the
    /// host must not play for them.
    pub fn is_remote_turn(&self, session: &GameSession) -> bool {
        self.remote_seats.contains(&session.state.active_player)
    }

    /// A connection closed; its seat is free for a rejoin.
    pub fn disconnect(&mut self, client: ClientId) {
        self.seats.remove(&client);
    }

    /// Answers a client's message. A command from the connection holding the active seat is
    /// applied to `session`; its events come back for the host's screen.
    pub fn handle(
        &mut self,
        session: &mut GameSession,
        data: &GameData,
        from: ClientId,
        message: ClientMessage,
    ) -> (Vec<Outgoing>, Vec<GameEvent>) {
        let reply = |m| {
            (
                vec![Outgoing {
                    to: Recipient::One(from),
                    message: m,
                }],
                Vec::new(),
            )
        };
        match message {
            ClientMessage::JoinLobby {
                lobby_id,
                player_name,
            } => {
                if lobby_id != self.lobby_id {
                    return reply(ServerMessage::JoinRefused {
                        reason: JoinRefusal::WrongLobby,
                    });
                }
                // A rejoining connection keeps its seat; otherwise the first free one.
                let seat = self.seat_of(from).or_else(|| {
                    self.remote_seats
                        .iter()
                        .copied()
                        .find(|s| !self.seats.values().any(|t| t == s))
                });
                let Some(seat) = seat else {
                    return reply(ServerMessage::JoinRefused {
                        reason: JoinRefusal::Full,
                    });
                };
                self.seats.insert(from, seat);
                let name = clean_name(&player_name);
                if !name.is_empty()
                    && let Some(n) = self.names.get_mut(seat.index())
                {
                    *n = name;
                }
                let (state, next_sequence) = self.snapshot(session, data);
                let joined = Outgoing {
                    to: Recipient::One(from),
                    message: ServerMessage::LobbyJoined {
                        player_id: seat,
                        state,
                        next_sequence,
                    },
                };
                // Everyone joined, the newcomer included, learns the names.
                let names = Outgoing {
                    to: Recipient::All,
                    message: ServerMessage::Names {
                        names: self.names.clone(),
                    },
                };
                (vec![joined, names], Vec::new())
            }
            ClientMessage::RequestResync => {
                let (state, next_sequence) = self.snapshot(session, data);
                reply(ServerMessage::StateSnapshot {
                    state,
                    next_sequence,
                })
            }
            ClientMessage::SubmitCommand { round, command } => {
                let state = &session.state;
                if self.seat_of(from) != Some(state.active_player) || round != state.round_number {
                    return reply(ServerMessage::CommandRejected {
                        error: CommandError::NotYourTurn,
                    });
                }
                match session.submit(data, command) {
                    Ok(events) => (self.flush(session), events),
                    Err(error) => reply(ServerMessage::CommandRejected { error }),
                }
            }
        }
    }

    /// Broadcasts what `session` logged since the last call: every new command, the players it
    /// defeated, the end of the match, and the state hash after an `EndTurn`. The host calls
    /// this after each command it applies itself (its humans', the AI's, Claude's).
    pub fn flush(&mut self, session: &GameSession) -> Vec<Outgoing> {
        let all = |message| Outgoing {
            to: Recipient::All,
            message,
        };
        let entries = &session.log.entries;
        let new = entries.get(self.sent..).unwrap_or_default();
        let mut out: Vec<Outgoing> = new
            .iter()
            .map(|e| {
                all(ServerMessage::CommandBroadcast {
                    sequence: e.sequence,
                    command: e.command.clone(),
                })
            })
            .collect();
        self.sent = entries.len();
        let state = &session.state;
        let now = defeated(state);
        for (p, (was, is)) in self.defeated.iter().zip(&now).enumerate() {
            if *is && !*was {
                out.push(all(ServerMessage::PlayerEliminated {
                    player_id: PlayerId(p as u8),
                }));
            }
        }
        self.defeated = now;
        if let Some(o) = &state.outcome
            && !self.over
        {
            self.over = true;
            out.push(all(ServerMessage::MatchOver {
                winner: Some(o.winner),
            }));
        }
        // After an EndTurn nothing is pending, so `state` is the state after that entry.
        if let Some(last) = new.last()
            && last.command == Command::EndTurn
            && session.undoable_move().is_none()
        {
            out.push(all(ServerMessage::StateHash {
                sequence: last.sequence,
                hash: state_hash(state),
            }));
        }
        out
    }

    /// The state after every logged entry, encoded, and the sequence of the next. A move the
    /// host can still take back is applied to `session.state` but not logged, so then the state
    /// is rebuilt from the log.
    fn snapshot(&self, session: &GameSession, data: &GameData) -> (Vec<u8>, u32) {
        let log = &session.log;
        let state = if session.undoable_move().is_some() {
            encode(&replay_to(log, data, log.entries.len()))
        } else {
            encode(&session.state)
        };
        (state, log.entries.len() as u32)
    }
}

fn defeated(state: &GameState) -> Vec<bool> {
    state
        .players
        .iter()
        .map(|p| p.defeated_round.is_some())
        .collect()
}

/// What a client got from one server message.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Received {
    /// The local state no longer matches the host's: send this.
    pub reply: Option<ClientMessage>,
    /// What an applied broadcast did.
    pub events: Vec<GameEvent>,
    /// The whole state was replaced (a snapshot).
    pub resynced: bool,
    /// The players' nicknames, when the host sent them.
    pub names: Option<Vec<String>>,
}

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("the host sent a state that cannot be read: {0}")]
    BadState(#[from] SaveError),
    #[error("not joined to a lobby")]
    NotJoined,
}

/// A remote player: its seat and where its copy of the match is. The `GameSession` itself stays
/// with the caller and is lent to each call.
pub struct MatchClient {
    pub player: PlayerId,
    next_sequence: u32,
}

impl MatchClient {
    /// From the host's `LobbyJoined`: the client and its copy of the match.
    pub fn join(message: ServerMessage) -> Result<(Self, GameSession), ClientError> {
        match message {
            ServerMessage::LobbyJoined {
                player_id,
                state,
                next_sequence,
            } => Ok((
                Self {
                    player: player_id,
                    next_sequence,
                },
                GameSession::new(decode(&state)?, None),
            )),
            _ => Err(ClientError::NotJoined),
        }
    }

    /// The sequence the next broadcast should carry.
    pub fn next_sequence(&self) -> u32 {
        self.next_sequence
    }

    /// The message to send for a local command, checked against the local state first.
    pub fn submit(
        &self,
        session: &GameSession,
        data: &GameData,
        command: Command,
    ) -> Result<ClientMessage, CommandError> {
        let state = &session.state;
        if state.active_player != self.player {
            return Err(CommandError::NotYourTurn);
        }
        crate::mutation::validate_command(state, data, &command)?;
        Ok(ClientMessage::SubmitCommand {
            round: state.round_number,
            command,
        })
    }

    pub fn handle(
        &mut self,
        session: &mut GameSession,
        data: &GameData,
        message: ServerMessage,
    ) -> Result<Received, ClientError> {
        let resync = Ok(Received {
            reply: Some(ClientMessage::RequestResync),
            ..Received::default()
        });
        let mut got = Received::default();
        match message {
            ServerMessage::CommandBroadcast { sequence, command } => {
                if sequence != self.next_sequence {
                    return resync;
                }
                match session.submit(data, command) {
                    Ok(events) => got.events = events,
                    Err(_) => return resync,
                }
                self.next_sequence += 1;
            }
            ServerMessage::StateHash { sequence, hash } => {
                if sequence + 1 != self.next_sequence || state_hash(&session.state) != hash {
                    return resync;
                }
            }
            ServerMessage::StateSnapshot {
                state,
                next_sequence,
            } => {
                *session = GameSession::new(decode(&state)?, None);
                self.next_sequence = next_sequence;
                got.resynced = true;
            }
            ServerMessage::Names { names } => {
                got.names = Some(names.iter().map(|n| clean_name(n)).collect());
            }
            _ => {}
        }
        Ok(got)
    }
}
