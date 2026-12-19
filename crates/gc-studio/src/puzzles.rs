//! The build's check that each puzzle can be solved (phase 16, milestone 6): that every
//! object can be got and every entry of its Use table can happen, so no object is needed
//! behind the door it opens.
//!
//! It plays the game out loosely: what can happen grows until nothing new can. From the
//! start scene (and the levels, once a level event can run), the scripts that can run are
//! walked: those of the scenes the player can reach, of their actors, triggers and touch
//! regions, the custom scripts they call, and the Use entries that can happen. Walking
//! them gathers the scenes `scene.change` leads to, the values each variable can take (a
//! constant set, or anything), the objects the player can get (picked up where they lie in a
//! scene that can be reached, given, or swapped for) and where objects can be moved. An If
//! runs its Then when its condition can be true and its Else when it can be false, by those
//! values. What it can't tell (the engine's values, actors, arithmetic it can't follow)
//! counts as both, so it only warns about what can never happen.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::Report;
use crate::json::Value;
use crate::project::{Project, Script, UseOn};

/// The game's constants by id.
type Consts = std::collections::BTreeMap<String, i32>;

/// More possible values than this and a variable counts as anything.
const MAX_VALUES: usize = 32;

/// What a variable can hold: some values, or anything (None).
type Vals = Option<BTreeSet<i32>>;

#[derive(Default)]
struct World {
    scenes: HashSet<String>,
    vals: HashMap<String, Vals>,
    /// Objects the player can carry.
    got: HashSet<String>,
    /// Scenes each object can be in, besides its home (moved there).
    moved: HashMap<String, HashSet<String>>,
    /// Custom scripts called.
    called: HashSet<String>,
    /// An event that uses objects can run (Use an object, or the adventure's tap).
    using: bool,
    /// The levels' scenes are reachable (a level event can run).
    levels: bool,
    /// Something new was learnt this pass.
    grew: bool,
}

impl World {
    fn reach(&mut self, scene: &str) {
        if self.scenes.insert(scene.to_owned()) {
            self.grew = true;
        }
    }

    fn get(&mut self, object: &str) {
        if self.got.insert(object.to_owned()) {
            self.grew = true;
        }
    }

    /// Variable `id` can hold `v` (None: anything).
    fn may_be(&mut self, id: &str, v: Option<i32>) {
        let cur = self.vals.entry(id.to_owned()).or_insert_with(|| Some(BTreeSet::new()));
        match (cur.as_mut(), v) {
            (None, _) => {}
            (Some(_), None) => {
                *cur = None;
                self.grew = true;
            }
            (Some(set), Some(v)) => {
                if set.insert(v) {
                    self.grew = true;
                    if set.len() > MAX_VALUES {
                        *cur = None;
                    }
                }
            }
        }
    }
}

fn str_of<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    match v.get(k) {
        Some(Value::Str(s)) => Some(s),
        _ => None,
    }
}

/// A whole-number value, if the expression is a constant.
fn constant(v: &Value, consts: &Consts) -> Option<i32> {
    match v {
        Value::Num(n) => Some(*n as i32),
        Value::Bool(b) => Some(*b as i32),
        _ => str_of(v, "const").and_then(|c| consts.get(c).copied()),
    }
}

/// The values an expression can take, or None for anything.
fn eval(v: &Value, consts: &Consts, w: &World) -> Vals {
    if let Some(c) = constant(v, consts) {
        return Some(BTreeSet::from([c]));
    }
    if let Some(id) = str_of(v, "var") {
        return w.vals.get(id).cloned().unwrap_or(None);
    }
    if let Some(o) = str_of(v, "object") {
        // Where an object is: false always can be, true only once it can be got (or moved).
        let can = w.got.contains(o) || w.moved.contains_key(o) || v.get("near").is_some() || str_of(v, "in").is_some_and(|i| i != "carried" && i != "used");
        return Some(if can { BTreeSet::from([0, 1]) } else { BTreeSet::from([0]) });
    }
    let op = str_of(v, "op")?;
    let args: Vec<Vals> = match v.get("args") {
        Some(Value::Arr(a)) => a.iter().map(|a| eval(a, consts, w)).collect(),
        _ => return None,
    };
    let bool_set = |t: bool, f: bool| {
        let mut s = BTreeSet::new();
        if t {
            s.insert(1);
        }
        if f {
            s.insert(0);
        }
        Some(s)
    };
    let truth = |s: &Vals| s.as_ref().map_or((true, true), |s| (s.iter().any(|v| *v != 0), s.contains(&0)));
    match (op, args.as_slice()) {
        ("not", [a]) => {
            let (t, f) = truth(a);
            bool_set(f, t)
        }
        ("and", [a, b]) => {
            let ((at, af), (bt, bf)) = (truth(a), truth(b));
            bool_set(at && bt, af || bf)
        }
        ("or", [a, b]) => {
            let ((at, af), (bt, bf)) = (truth(a), truth(b));
            bool_set(at || bt, af && bf)
        }
        (_, [Some(a), Some(b)]) if a.len() * b.len() <= MAX_VALUES * MAX_VALUES => {
            let f: fn(i32, i32) -> Option<i32> = match op {
                "==" => |x, y| Some((x == y) as i32),
                "!=" => |x, y| Some((x != y) as i32),
                "<" => |x, y| Some((x < y) as i32),
                "<=" => |x, y| Some((x <= y) as i32),
                ">" => |x, y| Some((x > y) as i32),
                ">=" => |x, y| Some((x >= y) as i32),
                "+" => |x, y| Some(x.wrapping_add(y)),
                "-" => |x, y| Some(x.wrapping_sub(y)),
                "*" => |x, y| Some(x.wrapping_mul(y)),
                _ => |_, _| None,
            };
            let mut out = BTreeSet::new();
            for x in a {
                for y in b {
                    out.insert(f(*x, *y)?);
                }
            }
            (out.len() <= MAX_VALUES).then_some(out)
        }
        _ => None,
    }
}

/// Walk a list of events that can run: learn what they do.
fn walk(list: &Value, p: &Project, w: &mut World) {
    let Value::Arr(events) = list else { return };
    for e in events {
        if matches!(e.get("disabled"), Some(Value::Bool(true))) {
            continue;
        }
        let ty = str_of(e, "type").unwrap_or("");
        match ty {
            "control.if" => {
                let (t, f) = match e.get("condition").map(|c| eval(c, &p.consts, w)) {
                    Some(Some(s)) => (s.iter().any(|v| *v != 0), s.contains(&0)),
                    _ => (true, true),
                };
                if t && let Some(b) = e.get("then") {
                    walk(b, p, w);
                }
                if f && let Some(b) = e.get("else") {
                    walk(b, p, w);
                }
                continue;
            }
            "var.set" => {
                if let Some(id) = str_of(e, "var") {
                    let v = e.get("value").and_then(|v| eval(v, &p.consts, w));
                    match v {
                        Some(set) => {
                            for x in set {
                                w.may_be(id, Some(x));
                            }
                        }
                        None => w.may_be(id, None),
                    }
                }
            }
            "flag.set" => {
                if let Some(id) = str_of(e, "flag") {
                    let v = e.get("value").and_then(|v| constant(v, &p.consts));
                    w.may_be(id, v.map(|v| (v != 0) as i32));
                }
            }
            "flag.toggle" => {
                if let Some(id) = str_of(e, "flag") {
                    w.may_be(id, Some(0));
                    w.may_be(id, Some(1));
                }
            }
            "scene.change" => {
                if let Some(s) = str_of(e, "scene") {
                    w.reach(s);
                }
            }
            "level.next" | "level.go" => {
                if !w.levels {
                    w.levels = true;
                    w.grew = true;
                }
            }
            "control.call" => {
                if let Some(s) = str_of(e, "script")
                    && w.called.insert(s.to_owned())
                {
                    w.grew = true;
                }
            }
            "object.carry" => {
                if let Some(o) = str_of(e, "object") {
                    w.get(o);
                }
            }
            "object.move" => {
                if let (Some(o), Some(s)) = (str_of(e, "object"), str_of(e, "scene"))
                    && w.moved.entry(o.to_owned()).or_default().insert(s.to_owned())
                {
                    w.grew = true;
                }
            }
            "object.use" | "inventory.tap" => {
                if !w.using {
                    w.using = true;
                    w.grew = true;
                }
            }
            _ => {
                // Whatever else stores into a variable can store anything (a choice, a
                // number typed, a random number, a sum, a password).
                if let Some(id) = str_of(e, "var") {
                    w.may_be(id, None);
                }
            }
        }
        if ty == "password.enter" {
            for v in &p.password {
                w.may_be(v, None);
            }
        }
        // Events nested anywhere else in it (Repeat, input.attach, a menu's, If there's a
        // save) can run.
        if let Value::Obj(fields) = e {
            for (k, v) in fields {
                if ty == "control.if" || k == "condition" {
                    continue;
                }
                match v {
                    Value::Arr(a) if a.iter().any(|x| x.get("type").is_some()) => walk(v, p, w),
                    Value::Arr(a) => {
                        for x in a {
                            if let Value::Obj(f) = x {
                                for (_, y) in f {
                                    if matches!(y, Value::Arr(b) if b.iter().any(|z| z.get("type").is_some())) {
                                        walk(y, p, w);
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

fn run(s: &Option<Script>, p: &Project, w: &mut World) {
    if let Some(s) = s {
        walk(&s.events, p, w);
    }
}

/// The scene a Use entry happens in (None: anywhere).
fn use_scene<'a>(p: &'a Project, on: &UseOn) -> Option<&'a str> {
    match on {
        UseOn::Actor(a) => p.scenes.iter().find(|s| s.actors.iter().any(|x| &x.id == a)).map(|s| s.id.as_str()),
        UseOn::Trigger(t) => p.scenes.iter().find(|s| s.triggers.iter().any(|x| &x.id == t)).map(|s| s.id.as_str()),
        UseOn::Anywhere => None,
    }
}

/// Whether the player can be in a scene where entry `on` of an object's Use table fits.
fn can_use(p: &Project, w: &World, on: &UseOn) -> bool {
    use_scene(p, on).is_none_or(|s| w.scenes.contains(s))
}

/// What can happen, played out until nothing new can.
fn play(p: &Project) -> World {
    let mut w = World::default();
    for v in &p.vars {
        w.vals.insert(v.id.clone(), Some(BTreeSet::from([v.initial])));
    }
    w.reach(&p.start_scene);
    loop {
        w.grew = false;
        if w.levels {
            let scenes: Vec<String> = p.levels.iter().chain(&p.after_levels).map(|l| l.scene.clone()).collect();
            for s in scenes {
                w.reach(&s);
            }
        }
        for s in &p.scenes {
            if !w.scenes.contains(&s.id) {
                continue;
            }
            for script in [&s.init, &s.show_name, &s.update, &s.touch, &s.release, &s.player_hit] {
                run(script, p, &mut w);
            }
            for a in &s.actors {
                for script in [&a.init, &a.interact, &a.update, &a.anim_end, &a.hit, &a.stomped] {
                    run(script, p, &mut w);
                }
            }
            for t in &s.triggers {
                run(&t.enter, p, &mut w);
                run(&t.leave, p, &mut w);
            }
            for t in &s.touch_regions {
                run(&t.tap, p, &mut w);
                run(&t.release, p, &mut w);
            }
        }
        for c in &p.customs {
            if w.called.contains(&c.id) {
                walk(&c.body.events, p, &mut w);
            }
        }
        for o in &p.objects {
            // Picked up where it lies, in a scene the player can be in.
            let lies = std::iter::once(&o.scene).chain(w.moved.get(&o.id).into_iter().flatten()).any(|s| w.scenes.contains(s));
            if o.carry && lies {
                w.get(&o.id);
            }
            if !w.using || !w.got.contains(&o.id) {
                continue;
            }
            for u in &o.uses {
                if !can_use(p, &w, &u.on) {
                    continue;
                }
                if let Some(s) = &u.script {
                    walk(&s.events, p, &mut w);
                }
                if let crate::project::UseThen::Swap(other) = &u.then {
                    w.get(other);
                }
            }
        }
        if !w.grew {
            return w;
        }
    }
}

/// Warn about every object that can't be got and every Use entry that can't happen.
pub fn check(p: &Project, r: &mut Report) {
    if p.objects.is_empty() {
        return;
    }
    let w = play(p);
    let scene_name = |id: &str| p.scenes.iter().find(|s| s.id == id).map_or(id.to_owned(), |s| s.name.clone());
    for o in &p.objects {
        let at = format!("objects.{}", o.id);
        if !w.got.contains(&o.id) {
            if o.carry && !o.uses.is_empty() {
                let why = if w.scenes.contains(&o.scene) {
                    "it can't be picked up".to_owned()
                } else if o.scene == crate::project::NOWHERE {
                    "it starts out of the world, and nothing that can happen gives it".to_owned()
                } else {
                    format!("it starts in {}, where the player can't get to (is it behind a door it opens?)", scene_name(&o.scene))
                };
                r.warn("project.json", format!("{at}: {} can never be carried: {why}", o.name));
            }
            continue;
        }
        if !w.using {
            continue;
        }
        for (i, u) in o.uses.iter().enumerate() {
            if let Some(s) = use_scene(p, &u.on).filter(|s| !w.scenes.contains(*s)) {
                r.warn("project.json", format!("{at}.uses[{i}]: using {} there can never happen: the player can't get to {} (is it behind a door this opens?)", o.name, scene_name(s)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::parse;

    #[test]
    fn conditions_follow_what_variables_can_hold() {
        let c = Consts::new();
        let mut w = World::default();
        w.vals.insert("v_door".into(), Some(BTreeSet::from([0])));
        let e = |t: &str| eval(&parse(t).unwrap(), &c, &w);
        assert_eq!(e(r#"{ "op": "==", "args": [{ "var": "v_door" }, 1] }"#), Some(BTreeSet::from([0])));
        assert_eq!(e(r#"{ "op": "not", "args": [{ "var": "v_door" }] }"#), Some(BTreeSet::from([1])));
        assert_eq!(e(r#"{ "engine": "tick" }"#), None);
        assert_eq!(e(r#"{ "object": "o_key", "in": "carried" }"#), Some(BTreeSet::from([0])), "not got yet");
        w.may_be("v_door", Some(1));
        let e = |t: &str| eval(&parse(t).unwrap(), &c, &w);
        assert_eq!(e(r#"{ "op": "and", "args": [{ "var": "v_door" }, 1] }"#), Some(BTreeSet::from([0, 1])));
    }
}
