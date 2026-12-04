//! # navi_core
//!
//! Вся игровая логика «Чернолесья» — без единой зависимости от Godot.
//! Godot-слой (`navi_gd`) только кормит симуляцию вводом и рисует её состояние.
//! Благодаря этому всё, что здесь лежит, покрыто обычными `cargo test`.
//!
//! Модули:
//! - [`rng`]       — детерминированный ГПСЧ (PCG32), один сид = один забег;
//! - [`style`]     — палитра и материалы дарк-фэнтези стиля;
//! - [`room_kit`]  — «кирпичики» комнаты: пол, стены, двери, реквизит, ловушки;
//! - [`room`]      — сборка одной комнаты из кирпичиков;
//! - [`floor`]     — генерация этажа (пока только первый — Чернолесье);
//! - [`animation`] — таймлайны атак (замах / удар / откат, комбо);
//! - [`skills`]    — навыки и их параметры;
//! - [`items`]     — предметы и их сродства;
//! - [`class`]     — сборка класса из надетых предметов;
//! - [`world`]     — пошаговая симуляция боя внутри этажа;
//! - [`rig`]       — скелетная анимация персонажей (позы из состояния боя).

pub mod animation;
pub mod attack_visual;
pub mod combat_geometry;
pub mod class;
pub mod floor;
pub mod enemy_frames;
pub mod hero_frames;
pub mod items;
pub mod math;
pub mod rig;
pub mod rng;
pub mod room;
pub mod room_kit;
pub mod skills;
pub mod style;
pub mod world;

/// Частота фиксированного шага симуляции. Все длительности в кадрах — при 60 к/с.
pub const TICKS_PER_SECOND: u32 = 60;
pub const DT: f32 = 1.0 / TICKS_PER_SECOND as f32;
