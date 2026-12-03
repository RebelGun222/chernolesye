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
mod hud;
mod paint;
mod rig_data;
mod world_view;

use std::rc::Rc;

use godot::classes::{INode2D, Input, Node2D, ThemeDb, Time};
use godot::global::{Key, MouseButton};
use godot::prelude::*;

use navi_core::math::V2;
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
        }
    }

    fn ready(&mut self) {
        self.assets = Some(Rc::new(Assets::load()));
        let seed = if self.seed != 0 { self.seed as u64 } else { Time::singleton().get_ticks_usec() ^ 0x5EED };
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
                    inp.dash = false;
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
        hud::draw_hud(&mut painter, &assets, state, self.current_seed, self.time);
    }
}

impl ChernolesyeGame {
    fn start_run(&mut self, seed: u64) {
        self.current_seed = seed;
        self.state = Some(GameState::new(seed));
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
