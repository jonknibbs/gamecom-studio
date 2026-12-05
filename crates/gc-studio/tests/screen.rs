//! The screen effects: a scene change's transition (`fade` through black a shade at a time,
//! `flash` white, `none` a cut) and `scene.shake`, which moves the picture, actors and all,
//! then puts it back. Checked on the screen, a frame at a time, under the open BIOS.

mod common;

use common::*;
use gc_core::button;
use gc_studio::MemFiles;
use gc_studio::image::{Pens, encode_png};

/// The background: four bands of pens 0-3 across the top half; below, pen 0 left of x 100
/// and pen 3 right of it. So across row 130 the picture steps from white to black at x 100,
/// and down column 125 from pen 2 to pen 3 at y 80. A box actor (pen 1) stands at 21-28
/// across, 112-119 down.
fn banded(scenes: &[(&str, &str)]) -> MemFiles {
    let mut f = project_scenes(scenes);
    let px = (0..160)
        .flat_map(|y| (0..200).map(move |x| if y < 80 { (x / 50) as u8 } else if x < 100 { 0 } else { 3 }))
        .collect();
    f.0.insert("backgrounds/plain.png".into(), encode_png(&Pens { w: 200, h: 160, px }, false));
    let main = format!("scenes/{}.json", scenes[0].0);
    let s = String::from_utf8(f.0[&main].clone()).unwrap().replace(
        r#""scripts": { "init""#,
        r#""actors": { "a_box": { "name": "Box", "sprite": "sp_box", "x": 25, "y": 120 } }, "scripts": { "init""#,
    );
    f.0.insert(main, s.into_bytes());
    f
}

/// The shades at the four bands' middles and on the actor.
fn sample(r: &Run) -> [u8; 5] {
    let fb = r.sys.framebuffer();
    [fb[W * 40 + 25], fb[W * 40 + 75], fb[W * 40 + 125], fb[W * 40 + 175], fb[W * 116 + 24]]
}

/// Press A, then the samples of the next `n` frames.
fn press_and_watch(r: &mut Run, n: usize) -> Vec<[u8; 5]> {
    let mut out = Vec::new();
    r.sys.input_mut().buttons = button::A;
    for i in 0..n {
        if i == 3 {
            r.sys.input_mut().buttons = 0;
        }
        r.sys.run_frame();
        out.push(sample(r));
    }
    out
}

/// Press A to change scene with `transition`: the run, the first scene's samples, and the
/// next 90 frames'.
fn change_with(transition: &str) -> (Run, [u8; 5], Vec<[u8; 5]>) {
    let b = compiled(&banded(&[
        (
            "sc_main",
            &format!(
                r#"{{ "id": "i1", "type": "input.wait", "buttons": ["a"] }},
                   {{ "id": "i2", "type": "scene.change", "scene": "sc_two", "transition": "{transition}" }}"#
            ),
        ),
        ("sc_two", r#"{ "id": "t1", "type": "var.set", "var": "v_done", "value": 2 }"#),
    ]));
    let mut r = Run::start(&b);
    let normal = sample(&r);
    let seen = press_and_watch(&mut r, 90);
    (r, normal, seen)
}

#[test]
fn a_fade_goes_through_black_a_shade_at_a_time() {
    let (r, n, seen) = change_with("fade");
    let [p0, p1, p2, p3, actor] = n;
    assert!(p0 != p1 && p1 != p2 && p2 != p3 && actor == p1, "the bands and the box as drawn: {n:?}");
    let darker = [p1, p2, p3, p3, p2];
    let darker2 = [p2, p3, p3, p3, p3];
    let black = [p3; 5];
    let first = |s: [u8; 5]| seen.iter().position(|&x| x == s);
    let (d1, d2, b0) = (first(darker).expect("a shade darker"), first(darker2).expect("two"), first(black).expect("black"));
    assert!(d1 < d2 && d2 < b0, "darker, darker, black in that order: {d1} {d2} {b0}");
    // The new scene has no box: from here on, only the bands.
    let bands = |s: [u8; 5]| seen.iter().rposition(|x| x[..4] == s[..4]).unwrap();
    let (d2b, d1b) = (bands(darker2), bands(darker));
    assert!(b0 < d2b && d2b < d1b, "then back the same way: {b0} {d2b} {d1b}");
    let back = seen.iter().rposition(|x| x[..4] != n[..4]).unwrap() + 1;
    assert!((14..=40).contains(&(back - d1)), "the fade takes a few frames each way, by vblank: {}", back - d1);
    assert!(seen[back..].iter().all(|x| x[..4] == n[..4]), "and stays as it was");
    assert_eq!(r.var("v_done"), 2, "in the new scene");
    // No shade but the ones a fade makes: never white over the dark bands.
    assert!(seen.iter().all(|s| s[3] == p3), "the black band stays black");
}

#[test]
fn a_flash_goes_white_and_cuts() {
    let (r, n, seen) = change_with("flash");
    let white = [n[0]; 5];
    let w = seen.iter().filter(|&&x| x == white).count();
    assert!((6..=12).contains(&w), "white for a few frames: {w}");
    assert!(!seen.contains(&[n[3]; 5]), "never black");
    let last_white = seen.iter().rposition(|&x| x == white).unwrap();
    assert!(seen[last_white + 1..].iter().all(|&x| x == n || x == [n[0], n[1], n[2], n[3], n[0]]), "then the new scene");
    assert_eq!(r.var("v_done"), 2);
}

#[test]
fn without_a_transition_it_cuts() {
    // "none", and no transition given at all (the schema's default).
    for t in [r#", "transition": "none""#, ""] {
        let b = compiled(&banded(&[
            (
                "sc_main",
                &format!(r#"{{ "id": "i1", "type": "input.wait", "buttons": ["a"] }}, {{ "id": "i2", "type": "scene.change", "scene": "sc_two" {t} }}"#),
            ),
            ("sc_two", r#"{ "id": "t1", "type": "var.set", "var": "v_done", "value": 2 }"#),
        ]));
        let mut r = Run::start(&b);
        let n = sample(&r);
        let seen = press_and_watch(&mut r, 30);
        assert!(seen.iter().all(|s| s[..4] == n[..4]), "{t}: the background never changes shade");
        assert_eq!(r.var("v_done"), 2, "{t}");
    }
}

/// Where the white-to-black step is across row 130, where pen 2 meets pen 3 down column 125,
/// and the box's left edge in row 116.
fn edges(r: &Run, n: [u8; 5]) -> (usize, usize, usize) {
    let fb = r.sys.framebuffer();
    let x = (0..W).find(|&x| fb[W * 130 + x] == n[3]).unwrap();
    let y = (0..160).find(|&y| fb[W * y + 125] == n[3]).unwrap();
    let a = (0..W).find(|&x| fb[W * 116 + x] == n[4]).unwrap();
    (x, y, a)
}

#[test]
fn a_shake_moves_everything_then_puts_it_back() {
    let b = compiled(&banded(&[(
        "sc_main",
        r#"{ "id": "i1", "type": "input.wait", "buttons": ["a"] },
           { "id": "i2", "type": "scene.shake", "ticks": 40, "strength": 3 },
           { "id": "i3", "type": "var.set", "var": "v_done", "value": 1 }"#,
    )]));
    let mut r = Run::start(&b);
    let n = sample(&r);
    assert_eq!(edges(&r, n), (100, 80, 21), "still");
    r.sys.input_mut().buttons = button::A;
    let mut xs = std::collections::BTreeSet::new();
    let mut ys = std::collections::BTreeSet::new();
    let mut started = false;
    for i in 0..30 {
        if i == 3 {
            r.sys.input_mut().buttons = 0;
        }
        r.sys.run_frame();
        let (x, y, a) = edges(&r, n);
        assert_eq!(a as isize - 21, x as isize - 100, "frame {i}: the actor moves with the background");
        started |= (x, y) != (100, 80);
        if started {
            xs.insert(x);
            ys.insert(y);
        }
    }
    r.shot("shake");
    assert_eq!(xs.into_iter().collect::<Vec<_>>(), [97, 103], "across by the strength, both ways");
    assert_eq!(ys.into_iter().collect::<Vec<_>>(), [77, 83], "and down");
    assert_eq!(r.var("v_done"), 0, "the script waits while it shakes");
    r.frames(20);
    assert_eq!(r.var("v_done"), 1, "then goes on");
    for _ in 0..2 {
        assert_eq!(edges(&r, n), (100, 80, 21), "back where it was, on both pages");
        assert_eq!(sample(&r), n);
        r.frames(1);
    }
}

#[test]
fn the_compiler_checks_transitions_and_shakes() {
    let change = |t: &str| errors_of(&project(&format!(r#"{{ "id": "i1", "type": "scene.change", "scene": "sc_main", "transition": "{t}" }}"#)));
    for t in ["none", "fade", "flash"] {
        assert_eq!(change(t), "", "{t}");
    }
    assert!(change("slide").contains("none, fade or flash"), "{}", change("slide"));
    let shake = |args: &str| errors_of(&project(&format!(r#"{{ "id": "i1", "type": "scene.shake" {args} }}"#)));
    assert_eq!(shake(r#", "ticks": 255, "strength": 4"#), "");
    assert_eq!(shake(r#", "ticks": 1"#), "", "strength is 2 if not given");
    for bad in ["", r#", "ticks": 0"#, r#", "ticks": 256"#, r#", "ticks": 9, "strength": 5"#, r#", "ticks": 9, "strength": 0"#] {
        assert!(!shake(bad).is_empty(), "{bad} is an error");
    }
}
