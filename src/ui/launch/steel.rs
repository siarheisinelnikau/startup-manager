//! The steel parts of the mark, rasterized once per pixel density and theme with tiny-skia.
//!
//! Each part is drawn at rest into its own texture, aligned to whole physical pixels around the
//! centre of the ring. A frame then only places, reveals and tints these textures (see `mark`),
//! which keeps the CPU renderer at the display's frame rate. The accent charge multiplies the
//! steel by the accent, which is a tint of the steel textures, and the glint is a stripe of
//! light drawn through the silhouette of the steel.

use super::{Look, MARK_SCALE};
use egui::{Color32, ColorImage, Context, Rect, TextureHandle, TextureOptions, pos2};
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LinearGradient, Paint, Path, PathBuilder, Pixmap,
    Point, RadialGradient, Shader, SpreadMode, Stroke, Transform,
};

/// The centre line and width of the ring, around the origin of the mark, in design units.
pub(super) const RING_RADIUS: f32 = 38.;
const RING_WIDTH: f32 = 11.;
/// Half of the opening at the top of the ring, in degrees.
const OPENING: f32 = 33.;
/// The ring runs clockwise (y down) from the right end of its opening to the left end.
pub(super) const RING_START: f32 = -90. + OPENING;
pub(super) const RING_END: f32 = 270. - OPENING;
/// How far the ring's textures reach, beyond its caps, so that a fan can reveal them.
pub(super) const RING_REACH: f32 = 52.;
/// The light channel along the ring and the bar.
const GROOVE: f32 = 2.6;
/// The bar through the opening, as a capsule from its top to its bottom.
const BAR_TOP: f32 = -57.;
const BAR_BOTTOM: f32 = -7.;
const BAR_WIDTH: f32 = 10.;
/// The lit channel of the bar, from its bottom end to its top end.
pub(super) const BAR_CHANNEL: (f32, f32) = (
    BAR_BOTTOM - BAR_WIDTH * 0.5 - 1.,
    BAR_TOP + BAR_WIDTH * 0.5 + 1.,
);
/// The queue: four app tiles on a shallow arc under the ring, each over its switch. The stage
/// ticks of the boot timeline sit under the same columns.
pub(super) const QUEUE_X: [f32; 4] = [-54., -18., 18., 54.];
pub(super) const QUEUE_Y: [f32; 4] = [70., 74., 74., 70.];
const TILE: f32 = 28.;
/// The glass pane of a tile, as a half size.
pub(super) const PANE: f32 = TILE * 0.5 - 3.;
/// The switch under each tile, from the tile's centre, and its size.
pub(super) const SWITCH_Y: f32 = 24.5;
pub(super) const SWITCH: (f32, f32) = (22., 11.);
/// The ground shadow under the queue: its centre and half size.
pub(super) const SHADOW: (f32, f32, f32) = (110., 82., 6.);
/// The part of the mark that the glint can cross.
pub(super) const BOUNDS: [f32; 4] = [-74., -64., 74., 106.];

/// A part of the mark in a texture: `rect` is its place in logical points relative to the
/// centre of the ring, at rest.
pub(super) struct Sprite {
    pub texture: TextureHandle,
    pub rect: Rect,
}

/// All the parts of the mark for one pixel density and theme.
pub(super) struct Kit {
    pixels_per_point: f32,
    light: bool,
    pub ring: Sprite,
    pub ring_lit: Sprite,
    pub bar: Sprite,
    pub bar_lit: Sprite,
    pub head: Sprite,
    pub slots: Vec<Sprite>,
    pub fills: Vec<Sprite>,
    pub glyphs: Vec<Sprite>,
    pub pane: Sprite,
    pub knob: Sprite,
    /// The silhouette of the steel at rest, in white, for the glint.
    pub metal: Sprite,
}

impl Kit {
    pub fn new(ctx: &Context, look: &Look, pixels_per_point: f32) -> Self {
        let make = |name: &str, bounds: [f32; 4], draw: &dyn Fn(&mut Canvas)| {
            sprite(ctx, name, look, pixels_per_point, bounds, draw)
        };
        let reach = RING_REACH;
        let ring = make("launch-ring", [-reach, -reach, reach, reach], &|canvas| {
            canvas.ring();
        });
        let ring_lit = make(
            "launch-ring-light",
            [-reach, -reach, reach, reach],
            &|canvas| {
                if let Some(line) = arc(RING_START, RING_END, RING_RADIUS) {
                    canvas.lamp(&line);
                }
            },
        );
        let bar_bounds = [-9., BAR_TOP - 4., 9., BAR_BOTTOM + 4.];
        let bar = make("launch-bar", bar_bounds, &|canvas| canvas.bar());
        let bar_lit = make("launch-bar-light", bar_bounds, &|canvas| {
            if let Some(line) = line((0., BAR_CHANNEL.0), (0., BAR_CHANNEL.1)) {
                canvas.lamp(&line);
            }
        });
        let head = make("launch-head", [-11., -11., 11., 11.], &|canvas| {
            canvas.head()
        });
        let mut slots = vec![];
        let mut fills = vec![];
        let mut glyphs = vec![];
        for (index, (x, y)) in QUEUE_X.into_iter().zip(QUEUE_Y).enumerate() {
            let half = TILE * 0.5 + 3.;
            slots.push(make(
                &format!("launch-slot-{index}"),
                [x - half, y - half, x + half, y + SWITCH_Y + SWITCH.1],
                &|canvas| canvas.slot(x, y),
            ));
            let (width, height) = SWITCH;
            fills.push(make(
                &format!("launch-switch-{index}"),
                [
                    x - width * 0.5 - 1.,
                    y + SWITCH_Y - height * 0.5 - 1.,
                    x + width * 0.5 + 1.,
                    y + SWITCH_Y + height * 0.5 + 1.,
                ],
                &|canvas| canvas.fill_switch(x, y + SWITCH_Y),
            ));
            glyphs.push(make(
                &format!("launch-glyph-{index}"),
                [x - PANE, y - PANE, x + PANE, y + PANE],
                &|canvas| canvas.glyph(x, y, Color32::WHITE, 0.95),
            ));
        }
        let pane = make(
            "launch-pane",
            [-PANE - 1., -PANE - 1., PANE + 1., PANE + 1.],
            &|canvas| canvas.pane(),
        );
        let knob_reach = SWITCH.1 * 0.5 + 1.;
        let knob = make(
            "launch-knob",
            [-knob_reach, -knob_reach, knob_reach, knob_reach],
            &|canvas| canvas.knob(),
        );
        let metal = make("launch-metal", BOUNDS, &|canvas| {
            let mut parts = vec![];
            parts.extend(ring_body());
            parts.extend(bar_body());
            for (x, y) in QUEUE_X.into_iter().zip(QUEUE_Y) {
                parts.extend(tile_body(x, y));
            }
            for part in parts {
                canvas.solid(&part, Color32::WHITE, 1.);
            }
        });
        Self {
            pixels_per_point,
            light: look.light,
            ring,
            ring_lit,
            bar,
            bar_lit,
            head,
            slots,
            fills,
            glyphs,
            pane,
            knob,
            metal,
        }
    }

    pub fn fits(&self, pixels_per_point: f32, light: bool) -> bool {
        self.pixels_per_point == pixels_per_point && self.light == light
    }
}

/// Rasterizes `draw` within `bounds` (design units around the ring's centre) into a texture
/// that covers whole physical pixels.
fn sprite(
    ctx: &Context,
    name: &str,
    look: &Look,
    pixels_per_point: f32,
    bounds: [f32; 4],
    draw: &dyn Fn(&mut Canvas),
) -> Sprite {
    let scale = pixels_per_point * MARK_SCALE;
    let [x0, y0, x1, y1] = bounds.map(|edge| edge * scale);
    let (left, top) = (x0.floor(), y0.floor());
    let (width, height) = ((x1.ceil() - left) as u32, (y1.ceil() - top) as u32);
    let mut canvas = Canvas {
        pixmap: Pixmap::new(width.max(1), height.max(1)).expect("a small sprite"),
        at: Transform::from_row(scale, 0., 0., scale, -left, -top),
        look,
    };
    draw(&mut canvas);
    let image = ColorImage::from_rgba_premultiplied(
        [
            canvas.pixmap.width() as usize,
            canvas.pixmap.height() as usize,
        ],
        canvas.pixmap.data(),
    );
    Sprite {
        texture: ctx.load_texture(name, image, TextureOptions::LINEAR),
        rect: Rect::from_min_max(
            pos2(left / pixels_per_point, top / pixels_per_point),
            pos2(
                (left + width as f32) / pixels_per_point,
                (top + height as f32) / pixels_per_point,
            ),
        ),
    }
}

/// A pixmap and the transform from design units to its pixels.
struct Canvas<'a> {
    pixmap: Pixmap,
    at: Transform,
    look: &'a Look,
}

impl Canvas<'_> {
    fn fill(&mut self, path: &Path, shader: Option<Shader<'static>>) {
        if let Some(shader) = shader {
            let paint = Paint {
                shader,
                anti_alias: true,
                ..Paint::default()
            };
            self.pixmap
                .fill_path(path, &paint, FillRule::Winding, self.at, None);
        }
    }

    fn solid(&mut self, path: &Path, color: Color32, opacity: f32) {
        self.fill(path, Some(Shader::SolidColor(paint(color, opacity))));
    }

    /// A part in steel along a ramp of (position, level, alpha) on `axis`.
    fn metal(&mut self, path: &Path, axis: [(f32, f32); 2], ramp: &[(f32, f32, f32)]) {
        let shader = linear(
            axis,
            ramp.iter()
                .map(|&(position, level, alpha)| (position, paint(self.look.tone(level), alpha))),
        );
        self.fill(path, shader);
    }

    /// A part with depth: a darker copy below and to the right, its bevel and a bright edge.
    fn plate(&mut self, path: &Path, axis: [(f32, f32); 2], face: &[(f32, f32, f32)]) {
        if let Some(depth) = path.clone().transform(Transform::from_translate(0.9, 1.6)) {
            self.metal(
                &depth,
                axis,
                &[(0., 0.35, 0.9), (0.5, 0., 0.9), (1., 0.2, 0.9)],
            );
        }
        self.metal(path, axis, face);
        self.edge(path, axis, 1.);
    }

    /// The thin bright edge of a part, brightest toward the light at the top left.
    fn edge(&mut self, path: &Path, axis: [(f32, f32); 2], opacity: f32) {
        let stroke = Stroke {
            width: 0.5,
            ..Stroke::default()
        };
        if let Some(outline) = path.stroke(&stroke, 4.) {
            let shader = linear(
                axis,
                [
                    (0., paint(self.look.tone(1.), 0.75 * opacity)),
                    (1., paint(self.look.tone(0.55), 0.22 * opacity)),
                ],
            );
            self.fill(&outline, shader);
        }
    }

    /// The dark channel along `line` that the accent lights.
    fn groove(&mut self, line: &Path) {
        if let Some(channel) = line.stroke(&round(GROOVE), 4.) {
            self.solid(&channel, self.look.groove, 0.9);
        }
    }

    /// The accent lighting a channel along `line`, with a soft spill onto the steel.
    fn lamp(&mut self, line: &Path) {
        for (width, alpha) in [
            (GROOVE + 4., 0.10),
            (GROOVE + 1.6, 0.22),
            (GROOVE - 0.9, 1.),
        ] {
            if let Some(light) = line.stroke(&round(width), 4.) {
                self.solid(&light, self.look.lamp, alpha);
            }
        }
    }

    fn ring(&mut self) {
        let Some(line) = arc(RING_START, RING_END, RING_RADIUS) else {
            return;
        };
        let reach = RING_RADIUS + RING_WIDTH;
        if let Some(body) = ring_body() {
            self.plate(&body, [(-reach, -reach), (reach, reach)], BEVEL);
        }
        self.groove(&line);
    }

    fn bar(&mut self) {
        let half = BAR_WIDTH * 0.5;
        let axis = [(-half, BAR_TOP), (half, BAR_BOTTOM)];
        if let Some(body) = bar_body() {
            if let Some(depth) = body.clone().transform(Transform::from_translate(0.9, 1.6)) {
                self.metal(&depth, axis, &[(0., 0.3, 0.9), (1., 0., 0.9)]);
            }
            // A rod, lit from the left.
            self.metal(
                &body,
                [(-half, 0.), (half, 0.)],
                &[
                    (0., 0.55, 1.),
                    (0.32, 1., 1.),
                    (0.55, 0.82, 1.),
                    (1., 0.30, 1.),
                ],
            );
            self.edge(&body, axis, 1.);
        }
        if let Some(channel) = line((0., BAR_CHANNEL.0), (0., BAR_CHANNEL.1)) {
            self.groove(&channel);
        }
    }

    /// The bright head of a light running along a channel.
    fn head(&mut self) {
        let accent = self.look.lamp;
        if let Some(head) = PathBuilder::from_circle(0., 0., 10.) {
            let shader = radial(
                (0., 0.),
                10.,
                [
                    (0., paint(mix(accent, Color32::WHITE, 0.6), 0.8)),
                    (0.35, paint(accent, 0.3)),
                    (1., paint(accent, 0.)),
                ],
            );
            self.fill(&head, shader);
        }
    }

    /// The place of an app in the queue: its steel tile with a dark glass pane and the app's
    /// window glyph, over the track of its switch.
    fn slot(&mut self, x: f32, y: f32) {
        let half = TILE * 0.5;
        if let Some(tile) = tile_body(x, y) {
            self.plate(&tile, [(x - half, y - half), (x + half, y + half)], BEVEL);
        }
        if let Some(glass) = rounded(x - PANE, y - PANE, 2. * PANE, 2. * PANE, 4.5) {
            self.solid(&glass, self.look.glass, 0.94);
            let reflection = linear(
                [(x - PANE, y - PANE), (x + 2., y + 4.)],
                [
                    (0., paint(self.look.tone(1.), 0.12)),
                    (1., paint(self.look.tone(1.), 0.)),
                ],
            );
            self.fill(&glass, reflection);
        }
        self.glyph(x, y, self.look.tone(0.8), 0.35);
        let (width, height) = SWITCH;
        let (left, top) = (x - width * 0.5, y + SWITCH_Y - height * 0.5);
        if let Some(track) = rounded(left, top, width, height, height * 0.5) {
            self.solid(&track, self.look.groove, 0.92);
            self.edge(&track, [(left, top), (left + width, top + height)], 0.8);
        }
    }

    /// The window glyph of an app.
    fn glyph(&mut self, x: f32, y: f32, color: Color32, opacity: f32) {
        let stroke = Stroke {
            width: 1.2,
            line_join: tiny_skia::LineJoin::Round,
            ..Stroke::default()
        };
        let glyph = rounded(x - 5.5, y - 4.5, 11., 9., 1.8).and_then(|frame| {
            let mut path = PathBuilder::new();
            path.push_path(&frame);
            path.move_to(x - 5.5, y - 1.5);
            path.line_to(x + 5.5, y - 1.5);
            path.finish()?.stroke(&stroke, 4.)
        });
        if let Some(glyph) = glyph {
            self.solid(&glyph, color, opacity);
        }
    }

    /// The light of an app that is on, filling its pane like a screen.
    fn pane(&mut self) {
        let accent = self.look.lamp;
        if let Some(glass) = rounded(-PANE, -PANE, 2. * PANE, 2. * PANE, 4.5) {
            let screen = radial(
                (0., 0.),
                PANE * 1.5,
                [
                    (0., paint(mix(accent, Color32::WHITE, 0.30), 1.)),
                    (0.45, paint(accent, 1.)),
                    (1., paint(mix(accent, Color32::BLACK, 0.40), 1.)),
                ],
            );
            self.fill(&glass, screen);
        }
    }

    /// The accent filling the track of a switch that is on.
    fn fill_switch(&mut self, x: f32, y: f32) {
        let (width, height) = SWITCH;
        let accent = self.look.lamp;
        let left = x - width * 0.5;
        if let Some(fill) = rounded(left, y - height * 0.5, width, height, height * 0.5) {
            let shader = linear(
                [(left, y), (left + width, y)],
                [
                    (0., paint(mix(accent, Color32::BLACK, 0.15), 1.)),
                    (1., paint(mix(accent, Color32::WHITE, 0.25), 1.)),
                ],
            );
            self.fill(&fill, shader);
        }
    }

    /// The knob of a switch: a polished steel ball.
    fn knob(&mut self) {
        let radius = SWITCH.1 * 0.5 - 1.2;
        if let Some(ball) = PathBuilder::from_circle(0., 0., radius) {
            let shader = radial(
                (-1.2, -1.4),
                radius * 1.45,
                [(0., 1.), (0.55, 0.68), (1., 0.18)]
                    .map(|(position, level)| (position, paint(self.look.tone(level), 1.))),
            );
            self.fill(&ball, shader);
        }
    }
}

/// The ring as a filled outline: its centre line stroked with round caps.
fn ring_body() -> Option<Path> {
    arc(RING_START, RING_END, RING_RADIUS)?.stroke(&round(RING_WIDTH), 4.)
}

fn bar_body() -> Option<Path> {
    let half = BAR_WIDTH * 0.5;
    rounded(-half, BAR_TOP, BAR_WIDTH, BAR_BOTTOM - BAR_TOP, half)
}

fn tile_body(x: f32, y: f32) -> Option<Path> {
    let half = TILE * 0.5;
    rounded(x - half, y - half, TILE, TILE, 7.)
}

/// The bevel of the steel, lit from the top left like the masts and screens of the family.
const BEVEL: &[(f32, f32, f32)] = &[
    (0., 1., 1.),
    (0.38, 0.80, 1.),
    (0.57, 0.30, 1.),
    (0.72, 0.97, 1.),
    (1., 0.56, 1.),
];

fn round(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Round,
        ..Stroke::default()
    }
}

fn paint(color: Color32, alpha: f32) -> Color {
    Color::from_rgba8(
        color.r(),
        color.g(),
        color.b(),
        (alpha.clamp(0., 1.) * 255.).round() as u8,
    )
}

pub(super) fn mix(from: Color32, to: Color32, fraction: f32) -> Color32 {
    let lerp =
        |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * fraction).round() as u8;
    Color32::from_rgba_premultiplied(
        lerp(from.r(), to.r()),
        lerp(from.g(), to.g()),
        lerp(from.b(), to.b()),
        lerp(from.a(), to.a()),
    )
}

fn linear(
    [from, to]: [(f32, f32); 2],
    stops: impl IntoIterator<Item = (f32, Color)>,
) -> Option<Shader<'static>> {
    LinearGradient::new(
        Point::from_xy(from.0, from.1),
        Point::from_xy(to.0, to.1),
        stops
            .into_iter()
            .map(|(position, color)| GradientStop::new(position, color))
            .collect(),
        SpreadMode::Pad,
        Transform::identity(),
    )
}

fn radial(
    center: (f32, f32),
    radius: f32,
    stops: impl IntoIterator<Item = (f32, Color)>,
) -> Option<Shader<'static>> {
    let center = Point::from_xy(center.0, center.1);
    RadialGradient::new(
        center,
        center,
        radius,
        stops
            .into_iter()
            .map(|(position, color)| GradientStop::new(position, color))
            .collect(),
        SpreadMode::Pad,
        Transform::identity(),
    )
}

/// A circular arc around the origin between two angles in degrees (y down), as cubic curves.
fn arc(from: f32, to: f32, radius: f32) -> Option<Path> {
    let sweep = to - from;
    let parts = (sweep.abs() / 45.).ceil().max(1.);
    let step = (sweep / parts).to_radians();
    let handle = 4. / 3. * (step / 4.).tan();
    let mut angle = from.to_radians();
    let mut path = PathBuilder::new();
    path.move_to(radius * angle.cos(), radius * angle.sin());
    for _ in 0..parts as usize {
        let next = angle + step;
        let (c0, s0, c1, s1) = (angle.cos(), angle.sin(), next.cos(), next.sin());
        path.cubic_to(
            radius * (c0 - handle * s0),
            radius * (s0 + handle * c0),
            radius * (c1 + handle * s1),
            radius * (s1 - handle * c1),
            radius * c1,
            radius * s1,
        );
        angle = next;
    }
    path.finish()
}

fn line(from: (f32, f32), to: (f32, f32)) -> Option<Path> {
    let mut path = PathBuilder::new();
    path.move_to(from.0, from.1);
    path.line_to(to.0, to.1);
    path.finish()
}

fn rounded(x: f32, y: f32, width: f32, height: f32, radius: f32) -> Option<Path> {
    let radius = radius.min(width * 0.5).min(height * 0.5);
    // The distance of a quarter circle's control points from its corner.
    let k = radius * (1. - 0.552_284_8);
    let (right, bottom) = (x + width, y + height);
    let mut path = PathBuilder::new();
    path.move_to(x + radius, y);
    path.line_to(right - radius, y);
    path.cubic_to(right - k, y, right, y + k, right, y + radius);
    path.line_to(right, bottom - radius);
    path.cubic_to(right, bottom - k, right - k, bottom, right - radius, bottom);
    path.line_to(x + radius, bottom);
    path.cubic_to(x + k, bottom, x, bottom - k, x, bottom - radius);
    path.line_to(x, y + radius);
    path.cubic_to(x, y + k, x + k, y, x + radius, y);
    path.close();
    path.finish()
}
