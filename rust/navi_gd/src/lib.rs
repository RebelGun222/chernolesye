//! GDExtension «Чернолесья».
//!
//! Один узел — [`ChernolesyeGame`] (наследник `Node2D`). Он:
//! - собирает ввод (WASD, мышь, Q/R/F, E, Enter);
//! - крутит симуляцию `navi_core` фиксированным шагом 60 Гц;
//! - рисует комнату «плейсхолдер-графикой» через `_draw` с поддельным освещением —
//!   этого хватает, чтобы играть и настраивать генерацию до появления спрайтов.
//!
//! Когда появятся спрайты/сцены кирпичиков, `draw_room` заменяется на
//! расстановку `TileMapLayer` + инстансов сцен реквизита по тем же данным.

use godot::classes::{INode2D, Input, Label, Node2D, ThemeDb, Time};
use godot::global::{Key, MouseButton};
use godot::prelude::*;

use navi_core::animation::{HitShape, Phase};
use navi_core::math::V2;
use navi_core::room::{RoomKind, ROOM_H, ROOM_W};
use navi_core::room_kit::{prop_def, FloorKind, HazardKind, Tile, WallKind};
use navi_core::style::{palette, Rgb};
use navi_core::world::{enemy_def, EffectKind, EnemyKind, EnemyState, GameState, Input as SimInput, Outcome, PLAYER_RADIUS};
use navi_core::DT;

struct NaviExtension;

#[gdextension]
unsafe impl ExtensionLibrary for NaviExtension {}

const TILE: f32 = 48.0;
fn origin() -> Vector2 {
    Vector2::new(24.0, 24.0)
}

fn col(c: Rgb) -> Color {
    Color::from_rgb(c.0.clamp(0.0, 1.0), c.1.clamp(0.0, 1.0), c.2.clamp(0.0, 1.0))
}

fn cola(c: Rgb, a: f32) -> Color {
    Color::from_rgba(c.0.clamp(0.0, 1.0), c.1.clamp(0.0, 1.0), c.2.clamp(0.0, 1.0), a)
}

#[derive(Default, Clone, Copy)]
struct Edges {
    attack: bool,
    skill: [bool; 3],
    interact: bool,
    restart: bool,
}

#[derive(GodotClass)]
#[class(base = Node2D)]
pub struct ChernolesyeGame {
    base: Base<Node2D>,
    /// Сид забега. 0 — случайный.
    #[export]
    seed: i64,
    state: Option<GameState>,
    current_seed: u64,
    accum: f64,
    held: Edges,
    pending: Edges,
    hud: Option<Gd<Label>>,
    log: Option<Gd<Label>>,
    time: f32,
}

#[godot_api]
impl INode2D for ChernolesyeGame {
    fn init(base: Base<Node2D>) -> Self {
        Self {
            base,
            seed: 0,
            state: None,
            current_seed: 0,
            accum: 0.0,
            held: Edges::default(),
            pending: Edges::default(),
            hud: None,
            log: None,
            time: 0.0,
        }
    }

    fn ready(&mut self) {
        let hud = self.make_label(Vector2::new(origin().x + ROOM_W as f32 * TILE + 20.0, 150.0), Vector2::new(400.0, 540.0), 13);
        let log = self.make_label(Vector2::new(origin().x, origin().y + ROOM_H as f32 * TILE + 10.0), Vector2::new(ROOM_W as f32 * TILE, 130.0), 13);
        self.hud = Some(hud);
        self.log = Some(log);
        let seed = if self.seed != 0 { self.seed as u64 } else { (Time::singleton().get_ticks_usec() ^ 0x5EED) as u64 };
        self.start_run(seed);
    }

    fn process(&mut self, delta: f64) {
        self.time += delta as f32;
        self.poll_edges();

        if self.pending.restart {
            let next = self.current_seed.wrapping_add(1);
            self.start_run(next);
            self.pending = Edges::default();
        }

        let input = self.sim_input();
        self.accum += delta.min(0.1);
        let mut consumed = false;
        if let Some(state) = self.state.as_mut() {
            while self.accum >= DT as f64 {
                let mut inp = input;
                if consumed {
                    inp.attack = false;
                    inp.skill = [false; 3];
                    inp.interact = false;
                }
                state.step(&inp);
                consumed = true;
                self.accum -= DT as f64;
            }
        }
        if consumed {
            self.pending = Edges::default();
        }
        self.update_labels();
        self.base_mut().queue_redraw();
    }

    fn draw(&mut self) {
        let Some(state) = self.state.take() else { return };
        self.draw_world(&state);
        self.state = Some(state);
    }
}

impl ChernolesyeGame {
    fn make_label(&mut self, pos: Vector2, size: Vector2, font_size: i32) -> Gd<Label> {
        let mut l = Label::new_alloc();
        l.set_position(pos);
        l.set_size(size);
        l.add_theme_font_size_override(&StringName::from("font_size"), font_size);
        l.add_theme_color_override(&StringName::from("font_color"), col(palette::BONE));
        self.base_mut().add_child(&l);
        l
    }

    fn start_run(&mut self, seed: u64) {
        self.current_seed = seed;
        self.state = Some(GameState::new(seed));
        self.accum = 0.0;
    }

    fn poll_edges(&mut self) {
        let input = Input::singleton();
        let now = Edges {
            attack: input.is_mouse_button_pressed(MouseButton::LEFT) || input.is_key_pressed(Key::SPACE),
            skill: [input.is_key_pressed(Key::Q), input.is_key_pressed(Key::R), input.is_key_pressed(Key::F)],
            interact: input.is_key_pressed(Key::E),
            restart: input.is_key_pressed(Key::ENTER),
        };
        let was = self.held;
        self.pending.attack |= now.attack && !was.attack;
        for i in 0..3 {
            self.pending.skill[i] |= now.skill[i] && !was.skill[i];
        }
        self.pending.interact |= now.interact && !was.interact;
        let finished = self.state.as_ref().is_some_and(|s| s.outcome.is_some());
        self.pending.restart |= finished && now.restart && !was.restart;
        self.held = now;
    }

    fn sim_input(&self) -> SimInput {
        let input = Input::singleton();
        let mut mv = V2::ZERO;
        if input.is_key_pressed(Key::W) {
            mv.y -= 1.0;
        }
        if input.is_key_pressed(Key::S) {
            mv.y += 1.0;
        }
        if input.is_key_pressed(Key::A) {
            mv.x -= 1.0;
        }
        if input.is_key_pressed(Key::D) {
            mv.x += 1.0;
        }
        let m = self.base().get_local_mouse_position();
        let aim = V2::new((m.x - origin().x) / TILE, (m.y - origin().y) / TILE);
        SimInput { move_dir: mv, aim, attack: self.pending.attack, skill: self.pending.skill, interact: self.pending.interact }
    }

    fn update_labels(&mut self) {
        let Some(state) = self.state.as_ref() else { return };
        let mut hud_text = format!(
            "{} · сид {}\n{}: {}\n\n",
            state.floor.theme.name,
            self.current_seed,
            "Комната",
            state.current_room().kind.name_ru()
        );
        hud_text += &state.hud_text();
        hud_text += "\nWASD — ходить · ЛКМ/Пробел — бить · Q/R/F — навыки · E — взаимодействие";
        match state.outcome {
            Some(Outcome::Victory) => hud_text += "\n\nПОБЕДА. Enter — новый забег.",
            Some(Outcome::Death) => hud_text += "\n\nСМЕРТЬ. Enter — новый забег.",
            None => {}
        }
        let log_text = state.log_tail(6);
        if let Some(h) = self.hud.as_mut() {
            h.set_text(&GString::from(hud_text.as_str()));
        }
        if let Some(l) = self.log.as_mut() {
            l.set_text(&GString::from(log_text.as_str()));
        }
    }

    // -----------------------------------------------------------------------
    // Отрисовка
    // -----------------------------------------------------------------------

    fn to_screen(&self, p: V2, shake: Vector2) -> Vector2 {
        origin() + shake + Vector2::new(p.x * TILE, p.y * TILE)
    }

    fn draw_world(&mut self, s: &GameState) {
        let shake = if s.shake > 0.1 {
            let t = s.tick as f32;
            Vector2::new((t * 12.9).sin(), (t * 17.3).cos()) * s.shake.min(10.0)
        } else {
            Vector2::ZERO
        };
        self.draw_room(s, shake);
        self.draw_zones(s, shake);
        self.draw_enemies(s, shake);
        self.draw_player(s, shake);
        self.draw_projectiles(s, shake);
        self.draw_effects(s, shake);
        self.draw_minimap(s);
        self.draw_bars(s);
    }

    /// Поддельный свет: яркость клетки = заливка + вклад огней и «факела» героя.
    fn light_at(&self, s: &GameState, x: f32, y: f32) -> (f32, Rgb) {
        let room = s.current_room();
        let amb = s.floor.theme.light.ambient_strength;
        let mut bright = amb;
        let mut tint = Rgb(0.0, 0.0, 0.0);
        let flicker = 1.0 + 0.06 * (self.time * 9.0 + x * 1.7 + y * 0.9).sin();
        for p in &room.props {
            if let Some((c, r)) = prop_def(p.kind).light {
                let d = ((p.x as f32 + 0.5 - x).powi(2) + (p.y as f32 + 0.5 - y).powi(2)).sqrt();
                if d < r {
                    let k = (1.0 - d / r).powi(2) * flicker;
                    bright += k * 0.9;
                    tint = Rgb(tint.0 + c.0 * k * 0.25, tint.1 + c.1 * k * 0.25, tint.2 + c.2 * k * 0.25);
                }
            }
        }
        let pd = s.player.pos.dist(V2::new(x, y));
        let pr = 4.0;
        if pd < pr {
            bright += (1.0 - pd / pr).powi(2) * 0.8;
        }
        (bright.min(1.6), tint)
    }

    fn draw_room(&mut self, s: &GameState, shake: Vector2) {
        let room = s.current_room().clone();
        let cleared = s.cleared[s.room];
        for y in 0..ROOM_H {
            for x in 0..ROOM_W {
                let t = room.tile(x, y);
                let (bright, tint) = self.light_at(s, x as f32 + 0.5, y as f32 + 0.5);
                let base = match t {
                    Tile::Void => palette::VOID,
                    Tile::Floor(f) => f.color(),
                    Tile::Wall(w) => w.color(),
                    Tile::Door(_) => {
                        if cleared {
                            palette::PEAT
                        } else {
                            palette::RUST
                        }
                    }
                    Tile::Hazard(h) => h.color(),
                };
                let c = base.scale(bright).mix(Rgb(base.0 + tint.0, base.1 + tint.1, base.2 + tint.2), 0.5);
                let pos = self.to_screen(V2::new(x as f32, y as f32), shake);
                let rect = Rect2::new(pos, Vector2::new(TILE, TILE));
                self.base_mut().draw_rect(rect, col(c));
                self.draw_tile_detail(t, pos, c, x, y);
            }
        }
        // реквизит
        for p in &room.props {
            let def = prop_def(p.kind);
            let center = self.to_screen(V2::new(p.x as f32 + 0.5, p.y as f32 + 0.5), shake);
            let (bright, _) = self.light_at(s, p.x as f32 + 0.5, p.y as f32 + 0.5);
            let c = if p.used { def.color.scale(0.4) } else { def.color.scale(bright.max(0.5)) };
            if def.blocks {
                self.base_mut().draw_circle(center + Vector2::new(2.0, 4.0), TILE * 0.36, cola(palette::VOID, 0.6));
                self.base_mut().draw_circle(center, TILE * 0.34, col(c));
            } else {
                self.base_mut().draw_circle(center, TILE * 0.18, cola(c, 0.8));
            }
            if let Some((lc, r)) = def.light {
                let pulse = 0.85 + 0.15 * (self.time * 7.0 + p.x as f32).sin();
                for k in 1..=3 {
                    let rr = TILE * r * 0.25 * k as f32 * pulse;
                    self.base_mut().draw_circle(center, rr, cola(lc, 0.07));
                }
                self.base_mut().draw_circle(center, TILE * 0.1, col(palette::EMBER_HOT));
            }
            if def.interact.is_some() && !p.used {
                let rect = Rect2::new(center - Vector2::new(TILE * 0.45, TILE * 0.45), Vector2::new(TILE * 0.9, TILE * 0.9));
                self.base_mut().draw_rect_ex(rect, cola(palette::GOLD, 0.8)).filled(false).width(2.0).done();
            }
        }
        // туман по краям — затемнение рамкой
        let fog = s.floor.theme.light.fog;
        let w = ROOM_W as f32 * TILE;
        let h = ROOM_H as f32 * TILE;
        for i in 0..6 {
            let inset = i as f32 * 6.0;
            let r = Rect2::new(origin() + shake + Vector2::new(inset, inset), Vector2::new(w - inset * 2.0, h - inset * 2.0));
            self.base_mut().draw_rect_ex(r, cola(fog, 0.025)).filled(false).width(6.0).done();
        }
    }

    fn draw_tile_detail(&mut self, t: Tile, pos: Vector2, c: Rgb, x: i32, y: i32) {
        let dark = col(c.scale(0.6));
        let light = col(c.scale(1.25));
        match t {
            Tile::Wall(WallKind::Palisade) => {
                // заострённые колья
                for k in 0..4 {
                    let x0 = pos.x + k as f32 * TILE / 4.0;
                    self.base_mut().draw_line(Vector2::new(x0, pos.y), Vector2::new(x0, pos.y + TILE), dark);
                }
                self.base_mut().draw_line(pos, pos + Vector2::new(TILE, 0.0), light);
            }
            Tile::Wall(WallKind::LogWall) => {
                for k in 0..3 {
                    let y0 = pos.y + k as f32 * TILE / 3.0;
                    self.base_mut().draw_line(Vector2::new(pos.x, y0), Vector2::new(pos.x + TILE, y0), dark);
                }
            }
            Tile::Wall(WallKind::Fieldstone) => {
                self.base_mut().draw_circle(pos + Vector2::new(TILE * 0.3, TILE * 0.35), TILE * 0.2, dark);
                self.base_mut().draw_circle(pos + Vector2::new(TILE * 0.7, TILE * 0.65), TILE * 0.22, dark);
            }
            Tile::Wall(WallKind::Roots) => {
                self.base_mut().draw_line(pos, pos + Vector2::new(TILE, TILE), dark);
                self.base_mut().draw_line(pos + Vector2::new(TILE, 0.0), pos + Vector2::new(0.0, TILE * 0.6), dark);
            }
            Tile::Floor(FloorKind::Planks) | Tile::Floor(FloorKind::Gat) => {
                for k in 1..3 {
                    let y0 = pos.y + k as f32 * TILE / 3.0;
                    self.base_mut().draw_line(Vector2::new(pos.x, y0), Vector2::new(pos.x + TILE, y0), dark);
                }
            }
            Tile::Floor(FloorKind::Flagstone) => {
                let r = Rect2::new(pos + Vector2::new(2.0, 2.0), Vector2::new(TILE - 4.0, TILE - 4.0));
                self.base_mut().draw_rect_ex(r, dark).filled(false).width(1.0).done();
            }
            Tile::Floor(FloorKind::Dirt) | Tile::Floor(FloorKind::Moss) => {
                // редкие камешки — детерминированно по координатам
                if (x * 7 + y * 13) % 5 == 0 {
                    self.base_mut().draw_circle(pos + Vector2::new(TILE * 0.3, TILE * 0.6), 2.5, dark);
                }
            }
            Tile::Hazard(HazardKind::Bog) => {
                let t = self.time + (x * 3 + y) as f32;
                let p = pos + Vector2::new(TILE * (0.5 + 0.3 * t.sin()), TILE * (0.5 + 0.3 * (t * 0.7).cos()));
                self.base_mut().draw_circle(p, 2.0, cola(palette::WISP, 0.5));
            }
            Tile::Hazard(HazardKind::Stakes) => {
                for k in 0..3 {
                    let bx = pos.x + TILE * (0.2 + 0.3 * k as f32);
                    self.base_mut().draw_line(Vector2::new(bx, pos.y + TILE * 0.8), Vector2::new(bx + 3.0, pos.y + TILE * 0.25), col(palette::IRON));
                }
            }
            Tile::Hazard(HazardKind::Embers) => {
                let a = 0.4 + 0.3 * (self.time * 5.0 + x as f32).sin();
                self.base_mut().draw_circle(pos + Vector2::new(TILE * 0.5, TILE * 0.5), TILE * 0.25, cola(palette::EMBER_HOT, a));
            }
            _ => {}
        }
    }

    fn draw_zones(&mut self, s: &GameState, shake: Vector2) {
        for z in &s.zones {
            let c = self.to_screen(z.pos, shake);
            let a = 0.25 + 0.1 * (self.time * 10.0).sin();
            self.base_mut().draw_circle(c, z.radius * TILE, cola(z.element.color(), a));
        }
    }

    fn draw_enemies(&mut self, s: &GameState, shake: Vector2) {
        for e in &s.enemies {
            let def = enemy_def(e.kind);
            let c = self.to_screen(e.pos, shake);
            let r = def.radius * TILE;
            let body = if e.flash > 0 { palette::BONE.scale(1.3) } else { def.color };
            // телеграф атаки: красный круг растёт на замахе
            if let EnemyState::Windup { frames, .. } = e.state {
                let k = 1.0 - frames as f32 / def.windup.max(1) as f32;
                self.base_mut().draw_circle(c, r * (1.0 + 0.6 * k), cola(palette::BLOOD, 0.25 + 0.3 * k));
            }
            self.base_mut().draw_circle(c + Vector2::new(2.0, 4.0), r, cola(palette::VOID, 0.6));
            self.base_mut().draw_circle(c, r, col(body));
            // глаза
            let to_p = (s.player.pos - e.pos).norm();
            let look = Vector2::new(to_p.x, to_p.y) * (r * 0.4);
            let eye = if e.kind == EnemyKind::Navka { palette::WISP } else { palette::EMBER_HOT };
            if e.kind == EnemyKind::Likho {
                self.base_mut().draw_circle(c + look, r * 0.28, col(palette::BONE));
                self.base_mut().draw_circle(c + look * 1.15, r * 0.12, col(palette::BLOOD));
            } else {
                let side = Vector2::new(-to_p.y, to_p.x) * (r * 0.3);
                self.base_mut().draw_circle(c + look + side, 2.5, col(eye));
                self.base_mut().draw_circle(c + look - side, 2.5, col(eye));
            }
            // полоска здоровья
            if e.hp < e.max_hp {
                let w = r * 2.0;
                let k = (e.hp / e.max_hp).max(0.0);
                let p = c + Vector2::new(-r, -r - 8.0);
                self.base_mut().draw_rect(Rect2::new(p, Vector2::new(w, 4.0)), col(palette::SOOT));
                self.base_mut().draw_rect(Rect2::new(p, Vector2::new(w * k, 4.0)), col(palette::BLOOD));
            }
        }
    }

    fn draw_player(&mut self, s: &GameState, shake: Vector2) {
        let p = &s.player;
        let c = self.to_screen(p.pos, shake);
        let r = PLAYER_RADIUS * TILE;
        let blink = p.iframes > 0 && (s.tick / 4) % 2 == 0;
        let body = if p.dash.is_some() { palette::FROST } else { palette::BIRCH };
        self.base_mut().draw_circle(c + Vector2::new(2.0, 4.0), r, cola(palette::VOID, 0.6));
        self.base_mut().draw_circle(c, r, cola(body, if blink { 0.4 } else { 1.0 }));

        // оружие: поза из таймлайна атаки, иначе — в «покое» вдоль взгляда
        let combo = p.build.weapon.combo();
        let (dir, angle, reach, trail, anim) = match p.combo.current(combo) {
            Some(a) => {
                let pose = a.pose(p.combo.frame);
                (p.swing_dir, pose.angle, pose.reach, pose.trail, Some(*a))
            }
            None => (p.facing, 0.6, 0.8, false, None),
        };
        let wa = dir.angle() + angle;
        let tip = c + Vector2::new(wa.cos(), wa.sin()) * (reach * TILE);
        let wcol = anim.map_or(palette::IRON, |a| a.trail);
        self.base_mut().draw_line_ex(c, tip, col(wcol)).width(4.0).done();

        // шлейф: дуга, пройденная в активной фазе
        if let (true, Some(a), Some((lo, hi))) = (trail, anim, p.swept) {
            match a.shape {
                HitShape::Arc => {
                    let base = dir.angle();
                    self.base_mut()
                        .draw_arc_ex(c, a.reach * TILE * 0.9, base + lo, base + hi, 24, cola(a.trail, 0.6))
                        .width(TILE * 0.25)
                        .done();
                }
                HitShape::Thrust { width } => {
                    let end = c + Vector2::new(dir.x, dir.y) * (a.reach * TILE);
                    self.base_mut().draw_line_ex(c, end, cola(a.trail, 0.5)).width(width * TILE).done();
                }
                _ => {}
            }
        }
        // каст: круг под ногами
        if let Some(cast) = p.cast {
            let def = navi_core::skills::skill(cast.skill);
            let k = (cast.frame as f32 / def.cast_windup.max(1) as f32).min(1.0);
            self.base_mut().draw_arc_ex(c, r * 1.8, 0.0, std::f32::consts::TAU * k, 32, col(def.element.color())).width(3.0).done();
        }
        // замах — метка фазы для отладки чувства удара
        if let Some(a) = anim {
            if a.phase_at(p.combo.frame) == Phase::Windup {
                self.base_mut().draw_circle(tip, 3.0, col(palette::EMBER_HOT));
            }
        }
    }

    fn draw_projectiles(&mut self, s: &GameState, shake: Vector2) {
        for pr in &s.projectiles {
            let c = self.to_screen(pr.pos, shake);
            let color = if pr.from_player { pr.element.color() } else { palette::WISP };
            let tail = c - Vector2::new(pr.vel.x, pr.vel.y) * (TILE * 0.03);
            self.base_mut().draw_line_ex(tail, c, cola(color, 0.5)).width(pr.radius * TILE).done();
            self.base_mut().draw_circle(c, pr.radius * TILE, col(color));
        }
    }

    fn draw_effects(&mut self, s: &GameState, shake: Vector2) {
        let font = ThemeDb::singleton().get_fallback_font();
        for e in &s.effects {
            let k = e.age / e.duration;
            let c = self.to_screen(e.pos, shake);
            match e.kind {
                EffectKind::Ring { radius } => {
                    let rr = radius * TILE * (0.3 + 0.7 * k);
                    self.base_mut().draw_arc_ex(c, rr, 0.0, std::f32::consts::TAU, 40, cola(e.color, 1.0 - k)).width(4.0).done();
                }
                EffectKind::Spark => {
                    for i in 0..5 {
                        let a = i as f32 * 1.256 + e.pos.x * 3.0;
                        let d = Vector2::new(a.cos(), a.sin()) * (TILE * 0.5 * k);
                        self.base_mut().draw_line(c + d * 0.5, c + d, cola(e.color, 1.0 - k));
                    }
                }
                EffectKind::Number { value } => {
                    if let Some(f) = font.as_ref() {
                        let p = c + Vector2::new(-8.0, -TILE * 0.5 - k * 20.0);
                        let txt = GString::from(format!("{value:.0}").as_str());
                        self.base_mut().draw_string_ex(f, p, &txt).modulate(cola(e.color, 1.0 - k)).done();
                    }
                }
            }
        }
    }

    fn draw_minimap(&mut self, s: &GameState) {
        let mm = Vector2::new(origin().x + ROOM_W as f32 * TILE + 20.0, 24.0);
        let cell = Vector2::new(22.0, 14.0);
        let (minx, miny) = (s.floor.cells.iter().map(|c| c.0).min().unwrap_or(0), s.floor.cells.iter().map(|c| c.1).min().unwrap_or(0));
        for (i, &(x, y)) in s.floor.cells.iter().enumerate() {
            let known = s.visited[i] || Dir4::neighbors(s, i).iter().any(|&j| s.visited[j]);
            if !known {
                continue;
            }
            let p = mm + Vector2::new((x - minx) as f32 * (cell.x + 3.0), (y - miny) as f32 * (cell.y + 3.0));
            let kind = s.floor.rooms[i].kind;
            let c = match kind {
                RoomKind::Boss => palette::BLOOD,
                RoomKind::Treasure => palette::GOLD,
                RoomKind::Shrine => palette::NAV,
                RoomKind::Merchant => palette::BIRCH,
                RoomKind::Elite => palette::RUST,
                _ => palette::STONE_LIGHT,
            };
            let a = if s.visited[i] { 1.0 } else { 0.35 };
            self.base_mut().draw_rect(Rect2::new(p, cell), cola(c, a));
            if i == s.room {
                self.base_mut().draw_rect_ex(Rect2::new(p, cell), col(palette::EMBER_HOT)).filled(false).width(2.0).done();
            }
        }
    }

    fn draw_bars(&mut self, s: &GameState) {
        let p = &s.player;
        let x = origin().x + ROOM_W as f32 * TILE + 20.0;
        let y = 128.0;
        let w = 380.0;
        let hp = (p.hp / p.build.max_hp).clamp(0.0, 1.0);
        let sp = (p.spirit / navi_core::world::MAX_SPIRIT).clamp(0.0, 1.0);
        self.base_mut().draw_rect(Rect2::new(Vector2::new(x, y), Vector2::new(w, 8.0)), col(palette::SOOT));
        self.base_mut().draw_rect(Rect2::new(Vector2::new(x, y), Vector2::new(w * hp, 8.0)), col(palette::BLOOD));
        self.base_mut().draw_rect(Rect2::new(Vector2::new(x, y + 11.0), Vector2::new(w, 5.0)), col(palette::SOOT));
        self.base_mut().draw_rect(Rect2::new(Vector2::new(x, y + 11.0), Vector2::new(w * sp, 5.0)), col(palette::NAV));
    }
}

/// Помощник для миникарты: соседи ячейки этажа.
struct Dir4;
impl Dir4 {
    fn neighbors(s: &GameState, i: usize) -> Vec<usize> {
        navi_core::room_kit::Dir::ALL.iter().filter_map(|&d| s.floor.neighbor(i, d)).collect()
    }
}
