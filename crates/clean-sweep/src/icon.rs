//! The broom mark, drawn from code so it is crisp at every tray size and DPI.
//! build.rs includes this file to produce the .exe icon, so it must not use the rest of the crate.

use tiny_skia::{BlendMode, Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform};

/// Straight-alpha RGBA, `size` x `size`.
pub struct Image {
    pub size: u32,
    pub rgba: Vec<u8>,
}

fn rgb(hex: u32) -> Color {
    Color::from_rgba8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255)
}

/// All shapes live on a 16 x 16 grid.
fn broom(px: &mut Pixmap, color: Color, width: f32, at: Transform) {
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    paint.set_color(color);
    let stroke = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
    let mut line = |pts: &[(f32, f32)]| {
        let mut b = PathBuilder::new();
        b.move_to(pts[0].0, pts[0].1);
        pts[1..].iter().for_each(|p| b.line_to(p.0, p.1));
        if let Some(p) = b.finish() {
            px.stroke_path(&p, &paint, &stroke, at, None);
        }
    };
    line(&[(14.2, 1.8), (9.0, 7.0)]);
    line(&[(6.2, 5.6), (10.4, 9.8)]);
    // Bristles: a fan sweeping down to the left, drawn solid so it survives at 16 px.
    let mut b = PathBuilder::new();
    b.move_to(5.6, 6.6);
    b.line_to(9.4, 10.4);
    b.quad_to(9.2, 13.2, 7.0, 15.0);
    b.line_to(5.6, 13.0);
    b.line_to(5.0, 14.2);
    b.line_to(3.6, 11.8);
    b.line_to(2.2, 12.2);
    b.line_to(1.0, 9.0);
    b.quad_to(3.4, 8.6, 5.6, 6.6);
    b.close();
    if let Some(p) = b.finish() {
        px.fill_path(&p, &paint, FillRule::Winding, at, None);
    }
}

fn circle(x: f32, y: f32, r: f32) -> Option<Path> {
    PathBuilder::from_circle(x, y, r)
}

/// Flat glyph like the Windows 10 tray icons. `alert` adds the red light.
pub fn tray(size: u32, light_taskbar: bool, alert: bool) -> Image {
    let mut px = Pixmap::new(size, size).expect("icon size is never zero");
    let s = Transform::from_scale(size as f32 / 16.0, size as f32 / 16.0);
    broom(&mut px, rgb(if light_taskbar { 0x1a1a1a } else { 0xffffff }), 1.3, s);
    if alert {
        let mut p = Paint { anti_alias: true, ..Default::default() };
        // A clear ring keeps the light separate from the broom on any taskbar colour.
        p.blend_mode = BlendMode::Clear;
        if let Some(c) = circle(11.9, 11.9, 4.6) {
            px.fill_path(&c, &p, FillRule::Winding, s, None);
        }
        p.blend_mode = BlendMode::SourceOver;
        p.set_color(rgb(0xff3b30));
        if let Some(c) = circle(12.0, 12.0, 3.7) {
            px.fill_path(&c, &p, FillRule::Winding, s, None);
        }
    }
    finish(px)
}

/// Coloured tile for the window, the shortcut and Windows search.
pub fn app(size: u32) -> Image {
    let mut px = Pixmap::new(size, size).expect("icon size is never zero");
    let k = size as f32 / 16.0;
    let s = Transform::from_scale(k, k);
    let mut p = Paint { anti_alias: true, ..Default::default() };
    p.set_color(rgb(0x2370cd));
    let (r, e) = (3.0, 16.0);
    let mut b = PathBuilder::new();
    b.move_to(r, 0.0);
    b.line_to(e - r, 0.0);
    b.quad_to(e, 0.0, e, r);
    b.line_to(e, e - r);
    b.quad_to(e, e, e - r, e);
    b.line_to(r, e);
    b.quad_to(0.0, e, 0.0, e - r);
    b.line_to(0.0, r);
    b.quad_to(0.0, 0.0, r, 0.0);
    b.close();
    match b.finish() {
        Some(tile) => px.fill_path(&tile, &p, FillRule::Winding, s, None),
        None => px.fill_rect(Rect::from_xywh(0.0, 0.0, e, e).expect("valid"), &p, s, None),
    }
    broom(&mut px, Color::WHITE, 1.3, Transform::from_row(0.72 * k, 0.0, 0.0, 0.72 * k, 2.2 * k, 2.1 * k));
    finish(px)
}

fn finish(px: Pixmap) -> Image {
    let rgba = px.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    }).collect();
    Image { size: px.width(), rgba }
}
