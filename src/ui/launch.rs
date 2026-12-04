//! The launch intro, drawn over the window while the first scan runs.
//!
//! A steel power symbol assembles and a queue of four startup apps rises under it. As the accent
//! runs once around the ring like a boot, each app's switch flips on with a tick and the app
//! lights up. When the ring is complete the bar lights, the steel charges with the accent and two
//! rings pulse out of the symbol. The mark then flies toward the viewer while an iris opens from
//! the power symbol onto the startup list, which steps forward into place. A click or a key runs
//! that ending at once. The look and the pacing follow the Desktop Radio and YouTube Web intros.

mod mark;
mod steel;

use crate::{appearance::Theme, branding::NAME, i18n::Language};
use egui::{
    Color32, Context, FontFamily, FontId, Id, LayerId, Mesh, Order, Painter, Pos2, Rect, Stroke,
    Vec2, emath::TSTransform, pos2, text::LayoutJob, text::TextFormat, vec2,
};
use std::time::Duration;
use steel::{QUEUE_X, mix};

/// The font family of the title, registered with the interface fonts.
pub(super) const TITLE_FONT: &str = "launch-title";
/// The tagline under the boot timeline.
pub(super) const TAGLINE: &str = "Review what starts with Windows";

// The stages of the intro, in milliseconds from its first presented frame.
const RING_DRAWN: f32 = 380.;
const BAR: (f32, f32) = (160., 440.);
const CARD_START: f32 = 220.;
const CARD_STAGGER: f32 = 50.;
const CARD_RISE: f32 = 360.;
/// The accent runs around the ring; each app switches on as it passes a fifth of the way.
const BOOT: (f32, f32) = (400., 780.);
const POWER: (f32, f32) = (770., 850.);
const CHARGE: [f32; 4] = [780., 880., 960., 1140.];
const PULSES: [(f32, f32); 2] = [(800., 1.), (920., 0.7)];
const PULSE_LENGTH: f32 = 420.;
const GLINT: (f32, f32) = (380., 1080.);
const TITLE: (f32, f32) = (100., 360.);
const RULE: (f32, f32) = (200., 430.);
const CAPTION: (f32, f32) = (500., 760.);
const TEXT_OUT: (f32, f32) = (1210., 1380.);
const EXIT: (f32, f32) = (1320., 1640.);
const OPEN_START: f32 = 1380.;
pub(super) const END: f32 = 1720.;
/// A click or a key runs the ending over this time.
const DISMISS: f32 = 340.;
const FRAME_INTERVAL: Duration = Duration::from_millis(15);

/// The share of the iris that is clear; the rest is its soft edge.
const IRIS_CLEAR: f32 = 0.68;
/// How much the mark grows as it flies toward the viewer.
const FLIGHT: f32 = 0.32;
/// How far the list stands back behind the intro, as a share of its size.
const DEPTH: f32 = 0.08;

// The layout in logical points from the centre of the ring. The mark is drawn in design units
// scaled by MARK_SCALE.
const MARK_SCALE: f32 = 1.7;
const MARK_TOP: f32 = -57. * MARK_SCALE;
const MARK_BOTTOM: f32 = 106. * MARK_SCALE;
const MARK_HEIGHT: f32 = MARK_BOTTOM - MARK_TOP;
const TITLE_TOP: f32 = MARK_BOTTOM + 20.;
const TITLE_HEIGHT: f32 = 33.;
const RULE_Y: f32 = TITLE_TOP + TITLE_HEIGHT + 19.;
const RULE_HALF: f32 = 120.;
const CAPTION_TOP: f32 = RULE_Y + 12.;
const CAPTION_HEIGHT: f32 = 17.;
const BLOCK_MIDDLE: f32 = (MARK_TOP + CAPTION_TOP + CAPTION_HEIGHT) * 0.5;

const WARM: Color32 = Color32::from_rgb(0xe1, 0xc9, 0x92);

const STANDARD: Curve = Curve(0.4, 0., 0.2, 1.);
const DECELERATE: Curve = Curve(0., 0., 0.2, 1.);
const ACCELERATE: Curve = Curve(0.4, 0., 1., 1.);
const SPRING: Curve = Curve(0.22, 1.18, 0.36, 1.);
const BACK: Curve = Curve(0.34, 1.56, 0.64, 1.);
/// The pace of the boot: a soft start and a soft landing around an even middle.
const PACE: Curve = Curve(0.3, 0., 0.55, 1.);

/// A cubic-bezier easing curve from (0, 0) to (1, 1) through two control points.
#[derive(Clone, Copy)]
struct Curve(f32, f32, f32, f32);

impl Curve {
    fn at(self, x: f32) -> f32 {
        if x <= 0. || x >= 1. {
            return x.clamp(0., 1.);
        }
        let value = |t: f32, p: f32, q: f32| {
            let u = 1. - t;
            3. * u * u * t * p + 3. * u * t * t * q + t * t * t
        };
        let (mut lo, mut hi) = (0., 1.);
        for _ in 0..17 {
            let mid = (lo + hi) * 0.5;
            if value(mid, self.0, self.2) < x {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        value((lo + hi) * 0.5, self.1, self.3)
    }
}

fn span(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0., 1.)
}

fn ease(t: f32, from: f32, to: f32) -> f32 {
    STANDARD.at(span(t, from, to))
}

fn charge(t: f32) -> f32 {
    ease(t, CHARGE[0], CHARGE[1]) * (1. - ease(t, CHARGE[2], CHARGE[3]))
}

/// How far the accent has run around the ring.
fn boot(t: f32) -> f32 {
    PACE.at(span(t, BOOT.0, BOOT.1))
}

/// How far the boot runs before it reaches the app at `index` of the queue, which is also
/// where the app's stage tick sits on the boot timeline.
fn share(index: usize) -> f32 {
    (QUEUE_X[index] * MARK_SCALE + RULE_HALF) / (2. * RULE_HALF)
}

/// When the boot reaches the app at `index` of the queue and its switch flips on.
fn stage(index: usize) -> f32 {
    let share = share(index);
    let (mut lo, mut hi) = BOOT;
    for _ in 0..17 {
        let mid = (lo + hi) * 0.5;
        if boot(mid) < share {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    hi
}

/// A quick rise and a slower fall over 0..1, for a beat.
fn bump(x: f32) -> f32 {
    if x <= 0. || x >= 1. {
        0.
    } else if x < 0.3 {
        STANDARD.at(x / 0.3)
    } else {
        ((1. - x) / 0.7).powi(2)
    }
}

fn fade(color: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (alpha.clamp(0., 1.) * 255.).round() as u8,
    )
}

/// The colours of the intro, from the window's theme.
struct Look {
    backdrop: Color32,
    text: Color32,
    muted: Color32,
    accent: Color32,
    /// The accent as a light in the steel: in the channels, the switches and the app panes.
    lamp: Color32,
    /// The dark channel along the ring and the bar, and the switch tracks.
    groove: Color32,
    /// The pane of an app tile before it lights up.
    glass: Color32,
    light: bool,
    /// The three tones of the steel: shadow, body and highlight.
    steel: [Color32; 3],
}

impl Look {
    fn new(theme: Theme) -> Self {
        let colors = theme.colors();
        let light = theme == Theme::Light;
        let steel = mix(colors.muted, colors.border, 0.30);
        let tones = if light {
            [
                mix(colors.text, colors.accent, 0.25),
                mix(colors.muted, colors.accent, 0.30),
                mix(colors.accent, colors.bg, 0.48),
            ]
        } else {
            [
                mix(mix(steel, colors.bg, 0.78), colors.accent, 0.12),
                mix(steel, colors.bg, 0.32),
                mix(steel, Color32::WHITE, 0.86),
            ]
        };
        Self {
            backdrop: colors.bg,
            text: colors.text,
            muted: colors.muted,
            accent: colors.accent,
            lamp: if light {
                mix(colors.accent, Color32::WHITE, 0.55)
            } else {
                colors.accent
            },
            groove: mix(tones[0], Color32::BLACK, if light { 0.35 } else { 0.45 }),
            glass: if light {
                mix(tones[0], Color32::BLACK, 0.20)
            } else {
                mix(colors.bg, tones[1], 0.18)
            },
            light,
            steel: tones,
        }
    }

    /// A tone of the steel from 0, the deepest shadow, to 1, the brightest edge.
    fn tone(&self, level: f32) -> Color32 {
        let [shade, body, shine] = self.steel;
        if level < 0.5 {
            mix(shade, body, level * 2.)
        } else {
            mix(body, shine, (level - 0.5) * 2.)
        }
    }
}

#[derive(Debug)]
enum Clock {
    /// Starts at the first presented frame, so layout before Windows shows the window does not
    /// consume the intro.
    Live(Option<f64>),
    /// Holds one moment of the intro for captures.
    Frozen(f32),
}

pub(super) struct Splash {
    clock: Clock,
    dismissed_at: Option<f64>,
    /// The steel parts of the mark, for the window's pixel density and theme.
    kit: Option<steel::Kit>,
}

/// One moment of the intro.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    t: f32,
    /// How far a click or a key has run the ending, 0..1.
    dismissed: f32,
}

impl Frame {
    fn leave(self) -> f32 {
        span(self.t, EXIT.0, EXIT.1).max(self.dismissed)
    }

    fn open(self) -> f32 {
        span(self.t, OPEN_START, END).max(self.dismissed)
    }

    fn text(self) -> f32 {
        (1. - ease(self.t, TEXT_OUT.0, TEXT_OUT.1))
            * (1. - STANDARD.at((2. * self.dismissed).min(1.)))
    }

    /// How to place the interface under the intro: hidden until the iris opens, then stepping
    /// forward from the power symbol into place.
    pub(super) fn content(self, screen: Rect, pixels_per_point: f32) -> Option<TSTransform> {
        let open = self.open();
        (open > 0.).then(|| {
            let scale = 1. - DEPTH * (1. - DECELERATE.at(open));
            let center = origin(screen, pixels_per_point).to_vec2();
            TSTransform::new(center * (1. - scale), scale)
        })
    }

    /// The part of the window that the iris shows while it opens.
    pub(super) fn opening(self, screen: Rect, pixels_per_point: f32) -> Option<Rect> {
        let open = STANDARD.at(self.open());
        (open > 0.).then(|| {
            let center = origin(screen, pixels_per_point);
            let radius = reach(screen, center) * open / IRIS_CLEAR;
            Rect::from_center_size(center, Vec2::splat(2. * radius)).intersect(screen)
        })
    }
}

/// The distance from `center` to the farthest corner of the window.
fn reach(screen: Rect, center: Pos2) -> f32 {
    [
        screen.left_top(),
        screen.right_top(),
        screen.left_bottom(),
        screen.right_bottom(),
    ]
    .into_iter()
    .map(|corner| corner.distance(center))
    .fold(0., f32::max)
}

/// The centre of the ring, with the whole scene centred in the window.
fn origin(screen: Rect, pixels_per_point: f32) -> Pos2 {
    let snap = |value: f32| (value * pixels_per_point).round() / pixels_per_point;
    pos2(
        snap(screen.center().x),
        snap(screen.center().y - BLOCK_MIDDLE),
    )
}

impl Splash {
    pub(super) fn live() -> Self {
        Self {
            clock: Clock::Live(None),
            dismissed_at: None,
            kit: None,
        }
    }

    pub(super) fn frozen(millis: f32) -> Self {
        Self {
            clock: Clock::Frozen(millis),
            dismissed_at: None,
            kit: None,
        }
    }

    pub(super) fn presented(&mut self, time: f64) {
        if let Clock::Live(start) = &mut self.clock {
            start.get_or_insert(time);
        }
    }

    /// Runs the ending at once from `time`.
    pub(super) fn dismiss(&mut self, time: f64) {
        self.dismissed_at.get_or_insert(time);
    }

    /// The current moment, or `None` once the intro has ended.
    pub(super) fn frame(&self, ctx: &Context) -> Option<Frame> {
        let (now, predicted_dt) = ctx.input(|input| (input.time, input.predicted_dt));
        let frame = self.frame_at(now)?;
        if matches!(self.clock, Clock::Live(_)) {
            // egui subtracts the predicted frame time before passing the deadline to the host.
            let prediction = Duration::try_from_secs_f32(predicted_dt).unwrap_or_default();
            ctx.request_repaint_after(FRAME_INTERVAL + prediction);
        }
        Some(frame)
    }

    /// The moment at wall-clock `now`. A late paint skips frames rather than stretching the intro.
    fn frame_at(&self, now: f64) -> Option<Frame> {
        match self.clock {
            Clock::Frozen(t) => Some(Frame { t, dismissed: 0. }),
            Clock::Live(start) => {
                let t = start.map_or(0., |start| ((now - start) * 1000.).max(0.)) as f32;
                let dismissed = self
                    .dismissed_at
                    .map_or(0., |at| ((now - at) * 1000. / f64::from(DISMISS)).max(0.))
                    as f32;
                (t < END && dismissed < 1.).then_some(Frame {
                    t,
                    dismissed: dismissed.min(1.),
                })
            }
        }
    }

    pub(super) fn show(&mut self, ctx: &Context, frame: Frame, language: Language, theme: Theme) {
        let screen = ctx.content_rect();
        let ppp = ctx.pixels_per_point();
        let look = Look::new(theme);
        let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("launch")));
        let t = frame.t;
        let open = STANDARD.at(frame.open());
        let leave = frame.leave();
        let out = 1. - STANDARD.at(leave);
        let center = origin(screen, ppp);
        // The room and its glow are there from the first frame, so that the software renderer
        // keeps them until the iris opens.
        if let Some(placement) = frame.content(screen, ppp) {
            // The list stands back while the iris opens; the window around it is backdrop.
            let list = placement * screen;
            for band in [
                Rect::from_min_max(screen.left_top(), pos2(list.left(), screen.bottom())),
                Rect::from_min_max(pos2(list.right(), screen.top()), screen.right_bottom()),
                Rect::from_min_max(screen.left_top(), pos2(screen.right(), list.top())),
                Rect::from_min_max(pos2(screen.left(), list.bottom()), screen.right_bottom()),
            ] {
                if band.is_positive() {
                    apart(&painter, band).rect_filled(band.expand(0.5), 0., look.backdrop);
                }
            }
        }
        room(&painter, screen, center, &look, open, ppp);
        if out <= 0. {
            return;
        }
        let charge = charge(t);

        // The mark leaves by flying toward the viewer from the power symbol, faster as it goes.
        let flight = 1. + FLIGHT * ACCELERATE.at(leave);
        if charge > 0. {
            disc(
                &painter,
                center,
                Vec2::splat(MARK_HEIGHT * 0.7 * flight),
                &[
                    (0., fade(look.accent, 0.42 * charge * out)),
                    (1., Color32::TRANSPARENT),
                ],
            );
        }
        for (begin, brightness) in PULSES {
            let pulse = span(t, begin, begin + PULSE_LENGTH);
            if pulse > 0. && pulse < 1. {
                ring(
                    &painter,
                    center,
                    MARK_HEIGHT * (0.10 + 1.05 * STANDARD.at(pulse)) * flight,
                    fade(look.accent, 0.5 * (1. - pulse).powi(2) * brightness * out),
                );
            }
        }

        if !self
            .kit
            .as_ref()
            .is_some_and(|kit| kit.fits(ppp, look.light))
        {
            self.kit = Some(steel::Kit::new(ctx, &look, ppp));
        }
        if let Some(kit) = &self.kit {
            let moment = mark::Moment {
                t,
                out,
                flight,
                charge,
                center,
            };
            mark::paint(&painter, kit, &look, &moment);
        }

        // The text clears before the list's own labels show through the iris.
        let text = frame.text();
        let title = ease(t, TITLE.0, TITLE.1) * text;
        if title > 0. {
            let color = fade(mix(look.text, look.accent, charge * 0.85), title);
            let galley = painter.layout_job(LayoutJob::single_section(
                NAME.to_owned(),
                TextFormat {
                    font_id: FontId::new(27., FontFamily::Name(TITLE_FONT.into())),
                    color,
                    extra_letter_spacing: 0.6,
                    ..TextFormat::default()
                },
            ));
            let lift = 6. * (1. - ease(t, TITLE.0, TITLE.1));
            let top = center.y + TITLE_TOP + (TITLE_HEIGHT - galley.size().y) * 0.5 + lift;
            let at = pos2(center.x - galley.size().x * 0.5, top);
            apart(&painter, Rect::from_min_size(at, galley.size()).expand(4.))
                .galley(at, galley, color);
        }
        rule(&painter, center, t, &look, charge, text);
        let caption = ease(t, CAPTION.0, CAPTION.1) * text;
        if caption > 0. {
            let galley = painter.layout_no_wrap(
                language.text(TAGLINE).to_owned(),
                FontId::proportional(15.),
                fade(look.muted, caption),
            );
            let lift = 6. * (1. - ease(t, CAPTION.0, CAPTION.1));
            let top = center.y + CAPTION_TOP + (CAPTION_HEIGHT - galley.size().y) * 0.5 + lift;
            let at = pos2(center.x - galley.size().x * 0.5, top);
            apart(&painter, Rect::from_min_size(at, galley.size()).expand(4.)).galley(
                at,
                galley,
                fade(look.muted, caption),
            );
        }
    }
}

/// The boot timeline under the name: its track draws out from the centre, the accent fills it
/// from the left with the boot, and a stage tick under each app lights as the fill passes it.
fn rule(painter: &Painter, center: Pos2, t: f32, look: &Look, charge: f32, opacity: f32) {
    let drawn = ease(t, RULE.0, RULE.1);
    if drawn <= 0. || opacity <= 0. {
        return;
    }
    let y = center.y + RULE_Y;
    let painter = &apart(
        painter,
        Rect::from_center_size(pos2(center.x, y - 4.), vec2(2. * RULE_HALF + 40., 44.)),
    );
    let reach = RULE_HALF * drawn;
    let track = fade(
        look.tone(1.),
        if look.light { 0.55 } else { 0.30 } * opacity,
    );
    strip(
        painter,
        y,
        1.,
        &[
            (center.x - reach, Color32::TRANSPARENT),
            (center.x, track),
            (center.x + reach, Color32::TRANSPARENT),
        ],
    );

    let booted = boot(t);
    let head = -RULE_HALF + 2. * RULE_HALF * booted;
    if booted > 0. {
        // The fill fades in at the left end like the track, then runs at full strength.
        let lamp = fade(look.accent, (0.85 + 0.15 * charge) * opacity);
        let shade = |x: f32| {
            fade(
                lamp,
                span(x, -RULE_HALF, -RULE_HALF * 0.45) * lamp.a() as f32 / 255.,
            )
        };
        let from = -reach;
        let to = head.min(reach);
        if to > from {
            let middle = (-RULE_HALF * 0.45).clamp(from, to);
            strip(
                painter,
                y,
                1. + 0.5 * charge,
                &[
                    (center.x + from, shade(from)),
                    (center.x + middle, shade(middle)),
                    (center.x + to, shade(to)),
                ],
            );
        }
    }

    for (index, x) in QUEUE_X.into_iter().enumerate() {
        let x = x * MARK_SCALE;
        let appear = ((drawn - x.abs() / RULE_HALF) * 6.).clamp(0., 1.);
        if appear <= 0. {
            continue;
        }
        let at = stage(index);
        let lit = ease(t, at, at + 120.);
        let beat = bump(span(t, at, at + 320.));
        let x = center.x + x;
        if beat > 0. {
            disc(
                painter,
                pos2(x, y - 4.),
                Vec2::splat(9.),
                &[
                    (0., fade(look.accent, 0.45 * beat * opacity)),
                    (1., Color32::TRANSPARENT),
                ],
            );
        }
        let color = fade(
            mix(look.tone(1.), look.accent, lit),
            (if look.light { 0.6 } else { 0.4 } + 0.55 * lit) * appear * opacity,
        );
        painter.line_segment(
            [pos2(x, y - 8. - 2. * beat), pos2(x, y - 2.5)],
            Stroke::new(1.3_f32, color),
        );
    }

    let needle = ease(t, BOOT.0, BOOT.0 + 100.) * (1. - ease(t, BOOT.1, BOOT.1 + 160.)) * opacity;
    if needle > 0. {
        let x = center.x + head;
        disc(
            painter,
            pos2(x, y - 3.),
            Vec2::splat(16.),
            &[
                (
                    0.,
                    fade(look.accent, 0.45 * (0.45 + 0.55 * charge) * needle),
                ),
                (1., Color32::TRANSPARENT),
            ],
        );
        let color = if look.light {
            look.accent
        } else {
            mix(Color32::WHITE, look.accent, 0.55 + 0.45 * charge)
        };
        painter.rect_filled(
            Rect::from_min_size(pos2(x - 1., y - 13.), vec2(2., 18.)),
            1.,
            fade(color, needle),
        );
    }
}

/// A horizontal band of `half_height` around `y` through colour stops along x.
fn strip(painter: &Painter, y: f32, half_height: f32, stops: &[(f32, Color32)]) {
    let mut mesh = Mesh::default();
    for &(x, color) in stops {
        mesh.colored_vertex(pos2(x, y - half_height), color);
        mesh.colored_vertex(pos2(x, y + half_height), color);
    }
    for index in 0..stops.len() as u32 - 1 {
        let at = index * 2;
        mesh.add_triangle(at, at + 1, at + 2);
        mesh.add_triangle(at + 1, at + 3, at + 2);
    }
    painter.add(mesh);
}

/// A painter that keeps its shapes in their own primitive, clipped to `bounds`. The software
/// renderer caches each primitive, so a part that does not change is not rasterized again, and
/// it composites only the area of each part.
fn apart(painter: &Painter, bounds: Rect) -> Painter {
    painter.with_clip_rect(bounds.expand(1.).intersect(painter.clip_rect()))
}

/// The window's backdrop with its quiet lights: a cool light at the top right, a warm one at the
/// bottom left and the accent's halo around the mark. It is one vertex-coloured grid, cut into
/// tiles that the software renderer keeps between frames. While the iris opens (`open` > 0) the
/// tiles that its soft edge crosses are drawn again with a round opening at the power symbol.
fn room(painter: &Painter, screen: Rect, center: Pos2, look: &Look, open: f32, ppp: f32) {
    const TILES: (u32, u32) = (8, 6);
    const CELLS: u32 = 5;
    let edge = screen.width().min(screen.height());
    let lights = [
        (
            screen.left_top() + vec2(screen.width() * 0.94, screen.height() * 0.06),
            edge * 1.10,
            look.accent,
            [0.09, 0.025, 0.],
        ),
        (
            screen.left_top() + vec2(screen.width() * 0.03, screen.height() * 0.98),
            edge * 0.85,
            WARM,
            [0.035, 0.0175, 0.],
        ),
        (
            center + vec2(0., 22. * MARK_SCALE),
            MARK_HEIGHT * 1.25,
            look.accent,
            [0.30, 0.083, 0.],
        ),
    ];
    let shade = |at: Pos2, alpha: f32| {
        let mut color = [look.backdrop.r(), look.backdrop.g(), look.backdrop.b()].map(f32::from);
        for (middle, radius, light, [inner, half, outer]) in lights {
            let near = at.distance(middle) / radius;
            let strength = if near < 0.5 {
                inner + (half - inner) * near / 0.5
            } else {
                half + (outer - half) * span(near, 0.5, 1.)
            };
            for (channel, light) in color.iter_mut().zip([light.r(), light.g(), light.b()]) {
                *channel += (f32::from(light) - *channel) * strength;
            }
        }
        let [r, g, b] = color.map(|channel| channel.round() as u8);
        fade(Color32::from_rgb(r, g, b), alpha)
    };
    let reach = reach(screen, center);
    let radius = (reach * open / IRIS_CLEAR).max(1.);
    let (columns, rows) = (TILES.0 * CELLS, TILES.1 * CELLS);
    // The grid lines lie on whole physical pixels, so that neighbouring tiles meet without a seam.
    let snap = |value: f32| (value * ppp).round() / ppp;
    let point = |column: u32, row: u32| {
        pos2(
            snap(screen.left() + screen.width() * column as f32 / columns as f32),
            snap(screen.top() + screen.height() * row as f32 / rows as f32),
        )
    };
    for tile_row in 0..TILES.1 {
        for tile_column in 0..TILES.0 {
            let (left, top) = (tile_column * CELLS, tile_row * CELLS);
            let bounds = Rect::from_min_max(point(left, top), point(left + CELLS, top + CELLS));
            let near = bounds.distance_to_pos(center);
            let far = [
                bounds.left_top(),
                bounds.right_top(),
                bounds.left_bottom(),
                bounds.right_bottom(),
            ]
            .into_iter()
            .map(|corner| corner.distance(center))
            .fold(0., f32::max);
            let painter = painter.with_clip_rect(bounds.intersect(painter.clip_rect()));
            if open <= 0. || near >= radius {
                let mut mesh = Mesh::default();
                for row in top..=top + CELLS {
                    for column in left..=left + CELLS {
                        let at = point(column, row);
                        mesh.colored_vertex(at, shade(at, 1.));
                    }
                }
                for row in 0..CELLS {
                    for column in 0..CELLS {
                        let at = row * (CELLS + 1) + column;
                        let below = at + CELLS + 1;
                        mesh.add_triangle(at, at + 1, below);
                        mesh.add_triangle(at + 1, below + 1, below);
                    }
                }
                painter.add(mesh);
            } else if far > radius * IRIS_CLEAR {
                painter.add(opening(screen, bounds, center, radius, &shade));
            }
        }
    }
}

/// The room within `tile` outside a soft round opening of `radius` at `center`: rings over the
/// angles that the tile covers, from the clear centre out past the tile, kept within the window.
fn opening(
    screen: Rect,
    tile: Rect,
    center: Pos2,
    radius: f32,
    shade: &dyn Fn(Pos2, f32) -> Color32,
) -> Mesh {
    use std::f32::consts::{PI, TAU};
    let corners = [
        tile.left_top(),
        tile.right_top(),
        tile.left_bottom(),
        tile.right_bottom(),
    ];
    let far = corners
        .iter()
        .map(|corner| corner.distance(center))
        .fold(0., f32::max);
    let (from, to) = if tile.contains(center) {
        (0., TAU)
    } else {
        let middle = (tile.center() - center).angle();
        let offsets = corners.map(|corner| {
            let offset = (corner - center).angle() - middle;
            (offset + PI).rem_euclid(TAU) - PI
        });
        (
            middle + offsets.iter().copied().fold(f32::MAX, f32::min),
            middle + offsets.iter().copied().fold(f32::MIN, f32::max),
        )
    };
    let steps = ((to - from) / 3_f32.to_radians()).ceil().max(1.) as u32;
    let mut radii = vec![(radius * IRIS_CLEAR, 0.), (radius, 1.)];
    let mut next = radius;
    while next < far + 2. {
        next = (next * 1.2).max(next + 16.);
        radii.push((next, 1.));
    }
    let mut mesh = Mesh::default();
    for &(at, alpha) in &radii {
        for step in 0..=steps {
            let angle = from + (to - from) * step as f32 / steps as f32;
            let point =
                (center + vec2(angle.cos(), angle.sin()) * at).clamp(screen.min, screen.max);
            mesh.colored_vertex(point, shade(point, alpha));
        }
    }
    let row = steps + 1;
    for ring in 0..radii.len() as u32 - 1 {
        for step in 0..steps {
            let inner = ring * row + step;
            let outer = inner + row;
            mesh.add_triangle(inner, outer, inner + 1);
            mesh.add_triangle(inner + 1, outer, outer + 1);
        }
    }
    mesh
}

/// A thin ring as small arc segments, each its own primitive, so that a growing ring does not
/// make the renderer composite the whole square around it.
fn ring(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    const SEGMENTS: u32 = 32;
    const STEPS: u32 = 4;
    let radii = [
        (radius - 1.75, Color32::TRANSPARENT),
        (radius - 0.75, color),
        (radius + 0.75, color),
        (radius + 1.75, Color32::TRANSPARENT),
    ];
    for segment in 0..SEGMENTS {
        let mut mesh = Mesh::default();
        let mut bounds = Rect::NOTHING;
        for step in 0..=STEPS {
            let angle =
                std::f32::consts::TAU * (segment * STEPS + step) as f32 / (SEGMENTS * STEPS) as f32;
            let direction = vec2(angle.cos(), angle.sin());
            for (at, color) in radii {
                let point = center + direction * at;
                bounds.extend_with(point);
                mesh.colored_vertex(point, color);
            }
        }
        for step in 0..STEPS {
            for band in 0..3 {
                let at = step * 4 + band;
                mesh.add_triangle(at, at + 1, at + 4);
                mesh.add_triangle(at + 1, at + 5, at + 4);
            }
        }
        apart(painter, bounds).add(mesh);
    }
}

/// A radial gradient through (share of `radius`, colour) stops, as a vertex-coloured mesh.
fn disc(painter: &Painter, center: Pos2, radius: Vec2, stops: &[(f32, Color32)]) {
    const SEGMENTS: u32 = 128;
    let reach = stops.last().map_or(0., |(at, _)| *at);
    let painter = apart(painter, Rect::from_center_size(center, 2. * reach * radius));
    let mut mesh = Mesh::default();
    let mut rings = 0;
    let solid_center = stops.first().is_some_and(|(at, _)| *at <= 0.);
    if solid_center {
        mesh.colored_vertex(center, stops[0].1);
    }
    for &(at, color) in &stops[usize::from(solid_center)..] {
        for segment in 0..SEGMENTS {
            let angle = std::f32::consts::TAU * segment as f32 / SEGMENTS as f32;
            mesh.colored_vertex(
                center + vec2(angle.cos() * radius.x, angle.sin() * radius.y) * at,
                color,
            );
        }
        rings += 1;
    }
    let first = u32::from(solid_center);
    if solid_center {
        for segment in 0..SEGMENTS {
            mesh.add_triangle(0, first + segment, first + (segment + 1) % SEGMENTS);
        }
    }
    for ring in 0..rings.max(1) - 1 {
        let inner = first + ring * SEGMENTS;
        let outer = inner + SEGMENTS;
        for segment in 0..SEGMENTS {
            let next = (segment + 1) % SEGMENTS;
            mesh.add_triangle(inner + segment, outer + segment, inner + next);
            mesh.add_triangle(inner + next, outer + segment, outer + next);
        }
    }
    painter.add(mesh);
}

pub(super) fn system_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut enabled = 0i32;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one Win32 BOOL into the supplied buffer.
    let result = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0)
    };
    result != 0 && enabled != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [Rect; 2] = [
        Rect::from_min_max(pos2(0., 0.), pos2(1120., 760.)),
        Rect::from_min_max(pos2(0., 0.), pos2(900., 620.)),
    ];

    #[test]
    fn every_open_hides_the_list_until_the_iris() {
        for screen in SCREENS {
            for ppp in [1., 1.25, 1.5] {
                for t in [0., 15., 120., 400., 800., 1200., OPEN_START] {
                    assert!(Frame { t, dismissed: 0. }.content(screen, ppp).is_none());
                }
                let opening = Frame {
                    t: 1500.,
                    dismissed: 0.,
                }
                .content(screen, ppp)
                .unwrap();
                assert!((1. - DEPTH..1.).contains(&opening.scaling));
                let center = origin(screen, ppp);
                // The list steps forward from the power symbol, which stays in place.
                assert!((opening * center).distance(center) < 1e-3);
                let open = Frame {
                    t: END,
                    dismissed: 0.,
                }
                .content(screen, ppp)
                .unwrap();
                assert_eq!(open.scaling, 1.);
            }
        }
    }

    #[test]
    fn late_paint_does_not_extend_the_intro() {
        let mut splash = Splash::live();
        assert_eq!(splash.frame_at(9.).unwrap().t, 0.);
        splash.presented(10.);
        splash.presented(10.5);
        assert_eq!(splash.frame_at(10.25).unwrap().t, 250.);
        assert!(splash.frame_at(10. + f64::from(END - 1.) / 1000.).is_some());
        assert!(splash.frame_at(10. + f64::from(END) / 1000.).is_none());
        assert!(splash.frame_at(13.).is_none());
    }

    #[test]
    fn a_click_or_key_runs_the_ending_at_once() {
        let mut splash = Splash::live();
        splash.presented(0.);
        splash.dismiss(0.3);
        splash.dismiss(0.32);
        let ending = splash.frame_at(0.3 + 0.17).unwrap();
        assert!(ending.leave() >= 0.5 && ending.open() >= 0.5);
        assert!(ending.text() < 0.01);
        assert!(ending.content(SCREENS[0], 1.).is_some());
        assert!(splash.frame_at(0.3 + f64::from(DISMISS) / 1000.).is_none());
    }

    #[test]
    fn each_app_switches_on_in_queue_order_as_the_boot_passes_it() {
        let stages: Vec<f32> = (0..QUEUE_X.len()).map(stage).collect();
        assert!(stages.windows(2).all(|pair| pair[1] - pair[0] > 40.));
        assert!(stages[0] > BOOT.0 && stages[QUEUE_X.len() - 1] < BOOT.1);
        for (index, at) in stages.into_iter().enumerate() {
            assert!((boot(at) - share(index)).abs() < 0.01);
        }
        assert!(POWER.0 <= BOOT.1 && CHARGE[0] <= POWER.1);
    }

    #[test]
    fn the_steel_is_drawn_on_whole_pixels_at_every_scale_and_theme() {
        let ctx = Context::default();
        for theme in [Theme::Dark, Theme::Light] {
            let look = Look::new(theme);
            for ppp in [1., 1.25, 1.5, 2.] {
                let kit = steel::Kit::new(&ctx, &look, ppp);
                assert!(kit.fits(ppp, look.light) && !kit.fits(ppp, !look.light));
                let center = origin(SCREENS[0], ppp);
                let mut sprites =
                    vec![&kit.ring, &kit.ring_lit, &kit.bar, &kit.bar_lit, &kit.metal];
                sprites.extend(kit.slots.iter().chain(&kit.glyphs).chain(&kit.fills));
                for sprite in sprites {
                    // At rest every part covers whole physical pixels, so it is drawn without
                    // resampling and stays crisp.
                    let rect = sprite.rect.translate(center.to_vec2());
                    for value in [rect.min.x, rect.min.y, rect.max.x, rect.max.y] {
                        assert!(((value * ppp) - (value * ppp).round()).abs() < 1e-3);
                    }
                    assert_eq!(
                        sprite.texture.size(),
                        [
                            (rect.width() * ppp).round() as usize,
                            (rect.height() * ppp).round() as usize
                        ]
                    );
                }
            }
        }
    }
}
