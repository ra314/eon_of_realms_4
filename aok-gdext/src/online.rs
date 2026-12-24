//! Online play over TCP (REQUIREMENTS.md §14, ARCHITECTURE.md §12): the transport around the
//! engine's `MatchServer` and `MatchClient`. The host listens on every interface at the fixed
//! port `PORT`; each message is a bincode frame (`serial::encode`) behind its length as a
//! little-endian u32. Sockets are non-blocking and polled once per frame from the match screen,
//! except that a client waits for the host's answer to its own command, so the screen gets that
//! command's events (or refusal) back at once, as in a local match.

use aok_engine::command::Command;
use aok_engine::data::GameData;
use aok_engine::events::GameEvent;
use aok_engine::net::{
    ClientId, ClientMessage, JoinRefusal, MatchClient, MatchServer, Outgoing, Recipient,
    ServerMessage,
};
use aok_engine::replay::GameSession;
use aok_engine::serial::{decode, encode};
use aok_engine::state::PlayerId;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

/// The port online matches are hosted on and joined at.
pub const PORT: u16 = 47480;
/// The one lobby a host serves: a machine hosts one match at a time, so players join with the
/// address alone.
const LOBBY: &str = "eon-of-realms";
/// A frame larger than this is refused (the biggest map's state is a few megabytes).
const MAX_FRAME: usize = 64 << 20;
/// How long a client waits to connect, for the match on joining, and for its command's answer.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const JOIN_TIMEOUT: Duration = Duration::from_secs(30);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(15);

/// This machine's part in an online match.
pub enum Net {
    Host(Host),
    Client(Client),
}

/// One TCP connection with its unsent and unread bytes.
struct Conn {
    stream: TcpStream,
    inbox: Vec<u8>,
    outbox: Vec<u8>,
}

impl Conn {
    fn new(stream: TcpStream) -> std::io::Result<Self> {
        stream.set_nonblocking(true)?;
        stream.set_nodelay(true)?;
        Ok(Self {
            stream,
            inbox: Vec::new(),
            outbox: Vec::new(),
        })
    }

    fn queue<T: Serialize>(&mut self, message: &T) {
        let body = encode(message);
        self.outbox
            .extend_from_slice(&(body.len() as u32).to_le_bytes());
        self.outbox.extend_from_slice(&body);
    }

    /// Writes what it can and reads what has arrived. Err once the connection is gone.
    fn pump(&mut self) -> std::io::Result<()> {
        while !self.outbox.is_empty() {
            match self.stream.write(&self.outbox) {
                Ok(0) => return Err(ErrorKind::WriteZero.into()),
                Ok(n) => {
                    self.outbox.drain(..n);
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        let mut buf = [0u8; 64 * 1024];
        loop {
            match self.stream.read(&mut buf) {
                Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                Ok(n) => self.inbox.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(()),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
    }

    /// The next whole message received, if any. Err on a frame that cannot be read.
    fn next<T: DeserializeOwned>(&mut self) -> Result<Option<T>, String> {
        let Some(head) = self.inbox.get(..4) else {
            return Ok(None);
        };
        let len = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
        if len > MAX_FRAME {
            return Err(format!("a message of {len} bytes is too large"));
        }
        if self.inbox.len() < 4 + len {
            return Ok(None);
        }
        let frame: Vec<u8> = self.inbox.drain(..4 + len).skip(4).collect();
        decode(&frame).map(Some).map_err(|e| {
            format!("a message that cannot be read ({e}): is it the same version of the game?")
        })
    }
}

/// What a poll brought: the events of commands applied, and lines for the screen.
#[derive(Default)]
pub struct Polled {
    pub events: Vec<GameEvent>,
    pub log: Vec<String>,
    /// Client only: the whole state was replaced by the host's.
    pub resynced: bool,
    /// Client only: the connection to the host is gone.
    pub lost: bool,
    /// The players' nicknames (by player index), when they changed: a player joined.
    pub names: Option<Vec<String>>,
}

/// The host: the listening socket, a connection per remote player and the seats.
pub struct Host {
    listener: TcpListener,
    conns: BTreeMap<ClientId, Conn>,
    next_id: u32,
    pub server: MatchServer,
}

impl Host {
    /// Listens on every interface at `PORT` for the players of `remote_seats`.
    /// `names`: the nicknames the host chose, by player index.
    pub fn listen(
        session: &GameSession,
        remote_seats: Vec<PlayerId>,
        names: &[String],
    ) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("0.0.0.0", PORT))?;
        listener.set_nonblocking(true)?;
        let mut server = MatchServer::new(session, LOBBY.into(), remote_seats);
        server.set_names(names);
        Ok(Self {
            listener,
            conns: BTreeMap::new(),
            next_id: 0,
            server,
        })
    }

    /// The remote seats with a player connected.
    pub fn connected(&self) -> Vec<PlayerId> {
        self.server
            .remote_seats()
            .iter()
            .copied()
            .filter(|s| self.server.client_of(*s).is_some())
            .collect()
    }

    /// Sends what `session` logged since the last call to every client. Call after each command
    /// the host applies itself.
    pub fn broadcast(&mut self, session: &GameSession) {
        let out = self.server.flush(session);
        self.deliver(out);
    }

    /// Accepts connections, answers what clients sent, and plays their commands on `session`.
    pub fn poll(&mut self, session: &mut GameSession, data: &GameData) -> Polled {
        let mut polled = Polled::default();
        self.broadcast(session);
        loop {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    if let Ok(conn) = Conn::new(stream) {
                        self.conns.insert(ClientId(self.next_id), conn);
                        self.next_id += 1;
                    }
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        let ids: Vec<ClientId> = self.conns.keys().copied().collect();
        for id in ids {
            let mut gone = false;
            let mut messages = Vec::new();
            if let Some(conn) = self.conns.get_mut(&id) {
                gone = conn.pump().is_err();
                loop {
                    match conn.next::<ClientMessage>() {
                        Ok(Some(m)) => messages.push(m),
                        Ok(None) => break,
                        Err(_) => {
                            gone = true;
                            break;
                        }
                    }
                }
            }
            for m in messages {
                let joining = matches!(m, ClientMessage::JoinLobby { .. });
                let (out, events) = self.server.handle(session, data, id, m);
                if joining && let Some(seat) = self.server.seat_of(id) {
                    let name = self.server.names().get(seat.index()).cloned();
                    polled.log.push(match name.filter(|n| !n.is_empty()) {
                        Some(n) => format!("Player {} ({n}) joined", seat.0 + 1),
                        None => format!("Player {} joined", seat.0 + 1),
                    });
                    polled.names = Some(self.server.names().to_vec());
                }
                // A refused join is answered, then the connection closed.
                if out
                    .iter()
                    .any(|o| matches!(o.message, ServerMessage::JoinRefused { .. }))
                {
                    gone = true;
                }
                polled.events.extend(events);
                self.deliver(out);
            }
            if gone {
                if let Some(mut conn) = self.conns.remove(&id) {
                    let _ = conn.pump();
                }
                if let Some(seat) = self.server.seat_of(id) {
                    polled.log.push(format!("Player {} left", seat.0 + 1));
                }
                self.server.disconnect(id);
            }
        }
        polled
    }

    fn deliver(&mut self, out: Vec<Outgoing>) {
        for o in out {
            match o.to {
                Recipient::One(c) => {
                    if let Some(conn) = self.conns.get_mut(&c) {
                        conn.queue(&o.message);
                    }
                }
                // Only joined connections follow the match.
                Recipient::All => {
                    for (c, conn) in &mut self.conns {
                        if self.server.seat_of(*c).is_some() {
                            conn.queue(&o.message);
                        }
                    }
                }
            }
        }
        for conn in self.conns.values_mut() {
            // A broken connection shows up at the next poll.
            let _ = conn.pump();
        }
    }
}

/// A remote player's link to the host.
pub struct Client {
    conn: Conn,
    pub client: MatchClient,
    pub lost: bool,
    /// This player's move that they can still take back (`submit_move`): applied to the local
    /// copy only, and sent to the host when kept, as a local match keeps it.
    pending: Option<Command>,
}

impl Client {
    /// Connects to `address` (a host name or IP, at `PORT` unless it names a port) and joins its
    /// match: the link and the match as the host has it.
    /// `name`: this player's nickname ("" for none).
    pub fn join(address: &str, name: &str) -> Result<(Self, GameSession), String> {
        let address = address.trim();
        if address.is_empty() {
            return Err("enter the host's address".into());
        }
        let addrs: Vec<SocketAddr> = address
            .to_socket_addrs()
            .or_else(|_| (address, PORT).to_socket_addrs())
            .or_else(|_| (address.trim_matches(['[', ']']), PORT).to_socket_addrs())
            .map_err(|e| format!("cannot find {address}: {e}"))?
            .collect();
        let mut last = format!("cannot find {address}");
        let mut stream = None;
        for a in &addrs {
            match TcpStream::connect_timeout(a, CONNECT_TIMEOUT) {
                Ok(s) => {
                    stream = Some(s);
                    break;
                }
                Err(e) => last = format!("cannot connect to {a}: {e}"),
            }
        }
        let stream = stream.ok_or(last)?;
        let mut conn = Conn::new(stream).map_err(|e| e.to_string())?;
        conn.queue(&ClientMessage::JoinLobby {
            lobby_id: LOBBY.into(),
            player_name: name.to_string(),
        });
        let deadline = Instant::now() + JOIN_TIMEOUT;
        loop {
            conn.pump()
                .map_err(|e| format!("the host closed the connection: {e}"))?;
            match conn.next::<ServerMessage>()? {
                Some(m @ ServerMessage::LobbyJoined { .. }) => {
                    let (client, session) = MatchClient::join(m).map_err(|e| e.to_string())?;
                    return Ok((
                        Self {
                            conn,
                            client,
                            lost: false,
                            pending: None,
                        },
                        session,
                    ));
                }
                Some(ServerMessage::JoinRefused { reason }) => {
                    return Err(match reason {
                        JoinRefusal::WrongLobby => "that is not an Eon of Realms match".into(),
                        JoinRefusal::Full => "every online seat of that match is taken".into(),
                    });
                }
                Some(_) => {}
                None if Instant::now() > deadline => {
                    return Err("the host did not answer".into());
                }
                None => std::thread::sleep(Duration::from_millis(2)),
            }
        }
    }

    /// Applies what the host sent.
    pub fn poll(&mut self, session: &mut GameSession, data: &GameData) -> Polled {
        let mut polled = Polled::default();
        if !self.lost {
            if self.conn.pump().is_err() {
                self.lose(&mut polled);
            }
            // What arrived before the connection closed still counts.
            while let Some(m) = self.next(&mut polled) {
                // The host's match moved on: a move still pending here would stand on a state
                // the host does not have.
                if !matches!(m, ServerMessage::Names { .. }) && self.pending.take().is_some() {
                    session.undo_move();
                }
                self.apply(session, data, m, &mut polled);
            }
        }
        polled.lost = self.lost;
        polled
    }

    /// Sends this player's command, after the move still pending, and waits for the host's
    /// answer: the command's events, or why it was refused.
    pub fn submit(
        &mut self,
        session: &mut GameSession,
        data: &GameData,
        command: Command,
    ) -> Result<Vec<GameEvent>, String> {
        let mover = session.undoable_move();
        let mut events = self.keep_move(session, data)?;
        if aok_engine::replay::goes_on(&session.state, data, mover, &command)
            .map_err(|e| e.to_string())?
        {
            events.extend(self.send(session, data, command)?);
        }
        Ok(events)
    }

    /// This player's `MoveUnit`, which they can take back with `undo_move` until their next
    /// command, as in a local match (`GameSession::submit_move`): it is played on the local copy
    /// alone until kept. A move kept at once (an ambush) goes to the host.
    pub fn submit_move(
        &mut self,
        session: &mut GameSession,
        data: &GameData,
        command: Command,
    ) -> Result<Vec<GameEvent>, String> {
        if !matches!(command, Command::MoveUnit { .. }) {
            return self.submit(session, data, command);
        }
        if self.lost {
            return Err("the connection to the host is lost".into());
        }
        let mut events = self.keep_move(session, data)?;
        self.client
            .submit(session, data, command.clone())
            .map_err(|e| e.to_string())?;
        let before = session.state.clone();
        let logged = session.log.entries.len();
        let moved = session
            .submit_move(data, command.clone())
            .map_err(|e| e.to_string())?;
        if session.undoable_move().is_some() {
            self.pending = Some(command);
            events.extend(moved);
            return Ok(events);
        }
        session.state = before;
        session.log.entries.truncate(logged);
        events.extend(self.send(session, data, command)?);
        Ok(events)
    }

    /// Takes back the pending move. Returns whether there was one.
    pub fn undo_move(&mut self, session: &mut GameSession) -> bool {
        self.pending = None;
        session.undo_move()
    }

    /// Keeps the pending move: the host plays it, and its events (what it uncovered) come back.
    pub fn keep_move(
        &mut self,
        session: &mut GameSession,
        data: &GameData,
    ) -> Result<Vec<GameEvent>, String> {
        let Some(command) = self.pending.take() else {
            return Ok(Vec::new());
        };
        if !session.undo_move() {
            return Ok(Vec::new());
        }
        self.send(session, data, command)
    }

    /// Sends a command and waits for the host's answer.
    fn send(
        &mut self,
        session: &mut GameSession,
        data: &GameData,
        command: Command,
    ) -> Result<Vec<GameEvent>, String> {
        if self.lost {
            return Err("the connection to the host is lost".into());
        }
        let message = self
            .client
            .submit(session, data, command)
            .map_err(|e| e.to_string())?;
        let want = self.client.next_sequence();
        self.conn.queue(&message);
        let deadline = Instant::now() + ANSWER_TIMEOUT;
        let mut polled = Polled::default();
        loop {
            if self.conn.pump().is_err() {
                self.lose(&mut polled);
            }
            while let Some(m) = self.next(&mut polled) {
                if let ServerMessage::CommandRejected { error } = m {
                    return Err(error.to_string());
                }
                self.apply(session, data, m, &mut polled);
                if self.client.next_sequence() > want {
                    return Ok(polled.events);
                }
            }
            if self.lost {
                return Err("the connection to the host is lost".into());
            }
            if Instant::now() > deadline {
                return Err("the host did not answer".into());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn next(&mut self, polled: &mut Polled) -> Option<ServerMessage> {
        match self.conn.next() {
            Ok(m) => m,
            Err(e) => {
                polled.log.push(e);
                self.lose(polled);
                None
            }
        }
    }

    fn apply(
        &mut self,
        session: &mut GameSession,
        data: &GameData,
        message: ServerMessage,
        polled: &mut Polled,
    ) {
        match self.client.handle(session, data, message) {
            Ok(got) => {
                if let Some(reply) = got.reply {
                    self.conn.queue(&reply);
                    let _ = self.conn.pump();
                }
                polled.events.extend(got.events);
                polled.resynced |= got.resynced;
                if got.names.is_some() {
                    polled.names = got.names;
                }
            }
            Err(e) => {
                polled.log.push(e.to_string());
                self.lose(polled);
            }
        }
    }

    fn lose(&mut self, polled: &mut Polled) {
        if !self.lost {
            self.lost = true;
            polled.log.push("Lost the connection to the host".into());
        }
    }
}
