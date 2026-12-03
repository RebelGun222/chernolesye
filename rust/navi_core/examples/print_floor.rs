//! Печать этажа в терминал: `cargo run -p navi_core --example print_floor -- 42`
use navi_core::floor::generate_floor_1;
use navi_core::room::{RoomKind, ROOM_H, ROOM_W};
use navi_core::room_kit::{prop_def, FloorKind, HazardKind, Tile};

fn glyph_kind(k: RoomKind) -> char {
    match k {
        RoomKind::Start => 'S',
        RoomKind::Combat => 'c',
        RoomKind::Elite => 'E',
        RoomKind::Treasure => 'T',
        RoomKind::Shrine => 'A',
        RoomKind::Merchant => 'M',
        RoomKind::Boss => 'B',
    }
}

fn main() {
    let seed: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(42);
    let f = generate_floor_1(seed);
    println!("{} — сид {seed}, комнат: {}", f.theme.name, f.rooms.len());
    let (minx, maxx) = (f.cells.iter().map(|c| c.0).min().unwrap(), f.cells.iter().map(|c| c.0).max().unwrap());
    let (miny, maxy) = (f.cells.iter().map(|c| c.1).min().unwrap(), f.cells.iter().map(|c| c.1).max().unwrap());
    for y in miny..=maxy {
        let line: String = (minx..=maxx)
            .map(|x| f.grid.get(&(x, y)).map_or('·', |&i| glyph_kind(f.rooms[i].kind)))
            .collect();
        println!("  {line}");
    }
    for (i, room) in f.rooms.iter().enumerate() {
        if !matches!(room.kind, RoomKind::Start | RoomKind::Combat | RoomKind::Boss) && i % 3 != 0 {
            continue;
        }
        println!("\n#{i} {} / {}", room.kind.name_ru(), room.shape.name_ru());
        for y in 0..ROOM_H {
            let line: String = (0..ROOM_W)
                .map(|x| {
                    if let Some(p) = room.prop_at(x, y) {
                        return prop_def(p.kind).name.chars().next().unwrap();
                    }
                    if room.spawns.iter().any(|s| s.x == x && s.y == y) {
                        return '!';
                    }
                    match room.tile(x, y) {
                        Tile::Void => ' ',
                        Tile::Wall(_) => '#',
                        Tile::Door(_) => '+',
                        Tile::Floor(FloorKind::Moss) => ',',
                        Tile::Floor(FloorKind::Gat) => '=',
                        Tile::Floor(_) => '.',
                        Tile::Hazard(HazardKind::Bog) => '~',
                        Tile::Hazard(HazardKind::Stakes) => '^',
                        Tile::Hazard(HazardKind::Embers) => '*',
                    }
                })
                .collect();
            println!("  {line}");
        }
    }
}
