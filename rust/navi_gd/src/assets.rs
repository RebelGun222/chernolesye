//! Загрузка текстур: окружение, части персонажей (с пивотами из rig_data), портреты.

use std::collections::HashMap;

use godot::classes::Texture2D;
use godot::prelude::*;
use godot::tools::try_load;

use crate::rig_data::PARTS;

pub struct Part {
    pub tex: Gd<Texture2D>,
    pub pivot: Vector2,
}

pub struct Assets {
    pub env: HashMap<String, Gd<Texture2D>>,
    pub parts: HashMap<&'static str, Part>,
    pub portraits: HashMap<&'static str, Gd<Texture2D>>,
}

fn tex(path: &str) -> Option<Gd<Texture2D>> {
    match try_load::<Texture2D>(&GString::from(path)) {
        Ok(t) => Some(t),
        Err(_) => {
            godot_warn!("Чернолесье: не найдена текстура {path}");
            None
        }
    }
}

pub const ENV_NAMES: &[&str] = &[
    "floor_dirt", "floor_moss", "floor_planks", "floor_flagstone", "floor_gat", "floor_bog", "floor_stakes", "floor_embers",
    "wall_palisade", "wall_log", "wall_fieldstone",
];
pub const PROP_NAMES: &[&str] = &[
    "idol", "brazier", "torch", "chest", "altar", "well", "cauldron", "skullpole", "runestone", "bones", "stump", "barrels", "bench", "web", "peddler",
];

impl Assets {
    pub fn load() -> Self {
        let mut env = HashMap::new();
        for base in ENV_NAMES {
            for v in 0..3 {
                let name = format!("{base}_{v}");
                if let Some(t) = tex(&format!("res://art/env/{name}.png")) {
                    env.insert(name, t);
                }
            }
        }
        for v in 0..4 {
            let name = format!("tree_spruce_{v}");
            if let Some(t) = tex(&format!("res://art/env/{name}.png")) {
                env.insert(name, t);
            }
        }
        for v in 0..3 {
            let name = format!("tree_oak_{v}");
            if let Some(t) = tex(&format!("res://art/env/{name}.png")) {
                env.insert(name, t);
            }
        }
        for p in PROP_NAMES {
            let name = format!("prop_{p}");
            if let Some(t) = tex(&format!("res://art/env/{name}.png")) {
                env.insert(name, t);
            }
        }
        for name in ["shadow", "light_soft"] {
            if let Some(t) = tex(&format!("res://art/env/{name}.png")) {
                env.insert(name.into(), t);
            }
        }

        let mut parts = HashMap::new();
        for &(key, px, py) in PARTS {
            if let Some(t) = tex(&format!("res://art/chars/{key}.png")) {
                parts.insert(key, Part { tex: t, pivot: Vector2::new(px, py) });
            }
        }

        let frame_count = parts.keys().filter(|key| key.starts_with("hero_frame/") || key.starts_with("hero_hand/")).count();
        if frame_count == 24 {
            godot_print!("Chernolesye: hero atlas ready (24/24)");
        } else {
            godot_error!("Chernolesye: incomplete hero atlas ({}/24)", frame_count);
        }

        let upyr_count = parts.keys().filter(|key| key.starts_with("upyr_frame/")).count();
        if upyr_count == 22 {
            godot_print!("Chernolesye: upyr atlas ready (22/22)");
        } else {
            godot_error!("Chernolesye: incomplete upyr atlas ({}/22)", upyr_count);
        }

        let mut portraits = HashMap::new();
        for k in ["warrior", "mage", "tinker", "outcast"] {
            if let Some(t) = tex(&format!("res://art/portraits/{k}.png")) {
                portraits.insert(k, t);
            }
        }
        Assets { env, parts, portraits }
    }

    pub fn env(&self, name: &str) -> Option<&Gd<Texture2D>> {
        self.env.get(name)
    }

    /// Вариант текстуры по координатам — детерминированно.
    pub fn env_variant(&self, base: &str, x: i32, y: i32, salt: u32, count: u32) -> Option<&Gd<Texture2D>> {
        let h = (x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663) ^ salt.wrapping_mul(83_492_791);
        let v = h % count.max(1);
        self.env.get(&format!("{base}_{v}"))
    }
}
