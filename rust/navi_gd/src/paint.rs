//! Тонкая обёртка над рисованием CanvasItem: спрайты, части скелета, текст, «плоские» фигуры на земле.

use godot::classes::{Font, Node2D, Texture2D};
use godot::prelude::*;

use navi_core::rig::Aff;
use navi_core::style::Rgb;

/// Экранная раскладка.
pub const TW: f32 = 52.0;
pub const TH: f32 = 40.0;
pub const PERSP: f32 = TH / TW;
pub const ORIGIN: (f32, f32) = (40.0, 72.0);
/// Масштаб арта окружения (нарисован в 2× под тайл 112×88).
pub const SPRITE_SCALE: f32 = 0.465;
/// Масштаб персонажей.
pub const CHAR_SCALE: f32 = 0.55;

pub fn col(c: Rgb) -> Color {
    Color::from_rgb(c.0.clamp(0.0, 1.0), c.1.clamp(0.0, 1.0), c.2.clamp(0.0, 1.0))
}

pub fn cola(c: Rgb, a: f32) -> Color {
    Color::from_rgba(c.0.clamp(0.0, 1.0), c.1.clamp(0.0, 1.0), c.2.clamp(0.0, 1.0), a.clamp(0.0, 1.0))
}

/// Мировые координаты (тайлы) → экран.
pub fn ws(x: f32, y: f32) -> Vector2 {
    Vector2::new(ORIGIN.0 + x * TW, ORIGIN.1 + y * TH)
}

pub struct Painter {
    pub ci: Gd<Node2D>,
    pub font: Option<Gd<Font>>,
    pub offset: Vector2,
}

impl Painter {
    pub fn rect(&mut self, pos: Vector2, size: Vector2, c: Color) {
        self.ci.draw_rect(Rect2::new(pos + self.offset, size), c);
    }

    pub fn frame(&mut self, pos: Vector2, size: Vector2, c: Color, width: f32) {
        self.ci.draw_rect_ex(Rect2::new(pos + self.offset, size), c).filled(false).width(width).done();
    }

    pub fn line(&mut self, a: Vector2, b: Vector2, c: Color, width: f32) {
        self.ci.draw_line_ex(a + self.offset, b + self.offset, c).width(width).done();
    }

    pub fn circle(&mut self, p: Vector2, r: f32, c: Color) {
        self.ci.draw_circle(p + self.offset, r, c);
    }

    pub fn arc(&mut self, p: Vector2, r: f32, from: f32, to: f32, c: Color, width: f32) {
        self.ci.draw_arc_ex(p + self.offset, r, from, to, 32, c).width(width).done();
    }

    /// Фигура, лежащая на земле: круг/дуга, сплющенные перспективой.
    pub fn ground_circle(&mut self, p: Vector2, r: f32, c: Color) {
        self.set_xf(Vector2::new(1.0, 0.0), Vector2::new(0.0, PERSP), p + self.offset);
        self.ci.draw_circle(Vector2::ZERO, r, c);
        self.reset_xf();
    }

    pub fn ground_arc(&mut self, p: Vector2, r: f32, from: f32, to: f32, c: Color, width: f32) {
        self.set_xf(Vector2::new(1.0, 0.0), Vector2::new(0.0, PERSP), p + self.offset);
        self.ci.draw_arc_ex(Vector2::ZERO, r, from, to, 40, c).width(width).done();
        self.reset_xf();
    }

    fn set_xf(&mut self, a: Vector2, b: Vector2, o: Vector2) {
        self.ci.draw_set_transform_matrix(Transform2D::from_cols(a, b, o));
    }

    fn reset_xf(&mut self) {
        self.ci.draw_set_transform_matrix(Transform2D::IDENTITY);
    }

    /// Спрайт, «стоящий» на точке `feet` (низ-центр картинки).
    pub fn sprite_feet(&mut self, tex: &Gd<Texture2D>, feet: Vector2, scale: f32, c: Color) {
        let size = tex.get_size() * scale;
        let pos = feet - Vector2::new(size.x * 0.5, size.y) + self.offset;
        self.ci.draw_texture_rect_ex(tex, Rect2::new(pos, size), false).modulate(c).done();
    }

    /// Спрайт в прямоугольник.
    pub fn sprite_rect(&mut self, tex: &Gd<Texture2D>, pos: Vector2, size: Vector2, c: Color) {
        self.ci.draw_texture_rect_ex(tex, Rect2::new(pos + self.offset, size), false).modulate(c).done();
    }

    /// Часть скелета: `xf` — пивот части в пикселях арта от ступней, `feet` — экран.
    pub fn part(&mut self, tex: &Gd<Texture2D>, pivot: Vector2, xf: &Aff, feet: Vector2, c: Color) {
        let a = Vector2::new(xf.a.x, xf.a.y);
        let b = Vector2::new(xf.b.x, xf.b.y);
        let o = Vector2::new(xf.o.x, xf.o.y) + feet + self.offset - a * pivot.x - b * pivot.y;
        self.set_xf(a, b, o);
        self.ci.draw_texture_ex(tex, Vector2::ZERO).modulate(c).done();
        self.reset_xf();
    }

    pub fn text(&mut self, pos: Vector2, s: &str, size: i32, c: Color) {
        if let Some(f) = self.font.as_ref() {
            let t = GString::from(s);
            self.ci.draw_string_ex(f, pos + self.offset, &t).font_size(size).modulate(c).done();
        }
    }

    /// Ширина строки примерно (для центрирования без лишних вызовов движка).
    pub fn text_w(s: &str, size: i32) -> f32 {
        s.chars().count() as f32 * size as f32 * 0.55
    }

    pub fn text_centered(&mut self, center_x: f32, y: f32, s: &str, size: i32, c: Color) {
        let w = Self::text_w(s, size);
        self.text(Vector2::new(center_x - w / 2.0, y), s, size, c);
    }

    /// Текст с переносом по словам; возвращает высоту.
    pub fn text_wrapped(&mut self, pos: Vector2, s: &str, size: i32, c: Color, max_chars: usize) -> f32 {
        let mut line = String::new();
        let mut y = pos.y;
        let lh = size as f32 * 1.25;
        for word in s.split_whitespace() {
            if line.chars().count() + word.chars().count() + 1 > max_chars && !line.is_empty() {
                self.text(Vector2::new(pos.x, y), &line, size, c);
                y += lh;
                line.clear();
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        if !line.is_empty() {
            self.text(Vector2::new(pos.x, y), &line, size, c);
            y += lh;
        }
        y - pos.y
    }
}
