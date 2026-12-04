//! GDExtension «Чернолесья».
//!
//! Один узел — [`ChernolesyeGame`] (наследник `Node2D`). Он:
//! - собирает ввод (WASD, мышь, Shift/Пробел, Q/R/F, E, Enter);
//! - крутит симуляцию `navi_core` фиксированным шагом 60 Гц;
//! - рисует мир в перспективе 3/4 ([`world_view`]) и HUD ([`hud`]).
//!
//! Арт лежит в `godot/art/` и генерируется скриптами `tools/gen_*.py`;
//! любую картинку можно заменить нарисованной вручную с тем же именем и пивотом
//! (см. `docs/ART.md`).

mod assets;
mod attack_fx;
mod hud;
mod paint;
mod rig_data;
mod world_view;

use std::rc::Rc;

use godot::classes::{INode2D, Input, Node2D, Os, ThemeDb, Time};
use godot::global::{Key, MouseButton};
use godot::prelude::*;

use navi_core::math::V2;
use navi_core::room::RoomKind;
use navi_core::world::{GameState, Input as SimInput};
use navi_core::DT;

use crate::assets::Assets;
use crate::paint::{Painter, ORIGIN, TH, TW};

struct NaviExtension;

#[gdextension]
unsafe impl ExtensionLibrary for NaviExtension {}

#[derive(Default, Clone, Copy)]
struct Edges {
    attack: bool,
    dash: bool,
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
    assets: Option<Rc<Assets>>,
    current_seed: u64,
    accum: f64,
    held: Edges,
    pending: Edges,
    time: f32,
    first_draw: bool,
    mobile: bool,
    touch_move: V2,
    touch_aim: Option<V2>,
    /// Демо-режим (`-- --demo`): играет бот. Для скриншотов в CI.
    demo: bool,
    demo_room: Option<RoomKind>,
    demo_build: Vec<&'static str>,
}

#[godot_api]
impl INode2D for ChernolesyeGame {
    fn init(base: Base<Node2D>) -> Self {
        Self {
            base,
            seed: 0,
            state: None,
            assets: None,
            current_seed: 0,
            accum: 0.0,
            held: Edges::default(),
            pending: Edges::default(),
            time: 0.0,
            first_draw: true,
            mobile: false,
            touch_move: V2::ZERO,
            touch_aim: None,
            demo: false,
            demo_room: None,
            demo_build: Vec::new(),
        }
    }

    fn ready(&mut self) {
        self.assets = Some(Rc::new(Assets::load()));
        let mut seed = if self.seed != 0 { self.seed as u64 } else { Time::singleton().get_ticks_usec() ^ 0x5EED };
        // Аргументы после `--`: --demo, --room=combat|elite|boss|treasure|shrine|merchant,
        // --build=bogatyr|volkhv|tinker|mixed, --seed=N
        let args = Os::singleton().get_cmdline_user_args();
        self.mobile = Os::singleton().get_name().to_string() == "Android" || args.as_slice().iter().any(|a| a.to_string() == "--touch");
        for a in args.as_slice() {
            let a = a.to_string();
            if a == "--demo" {
                self.demo = true;
            } else if let Some(r) = a.strip_prefix("--room=") {
                self.demo_room = match r {
                    "combat" => Some(RoomKind::Combat),
                    "elite" => Some(RoomKind::Elite),
                    "boss" => Some(RoomKind::Boss),
                    "treasure" => Some(RoomKind::Treasure),
                    "shrine" => Some(RoomKind::Shrine),
                    "merchant" => Some(RoomKind::Merchant),
                    _ => None,
                };
            } else if let Some(b) = a.strip_prefix("--build=") {
                self.demo_build = match b {
                    "bogatyr" => vec!["rune_axe", "druzhina_mail", "perun_axe_pendant", "alatyr_shard"],
                    "volkhv" => vec!["ash_staff", "embroidered_shirt", "bird_amulet", "firebird_feather"],
                    "tinker" => vec!["yew_bow", "wolf_pelt", "wolf_fang", "invisibility_cap"],
                    "mixed" => vec!["mara_sickle", "wolf_pelt", "lunnitsa", "dead_water"],
                    _ => vec![],
                };
            } else if let Some(n) = a.strip_prefix("--seed=") {
                if let Ok(n) = n.parse() {
                    seed = n;
                }
            }
        }
        self.start_run(seed);
        godot_print!("Chernolesye: ready, seed={}", seed);
        self.base_mut().queue_redraw();
    }

    fn process(&mut self, delta: f64) {
        self.time += delta as f32;
        if !self.mobile { self.poll_edges(); }

        if self.pending.restart {
            let next = self.current_seed.wrapping_add(1);
            self.start_run(next);
            self.pending = Edges::default();
        }

        let input = match (self.demo, self.state.as_ref()) {
            (true, Some(st)) => st.bot_input(),
            _ => self.sim_input(),
        };
        self.accum += delta.min(0.1);
        let mut consumed = false;
        if let Some(state) = self.state.as_mut() {
            while self.accum >= DT as f64 {
                let accepts = state.accepts_input();
                let mut inp = input;
                if consumed || !accepts {
                    inp.attack = false;
                    inp.dash = false;
                    inp.skill = [false; 3];
                    inp.interact = false;
                }
                state.step(&inp);
                // Не теряем нажатие, пришедшее во время заморозки удара.
                consumed |= accepts;
                self.accum -= DT as f64;
            }
        }
        if consumed {
            self.pending = Edges::default();
        }
        self.base_mut().queue_redraw();
    }

    fn draw(&mut self) {
        let (Some(state), Some(assets)) = (self.state.as_ref(), self.assets.clone()) else { return };
        let shake = if state.shake > 0.1 {
            let t = state.tick as f32;
            Vector2::new((t * 12.9).sin(), (t * 17.3).cos()) * state.shake.min(10.0)
        } else {
            Vector2::ZERO
        };
        let mut painter = Painter { ci: self.to_gd().upcast::<Node2D>(), font: ThemeDb::singleton().get_fallback_font(), offset: shake };
        world_view::draw_world(&mut painter, &assets, state, self.time);
        painter.offset = Vector2::ZERO;
        hud::draw_hud(&mut painter, &assets, state, self.current_seed, self.time, self.mobile);
        if self.first_draw {
            self.first_draw = false;
            godot_print!("Chernolesye: first frame drawn");
        }
    }
}

impl ChernolesyeGame {
    fn start_run(&mut self, seed: u64) {
        self.current_seed = seed;
        let mut gs = GameState::new(seed);
        if !self.demo_build.is_empty() {
            gs.debug_equip(&self.demo_build);
        }
        if let Some(k) = self.demo_room {
            gs.debug_enter(k);
        }
        self.state = Some(gs);
        self.accum = 0.0;
    }

    fn poll_edges(&mut self) {
        let input = Input::singleton();
        let now = Edges {
            attack: input.is_mouse_button_pressed(MouseButton::LEFT),
            dash: input.is_key_pressed(Key::SHIFT) || input.is_key_pressed(Key::SPACE),
            skill: [input.is_key_pressed(Key::Q), input.is_key_pressed(Key::R), input.is_key_pressed(Key::F)],
            interact: input.is_key_pressed(Key::E),
            restart: input.is_key_pressed(Key::ENTER),
        };
        let was = self.held;
        self.pending.attack |= now.attack && !was.attack;
        self.pending.dash |= now.dash && !was.dash;
        for i in 0..3 {
            self.pending.skill[i] |= now.skill[i] && !was.skill[i];
        }
        self.pending.interact |= now.interact && !was.interact;
        let finished = self.state.as_ref().is_some_and(|s| s.outcome.is_some());
        self.pending.restart |= finished && now.restart && !was.restart;
        self.held = now;
    }

    fn sim_input(&self) -> SimInput {
        if self.mobile {
            let aim = self.state.as_ref().map(|s| {
                let pl = &s.player;
                self.touch_aim.or_else(|| s.enemies.iter().min_by(|a,b|
                    a.pos.dist(pl.pos).total_cmp(&b.pos.dist(pl.pos))).map(|e| e.pos))
                    .unwrap_or(pl.pos + if self.touch_move.len() > 0.1 { self.touch_move } else { pl.facing })
            }).unwrap_or(V2::ZERO);
            return SimInput { move_dir: self.touch_move, aim, attack: self.pending.attack,
                dash: self.pending.dash, skill: self.pending.skill, interact: self.pending.interact };
        }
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
        // мышь → мировые координаты; прицел — на уровне корпуса героя
        let m = self.base().get_local_mouse_position();
        let aim = V2::new((m.x - ORIGIN.0) / TW, (m.y + 20.0 - ORIGIN.1) / TH);
        SimInput { move_dir: mv, aim, attack: self.pending.attack, dash: self.pending.dash, skill: self.pending.skill, interact: self.pending.interact }
    }
}

#[godot_api]
impl ChernolesyeGame {
    #[func]
    fn mobile_input(&mut self, movement: Vector2, target: Vector2, mask: i32) {
        if !self.mobile { return; }
        self.touch_move = V2::new(movement.x, movement.y);
        if mask & 64 != 0 {
            self.touch_aim = Some(V2::new((target.x - ORIGIN.0) / TW, (target.y + 20.0 - ORIGIN.1) / TH));
        } else if mask & 31 != 0 { self.touch_aim = None; }
        self.pending.attack |= mask & 1 != 0;
        self.pending.dash |= mask & 2 != 0;
        for i in 0..3 { self.pending.skill[i] |= mask & (4 << i) != 0; }
        self.pending.interact |= mask & 32 != 0;
        self.pending.restart |= mask & 128 != 0 && self.state.as_ref().is_some_and(|s| s.outcome.is_some());
    }
}
