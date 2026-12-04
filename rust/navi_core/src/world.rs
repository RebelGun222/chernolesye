//! Симуляция забега: игрок, враги, удары, навыки, переходы между комнатами.
//!
//! Шаг фиксированный (1/60 с). Godot вызывает [`GameState::step`] с вводом
//! и рисует публичные поля. Координаты — в тайлах, центр клетки (x, y) = (x+0.5, y+0.5).

use crate::animation::{ComboState, HitShape, Phase, WeaponKind};
use crate::class::{class_def, compute_build, Build};
use crate::floor::{generate_floor_1, Floor};
use crate::items::{item, roll_item, Affinity, Equipment};
use crate::math::{wrap_angle, V2};
use crate::rng::Rng;
use crate::room::{Room, RoomKind, CENTER};
use crate::room_kit::{prop_def, Dir, Interaction, Tile};
use crate::skills::{extra_buff, skill, BuffKind, Element, SkillId, SkillShape};
use crate::style::{palette, Rgb};
use crate::DT;

// ---------------------------------------------------------------------------
// Ввод
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// Направление движения (не обязательно нормированное).
    pub move_dir: V2,
    /// Точка прицела в координатах комнаты (тайлы).
    pub aim: V2,
    /// Нажатия (фронт), а не удержание.
    pub attack: bool,
    pub skill: [bool; 3],
    pub interact: bool,
    /// Рывок (Shift / Пробел).
    pub dash: bool,
}

// ---------------------------------------------------------------------------
// Враги
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    /// Упырь: быстрый, кусает вблизи.
    Upyr,
    /// Болотник: медленный, бьёт по площади.
    Bolotnik,
    /// Навка: держит дистанцию, пускает болотные огоньки.
    Navka,
    /// Волколак (элита): прыжки-рывки.
    Volkolak,
    /// Лихо Одноглазое (хозяин этажа): удар оземь и таран.
    Likho,
}

#[derive(Clone, Copy, Debug)]
pub struct EnemyDef {
    pub name: &'static str,
    pub hp: f32,
    pub speed: f32,
    pub radius: f32,
    pub damage: f32,
    pub range: f32,
    pub windup: u16,
    pub recover: u16,
    pub color: Rgb,
}

pub fn enemy_def(k: EnemyKind) -> EnemyDef {
    match k {
        EnemyKind::Upyr => EnemyDef { name: "Упырь", hp: 22.0, speed: 3.2, radius: 0.32, damage: 8.0, range: 0.9, windup: 20, recover: 30, color: palette::BONE.mix(palette::BLOOD, 0.4) },
        EnemyKind::Bolotnik => EnemyDef { name: "Болотник", hp: 45.0, speed: 1.8, radius: 0.45, damage: 14.0, range: 1.4, windup: 32, recover: 40, color: palette::MOSS.scale(1.6) },
        EnemyKind::Navka => EnemyDef { name: "Навка", hp: 16.0, speed: 2.6, radius: 0.3, damage: 7.0, range: 6.0, windup: 24, recover: 70, color: palette::WISP.scale(0.8) },
        EnemyKind::Volkolak => EnemyDef { name: "Волколак", hp: 90.0, speed: 4.0, radius: 0.45, damage: 12.0, range: 4.0, windup: 26, recover: 40, color: palette::IRON.scale(1.4) },
        EnemyKind::Likho => EnemyDef { name: "Лихо Одноглазое", hp: 420.0, speed: 2.4, radius: 0.9, damage: 18.0, range: 2.6, windup: 40, recover: 45, color: palette::SOOT.mix(palette::BONE, 0.35) },
    }
}

/// Общий контракт удара для симуляции и предупреждения на земле.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrikeArea {
    pub center: V2,
    pub radius: f32,
}

impl StrikeArea {
    /// Радиус предупреждения включает радиус игрока: вход центра в область опасен.
    pub fn danger_radius(self) -> f32 { self.radius + PLAYER_RADIUS }
    pub fn hits(self, player: V2) -> bool { player.dist(self.center) <= self.danger_radius() }
}

pub fn enemy_strike_area(kind: EnemyKind, pos: V2, dir: V2) -> Option<StrikeArea> {
    let def = enemy_def(kind);
    match kind {
        EnemyKind::Navka => None,
        EnemyKind::Bolotnik | EnemyKind::Likho => Some(StrikeArea {
            center: pos + dir * (def.radius + 0.4),
            radius: if kind == EnemyKind::Likho { 2.6 } else { 1.3 },
        }),
        _ => Some(StrikeArea { center: pos + dir * def.radius, radius: def.range }),
    }
}

fn charge_frames(kind: EnemyKind) -> u16 {
    if kind == EnemyKind::Likho { 40 } else { 22 }
}

fn charge_step(kind: EnemyKind, dir: V2) -> V2 {
    dir * (enemy_def(kind).speed * 3.2 * DT)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EnemyState {
    Chase,
    Windup { frames: u16, dir: V2, charge: bool },
    Charging { frames: u16, dir: V2 },
    Recover { frames: u16 },
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub id: u32,
    pub kind: EnemyKind,
    pub pos: V2,
    pub knock: V2,
    pub hp: f32,
    pub max_hp: f32,
    pub state: EnemyState,
    pub last_swing: u32,
    pub slow: f32,
    pub flash: u16,
    /// Чередование атак у Лиха.
    pub pattern: u8,
    /// Скорость за последний шаг (тайлы/с) — для анимации ходьбы.
    pub vel: V2,
    /// Фаза шага для анимации ходьбы.
    pub walk_phase: f32,
    /// Куда смотрит (−1 влево, +1 вправо), старый риг.
    pub facing_x: f32,
    /// Полное направление для рисованных ракурсов; фиксируется при атаке.
    pub facing_dir: V2,
}

/// Труп для анимации смерти.
#[derive(Clone, Copy, Debug)]
pub struct Corpse {
    pub kind: EnemyKind,
    pub pos: V2,
    pub facing_x: f32,
    pub age: f32,
}

// ---------------------------------------------------------------------------
// Снаряды, зоны, эффекты
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Projectile {
    pub pos: V2,
    pub vel: V2,
    pub radius: f32,
    pub damage: f32,
    pub pierce: u8,
    pub from_player: bool,
    pub element: Element,
    pub life: f32,
    pub hit: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct Zone {
    pub pos: V2,
    pub radius: f32,
    pub dps: f32,
    pub time_left: f32,
    pub element: Element,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectKind {
    /// Расходящееся кольцо (удар оземь, волна).
    Ring { radius: f32 },
    /// Искры попадания.
    Spark,
    /// Всплывающее число урона.
    Number { value: f32 },
}

#[derive(Clone, Copy, Debug)]
pub struct Effect {
    pub kind: EffectKind,
    pub pos: V2,
    pub color: Rgb,
    pub age: f32,
    pub duration: f32,
}

// ---------------------------------------------------------------------------
// Игрок
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Cast {
    pub skill: SkillId,
    pub frame: u16,
    pub dir: V2,
    pub target: V2,
}

#[derive(Clone, Debug)]
pub struct DashState {
    pub dir: V2,
    pub remaining: f32,
    pub width: f32,
    pub damage: f32,
    pub element: Element,
    pub hit: Vec<u32>,
    pub repeats: u8,
    pub distance: f32,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub pos: V2,
    pub facing: V2,
    pub hp: f32,
    pub spirit: f32,
    pub equipment: Equipment,
    pub blessings: [u32; 4],
    pub build: Build,
    pub combo: ComboState,
    pub swing_dir: V2,
    pub swing_lunge_done: f32,
    pub swept: Option<(f32, f32)>,
    pub cast: Option<Cast>,
    pub dash: Option<DashState>,
    pub cooldowns: [f32; 3],
    pub iframes: u16,
    pub buffs: Vec<(BuffKind, f32)>,
    pub hazard_tick: f32,
    /// Скорость за последний шаг (тайлы/с).
    pub vel: V2,
    pub walk_phase: f32,
    /// Перезарядка рывка (Shift/Пробел).
    pub dash_cd: f32,
    /// Накопитель для скорости атаки (дробные кадры).
    pub attack_accum: f32,
    /// Сколько секунд назад получил урон (для анимации).
    pub hurt_timer: f32,
}

pub const PLAYER_RADIUS: f32 = 0.3;
pub const MAX_SPIRIT: f32 = 100.0;

impl Player {
    fn buff_sum(&self, f: impl Fn(&BuffKind) -> Option<f32>) -> f32 {
        self.buffs.iter().filter_map(|(b, _)| f(b)).sum()
    }
    pub fn fury(&self) -> f32 {
        1.0 + self.buff_sum(|b| if let BuffKind::Fury(x) = b { Some(*x) } else { None })
    }
    pub fn ward(&self) -> f32 {
        self.buff_sum(|b| if let BuffKind::Ward(x) = b { Some(*x) } else { None }).min(0.8)
    }
    pub fn haste(&self) -> f32 {
        1.0 + self.buff_sum(|b| if let BuffKind::Haste(x) = b { Some(*x) } else { None })
    }
    pub fn lifesteal(&self) -> f32 {
        self.build.lifesteal + self.buff_sum(|b| if let BuffKind::Lifesteal(x) = b { Some(*x) } else { None })
    }
    pub fn skill_in_slot(&self, slot: usize) -> Option<SkillId> {
        match slot {
            0 => Some(self.build.q),
            1 => self.build.r,
            _ => self.build.f,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Victory,
    Death,
}

// ---------------------------------------------------------------------------
// Состояние забега
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct GameState {
    pub floor: Floor,
    pub room: usize,
    pub visited: Vec<bool>,
    pub cleared: Vec<bool>,
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub projectiles: Vec<Projectile>,
    pub zones: Vec<Zone>,
    pub effects: Vec<Effect>,
    pub corpses: Vec<Corpse>,
    pub log: Vec<String>,
    pub hitstop: u16,
    pub shake: f32,
    pub tick: u64,
    pub outcome: Option<Outcome>,
    rng: Rng,
    next_id: u32,
}

impl GameState {
    pub fn new(seed: u64) -> Self {
        let floor = generate_floor_1(seed);
        let n = floor.rooms.len();
        let mut equipment = Equipment::default();
        // Стартовая вещь — ржавый меч, чтобы было чем бить; сродства 3 → всё ещё Изгой.
        equipment.equip(item("rusty_sword").expect("rusty_sword"));
        let build = compute_build(&equipment, [0; 4]);
        let start = floor.start;
        let mut gs = GameState {
            player: Player {
                pos: V2::ZERO,
                facing: V2::new(1.0, 0.0),
                hp: build.max_hp,
                spirit: MAX_SPIRIT,
                equipment,
                blessings: [0; 4],
                build,
                combo: ComboState::default(),
                swing_dir: V2::new(1.0, 0.0),
                swing_lunge_done: 0.0,
                swept: None,
                cast: None,
                dash: None,
                cooldowns: [0.0; 3],
                iframes: 0,
                buffs: Vec::new(),
                hazard_tick: 0.0,
                vel: V2::ZERO,
                walk_phase: 0.0,
                dash_cd: 0.0,
                attack_accum: 0.0,
                hurt_timer: 10.0,
            },
            room: start,
            visited: vec![false; n],
            cleared: vec![false; n],
            enemies: Vec::new(),
            projectiles: Vec::new(),
            zones: Vec::new(),
            effects: Vec::new(),
            corpses: Vec::new(),
            log: vec![format!("{} — {}", floor.theme.name, floor.theme.blurb)],
            hitstop: 0,
            shake: 0.0,
            tick: 0,
            outcome: None,
            rng: Rng::new(seed ^ 0xC0FF_EE00),
            next_id: 1,
            floor,
        };
        let spot = gs.free_spot_near((CENTER.0, CENTER.1 + 2));
        gs.enter_room(start, spot);
        gs
    }

    pub fn current_room(&self) -> &Room {
        &self.floor.rooms[self.room]
    }

    fn say(&mut self, s: impl Into<String>) {
        self.log.push(s.into());
        if self.log.len() > 50 {
            self.log.remove(0);
        }
    }

    fn free_spot_near(&self, (x, y): (i32, i32)) -> V2 {
        let room = self.current_room();
        for r in 0..8 {
            for dy in -r..=r {
                for dx in -r..=r {
                    if room.passable(x + dx, y + dy) && !matches!(room.tile(x + dx, y + dy), Tile::Door(_)) {
                        return V2::new((x + dx) as f32 + 0.5, (y + dy) as f32 + 0.5);
                    }
                }
            }
        }
        V2::new(x as f32 + 0.5, y as f32 + 0.5)
    }

    fn enter_room(&mut self, idx: usize, pos: V2) {
        self.room = idx;
        self.player.pos = pos;
        self.player.dash = None;
        self.projectiles.clear();
        self.zones.clear();
        self.enemies.clear();
        self.corpses.clear();
        let first = !self.visited[idx];
        self.visited[idx] = true;
        let kind = self.current_room().kind;
        if first {
            self.say(format!("{} ({})", kind.name_ru(), self.current_room().shape.name_ru()));
        }
        if !kind.has_enemies() {
            self.cleared[idx] = true;
        } else if !self.cleared[idx] {
            self.spawn_enemies();
        }
    }

    fn spawn_enemies(&mut self) {
        let spawns = self.current_room().spawns.clone();
        let kind = self.current_room().kind;
        for s in spawns {
            let ek = match (kind, s.elite) {
                (RoomKind::Boss, _) => EnemyKind::Likho,
                (_, true) => EnemyKind::Volkolak,
                _ => [EnemyKind::Upyr, EnemyKind::Upyr, EnemyKind::Bolotnik, EnemyKind::Navka][self.rng.range(0, 4) as usize],
            };
            let def = enemy_def(ek);
            self.enemies.push(Enemy {
                id: self.next_id,
                kind: ek,
                pos: V2::new(s.x as f32 + 0.5, s.y as f32 + 0.5),
                knock: V2::ZERO,
                hp: def.hp,
                max_hp: def.hp,
                state: EnemyState::Recover { frames: 40 + self.rng.range(0, 30) as u16 },
                last_swing: 0,
                slow: 0.0,
                flash: 0,
                pattern: 0,
                vel: V2::ZERO,
                walk_phase: 0.0,
                facing_x: 1.0,
                facing_dir: V2::new(0.0, 1.0),
            });
            self.next_id += 1;
        }
        if kind == RoomKind::Boss {
            self.say("Из тумана поднимается Лихо Одноглазое.");
        }
    }

    // -----------------------------------------------------------------------
    // Столкновения
    // -----------------------------------------------------------------------

    fn passable_for(&self, x: i32, y: i32, player: bool) -> bool {
        let room = self.current_room();
        match room.tile(x, y) {
            Tile::Door(_) => player && self.cleared[self.room],
            _ => room.passable(x, y),
        }
    }

    fn circle_free(&self, p: V2, r: f32, player: bool) -> bool {
        let corners = [(-r, -r), (r, -r), (-r, r), (r, r)];
        corners.iter().all(|(dx, dy)| self.passable_for((p.x + dx).floor() as i32, (p.y + dy).floor() as i32, player))
    }

    /// Сдвиг с раздельными осями — скольжение вдоль стен.
    fn slide(&self, from: V2, delta: V2, r: f32, player: bool) -> V2 {
        let mut p = from;
        let tx = V2::new(p.x + delta.x, p.y);
        if self.circle_free(tx, r, player) {
            p = tx;
        }
        let ty = V2::new(p.x, p.y + delta.y);
        if self.circle_free(ty, r, player) {
            p = ty;
        }
        p
    }

    /// Текущий прогноз траектории тарана до препятствия, без изменения мира.
    /// На замахе враг может поворачиваться, поэтому это прогноз текущего направления.
    pub fn enemy_charge_preview(&self, enemy: &Enemy) -> Vec<V2> {
        let (frames, dir) = match enemy.state {
            EnemyState::Windup { dir, charge: true, .. } => (charge_frames(enemy.kind), dir),
            EnemyState::Charging { frames, dir } => (frames, dir),
            _ => return Vec::new(),
        };
        let mut path = vec![enemy.pos];
        let mut pos = enemy.pos;
        let delta = charge_step(enemy.kind, dir);
        for _ in 0..=frames {
            let next = self.slide(pos, delta, enemy_def(enemy.kind).radius, false);
            if next.dist(pos) < 0.01 { break; }
            path.push(next);
            pos = next;
        }
        path
    }

    /// Ввод не потребляется во время hitstop или после завершения забега.
    pub fn accepts_input(&self) -> bool { self.outcome.is_none() && self.hitstop == 0 }

    fn tile_at(&self, p: V2) -> Tile {
        self.current_room().tile(p.x.floor() as i32, p.y.floor() as i32)
    }

    // -----------------------------------------------------------------------
    // Главный шаг
    // -----------------------------------------------------------------------

    pub fn step(&mut self, input: &Input) {
        if self.outcome.is_some() {
            return;
        }
        self.tick += 1;
        self.shake *= 0.85;
        if self.hitstop > 0 {
            // Заморозка на попадании: мир стоит, эффекты продолжают жить.
            self.hitstop -= 1;
            self.update_effects();
            return;
        }
        self.update_player(input);
        self.update_enemies();
        self.update_projectiles();
        self.update_zones();
        self.update_effects();
        self.check_clear();
        self.check_doors();
        if self.player.hp <= 0.0 {
            self.player.hp = 0.0;
            self.outcome = Some(Outcome::Death);
            self.say("Чернолесье забрало ещё одного.");
        }
    }

    fn recompute_build(&mut self) {
        let old_max = self.player.build.max_hp;
        self.player.build = compute_build(&self.player.equipment, self.player.blessings);
        let new_max = self.player.build.max_hp;
        if new_max > old_max {
            self.player.hp += new_max - old_max;
        }
        self.player.hp = self.player.hp.min(new_max);
        self.player.combo = ComboState::default();
        let name = class_def(self.player.build.class).name;
        self.say(format!("Класс: {name}"));
    }

    fn update_player(&mut self, input: &Input) {
        let aim_dir = (input.aim - self.player.pos).norm();
        if aim_dir != V2::ZERO {
            self.player.facing = aim_dir;
        }
        // таймеры
        for c in &mut self.player.cooldowns {
            *c = (*c - DT).max(0.0);
        }
        self.player.iframes = self.player.iframes.saturating_sub(1);
        self.player.dash_cd = (self.player.dash_cd - DT).max(0.0);
        self.player.hurt_timer += DT;
        let pos_before = self.player.pos;
        self.player.buffs.iter_mut().for_each(|(_, t)| *t -= DT);
        self.player.buffs.retain(|(_, t)| *t > 0.0);
        self.player.spirit = (self.player.spirit + self.player.build.spirit_regen * DT).min(MAX_SPIRIT);

        if input.interact {
            self.interact();
        }

        // Рывок Shift/Пробел: отменяет удар, но не каст.
        if input.dash && self.player.dash.is_none() && self.player.cast.is_none() && self.player.dash_cd <= 0.0 {
            let dir = if input.move_dir.len() > 0.1 { input.move_dir.norm() } else { self.player.facing };
            let distance = self.player.build.dash_distance;
            self.player.combo = ComboState { swing_id: self.player.combo.swing_id, ..ComboState::default() };
            self.player.dash = Some(DashState { dir, remaining: distance, width: 0.0, damage: 0.0, element: Element::Physical, hit: Vec::new(), repeats: 0, distance });
            self.player.dash_cd = self.player.build.dash_cooldown;
            self.player.iframes = self.player.iframes.max(14);
        }

        // рывок имеет приоритет над всем
        if self.player.dash.is_some() {
            self.update_dash();
            self.track_player_motion(pos_before);
            return;
        }

        // навыки
        for slot in 0..3 {
            if input.skill[slot] {
                self.try_cast(slot, input.aim);
            }
        }
        if let Some(mut cast) = self.player.cast {
            let def = skill(cast.skill);
            if cast.frame == def.cast_windup {
                self.execute_skill(cast);
            }
            cast.frame += 1;
            self.player.cast = if cast.frame >= def.cast_windup + def.cast_recovery || self.player.dash.is_some() { None } else { Some(cast) };
            self.track_player_motion(pos_before);
            return;
        }

        // атака
        let combo = self.player.build.weapon.combo();
        if input.attack {
            let before = self.player.combo.swing_id;
            self.player.combo.press(combo);
            if self.player.combo.swing_id != before {
                self.begin_swing();
            }
        }
        // Скорость атаки: за шаг проигрываем attack_speed кадров (дробная часть копится).
        self.player.attack_accum += self.player.build.attack_speed;
        while self.player.attack_accum >= 1.0 {
            self.player.attack_accum -= 1.0;
            let before = self.player.combo.swing_id;
            self.player.combo.tick(combo);
            if self.player.combo.swing_id != before {
                self.begin_swing();
            }
            self.resolve_swing();
        }
        if !self.player.combo.playing {
            self.player.attack_accum = 0.0;
        }

        // движение
        let tile = self.tile_at(self.player.pos);
        let hazard_mult = if let Tile::Hazard(h) = tile { h.speed_mult() } else { 1.0 };
        let attack_mult = if self.player.combo.playing { 0.35 } else { 1.0 };
        let speed = self.player.build.speed * self.player.haste() * hazard_mult * attack_mult;
        let delta = input.move_dir.norm() * (speed * DT);
        self.player.pos = self.slide(self.player.pos, delta, PLAYER_RADIUS, true);

        // опасности
        if let Tile::Hazard(h) = tile {
            self.player.hazard_tick -= DT;
            if h.dps() > 0.0 && self.player.hazard_tick <= 0.0 {
                self.player.hazard_tick = 1.0;
                self.hurt_player(h.dps(), None);
            }
        } else {
            self.player.hazard_tick = 0.0;
        }
        self.track_player_motion(pos_before);
    }

    fn track_player_motion(&mut self, before: V2) {
        let d = self.player.pos - before;
        self.player.vel = d * (1.0 / DT);
        self.player.walk_phase += d.len() * 2.2;
    }

    fn begin_swing(&mut self) {
        self.player.swing_dir = self.player.facing;
        self.player.swing_lunge_done = 0.0;
        self.player.swept = None;
    }

    fn resolve_swing(&mut self) {
        let weapon = self.player.build.weapon;
        let combo = weapon.combo();
        let Some(anim) = self.player.combo.current(combo).copied() else { return };
        let pose = anim.pose(self.player.combo.frame);
        let dir = self.player.swing_dir;

        // рывок тела
        let lunge_step = pose.lunge - self.player.swing_lunge_done;
        if lunge_step.abs() > 1e-4 {
            self.player.pos = self.slide(self.player.pos, dir * lunge_step, PLAYER_RADIUS, true);
            self.player.swing_lunge_done = pose.lunge;
        }
        if pose.phase != Phase::Active {
            return;
        }
        let (lo, hi) = match self.player.swept {
            None => (pose.angle.min(anim.pose(anim.windup).angle), pose.angle.max(anim.pose(anim.windup).angle)),
            Some((lo, hi)) => (lo.min(pose.angle), hi.max(pose.angle)),
        };
        self.player.swept = Some((lo, hi));
        let swing = self.player.combo.swing_id;
        let dmg = weapon.base_damage() * anim.damage_mult * self.player.build.damage_mult * self.player.fury();
        let first_active = self.player.combo.frame == anim.windup;

        if let HitShape::Projectile { speed, radius, pierce } = anim.shape {
            if first_active {
                self.projectiles.push(Projectile {
                    pos: self.player.pos + dir * 0.5,
                    vel: dir * speed,
                    radius,
                    damage: dmg,
                    pierce,
                    from_player: true,
                    element: if weapon == WeaponKind::Staff { Element::Nav } else { Element::Physical },
                    life: 1.5,
                    hit: Vec::new(),
                });
            }
            return;
        }

        let ppos = self.player.pos;
        let mut hits = Vec::new();
        for (i, e) in self.enemies.iter().enumerate() {
            if e.last_swing == swing {
                continue;
            }
            let r = enemy_def(e.kind).radius;
            let to = e.pos - ppos;
            let d = to.len();
            let hit = match anim.shape {
                HitShape::Arc => {
                    if d > anim.reach + r {
                        false
                    } else if d < 0.6 {
                        true
                    } else {
                        let rel = wrap_angle(to.angle() - dir.angle());
                        let tol = (r / d).atan();
                        if hi - lo >= std::f32::consts::TAU - 0.01 {
                            true
                        } else {
                            rel >= lo - tol && rel <= hi + tol
                        }
                    }
                }
                HitShape::Thrust { width } => {
                    let along = to.dot(dir);
                    let perp = (to - dir * along).len();
                    along > -r && along <= anim.reach + r && perp <= width / 2.0 + r
                }
                HitShape::Slam => {
                    let c = ppos + dir * (anim.reach * 0.8);
                    e.pos.dist(c) <= anim.reach + r
                }
                HitShape::Projectile { .. } => false,
            };
            if hit {
                hits.push(i);
            }
        }
        if anim.shape == HitShape::Slam && first_active {
            self.effects.push(Effect { kind: EffectKind::Ring { radius: anim.reach }, pos: ppos + dir * (anim.reach * 0.8), color: anim.trail, age: 0.0, duration: 0.35 });
            self.shake += anim.shake * 0.5;
        }
        if !hits.is_empty() {
            self.hitstop = anim.hitstop + self.player.build.hitstop_bonus;
            self.shake += anim.shake;
        }
        let kb = anim.knockback * self.player.build.knockback_mult;
        for i in hits {
            self.enemies[i].last_swing = swing;
            let away = (self.enemies[i].pos - ppos).norm();
            self.damage_enemy(i, dmg, away * kb, Element::Physical);
        }
    }

    fn try_cast(&mut self, slot: usize, aim: V2) {
        if self.player.cast.is_some() || self.player.combo.playing {
            return;
        }
        let Some(id) = self.player.skill_in_slot(slot) else { return };
        let def = skill(id);
        if self.player.cooldowns[slot] > 0.0 || self.player.spirit < def.cost || self.player.hp <= def.hp_cost {
            return;
        }
        self.player.spirit -= def.cost;
        self.player.hp -= def.hp_cost;
        self.player.cooldowns[slot] = def.cooldown * (1.0 - self.player.build.cdr);
        let dir = (aim - self.player.pos).norm();
        self.player.cast = Some(Cast { skill: id, frame: 0, dir: if dir == V2::ZERO { self.player.facing } else { dir }, target: aim });
    }

    fn skill_damage(&self, id: SkillId) -> f32 {
        let d = skill(id);
        let pts = self.player.build.aff[d.scaling as usize] as f32;
        d.base_damage * (1.0 + d.per_point * pts) * self.player.build.damage_mult * self.player.build.skill_damage_mult * self.player.fury()
    }

    fn execute_skill(&mut self, cast: Cast) {
        let def = skill(cast.skill);
        let dmg = self.skill_damage(cast.skill);
        let ppos = self.player.pos;
        let color = def.element.color();
        match def.shape {
            SkillShape::Slam { radius } => self.area_hit(ppos, radius, dmg, def.element, color),
            SkillShape::SlamBuff { radius, kind, duration } => {
                self.area_hit(ppos, radius, dmg, def.element, color);
                self.player.buffs.push((kind, duration));
            }
            SkillShape::Dash { distance, width } => {
                self.player.dash = Some(DashState {
                    dir: cast.dir,
                    remaining: distance,
                    width,
                    damage: dmg,
                    element: def.element,
                    hit: Vec::new(),
                    repeats: if cast.skill == SkillId::RiverRaid { 1 } else { 0 },
                    distance,
                });
                self.player.iframes = self.player.iframes.max(20);
            }
            SkillShape::Projectile { speed, radius, count, spread_deg, pierce } => {
                let base = cast.dir.angle();
                for k in 0..count {
                    let off = if count > 1 { (k as f32 / (count - 1) as f32 - 0.5) * spread_deg.to_radians() } else { 0.0 };
                    let d = V2::from_angle(base + off);
                    self.projectiles.push(Projectile { pos: ppos + d * 0.5, vel: d * speed, radius, damage: dmg, pierce, from_player: true, element: def.element, life: 2.5, hit: Vec::new() });
                }
            }
            SkillShape::Zone { range, radius, duration } => {
                let off = cast.target - ppos;
                let pos = if off.len() > range { ppos + off.norm() * range } else { cast.target };
                self.zones.push(Zone { pos, radius, dps: dmg, time_left: duration, element: def.element });
            }
            SkillShape::Buff { kind, duration } => {
                self.player.buffs.push((kind, duration));
                if let Some(extra) = extra_buff(cast.skill) {
                    self.player.buffs.push(extra);
                }
                self.effects.push(Effect { kind: EffectKind::Ring { radius: 1.2 }, pos: ppos, color, age: 0.0, duration: 0.5 });
            }
        }
    }

    fn area_hit(&mut self, c: V2, radius: f32, dmg: f32, el: Element, color: Rgb) {
        self.effects.push(Effect { kind: EffectKind::Ring { radius }, pos: c, color, age: 0.0, duration: 0.4 });
        self.shake += 4.0;
        let targets: Vec<usize> = (0..self.enemies.len())
            .filter(|&i| self.enemies[i].pos.dist(c) <= radius + enemy_def(self.enemies[i].kind).radius)
            .collect();
        if !targets.is_empty() {
            self.hitstop = 6;
        }
        for i in targets {
            let away = (self.enemies[i].pos - c).norm();
            self.damage_enemy(i, dmg, away * 1.2 * self.player.build.knockback_mult, el);
        }
    }

    fn update_dash(&mut self) {
        let Some(mut dash) = self.player.dash.take() else { return };
        let step = (18.0 * DT).min(dash.remaining);
        let before = self.player.pos;
        self.player.pos = self.slide(before, dash.dir * step, PLAYER_RADIUS, true);
        let moved = self.player.pos.dist(before);
        dash.remaining -= step;
        self.player.iframes = self.player.iframes.max(2);
        if dash.damage > 0.0 {
            let ppos = self.player.pos;
            let mut hits = Vec::new();
            for (i, e) in self.enemies.iter().enumerate() {
                if !dash.hit.contains(&e.id) && e.pos.dist(ppos) <= dash.width / 2.0 + enemy_def(e.kind).radius + PLAYER_RADIUS {
                    hits.push(i);
                }
            }
            for i in hits {
                dash.hit.push(self.enemies[i].id);
                let side = (self.enemies[i].pos - ppos).norm();
                self.damage_enemy(i, dash.damage, side * 0.8, dash.element);
                self.hitstop = 3;
            }
        }
        let blocked = moved < step * 0.2;
        if dash.remaining <= 0.0 || blocked {
            if dash.element == Element::Frost {
                // Морок: выход из тумана — ледяная волна
                let d = dash.damage;
                self.area_hit(self.player.pos, 2.0, d * 0.6, Element::Frost, Element::Frost.color());
            }
            if dash.repeats > 0 {
                dash.repeats -= 1;
                dash.remaining = dash.distance;
                dash.hit.clear();
                dash.dir = self.player.facing;
                self.player.dash = Some(dash);
            }
        } else {
            self.player.dash = Some(dash);
        }
    }

    fn damage_enemy(&mut self, i: usize, dmg: f32, knock: V2, el: Element) {
        let e = &mut self.enemies[i];
        e.hp -= dmg;
        e.knock = e.knock + knock * 6.0;
        e.flash = 6;
        if el == Element::Frost {
            e.slow = 2.0;
        }
        let pos = e.pos;
        let heal = dmg * self.player.lifesteal();
        self.player.hp = (self.player.hp + heal).min(self.player.build.max_hp);
        self.effects.push(Effect { kind: EffectKind::Spark, pos, color: el.color(), age: 0.0, duration: 0.2 });
        self.effects.push(Effect { kind: EffectKind::Number { value: dmg }, pos, color: palette::BONE, age: 0.0, duration: 0.7 });
    }

    fn hurt_player(&mut self, dmg: f32, from: Option<V2>) {
        if self.player.iframes > 0 || self.player.dash.is_some() {
            return;
        }
        let real = dmg * (1.0 - self.player.ward());
        self.player.hp -= real;
        self.player.iframes = 40;
        self.player.hurt_timer = 0.0;
        self.shake += 3.0;
        if let Some(src) = from {
            let away = (self.player.pos - src).norm();
            self.player.pos = self.slide(self.player.pos, away * 0.4, PLAYER_RADIUS, true);
        }
        self.effects.push(Effect { kind: EffectKind::Number { value: real }, pos: self.player.pos, color: palette::BLOOD, age: 0.0, duration: 0.7 });
    }

    // -----------------------------------------------------------------------
    // Враги
    // -----------------------------------------------------------------------

    fn update_enemies(&mut self) {
        let ppos = self.player.pos;
        let mut player_hits: Vec<(f32, V2)> = Vec::new();
        let mut new_projectiles = Vec::new();
        let mut new_effects = Vec::new();
        for idx in 0..self.enemies.len() {
            let mut e = self.enemies[idx].clone();
            let def = enemy_def(e.kind);
            let start_pos = e.pos;
            e.flash = e.flash.saturating_sub(1);
            e.slow = (e.slow - DT).max(0.0);
            let slow = if e.slow > 0.0 { 0.5 } else { 1.0 };
            let hazard = if let Tile::Hazard(h) = self.tile_at(e.pos) { h.speed_mult() } else { 1.0 };
            // отброс
            if e.knock.len() > 0.01 {
                e.pos = self.slide(e.pos, e.knock * DT, def.radius, false);
                e.knock = e.knock * 0.8;
            }
            let to_p = ppos - e.pos;
            let dist = to_p.len();
            let dir = to_p.norm();
            let previous_state = e.state;
            e.state = match e.state {
                EnemyState::Chase => {
                    let want_range = match e.kind {
                        EnemyKind::Navka => dist < def.range && dist > 2.5,
                        _ => dist <= def.range + def.radius,
                    };
                    if want_range {
                        let charge = matches!(e.kind, EnemyKind::Volkolak) || (e.kind == EnemyKind::Likho && e.pattern % 2 == 1);
                        EnemyState::Windup { frames: def.windup, dir, charge }
                    } else {
                        let mv = if e.kind == EnemyKind::Navka && dist < 3.0 { dir * -1.0 } else { dir };
                        e.pos = self.slide(e.pos, mv * (def.speed * slow * hazard * DT), def.radius, false);
                        EnemyState::Chase
                    }
                }
                EnemyState::Windup { frames, dir: wdir, charge } => {
                    if frames > 0 {
                        // Лихо и волколак докручиваются за игроком на замахе
                        let d = if charge { dir } else { wdir };
                        EnemyState::Windup { frames: frames - 1, dir: d, charge }
                    } else if charge {
                        EnemyState::Charging { frames: charge_frames(e.kind), dir: wdir }
                    } else {
                        match e.kind {
                            EnemyKind::Navka => {
                                new_projectiles.push(Projectile { pos: e.pos + wdir * 0.4, vel: wdir * 6.0, radius: 0.25, damage: def.damage, pierce: 0, from_player: false, element: Element::Nav, life: 2.5, hit: Vec::new() });
                            }
                            EnemyKind::Bolotnik | EnemyKind::Likho => {
                                if let Some(area) = enemy_strike_area(e.kind, e.pos, wdir) {
                                    new_effects.push(Effect { kind: EffectKind::Ring { radius: area.radius }, pos: area.center, color: palette::BOG.scale(2.5), age: 0.0, duration: 0.4 });
                                    if area.hits(ppos) {
                                        player_hits.push((def.damage, area.center));
                                    }
                                }
                            }
                            _ => {
                                if enemy_strike_area(e.kind, e.pos, wdir).is_some_and(|area| area.hits(ppos)) {
                                    player_hits.push((def.damage, e.pos));
                                }
                            }
                        }
                        e.pattern = e.pattern.wrapping_add(1);
                        EnemyState::Recover { frames: def.recover }
                    }
                }
                EnemyState::Charging { frames, dir: cdir } => {
                    let before = e.pos;
                    e.pos = self.slide(e.pos, charge_step(e.kind, cdir), def.radius, false);
                    if e.pos.dist(ppos) <= def.radius + PLAYER_RADIUS + 0.1 {
                        player_hits.push((def.damage, before));
                    }
                    if frames == 0 || e.pos.dist(before) < 0.01 {
                        e.pattern = e.pattern.wrapping_add(1);
                        EnemyState::Recover { frames: def.recover }
                    } else {
                        EnemyState::Charging { frames: frames - 1, dir: cdir }
                    }
                }
                EnemyState::Recover { frames } => {
                    if frames == 0 {
                        EnemyState::Chase
                    } else {
                        EnemyState::Recover { frames: frames - 1 }
                    }
                }
            };
            let d = e.pos - start_pos;
            e.vel = d * (1.0 / DT);
            e.walk_phase += d.len() * 2.2;
            let fx = if d.x.abs() > 1e-3 { d.x } else { to_p.x };
            if fx.abs() > 1e-3 {
                e.facing_x = fx.signum();
            }
            let facing = match e.state {
                EnemyState::Windup { dir, .. } | EnemyState::Charging { dir, .. } => dir,
                EnemyState::Recover { .. } => match previous_state {
                    EnemyState::Windup { dir, .. } | EnemyState::Charging { dir, .. } => dir,
                    _ => e.facing_dir,
                },
                EnemyState::Chase if d.len() > 0.001 => d.norm(),
                EnemyState::Chase => dir,
            };
            if facing.len() > 0.001 { e.facing_dir = facing.norm(); }
            self.enemies[idx] = e;
        }
        // расталкиваем врагов, чтобы не слипались
        for i in 0..self.enemies.len() {
            for j in i + 1..self.enemies.len() {
                let (ri, rj) = (enemy_def(self.enemies[i].kind).radius, enemy_def(self.enemies[j].kind).radius);
                let d = self.enemies[j].pos - self.enemies[i].pos;
                let l = d.len();
                if l > 1e-4 && l < ri + rj {
                    let push = d.norm() * ((ri + rj - l) * 0.5);
                    let (pi, pj) = (self.enemies[i].pos, self.enemies[j].pos);
                    self.enemies[i].pos = self.slide(pi, push * -1.0, ri, false);
                    self.enemies[j].pos = self.slide(pj, push, rj, false);
                }
            }
        }
        self.projectiles.extend(new_projectiles);
        self.effects.extend(new_effects);
        for (dmg, src) in player_hits {
            self.hurt_player(dmg, Some(src));
        }
        // смерти
        let mut i = 0;
        while i < self.enemies.len() {
            if self.enemies[i].hp <= 0.0 {
                let e = self.enemies.remove(i);
                self.corpses.push(Corpse { kind: e.kind, pos: e.pos, facing_x: e.facing_x, age: 0.0 });
                self.effects.push(Effect { kind: EffectKind::Ring { radius: 0.8 }, pos: e.pos, color: palette::NAV, age: 0.0, duration: 0.5 });
                match e.kind {
                    EnemyKind::Likho => {
                        self.say("Лихо повержено. Чернолесье затихло — до следующей ночи.");
                        self.outcome = Some(Outcome::Victory);
                    }
                    EnemyKind::Volkolak => {
                        let it = roll_item(&mut self.rng, &self.player.equipment.ids(), None);
                        self.give_item(it, "С волколака");
                    }
                    _ => {}
                }
            } else {
                i += 1;
            }
        }
    }

    fn update_projectiles(&mut self) {
        let ppos = self.player.pos;
        let mut player_hits = Vec::new();
        let mut enemy_hits: Vec<(usize, f32, V2, Element)> = Vec::new();
        for p in &mut self.projectiles {
            p.pos = p.pos + p.vel * DT;
            p.life -= DT;
            if p.from_player {
                for (i, e) in self.enemies.iter().enumerate() {
                    if p.life > 0.0 && !p.hit.contains(&e.id) && e.pos.dist(p.pos) <= p.radius + enemy_def(e.kind).radius {
                        p.hit.push(e.id);
                        enemy_hits.push((i, p.damage, p.vel.norm() * 0.4, p.element));
                        if p.pierce == 0 {
                            p.life = 0.0;
                        } else {
                            p.pierce -= 1;
                        }
                    }
                }
            } else if p.pos.dist(ppos) <= p.radius + PLAYER_RADIUS {
                player_hits.push((p.damage, p.pos));
                p.life = 0.0;
            }
        }
        let room = &self.floor.rooms[self.room];
        self.projectiles.retain(|p| p.life > 0.0 && room.tile(p.pos.x.floor() as i32, p.pos.y.floor() as i32).walkable());
        for (i, dmg, kb, el) in enemy_hits {
            if i < self.enemies.len() {
                self.damage_enemy(i, dmg, kb, el);
            }
        }
        for (dmg, src) in player_hits {
            self.hurt_player(dmg, Some(src));
        }
    }

    fn update_zones(&mut self) {
        let mut hits = Vec::new();
        for z in &mut self.zones {
            let before = z.time_left;
            z.time_left -= DT;
            // урон раз в полсекунды
            if (before * 2.0).floor() != (z.time_left * 2.0).floor() {
                for (i, e) in self.enemies.iter().enumerate() {
                    if e.pos.dist(z.pos) <= z.radius + enemy_def(e.kind).radius {
                        hits.push((i, z.dps * 0.5, z.element));
                    }
                }
            }
        }
        self.zones.retain(|z| z.time_left > 0.0);
        for (i, dmg, el) in hits {
            self.damage_enemy(i, dmg, V2::ZERO, el);
        }
    }

    fn update_effects(&mut self) {
        for e in &mut self.effects {
            e.age += DT;
        }
        for c in &mut self.corpses {
            c.age += DT;
        }
        self.corpses.retain(|c| c.age < 6.0);
        self.effects.retain(|e| e.age < e.duration);
    }

    fn check_clear(&mut self) {
        if !self.cleared[self.room] && self.enemies.is_empty() && self.current_room().kind.has_enemies() {
            self.cleared[self.room] = true;
            self.say("Тихо. Проходы открыты.");
        }
    }

    fn check_doors(&mut self) {
        if let Tile::Door(dir) = self.tile_at(self.player.pos) {
            if let Some(next) = self.floor.neighbor(self.room, dir) {
                let (x, y) = Room::entry_pos(dir.opposite());
                self.enter_room(next, V2::new(x as f32 + 0.5, y as f32 + 0.5));
            }
        }
    }

    // -----------------------------------------------------------------------
    // Взаимодействие и лут
    // -----------------------------------------------------------------------

    fn give_item(&mut self, it: &'static crate::items::Item, source: &str) {
        let old = self.player.equipment.equip(it);
        match old {
            Some(o) => self.say(format!("{source}: {} (вместо: {})", it.name, o.name)),
            None => self.say(format!("{source}: {}", it.name)),
        }
        self.recompute_build();
    }

    pub fn nearby_interactable(&self) -> Option<usize> {
        let room = self.current_room();
        room.props.iter().position(|p| {
            !p.used
                && prop_def(p.kind).interact.is_some()
                && V2::new(p.x as f32 + 0.5, p.y as f32 + 0.5).dist(self.player.pos) <= 1.6
        })
    }

    fn interact(&mut self) {
        let Some(pi) = self.nearby_interactable() else { return };
        let kind = self.floor.rooms[self.room].props[pi].kind;
        let Some(action) = prop_def(kind).interact else { return };
        match action {
            Interaction::OpenChest => {
                let it = roll_item(&mut self.rng, &self.player.equipment.ids(), None);
                self.give_item(it, "В ларе");
            }
            Interaction::Bless => {
                let aff = self.player.build.aff;
                let best = Affinity::ALL.into_iter().max_by_key(|a| (aff[*a as usize], std::cmp::Reverse(*a as u8))).unwrap();
                let pick = if aff[best as usize] == 0 { Affinity::ALL[self.rng.range(0, 4) as usize] } else { best };
                self.player.blessings[pick as usize] += 2;
                self.say(format!("Требный камень: +2 к сродству «{}»", pick.name_ru()));
                self.recompute_build();
            }
            Interaction::DrinkWell => {
                self.player.hp = self.player.build.max_hp;
                self.say("Студёная вода. Раны затянулись.");
            }
            Interaction::Trade => {
                let cost = self.player.build.max_hp * 0.25;
                if self.player.hp <= cost + 1.0 {
                    self.say("Коробейник: «Ты и так еле живой. Приходи, как окрепнешь».");
                    return;
                }
                self.player.hp -= cost;
                let it = roll_item(&mut self.rng, &self.player.equipment.ids(), None);
                self.give_item(it, "Коробейник взял кровью");
            }
        }
        self.floor.rooms[self.room].props[pi].used = true;
    }

    // -----------------------------------------------------------------------
    // Для интерфейса
    // -----------------------------------------------------------------------

    pub fn hud_text(&self) -> String {
        let p = &self.player;
        let b = &p.build;
        let cd = class_def(b.class);
        let mut s = String::new();
        s += &format!("{} — {}\n", cd.name, cd.passive_name);
        s += &format!("Здоровье {:.0}/{:.0}   Дух {:.0}/{:.0}\n", p.hp.max(0.0), b.max_hp, p.spirit, MAX_SPIRIT);
        s += &format!(
            "Сродства: Сила {} · Ведовство {} · Ловкость {} · Навь {}\n",
            b.aff[0], b.aff[1], b.aff[2], b.aff[3]
        );
        s += &format!("ЛКМ: {} ({})\n", b.weapon.name_ru(), b.weapon.combo().iter().map(|a| a.name).collect::<Vec<_>>().join(" → "));
        for (slot, key) in ["Q", "R", "F"].iter().enumerate() {
            match p.skill_in_slot(slot) {
                Some(id) => {
                    let d = skill(id);
                    let cdv = p.cooldowns[slot];
                    let ready = if cdv > 0.0 { format!("{cdv:.1}с") } else { "готов".into() };
                    s += &format!("{key}: {} [{}] — {}\n", d.name, ready, d.desc);
                }
                None if slot == 1 => s += "R: — (нужно 6 очков основного сродства)\n",
                None => s += "F: — (нужна реликвия)\n",
            }
        }
        for it in p.equipment.iter() {
            s += &format!("  {}: {}\n", it.slot.name_ru(), it.name);
        }
        for n in &b.tier_notes {
            s += &format!("  • {n}\n");
        }
        if let Some(pi) = self.nearby_interactable() {
            s += &format!("E: {}\n", prop_def(self.current_room().props[pi].kind).name);
        }
        s
    }

    pub fn log_tail(&self, n: usize) -> String {
        let start = self.log.len().saturating_sub(n);
        self.log[start..].join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_in_start_room_as_outcast_with_sword() {
        let gs = GameState::new(1);
        assert_eq!(gs.current_room().kind, RoomKind::Start);
        assert_eq!(gs.player.build.weapon, WeaponKind::Sword);
        assert!(gs.cleared[gs.room]);
        let (x, y) = (gs.player.pos.x.floor() as i32, gs.player.pos.y.floor() as i32);
        assert!(gs.current_room().passable(x, y));
    }

    #[test]
    fn random_play_never_panics_and_stays_in_bounds() {
        for seed in 0..12 {
            let mut gs = GameState::new(seed);
            let mut rng = Rng::new(seed + 100);
            for t in 0..6000 {
                let input = Input {
                    move_dir: V2::new(rng.range_f(-1.0, 1.0), rng.range_f(-1.0, 1.0)),
                    aim: V2::new(rng.range_f(0.0, 17.0), rng.range_f(0.0, 11.0)),
                    attack: rng.chance(0.2),
                    skill: [rng.chance(0.02), rng.chance(0.02), rng.chance(0.02)],
                    interact: t % 30 == 0,
                    dash: rng.chance(0.03),
                };
                gs.step(&input);
                let p = gs.player.pos;
                assert!(p.x > 0.0 && p.x < 17.0 && p.y > 0.0 && p.y < 11.0, "seed {seed}: игрок вылетел {p:?}");
                assert!(gs.player.hp.is_finite());
                if gs.outcome.is_some() {
                    break;
                }
            }
        }
    }

    #[test]
    fn walking_through_open_door_changes_room() {
        let mut gs = GameState::new(3);
        let dir = Dir::ALL.into_iter().find(|&d| gs.current_room().has_door(d)).unwrap();
        let (dx, dy) = Room::door_pos(dir);
        let target = V2::new(dx as f32 + 0.5, dy as f32 + 0.5);
        let start = gs.room;
        for _ in 0..600 {
            if gs.room != start {
                break;
            }
            let input = Input { move_dir: target - gs.player.pos, aim: target, ..Default::default() };
            gs.step(&input);
        }
        assert_ne!(gs.room, start, "не смогли выйти через {dir:?}");
    }

    #[test]
    fn sword_swing_hits_enemy_in_front() {
        let mut gs = GameState::new(5);
        gs.player.pos = V2::new(8.5, 5.5);
        gs.player.combo = ComboState::default();
        gs.enemies.push(Enemy {
            id: 999,
            kind: EnemyKind::Bolotnik,
            pos: V2::new(9.6, 5.5),
            knock: V2::ZERO,
            hp: 100.0,
            max_hp: 100.0,
            state: EnemyState::Recover { frames: 1000 },
            last_swing: 0,
            slow: 0.0,
            flash: 0,
            pattern: 0,
            vel: V2::ZERO,
            walk_phase: 0.0,
            facing_x: 1.0,
                facing_dir: V2::new(0.0, 1.0),
        });
        let aim = V2::new(12.0, 5.5);
        gs.step(&Input { aim, attack: true, ..Default::default() });
        for _ in 0..40 {
            gs.step(&Input { aim, ..Default::default() });
        }
        assert!(gs.enemies[0].hp < 100.0, "меч не попал");
    }

    #[test]
    fn chest_gives_item_and_rebuilds_class() {
        let mut gs = GameState::new(11);
        let t = gs.floor.index_of(RoomKind::Treasure).unwrap();
        gs.enter_room(t, V2::new(1.5, 1.5));
        let chest = gs.current_room().props.iter().find(|p| p.kind == crate::room_kit::PropKind::Chest).copied().unwrap();
        // ставим игрока рядом с ларём
        let spot = gs.free_spot_near((chest.x, chest.y + 1));
        gs.player.pos = spot;
        let before = gs.player.equipment.ids();
        gs.step(&Input { interact: true, aim: spot, ..Default::default() });
        assert_ne!(gs.player.equipment.ids(), before);
    }
}

#[cfg(test)]
mod dash_tests {
    use super::*;

    #[test]
    fn dash_moves_far_and_has_cooldown() {
        let mut gs = GameState::new(21);
        gs.player.pos = gs.free_spot_near((4, 5));
        let start = gs.player.pos;
        let inp = Input { move_dir: V2::new(1.0, 0.0), aim: V2::new(16.0, 5.5), dash: true, ..Default::default() };
        gs.step(&inp);
        for _ in 0..20 {
            gs.step(&Input { aim: inp.aim, ..Default::default() });
        }
        assert!(gs.player.pos.x - start.x > 2.0, "рывок слишком короткий: {:?} → {:?}", start, gs.player.pos);
        assert!(gs.player.dash_cd > 0.0);
    }

    #[test]
    fn attack_speed_shortens_combo() {
        let mut a = GameState::new(2);
        let mut b = GameState::new(2);
        b.player.build.attack_speed = 2.0;
        let aim = V2::new(16.0, 5.5);
        let frames = |gs: &mut GameState| {
            gs.step(&Input { aim, attack: true, ..Default::default() });
            let mut n = 1;
            while gs.player.combo.playing && n < 500 {
                gs.step(&Input { aim, ..Default::default() });
                n += 1;
            }
            n
        };
        let (fa, fb) = (frames(&mut a), frames(&mut b));
        assert!(fb * 10 < fa * 6, "скорость атаки не работает: {fa} vs {fb}");
    }
}

// ---------------------------------------------------------------------------
// Демо-режим: простой бот для скриншотов и проверки в CI
// ---------------------------------------------------------------------------

impl GameState {
    /// Перейти в первую комнату заданного типа (для отладки и демо).
    pub fn debug_enter(&mut self, kind: RoomKind) {
        if let Some(i) = self.floor.index_of(kind) {
            let spot = {
                self.room = i;
                self.free_spot_near((CENTER.0 - 5, CENTER.1 + 2))
            };
            self.enter_room(i, spot);
        }
    }

    /// Надеть набор вещей (для демо-сборок).
    pub fn debug_equip(&mut self, ids: &[&str]) {
        for id in ids {
            if let Some(it) = item(id) {
                self.player.equipment.equip(it);
            }
        }
        self.recompute_build();
        self.player.hp = self.player.build.max_hp;
    }

    /// Ввод бота: идёт к ближайшему врагу, бьёт комбо, делает рывки и кастует.
    pub fn bot_input(&self) -> Input {
        let p = self.player.pos;
        let t = self.tick;
        let target = self.enemies.iter().min_by(|a, b| a.pos.dist(p).partial_cmp(&b.pos.dist(p)).unwrap_or(std::cmp::Ordering::Equal));
        match target {
            Some(e) => {
                let d = e.pos.dist(p);
                let reach = self.player.build.weapon.combo()[0].reach;
                let ranged = matches!(self.player.build.weapon, WeaponKind::Bow | WeaponKind::Staff);
                let want = if ranged { 4.0 } else { reach * 0.8 };
                let dir = (e.pos - p).norm();
                let move_dir = if d > want { dir } else if d < want * 0.5 { dir * -1.0 } else { V2::new(-dir.y, dir.x) * 0.4 };
                Input {
                    move_dir,
                    aim: e.pos,
                    attack: d < want + 1.0 && t % 10 == 0,
                    dash: t % 150 == 75 && d > 3.0,
                    skill: [t % 240 == 120, t % 300 == 200, t % 360 == 300],
                    interact: false,
                }
            }
            None => {
                // бродим к ближайшей открытой двери
                let room = self.current_room();
                let door = Dir::ALL.into_iter().find(|&d| room.has_door(d)).map(Room::door_pos);
                let goal = door.map_or(p, |(x, y)| V2::new(x as f32 + 0.5, y as f32 + 0.5));
                Input { move_dir: goal - p, aim: goal, interact: t % 30 == 0, ..Default::default() }
            }
        }
    }
}

#[cfg(test)]
mod bot_tests {
    use super::*;

    #[test]
    fn bot_clears_a_combat_room() {
        let mut gs = GameState::new(8);
        gs.debug_equip(&["bearded_axe", "druzhina_mail"]);
        gs.debug_enter(RoomKind::Combat);
        assert!(!gs.enemies.is_empty());
        for _ in 0..60 * 60 {
            let inp = gs.bot_input();
            gs.step(&inp);
            if gs.enemies.is_empty() || gs.outcome.is_some() {
                break;
            }
        }
        assert!(gs.enemies.is_empty() || gs.outcome.is_some(), "бот завис: осталось {}", gs.enemies.len());
    }
}

#[cfg(test)]
mod readability_tests {
    use super::*;

    #[test]
    fn melee_warning_matches_damage_boundary() {
        let pos = V2::new(4.0, 5.0);
        let dir = V2::new(1.0, 0.0);
        for kind in [EnemyKind::Upyr, EnemyKind::Bolotnik, EnemyKind::Likho] {
            let def = enemy_def(kind);
            let area = enemy_strike_area(kind, pos, dir).unwrap();
            let offset = def.radius + if kind == EnemyKind::Upyr { 0.0 } else { 0.4 };
            assert_eq!(area.center, pos + dir * offset);
            assert!(area.hits(area.center + dir * (area.danger_radius() - 0.01)));
            assert!(!area.hits(area.center + dir * (area.danger_radius() + 0.01)));
        }
        assert!(enemy_strike_area(EnemyKind::Navka, pos, dir).is_none());
    }

    #[test]
    fn input_is_not_consumed_during_hitstop() {
        let mut gs = GameState::new(7);
        gs.hitstop = 2;
        assert!(!gs.accepts_input());
        gs.step(&Input::default());
        assert!(!gs.accepts_input());
        gs.step(&Input::default());
        assert!(gs.accepts_input());
        gs.outcome = Some(Outcome::Death);
        assert!(!gs.accepts_input());
    }

    #[test]
    fn charge_preview_is_read_only_and_respects_walls() {
        let mut gs = GameState::new(7);
        gs.debug_enter(RoomKind::Boss);
        let mut e = gs.enemies.iter().find(|e| e.kind == EnemyKind::Likho).unwrap().clone();
        e.state = EnemyState::Windup { frames: 10, dir: V2::new(1.0, 0.0), charge: true };
        let before = gs.player.pos;
        let path = gs.enemy_charge_preview(&e);
        assert_eq!(path.first(), Some(&e.pos));
        assert!(path.len() <= charge_frames(e.kind) as usize + 2);
        for pair in path.windows(2) {
            assert_eq!(gs.slide(pair[0], charge_step(e.kind, V2::new(1.0, 0.0)), enemy_def(e.kind).radius, false), pair[1]);
            assert!(gs.circle_free(pair[1], enemy_def(e.kind).radius, false));
        }
        assert_eq!(gs.player.pos, before);
    }
}
