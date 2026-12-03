//! Стиль: славянское дарк-фэнтези.
//!
//! Правила стиля (подробно — в `docs/STYLE.md`):
//! 1. **Темнота — основа.** Фон почти чёрный, сцена читается за счёт тёплых
//!    островков света (лучины, жаровни) и холодных пятен Нави (болотные огни).
//! 2. **Материалы, а не цвета.** Каждый кирпичик комнаты сделан из материала
//!    (морёный дуб, мшистый камень, торф, береста, ржавое железо, кость),
//!    и палитра выводится из материала.
//! 3. **Три акцента:** огонь (жизнь, Сварог), кровь (цена), навий фиолет (смерть,
//!    колдовство). Акцент никогда не используется для фона.
//! 4. **Обжитое и брошенное.** Всё сделано руками и давно заброшено: резьба
//!    стёрта, обереги порваны, идолы покосились.

/// Цвет в линейных 0..1, без зависимостей от Godot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb(pub f32, pub f32, pub f32);

impl Rgb {
    pub const fn hex(h: u32) -> Rgb {
        Rgb(
            ((h >> 16) & 0xFF) as f32 / 255.0,
            ((h >> 8) & 0xFF) as f32 / 255.0,
            (h & 0xFF) as f32 / 255.0,
        )
    }
    pub fn scale(self, k: f32) -> Rgb {
        Rgb(self.0 * k, self.1 * k, self.2 * k)
    }
    pub fn mix(self, o: Rgb, t: f32) -> Rgb {
        Rgb(
            self.0 + (o.0 - self.0) * t,
            self.1 + (o.1 - self.1) * t,
            self.2 + (o.2 - self.2) * t,
        )
    }
}

/// Палитра. Названия — чтобы художник и код говорили на одном языке.
pub mod palette {
    use super::Rgb;
    // Фон и тени
    pub const VOID: Rgb = Rgb::hex(0x0B090B); // «Безлунье» — фон за пределами комнаты
    pub const SOOT: Rgb = Rgb::hex(0x1A1517); // «Сажа» — глубокие тени
    // Дерево
    pub const OAK_BLACK: Rgb = Rgb::hex(0x2A1D17); // морёный дуб
    pub const OAK: Rgb = Rgb::hex(0x4A3325); // старые доски
    pub const BIRCH: Rgb = Rgb::hex(0xB8AE98); // береста (редкий светлый акцент)
    // Камень и земля
    pub const STONE: Rgb = Rgb::hex(0x34333A); // мшистый валун
    pub const STONE_LIGHT: Rgb = Rgb::hex(0x4C4A52);
    pub const MOSS: Rgb = Rgb::hex(0x2E3A24); // мох
    pub const PEAT: Rgb = Rgb::hex(0x231C15); // торф, утоптанная земля
    pub const BOG: Rgb = Rgb::hex(0x1C2A22); // трясина
    // Металл и кость
    pub const IRON: Rgb = Rgb::hex(0x55555C);
    pub const RUST: Rgb = Rgb::hex(0x6B3A22);
    pub const BONE: Rgb = Rgb::hex(0xC9BFA4);
    // Акценты
    pub const EMBER: Rgb = Rgb::hex(0xD9822B); // огонь — жизнь
    pub const EMBER_HOT: Rgb = Rgb::hex(0xFFC46B);
    pub const BLOOD: Rgb = Rgb::hex(0x8E1B1B); // кровь — цена
    pub const NAV: Rgb = Rgb::hex(0x7A4FB8); // навий фиолет — смерть, колдовство
    pub const WISP: Rgb = Rgb::hex(0x8FE3C4); // болотный огонёк
    pub const FROST: Rgb = Rgb::hex(0x9DC3E6); // Мара, холод
    pub const GOLD: Rgb = Rgb::hex(0xC9A227); // лут, редкость
}

/// Материал определяет цвет, звук шагов и частицы при ударе.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Material {
    BlackOak,
    MossStone,
    Peat,
    BirchBark,
    Iron,
    Bone,
    Bog,
}

impl Material {
    pub fn base(self) -> Rgb {
        use palette::*;
        match self {
            Material::BlackOak => OAK_BLACK,
            Material::MossStone => STONE,
            Material::Peat => PEAT,
            Material::BirchBark => BIRCH,
            Material::Iron => IRON,
            Material::Bone => BONE,
            Material::Bog => BOG,
        }
    }
    /// Звук шагов (имя ресурса в `res://audio/steps/`).
    pub fn step_sfx(self) -> &'static str {
        match self {
            Material::BlackOak | Material::BirchBark => "wood",
            Material::MossStone => "stone",
            Material::Peat => "dirt",
            Material::Iron => "metal",
            Material::Bone => "bone",
            Material::Bog => "squelch",
        }
    }
}

/// Освещение комнаты: тёплый ключ + холодная заливка + плотность тумана.
#[derive(Clone, Copy, Debug)]
pub struct LightProfile {
    pub ambient: Rgb,
    pub ambient_strength: f32,
    pub key: Rgb,
    pub fog: Rgb,
    pub fog_density: f32,
}

/// Тема этажа: название, атмосфера, свет. Набор кирпичиков задаётся в `room_kit`.
#[derive(Clone, Copy, Debug)]
pub struct FloorTheme {
    pub id: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    pub light: LightProfile,
}

pub const FLOOR_1: FloorTheme = FloorTheme {
    id: "chernolesye",
    name: "Чернолесье",
    blurb: "Заброшенное городище на краю трясины. Частокол сгнил, капище осквернено, \
            а из болота по ночам выходят те, кого не отпели.",
    light: LightProfile {
        ambient: palette::BOG,
        ambient_strength: 0.35,
        key: palette::EMBER,
        fog: palette::WISP,
        fog_density: 0.18,
    },
};
