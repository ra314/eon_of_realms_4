//! Host/client multiplayer (REQUIREMENTS.md §14, ARCHITECTURE.md §12), independent of the
//! transport: the host's `MatchServer` turns each incoming message into addressed outgoing
//! messages, and each `MatchClient` keeps its own copy of the match in step by applying the
//! broadcast commands. Messages travel as bincode (`serial::encode`).

use crate::command::{Command, CommandError};
use crate::data::GameData;
use crate::events::GameEvent;
use crate::replay::GameSession;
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

/// The host: the authoritative session, the lobby and the seat of each connection.
pub struct MatchServer {
    pub session: GameSession,
    pub lobby_id: String,
    /// Players a remote human may take, in seat order.
    remote_seats: Vec<PlayerId>,
    seats: BTreeMap<ClientId, PlayerId>,
}

impl MatchServer {
    /// `remote_seats` are the human players played from other machines; the host plays the rest
    /// through `submit_local`, and only the host runs the AI.
    pub fn new(session: GameSession, lobby_id: String, remote_seats: Vec<PlayerId>) -> Self {
        Self {
            session,
            lobby_id,
            remote_seats,
            seats: BTreeMap::new(),
        }
    }

    fn next_sequence(&self) -> u32 {
        self.session.log.entries.len() as u32
    }

    pub fn seat_of(&self, client: ClientId) -> Option<PlayerId> {
        self.seats.get(&client).copied()
    }

    /// A connection closed; its seat is free for a rejoin.
    pub fn disconnect(&mut self, client: ClientId) {
        self.seats.remove(&client);
    }

    pub fn handle(
        &mut self,
        data: &GameData,
        from: ClientId,
        message: ClientMessage,
    ) -> Vec<Outgoing> {
        let reply = |m| {
            vec![Outgoing {
                to: Recipient::One(from),
                message: m,
            }]
        };
        match message {
            ClientMessage::JoinLobby { lobby_id, .. } => {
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
                reply(ServerMessage::LobbyJoined {
                    player_id: seat,
                    state: encode(&self.session.state),
                    next_sequence: self.next_sequence(),
                })
            }
            ClientMessage::RequestResync => reply(ServerMessage::StateSnapshot {
                state: encode(&self.session.state),
                next_sequence: self.next_sequence(),
            }),
            ClientMessage::SubmitCommand { round, command } => {
                let state = &self.session.state;
                if self.seat_of(from) != Some(state.active_player) || round != state.round_number {
                    return reply(ServerMessage::CommandRejected {
                        error: CommandError::NotYourTurn,
                    });
                }
                match self.apply(data, command) {
                    Ok(out) => out,
                    Err(error) => reply(ServerMessage::CommandRejected { error }),
                }
            }
        }
    }

    /// A command from a player the host plays (a local human or the AI). It must be the active
    /// player's; the result goes to every client.
    pub fn submit_local(
        &mut self,
        data: &GameData,
        command: Command,
    ) -> Result<Vec<Outgoing>, CommandError> {
        if self
            .seats
            .values()
            .any(|s| *s == self.session.state.active_player)
        {
            return Err(CommandError::NotYourTurn);
        }
        self.apply(data, command)
    }

    fn apply(&mut self, data: &GameData, command: Command) -> Result<Vec<Outgoing>, CommandError> {
        let sequence = self.next_sequence();
        let before: Vec<bool> = self
            .session
            .state
            .players
            .iter()
            .map(|p| p.defeated_round.is_some())
            .collect();
        let events = self.session.submit(data, command.clone())?;
        let all = |message| Outgoing {
            to: Recipient::All,
            message,
        };
        let mut out = vec![all(ServerMessage::CommandBroadcast {
            sequence,
            command: command.clone(),
        })];
        out.extend(
            outcome_messages(&before, &self.session.state, &events)
                .into_iter()
                .map(all),
        );
        if command == Command::EndTurn {
            out.push(all(ServerMessage::StateHash {
                sequence,
                hash: state_hash(&self.session.state),
            }));
        }
        Ok(out)
    }
}

/// `PlayerEliminated` for each player the command defeated, and `MatchOver` if it ended the
/// match.
fn outcome_messages(
    before: &[bool],
    state: &GameState,
    events: &[GameEvent],
) -> Vec<ServerMessage> {
    let mut out: Vec<ServerMessage> = state
        .players
        .iter()
        .zip(before)
        .filter(|(p, was)| p.defeated_round.is_some() && !**was)
        .map(|(p, _)| ServerMessage::PlayerEliminated { player_id: p.id })
        .collect();
    for e in events {
        if let GameEvent::MatchOver { winner } = e {
            out.push(ServerMessage::MatchOver { winner: *winner });
        }
    }
    out
}

/// What a client must do after a server message.
#[derive(Clone, Debug, PartialEq)]
pub enum ClientAction {
    None,
    /// The local state no longer matches the host's: send this.
    Send(ClientMessage),
}

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("the host sent a state that cannot be read: {0}")]
    BadState(#[from] SaveError),
    #[error("not joined to a lobby")]
    NotJoined,
}

/// A remote player: its seat and its own copy of the match.
pub struct MatchClient {
    pub player: PlayerId,
    pub session: GameSession,
    next_sequence: u32,
}

impl MatchClient {
    /// From the host's `LobbyJoined`.
    pub fn join(message: ServerMessage) -> Result<Self, ClientError> {
        match message {
            ServerMessage::LobbyJoined {
                player_id,
                state,
                next_sequence,
            } => Ok(Self {
                player: player_id,
                session: GameSession::new(decode(&state)?, None),
                next_sequence,
            }),
            _ => Err(ClientError::NotJoined),
        }
    }

    /// The message to send for a local command, checked against the local state first.
    pub fn submit(&self, data: &GameData, command: Command) -> Result<ClientMessage, CommandError> {
        let state = &self.session.state;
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
        data: &GameData,
        message: ServerMessage,
    ) -> Result<ClientAction, ClientError> {
        let resync = Ok(ClientAction::Send(ClientMessage::RequestResync));
        match message {
            ServerMessage::CommandBroadcast { sequence, command } => {
                if sequence != self.next_sequence || self.session.submit(data, command).is_err() {
                    return resync;
                }
                self.next_sequence += 1;
            }
            ServerMessage::StateHash { sequence, hash } => {
                if sequence + 1 != self.next_sequence || state_hash(&self.session.state) != hash {
                    return resync;
                }
            }
            ServerMessage::StateSnapshot {
                state,
                next_sequence,
            } => {
                self.session = GameSession::new(decode(&state)?, None);
                self.next_sequence = next_sequence;
            }
            _ => {}
        }
        Ok(ClientAction::None)
    }
}
