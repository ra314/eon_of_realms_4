//! Host and clients in memory (REQUIREMENTS.md §14, ARCHITECTURE.md §12): joining, turn
//! ownership, broadcasts, state hashes, desync recovery and rejoining.

mod common;

use aok_engine::command::{Command, CommandError};
use aok_engine::data::CivId;
use aok_engine::mutation::setup_match;
use aok_engine::net::{
    ClientAction, ClientId, ClientMessage, JoinRefusal, MatchClient, MatchServer, Outgoing,
    Recipient, ServerMessage, state_hash,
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
    server: MatchServer,
    clients: BTreeMap<ClientId, MatchClient>,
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
            server: MatchServer::new(session, LOBBY.into(), seats),
            clients: BTreeMap::new(),
        }
    }

    fn join(&mut self, id: ClientId) -> ServerMessage {
        let join = ClientMessage::JoinLobby {
            lobby_id: LOBBY.into(),
            player_name: format!("p{}", id.0),
        };
        let mut out = self.server.handle(data(), id, join);
        assert_eq!(out.len(), 1);
        let msg = out.remove(0).message;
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
                    let Some(client) = self.clients.get_mut(&c) else {
                        continue;
                    };
                    if let ClientAction::Send(m) = client.handle(data(), o.message.clone()).unwrap()
                    {
                        next.extend(self.server.handle(data(), c, m));
                    }
                }
            }
            out = next;
        }
        seen
    }

    /// Whoever's turn it is plays `command`: the host locally, or the client in that seat.
    fn play(&mut self, command: Command) -> BTreeMap<ClientId, Vec<ServerMessage>> {
        let active = self.server.session.state.active_player;
        let seat = self
            .clients
            .iter()
            .find(|(_, c)| c.player == active)
            .map(|(id, _)| *id);
        let out = match seat {
            None => self.server.submit_local(data(), command).unwrap(),
            Some(id) => {
                let msg = self.clients[&id].submit(data(), command).unwrap();
                self.server.handle(data(), id, msg)
            }
        };
        self.deliver(out)
    }

    fn assert_in_sync(&self) {
        let host = state_hash(&self.server.session.state);
        for c in self.clients.values() {
            assert_eq!(
                state_hash(&c.session.state),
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
    let wrong = net.server.handle(
        data(),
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
    let seats = net.server.session.state.players.len() - 1;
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
    let out = net.server.handle(
        data(),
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
        net.server.submit_local(data(), Command::EndTurn),
        Err(CommandError::NotYourTurn)
    );
    // A stale round is refused too.
    let out = net.server.handle(
        data(),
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
    let seats = net.server.session.state.players.len() - 1;
    for i in 0..seats {
        net.join(ClientId(i as u32));
    }
    let mut pick = PrngState::from_seed(3);
    let mut hashes = 0;
    while net.server.session.state.round_number <= 8 && net.server.session.state.outcome.is_none() {
        let cmds = legal_commands(&net.server.session.state, data());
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
    net.clients
        .get_mut(&ClientId(0))
        .unwrap()
        .session
        .state
        .players[0]
        .gold = 1;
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
