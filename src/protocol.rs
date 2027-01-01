//! The agent protocol: line-delimited JSON on stdin/stdout.
//!
//! An LLM agent, a script and a human all drive the same environment through this. One
//! JSON object per line in, one per line out; no framing, no sockets, no dependencies.
//!
//! ```text
//! {"cmd":"reset","seed":7,"scenario":"duel"}             → {"type":"reset","observations":[…]}
//! {"cmd":"step","actions":[null,{"Roll":{"delta_deg":10}}]} → {"type":"step","rewards":[…],"terminated":false,…}
//! {"cmd":"act","agent":0,"text":"fire the phasor"}        → reflex match + step
//! {"cmd":"render","agent":0,"width":64,"height":24}      → ASCII view
//! {"cmd":"quit"}
//! ```
//!
//! Actions arrive as the [`crate::commands`] text grammar inside a string (`"roll +10"`)
//! or as `null`; that keeps the protocol trivial to produce from any language model.

use crate::commands::{self, Action};
use crate::env::{EnvConfig, Environment, Scenario};
use crate::observe::{json_string, Observation};
use crate::reflex::{MatchType, ReflexStore};

/// A parsed JSON value (the subset we need).
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    /// `null`.
    Null,
    /// A boolean.
    Bool(bool),
    /// A number.
    Num(f64),
    /// A string.
    Str(String),
    /// An array.
    Arr(Vec<Json>),
    /// An object.
    Obj(Vec<(String, Json)>),
}

impl Json {
    /// `obj.key`.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    /// As a string.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    /// As a number.
    pub fn as_num(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }
    /// As an array.
    pub fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }
}

/// Parse JSON text. Returns an error with a byte offset on malformed input.
pub fn parse_json(text: &str) -> Result<Json, String> {
    let b: Vec<char> = text.chars().collect();
    let mut i = 0;
    let v = parse_value(&b, &mut i)?;
    skip_ws(&b, &mut i);
    if i != b.len() {
        return Err(format!("trailing characters at {i}"));
    }
    Ok(v)
}

fn skip_ws(b: &[char], i: &mut usize) {
    while *i < b.len() && b[*i].is_whitespace() {
        *i += 1;
    }
}

fn parse_value(b: &[char], i: &mut usize) -> Result<Json, String> {
    skip_ws(b, i);
    match b.get(*i) {
        Some('n') => lit(b, i, "null", Json::Null),
        Some('t') => lit(b, i, "true", Json::Bool(true)),
        Some('f') => lit(b, i, "false", Json::Bool(false)),
        Some('"') => parse_string(b, i).map(Json::Str),
        Some('[') => {
            *i += 1;
            let mut out = Vec::new();
            skip_ws(b, i);
            if b.get(*i) == Some(&']') {
                *i += 1;
                return Ok(Json::Arr(out));
            }
            loop {
                out.push(parse_value(b, i)?);
                skip_ws(b, i);
                match b.get(*i) {
                    Some(',') => *i += 1,
                    Some(']') => {
                        *i += 1;
                        return Ok(Json::Arr(out));
                    }
                    _ => return Err(format!("expected ',' or ']' at {i}")),
                }
            }
        }
        Some('{') => {
            *i += 1;
            let mut out = Vec::new();
            skip_ws(b, i);
            if b.get(*i) == Some(&'}') {
                *i += 1;
                return Ok(Json::Obj(out));
            }
            loop {
                skip_ws(b, i);
                let k = parse_string(b, i)?;
                skip_ws(b, i);
                if b.get(*i) != Some(&':') {
                    return Err(format!("expected ':' at {i}"));
                }
                *i += 1;
                let v = parse_value(b, i)?;
                out.push((k, v));
                skip_ws(b, i);
                match b.get(*i) {
                    Some(',') => *i += 1,
                    Some('}') => {
                        *i += 1;
                        return Ok(Json::Obj(out));
                    }
                    _ => return Err(format!("expected ',' or '}}' at {i}")),
                }
            }
        }
        Some(c) if c.is_ascii_digit() || *c == '-' => {
            let start = *i;
            if b[*i] == '-' {
                *i += 1;
            }
            while *i < b.len() && (b[*i].is_ascii_digit() || "+.eE".contains(b[*i])) {
                *i += 1;
            }
            let s: String = b[start..*i].iter().collect();
            s.parse::<f64>()
                .map(Json::Num)
                .map_err(|e| format!("bad number {s:?}: {e}"))
        }
        _ => Err(format!("unexpected character at {i}")),
    }
}

fn lit(b: &[char], i: &mut usize, word: &str, value: Json) -> Result<Json, String> {
    let w: Vec<char> = word.chars().collect();
    if b.len() >= *i + w.len() && b[*i..*i + w.len()] == w[..] {
        *i += w.len();
        Ok(value)
    } else {
        Err(format!("expected {word} at {i}"))
    }
}

fn parse_string(b: &[char], i: &mut usize) -> Result<String, String> {
    if b.get(*i) != Some(&'"') {
        return Err(format!("expected string at {i}"));
    }
    *i += 1;
    let mut s = String::new();
    while let Some(&c) = b.get(*i) {
        *i += 1;
        match c {
            '"' => return Ok(s),
            '\\' => {
                let e = *b.get(*i).ok_or("unterminated escape")?;
                *i += 1;
                s.push(match e {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    '"' => '"',
                    '\\' => '\\',
                    '/' => '/',
                    'u' => {
                        let hex: String = b.get(*i..*i + 4).ok_or("bad \\u")?.iter().collect();
                        *i += 4;
                        char::from_u32(u32::from_str_radix(&hex, 16).map_err(|e| e.to_string())?)
                            .unwrap_or('?')
                    }
                    other => other,
                });
            }
            c => s.push(c),
        }
    }
    Err("unterminated string".into())
}

/// Turn an observation into a JSON object string.
pub fn observation_json(o: &Observation) -> String {
    o.to_json()
}

/// The stateful server behind the protocol. Each input line produces zero or more
/// output lines.
#[derive(Debug, Clone)]
pub struct Server {
    env: Environment,
    reflex: ReflexStore,
}

impl Default for Server {
    fn default() -> Self {
        Self::new(EnvConfig::default())
    }
}

impl Server {
    /// A server with a configuration.
    pub fn new(config: EnvConfig) -> Self {
        Self {
            env: Environment::new(config),
            reflex: ReflexStore::with_spasim_commands(),
        }
    }
    /// The environment.
    pub fn environment(&self) -> &Environment {
        &self.env
    }
    /// Mutable environment.
    pub fn environment_mut(&mut self) -> &mut Environment {
        &mut self.env
    }
    /// The reflex store.
    pub fn reflexes(&self) -> &ReflexStore {
        &self.reflex
    }

    fn obs_json(&self) -> String {
        let obs: Vec<String> = self.env.observe().iter().map(|o| o.to_json()).collect();
        format!("[{}]", obs.join(","))
    }

    fn step_json(&mut self, actions: Vec<Option<Action>>) -> String {
        let step = self.env.step(&actions);
        let rewards: Vec<String> = step.rewards.iter().map(|r| format!("{r:.4}")).collect();
        let info: Vec<String> = step.info.iter().map(|s| json_string(s)).collect();
        format!(
            "{{\"type\":\"step\",\"tick\":{},\"rewards\":[{}],\"terminated\":{},\"truncated\":{},\"info\":[{}],\"observations\":{}}}",
            self.env.tick(),
            rewards.join(","),
            step.terminated,
            step.truncated,
            info.join(","),
            self.obs_json()
        )
    }

    fn act(&mut self, agent: usize, text: &str) -> String {
        let outcome = self.reflex.match_input(text);
        let action: Option<Action> = match outcome.match_type {
            MatchType::Exact => outcome.action.clone(),
            MatchType::Similar => None,
            MatchType::Novel => commands::parse_action(text).ok(),
        };
        let n = self.env.agents.len();
        let mut actions: Vec<Option<Action>> = vec![None; n];
        if agent < n {
            actions[agent] = action.clone();
        }
        let mut out =
            format!(
            "{{\"type\":\"act\",\"match\":\"{}\",\"similarity\":{:.3},\"held\":{},\"action\":{}",
            outcome.match_type,
            outcome.similarity,
            outcome.held.as_deref().map(json_string).unwrap_or_else(|| "null".into()),
            action.as_ref().map(|_| "true").unwrap_or("false")
        );
        out.push_str(",\"step\":");
        out.push_str(&self.step_json(actions));
        out.push('}');
        out
    }

    /// Handle one request line.
    pub fn handle(&mut self, line: &str) -> Option<String> {
        let req = match parse_json(line) {
            Ok(v) => v,
            Err(e) => {
                return Some(format!(
                    "{{\"type\":\"error\",\"error\":{}}}",
                    json_string(&e)
                ))
            }
        };
        let cmd = req.get("cmd").and_then(Json::as_str).unwrap_or("");
        match cmd {
            "quit" => None,
            "reset" => {
                let seed = req.get("seed").and_then(Json::as_num).map(|s| s as u64);
                if let Some(s) = req
                    .get("scenario")
                    .and_then(Json::as_str)
                    .and_then(Scenario::parse)
                {
                    self.env = Environment::new(EnvConfig {
                        scenario: s,
                        ..self.env.config().clone()
                    });
                }
                self.env.reset(seed);
                Some(format!(
                    "{{\"type\":\"reset\",\"agents\":[{}],\"observations\":{}}}",
                    self.env
                        .agents
                        .iter()
                        .map(|a| a.to_string())
                        .collect::<Vec<_>>()
                        .join(","),
                    self.obs_json()
                ))
            }
            "step" => {
                let actions: Vec<Option<Action>> = match req.get("actions").and_then(Json::as_arr) {
                    Some(arr) => arr
                        .iter()
                        .map(|j| match j.as_str() {
                            Some(s) => commands::parse_action(s).ok(),
                            None => None,
                        })
                        .collect(),
                    None => Vec::new(),
                };
                Some(self.step_json(actions))
            }
            "act" => {
                let agent = req.get("agent").and_then(Json::as_num).unwrap_or(0.0) as usize;
                let text = req.get("text").and_then(Json::as_str).unwrap_or("");
                Some(self.act(agent, text))
            }
            "teach" => {
                let intent = req.get("intent").and_then(Json::as_str).unwrap_or("");
                let action = req
                    .get("action")
                    .and_then(Json::as_str)
                    .and_then(|s| commands::parse_action(s).ok());
                match action {
                    Some(a) if !intent.is_empty() => {
                        self.reflex.teach(intent, a);
                        Some(format!("{{\"type\":\"taught\",\"intent\":{}}}", json_string(intent)))
                    }
                    _ => Some("{\"type\":\"error\",\"error\":\"teach needs a known intent and a parseable action\"}".into()),
                }
            }
            "match" => {
                let text = req.get("text").and_then(Json::as_str).unwrap_or("");
                let o = self.reflex.match_input(text);
                Some(format!(
                    "{{\"type\":\"match\",\"match\":\"{}\",\"similarity\":{:.3},\"held\":{}}}",
                    o.match_type,
                    o.similarity,
                    o.held
                        .as_deref()
                        .map(json_string)
                        .unwrap_or_else(|| "null".into())
                ))
            }
            "render" => {
                let agent = req.get("agent").and_then(Json::as_num).unwrap_or(0.0) as usize;
                let w = req.get("width").and_then(Json::as_num).unwrap_or(64.0) as usize;
                let h = req.get("height").and_then(Json::as_num).unwrap_or(24.0) as usize;
                let slot = self.env.agents.get(agent).copied().unwrap_or(0);
                let view = crate::render::render(
                    self.env.universe(),
                    slot,
                    w.clamp(8, 256),
                    h.clamp(4, 128),
                )
                .to_text();
                Some(format!(
                    "{{\"type\":\"render\",\"view\":{}}}",
                    json_string(&view)
                ))
            }
            "console" => {
                let agent = req.get("agent").and_then(Json::as_num).unwrap_or(0.0) as usize;
                let slot = self.env.agents.get(agent).copied().unwrap_or(0);
                Some(format!(
                    "{{\"type\":\"console\",\"text\":{}}}",
                    json_string(&crate::render::console(self.env.universe(), slot, true))
                ))
            }
            "layout" => Some(format!(
                "{{\"type\":\"layout\",\"text\":{}}}",
                json_string(&crate::words::layout())
            )),
            "features" => {
                let f: Vec<String> = self
                    .env
                    .observe()
                    .iter()
                    .map(|o| {
                        format!(
                            "[{}]",
                            o.features()
                                .iter()
                                .map(|x| format!("{x:.4}"))
                                .collect::<Vec<_>>()
                                .join(",")
                        )
                    })
                    .collect();
                Some(format!(
                    "{{\"type\":\"features\",\"dim\":{},\"vectors\":[{}]}}",
                    crate::observe::OBS_DIM,
                    f.join(",")
                ))
            }
            other => Some(format!(
                "{{\"type\":\"error\",\"error\":{}}}",
                json_string(&format!("unknown cmd {other:?}"))
            )),
        }
    }
}

/// Run the protocol over any line-producing reader and line-consuming writer.
pub fn serve<I: Iterator<Item = String>>(mut out: impl FnMut(String), input: I) {
    let mut server = Server::new(EnvConfig::default());
    for line in input {
        let line = line.trim().to_string();
        if line.is_empty() {
            continue;
        }
        match server.handle(&line) {
            Some(resp) => out(resp),
            None => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_parser_round_trip() {
        let v = parse_json(r#"{"a":[1,-2.5,true,null,"x\"y"],"b":{"c":[]}}"#).unwrap();
        assert_eq!(v.get("a").unwrap().as_arr().unwrap().len(), 5);
        assert_eq!(
            v.get("b")
                .unwrap()
                .get("c")
                .unwrap()
                .as_arr()
                .unwrap()
                .len(),
            0
        );
        assert!(parse_json("{\"a\":}").is_err());
        assert!(parse_json("[1,]").is_err());
        assert!(parse_json("nul").is_err());
    }

    #[test]
    fn protocol_session() {
        let mut log = Vec::new();
        let lines = vec![
            r#"{"cmd":"reset","seed":1,"scenario":"duel"}"#.to_string(),
            r#"{"cmd":"step","actions":["accelerate",null]}"#.to_string(),
            r#"{"cmd":"act","agent":0,"text":"do not fire the phasor"}"#.to_string(),
            r#"{"cmd":"act","agent":0,"text":"fire the phasor"}"#.to_string(),
            r#"{"cmd":"render","agent":0,"width":16,"height":8}"#.to_string(),
            r#"{"cmd":"features"}"#.to_string(),
            r#"{"cmd":"layout"}"#.to_string(),
            r#"{"cmd":"bogus"}"#.to_string(),
            "not json".to_string(),
            r#"{"cmd":"quit"}"#.to_string(),
            r#"{"cmd":"features"}"#.to_string(),
        ];
        serve(|s| log.push(s), lines.into_iter());
        assert_eq!(
            log.len(),
            9,
            "quit ends the session; the line after it is never answered"
        );
        assert!(log[0].starts_with("{\"type\":\"reset\""));
        assert!(log[1].contains("\"terminated\":false"));
        assert!(
            log[2].contains("\"match\":\"similar\"") && log[2].contains("[NOT RUN]"),
            "{}",
            log[2]
        );
        assert!(log[3].contains("\"match\":\"exact\""), "{}", log[3]);
        assert!(log[4].contains("\"type\":\"render\""));
        assert!(log[5].contains("\"dim\":"));
        assert!(log[6].contains("common block"));
        assert!(log[7].contains("unknown cmd"));
        assert!(log[8].contains("\"type\":\"error\""));
    }

    #[test]
    fn universe_is_reachable_for_tests() {
        let s = Server::default();
        assert!(s.environment().universe().living_teams().len() <= 4);
    }
}
