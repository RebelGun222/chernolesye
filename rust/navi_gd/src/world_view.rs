//! Мир в перспективе 3/4: пол, стены, тёмный лес вокруг, реквизит, персонажи — всё,
//! что «стоит», рисуется в порядке глубины (по Y ступней).

use godot::prelude::*;

use navi_core::animation::HitShape;
use navi_core::math::V2;
use navi_core::rig::{corpse_parts, enemy_parts, species, Placed, Tint};
use navi_core::hero_frames::HeroVisual;
use navi_core::rng::Rng;
use navi_core::room::{Room, ROOM_H, ROOM_W};
use navi_core::room_kit::{prop_def, Dir, FloorKind, HazardKind, PropKind, Tile, WallKind};
use navi_core::style::{palette, Rgb};
use navi_core::world::{enemy_def, enemy_strike_area, EffectKind, EnemyKind, EnemyState, GameState, PLAYER_RADIUS};

use crate::assets::Assets;
use crate::paint::*;

/// Освещение точки мира: (яркость, тёплая добавка).
pub fn light_at(s: &GameState, x: f32, y: f32, time: f32) -> (f32, Rgb) {
    let room = s.current_room();
    let mut bright = (s.floor.theme.light.ambient_strength * 1.5).max(0.52);
    let mut tint = Rgb(0.0, 0.0, 0.0);
    let flicker = 1.0 + 0.07 * (time * 9.0 + x * 1.7 + y * 0.9).sin();
    for p in &room.props {
        if let Some((c, r)) = prop_def(p.kind).light {
            let d = ((p.x as f32 + 0.5 - x).powi(2) + (p.y as f32 + 0.5 - y).powi(2)).sqrt();
            if d < r {
                let k = (1.0 - d / r).powi(2) * flicker;
                bright += k * 0.9;
                tint = Rgb(tint.0 + c.0 * k * 0.3, tint.1 + c.1 * k * 0.3, tint.2 + c.2 * k * 0.3);
            }
        }
    }
    for z in &s.zones {
        let d = z.pos.dist(V2::new(x, y));
        if d < z.radius * 1.6 {
            let c = z.element.color();
            let k = (1.0 - d / (z.radius * 1.6)) * 0.6;
            bright += k;
            tint = Rgb(tint.0 + c.0 * k * 0.3, tint.1 + c.1 * k * 0.3, tint.2 + c.2 * k * 0.3);
        }
    }
    let pd = s.player.pos.dist(V2::new(x, y));
    if pd < 4.5 {
        bright += (1.0 - pd / 4.5).powi(2) * 0.75;
        let k = (1.0 - pd / 4.5) * 0.08;
        tint = Rgb(tint.0 + k, tint.1 + k * 0.6, tint.2);
    }
    (bright.min(1.5), tint)
}

fn lit(base: (f32, Rgb)) -> Color {
    let (b, t) = base;
    Color::from_rgba((b + t.0).min(1.6), (b * 0.97 + t.1).min(1.6), (b * 0.95 + t.2).min(1.6), 1.0)
}

fn lit_a(base: (f32, Rgb), a: f32) -> Color {
    let mut c = lit(base);
    c.a = a;
    c
}

enum Item {
    Wall { x: i32, y: i32, kind: WallKind, closed_door: bool, low: bool },
    Tree { pos: V2, oak: bool, v: u32 },
    Prop(usize),
    Enemy(usize),
    Corpse(usize),
    Player,
}

fn hash(x: i32, y: i32, salt: u32) -> u32 {
    (x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663) ^ salt.wrapping_mul(83_492_791)
}

fn floor_name(t: Tile) -> &'static str {
    match t {
        Tile::Floor(FloorKind::Dirt) | Tile::Door(_) | Tile::Void => "floor_dirt",
        Tile::Floor(FloorKind::Moss) => "floor_moss",
        Tile::Floor(FloorKind::Planks) => "floor_planks",
        Tile::Floor(FloorKind::Flagstone) => "floor_flagstone",
        Tile::Floor(FloorKind::Gat) => "floor_gat",
        Tile::Hazard(HazardKind::Bog) => "floor_bog",
        Tile::Hazard(HazardKind::Stakes) => "floor_stakes",
        Tile::Hazard(HazardKind::Embers) => "floor_embers",
        Tile::Wall(_) => "floor_dirt",
    }
}

fn wall_name(k: WallKind) -> &'static str {
    match k {
        WallKind::Palisade | WallKind::Roots => "wall_palisade",
        WallKind::LogWall => "wall_log",
        WallKind::Fieldstone => "wall_fieldstone",
    }
}

fn prop_tex(k: PropKind) -> &'static str {
    match k {
        PropKind::Idol => "prop_idol",
        PropKind::Brazier => "prop_brazier",
        PropKind::Torch => "prop_torch",
        PropKind::Chest => "prop_chest",
        PropKind::Altar => "prop_altar",
        PropKind::Well => "prop_well",
        PropKind::Cauldron => "prop_cauldron",
        PropKind::SkullPole => "prop_skullpole",
        PropKind::RuneStone => "prop_runestone",
        PropKind::Bones => "prop_bones",
        PropKind::Stump => "prop_stump",
        PropKind::Barrels => "prop_barrels",
        PropKind::Bench => "prop_bench",
        PropKind::Web => "prop_web",
        PropKind::PeddlerPack => "prop_peddler",
        PropKind::Spruce | PropKind::DeadOak => "",
    }
}

pub fn draw_world(p: &mut Painter, a: &Assets, s: &GameState, time: f32) {
    let room = s.current_room();
    let cleared = s.cleared[s.room];
    let room_salt = s.room as u32 * 31 + s.floor.seed as u32;

    // --- земля: комната + полоса леса вокруг
    for y in -2..ROOM_H + 1 {
        for x in -1..ROOM_W + 1 {
            let inside = in_room(x, y);
            let t = if inside { room.tile(x, y) } else { Tile::Void };
            let name = floor_name(t);
            let Some(tex) = a.env_variant(name, x, y, room_salt, 3) else { continue };
            let l = light_at(s, x as f32 + 0.5, y as f32 + 0.5, time);
            let c = if inside { lit((l.0.max(0.60), l.1)) } else { lit_a((l.0 * 0.56, l.1), 1.0) };
            p.sprite_rect(tex, ws(x as f32, y as f32), Vector2::new(TW + 0.5, TH + 0.5), c);
        }
    }
    // болотные огоньки над трясиной
    for y in 0..ROOM_H {
        for x in 0..ROOM_W {
            if room.tile(x, y) == Tile::Hazard(HazardKind::Bog) && hash(x, y, 7) % 3 == 0 {
                let t = time * 0.8 + (hash(x, y, 1) % 100) as f32;
                let pos = ws(x as f32 + 0.5 + 0.3 * t.sin(), y as f32 + 0.5 + 0.2 * (t * 1.3).cos());
                p.circle(pos, 2.5, cola(palette::WISP, 0.5 + 0.3 * (t * 3.0).sin()));
            }
        }
    }
    // плоский декор (кости, паутина) — на полу, до сортировки
    for pr in &room.props {
        if matches!(pr.kind, PropKind::Bones | PropKind::Web) {
            if let Some(tex) = a.env(prop_tex(pr.kind)) {
                let l = light_at(s, pr.x as f32 + 0.5, pr.y as f32 + 0.5, time);
                let size = tex.get_size() * SPRITE_SCALE;
                let pos = if pr.kind == PropKind::Web { ws(pr.x as f32, pr.y as f32) } else { ws(pr.x as f32 + 0.5, pr.y as f32 + 0.5) - size * 0.5 };
                p.sprite_rect(tex, pos, size, lit(l));
            }
        }
    }
    // Мягкий свет на земле до акторов, без концентрических кругов поверх героев.
    draw_light_glows(p, a, s, time);
    // зоны навыков и телеграфы врагов — на земле
    for z in &s.zones {
        let c = ws(z.pos.x, z.pos.y);
        let a_ = 0.22 + 0.08 * (time * 10.0).sin();
        p.ground_circle(c, z.radius * TW, cola(z.element.color(), a_));
        p.ground_arc(c, z.radius * TW, 0.0, std::f32::consts::TAU, cola(z.element.color(), 0.7), 2.0);
    }
    draw_enemy_warnings(p, s);
    draw_exit_markers(p, s, time);

    // --- всё, что стоит: сортировка по глубине
    let mut items: Vec<(f32, Item)> = Vec::new();
    for y in 0..ROOM_H {
        for x in 0..ROOM_W {
            match room.tile(x, y) {
                Tile::Wall(WallKind::Roots) => items.push((y as f32 + 0.9, Item::Tree { pos: V2::new(x as f32 + 0.5, y as f32 + 0.9), oak: hash(x, y, room_salt) % 4 == 0, v: hash(x, y, 3) })),
                Tile::Wall(k) => {
                    let low = y == ROOM_H - 1;
                    items.push((if low { 99.0 } else { y as f32 + 1.0 }, Item::Wall { x, y, kind: k, closed_door: false, low }));
                }
                Tile::Door(_) if !cleared => {
                    let low = y == ROOM_H - 1;
                    items.push((if low { 99.0 } else { y as f32 + 1.0 }, Item::Wall { x, y, kind: room.shape.wall(), closed_door: true, low }));
                }
                _ => {}
            }
        }
    }
    // лес за частоколом: верхняя полоса и боковые
    let mut rng = Rng::new(room_salt as u64 ^ 0xF0_4E57);
    let mut fx = -1.2;
    while fx < ROOM_W as f32 + 1.0 {
        let fy = -0.2 - rng.f32() * 0.9;
        items.push((fy, Item::Tree { pos: V2::new(fx, fy), oak: rng.chance(0.25), v: rng.next_u32() }));
        fx += 0.8 + rng.f32() * 0.7;
    }
    let mut fy = 0.5;
    while fy < ROOM_H as f32 {
        items.push((fy, Item::Tree { pos: V2::new(-0.6 - rng.f32() * 0.4, fy), oak: rng.chance(0.2), v: rng.next_u32() }));
        items.push((fy, Item::Tree { pos: V2::new(ROOM_W as f32 + 0.5 + rng.f32() * 0.5, fy), oak: rng.chance(0.2), v: rng.next_u32() }));
        fy += 1.0 + rng.f32() * 0.6;
    }
    for (i, pr) in room.props.iter().enumerate() {
        match pr.kind {
            PropKind::Bones | PropKind::Web => {}
            PropKind::Spruce | PropKind::DeadOak => items.push((pr.y as f32 + 0.8, Item::Tree { pos: V2::new(pr.x as f32 + 0.5, pr.y as f32 + 0.8), oak: pr.kind == PropKind::DeadOak, v: hash(pr.x, pr.y, 5) })),
            _ => items.push((pr.y as f32 + 0.75, Item::Prop(i))),
        }
    }
    for (i, e) in s.enemies.iter().enumerate() {
        items.push((e.pos.y, Item::Enemy(i)));
    }
    for (i, c) in s.corpses.iter().enumerate() {
        items.push((c.pos.y - 0.3, Item::Corpse(i)));
    }
    items.push((s.player.pos.y, Item::Player));
    items.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));

    for (_, it) in &items {
        match *it {
            Item::Wall { x, y, kind, closed_door, low } => {
                let Some(tex) = a.env_variant(wall_name(kind), x, y, room_salt, 3) else { continue };
                let l = light_at(s, x as f32 + 0.5, y as f32 + 0.8, time);
                let mut c = lit(l);
                if closed_door {
                    c = Color::from_rgba(c.r * 1.2, c.g * 0.7, c.b * 0.6, 1.0);
                }
                let size = Vector2::new(TW + 0.5, tex.get_size().y * TW / tex.get_size().x);
                let pos = if low {
                    c.a = 0.85;
                    ws(x as f32, y as f32 + 0.35)
                } else {
                    ws(x as f32, y as f32 + 1.0) - Vector2::new(0.0, size.y)
                };
                if !closed_door && !low {
                    c.a *= foreground_alpha(s, pos + Vector2::new(size.x * 0.5, size.y), size);
                }
                p.sprite_rect(tex, pos, size, c);
            }
            Item::Tree { pos, oak, v } => {
                let name = if oak { format!("tree_oak_{}", v % 3) } else { format!("tree_spruce_{}", v % 4) };
                if let Some(tex) = a.env(&name) {
                    let l = light_at(s, pos.x, pos.y, time);
                    let feet = ws(pos.x, pos.y);
                    if let Some(sh) = a.env("shadow") {
                        p.sprite_feet(sh, feet + Vector2::new(0.0, 8.0), 0.9, Color::from_rgba(1.0, 1.0, 1.0, 0.8));
                    }
                    // лёгкое покачивание через сдвиг ствола не делаем — только разная высота
                    let outside = pos.x < 0.0 || pos.x > ROOM_W as f32 || pos.y < 0.0;
                    let scale = SPRITE_SCALE * (if outside { 0.84 } else { 0.76 } + (v % 7) as f32 * 0.04);
                    let alpha = foreground_alpha(s, feet, tex.get_size() * scale);
                    let brightness = if outside { (l.0 * 0.70).max(0.44) } else { (l.0 * 0.92).max(0.61) };
                    p.sprite_feet(tex, feet, scale, lit_a((brightness, l.1), alpha));
                }
            }
            Item::Prop(i) => draw_prop(p, a, s, i, time),
            Item::Enemy(i) => {
                let e = &s.enemies[i];
                let sp = species(e.kind);
                let feet = ws(e.pos.x, e.pos.y);
                shadow(p, a, feet, sp.scale);
                let parts = if e.kind == EnemyKind::Upyr {
                    vec![navi_core::enemy_frames::upyr_part(e, CHAR_SCALE * sp.scale, time)]
                } else { enemy_parts(e, s.player.pos, PERSP, CHAR_SCALE, time) };
                let l = light_at(s, e.pos.x, e.pos.y, time);
                draw_parts(p, a, &parts, feet, (l.0.max(0.86), l.1));
                // полоска здоровья
                if e.hp < e.max_hp && e.kind != navi_core::world::EnemyKind::Likho {
                    let w = 36.0 * sp.scale.max(1.0);
                    let top = feet - Vector2::new(w / 2.0, 170.0 * CHAR_SCALE * sp.scale);
                    p.rect(top, Vector2::new(w, 4.0), col(palette::SOOT));
                    p.rect(top, Vector2::new(w * (e.hp / e.max_hp).max(0.0), 4.0), col(palette::BLOOD));
                }
            }
            Item::Corpse(i) => {
                let c = &s.corpses[i];
                let feet = ws(c.pos.x, c.pos.y);
                let parts = if c.kind == EnemyKind::Upyr {
                    vec![navi_core::enemy_frames::upyr_corpse(c, CHAR_SCALE * species(c.kind).scale)]
                } else { corpse_parts(c, CHAR_SCALE) };
                let l = light_at(s, c.pos.x, c.pos.y, time);
                draw_parts(p, a, &parts, feet, (l.0 * 0.7, l.1));
            }
            Item::Player => {
                let feet = ws(s.player.pos.x, s.player.pos.y);
                shadow(p, a, feet, 1.18);
                draw_attack_trail(p, s);
                let parts = HeroVisual::from_game(s).parts(PERSP, CHAR_SCALE, time);
                let l = light_at(s, s.player.pos.x, s.player.pos.y, time);
                draw_parts(p, a, &parts, feet, (l.0.max(0.88), l.1));
            }
        }
    }

    draw_projectiles(p, s);
    draw_effects(p, s);
    draw_fog(p, a, s, time);
}

fn in_room(x: i32, y: i32) -> bool {
    (0..ROOM_W).contains(&x) && (0..ROOM_H).contains(&y)
}

fn shadow(p: &mut Painter, a: &Assets, feet: Vector2, scale: f32) {
    if let Some(sh) = a.env("shadow") {
        p.sprite_feet(sh, feet + Vector2::new(0.0, 6.0 * scale), 0.42 * scale, Color::from_rgba(1.0, 1.0, 1.0, 0.9));
    }
}

fn draw_parts(p: &mut Painter, a: &Assets, parts: &[Placed], feet: Vector2, light: (f32, Rgb)) {
    for part in parts {
        let Some(asset) = a.parts.get(part.key) else { continue };
        let mut c = match part.tint {
            Tint::Lit => lit(light),
            Tint::Flash => Color::from_rgba(2.5, 2.2, 2.0, 1.0),
            Tint::Glow => Color::from_rgba(1.3, 1.3, 1.3, 1.0),
        };
        c.a = part.alpha;
        p.part(&asset.tex, asset.pivot, &part.xf, feet, c);
    }
}

fn draw_prop(p: &mut Painter, a: &Assets, s: &GameState, i: usize, time: f32) {
    let pr = &s.current_room().props[i];
    let def = prop_def(pr.kind);
    let Some(tex) = a.env(prop_tex(pr.kind)) else { return };
    let feet = ws(pr.x as f32 + 0.5, pr.y as f32 + 0.8);
    let l = light_at(s, pr.x as f32 + 0.5, pr.y as f32 + 0.5, time);
    if def.blocks {
        p.sprite_feet(a.env("shadow").unwrap_or(tex), feet + Vector2::new(0.0, 5.0), 0.55, Color::from_rgba(1.0, 1.0, 1.0, 0.7));
    }
    let mut c = lit((l.0.max(if def.light.is_some() { 0.9 } else { 0.0 }), l.1));
    if pr.used {
        c = Color::from_rgba(c.r * 0.5, c.g * 0.5, c.b * 0.5, 1.0);
    }
    c.a *= foreground_alpha(s, feet, tex.get_size() * SPRITE_SCALE);
    p.sprite_feet(tex, feet, SPRITE_SCALE, c);
    // подсветка интерактивного предмета, к которому можно подойти
    if def.interact.is_some() && !pr.used {
        let near = s.nearby_interactable() == Some(i);
        let pulse = 0.5 + 0.5 * (time * 4.0).sin();
        p.ground_arc(feet, TW * 0.55, 0.0, std::f32::consts::TAU, cola(palette::GOLD, if near { 0.9 } else { 0.25 + 0.25 * pulse }), 2.0);
        if near {
            let label = format!("E — {}", def.name);
            p.text_centered(feet.x, feet.y - tex.get_size().y * SPRITE_SCALE - 8.0, &label, 14, col(palette::GOLD));
        }
    }
}

fn draw_attack_trail(p: &mut Painter, s: &GameState) {
    let pl = &s.player;
    let combo = pl.build.weapon.combo();
    let Some(anim) = pl.combo.current(combo) else { return };
    let pose = anim.pose(pl.combo.frame);
    if !pose.trail {
        return;
    }
    let Some((lo, hi)) = pl.swept else { return };
    let center = ws(pl.pos.x, pl.pos.y) - Vector2::new(0.0, 12.0);
    let base = pl.swing_dir.angle();
    match anim.shape {
        HitShape::Arc => {
            p.ground_arc(center, anim.reach * TW * 0.9, base + lo, base + hi, cola(anim.trail, 0.55), TW * 0.28);
            p.ground_arc(center, anim.reach * TW * 0.95, base + lo, base + hi, cola(palette::BONE, 0.7), 2.0);
        }
        HitShape::Thrust { width } => {
            let end = center + Vector2::new(pl.swing_dir.x * TW, pl.swing_dir.y * TH) * anim.reach;
            p.line(center, end, cola(anim.trail, 0.5), width * TW * 0.6);
        }
        _ => {}
    }
}

fn draw_projectiles(p: &mut Painter, s: &GameState) {
    for pr in &s.projectiles {
        let c = ws(pr.pos.x, pr.pos.y) - Vector2::new(0.0, 22.0);
        let color = if pr.from_player { pr.element.color() } else { palette::WISP };
        let v = Vector2::new(pr.vel.x * TW, pr.vel.y * TH).normalized();
        p.circle(c, pr.radius * TW * 1.8, cola(color, 0.18));
        p.line(c - v * (pr.radius * TW * 3.0), c, cola(color, 0.6), pr.radius * TW * 0.9);
        p.circle(c, pr.radius * TW * 0.7, col(color.mix(palette::BONE, 0.4)));
    }
}

fn draw_effects(p: &mut Painter, s: &GameState) {
    for e in &s.effects {
        let k = e.age / e.duration;
        let c = ws(e.pos.x, e.pos.y);
        match e.kind {
            EffectKind::Ring { radius } => {
                let rr = radius * TW * (0.3 + 0.7 * k);
                p.ground_arc(c, rr, 0.0, std::f32::consts::TAU, cola(e.color, 1.0 - k), 5.0 * (1.0 - k) + 1.0);
            }
            EffectKind::Spark => {
                let c = c - Vector2::new(0.0, 24.0);
                for i in 0..6 {
                    let ang = i as f32 * 1.047 + e.pos.x * 3.0;
                    let d = Vector2::new(ang.cos(), ang.sin()) * (TW * 0.6 * k);
                    p.line(c + d * 0.4, c + d, cola(e.color, 1.0 - k), 2.0);
                }
            }
            EffectKind::Number { value } => {
                let pos = c + Vector2::new(-8.0, -60.0 - k * 26.0);
                p.text(pos, &format!("{value:.0}"), 16, cola(e.color, 1.0 - k));
            }
        }
    }
}

/// Если высокий объект перед актором, делаем его полупрозрачным, не меняя коллизий.
fn foreground_alpha(s: &GameState, feet: Vector2, size: Vector2) -> f32 {
    let mut alpha: f32 = 1.0;
    for pos in std::iter::once(s.player.pos).chain(s.enemies.iter().map(|e| e.pos)) {
        let actor = ws(pos.x, pos.y);
        let dx = (actor.x - feet.x).abs();
        let dy = feet.y - actor.y;
        let half = size.x * 0.5 + 13.0;
        if dy > 0.0 && dy < size.y + 12.0 && dx < half {
            // Плавные края маски, максимум прозрачности на центральной оси.
            let weight = ((half - dx) / 22.0).clamp(0.0, 1.0) * (dy / 12.0).clamp(0.0, 1.0);
            alpha = alpha.min(1.0 - weight * 0.78);
        }
    }
    alpha
}

fn draw_enemy_warnings(p: &mut Painter, s: &GameState) {
    let danger = Rgb(1.0, 0.29, 0.20);
    let rim = Rgb(1.0, 0.65, 0.36);
    for e in &s.enemies {
        let def = enemy_def(e.kind);
        let (dir, charge, progress) = match e.state {
            EnemyState::Windup { frames, dir, charge } => (dir, charge, (1.0 - frames as f32 / def.windup.max(1) as f32).clamp(0.0, 1.0)),
            EnemyState::Charging { dir, .. } => (dir, true, 1.0),
            _ => continue,
        };
        let feet = ws(e.pos.x, e.pos.y);
        if charge {
            let path = s.enemy_charge_preview(e);
            let radius = (def.radius + PLAYER_RADIUS + 0.1) * TW;
            // Дискретные кольца и линии показывают фактическую прогнозируемую траекторию до стены.
            for (i, q) in path.iter().enumerate() {
                if i % 4 == 0 || i + 1 == path.len() {
                    let center = ws(q.x, q.y);
                    p.ground_circle(center, radius, cola(danger, 0.10 + 0.10 * progress));
                    p.ground_arc(center, radius, 0.0, std::f32::consts::TAU, cola(rim, 0.58), 1.5);
                }
            }
        } else if let Some(area) = enemy_strike_area(e.kind, e.pos, dir) {
            let c = ws(area.center.x, area.center.y);
            let radius = area.danger_radius() * TW;
            // Постоянная граница совпадает с условием попадания; заполнение показывает время до удара.
            p.ground_circle(c, radius, cola(danger, 0.09 + 0.20 * progress));
            p.ground_circle(c, radius * progress, cola(danger, 0.12));
            p.ground_arc(c, radius, 0.0, std::f32::consts::TAU, cola(rim, 0.86), 2.5);
            p.ground_arc(c, radius, -std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * progress, cola(danger, 1.0), 4.0);
        } else if e.kind == EnemyKind::Navka {
            // У снаряда линия направления, не круг взрыва. Конец — только маркер прицеливания.
            let end = ws(e.pos.x + dir.x * 2.5, e.pos.y + dir.y * 2.5);
            p.line(feet, end, cola(danger, 0.24 + 0.42 * progress), 5.0);
            p.line(feet, end, cola(rim, 0.8), 1.5);
            p.ground_arc(end, 0.55 * TW, 0.0, std::f32::consts::TAU, cola(rim, 0.7), 1.5);
        }
    }
}

fn draw_exit_markers(p: &mut Painter, s: &GameState, time: f32) {
    if !s.cleared[s.room] || s.outcome.is_some() { return; }
    for dir in Dir::ALL {
        let Some(next) = s.floor.neighbor(s.room, dir) else { continue };
        if !s.current_room().has_door(dir) { continue; }
        let (x, y) = Room::door_pos(dir);
        let (dx, dy) = dir.delta();
        let c = ws(x as f32 + 0.5 - dx as f32 * 0.65, y as f32 + 0.5 - dy as f32 * 0.65);
        let forward = Vector2::new(dx as f32, dy as f32 * PERSP).normalized();
        let side = Vector2::new(-forward.y, forward.x);
        let pulse = 0.64 + 0.16 * (time * 3.0).sin();
        let color = if s.visited[next] { palette::BONE } else { palette::GOLD };
        p.ground_circle(c, TW * 0.31, cola(color, 0.10));
        p.ground_arc(c, TW * 0.31, 0.0, std::f32::consts::TAU, cola(color, pulse), 2.0);
        let tip = c + forward * 11.0;
        p.line(c - forward * 9.0, tip, cola(color, 0.95), 2.5);
        p.line(tip, tip - forward * 7.0 + side * 6.0, cola(color, 0.95), 2.5);
        p.line(tip, tip - forward * 7.0 - side * 6.0, cola(color, 0.95), 2.5);
    }
}

fn draw_light_glows(p: &mut Painter, a: &Assets, s: &GameState, time: f32) {
    let Some(soft) = a.env("light_soft") else { return };
    for pr in &s.current_room().props {
        if let Some((c, r)) = prop_def(pr.kind).light {
            let pulse = 0.93 + 0.07 * (time * 7.0 + pr.x as f32).sin();
            let center = ws(pr.x as f32 + 0.5, pr.y as f32 + 0.5);
            let size = Vector2::new(TW, TH) * (r * 1.85 * pulse);
            p.sprite_rect(soft, center - size * 0.5, size, cola(c, 0.24));
        }
    }
}

/// Дымка остаётся на периферии и не перекрывает контуры атак и героя.
fn draw_fog(p: &mut Painter, a: &Assets, s: &GameState, time: f32) {
    let Some(soft) = a.env("light_soft") else { return };
    let w = ROOM_W as f32 * TW;
    let h = ROOM_H as f32 * TH;
    let o = ws(0.0, 0.0);
    for k in 0..5 {
        let t = time * 0.025 + k as f32 * 0.23;
        let x = t.fract() * (w + 220.0) - 110.0;
        let y = if k % 2 == 0 { 14.0 } else { h - 9.0 };
        let size = Vector2::new(220.0, 55.0);
        let center = o + Vector2::new(x, y);
        p.sprite_rect(soft, center - size * 0.5, size, cola(s.floor.theme.light.fog, 0.035));
    }
}
