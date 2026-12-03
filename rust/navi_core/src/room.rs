//! Сборка одной комнаты из кирпичиков [`crate::room_kit`].
//!
//! Конвейер (каждый шаг — отдельная функция, их удобно отлаживать по одному):
//! 1. [`pick_shape`]      — выбираем форму по весам типа комнаты;
//! 2. [`lay_base`]        — стены по контуру + основной пол;
//! 3. [`carve_shape`]     — вырезаем форму (бурелом в углах, столбы, трясина…);
//! 4. [`paint_patches`]   — пятна второго покрытия (мох);
//! 5. [`open_doors`]      — проёмы туда, где есть соседи;
//! 6. [`scatter_hazards`] — колья / угли / трясина;
//! 7. [`place_props`]     — реквизит по таблице правил;
//! 8. [`place_spawns`]    — точки появления врагов.
//!
//! Главный инвариант: **любая свободная клетка пола достижима из любой другой**.
//! Каждый блокирующий предмет и каждая опасность ставятся только если инвариант
//! после этого сохраняется (проверка — заливкой).

use crate::rng::Rng;
use crate::room_kit::*;
use std::collections::VecDeque;

pub const ROOM_W: i32 = 17;
pub const ROOM_H: i32 = 11;
pub const CENTER: (i32, i32) = (ROOM_W / 2, ROOM_H / 2);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoomKind {
    /// Вход в этаж — безопасная поляна с идолом.
    Start,
    /// Обычная драка.
    Combat,
    /// Логово: сильные враги, награда — предмет.
    Elite,
    /// Сокровищница: ларь с предметом.
    Treasure,
    /// Капище: требный камень даёт благословение (сродство).
    Shrine,
    /// Торжок: коробейник меняет здоровье на предмет.
    Merchant,
    /// Логово хозяина этажа.
    Boss,
}

impl RoomKind {
    pub fn name_ru(self) -> &'static str {
        match self {
            RoomKind::Start => "Вход",
            RoomKind::Combat => "Схватка",
            RoomKind::Elite => "Логово",
            RoomKind::Treasure => "Сокровищница",
            RoomKind::Shrine => "Капище",
            RoomKind::Merchant => "Торжок",
            RoomKind::Boss => "Обитель Лиха",
        }
    }
    pub fn has_enemies(self) -> bool {
        matches!(self, RoomKind::Combat | RoomKind::Elite | RoomKind::Boss)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedProp {
    pub kind: PropKind,
    pub x: i32,
    pub y: i32,
    /// Для интерактивных: уже использован (ларь открыт и т.п.).
    pub used: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spawn {
    pub x: i32,
    pub y: i32,
    pub elite: bool,
}

#[derive(Clone, Debug)]
pub struct Room {
    pub kind: RoomKind,
    pub shape: RoomShape,
    pub tiles: Vec<Tile>,
    pub props: Vec<PlacedProp>,
    pub spawns: Vec<Spawn>,
    pub doors: [bool; 4],
}

impl Room {
    pub fn in_bounds(x: i32, y: i32) -> bool {
        (0..ROOM_W).contains(&x) && (0..ROOM_H).contains(&y)
    }
    pub fn tile(&self, x: i32, y: i32) -> Tile {
        if Self::in_bounds(x, y) {
            self.tiles[(y * ROOM_W + x) as usize]
        } else {
            Tile::Void
        }
    }
    fn set(&mut self, x: i32, y: i32, t: Tile) {
        if Self::in_bounds(x, y) {
            self.tiles[(y * ROOM_W + x) as usize] = t;
        }
    }
    pub fn prop_at(&self, x: i32, y: i32) -> Option<&PlacedProp> {
        self.props.iter().find(|p| p.x == x && p.y == y)
    }
    /// Можно ли пройти через клетку с учётом блокирующего реквизита.
    pub fn passable(&self, x: i32, y: i32) -> bool {
        self.tile(x, y).walkable()
            && !self.props.iter().any(|p| p.x == x && p.y == y && prop_def(p.kind).blocks)
    }
    pub fn door_pos(dir: Dir) -> (i32, i32) {
        match dir {
            Dir::N => (CENTER.0, 0),
            Dir::S => (CENTER.0, ROOM_H - 1),
            Dir::W => (0, CENTER.1),
            Dir::E => (ROOM_W - 1, CENTER.1),
        }
    }
    /// Клетка сразу за дверью внутри комнаты — туда ставим игрока при входе.
    pub fn entry_pos(dir: Dir) -> (i32, i32) {
        let (x, y) = Self::door_pos(dir);
        let (dx, dy) = dir.opposite().delta();
        (x + dx, y + dy)
    }
    pub fn has_door(&self, dir: Dir) -> bool {
        self.doors[dir.index()]
    }

    /// Проверка главного инварианта: все свободные клетки — одна компонента.
    pub fn is_connected(&self) -> bool {
        let free: Vec<(i32, i32)> = (0..ROOM_H)
            .flat_map(|y| (0..ROOM_W).map(move |x| (x, y)))
            .filter(|&(x, y)| self.passable(x, y))
            .collect();
        let Some(&start) = free.first() else { return true };
        let mut seen = vec![false; (ROOM_W * ROOM_H) as usize];
        let mut q = VecDeque::from([start]);
        seen[(start.1 * ROOM_W + start.0) as usize] = true;
        let mut count = 1;
        while let Some((x, y)) = q.pop_front() {
            for d in Dir::ALL {
                let (dx, dy) = d.delta();
                let (nx, ny) = (x + dx, y + dy);
                if self.passable(nx, ny) && !seen[(ny * ROOM_W + nx) as usize] {
                    seen[(ny * ROOM_W + nx) as usize] = true;
                    count += 1;
                    q.push_back((nx, ny));
                }
            }
        }
        count == free.len()
    }

    fn near_door(&self, x: i32, y: i32, radius: i32) -> bool {
        Dir::ALL.iter().any(|&d| {
            let (dx, dy) = Self::door_pos(d);
            self.has_door(d) && (dx - x).abs().max((dy - y).abs()) <= radius
        })
    }

    fn is_plain_floor(&self, x: i32, y: i32) -> bool {
        matches!(self.tile(x, y), Tile::Floor(_)) && self.prop_at(x, y).is_none()
    }

    fn walls_around(&self, x: i32, y: i32) -> usize {
        Dir::ALL
            .iter()
            .filter(|d| {
                let (dx, dy) = d.delta();
                matches!(self.tile(x + dx, y + dy), Tile::Wall(_))
            })
            .count()
    }
}

/// Собрать комнату. `doors` — в порядке [N, E, S, W].
pub fn build_room(kind: RoomKind, doors: [bool; 4], rng: &mut Rng) -> Room {
    let shape = pick_shape(kind, rng);
    let mut room = Room {
        kind,
        shape,
        tiles: vec![Tile::Void; (ROOM_W * ROOM_H) as usize],
        props: Vec::new(),
        spawns: Vec::new(),
        doors,
    };
    lay_base(&mut room);
    carve_shape(&mut room);
    paint_patches(&mut room, rng);
    open_doors(&mut room);
    scatter_hazards(&mut room, rng);
    place_props(&mut room, rng);
    place_spawns(&mut room, rng);
    debug_assert!(room.is_connected());
    room
}

pub fn pick_shape(kind: RoomKind, rng: &mut Rng) -> RoomShape {
    let weights: Vec<u32> = RoomShape::ALL.iter().map(|s| s.weight_for(kind)).collect();
    RoomShape::ALL[rng.weighted(&weights).unwrap_or(0)]
}

pub fn lay_base(room: &mut Room) {
    let wall = Tile::Wall(room.shape.wall());
    let floor = Tile::Floor(room.shape.floor());
    for y in 0..ROOM_H {
        for x in 0..ROOM_W {
            let border = x == 0 || y == 0 || x == ROOM_W - 1 || y == ROOM_H - 1;
            room.set(x, y, if border { wall } else { floor });
        }
    }
}

pub fn carve_shape(room: &mut Room) {
    let (cx, cy) = CENTER;
    match room.shape {
        RoomShape::Clearing => {}
        RoomShape::Cross => {
            // Бурелом в четырёх углах 4×2
            let roots = Tile::Wall(WallKind::Roots);
            for y in 1..ROOM_H - 1 {
                for x in 1..ROOM_W - 1 {
                    let corner_x = x <= 4 || x >= ROOM_W - 5;
                    let corner_y = y <= 2 || y >= ROOM_H - 3;
                    if corner_x && corner_y {
                        room.set(x, y, roots);
                    }
                }
            }
        }
        RoomShape::PillarHall => {
            let pillar = Tile::Wall(WallKind::LogWall);
            for &x in &[3, 6, cx + 2, cx + 5] {
                for &y in &[3, ROOM_H - 4] {
                    room.set(x, y, pillar);
                }
            }
        }
        RoomShape::BogPool => {
            for y in 3..=ROOM_H - 4 {
                for x in 4..=ROOM_W - 5 {
                    let t = if x == cx || y == cy {
                        Tile::Floor(FloorKind::Gat)
                    } else {
                        Tile::Hazard(HazardKind::Bog)
                    };
                    room.set(x, y, t);
                }
            }
        }
        RoomShape::StoneCircle => {
            for y in 1..ROOM_H - 1 {
                for x in 1..ROOM_W - 1 {
                    let d = (((x - cx) * (x - cx)) as f32 * 0.5 + ((y - cy) * (y - cy)) as f32).sqrt();
                    if d <= 3.2 {
                        room.set(x, y, Tile::Floor(FloorKind::Flagstone));
                    } else {
                        room.set(x, y, Tile::Floor(FloorKind::Dirt));
                    }
                }
            }
        }
    }
}

pub fn paint_patches(room: &mut Room, rng: &mut Rng) {
    let Some(patch) = room.shape.patch() else { return };
    let n = rng.range(2, 5);
    for _ in 0..n {
        let px = rng.range(1, ROOM_W - 1);
        let py = rng.range(1, ROOM_H - 1);
        let rad = rng.range_f(1.0, 2.3);
        for y in 1..ROOM_H - 1 {
            for x in 1..ROOM_W - 1 {
                let d = (((x - px) * (x - px) + (y - py) * (y - py)) as f32).sqrt();
                if d <= rad && matches!(room.tile(x, y), Tile::Floor(f) if f != FloorKind::Gat) {
                    room.set(x, y, Tile::Floor(patch));
                }
            }
        }
    }
}

pub fn open_doors(room: &mut Room) {
    for d in Dir::ALL {
        if room.has_door(d) {
            let (x, y) = Room::door_pos(d);
            room.set(x, y, Tile::Door(d));
            // гарантируем, что клетка за дверью — пол (форма могла её занять)
            let (ex, ey) = Room::entry_pos(d);
            if !room.tile(ex, ey).walkable() {
                room.set(ex, ey, Tile::Floor(room.shape.floor()));
            }
        }
    }
}

pub fn scatter_hazards(room: &mut Room, rng: &mut Rng) {
    let Some((hazard, chance, max_tiles)) = hazard_rule(room.kind, room.shape) else { return };
    if !rng.chance(chance) {
        return;
    }
    let mut placed = 0;
    let mut attempts = 0;
    while placed < max_tiles && attempts < 60 {
        attempts += 1;
        let x = rng.range(2, ROOM_W - 2);
        let y = rng.range(2, ROOM_H - 2);
        let (cx, cy) = CENTER;
        let in_center = (x - cx).abs() <= 1 && (y - cy).abs() <= 1;
        if in_center || room.near_door(x, y, 2) || !room.is_plain_floor(x, y) {
            continue;
        }
        // Опасности проходимы, так что связность не страдает — но не даём им
        // перегородить единственный коридор: проверяем «как если бы это была стена».
        let before = room.tile(x, y);
        room.set(x, y, Tile::Wall(WallKind::Roots));
        let ok = room.is_connected();
        room.set(x, y, if ok { Tile::Hazard(hazard) } else { before });
        if ok {
            placed += 1;
        }
    }
}

fn candidates(room: &Room, placement: Placement, blocks: bool) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    for y in 1..ROOM_H - 1 {
        for x in 1..ROOM_W - 1 {
            if !room.is_plain_floor(x, y) {
                continue;
            }
            // Оставляем свободную площадку для появления Лиха.
            if room.kind == RoomKind::Boss && (x - CENTER.0).abs() <= 1 && (y - CENTER.1).abs() <= 1 {
                continue;
            }
            let clearance = if blocks { 2 } else { 0 };
            if room.near_door(x, y, clearance) {
                continue;
            }
            let ok = match placement {
                Placement::Center => (x - CENTER.0).abs() <= 2 && (y - CENTER.1).abs() <= 2,
                Placement::Corner => room.walls_around(x, y) >= 2,
                Placement::AgainstWall => room.walls_around(x, y) >= 1,
                Placement::Free => room.walls_around(x, y) == 0,
            };
            if ok {
                out.push((x, y));
            }
        }
    }
    out
}

pub fn place_props(room: &mut Room, rng: &mut Rng) {
    let mut rules: Vec<PropRule> = prop_rules(room.kind).iter().copied().filter(|r| {
        // Деревья и пни принадлежат открытому окружению, а не интерьеру избы.
        !(room.shape == RoomShape::PillarHall && matches!(r.kind, PropKind::Spruce | PropKind::DeadOak | PropKind::Stump))
    }).collect();
    // Декор всегда в самом конце, чтобы не занимать места под геймплейный реквизит.
    rules.sort_by_key(|r| prop_def(r.kind).decor);
    for rule in rules {
        if !rng.chance(rule.chance) {
            continue;
        }
        let def = prop_def(rule.kind);
        let want = rng.range(rule.min as i32, rule.max as i32 + 1);
        for _ in 0..want {
            let mut cands = candidates(room, def.placement, def.blocks);
            rng.shuffle(&mut cands);
            if def.placement == Placement::Center {
                cands.sort_by_key(|&(x, y)| (x - CENTER.0).abs() + (y - CENTER.1).abs());
            }
            for (x, y) in cands {
                room.props.push(PlacedProp { kind: rule.kind, x, y, used: false });
                if !def.blocks || room.is_connected() {
                    break;
                }
                room.props.pop();
            }
        }
    }
}

pub fn place_spawns(room: &mut Room, rng: &mut Rng) {
    let (count, elites) = match room.kind {
        RoomKind::Combat => (rng.range(3, 6), 0),
        RoomKind::Elite => (rng.range(2, 4), 1),
        RoomKind::Boss => (0, 1),
        _ => return,
    };
    if room.kind == RoomKind::Boss {
        // Лихо встаёт в центре каменного круга.
        let (cx, cy) = CENTER;
        room.spawns.push(Spawn { x: cx, y: cy - 1, elite: true });
        return;
    }
    let mut cands: Vec<(i32, i32)> = (1..ROOM_H - 1)
        .flat_map(|y| (1..ROOM_W - 1).map(move |x| (x, y)))
        .filter(|&(x, y)| room.is_plain_floor(x, y) && !room.near_door(x, y, 4))
        .collect();
    rng.shuffle(&mut cands);
    let want = (count + elites) as usize;
    // Сначала — с расстоянием ≥ 3 друг от друга, если места мало — плотнее.
    for min_gap in [3, 2, 0] {
        for &(x, y) in &cands {
            if room.spawns.len() >= want {
                break;
            }
            let far = room.spawns.iter().all(|s| (s.x - x).abs().max((s.y - y).abs()) >= min_gap);
            let taken = room.spawns.iter().any(|s| s.x == x && s.y == y);
            if far && !taken {
                let elite = (room.spawns.len() as i32) < elites;
                room.spawns.push(Spawn { x, y, elite });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_KINDS: [RoomKind; 7] = [
        RoomKind::Start,
        RoomKind::Combat,
        RoomKind::Elite,
        RoomKind::Treasure,
        RoomKind::Shrine,
        RoomKind::Merchant,
        RoomKind::Boss,
    ];

    #[test]
    fn rooms_are_always_connected() {
        let mut rng = Rng::new(1234);
        for i in 0..400 {
            let kind = ALL_KINDS[i % ALL_KINDS.len()];
            let doors = [rng.chance(0.5), rng.chance(0.5), rng.chance(0.5), true];
            let room = build_room(kind, doors, &mut rng);
            assert!(room.is_connected(), "комната {kind:?} {:?} разорвана", room.shape);
            for d in Dir::ALL {
                if room.has_door(d) {
                    let (x, y) = Room::entry_pos(d);
                    assert!(room.passable(x, y), "вход {d:?} заблокирован в {kind:?}");
                }
            }
        }
    }

    #[test]
    fn key_props_present() {
        let mut rng = Rng::new(99);
        for _ in 0..50 {
            let t = build_room(RoomKind::Treasure, [true, false, false, false], &mut rng);
            assert!(t.props.iter().any(|p| p.kind == PropKind::Chest));
            let s = build_room(RoomKind::Shrine, [false, true, false, false], &mut rng);
            assert!(s.props.iter().any(|p| p.kind == PropKind::Altar));
            let m = build_room(RoomKind::Merchant, [false, false, true, false], &mut rng);
            assert!(m.props.iter().any(|p| p.kind == PropKind::PeddlerPack));
        }
    }

    #[test]
    fn environment_matches_shape_and_spawns_are_clear() {
        let mut rng = Rng::new(782);
        for i in 0..500 {
            let room = build_room(ALL_KINDS[i % ALL_KINDS.len()], [true, true, true, true], &mut rng);
            if room.shape == RoomShape::PillarHall {
                assert!(!room.props.iter().any(|p| matches!(p.kind, PropKind::Spruce | PropKind::DeadOak | PropKind::Stump)));
            }
            for spawn in &room.spawns {
                assert!(room.is_plain_floor(spawn.x, spawn.y));
                assert!(room.passable(spawn.x, spawn.y));
            }
        }
    }

    #[test]
    fn combat_rooms_have_spawns_away_from_doors() {
        let mut rng = Rng::new(5);
        for _ in 0..100 {
            let r = build_room(RoomKind::Combat, [true, true, true, true], &mut rng);
            assert!(r.spawns.len() >= 3);
            for s in &r.spawns {
                assert!(!r.near_door(s.x, s.y, 4));
            }
        }
    }
}
