//! Scripts made with the editor's event operations, with expressions typed as text, build and
//! run: a custom script with a parameter, a variable and a flag made from scratch, an if
//! with an else, and text that prints a variable.

use gc_editor::events::{self, insert, new_event, update};
use gc_editor::expr::{Place, Scope, parse};
use gc_editor::model::{add_actor, add_custom_script, add_global, add_param, custom_scripts, update_custom_script, update_var};
use gc_editor::play::{Console, Watched, default_bios_dir, watch_list};
use gc_editor::project::Project;
use gc_editor::template::blank_project;
use serde_json::{Value, json};

const ROOM: &str = "scenes/start.json";

/// Add an event of kind `ty` at the end of `list`, with fields set by `f`; returns its id.
fn add(p: &mut Project, file: &str, list: &str, at: &Place, ty: &str, f: impl FnOnce(&mut Value, &Scope)) -> String {
    let scope = Scope::new(p, at);
    let mut e = new_event(p, ty, &scope);
    f(&mut e, &scope);
    let id = e["id"].as_str().unwrap().to_owned();
    *p = insert(p, file, list, None, e);
    id
}

/// A variable as the live watch has it.
fn watched(c: &Console, id: &str) -> Watched {
    c.watch.iter().find(|w| w.id == id).unwrap().clone()
}

fn word(c: &Console, id: &str) -> i32 {
    c.read(&watched(c, id))
}

fn flag(c: &Console, id: &str) -> bool {
    c.read(&watched(c, id)) != 0
}

#[test]
fn a_script_made_with_events_runs() {
    let p = blank_project("Coins");
    let (p, coins) = add_global(&p, false);
    let p = update_var(&p, &coins, |v| v["name"] = "coins".into());
    let (p, rich) = add_global(&p, true);
    let p = update_var(&p, &rich, |v| v["name"] = "rich".into());

    // A custom script, Give(n): coins += n.
    let (p, give) = add_custom_script(&p, "Give");
    let (p, _) = add_param(&p, &give).unwrap();
    let mut p = update_custom_script(&p, &give, |v| v["params"][0]["name"] = "n".into());
    let file = custom_scripts(&p)[0].path.clone();
    let inside = Place { custom: Some(give.clone()), ..Default::default() };
    add(&mut p, &file, "/script", &inside, "var.add", |e, s| {
        e["var"] = coins.clone().into();
        e["value"] = parse("n", s).unwrap(); // a parameter is a variable inside its script
    });

    // Someone below the start who gives 3 coins, then says whether you're rich.
    let (q, man) = add_actor(&p, "sc_start", "sp_hero", 100, 116);
    p = q;
    let at = Place { scene: Some("sc_start".into()), actor: Some(man.clone()), custom: None };
    let talk = format!("/actors/{man}/scripts/interact");
    add(&mut p, ROOM, &talk, &at, "control.call", |e, s| {
        e["script"] = give.clone().into();
        e["args"] = json!([parse("1 + 2", s).unwrap()]);
    });
    let cond = add(&mut p, ROOM, &talk, &at, "control.if", |e, s| e["condition"] = parse("coins >= 5 and not rich", s).unwrap());
    let at_if = events::find(&p.read_json(ROOM).unwrap(), &cond).unwrap();
    let list = |b: &str| format!("{at_if}/{b}");
    let then = list("then");
    add(&mut p, ROOM, &then, &at, "flag.set", |e, _| e["flag"] = rich.clone().into());
    add(&mut p, ROOM, &then, &at, "text.show", |e, _| e["pages"] = json!([format!("Rich: {{${coins}}} coins!")]));
    p = update(&p, ROOM, &cond, |e| e["else"] = json!([]));
    let otherwise = list("else");
    add(&mut p, ROOM, &otherwise, &at, "text.show", |e, _| e["pages"] = json!(["Here's 3."]));

    let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let Some(bios) = default_bios_dir() else { return };
    let mut c = Console::new(&bios, &b.rom).unwrap();
    c.watch = watch_list(&b.map);
    assert_eq!(c.watch.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), ["coins", "rich"]);
    while !c.launched() {
        c.launch_step();
    }
    let hold = |c: &mut Console, buttons: u16, frames: u32| {
        c.sys.input_mut().buttons = buttons;
        for _ in 0..frames {
            c.frame();
        }
        c.sys.input_mut().buttons = 0;
        for _ in 0..30 {
            c.frame();
        }
    };
    let open_at = b.label("text_open").unwrap();
    let text_open = |c: &Console| c.sys.peek(open_at) != 0;
    // Close the text box: A until it's gone.
    let close = |c: &mut Console| {
        for _ in 0..10 {
            if !text_open(c) {
                return;
            }
            hold(c, gc_core::button::A, 2);
        }
        panic!("the text box stays open");
    };
    hold(&mut c, gc_core::button::DOWN, 30); // walk into him
    assert_eq!(word(&c, &coins), 0);
    hold(&mut c, gc_core::button::A, 2);
    assert!(text_open(&c), "the first talk shows text");
    assert_eq!(word(&c, &coins), 3, "Give(1 + 2)");
    assert!(!flag(&c, &rich), "3 coins isn't rich");
    close(&mut c);
    hold(&mut c, gc_core::button::A, 2);
    assert_eq!(word(&c, &coins), 6);
    assert!(flag(&c, &rich), "the then part ran");
    close(&mut c);
    hold(&mut c, gc_core::button::A, 2);
    assert_eq!(word(&c, &coins), 9);
    assert!(text_open(&c), "already rich: the else part");
    close(&mut c);

    // Live watch: set coins to 40 and clear rich in RAM; the next talk acts on both.
    c.write(&watched(&c, &coins), 40);
    c.write(&watched(&c, &rich), 0);
    assert_eq!((word(&c, &coins), flag(&c, &rich)), (40, false));
    hold(&mut c, gc_core::button::A, 2);
    assert_eq!(word(&c, &coins), 43, "Give added to the written value");
    assert!(flag(&c, &rich), "the cleared flag let the then part run again");
}
