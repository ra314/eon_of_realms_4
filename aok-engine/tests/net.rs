//! Host and clients in memory (REQUIREMENTS.md §14, ARCHITECTURE.md §12): joining, turn
//! ownership, broadcasts, state hashes, desync recovery and rejoining.

mod common;

use aok_engine::command::{Command, CommandError};
use aok_engine::data::CivId;
use aok_engine::mutation::setup_match;
use aok_engine::net::{
    ClientId, ClientMessage, JoinRefusal, MatchClient, MatchServer, Outgoing, Recipient,
    ServerMessage, state_hash,
};
use aok_engine::prng::PrngState;
use aok_engine::query::legal_commands;
use aok_engine::replay::GameSession;
use aok_engine::state::PlayerId;
use common::*;
use std::collections::BTreeMap;

const LOBBY: &str = "lobby-1";

/// The host plays P0; remote humans take P1 and P2.
struct Net {
    session: GameSession,
    server: MatchServer,
    clients: BTreeMap<ClientId, (MatchClient, GameSession)>,
}

impl Net {
    fn new() -> Self {
        let map = load_map("arabia");
        let civs = [CivId::Franks, CivId::Britons, CivId::Mongols];
        let civs = &civs[..map.starting_positions.len().min(3)];
        let (state, _) = setup_match(config(civs), &map, data()).unwrap();
        let session = GameSession::new(state, None);
        let seats = (1..civs.len() as u8).map(PlayerId).collect();
        Self {
            server: MatchServer::new(&session, LOBBY.into(), seats),
            session,
            clients: BTreeMap::new(),
        }
    }

    fn handle(&mut self, from: ClientId, message: ClientMessage) -> Vec<Outgoing> {
        self.server
            .handle(&mut self.session, data(), from, message)
            .0
    }

    fn join(&mut self, id: ClientId) -> ServerMessage {
        let join = ClientMessage::JoinLobby {
            lobby_id: LOBBY.into(),
            player_name: format!("p{}", id.0),
        };
        let mut out = self.handle(id, join);
        let msg = out.remove(0).message;
        // A join is followed by the names, to everyone joined.
        match &msg {
            ServerMessage::LobbyJoined { .. } => {
                assert!(matches!(
                    out[..],
                    [Outgoing {
                        to: Recipient::All,
                        message: ServerMessage::Names { .. }
                    }]
                ));
            }
            _ => assert!(out.is_empty()),
        }
        if matches!(msg, ServerMessage::LobbyJoined { .. }) {
            self.clients
                .insert(id, MatchClient::join(msg.clone()).unwrap());
        }
        msg
    }

    /// Delivers messages until nothing is left; returns what each client received.
    fn deliver(&mut self, mut out: Vec<Outgoing>) -> BTreeMap<ClientId, Vec<ServerMessage>> {
        let mut seen: BTreeMap<ClientId, Vec<ServerMessage>> = BTreeMap::new();
        while !out.is_empty() {
            let mut next = Vec::new();
            for o in out {
                let to: Vec<ClientId> = match o.to {
                    Recipient::One(c) => vec![c],
                    Recipient::All => self.clients.keys().copied().collect(),
                };
                for c in to {
                    seen.entry(c).or_default().push(o.message.clone());
                    let Some((client, session)) = self.clients.get_mut(&c) else {
                        continue;
                    };
                    let got = client.handle(session, data(), o.message.clone()).unwrap();
                    if let Some(m) = got.reply {
                        next.extend(self.handle(c, m));
                    }
                }
            }
            out = next;
        }
        seen
    }

    /// The host plays `command` for a seat it plays, and broadcasts it.
    fn play_local(&mut self, command: Command) -> Result<Vec<Outgoing>, CommandError> {
        if self.server.is_remote_turn(&self.session) {
            return Err(CommandError::NotYourTurn);
        }
        self.session.submit(data(), command)?;
        Ok(self.server.flush(&self.session))
    }

    /// Whoever's turn it is plays `command`: the host locally, or the client in that seat.
    fn play(&mut self, command: Command) -> BTreeMap<ClientId, Vec<ServerMessage>> {
        let active = self.session.state.active_player;
        let seat = self
            .clients
            .iter()
            .find(|(_, (c, _))| c.player == active)
            .map(|(id, _)| *id);
        let out = match seat {
            None => self.play_local(command).unwrap(),
            Some(id) => {
                let (client, session) = &self.clients[&id];
                let msg = client.submit(session, data(), command).unwrap();
                self.handle(id, msg)
            }
        };
        self.deliver(out)
    }

    fn assert_in_sync(&self) {
        let host = state_hash(&self.session.state);
        for (c, session) in self.clients.values() {
            assert_eq!(
                state_hash(&session.state),
                host,
                "client {:?} out of sync",
                c.player
            );
        }
    }
}

#[test]
fn clients_take_free_seats_and_the_lobby_fills_up() {
    let mut net = Net::new();
    let wrong = net.handle(
        ClientId(9),
        ClientMessage::JoinLobby {
            lobby_id: "nope".into(),
            player_name: "x".into(),
        },
    );
    assert_eq!(
        wrong[0].message,
        ServerMessage::JoinRefused {
            reason: JoinRefusal::WrongLobby
        }
    );
    let seats = net.session.state.players.len() - 1;
    for i in 0..seats {
        assert!(matches!(
            net.join(ClientId(i as u32)),
            ServerMessage::LobbyJoined { .. }
        ));
    }
    assert_eq!(
        net.join(ClientId(50)),
        ServerMessage::JoinRefused {
            reason: JoinRefusal::Full
        }
    );
    assert_eq!(net.server.seat_of(ClientId(0)), Some(PlayerId(1)));
    net.assert_in_sync();
}

#[test]
fn only_the_active_seat_may_submit() {
    let mut net = Net::new();
    net.join(ClientId(0));
    // P0 (the host) is active: the client is refused, and the host cannot play the client's seat.
    let out = net.handle(
        ClientId(0),
        ClientMessage::SubmitCommand {
            round: 1,
            command: Command::EndTurn,
        },
    );
    assert_eq!(
        out[0].message,
        ServerMessage::CommandRejected {
            error: CommandError::NotYourTurn
        }
    );
    net.play(Command::EndTurn);
    assert_eq!(
        net.play_local(Command::EndTurn),
        Err(CommandError::NotYourTurn)
    );
    // A stale round is refused too.
    let out = net.handle(
        ClientId(0),
        ClientMessage::SubmitCommand {
            round: 0,
            command: Command::EndTurn,
        },
    );
    assert_eq!(
        out[0].message,
        ServerMessage::CommandRejected {
            error: CommandError::NotYourTurn
        }
    );
}

#[test]
fn random_play_keeps_every_client_in_step() {
    let mut net = Net::new();
    let seats = net.session.state.players.len() - 1;
    for i in 0..seats {
        net.join(ClientId(i as u32));
    }
    let mut pick = PrngState::from_seed(3);
    let mut hashes = 0;
    while net.session.state.round_number <= 8 && net.session.state.outcome.is_none() {
        let cmds = legal_commands(&net.session.state, data());
        let cmd = if pick.roll_percent(15) {
            Command::EndTurn
        } else {
            cmds[pick.pick_one(cmds.len() as u32) as usize].clone()
        };
        let seen = net.play(cmd);
        hashes += seen
            .values()
            .flatten()
            .filter(|m| matches!(m, ServerMessage::StateHash { .. }))
            .count();
        // Nobody asked for a resync: no client got a snapshot.
        assert!(
            !seen
                .values()
                .flatten()
                .any(|m| matches!(m, ServerMessage::StateSnapshot { .. }))
        );
    }
    assert!(hashes > 0);
    net.assert_in_sync();
}

#[test]
fn a_desynced_client_resyncs_at_the_next_hash_and_a_rejoin_gets_the_current_state() {
    let mut net = Net::new();
    net.join(ClientId(0));
    // Corrupt the client's copy.
    net.clients.get_mut(&ClientId(0)).unwrap().1.state.players[0].gold = 1;
    let seen = net.play(Command::EndTurn);
    assert!(
        seen[&ClientId(0)]
            .iter()
            .any(|m| matches!(m, ServerMessage::StateSnapshot { .. }))
    );
    net.assert_in_sync();

    // The client drops and comes back on a new connection: same seat, current state.
    net.server.disconnect(ClientId(0));
    net.clients.remove(&ClientId(0));
    let msg = net.join(ClientId(7));
    assert!(matches!(
        msg,
        ServerMessage::LobbyJoined {
            player_id: PlayerId(1),
            ..
        }
    ));
    net.assert_in_sync();
    net.play(Command::EndTurn);
    net.assert_in_sync();
}

#[test]
fn a_join_during_a_move_the_host_can_take_back_gets_the_logged_state() {
    let mut net = Net::new();
    // The host (P0) moves a unit; the move stays undoable and out of the log.
    let mv = legal_commands(&net.session.state, data())
        .into_iter()
        .find(|c| {
            matches!(c, Command::MoveUnit { .. }) && {
                let mut s = net.session.state.clone();
                let before = s.prng;
                aok_engine::mutation::apply_command(&mut s, data(), c).is_ok() && s.prng == before
            }
        })
        .expect("a move");
    net.session.submit_move(data(), mv).unwrap();
    assert!(net.session.undoable_move().is_some());
    assert!(net.server.flush(&net.session).is_empty());
    net.join(ClientId(0));
    // The next command logs the move: the client gets both and ends up in step.
    let seen = net.play(Command::EndTurn);
    assert_eq!(
        seen[&ClientId(0)]
            .iter()
            .filter(|m| matches!(m, ServerMessage::CommandBroadcast { .. }))
            .count(),
        2
    );
    assert!(
        !seen[&ClientId(0)]
            .iter()
            .any(|m| matches!(m, ServerMessage::StateSnapshot { .. }))
    );
    net.assert_in_sync();
}

#[test]
fn joining_players_name_their_seats_and_everyone_learns_the_names() {
    let mut net = Net::new();
    net.server.set_names(&["  Host  ".into(), "ignored".into()]);
    let n = net.session.state.players.len();
    let out = net.handle(
        ClientId(0),
        ClientMessage::JoinLobby {
            lobby_id: LOBBY.into(),
            player_name: "  A very long nickname indeed\n".into(),
        },
    );
    let ServerMessage::Names { names } = &out[1].message else {
        panic!("no names after the join");
    };
    assert_eq!(names.len(), n);
    assert_eq!(names[0], "Host");
    // The joiner takes seat 1 and its name replaces the host's.
    assert_eq!(names[1], "A very long nickname");
    assert_eq!(names[1].chars().count(), aok_engine::net::MAX_NAME_CHARS);
    // An empty name keeps the host's.
    net.server
        .set_names(&[String::new(), String::new(), "Third".into()]);
    if n > 2 {
        let out = net.handle(
            ClientId(1),
            ClientMessage::JoinLobby {
                lobby_id: LOBBY.into(),
                player_name: "   ".into(),
            },
        );
        let ServerMessage::Names { names } = &out[1].message else {
            panic!("no names after the join");
        };
        assert_eq!(names[2], "Third");
    }
}
