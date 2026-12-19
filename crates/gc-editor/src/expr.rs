//! Expressions as text: `gold - price * 2`, `answer == 0 and not met_old_man`. Projects store
//! them as trees (schemas/common.schema.json, `expr`) that refer to variables by id, so the
//! editor parses what is typed against a scope of names, and prints trees back with the
//! current names: a rename changes the text everywhere and the files not at all.

use serde_json::{Value, json};

use crate::model::{self, project_json};
use crate::project::Project;

/// Where a script lives, which decides the names it can use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub scene: Option<String>,
    /// The actor whose script this is ($self).
    pub actor: Option<String>,
    /// The custom script (scripts/*.json) this is, by id.
    pub custom: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VarKind {
    Global,
    Flag,
    Scene,
    Actor,
    Param,
}

#[derive(Clone, Debug)]
pub struct Var {
    pub id: String,
    pub name: String,
    pub kind: VarKind,
}

/// The names a script can use.
#[derive(Default)]
pub struct Scope {
    /// In the order a name is looked up: parameters, actor, scene, then global variables.
    pub vars: Vec<Var>,
    /// Constants: id, name, value.
    pub consts: Vec<(String, String, i64)>,
    /// Actors by expression name: (name, actorRef, display name).
    pub actors: Vec<(String, String, String)>,
    /// Scenes by expression name (`Big room` is `big_room`): (id, name), to compare with
    /// `engine.scene`.
    pub scenes: Vec<(String, String)>,
    /// The game's objects by expression name (`Old key` is `old_key`): (name, id), for
    /// `key.carried`, `key.in(garden)` and the rest.
    pub objects: Vec<(String, String)>,
    /// The kinds of collectable: (expression name, id, name as text shows it), for
    /// `gem.taken` and `{$Gem}`.
    pub kinds: Vec<(String, String, String)>,
}

/// Words that can't be variable names.
pub const KEYWORDS: [&str; 13] =
    ["and", "or", "not", "min", "max", "abs", "rnd", "true", "false", "self", "player", "engine", "this"];
const PROPS: [&str; 4] = ["x", "y", "direction", "visible"];
const ENGINE: [&str; 11] = ["scene", "room", "tick", "touch_col", "touch_row", "touch_held", "tap", "choice", "saved", "level", "carried"];
/// What an object can be asked: where it is, and whether it was picked in the inventory.
const OBJECT_PROPS: [&str; 6] = ["carried", "here", "gone", "used", "near", "in"];
/// What a kind of collectable can be asked: how many.
const KIND_PROPS: [&str; 4] = ["taken", "total", "left", "here"];
/// `key.near` without a distance: within this many pixels of the player.
pub const NEAR: i64 = 16;

/// An actor's name as expressions write it: `Old man` is `old_man`.
pub fn ident(name: &str) -> String {
    let mut s = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('_') {
            s.push('_');
        }
    }
    let s = s.trim_matches('_').to_owned();
    if s.is_empty() || s.starts_with(|c: char| c.is_ascii_digit()) { format!("_{s}") } else { s }
}

fn locals(v: &Value, kind: VarKind, out: &mut Vec<Var>) {
    for (id, x) in v.as_object().into_iter().flatten() {
        out.push(Var { id: id.clone(), name: x["name"].as_str().unwrap_or(id).to_owned(), kind });
    }
}

impl Scope {
    pub fn new(p: &Project, at: &Place) -> Scope {
        let mut s = Scope::default();
        if let Some(c) = &at.custom
            && let Some(f) = model::custom_scripts(p).into_iter().find(|f| f.id() == c)
        {
            for x in f.value["params"].as_array().into_iter().flatten() {
                let id = x["id"].as_str().unwrap_or("").to_owned();
                s.vars.push(Var { name: x["name"].as_str().unwrap_or(&id).to_owned(), id, kind: VarKind::Param });
            }
        }
        let scene = at.scene.as_deref().and_then(|id| model::scene_by_id(p, id));
        if let (Some(sc), Some(a)) = (&scene, &at.actor) {
            locals(&sc.scene["actors"][a]["variables"], VarKind::Actor, &mut s.vars);
        }
        if let Some(sc) = &scene {
            locals(&sc.scene["variables"], VarKind::Scene, &mut s.vars);
        }
        let pj = project_json(p);
        for (id, x) in pj["variables"].as_object().into_iter().flatten() {
            let kind = if x["kind"] == "flag" { VarKind::Flag } else { VarKind::Global };
            s.vars.push(Var { id: id.clone(), name: x["name"].as_str().unwrap_or(id).to_owned(), kind });
        }
        for (id, x) in pj["constants"].as_object().into_iter().flatten() {
            s.consts.push((id.clone(), x["name"].as_str().unwrap_or(id).to_owned(), x["value"].as_i64().unwrap_or(0)));
        }
        for sc in model::scenes(p) {
            let name = sc.scene["name"].as_str().unwrap_or(sc.id()).to_owned();
            s.scenes.push((sc.id().to_owned(), ident(&name)));
        }
        for (id, o) in pj["objects"].as_object().into_iter().flatten() {
            s.objects.push((ident(o["name"].as_str().unwrap_or(id)), id.clone()));
        }
        for (id, k) in pj["collectables"].as_object().into_iter().flatten() {
            let name = k["name"].as_str().unwrap_or(id);
            s.kinds.push((ident(name), id.clone(), name.to_owned()));
        }
        if at.actor.is_some() {
            s.actors.push(("self".into(), "$self".into(), "this actor".into()));
        }
        s.actors.push(("player".into(), "$player".into(), "the player".into()));
        if let Some(sc) = &scene {
            for (id, a) in sc.scene["actors"].as_object().into_iter().flatten() {
                let name = a["name"].as_str().unwrap_or(id);
                s.actors.push((ident(name), id.clone(), name.to_owned()));
            }
        }
        s
    }

    pub fn var(&self, id: &str) -> Option<&Var> {
        self.vars.iter().find(|v| v.id == id)
    }

    /// Variables a value can be stored in (not flags).
    pub fn numbers(&self) -> impl Iterator<Item = &Var> {
        self.vars.iter().filter(|v| v.kind != VarKind::Flag)
    }

    pub fn flags(&self) -> impl Iterator<Item = &Var> {
        self.vars.iter().filter(|v| v.kind == VarKind::Flag)
    }

    /// How an actorRef reads: "this actor", "the player", or the actor's name.
    pub fn actor_label(&self, r: &str) -> String {
        self.actors.iter().find(|a| a.1 == r).map_or_else(|| format!("? {r}"), |a| a.2.clone())
    }

    fn actor_ident(&self, r: &str) -> String {
        match r {
            "$self" => "self".into(),
            "$player" => "player".into(),
            _ => self.actors.iter().find(|a| a.1 == r).map_or_else(|| format!("?{r}"), |a| a.0.clone()),
        }
    }
}

// ------------------------------------------------------------------ text

/// Rewrites each `{$x}` in text with `f(x)`, leaving the rest as it is.
fn each_ref(text: &str, f: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("{$") {
        out.push_str(&rest[..i + 2]);
        rest = &rest[i + 2..];
        if let Some(j) = rest.find('}')
            && let Some(x) = f(&rest[..j])
        {
            out.push_str(&x);
            rest = &rest[j..];
        }
    }
    out.push_str(rest);
    out
}

/// Text as the editor shows it: `{$v_1}` reads `{$talks}`, when that name finds that
/// variable again (a closer variable with the same name keeps the id).
pub fn text_names(text: &str, scope: &Scope) -> String {
    each_ref(text, |id| {
        // A kind of collectable's count: `{$k_1.total}` reads `{$Gem.total}`.
        let (kid, prop) = id.split_once('.').map_or((id, None), |(a, b)| (a, Some(b)));
        if let Some(k) = scope.kinds.iter().find(|k| k.1 == kid)
            && scope.vars.iter().all(|v| v.name != k.2)
        {
            return Some(prop.map_or(k.2.clone(), |p| format!("{}.{p}", k.2)));
        }
        let v = scope.var(id)?;
        let back = scope.vars.iter().find(|w| w.name == v.name)?;
        (back.id == id && !v.name.starts_with("engine.")).then(|| v.name.clone())
    })
}

/// Text as it is stored: `{$talks}` becomes `{$v_1}`, looked up as expressions look names
/// up, then without regard to case. Ids and engine values stay as they are.
pub fn text_ids(text: &str, scope: &Scope) -> String {
    each_ref(text, |n| {
        let n = n.trim();
        if n.starts_with("engine.") || scope.var(n).is_some() {
            return None;
        }
        let (kn, prop) = n.split_once('.').map_or((n, None), |(a, b)| (a, Some(b)));
        if scope.vars.iter().all(|v| v.name != n)
            && let Some(k) = scope.kinds.iter().find(|k| k.2 == kn || k.1 == kn).or_else(|| scope.kinds.iter().find(|k| k.2.eq_ignore_ascii_case(kn)))
        {
            return Some(prop.map_or(k.1.clone(), |p| format!("{}.{p}", k.1)));
        }
        let v = scope.vars.iter().find(|v| v.name == n).or_else(|| scope.vars.iter().find(|v| v.name.eq_ignore_ascii_case(n)))?;
        Some(v.id.clone())
    })
}

// ------------------------------------------------------------------ parsing

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(i64),
    Name(String),
    Op(&'static str),
}

fn lex(s: &str) -> Result<Vec<Tok>, String> {
    const OPS: [&str; 19] =
        ["==", "!=", "<=", ">=", "&&", "||", "+", "-", "*", "/", "%", "<", ">", "(", ")", ",", ".", "!", "="];
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() {
            let start = i;
            let hex = b[i..].starts_with(b"0x") || b[i..].starts_with(b"0X");
            if hex {
                i += 2;
            }
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let t = &s[start..i];
            let v = if hex { i64::from_str_radix(&t[2..], 16) } else { t.parse() };
            out.push(Tok::Num(v.map_err(|_| format!("\"{t}\" is not a number"))?));
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Tok::Name(s[start..i].to_owned()));
        } else {
            let Some(op) = OPS.iter().find(|o| s[i..].starts_with(**o)) else {
                return Err(format!("\"{}\" can't be used here", s[i..].chars().next().unwrap()));
            };
            if *op == "=" {
                return Err("use == to compare".into());
            }
            out.push(Tok::Op(match *op {
                "&&" => "and",
                "||" => "or",
                "!" => "not",
                o => o,
            }));
            i += op.len();
        }
    }
    Ok(out)
}

struct Parser<'a> {
    toks: Vec<Tok>,
    at: usize,
    scope: &'a Scope,
}

fn op(o: &str, args: Vec<Value>) -> Value {
    json!({ "op": o, "args": args })
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }

    fn is(&self, word: &str) -> bool {
        match self.peek() {
            Some(Tok::Op(o)) => *o == word,
            Some(Tok::Name(n)) => n == word && matches!(word, "and" | "or" | "not"),
            _ => false,
        }
    }

    fn eat(&mut self, word: &str) -> bool {
        let yes = self.is(word);
        if yes {
            self.at += 1;
        }
        yes
    }

    fn expect(&mut self, word: &str) -> Result<(), String> {
        if self.eat(word) { Ok(()) } else { Err(format!("expected \"{word}\"{}", self.here())) }
    }

    fn here(&self) -> String {
        match self.peek() {
            None => " at the end".into(),
            Some(Tok::Num(n)) => format!(" before {n}"),
            Some(Tok::Name(n)) => format!(" before \"{n}\""),
            Some(Tok::Op(o)) => format!(" before \"{o}\""),
        }
    }

    fn or(&mut self) -> Result<Value, String> {
        let mut a = self.and()?;
        while self.eat("or") {
            a = op("or", vec![a, self.and()?]);
        }
        Ok(a)
    }

    fn and(&mut self) -> Result<Value, String> {
        let mut a = self.not()?;
        while self.eat("and") {
            a = op("and", vec![a, self.not()?]);
        }
        Ok(a)
    }

    fn not(&mut self) -> Result<Value, String> {
        if self.eat("not") {
            return Ok(op("not", vec![self.not()?]));
        }
        self.cmp()
    }

    fn cmp(&mut self) -> Result<Value, String> {
        let a = self.add()?;
        for o in ["==", "!=", "<=", ">=", "<", ">"] {
            if self.eat(o) {
                let b = self.add()?;
                if ["==", "!=", "<=", ">=", "<", ">"].iter().any(|o| self.is(o)) {
                    return Err("use and between comparisons: a < b and b < c".into());
                }
                return Ok(op(o, vec![a, b]));
            }
        }
        Ok(a)
    }

    fn add(&mut self) -> Result<Value, String> {
        let mut a = self.mul()?;
        loop {
            let o = if self.eat("+") { "+" } else if self.eat("-") { "-" } else { return Ok(a) };
            a = op(o, vec![a, self.mul()?]);
        }
    }

    fn mul(&mut self) -> Result<Value, String> {
        let mut a = self.unary()?;
        loop {
            let o = if self.eat("*") {
                "*"
            } else if self.eat("/") {
                "/"
            } else if self.eat("%") {
                "%"
            } else {
                return Ok(a);
            };
            a = op(o, vec![a, self.unary()?]);
        }
    }

    fn unary(&mut self) -> Result<Value, String> {
        if self.eat("-") {
            if let Some(Tok::Num(n)) = self.peek().cloned() {
                self.at += 1;
                return number(-n);
            }
            return Ok(op("neg", vec![self.unary()?]));
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<Value, String> {
        let Some(t) = self.peek().cloned() else { return Err("a value is missing at the end".into()) };
        self.at += 1;
        match t {
            Tok::Num(n) => number(n),
            Tok::Op("(") => {
                let v = self.or()?;
                self.expect(")")?;
                Ok(v)
            }
            Tok::Op(o) => Err(format!("a value is missing before \"{o}\"")),
            Tok::Name(n) => self.name(&n),
        }
    }

    fn name(&mut self, n: &str) -> Result<Value, String> {
        match n {
            "true" => return Ok(json!(1)),
            "false" => return Ok(json!(0)),
            "min" | "max" | "abs" | "rnd" => {
                self.expect("(")?;
                let a = self.or()?;
                let two = matches!(n, "min" | "max");
                let args = if two {
                    self.expect(",")?;
                    vec![a, self.or()?]
                } else {
                    vec![a]
                };
                self.expect(")")?;
                return Ok(op(n, args));
            }
            "and" | "or" | "not" => return Err(format!("a value is missing before \"{n}\"")),
            _ => {}
        }
        if self.eat(".") {
            let Some(Tok::Name(prop)) = self.peek().cloned() else { return Err(format!("expected a property after \"{n}.\"")) };
            self.at += 1;
            if n == "engine" {
                return match ENGINE.contains(&prop.as_str()) {
                    true => Ok(json!({ "engine": prop })),
                    false => Err(format!("the engine has no value \"{prop}\" ({})", ENGINE.join(", "))),
                };
            }
            if let Some(o) = self.scope.objects.iter().find(|o| o.0 == n).filter(|_| OBJECT_PROPS.contains(&prop.as_str()) || !self.scope.actors.iter().any(|a| a.0 == n)) {
                return self.object(o.1.clone(), &prop);
            }
            if let Some(k) = self.scope.kinds.iter().find(|k| k.0 == n).filter(|_| KIND_PROPS.contains(&prop.as_str()) || !self.scope.actors.iter().any(|a| a.0 == n)) {
                if !KIND_PROPS.contains(&prop.as_str()) {
                    return Err(format!("collectables have {}, not \"{prop}\"", KIND_PROPS.join(", ")));
                }
                return Ok(json!({ "collectable": k.1, "count": prop }));
            }
            let Some(a) = self.scope.actors.iter().find(|a| a.0 == n) else {
                return Err(format!("no actor or object called \"{n}\" here"));
            };
            if !PROPS.contains(&prop.as_str()) {
                return Err(format!("actors have {}, not \"{prop}\"", PROPS.join(", ")));
            }
            return Ok(json!({ "actor": a.1, "prop": prop }));
        }
        if let Some(v) = self.scope.vars.iter().find(|v| v.name == n) {
            return Ok(json!({ "var": v.id }));
        }
        if let Some(c) = self.scope.consts.iter().find(|c| c.1 == n) {
            return Ok(json!({ "const": c.0 }));
        }
        if let Some(sc) = self.scope.scenes.iter().find(|sc| sc.1 == n) {
            return Ok(json!({ "const": sc.0 }));
        }
        if self.scope.actors.iter().any(|a| a.0 == n) {
            return Err(format!("\"{n}\" is an actor: use {n}.x, {n}.y, {n}.direction or {n}.visible"));
        }
        if self.scope.kinds.iter().any(|k| k.0 == n) {
            return Err(format!("\"{n}\" is a kind of collectable: use {n}.taken, {n}.total, {n}.left or {n}.here"));
        }
        if self.scope.objects.iter().any(|o| o.0 == n) {
            return Err(format!("\"{n}\" is an object: use {n}.carried, {n}.here, {n}.gone, {n}.used, {n}.near or {n}.in(scene)"));
        }
        Err(format!("there's no variable called \"{n}\""))
    }
}

impl Parser<'_> {
    /// After `key.`: where object `id` is, or whether it was picked in the inventory.
    fn object(&mut self, id: String, prop: &str) -> Result<Value, String> {
        Ok(match prop {
            "carried" => json!({ "object": id, "in": "carried" }),
            "here" => json!({ "object": id, "in": "here" }),
            "gone" => json!({ "object": id, "in": "nowhere" }),
            "used" => json!({ "object": id, "used": true }),
            "near" => {
                let mut px = NEAR;
                if self.eat("(") {
                    let Some(Tok::Num(n)) = self.peek().cloned() else { return Err("near takes a number of pixels: near(24)".into()) };
                    self.at += 1;
                    if !(0..=255).contains(&n) {
                        return Err("near is 0 to 255 pixels".into());
                    }
                    px = n;
                    self.expect(")")?;
                }
                json!({ "object": id, "near": px })
            }
            "in" => {
                self.expect("(")?;
                let Some(Tok::Name(s)) = self.peek().cloned() else { return Err("in takes a scene: in(garden)".into()) };
                self.at += 1;
                let Some(sc) = self.scope.scenes.iter().find(|sc| sc.1 == s) else { return Err(format!("no scene called \"{s}\"")) };
                let sc = sc.0.clone();
                self.expect(")")?;
                json!({ "object": id, "in": sc })
            }
            _ => return Err(format!("objects have {}, not \"{prop}\"", OBJECT_PROPS.join(", "))),
        })
    }
}

fn number(n: i64) -> Result<Value, String> {
    if (-32768..=32767).contains(&n) { Ok(json!(n)) } else { Err(format!("{n} is out of range (-32768 to 32767)")) }
}

/// Parse expression text into the tree the project stores.
pub fn parse(text: &str, scope: &Scope) -> Result<Value, String> {
    let toks = lex(text)?;
    if toks.is_empty() {
        return Err("type a number or an expression".into());
    }
    let mut p = Parser { toks, at: 0, scope };
    let v = p.or()?;
    if p.at < p.toks.len() {
        return Err(format!("unexpected{}", p.here().replacen(" before", "", 1)));
    }
    Ok(v)
}

// ------------------------------------------------------------------ printing

fn prec(o: &str) -> u8 {
    match o {
        "or" => 1,
        "and" => 2,
        "not" => 3,
        "==" | "!=" | "<" | "<=" | ">" | ">=" => 4,
        "+" | "-" => 5,
        "*" | "/" | "%" => 6,
        "neg" => 7,
        _ => 8,
    }
}

/// A tree as text, with the scope's names; ids it doesn't know print as `?id`.
pub fn print(v: &Value, scope: &Scope) -> String {
    let mut s = String::new();
    write(v, scope, 0, &mut s);
    s
}

fn write(v: &Value, scope: &Scope, min: u8, out: &mut String) {
    if let Some(n) = v.as_i64() {
        // A negative number on the right of a tighter operator still reads correctly: `a * -2`.
        out.push_str(&n.to_string());
        return;
    }
    if let Some(id) = v["var"].as_str() {
        match scope.var(id) {
            Some(x) => out.push_str(&x.name),
            None => out.push_str(&format!("?{id}")),
        }
        return;
    }
    if let Some(id) = v["const"].as_str() {
        match (scope.consts.iter().find(|c| c.0 == id), scope.scenes.iter().find(|sc| sc.0 == id)) {
            (Some(c), _) => out.push_str(&c.1),
            (None, Some(sc)) => out.push_str(&sc.1),
            _ => out.push_str(&format!("?{id}")),
        }
        return;
    }
    if let Some(e) = v["engine"].as_str() {
        out.push_str(&format!("engine.{e}"));
        return;
    }
    if let Some(a) = v["actor"].as_str() {
        out.push_str(&format!("{}.{}", scope.actor_ident(a), v["prop"].as_str().unwrap_or("?")));
        return;
    }
    if let Some(o) = v["object"].as_str() {
        let name = scope.objects.iter().find(|x| x.1 == o).map_or_else(|| format!("?{o}"), |x| x.0.clone());
        let what = match (v["in"].as_str(), v["near"].as_i64()) {
            (Some("carried"), _) => "carried".to_owned(),
            (Some("here"), _) => "here".to_owned(),
            (Some("nowhere"), _) => "gone".to_owned(),
            (Some(sc), _) => format!("in({})", scope.scenes.iter().find(|x| x.0 == sc).map_or_else(|| format!("?{sc}"), |x| x.1.clone())),
            (None, Some(NEAR)) => "near".to_owned(),
            (None, Some(px)) => format!("near({px})"),
            _ => "used".to_owned(),
        };
        out.push_str(&format!("{name}.{what}"));
        return;
    }
    if let Some(k) = v["collectable"].as_str() {
        let name = scope.kinds.iter().find(|x| x.1 == k).map_or_else(|| format!("?{k}"), |x| x.0.clone());
        out.push_str(&format!("{name}.{}", v["count"].as_str().unwrap_or("taken")));
        return;
    }
    let Some(o) = v["op"].as_str() else {
        out.push('?');
        return;
    };
    let args: Vec<&Value> = v["args"].as_array().map_or(vec![], |a| a.iter().collect());
    let arg = |i: usize| args.get(i).copied().unwrap_or(&Value::Null);
    match o {
        "min" | "max" | "abs" | "rnd" => {
            out.push_str(o);
            out.push('(');
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write(a, scope, 0, out);
            }
            out.push(')');
        }
        _ => {
            let p = prec(o);
            let paren = p < min;
            if paren {
                out.push('(');
            }
            match o {
                "not" => {
                    out.push_str("not ");
                    write(arg(0), scope, p, out);
                }
                "neg" => {
                    out.push('-');
                    // `-(-2)`, not `--2`, and `-(a + b)`.
                    let inner = arg(0);
                    if inner.as_i64().is_some_and(|n| n < 0) {
                        out.push('(');
                        write(inner, scope, 0, out);
                        out.push(')');
                    } else {
                        write(inner, scope, p, out);
                    }
                }
                _ => {
                    // Left-associative; comparisons don't chain.
                    let left = if p == 4 { p + 1 } else { p };
                    write(arg(0), scope, left, out);
                    out.push_str(&format!(" {o} "));
                    write(arg(1), scope, p + 1, out);
                }
            }
            if paren {
                out.push(')');
            }
        }
    }
}

/// Every variable and constant id an expression reads.
pub fn ids(v: &Value, out: &mut Vec<String>) {
    if let Value::Object(o) = v {
        for k in ["var", "const"] {
            if let Some(id) = o.get(k).and_then(|x| x.as_str()) {
                out.push(id.to_owned());
            }
        }
        for a in o.get("args").and_then(|a| a.as_array()).into_iter().flatten() {
            ids(a, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::tests::example;

    fn room_scope() -> Scope {
        Scope::new(&example(), &Place { scene: Some("sc_room".into()), actor: Some("a_old_man".into()), custom: None })
    }

    #[test]
    fn text_names_its_variables_and_stores_their_ids() {
        let s = room_scope();
        assert_eq!(text_ids("You've talked {$talks} times. {$TALKS}, {$v_talks}", &s), "You've talked {$v_talks} times. {$v_talks}, {$v_talks}");
        assert_eq!(text_ids("{$engine.level} {$nobody} {$ unclosed", &s), "{$engine.level} {$nobody} {$ unclosed");
        assert_eq!(text_names("You've talked {$v_talks} times, level {$engine.level}.", &s), "You've talked {$talks} times, level {$engine.level}.");
        assert_eq!(text_names("{$v_gone}", &s), "{$v_gone}");
        for t in ["{$talks} and {$visits}", "no refs", "{$", "{$}", "{$talks"] {
            assert_eq!(text_names(&text_ids(t, &s), &s), t, "{t}");
        }
    }

    #[test]
    fn collectables_are_counted() {
        let p = crate::model::update_project_json(&example(), |j| {
            j["collectables"] = json!({ "k_1": { "name": "Extra life", "sprite": "sp_hero" } })
        });
        let s = Scope::new(&p, &Place { scene: Some("sc_room".into()), actor: None, custom: None });
        let q = |t: &str| parse(t, &s).unwrap();
        assert_eq!(q("extra_life.taken"), json!({ "collectable": "k_1", "count": "taken" }));
        assert_eq!(q("extra_life.here == 0"), json!({ "op": "==", "args": [{ "collectable": "k_1", "count": "here" }, 0] }));
        for t in ["extra_life.taken", "extra_life.total - extra_life.left", "extra_life.here"] {
            assert_eq!(print(&parse(t, &s).unwrap(), &s), t);
        }
        assert_eq!(print(&json!({ "collectable": "k_1" }), &s), "extra_life.taken");
        assert!(parse("extra_life", &s).unwrap_err().contains("is a kind of collectable"));
        assert!(parse("extra_life.x", &s).unwrap_err().contains("collectables have"));
        assert_eq!(text_ids("{$Extra life} of {$extra life.total}", &s), "{$k_1} of {$k_1.total}");
        assert_eq!(text_names("{$k_1} of {$k_1.total}, {$k_1.here} here", &s), "{$Extra life} of {$Extra life.total}, {$Extra life.here} here");
    }

    #[test]
    fn objects_are_asked_where_they_are() {
        let p = crate::model::update_project_json(&example(), |j| {
            j["objects"] = json!({ "o_key": { "name": "Old key", "sprite": "sp_hero", "scene": "sc_room", "x": 8, "y": 8 } })
        });
        let s = Scope::new(&p, &Place { scene: Some("sc_room".into()), actor: None, custom: None });
        let q = |t: &str| parse(t, &s).unwrap();
        assert_eq!(q("old_key.carried"), json!({ "object": "o_key", "in": "carried" }));
        assert_eq!(q("old_key.gone"), json!({ "object": "o_key", "in": "nowhere" }));
        assert_eq!(q("old_key.in(garden)"), json!({ "object": "o_key", "in": "sc_garden" }));
        assert_eq!(q("old_key.near"), json!({ "object": "o_key", "near": NEAR }));
        assert_eq!(q("old_key.used and not old_key.here"), json!({ "op": "and", "args": [{ "object": "o_key", "used": true }, { "op": "not", "args": [{ "object": "o_key", "in": "here" }] }] }));
        for t in ["old_key.carried", "old_key.here", "old_key.gone", "old_key.used", "old_key.near", "old_key.near(40)", "old_key.in(garden)", "engine.carried > 2", "engine.room == 1"] {
            assert_eq!(print(&q(t), &s), t);
        }
        assert!(parse("old_key", &s).unwrap_err().contains("is an object"));
        assert!(parse("old_key.x", &s).unwrap_err().contains("objects have"));
        assert!(parse("old_key.in(nowhere_at_all)", &s).unwrap_err().contains("no scene"));
    }

    #[test]
    fn parses_and_prints() {
        let s = room_scope();
        let p = |t: &str| parse(t, &s).unwrap();
        assert_eq!(p("answer == 0"), json!({ "op": "==", "args": [{ "var": "v_answer" }, 0] }));
        assert_eq!(p("-5"), json!(-5));
        assert_eq!(p("-32768"), json!(-32768));
        assert_eq!(p("0x10 + true"), json!({ "op": "+", "args": [16, 1] }));
        assert_eq!(p("talks + 1 * 2"), json!({ "op": "+", "args": [{ "var": "v_talks" }, { "op": "*", "args": [1, 2] }] }));
        assert_eq!(p("player.x"), json!({ "actor": "$player", "prop": "x" }));
        assert_eq!(p("old_man.y >= self.y"), json!({ "op": ">=", "args": [{ "actor": "a_old_man", "prop": "y" }, { "actor": "$self", "prop": "y" }] }));
        assert_eq!(p("!met_old_man && visits > 2"), p("not met_old_man and visits > 2"));
        assert_eq!(p("engine.tick"), json!({ "engine": "tick" }));
        assert_eq!(p("engine.choice"), json!({ "engine": "choice" }));
        // A scene by its name, to compare with engine.scene.
        assert_eq!(p("engine.scene == garden"), json!({ "op": "==", "args": [{ "engine": "scene" }, { "const": "sc_garden" }] }));
        assert_eq!(print(&p("engine.scene != room"), &s), "engine.scene != room");
        // Everything prints back to text that parses to the same tree.
        for t in [
            "talks + 1",
            "(talks + 1) * 2",
            "talks - (visits - 1)",
            "talks - visits - 1",
            "-(talks + 1)",
            "-talks * 2",
            "talks * -2",
            "not (answer == 0 or met_old_man)",
            "not not met_old_man",
            "answer == 0 and visits >= 3 or talks > 10",
            "(talks < 1) == (visits < 1)",
            "min(talks, max(visits, 3)) % abs(answer - 7) / rnd(6)",
            "player.x - old_man.x",
            "-(-2)",
        ] {
            let tree = p(t);
            assert_eq!(print(&tree, &s), t, "prints as typed");
            assert_eq!(parse(&print(&tree, &s), &s).unwrap(), tree, "{t}");
        }
        assert_eq!(print(&p("((talks))"), &s), "talks");
        assert_eq!(print(&json!({ "var": "v_gone" }), &s), "?v_gone");
    }

    #[test]
    fn explains_mistakes() {
        let s = room_scope();
        let e = |t: &str| parse(t, &s).unwrap_err();
        assert!(e("gold + 1").contains("no variable called \"gold\""));
        assert!(e("talks +").contains("missing at the end"));
        assert!(e("talks = 1").contains("=="));
        assert!(e("1 < 2 < 3").contains("and between"));
        assert!(e("40000").contains("out of range"));
        assert!(e("old_man").contains("is an actor"));
        assert!(e("old_man.hp").contains("not \"hp\""));
        assert!(e("min(1)").contains("\",\""));
        assert!(e("(1").contains("\")\""));
        assert!(e("1 2").contains("unexpected 2"));
        assert!(e("").contains("type a number"));
        assert!(e("#").contains("can't be used"));
    }

    #[test]
    fn idents() {
        assert_eq!(ident("Old man"), "old_man");
        assert_eq!(ident("  Bob's  dog!"), "bob_s_dog");
        assert_eq!(ident("3 bears"), "_3_bears");
        let mut v = vec![];
        ids(&parse("talks + visits * 2", &room_scope()).unwrap(), &mut v);
        assert_eq!(v, ["v_talks", "v_visits"]);
    }
}
