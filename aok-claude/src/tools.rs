//! The tools Claude plays with: their MCP definitions (`specs`) and what each does to a match
//! (`call`). `wait_for_turn` is the `Link`'s, since it waits on the game; the rest run here.

use crate::catalog;
use crate::orders;
use crate::seat::{Seat, player_name};
use crate::text::Rect;
use aok_engine::command::Command;
use aok_engine::data::GameData;
use aok_engine::events::GameEvent;
use aok_engine::replay::GameSession;
use serde_json::{Value, json};

/// What a tool call produced.
#[derive(Debug, Default)]
pub struct Outcome {
    pub text: String,
    pub is_error: bool,
    /// For the game to animate.
    pub events: Vec<GameEvent>,
    /// Words for the opponents, shown in the game.
    pub said: Option<String>,
}

impl Outcome {
    pub fn ok(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            ..Self::default()
        }
    }
}

const ORDERS_HELP: &str = "\
Orders, run in turn. Units are \"u12\", buildings \"b3\", tiles [x, y]. A unit order that needs \
the unit elsewhere first moves it there itself (the best tile for an attack, else the nearest); \
add \"from\": [x, y] to choose the tile. Forms:
{\"unit\": \"u12\", \"move\": [x, y]}  — move (must be reachable this turn)
{\"unit\": \"u12\", \"toward\": [x, y]}  — as far as it can get toward a far tile this turn
{\"unit\": \"u12\", \"attack\": \"u40\" | \"b7\" | [x, y]}
{\"unit\": \"u12\", \"convert\": \"u40\"} / {\"heal\": \"u9\"} / {\"merge\": \"u9\"}  — Monks; merge: two damaged units of one kind
{\"unit\": \"u12\", \"relic\": \"take\" | \"donate\"}  — Monk takes the relic on its tile / puts it in the Church it stands on
{\"unit\": \"u3\", \"build\": \"MILL\", \"at\": [x, y]}  — Villager; walks onto the site first if it can this turn
{\"unit\": \"u3\", \"finish\": true} / {\"repair\": true} / {\"demolish\": true}  — on the building it stands on
{\"unit\": \"u5\", \"power\": 0}  — hero power by index (see inspect)
{\"unit\": \"u12\", \"wait\": true}  — keep its move and end its turn
{\"undo\": true}  — take back the move just made, before any other order
{\"building\": \"b1\", \"train\": \"VILLAGER\"} / {\"building\": \"b1\", \"research\": \"WHEELBARROW\"}
{\"building\": \"b4\", \"fire\": \"u40\"} / {\"building\": \"b1\", \"walls\": true}  — optional rules
{\"age_up\": true} / {\"cancel_research\": true} / {\"trade\": \"food\" | \"gold\", \"times\": 3}  — trade receives 100 of it, times over (default 1)
A unit's move and action are one order, as in the game: once another order is given (or the \
batch ends), a unit that moved without acting is done for the turn. To move and act, give one \
order (an act moves first if it must, or name the tile with \"from\"). The batch stops at the \
first order that fails or at a surprise (an ambush, a loss, or new enemies in sight within 10 \
tiles of a unit with orders still to run); the rest is reported as not done.";

/// The MCP tool definitions.
pub fn specs() -> Value {
    json!([
        {
            "name": "wait_for_turn",
            "description": "Wait until it is your turn in the running match, then return your turn briefing. If it is already your turn it returns at once. If the wait runs long it returns a short 'still waiting' note: call it again (no need to comment). It also reports when the match is over.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}
        },
        {
            "name": "briefing",
            "description": "The state of play now, without waiting: round, treasury, your units with what each can do this turn (attacks with exact battle previews), your buildings and what they can train, research you can start, enemies in sight and what they could reach next turn, remembered enemies, free wheat and gold. Use it after a batch of orders to re-plan.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}
        },
        {
            "name": "map",
            "description": "ASCII map with x/y rulers and a legend, as you know it (unexplored tiles are '?'; enemies only where in sight). Default: everything you have explored. Give x0,y0,x1,y1 (inclusive) for a region.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "x0": {"type": "integer", "minimum": 0},
                    "y0": {"type": "integer", "minimum": 0},
                    "x1": {"type": "integer", "minimum": 0},
                    "y1": {"type": "integer", "minimum": 0}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "inspect",
            "description": "Everything about one thing. Your unit: stats, every tile it can move to, every attack/conversion/heal/merge/relic it can make this turn (best tile and exact outcome for each), where a Villager can build each building this turn, the best Town Center sites, hero powers. Your building: what it trains and researches, with costs and why not. An enemy: its stats. A tile: terrain and contents.",
            "inputSchema": {
                "type": "object",
                "properties": {"id": {"type": "string", "description": "u12, b3, or a tile such as 5,7"}},
                "required": ["id"],
                "additionalProperties": false
            }
        },
        {
            "name": "act",
            "description": ORDERS_HELP,
            "inputSchema": {
                "type": "object",
                "properties": {
                    "orders": {"type": "array", "items": {"type": "object"}, "minItems": 1, "description": "Orders, carried out in this order."}
                },
                "required": ["orders"],
                "additionalProperties": false
            }
        },
        {
            "name": "end_turn",
            "description": "End your turn. Units you did not order simply stay. `notes` (private, a few lines) come back in your next briefing: your plan, what to watch for. `say` (optional, one short line) is shown to your opponents in the game.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "notes": {"type": "string"},
                    "say": {"type": "string"}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "catalog",
            "description": "Reference: 'rules' (a digest of the game's rules: read it in your first turn), 'units', 'buildings', 'techs', 'terrain', 'civs', or a unit, building or tech name for its details. Costs are for your civilization.",
            "inputSchema": {
                "type": "object",
                "properties": {"topic": {"type": "string"}},
                "required": ["topic"],
                "additionalProperties": false
            }
        }
    ])
}

/// Runs a tool other than `wait_for_turn` for `seat`.
pub fn call(
    seat: &mut Seat,
    session: &mut GameSession,
    data: &GameData,
    tool: &str,
    args: &Value,
) -> Outcome {
    let log_len = session.log.entries.len();
    seat.observe(&session.state, data, log_len);
    let p = seat.player;
    let my_turn = session.state.active_player == p && session.state.outcome.is_none();
    let not_yours = || {
        Outcome::error(format!(
            "It is not your turn ({} is playing). Call wait_for_turn.",
            player_name(&session.state, session.state.active_player)
        ))
    };
    match tool {
        "briefing" => Outcome::ok(seat.briefing(&session.state, data)),
        "map" => {
            let n = |k: &str| {
                args.get(k)
                    .and_then(Value::as_u64)
                    .map(|v| v.min(u64::from(u16::MAX)) as u16)
            };
            let r = match (n("x0"), n("y0"), n("x1"), n("y1")) {
                (None, None, None, None) => None,
                (x0, y0, x1, y1) => Some(Rect {
                    x0: x0.unwrap_or(0),
                    y0: y0.unwrap_or(0),
                    x1: x1.unwrap_or(u16::MAX),
                    y1: y1.unwrap_or(u16::MAX),
                }),
            };
            match seat.map(&session.state, data, r) {
                Ok(t) => Outcome::ok(t),
                Err(e) => Outcome::error(e),
            }
        }
        "inspect" => {
            let id = match args.get("id") {
                Some(Value::String(s)) => s.clone(),
                Some(v @ Value::Array(_)) => orders::tile_of(v)
                    .map(|t| format!("{},{}", t.x, t.y))
                    .unwrap_or_default(),
                Some(v) => v.to_string(),
                None => String::new(),
            };
            match seat.inspect(&session.state, data, &id) {
                Ok(t) => Outcome::ok(t),
                Err(e) => Outcome::error(e),
            }
        }
        "catalog" => {
            let topic = args.get("topic").and_then(Value::as_str).unwrap_or("rules");
            match catalog::lookup(&session.state, data, p, topic) {
                Ok(t) => Outcome::ok(t),
                Err(e) => Outcome::error(e),
            }
        }
        "act" => {
            if !my_turn {
                return not_yours();
            }
            let list = match args.get("orders") {
                Some(Value::Array(a)) => a.clone(),
                Some(v @ Value::Object(_)) => vec![v.clone()],
                _ => return Outcome::error("act takes {\"orders\": [ … ]}"),
            };
            let r = orders::run(seat, session, data, &list);
            Outcome {
                text: r.text,
                events: r.events,
                ..Outcome::default()
            }
        }
        "end_turn" => {
            if !my_turn {
                return not_yours();
            }
            let notes = args.get("notes").and_then(Value::as_str).map(str::to_owned);
            let say = args
                .get("say")
                .and_then(Value::as_str)
                .map(|s| s.chars().take(200).collect::<String>())
                .filter(|s| !s.trim().is_empty());
            seat.end_turn(&session.state, notes);
            match session.submit(data, Command::EndTurn) {
                Ok(events) => {
                    let s = &session.state;
                    let next = match &s.outcome {
                        Some(o) => format!("The match is over: {} won.", player_name(s, o.winner)),
                        None => format!(
                            "Round {}: {} plays next. Call wait_for_turn.",
                            s.round_number,
                            player_name(s, s.active_player)
                        ),
                    };
                    Outcome {
                        text: format!("Turn ended. {next}"),
                        events,
                        said: say,
                        ..Outcome::default()
                    }
                }
                Err(e) => Outcome::error(format!("could not end the turn: {e}")),
            }
        }
        other => Outcome::error(format!("unknown tool {other}")),
    }
}
