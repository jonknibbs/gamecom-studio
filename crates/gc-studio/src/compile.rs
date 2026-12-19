//! The compiler's stages, from a loaded project to a cart: symbols, the save layout, checks,
//! images, sprites, image banks, scripts, the engine banks' tables, the data and overlay
//! banks, then assembling and packing. Each stage reports errors to the `Report` and returns
//! what the later ones need; a stage that finds errors ends the build.

use super::*;

pub(crate) fn compile(files: &dyn Files, p: &Project, r: &mut Report) -> Option<Build> {
    let sy = symbols(p, r)?;
    check_project(p, r);
    if !r.errors.is_empty() {
        return None;
    }
    let img = images(files, p, r)?;
    let names = names(p, r);
    let Images { sheets, backgrounds, scene_bg, scene_size, scene_grid, icon } = img;
    let sv = save_layout(p, &sy.syms, &scene_size, r);
    if !r.errors.is_empty() {
        return None;
    }
    let baked: Vec<(String, Pens)> = p
        .scenes
        .iter()
        .zip(&scene_bg)
        .filter(|(s, key)| **key != s.background)
        .filter_map(|(s, key)| backgrounds.iter().find(|(k, _)| k == key).map(|(_, px)| (s.id.clone(), px.clone())))
        .collect();
    let mut spr = sprites(p, &sheets, &scene_size, &names, r)?;
    let mut ib = image_banks(files, p, &mut spr.t, backgrounds, icon, r)?;
    let sc = scripts(p, &sy, &sv, &names, spr.launch_sprites.clone(), &scene_size, r)?;
    let world = World { scene_bg, scene_size, scene_grid, scene_actors: spr.scene_actors };
    let (s, chunks) = engine_tables(p, &sy, &names, &spr.launch_sprites, &world, &sc, &spr.t, &ib, r);
    let (s, data) = banks_and_data(p, s, chunks, &sv, &spr.objects, &mut ib, r)?;
    let mut b = finish(p, s, &sy, &sv, &spr.t, &ib, data, r)?;
    b.baked = baked;
    Some(b)
}

/// What the scripts and data name: ids to symbols, and how many variables and flags.
struct Symbols {
    syms: HashMap<String, Sym>,
    nglobal: usize,
    nflag: usize,
    scene_var_max: usize,
}

fn symbols(p: &Project, r: &mut Report) -> Option<Symbols> {
    let mut syms: HashMap<String, Sym> = HashMap::new();
    let mut add = |r: &mut Report, file: &str, id: &str, s: Sym| {
        if syms.insert(id.to_owned(), s).is_some() {
            r.error(file, format!("id \"{id}\" is used for two things"));
        }
    };
    let (mut nglobal, mut nflag) = (0usize, 0usize);
    for v in &p.vars {
        if v.flag {
            add(r, "project.json", &v.id, Sym::Flag(nflag as u16));
            nflag += 1;
        } else {
            add(r, "project.json", &v.id, Sym::Global(nglobal as u8));
            nglobal += 1;
        }
    }
    for (id, &v) in &p.consts {
        add(r, "project.json", id, Sym::Const(v));
    }
    let scene_var_max = p.scenes.iter().map(|s| s.vars.len()).max().unwrap_or(0);
    if nglobal + scene_var_max > engine::ram::MAX_VARS {
        r.error("project.json", format!("{nglobal} variables plus {scene_var_max} scene variables is more than 256"));
        return None;
    }
    if nflag > engine::ram::MAX_FLAGS {
        r.error("project.json", format!("{nflag} flags is more than {}", engine::ram::MAX_FLAGS));
    }
    for s in &p.scenes {
        add(r, &s.file, &s.id, Sym::Scene(format!("g_sc_{}", s.id)));
        for (i, (id, _)) in s.vars.iter().enumerate() {
            add(r, &s.file, id, Sym::SceneVar { scene: s.id.clone(), slot: (nglobal + i) as u8 });
        }
        if s.actors.len() + s.areas.len() + 1 > engine::ram::MAX_ACTORS {
            r.error(&s.file, format!("the player, actors and animated areas take more than {} slots", engine::ram::MAX_ACTORS));
        }
        for (i, a) in s.actors.iter().enumerate() {
            add(r, &s.file, &a.id, Sym::Actor { scene: s.id.clone(), index: (i + 1) as u8 });
            for (n, (id, _)) in a.vars.iter().enumerate() {
                add(r, &s.file, id, Sym::ActorVar { actor: a.id.clone(), n: n as u8 });
            }
        }
        for t in &s.triggers {
            add(r, &s.file, &t.id, Sym::Other("trigger"));
        }
        for a in s.areas.iter().filter(|a| !a.shared) {
            add(r, &s.file, &a.id, Sym::Other("animated area"));
        }
        for t in &s.touch_regions {
            add(r, &s.file, &t.id, Sym::Other("touch region"));
        }
    }
    if p.objects.len() > engine::ram::OBJ_MAX {
        r.error("project.json", format!("{} objects is more than {}", p.objects.len(), engine::ram::OBJ_MAX));
    }
    for (i, o) in p.objects.iter().enumerate() {
        add(r, "project.json", &o.id, Sym::Object(i as u8));
        if o.scene != project::NOWHERE && !p.scenes.iter().any(|s| s.id == o.scene) {
            r.error("project.json", format!("object \"{}\": there is no scene \"{}\"", o.id, o.scene));
        }
    }
    for s in &p.scenes {
        let starting = p.objects.iter().filter(|o| o.scene == s.id).count();
        if starting > 0 && s.actors.len() + s.areas.len() + 1 + starting > engine::ram::MAX_ACTORS {
            r.error(&s.file, format!("the player, actors, animated areas and the {starting} objects that start here take more than {} slots", engine::ram::MAX_ACTORS));
        }
    }
    for s in &p.sprites {
        add(r, &s.file, &s.id, Sym::Other("sprite"));
    }
    for b in &p.backgrounds {
        add(r, &b.file, &b.id, Sym::Other("background"));
        for a in &b.areas {
            add(r, &b.file, &a.id, Sym::Other("animated area"));
        }
    }
    for s in &p.sounds {
        add(r, &s.file, &s.id, Sym::Other(if s.effect.is_some() { "sound effect" } else { "music" }));
    }
    for c in &p.customs {
        add(r, &c.body.file, &c.id, Sym::Script { label: format!("g_scr_{}", c.id), params: c.params.len() });
        for (i, id) in c.params.iter().enumerate() {
            add(r, &c.body.file, id, Sym::Param { script: c.id.clone(), i });
        }
    }
    Some(Symbols { syms, nglobal, nflag, scene_var_max })
}

/// The save's and the password's entries: (width, bit 7 for a flag; variable index or flag
/// number; minimum) per saved variable.
struct SaveLayout {
    /// The save's: the middle is the variable's index or flag's number, or (bit 6 of the
    /// width) the address of an object's place's byte, as assembly.
    save: Vec<(u8, String, i32)>,
    pass: Vec<(u8, u16, i32)>,
    pass_bytes: usize,
    save_bits: usize,
}

fn save_layout(p: &Project, syms: &HashMap<String, Sym>, scene_size: &[(usize, usize)], r: &mut Report) -> SaveLayout {
    // (width, bit 7 for a flag; variable index or flag number; minimum) per saved variable.
    let entry = |v: &project::Var| match syms.get(&v.id) {
        Some(Sym::Flag(i)) => Some((0x81, *i, 0)),
        Some(Sym::Global(i)) => Some(match v.range {
            Some((lo, hi)) => (save_width(lo, hi), *i as u16, lo),
            None => (16, *i as u16, 0),
        }),
        _ => None,
    };
    let mut save: Vec<(u8, String, i32)> = p.vars.iter().filter(|v| v.saved).filter_map(entry).map(|(w, i, m)| (w, i.to_string(), m)).collect();
    // The level (0 to the number of levels) is variable $FFFF to the engine: cur_level sits
    // just below vars. It goes first in a save and a password.
    let level_entry = (save_width(0, p.levels.len() as i32), 0xFFFF, 0);
    if p.level_saved {
        save.insert(0, (level_entry.0, level_entry.1.to_string(), level_entry.2));
    }
    // Objects something moves (an event, or the player picking it up): each one's room (signed: out of the world and carried are -2
    // and -1), then its cells, bytes in `objects` (engine/ram.s, docs/engine.md Objects).
    let mut moved: BTreeSet<String> = p.objects.iter().filter(|o| o.carry).map(|o| o.id.clone()).collect();
    for o in &p.objects {
        for u in &o.uses {
            match &u.then {
                project::UseThen::Keep => {}
                project::UseThen::Take => {
                    moved.insert(o.id.clone());
                }
                project::UseThen::Swap(other) => {
                    moved.insert(o.id.clone());
                    moved.insert(other.clone());
                }
            }
        }
    }
    for sc in all_scripts(p) {
        for ty in ["object.move", "object.remove", "object.carry", "object.drop"] {
            let mut evs = vec![];
            events_of(&sc.events, ty, &mut evs);
            for e in evs {
                if let Some(json::Value::Str(o)) = e.get("object") {
                    moved.insert(o.clone());
                }
            }
        }
    }
    let rooms = p.scenes.len() as i32;
    let (cols, rows) = scene_size.iter().fold((1, 1), |(c, r), &(w, h)| (c.max(w as i32 / 8), r.max(h as i32 / 8)));
    for (i, o) in p.objects.iter().enumerate() {
        if o.saved && moved.contains(&o.id) {
            let at = |off: usize| format!("objects + {}", i * engine::ram::OBJ_SIZE as usize + off);
            save.push((0x60 | save_width(-2, rooms - 1), at(0), -2));
            save.push((0x40 | save_width(0, cols - 1), at(1), 0));
            save.push((0x40 | save_width(0, rows - 1), at(2), 0));
        }
    }
    // The password's variables, in the same packing (password.rs).
    let mut pass: Vec<(u8, u16, i32)> = vec![];
    if p.level_password {
        pass.push(level_entry);
    }
    for id in &p.password {
        match p.vars.iter().find(|v| &v.id == id).and_then(entry) {
            Some(e) => pass.push(e),
            None => r.error("project.json", format!("save.password: there is no variable or flag \"{id}\"")),
        }
    }
    let pass_bits: usize = pass.iter().map(|e| (e.0 & 0x1F) as usize).sum();
    if pass_bits > password::MAX_BITS {
        r.error(
            "project.json",
            format!(
                "the password's variables take {pass_bits} bits; a password ({} characters) holds {}. Give numbers a smaller range (min and max), or put fewer in it",
                password::MAX_CHARS,
                password::MAX_BITS
            ),
        );
    }
    let pass_bytes = password::bytes_for(pass_bits);
    let save_bits: usize = save.iter().map(|e| (e.0 & 0x1F) as usize).sum();
    if save_bits > SAVE_BITS {
        let placed: usize = p.kinds.values().filter(|k| !k.comes_back).map(|k| k.placed.len()).sum();
        let of = if placed > 0 { format!(", {placed} of them for the collectables placed (a bit each)") } else { String::new() };
        r.error(
            "project.json",
            format!("the saved variables, objects and collectables take {save_bits} bits{of}; a save holds {SAVE_BITS}. Give numbers a smaller range (min and max), make a kind of collectable come back, or save fewer"),
        );
    }
    if !save.is_empty() && p.program_id == 0 {
        r.error("project.json", "a game that saves needs a program id other than 0000 (Game settings): the BIOS keeps saves by program id".into());
    }
    SaveLayout { save, pass, pass_bytes, save_bits }
}

/// The start, the player's sprite and the levels name things that exist.
fn check_project(p: &Project, r: &mut Report) {
    let scene = |id: &str| p.scenes.iter().find(|s| s.id == id);
    let sprite = |id: &str| p.sprites.iter().find(|s| s.id == id);
    if scene(&p.start_scene).is_none() {
        r.error("project.json", format!("start: there is no scene \"{}\"", p.start_scene));
    }
    if sprite(&p.player_sprite).is_none() {
        r.error("project.json", format!("player: there is no sprite \"{}\"", p.player_sprite));
    }
    let after = p.after_levels.iter().map(|a| ("levels.after".to_owned(), a));
    for (what, a) in p.levels.iter().enumerate().map(|(i, a)| (format!("level {}", i + 1), a)).chain(after) {
        match scene(&a.scene) {
            None => r.error("project.json", format!("{what}: there is no scene \"{}\"", a.scene)),
            Some(s) if a.at.is_none() && s.kind != SceneKind::PointClick => r.error(
                "project.json",
                format!("{what}: give where the player arrives in \"{}\" (x and y)", a.scene),
            ),
            _ => {}
        }
    }
    if p.levels.len() > 255 {
        r.error("project.json", format!("there are {} levels; the most is 255", p.levels.len()));
    }
    if (p.level_saved || p.level_password) && p.levels.is_empty() {
        r.error("project.json", "levels: the level is saved, but there are no levels".into());
    }
}

/// The pictures: sprite sheets, backgrounds, each scene's size and collision, the menu icon.
struct Images {
    sheets: HashMap<String, SpriteSheet>,
    /// The pictures scenes show, by key: a background's id, or a baked one's (`bg~scene`).
    backgrounds: Vec<(String, Pens)>,
    /// Each scene's picture's key.
    scene_bg: Vec<String>,
    scene_size: Vec<(usize, usize)>,
    scene_grid: Vec<Vec<u8>>,
    icon: Option<Pens>,
}

fn images(files: &dyn Files, p: &Project, r: &mut Report) -> Option<Images> {
    let mut sheets: HashMap<String, SpriteSheet> = HashMap::new();
    for s in &p.sprites {
        match load_sprite_sheet(files, s) {
            Ok(px) => {
                sheets.insert(s.id.clone(), px);
            }
            Err(e) => r.error(&s.file, e),
        }
    }
    let mut backgrounds: Vec<(String, Pens)> = vec![];
    for s in &p.scenes {
        if backgrounds.iter().any(|(id, _)| *id == s.background) {
            continue;
        }
        let Some(b) = p.backgrounds.iter().find(|b| b.id == s.background) else {
            r.error(&s.file, format!("background: there is no background \"{}\"", s.background));
            continue;
        };
        match load_pens(files, &b.source, &b.import) {
            Ok(px) if (SCREEN_W as usize..=MAX_SCENE).contains(&px.w)
                && (SCREEN_H as usize..=MAX_SCENE).contains(&px.h)
                && px.w % 8 == 0
                && px.h % 8 == 0 =>
            {
                backgrounds.push((b.id.clone(), px))
            }
            Ok(px) => r.error(
                &b.file,
                format!(
                    "{} is {}x{}; a background is 200x160 (one screen) up to {MAX_SCENE}x{MAX_SCENE}, in multiples of 8 pixels",
                    b.source, px.w, px.h
                ),
            ),
            Err(e) => r.error(&b.file, e),
        }
    }
    // Each scene is its background's size, and its collision one cell per 8 pixels of it.
    let bg_size: HashMap<String, (usize, usize)> = backgrounds.iter().map(|(id, px)| (id.clone(), (px.w, px.h))).collect();
    let mut scene_size: Vec<(usize, usize)> = vec![];
    let mut scene_grid: Vec<Vec<u8>> = vec![];
    // Still props drawn into a copy of the background (identical blocks are stored once).
    let raw = backgrounds;
    let mut backgrounds: Vec<(String, Pens)> = vec![];
    let mut scene_bg: Vec<String> = vec![];
    for s in &p.scenes {
        let Some((_, bg)) = raw.iter().find(|(id, _)| *id == s.background) else {
            scene_bg.push(s.background.clone());
            continue;
        };
        let mut baked: Option<Pens> = None;
        for (prop, still) in &s.props {
            let (frame, origin) = match prop_frame(&sheets, p, prop) {
                Ok(f) => f,
                Err(e) => {
                    r.error(&s.file, format!("prop \"{}\": {e}", prop.id));
                    continue;
                }
            };
            let (x, y, w, h) = props::frame_rect((frame.w, frame.h), origin, (prop.x, prop.y), prop.flip);
            if x + w <= 0 || y + h <= 0 || x >= bg.w as i32 || y >= bg.h as i32 {
                r.error(&s.file, format!("prop \"{}\" is off the scene (at {}, {}; the scene is {}x{})", prop.id, prop.x, prop.y, bg.w, bg.h));
            }
            if *still {
                props::draw(baked.get_or_insert_with(|| bg.clone()), &frame, origin, (prop.x, prop.y), prop.flip, prop.shades);
            }
        }
        let key = match baked {
            Some(px) => {
                let key = format!("{}~{}", s.background, s.id);
                backgrounds.push((key.clone(), px));
                key
            }
            None => {
                if !backgrounds.iter().any(|(id, _)| *id == s.background) {
                    backgrounds.push((s.background.clone(), bg.clone()));
                }
                s.background.clone()
            }
        };
        scene_bg.push(key);
    }
    for s in &p.scenes {
        let (w, h) = bg_size.get(&s.background).copied().unwrap_or((SCREEN_W as usize, SCREEN_H as usize));
        let (cols, rows) = (w / 8, h / 8);
        if s.grid.is_empty() {
            scene_grid.push(vec![0; cols * rows]);
        } else {
            if (s.grid_cols, s.grid_rows) != (cols, rows) {
                r.error(
                    &s.file,
                    format!(
                        "the collision is {} cells across and {} down; a {w}x{h} background needs {cols} by {rows}",
                        s.grid_cols, s.grid_rows
                    ),
                );
            }
            scene_grid.push(s.grid.clone());
        }
        // A prop's walls: the cells its hitbox covers, solid.
        let grid = scene_grid.last_mut().unwrap();
        for (prop, _) in s.props.iter().filter(|(x, _)| x.walls) {
            let Some(sprite) = p.sprites.iter().find(|x| x.id == prop.sprite) else { continue };
            for (c, rw) in props::wall_cells(sprite.hitbox, (prop.x, prop.y), prop.flip, cols, rows) {
                if let Some(cell) = grid.get_mut(rw * cols + c) {
                    *cell = project::CELL_SOLID;
                }
            }
        }
        if cols * rows > project::MAX_GRID {
            r.error(&s.file, format!("{w}x{h} takes {} bytes of collision; a scene has room for {}", cols * rows, project::MAX_GRID));
        }
        scene_size.push((w, h));
    }
    // The menu icon: 64x64, all four pens opaque. The BIOS shows it in the two-cart chooser.
    let icon = match &p.icon {
        Some((source, import)) => match load_pens(files, source, import) {
            Ok(px) if px.w == 64 && px.h == 64 => Some(px),
            Ok(px) => {
                r.error("project.json", format!("cart.icon: {source} is {}x{}; an icon is 64x64", px.w, px.h));
                None
            }
            Err(e) => {
                r.error("project.json", format!("cart.icon: {e}"));
                None
            }
        },
        None => None,
    };
    if !r.errors.is_empty() {
        return None;
    }
    Some(Images { sheets, backgrounds, scene_bg, scene_size, scene_grid, icon })
}

/// The frame a prop shows, cut from its sprite's sheet, and its origin.
fn prop_frame(sheets: &HashMap<String, SpriteSheet>, p: &Project, prop: &props::Prop) -> Result<(Pens, (i32, i32)), String> {
    let s = p.sprites.iter().find(|x| x.id == prop.sprite).ok_or_else(|| format!("there is no sprite \"{}\"", prop.sprite))?;
    let (anim, set) = props::picture(prop, s)?;
    let fr = &anim.facings[set][prop.frame.unwrap_or(0)];
    let SpriteSheet { px: sheet, frame_size } = sheets.get(&s.id).ok_or("its sprite's picture didn't load")?;
    let (rx, ry, rw, rh) = match (fr.rect, fr.source_frame, frame_size) {
        (Some(r), ..) => r,
        (None, Some(n), Some((w, h, count))) if n < *count => ((n * w) as i32, 0, *w as i32, *h as i32),
        _ => return Err(format!("{} has no such frame", s.source)),
    };
    if rx < 0 || ry < 0 || (rx + rw) as usize > sheet.w || (ry + rh) as usize > sheet.h {
        return Err(format!("its frame is outside the {}x{} image", sheet.w, sheet.h));
    }
    Ok((sheet.crop(rx as usize, ry as usize, rw as usize, rh as usize), fr.origin))
}

/// An actor's record in a scene's data (engine/ram.s), the player's first.
struct ActorRec {
    flags: String,
    sprite: usize,
    x: i32,
    y: i32,
    dir: Dir,
    talk: Option<String>,
}

/// The sprite tables, the sprites scripts launch, and each scene's actor records.
struct Sprites {
    t: Tables,
    launch_sprites: HashMap<String, usize>,
    scene_actors: Vec<Vec<ActorRec>>,
    /// The objects' table (`g_obj`, engine/ram.s GO_*): per object its sprite, actor flags,
    /// home room and home cells, and its hitbox's height.
    objects: Vec<(usize, &'static str, usize, i32, i32, i32)>,
}

fn sprites(p: &Project, sheets: &HashMap<String, SpriteSheet>, scene_size: &[(usize, usize)], names: &Names, r: &mut Report) -> Option<Sprites> {
    let sprite = |id: &str| p.sprites.iter().find(|s| s.id == id);
    let mut t = Tables::default();
    let mut variant = |r: &mut Report, file: &str, id: &str, idle: &str| -> Option<usize> {
        let Some(s) = sprite(id) else {
            r.error(file, format!("there is no sprite \"{id}\""));
            return None;
        };
        sprite_variant(&mut t, sheets, s, idle, names).map_err(|e| r.error(&s.file, e)).ok()
    };
    let player_sprite = variant(r, "project.json", &p.player_sprite, "idle");
    // Sprites scripts launch as projectiles, standing (their idle animation).
    let mut launched: BTreeSet<String> = BTreeSet::new();
    for sc in all_scripts(p) {
        let mut evs = vec![];
        events_of(&sc.events, "actor.launch", &mut evs);
        for e in evs {
            if let Some(json::Value::Str(s)) = e.get("sprite") {
                launched.insert(s.clone());
            }
        }
    }
    if let Some(sh) = &p.shot {
        if sprite(&sh.sprite).is_none() {
            r.error("project.json", format!("player.shot: there is no sprite \"{}\"", sh.sprite));
        }
        launched.insert(sh.sprite.clone());
    }
    let mut launch_sprites: HashMap<String, usize> = HashMap::new();
    for id in &launched {
        if sprite(id).is_some()
            && let Some(v) = variant(r, "", id, "idle")
        {
            launch_sprites.insert(id.clone(), v);
        }
    }
    let hitbox_of = |id: &str| sprite(id).map_or((0, 0, 1, 1), |s| s.hitbox);
    let mut scene_actors: Vec<Vec<ActorRec>> = vec![];
    for s in &p.scenes {
        let mut recs = vec![];
        let (hx, hy, ..) = hitbox_of(&p.player_sprite);
        // Scene changes place the player; only the start scene's record is used as is.
        let (x, y) = if s.id == p.start_scene { (p.start.0 + hx, p.start.1 + hy) } else { (0, 0) };
        recs.push(ActorRec {
            // A point-and-click scene has no player: its record stays inactive.
            flags: match s.kind {
                SceneKind::PointClick => "0",
                SceneKind::TopDown => "F_ACTIVE | F_VISIBLE | F_PLAYER",
                SceneKind::Platformer => "F_ACTIVE | F_VISIBLE | F_PLAYER | F_GRAVITY",
                SceneKind::Shmup => "F_ACTIVE | F_VISIBLE | F_PLAYER | F_SHMUP",
            }
            .to_owned(),
            sprite: player_sprite.unwrap_or(0),
            x,
            y,
            dir: p.start_dir,
            talk: None,
        });
        for a in &s.actors {
            let idle = a.animation.as_deref().unwrap_or("idle");
            let Some(v) = variant(r, &s.file, &a.sprite, idle) else { continue };
            let (hx, hy, ..) = hitbox_of(&a.sprite);
            let mut flags = "F_ACTIVE".to_owned();
            if a.visible {
                flags += " | F_VISIBLE";
            }
            if a.solid {
                flags += " | F_SOLID";
            }
            // In a platformer, actors that move themselves fall, and walk across.
            let mut dir = a.dir;
            if s.kind == SceneKind::Platformer && a.movement.walks() {
                flags += " | F_GRAVITY";
                if matches!(dir, Dir::Down | Dir::Up) {
                    dir = Dir::Right;
                }
            }
            let talk = a.interact.as_ref().map(|_| format!("g_talk_{}", a.id));
            recs.push(ActorRec { flags, sprite: v, x: a.x + hx, y: a.y + hy, dir, talk });
        }
        for a in &s.areas {
            let Some(v) = variant(r, &s.file, &a.sprite, &a.animation) else { continue };
            let (hx, hy, ..) = hitbox_of(&a.sprite);
            recs.push(ActorRec { flags: "F_ACTIVE | F_VISIBLE".into(), sprite: v, x: a.x + hx, y: a.y + hy, dir: Dir::Down, talk: None });
        }
        let (sw, sh) = scene_size[scene_actors.len()];
        for (i, a) in recs.iter().enumerate() {
            if !(0..sw as i32).contains(&a.x) || !(0..sh as i32).contains(&a.y) {
                let what = if i == 0 { "the player's start".to_owned() } else { format!("actor {i}") };
                r.error(&s.file, format!("{what} is off the scene ({}, {} for its hitbox; the scene is {sw}x{sh})", a.x, a.y));
            }
        }
        scene_actors.push(recs);
    }
    let mut objects = vec![];
    for o in &p.objects {
        let Some(v) = variant(r, "project.json", &o.sprite, "idle") else { continue };
        let (hx, hy, _, hh) = hitbox_of(&o.sprite);
        let flags = if o.solid { "F_ACTIVE | F_VISIBLE | F_SOLID" } else { "F_ACTIVE | F_VISIBLE" };
        // Starting out of the world: no room, until something gives it.
        if o.scene == project::NOWHERE {
            objects.push((v, flags, engine::ram::OB_GONE as usize, 0, 0, hh));
            continue;
        }
        let Some(room) = p.scenes.iter().position(|s| s.id == o.scene) else { continue };
        let (cx, cy) = crate::script::object_cell(o.x + hx, o.y + hy);
        let (sw, sh) = scene_size[room];
        if !(0..sw as i32 / 8).contains(&cx) || !(0..sh as i32 / 8).contains(&cy) {
            r.error("project.json", format!("object \"{}\" is off scene \"{}\" ({}, {})", o.id, o.scene, o.x, o.y));
        }
        objects.push((v, flags, room, cx, cy, hh));
    }
    if !r.errors.is_empty() {
        return None;
    }
    Some(Sprites { t, launch_sprites, scene_actors, objects })
}

/// Hands out 16 KiB image banks from $11 up, skipping the one holding a security-check byte.
struct BankAlloc {
    next: u8,
    reserved: Option<u8>,
}

impl BankAlloc {
    fn new(program_id: u16) -> BankAlloc {
        // Security check 2 rewrites one of three bytes; keep one of them out of the image banks.
        let row = gc_pack::ROM_CHECK_TABLE[(gc_pack::checksum_for(program_id) & 0xF) as usize];
        let reserved = row.iter().filter(|&&o| o >= 0x4000).map(|&o| (0x20 + (o as usize >> 13)) as u8 / 2).max();
        BankAlloc { next: 0x11, reserved }
    }

    fn take(&mut self) -> Option<u8> {
        while Some(self.next) == self.reserved {
            self.next += 1;
        }
        let b = self.next;
        self.next = self.next.checked_add(1)?;
        (b < 0x80).then_some(b)
    }

    /// How many image banks a game can have.
    fn limit(&self) -> usize {
        (0x11u8..0x80).filter(|&b| Some(b) != self.reserved).count()
    }
}

/// The image banks: backgrounds in blocks, sprite frames placed, samples.
struct ImageBanks {
    alloc: BankAlloc,
    banks: Vec<(u8, pack::Space, Sheet)>,
    bg_blocks: HashMap<String, (usize, Vec<u8>)>,
    placed: Vec<Option<Placed>>,
    sample_banks: Vec<(u8, Vec<u8>)>,
    sample_at: HashMap<String, (u8, usize)>,
    /// Given up at the gap: used, as far as the budget goes.
    skipped_banks: usize,
    icon_image: Option<usize>,
    print_font: usize,
}

fn image_banks(files: &dyn Files, p: &Project, t: &mut Tables, backgrounds: Vec<(String, Pens)>, icon: Option<Pens>, r: &mut Report) -> Option<ImageBanks> {
    let icon_image = icon.map(|px| t.image(px));
    // The font for printed text (engine/text.s, print_draw), drawn by transparent blits.
    let print_font = t.image(print_font_sheet());
    let mut alloc = BankAlloc::new(p.program_id);
    let mut new_bank = || alloc.take();
    let mut banks: Vec<(u8, pack::Space, Sheet)> = vec![];
    // A background in 256x256 blocks, an image bank each, row by row (engine.s, bg_blit); the
    // rest of a smaller block's bank takes sprite frames.
    let mut bg_blocks: HashMap<String, (usize, Vec<u8>)> = HashMap::new();
    // Blocks with the same pixels share a bank: a baked background (props drawn in) costs
    // only the blocks its props touch.
    let mut same: HashMap<(usize, usize, Vec<u8>), u8> = HashMap::new();
    for (id, px) in &backgrounds {
        let (cols, rows) = (px.w.div_ceil(256), px.h.div_ceil(256));
        let mut list = vec![];
        for by in 0..rows {
            for bx in 0..cols {
                let (w, h) = ((px.w - bx * 256).min(256), (px.h - by * 256).min(256));
                let block = Pens {
                    w,
                    h,
                    px: (0..h).flat_map(|y| px.px[(by * 256 + y) * px.w + bx * 256..][..w].to_vec()).collect(),
                };
                let key = (w, h, block.px.clone());
                if let Some(&b) = same.get(&key) {
                    list.push(b);
                    continue;
                }
                let Some(b) = new_bank() else {
                    r.error("", "the images don't fit in a 2 MiB cart".into());
                    return None;
                };
                same.insert(key, b);
                let mut sheet = Sheet::default();
                sheet.put(0, 0, &block);
                banks.push((b, pack::Space::around(w, h), sheet));
                list.push(b);
            }
        }
        bg_blocks.insert(id.clone(), (cols, list));
    }

    let mut order: Vec<usize> = (0..t.images.len()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(t.images[i].w * t.images[i].h), i));
    let mut placed: Vec<Option<Placed>> = (0..t.images.len()).map(|_| None).collect();
    for i in order {
        let (w, h) = (t.images[i].w, t.images[i].h);
        let mut spot = banks.iter_mut().find_map(|(b, space, sheet)| space.take(w, h).map(|(x, y)| (*b, x, y, sheet)));
        if spot.is_none() {
            let Some(b) = new_bank() else {
                r.error("", "the images don't fit in a 2 MiB cart".into());
                return None;
            };
            banks.push((b, pack::Space::empty(), Sheet::default()));
            let (b, space, sheet) = banks.last_mut().unwrap();
            spot = space.take(w, h).map(|(x, y)| (*b, x, y, sheet));
        }
        let (bank, x, y, sheet) = spot.expect("a frame fits an empty bank");
        sheet.put(x, y, &t.images[i]);
        placed[i] = Some(Placed { bank, x, y });
    }
    // Samples: image banks of their own, consecutive, so their 8 KiB memory banks can be read
    // one after another through MMU4 (engine/sound.s).
    let mut sample_banks: Vec<(u8, Vec<u8>)> = vec![];
    let mut sample_at: HashMap<String, (u8, usize)> = HashMap::new();
    let mut skipped_banks = 0; // given up at the gap: used, as far as the budget goes
    for s in &p.sounds {
        let Some(src) = &s.sample else { continue };
        let data = match files.read(src).and_then(|d| sound::wav_to_samples(&d)) {
            Ok(d) => d,
            Err(e) => {
                r.error(&s.file, format!("{src}: {e}"));
                continue;
            }
        };
        let mut run: Vec<u8> = vec![];
        while run.len() < data.len().div_ceil(0x4000) {
            let Some(b) = new_bank() else {
                r.error(&s.file, "the samples don't fit in a 2 MiB cart".into());
                return None;
            };
            if run.last().is_some_and(|&l| b != l + 1) {
                skipped_banks += run.len(); // a gap (the security check's bank): start again after it
                run.clear();
            }
            run.push(b);
        }
        for (k, &b) in run.iter().enumerate() {
            let mut chunk = data[k * 0x4000..((k + 1) * 0x4000).min(data.len())].to_vec();
            chunk.resize(0x4000, 0x88);
            sample_banks.push((b, chunk));
        }
        sample_at.insert(s.id.clone(), (2 * run[0], data.len()));
    }
    Some(ImageBanks { alloc, banks, bg_blocks, placed, sample_banks, sample_at, skipped_banks, icon_image, print_font })
}

/// The compiled scripts: thread entries and handlers, custom scripts, each scene's init.
struct Scripts {
    bodies: Vec<(String, Body)>,
    /// The scene each body belongs to (its own scripts and those compiled inside them),
    /// parallel to `bodies`; None for the rest.
    owners: Vec<Option<usize>>,
    customs: HashMap<String, Body>,
    scene_init: Vec<Option<String>>,
}

fn scripts(p: &Project, sy: &Symbols, sv: &SaveLayout, names: &Names, launch_sprites: HashMap<String, usize>, scene_size: &[(usize, usize)], r: &mut Report) -> Option<Scripts> {
    let (syms, nglobal) = (&sy.syms, sy.nglobal);
    let (save, pass, pass_bytes) = (&sv.save, &sv.pass, sv.pass_bytes);
    let mut g = Gen::new(syms);
    g.anims = names.anims.clone();
    g.signals = names.signals.clone();
    g.player_sprite = p.player_sprite.clone();
    for s in &p.sprites {
        g.sprite_anims.insert(s.id.clone(), s.anims.iter().map(|a| a.name.clone()).collect());
        g.sprite_boxes.insert(s.id.clone(), (s.hitbox.2, s.hitbox.3));
    }
    for s in &p.scenes {
        for a in &s.actors {
            g.actor_sprites.insert(a.id.clone(), a.sprite.clone());
        }
    }
    g.launch_sprites = launch_sprites;
    g.collectables = p.kinds.clone();
    for (i, (s, (w, h))) in p.scenes.iter().zip(scene_size).enumerate() {
        g.rooms.insert(s.id.clone(), i as u8);
        g.room_cells.insert(s.id.clone(), (*w as i32 / 8, *h as i32 / 8));
    }
    for o in &p.objects {
        let (hx, hy, ..) = p.sprites.iter().find(|s| s.id == o.sprite).map_or((0, 0, 1, 1), |s| s.hitbox);
        g.object_hitbox.insert(o.id.clone(), (hx, hy));
    }
    // The inventory's menu: laid out for as many of the longest name as it holds.
    let inv = &p.inventory;
    let mut longest = String::new();
    for o in p.objects.iter().filter(|o| o.carry) {
        match script::layout_width(&o.name, 1, usize::MAX) {
            Ok((b, ids)) if b.len() <= 15 && ids.is_empty() => {
                if b.len() > longest.len() {
                    longest = o.name.clone();
                }
            }
            Ok(_) => r.error("project.json", format!("object \"{}\": a name carried shows in the inventory's menu, so it is at most 15 characters, without values", o.id)),
            Err(e) => r.error("project.json", format!("object \"{}\": its name: {e}", o.id)),
        }
    }
    if p.objects.iter().any(|o| o.carry) {
        let texts = vec![longest.as_str(); inv.size as usize];
        match script::menu_place(&texts, inv.column.map(usize::from), inv.row as usize, inv.two, 1) {
            Ok(l) => g.inventory_menu = [l.column as u8, l.column2 as u8, l.row as u8, l.two as u8],
            Err(e) => r.error("project.json", format!("inventory: {e}")),
        }
    }
    g.no_room_text = inv.no_room_text.clone();
    g.saves = !save.is_empty();
    g.levels = p.levels.len();
    g.password = (!pass.is_empty()).then(|| (pass_bytes, password::chars_for(pass_bytes)));
    let mut bodies: Vec<(String, Body)> = vec![];
    let mut customs: HashMap<String, Body> = HashMap::new();
    let mut entries: Vec<(String, String)> = vec![]; // (file, label) of thread entry bodies
    let fail = |r: &mut Report, e: Diag| r.errors.push(e);
    for c in &p.customs {
        let cx = Ctx { scene: None, actor: None, custom: Some((&c.id, c.params.len())) };
        match g.compile(&cx, &format!("g_scr_{}", c.id), &[], Some(&c.body), End::Ret) {
            Ok(b) => {
                customs.insert(c.id.clone(), b);
            }
            Err(e) => fail(r, e),
        }
    }
    g.use_text = inv.use_text.clone();
    // Using objects (object.use): each Use table entry's script is a custom script of its
    // own (`_use_<object>_<n>`), in its scene's context when it's on an actor or a trigger;
    // each object's table is `_use_<object>`, and `_use_any` picks the table of the object
    // last used in the inventory.
    let syn = |events: String| project::Script { file: "project.json".into(), path: "objects".into(), events: json::parse(&events).expect("a generated script parses") };
    for o in &p.objects {
        let mut rows = vec![];
        for (n, u) in o.uses.iter().enumerate() {
            let what = format!("object \"{}\", use {}", o.id, n + 1);
            let (on, scene) = match &u.on {
                project::UseOn::Anywhere => (None, None),
                project::UseOn::Actor(a) => match p.scenes.iter().enumerate().find_map(|(i, s)| s.actors.iter().position(|x| &x.id == a).map(|k| (i, s, k))) {
                    Some((i, s, k)) => (Some((i as u8, 0, k as u8 + 1)), Some(s.id.as_str())),
                    None => {
                        r.error("project.json", format!("{what}: there is no actor \"{a}\""));
                        continue;
                    }
                },
                project::UseOn::Trigger(t) => match p.scenes.iter().enumerate().find_map(|(i, s)| s.triggers.iter().position(|x| &x.id == t).map(|k| (i, s, k))) {
                    Some((i, s, k)) => (Some((i as u8, 1, k as u8)), Some(s.id.as_str())),
                    None => {
                        r.error("project.json", format!("{what}: there is no trigger \"{t}\""));
                        continue;
                    }
                },
            };
            let swap = match &u.then {
                project::UseThen::Swap(other) => match syms.get(other) {
                    Some(Sym::Object(k)) => Some(*k),
                    _ => {
                        r.error("project.json", format!("{what}: \"{other}\" to swap it for is not an object"));
                        continue;
                    }
                },
                _ => None,
            };
            let call = match &u.script {
                Some(sc) => {
                    let id = format!("_use_{}_{n}", o.id);
                    let cx = Ctx { scene, actor: None, custom: None };
                    match g.compile(&cx, &format!("g_scr_{id}"), &[], Some(sc), End::Ret) {
                        Ok(b) => {
                            customs.insert(id.clone(), b);
                        }
                        Err(e) => fail(r, e),
                    }
                    Some(id)
                }
                None => None,
            };
            rows.push(script::UseRow { on, call, take: matches!(u.then, project::UseThen::Take | project::UseThen::Swap(_)), swap });
        }
        g.use_tables.insert(o.id.clone(), rows);
    }
    if !p.objects.is_empty() {
        let cx = Ctx { scene: None, actor: None, custom: None };
        for o in &p.objects {
            let id = format!("_use_{}", o.id);
            let table = syn(format!(r#"[{{ "id": "g_ut_{}", "type": "object.use_table", "object": "{}" }}]"#, o.id, o.id));
            match g.compile(&cx, &format!("g_scr_{id}"), &[], Some(&table), End::Ret) {
                Ok(b) => {
                    customs.insert(id, b);
                }
                Err(e) => fail(r, e),
            }
        }
        let any = syn(r#"[{ "id": "g_ut__any", "type": "object.use_any" }]"#.into());
        match g.compile(&cx, "g_scr__use_any", &[], Some(&any), End::Ret) {
            Ok(b) => {
                customs.insert("_use_any".into(), b);
            }
            Err(e) => fail(r, e),
        }
    }
    let mut scene_init: Vec<Option<String>> = vec![];
    let mut owners: Vec<Option<usize>> = vec![];
    for (si, s) in p.scenes.iter().enumerate() {
        scene_init.push(scene_scripts(&mut g, s, nglobal, &mut bodies, &mut entries, r));
        owners.resize(bodies.len(), Some(si));
    }
    // Scripts compiled inside others (input.attach's) are thread entries of their own, and
    // belong to the scene whose file they are in.
    for (label, file, b) in std::mem::take(&mut g.inner) {
        bodies.push((label.clone(), b));
        owners.push(p.scenes.iter().position(|s| s.file == file));
        entries.push((file, label));
    }
    // Each object carried has a pick-up script, its actor's talk script (the talk button,
    // facing it): into the hands, or with them full, a word or a swap.
    for o in p.objects.iter().filter(|o| o.carry) {
        let label = format!("g_pick_{}", o.id);
        let (id, size) = (&o.id, inv.size);
        let full = format!(r#"{{ "op": ">=", "args": [{{ "engine": "carried" }}, {size}] }}"#);
        let carry = format!(r#"{{ "id": "g_pk_{id}_c", "type": "object.carry", "object": "{id}" }}"#);
        let text = |t: &str| format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"));
        let events = if inv.swap {
            format!(
                r#"[{{ "id": "g_pk_{id}_s", "type": "control.if", "condition": {full}, "then": [
                     {{ "id": "g_pk_{id}_m", "type": "inventory.open" }},
                     {{ "id": "g_pk_{id}_u", "type": "control.if", "condition": {{ "op": "<", "args": [{{ "engine": "choice" }}, 8] }}, "then": [
                       {{ "id": "g_pk_{id}_d", "type": "object.drop", "object": "$used" }} ] }} ] }},
                   {{ "id": "g_pk_{id}_t", "type": "control.if", "condition": {{ "op": "not", "args": [{full}] }}, "then": [ {carry} ] }}]"#
            )
        } else {
            format!(
                r#"[{{ "id": "g_pk_{id}_s", "type": "control.if", "condition": {full},
                     "then": [{{ "id": "g_pk_{id}_f", "type": "text.show", "pages": [{}] }}], "else": [ {carry} ] }}]"#,
                text(&inv.full_text)
            )
        };
        let script = project::Script { file: "project.json".into(), path: format!("objects.{id}"), events: json::parse(&events).expect("a pick-up script parses") };
        let cx = Ctx { scene: None, actor: None, custom: None };
        match g.compile(&cx, &label, &[], Some(&script), End::Stop) {
            Ok(b) => {
                bodies.push((label.clone(), b));
                owners.push(None);
                entries.push(("project.json".into(), label));
            }
            Err(e) => fail(r, e),
        }
    }
    check_stack_depth(&bodies, &customs, &entries, r);
    r.warnings.append(&mut g.warnings);
    if !r.errors.is_empty() {
        return None;
    }
    Some(Scripts { bodies, owners, customs, scene_init })
}

/// One scene's scripts: its actors', triggers', touch regions' and its own, and its init
/// script, which also sets its variables and starts its threads (its label, if it has one).
fn scene_scripts(g: &mut Gen, s: &project::Scene, nglobal: usize, bodies: &mut Vec<(String, Body)>, entries: &mut Vec<(String, String)>, r: &mut Report) -> Option<String> {
    let fail = |r: &mut Report, e: Diag| r.errors.push(e);
    let mut threads = 1;
    let mut pro: Vec<String> = vec![];
    for (i, (_, v)) in s.vars.iter().enumerate() {
        pro.push(format!("OP_PUSH, w:{}", hex_word(*v)));
        pro.push(format!("OP_STORE, {}", nglobal + i));
    }
    for (i, a) in s.actors.iter().enumerate() {
        let index = i + 1;
        let cx = Ctx { scene: Some(&s.id), actor: Some(&a.id), custom: None };
        if a.init.is_some() || a.vars.iter().any(|(_, v)| *v != 0) {
            let label = format!("g_ai_{}", a.id);
            let resets: Vec<String> = a
                .vars
                .iter()
                .enumerate()
                .filter(|(_, (_, v))| *v != 0)
                .flat_map(|(n, (_, v))| [format!("OP_PUSH, w:{}", hex_word(*v)), format!("OP_STOREL, {n}")])
                .collect();
            let resets: Vec<&str> = resets.iter().map(String::as_str).collect();
            match g.compile(&cx, &label, &resets, a.init.as_ref(), End::Stop) {
                Ok(b) => bodies.push((label.clone(), b)),
                Err(e) => fail(r, e),
            }
            pro.push(format!("OP_STARTA, {index}, w:{label}"));
            entries.push((s.file.clone(), label));
            threads += 1;
        }
        if let Some(u) = &a.update {
            let label = format!("g_au_{}", a.id);
            match g.compile(&cx, &label, &[], Some(u), End::EveryTick) {
                Ok(b) => bodies.push((label.clone(), b)),
                Err(e) => fail(r, e),
            }
            pro.push(format!("OP_STARTA, {index}, w:{label}"));
            entries.push((s.file.clone(), label));
            threads += 1;
        }
        if let Some((d, ticks)) = a.palette {
            pro.push(format!("OP_APAL, {index}, ${d:02X}, {ticks}"));
        }
        if let Some(e) = &a.anim_end {
            let label = format!("g_ae_{}", a.id);
            match g.compile(&cx, &label, &[], Some(e), End::Stop) {
                Ok(b) => bodies.push((label.clone(), b)),
                Err(e) => fail(r, e),
            }
            pro.push(format!("OP_AEND, {index}, w:{label}"));
            entries.push((s.file.clone(), label));
        }
        if let Some(i) = &a.interact {
            let label = format!("g_talk_{}", a.id);
            match g.compile(&cx, &label, &["OP_LOCK"], Some(i), End::Stop) {
                Ok(b) => bodies.push((label.clone(), b)),
                Err(e) => fail(r, e),
            }
            entries.push((s.file.clone(), label));
        }
        if a.movement != MoveKind::Static {
            pro.push(format!("OP_AMOVET, {index}, {}, w:{}, {}", a.movement as u8, hex_word(a.speed as i32), a.width));
        } else if a.speed != 0 {
            pro.push(format!("OP_ASPEED, {index}, w:{}", hex_word(a.speed as i32)));
        }
        let hit = match &a.hit {
            Some(h) => {
                let label = format!("g_hit_{}", a.id);
                match g.compile(&cx, &label, &[], Some(h), End::Stop) {
                    Ok(b) => bodies.push((label.clone(), b)),
                    Err(e) => fail(r, e),
                }
                entries.push((s.file.clone(), label.clone()));
                Some(label)
            }
            None => None,
        };
        let stomped = match &a.stomped {
            Some(sc) => {
                let label = format!("g_stomp_{}", a.id);
                match g.compile(&cx, &label, &[], Some(sc), End::Stop) {
                    Ok(b) => bodies.push((label.clone(), b)),
                    Err(e) => fail(r, e),
                }
                entries.push((s.file.clone(), label.clone()));
                Some(label)
            }
            None => None,
        };
        if hit.is_some() || a.group != 0 || stomped.is_some() {
            let mask = if hit.is_some() { a.hit_by } else { 0 };
            pro.push(format!("OP_AHIT, {index}, {}, {mask}, w:{}, w:{}", a.group, hit.as_deref().unwrap_or("0"), stomped.as_deref().unwrap_or("0")));
        }
    }
    let cx = Ctx { scene: Some(&s.id), actor: None, custom: None };
    if let Some(h) = &s.player_hit {
        let label = format!("g_ph_{}", s.id);
        match g.compile(&cx, &label, &[], Some(h), End::Stop) {
            Ok(b) => bodies.push((label.clone(), b)),
            Err(e) => fail(r, e),
        }
        entries.push((s.file.clone(), label.clone()));
        pro.push(format!("OP_AHIT, 0, {}, {}, w:{label}, w:0", project::GROUP_PLAYER, s.player_hit_by));
    }
    if let Some(u) = &s.update {
        let label = format!("g_su_{}", s.id);
        match g.compile(&cx, &label, &[], Some(u), End::EveryTick) {
            Ok(b) => bodies.push((label.clone(), b)),
            Err(e) => fail(r, e),
        }
        pro.push(format!("OP_START, w:{label}"));
        entries.push((s.file.clone(), label));
        threads += 1;
    }
    for t in &s.triggers {
        for (slot, tag) in [(&t.enter, "te"), (&t.leave, "tl")] {
            if let Some(sc) = slot {
                let label = format!("g_{tag}_{}", t.id);
                match g.compile(&cx, &label, &[], Some(sc), End::Stop) {
                    Ok(b) => bodies.push((label.clone(), b)),
                    Err(e) => fail(r, e),
                }
                entries.push((s.file.clone(), label));
            }
        }
    }
    let taps = s.touch_regions.iter().filter_map(|t| t.tap.as_ref().map(|sc| (format!("g_tap_{}", t.id), sc)));
    let lets = s.touch_regions.iter().filter_map(|t| t.release.as_ref().map(|sc| (format!("g_tlg_{}", t.id), sc)));
    let own = s.touch.as_ref().map(|sc| (format!("g_st_{}", s.id), sc)).into_iter().chain(s.release.as_ref().map(|sc| (format!("g_slg_{}", s.id), sc)));
    for (label, sc) in taps.chain(lets).chain(own) {
        match g.compile(&cx, &label, &[], Some(sc), End::Stop) {
            Ok(b) => bodies.push((label.clone(), b)),
            Err(e) => fail(r, e),
        }
        entries.push((s.file.clone(), label));
    }
    if threads > engine::ram::MAX_THREADS {
        r.error(&s.file, format!("{threads} scripts run at the start of the scene; the engine runs {}", engine::ram::MAX_THREADS));
    }
    if s.init.is_some() || s.show_name.is_some() || !pro.is_empty() {
        let label = format!("g_si_{}", s.id);
        let pro: Vec<&str> = pro.iter().map(String::as_str).collect();
        match g.compile_after(&cx, &label, &pro, s.show_name.as_ref(), s.init.as_ref(), End::Stop) {
            Ok(b) => bodies.push((label.clone(), b)),
            Err(e) => fail(r, e),
        }
        entries.push((s.file.clone(), label.clone()));
        Some(label)
    } else {
        None
    }
}

/// Each thread entry's stack depth, following calls into custom scripts, within a thread's stack.
fn check_stack_depth(bodies: &[(String, Body)], customs: &HashMap<String, Body>, entries: &[(String, String)], r: &mut Report) {
    fn total(id: &str, customs: &HashMap<String, Body>, seen: &mut Vec<String>) -> Result<i32, String> {
        if seen.iter().any(|s| s == id) {
            return Err(format!("script \"{id}\" calls itself (through {})", seen.join(" -> ")));
        }
        let Some(b) = customs.get(id) else { return Ok(0) };
        seen.push(id.to_owned());
        let mut m = b.max + 2; // its frame: the return address and the caller's bank
        for (d, callee) in &b.calls {
            m = m.max(d + 1 + total(callee, customs, seen)?);
        }
        seen.pop();
        Ok(m)
    }
    let depth_limit = engine::ram::STACK_DEPTH as i32;
    for (file, label) in entries {
        let Some((_, b)) = bodies.iter().find(|(l, _)| l == label) else { continue }; // it failed
        let mut m = b.max;
        for (d, callee) in &b.calls {
            match total(callee, customs, &mut vec![]) {
                Ok(t) => m = m.max(d + t),
                Err(e) => r.error(file, e),
            }
        }
        if m > depth_limit {
            r.error(file, format!("{label} needs {m} stack entries; a script thread has {depth_limit}"));
        }
    }
}

/// Each scene's size, collision and actor records.
struct World {
    scene_bg: Vec<String>,
    scene_size: Vec<(usize, usize)>,
    scene_grid: Vec<Vec<u8>>,
    scene_actors: Vec<Vec<ActorRec>>,
}

/// Scene data, a collision grid, a script or a sound's data: what goes in a data bank.
struct Chunk {
    lines: Vec<String>,
    size: usize,
    what: String,
}

/// The source up to `g_end`: the engine and the tables in its banks ($20-$21), with a far
/// pointer for each chunk, and the chunks for the data banks.
#[allow(clippy::too_many_arguments)]
fn engine_tables(p: &Project, sy: &Symbols, names: &Names, g_launch: &HashMap<String, usize>, w: &World, sc: &Scripts, t: &Tables, ib: &ImageBanks, r: &mut Report) -> (String, Vec<Chunk>) {
    let sprite = |id: &str| p.sprites.iter().find(|s| s.id == id);
    let syms = &sy.syms;
    let scene_grid = &w.scene_grid;
    let (bodies, owners, customs, scene_init) = (&sc.bodies, &sc.owners, &sc.customs, &sc.scene_init);
    let (bg_blocks, placed, sample_at, print_font) = (&ib.bg_blocks, &ib.placed, &ib.sample_at, ib.print_font);
    let mut s = String::new();
    let mut line = |l: &str| {
        s.push_str(l);
        s.push('\n');
    };
    line(&format!("; {} (generated by gc-studio from the project files: don't edit)", p.title));
    line(&format!("        .title {}", script::db_string(p.title.as_bytes()).trim_start().trim_start_matches(".db ")));
    line(&format!("        .program_id ${:04X}", p.program_id));
    if let Some(c) = p.chip {
        line(&format!("        .chip {c}"));
    }
    line("        .include \"ram.s\"");
    line("        .bank $20");
    line("        .org $4020");
    line("        .include \"engine.s\"");
    line("engine_end:");
    line("");
    line(&format!("PLAYER_SPEED = ${:04X}", p.player_speed));
    // Platformer physics (engine.s, move_platform) and the animations it plays (0: idle).
    let pf = &p.platform;
    line(&format!("GRAVITY = ${:04X}", pf.gravity));
    line(&format!("JUMP_VY = ${:04X}", pf.jump_speed().wrapping_neg()));
    line(&format!("MAX_FALL = ${:04X}", pf.max_fall));
    for name in PLATFORM_ANIMS {
        line(&format!("ANIM_{} = {}", name.to_uppercase(), names.anims.get(name).copied().unwrap_or(0)));
    }
    // Running (motion.s, move_platform): its button in pad2 (0: none), speed and animation.
    line(&format!("RUN_MASK = {}", pf.run_button));
    line(&format!("RUN_SPEED = ${:04X}", pf.run_speed));
    match names.anims.get("run") {
        Some(n) => line(&format!("ANIM_RUN = {n}")),
        None => line("ANIM_RUN = ANIM_WALK"),
    }
    // The fixed jump (motion.s, move_platform) and the animation it rolls with.
    line(&format!("JUMP_FIXED = {}", pf.jump_fixed as u8));
    match names.anims.get("roll") {
        Some(n) => line(&format!("ANIM_ROLL = {n}")),
        None => line("ANIM_ROLL = ANIM_JUMP"),
    }
    // A shmup player's shot (engine.s, fire); SHOT_SPRITE $FF: none.
    match &p.shot {
        Some(sh) => {
            line(&format!("SHOT_SPRITE = {}", g_launch.get(&sh.sprite).copied().unwrap_or(0)));
            line(&format!("SHOT_DIR = {}", sh.dir));
            line(&format!("SHOT_SPEED = ${:04X}", sh.speed));
            line(&format!("SHOT_GROUP = {}", sh.group));
            line(&format!("SHOT_COOLDOWN = {}", sh.cooldown));
        }
        None => {
            line("SHOT_SPRITE = $FF");
            line("SHOT_DIR = DIR_UP");
            line("SHOT_SPEED = $0100");
            line("SHOT_GROUP = GROUP_1");
            line("SHOT_COOLDOWN = 1");
        }
    }
    line(&format!("start_scene = g_sc_{}", p.start_scene));
    // Initial values: the variables (words), then the flags (bits), up to the last non-zero byte.
    let mut init = vec![0u8; 2 * engine::ram::MAX_VARS + engine::ram::MAX_FLAGS / 8];
    for v in &p.vars {
        match syms[&v.id] {
            Sym::Global(i) => init[2 * i as usize..][..2].copy_from_slice(&(v.initial as i16).to_be_bytes()),
            Sym::Flag(i) if v.initial != 0 => init[2 * engine::ram::MAX_VARS + i as usize / 8] |= 1 << (i % 8),
            _ => {}
        }
    }
    let init_len = init.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
    line("var_init:");
    for chunk in init[..init_len].chunks(16) {
        line(&format!("        .db {}", chunk.iter().map(u8::to_string).collect::<Vec<_>>().join(", ")));
    }
    line(&format!("VAR_INIT_LEN = {init_len}"));
    line("");
    // Collision grids, shared when equal.
    // Collision grids, shared when their bytes are equal (each scene reads its own width).
    let mut grids: Vec<&Vec<u8>> = vec![];
    for g in scene_grid {
        if !grids.contains(&g) {
            grids.push(g);
        }
    }
    // Scene data, collision grids and scripts go in data banks (below); the engine's banks
    // keep a far pointer to each (engine/ram.s, farptr).
    let mut chunks: Vec<Chunk> = vec![];
    let local = scene_local(p, bodies, owners, customs, scene_init, w);
    for (si, sc) in p.scenes.iter().enumerate() {
        line(&format!("g_sc_{}: farptr g_scd_{}", sc.id, sc.id));
        chunks.push(scene_chunk(sc, si, w, bg_blocks, &grids, scene_init, &local[si], r));
    }
    for (i, grid) in grids.iter().enumerate() {
        let mut lines = vec![format!("g_grid_{i}:")];
        for row in grid.chunks(project::GRID_W) {
            lines.push(format!("        .db {}", row.iter().map(u8::to_string).collect::<Vec<_>>().join(", ")));
        }
        chunks.push(Chunk { lines, size: grid.len(), what: "a collision grid".into() });
    }
    // Scripts: each body with its strings, behind a far pointer with the body's own label.
    let customs_sorted: BTreeMap<&String, &Body> = customs.iter().collect();
    let all_bodies: Vec<(String, &Body)> = bodies
        .iter()
        .map(|(l, b)| (l.clone(), b))
        .chain(customs_sorted.into_iter().map(|(id, b)| (format!("g_scr_{id}"), b)))
        .collect();
    let is_local: HashSet<&String> = local.iter().flatten().collect();
    for (label, b) in &all_bodies {
        if !is_local.contains(label) {
            line(&format!("{label}: farptr {label}__b"));
        }
        let mut lines = vec![format!("{label}__b:")];
        // The body starts with its label, which the far pointer now has.
        lines.extend(b.lines.iter().skip(1).map(|l| fix_prologue(l)));
        lines.extend(b.data.iter().cloned());
        chunks.push(Chunk { lines, size: b.size, what: format!("script {label}") });
    }
    line("");
    line(&format!(
        "sprites: .dw {}",
        (0..t.sprites.len()).map(|i| format!("g_spr_{i}")).collect::<Vec<_>>().join(", ")
    ));
    for (i, (w, h, ox, oy, slots)) in t.sprites.iter().enumerate() {
        line(&format!("g_spr_{i}: .db {w}, {h}, {ox}, {oy}, {}", slots.len()));
        for (n, recs) in slots {
            line(&format!("        .db {n}"));
            line(&format!("        .dw {}", recs.iter().map(|a| format!("g_anim_{a}")).collect::<Vec<_>>().join(", ")));
        }
    }
    for (i, (flags, then, steps)) in t.anims.iter().enumerate() {
        // Each step: its frame (a word, high byte first), then its ticks.
        let st: Vec<String> = steps.iter().map(|(f, d, _)| format!("{}, {}, {d}", f >> 8, f & 255)).collect();
        line(&format!("g_anim_{i}: .db {flags}, {}, ${then:02X}, {}", steps.len(), st.join(", ")));
        if flags & AF_EVENTS != 0 {
            line(&format!("        .db {}", steps.iter().map(|s| s.2.to_string()).collect::<Vec<_>>().join(", ")));
        }
    }
    line(&format!(
        "frame_events: {}",
        if t.fevents.is_empty() {
            String::new()
        } else {
            format!(".dw {}", (0..t.fevents.len()).map(|i| format!("g_fe_{i}")).collect::<Vec<_>>().join(", "))
        }
    ));
    for (i, l) in t.fevents.iter().enumerate() {
        line(&format!("g_fe_{i}:"));
        for x in l {
            line(x);
        }
    }
    // Songs and effects: their data in a data bank, behind a far pointer (engine/sound.s).
    for s in &p.sounds {
        let label = s.label();
        line(&format!("{label}: farptr {label}__d"));
        let lines = s.asm(sample_at.get(&s.id).copied());
        let size = lines.iter().map(|l| data_bytes(l)).sum();
        chunks.push(Chunk { lines, size, what: format!("{} \"{}\"", if s.effect.is_some() { "sound effect" } else { "music" }, s.id) });
    }
    let pf = placed[print_font].as_ref().unwrap();
    line(&format!("PT_FONT_BANK = ${:02X}", pf.bank));
    line(&format!("PT_FONT_X = {}", pf.x));
    line(&format!("PT_FONT_Y = {}", pf.y));
    line("frames:");
    for &(img, dx, dy) in &t.frames {
        let pl = placed[img].as_ref().unwrap();
        let px = &t.images[img];
        line(&format!("        .db ${:02X}, {}, {}, {}, {}, {dx}, {dy}, 0", pl.bank, pl.x, pl.y, px.w, px.h));
    }
    // The level list (op_level): the count, then per entry the scene, the player's hitbox x
    // and y, and a facing ($FF: keep); entry 0 is where level.next goes after the last.
    let start = project::Arrival { scene: p.start_scene.clone(), at: Some(p.start), dir: Some(p.start_dir) };
    let (hx, hy, ..) = sprite(&p.player_sprite).map_or((0, 0, 1, 1), |s| s.hitbox);
    line("g_levels:");
    line(&format!("        .db {}", p.levels.len()));
    for a in std::iter::once(p.after_levels.as_ref().unwrap_or(&start)).chain(&p.levels) {
        let (x, y) = a.at.unwrap_or((0, 0));
        let d = a.dir.map_or("$FF".to_owned(), |d| (d as u8).to_string());
        line(&format!("        .dw g_sc_{}, {}, {}", a.scene, (x + hx) as u16, (y + hy) as u16));
        line(&format!("        .db {d}"));
    }
    line("");
    line("g_end:");
    (s, chunks)
}

/// A scene's data (engine/ram.s): its size, background blocks, collision, init script,
/// triggers, actor records and touch regions.
/// Per scene, the scripts whose far pointers go in its data rather than the engine's banks:
/// its own, which nothing outside the scene names. The engine copies a scene's data to
/// `scene_ram` as the scene starts and forgets every thread, actor and button script of the
/// one before, so while anything can start them their far pointers are there; the engine's
/// banks keep three bytes a scene however many scripts it has.
fn scene_local(p: &Project, bodies: &[(String, Body)], owners: &[Option<usize>], customs: &HashMap<String, Body>, scene_init: &[Option<String>], w: &World) -> Vec<Vec<String>> {
    // Where each label is named: a scene (its bodies and its data's script references) or
    // a custom script (None). The engine's banks name only scenes and custom scripts.
    let mut named: HashMap<&str, HashSet<Option<usize>>> = HashMap::new();
    let body_index: HashMap<&str, usize> = bodies.iter().enumerate().map(|(i, (l, _))| (l.as_str(), i)).collect();
    let mut scan = |text: &str, place: Option<usize>| {
        for tok in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
            if let Some(&i) = body_index.get(tok) {
                named.entry(bodies[i].0.as_str()).or_default().insert(place);
            }
        }
    };
    for ((label, b), owner) in bodies.iter().zip(owners) {
        for l in b.lines.iter().chain(&b.data) {
            // A body's own label (its first line) isn't a reference.
            if l.trim_end_matches(':') != label {
                scan(l, *owner);
            }
        }
    }
    for b in customs.values() {
        for l in b.lines.iter().chain(&b.data) {
            scan(l, None);
        }
    }
    for (si, sc) in p.scenes.iter().enumerate() {
        // The scripts its data names (scene_chunk).
        let mut refs: Vec<String> = scene_init[si].iter().cloned().collect();
        refs.extend(sc.triggers.iter().flat_map(|t| [format!("g_te_{}", t.id), format!("g_tl_{}", t.id)]));
        refs.extend(w.scene_actors[si].iter().filter_map(|a| a.talk.clone()));
        refs.extend([format!("g_st_{}", sc.id), format!("g_slg_{}", sc.id)]);
        refs.extend(sc.touch_regions.iter().flat_map(|t| [format!("g_tap_{}", t.id), format!("g_tlg_{}", t.id)]));
        for r in &refs {
            scan(r, Some(si));
        }
    }
    let mut local = vec![vec![]; p.scenes.len()];
    for ((label, _), owner) in bodies.iter().zip(owners) {
        if let Some(si) = *owner
            && named.get(label.as_str()).is_none_or(|places| places.iter().all(|&pl| pl == Some(si)))
        {
            local[si].push(label.clone());
        }
    }
    local
}

#[allow(clippy::too_many_arguments)]
fn scene_chunk(sc: &project::Scene, si: usize, w: &World, bg_blocks: &HashMap<String, (usize, Vec<u8>)>, grids: &[&Vec<u8>], scene_init: &[Option<String>], local: &[String], r: &mut Report) -> Chunk {
    let (scene_size, scene_grid, scene_actors) = (&w.scene_size, &w.scene_grid, &w.scene_actors);
    let mut l: Vec<String> = vec![];
    let mut n = 0usize;
    let db = |l: &mut Vec<String>, n: &mut usize, bytes: usize, text: String| {
        *n += bytes;
        l.push(format!("        {text}"));
    };
    let (sw, sh) = scene_size[si];
    let (cols, blocks) = &bg_blocks[&w.scene_bg[si]];
    db(&mut l, &mut n, 4, format!(".dw {sw}, {sh}"));
    db(&mut l, &mut n, 1, format!(".db {si}"));
    db(&mut l, &mut n, 1 + blocks.len(), format!(".db {cols}, {}", blocks.iter().map(|b| format!("${b:02X}")).collect::<Vec<_>>().join(", ")));
    db(&mut l, &mut n, 3, format!("farptr g_grid_{}", grids.iter().position(|g| *g == &scene_grid[si]).unwrap()));
    db(&mut l, &mut n, 2, format!(".dw {}", scene_init[si].as_deref().unwrap_or("0")));
    db(&mut l, &mut n, 1, format!(".db {}", sc.triggers.len()));
    for tr in &sc.triggers {
        let (x, y, w, h) = tr.rect;
        let (x0, y0, x1, y1) = (x.max(0), y.max(0), (x + w).min(sw as i32), (y + h).min(sh as i32));
        if x1 <= x0 || y1 <= y0 {
            r.error(&sc.file, format!("trigger \"{}\" is off the screen", tr.id));
            continue;
        }
        let enter = tr.enter.as_ref().map_or("0".into(), |_| format!("g_te_{}", tr.id));
        let leave = tr.leave.as_ref().map_or("0".into(), |_| format!("g_tl_{}", tr.id));
        db(&mut l, &mut n, 8, format!(".dw {x0}, {y0}, {}, {}", x1 - x0, y1 - y0));
        db(&mut l, &mut n, 4, format!(".dw {enter}, {leave}"));
    }
    let recs = &scene_actors[si];
    db(&mut l, &mut n, 1, format!(".db {}", recs.len()));
    for a in recs {
        db(&mut l, &mut n, 2, format!(".db {}, {}", a.flags, a.sprite));
        db(&mut l, &mut n, 4, format!(".dw {}, {}", a.x, a.y));
        db(&mut l, &mut n, 1, format!(".db {}", a.dir as u8));
        db(&mut l, &mut n, 2, format!(".dw {}", a.talk.as_deref().unwrap_or("0")));
    }
    // Touch: the scene's scripts for a tap and a let-go outside the regions, then the regions
    // (each with its tap and let-go scripts).
    let word = |s: &Option<project::Script>, label: String| if s.is_some() { label } else { "0".into() };
    db(&mut l, &mut n, 4, format!(".dw {}, {}", word(&sc.touch, format!("g_st_{}", sc.id)), word(&sc.release, format!("g_slg_{}", sc.id))));
    db(&mut l, &mut n, 1, format!(".db {}", sc.touch_regions.len()));
    for t in &sc.touch_regions {
        db(&mut l, &mut n, 4, format!(".db {}, {}, {}, {}", t.col, t.row, t.cols, t.rows));
        db(&mut l, &mut n, 4, format!(".dw {}, {}", word(&t.tap, format!("g_tap_{}", t.id)), word(&t.release, format!("g_tlg_{}", t.id))));
    }
    // The far pointers of its own scripts (scene_local), at scene_ram once it starts.
    for label in local {
        l.push(format!("{label} = scene_ram + {n}"));
        db(&mut l, &mut n, 3, format!("farptr {label}__b"));
    }
    if n > SCENE_MAX {
        r.error(&sc.file, format!("the scene's data takes {n} bytes; the engine copies at most {SCENE_MAX}"));
    }
        let mut lines = vec![format!("g_scd_{}:", sc.id), format!("        .dw {n}")];
    lines.extend(l);
    Chunk { lines, size: n + 2, what: format!("scene \"{}\"", sc.id) }
}

/// How many data banks there are, and image banks taken for them and the overlay banks.
struct DataBanks {
    count: usize,
    image_banks: usize,
}

/// The rest of the source: the chunks packed into data banks, the text, motion and save
/// banks (with the save and password tables), the image and sample banks.
fn banks_and_data(p: &Project, mut s: String, chunks: Vec<Chunk>, sv: &SaveLayout, objects: &[(usize, &str, usize, i32, i32, i32)], ib: &mut ImageBanks, r: &mut Report) -> Option<(String, DataBanks)> {
    let mut line = |l: &str| {
        s.push_str(l);
        s.push('\n');
    };
    let (save, pass) = (&sv.save, &sv.pass);
    let (banks, sample_banks) = (&ib.banks, &ib.sample_banks);
    let alloc = &mut ib.alloc;
    let mut new_bank = || alloc.take();
    // Pack the chunks into 8 KiB memory banks, first fit, taking image banks (two memory banks
    // each) from the same pool as the pictures.
    let mut data_banks: Vec<(u8, usize, Vec<String>)> = vec![];
    let mut data_image_banks = 0;
    // The text bank (engine/text.s, with menu.s), the motion bank (engine/motion.s) and the
    // save bank (engine/save.s, with the save and password tables): the engine's code that
    // runs at $6000 through MMU3. The first two are the halves of an image bank; the save
    // bank is half of another, whose other half is the first data bank's.
    let (Some(b), Some(b2)) = (new_bank(), new_bank()) else {
        r.error("", "the engine's banks don't fit in a 2 MiB cart".into());
        return None;
    };
    data_image_banks += 2;
    let mut spare: Option<u8> = Some(2 * b2 + 1);
    let text_bank = 2 * b;
    let motion_bank = 2 * b + 1;
    let save_bank = 2 * b2;
    for c in chunks {
        if c.size > DATA_BANK_SIZE {
            r.error("", format!("{} takes {} bytes; a data bank holds {DATA_BANK_SIZE}", c.what, c.size));
            continue;
        }
        let i = match data_banks.iter().position(|(_, used, _)| used + c.size <= DATA_BANK_SIZE) {
            Some(i) => i,
            None => {
                let mb = match spare.take() {
                    Some(m) => m,
                    None => {
                        let Some(b) = new_bank() else {
                            r.error("", "the scripts and scenes don't fit in a 2 MiB cart".into());
                            return None;
                        };
                        data_image_banks += 1;
                        spare = Some(2 * b + 1);
                        2 * b
                    }
                };
                data_banks.push((mb, 0, vec![]));
                data_banks.len() - 1
            }
        };
        data_banks[i].1 += c.size;
        data_banks[i].2.extend(c.lines);
    }
    for (b, ..) in banks {
        line(&format!("        .bank ${:02X}", 2 * *b as usize));
        line("        .org $6000");
        line(&format!("g_img_{b:02X}: .incbin \"img_{b:02X}.bin\""));
    }
    for (b, _) in sample_banks {
        line(&format!("        .bank ${:02X}", 2 * *b as usize));
        line("        .org $6000");
        line(&format!("g_smp_{b:02X}: .incbin \"smp_{b:02X}.bin\""));
    }
    line(&format!("        .bank ${motion_bank:02X}"));
    line("        .org $6000");
    line("        .include \"motion.s\"");
    line(&format!("        .bank ${text_bank:02X}"));
    line("        .org $6000");
    line("        .include \"text.s\"");
    line(&format!("        .bank ${save_bank:02X}"));
    line("        .org $6000");
    line("        .include \"save.s\"");
    // The save table, read by save.s in the save bank, so it is there too.
    line("g_save:");
    line(&format!("        .dw ${:04X}", p.program_id));
    line(&format!("        .db {}, {}", p.save_version, save.len()));
    for (w, i, min) in save {
        line(&format!("        .db ${w:02X}"));
        line(&format!("        .dw {i}, ${:04X}", *min as u16));
    }
    // The password table: the same format (engine/save.s, PWSHOW and PWENTER).
    line("g_pass:");
    line(&format!("        .dw ${:04X}", p.program_id));
    line(&format!("        .db {}, {}", p.save_version, pass.len()));
    for (w, i, min) in pass {
        line(&format!("        .db ${w:02X}"));
        line(&format!("        .dw {i}, ${:04X}", *min as u16));
    }
    // The objects' table (engine/ram.s, GO_*), read by save.s in the save bank too.
    line("g_obj:");
    line(&format!("        .db {}", objects.len()));
    for ((sprite, flags, room, cx, cy, h), o) in objects.iter().zip(&p.objects) {
        // Its actor's talk script picks it up; its name is for the inventory's menu.
        let (pick, name) = if o.carry { (format!("g_pick_{}", o.id), format!("g_oname_{}", o.id)) } else { ("0".into(), "0".into()) };
        line(&format!("        .db {sprite}, {flags}, {room}, {cx}, {cy}"));
        line(&format!("        .dw {pick}, {name}"));
        line(&format!("        .db {h}"));
    }
    for o in p.objects.iter().filter(|o| o.carry) {
        let (mut bytes, _) = script::layout_width(&o.name, 1, usize::MAX).unwrap_or_default();
        bytes.push(0);
        line(&format!("g_oname_{}:", o.id));
        line(&script::db_string(&bytes));
    }
    for (mb, _, lines) in &data_banks {
        line(&format!("        .bank ${mb:02X}"));
        line("        .org $8000");
        for l in lines {
            line(l);
        }
    }
    if !r.errors.is_empty() {
        return None;
    }
    Some((s, DataBanks { count: data_banks.len(), image_banks: data_image_banks }))
}

/// Assemble the source with the engine and the banks' pictures and samples, pack the cart,
/// and say how much it takes.
#[allow(clippy::too_many_arguments)]
fn finish(p: &Project, s: String, sy: &Symbols, sv: &SaveLayout, t: &Tables, ib: &ImageBanks, data: DataBanks, r: &mut Report) -> Option<Build> {
    let (banks, sample_banks, placed) = (&ib.banks, &ib.sample_banks, &ib.placed);
    let (syms, nglobal, nflag, scene_var_max, save_bits) = (&sy.syms, sy.nglobal, sy.nflag, sy.scene_var_max, sv.save_bits);
    let (icon_image, skipped_banks, data_image_banks) = (ib.icon_image, ib.skipped_banks, data.image_banks);
    let mut bins: HashMap<String, Vec<u8>> =
        engine::assets().into_iter().map(|(n, b)| (n.to_owned(), b)).collect();
    for (b, _, sheet) in banks {
        bins.insert(format!("img_{b:02X}.bin"), sheet.to_bank());
    }
    for (b, data) in sample_banks {
        bins.insert(format!("smp_{b:02X}.bin"), data.clone());
    }
    let load = |name: &str| match engine::SOURCES.iter().find(|(n, _)| *n == name) {
        Some((_, text)) => Ok(text.as_bytes().to_vec()),
        None => bins.get(name).cloned().ok_or_else(|| "not found".to_owned()),
    };
    let out = match gc_asm::assemble("game.s", &s, &load) {
        Ok(o) => o,
        Err(errors) => {
            // Tables that run past the fixed banks' end fail here, before the check below.
            if errors.iter().any(|e| e.0.contains("outside the cart windows")) {
                r.error("", format!("the engine and the game's tables (sprites, animations, frames, variables) take more than {CODE_LIMIT} bytes"));
                return None;
            }
            for e in errors {
                r.error("game.s", format!("{e} (a compiler bug: please report it)"));
            }
            return None;
        }
    };
    let end = &lookup(&out, "g_end").expect("g_end is defined");
    let used = (end.bank.unwrap_or(0x22) as usize - 0x20) * 0x2000 + (end.value as usize & 0x1FFF) - 0x20;
    let engine_used = lookup(&out, "engine_end").map_or(0, |e| (e.bank.unwrap_or(0x20) as usize - 0x20) * 0x2000 + (e.value as usize & 0x1FFF) - 0x20);
    if end.bank.is_none_or(|b| b > 0x21) || (end.bank == Some(0x21) && end.value > 0x8000) {
        r.error("", format!("the engine and the game's tables (sprites, animations, frames, variables) take more than {CODE_LIMIT} bytes"));
        return None;
    }
    let icon = icon_image.and_then(|i| placed[i].as_ref()).map_or(gc_pack::Icon::None, |pl| gc_pack::Icon::Image {
        image_bank: pl.bank,
        x: pl.x as u8,
        y: pl.y as u8,
    });
    let rom = match cart::cart_with_icon(&out, icon) {
        Ok(rom) => rom,
        Err(e) => {
            r.error("", format!("can't pack the cart: {e}. Try another program id"));
            return None;
        }
    };
    let sym = cart::symbol_file(&out);
    let consts = out.symbols.iter().filter(|(_, s)| !s.label).map(|(n, s)| (n.clone(), s.value)).collect();
    let map = symbol_map(p, syms, &out, nglobal);
    let cart_banks = banks.len() + sample_banks.len() + skipped_banks + data_image_banks;
    let n = |count: usize, one: &str, many: &str| format!("{count} {}", if count == 1 { one } else { many });
    let summary = format!(
        "{}: {}, {} in {}, scripts and scenes in {}; engine and tables {used} of {CODE_LIMIT} bytes; {cart_banks} of {} cart banks; {} KiB cart",
        p.title,
        n(p.scenes.len(), "scene", "scenes"),
        n(t.frames.len(), "sprite frame", "sprite frames"),
        n(banks.len(), "image bank", "image banks"),
        n(data.count, "data bank", "data banks"),
        ib.alloc.limit(),
        rom.len() / 1024
    );
    let usage = Usage {
        code: used,
        code_limit: CODE_LIMIT,
        engine: engine_used,
        image_banks: cart_banks,
        image_bank_limit: ib.alloc.limit(),
        variables: nglobal + scene_var_max,
        variable_limit: engine::ram::MAX_VARS,
        flags: nflag,
        flag_limit: engine::ram::MAX_FLAGS,
        save_bits,
        save_bit_limit: SAVE_BITS,
    };
    Some(Build { rom, sym, map, source: s, consts, warnings: vec![], summary, usage, baked: vec![] })
}
