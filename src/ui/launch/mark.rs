//! Places, reveals and tints the steel parts of the mark for one moment of the intro.

use super::{
    BACK, BAR, CARD_RISE, CARD_STAGGER, CARD_START, DECELERATE, GLINT, Look, MARK_SCALE, POWER,
    RING_DRAWN, SPRING, apart, boot, disc, ease, fade, mix, span, stage,
    steel::{
        BAR_CHANNEL, BOUNDS, Kit, QUEUE_X, QUEUE_Y, RING_END, RING_RADIUS, RING_REACH, RING_START,
        SHADOW, SWITCH, SWITCH_Y, Sprite,
    },
};
use egui::{Color32, Mesh, Painter, Pos2, Rect, Stroke, Vec2, epaint::Vertex, pos2, vec2};

/// How strongly the accent tints the steel at the charge; the bevels stay readable under it.
const CHARGE_DEPTH: f32 = 0.82;

/// One moment of the mark.
pub(super) struct Moment {
    pub t: f32,
    /// The fade of the whole mark as it leaves.
    pub out: f32,
    /// How much the mark has grown, flying toward the viewer.
    pub flight: f32,
    pub charge: f32,
    /// The centre of the ring.
    pub center: Pos2,
}

impl Moment {
    /// A point of the mark, from design units around the ring's centre.
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.center + vec2(x, y) * MARK_SCALE * self.flight
    }

    /// Steel at `opacity`, multiplied by the accent as the charge runs through it.
    fn steel(&self, look: &Look, opacity: f32) -> Color32 {
        let tint = mix(Color32::WHITE, look.accent, self.charge * CHARGE_DEPTH);
        fade(tint, opacity)
    }
}

/// Light at `opacity`: a texture drawn as it is.
fn light(opacity: f32) -> Color32 {
    Color32::WHITE.gamma_multiply(opacity.clamp(0., 1.))
}

pub(super) fn paint(painter: &Painter, kit: &Kit, look: &Look, moment: &Moment) {
    let t = moment.t;
    let out = moment.out;
    let (y, half_width, half_height) = SHADOW;
    let shadow = if look.light { 0.22 } else { 0.65 } * ease(t, 0., 300.) * out;
    disc(
        painter,
        moment.at(0., y),
        vec2(half_width, half_height) * MARK_SCALE * moment.flight,
        &[
            (0., fade(Color32::BLACK, shadow)),
            (1., Color32::TRANSPARENT),
        ],
    );

    // The ring closes around from the bottom, then the accent runs once around its channel
    // from the left end of the opening as the queue boots.
    let opacity = ease(t, 0., 160.) * out;
    if opacity > 0. {
        let drawn = DECELERATE.at(span(t, 0., RING_DRAWN)).max(0.02);
        // Beyond the ends of the ring so that its round caps show once it is closed.
        let half = ((RING_END - RING_START) * 0.5 + 12.) * drawn;
        let grow = 0.92 + 0.08 * SPRING.at(span(t, 0., 440.));
        fan(
            painter,
            &kit.ring,
            moment,
            grow,
            90. - half,
            90. + half,
            moment.steel(look, opacity),
        );
        let booted = boot(t);
        if booted > 0. {
            let sweep = RING_END - RING_START + 24.;
            let from = RING_END + 12.;
            fan(
                painter,
                &kit.ring_lit,
                moment,
                1.,
                from,
                from - sweep * booted,
                light(out),
            );
            if booted < 1. {
                let head = (RING_END - (RING_END - RING_START) * booted).to_radians();
                let (x, y) = (RING_RADIUS * head.cos(), RING_RADIUS * head.sin());
                quad(painter, &kit.head, moment, vec2(x, y), light(out));
            }
        }
    }

    // The bar drops into the opening, and lights from the bottom once the ring is complete.
    let opacity = ease(t, BAR.0, BAR.0 + 150.) * out;
    if opacity > 0. {
        let drop = -16. * (1. - BACK.at(span(t, BAR.0, BAR.1)));
        quad(
            painter,
            &kit.bar,
            moment,
            vec2(0., drop),
            moment.steel(look, opacity),
        );
        let powered = DECELERATE.at(span(t, POWER.0, POWER.1));
        if powered > 0. {
            let (bottom, top) = BAR_CHANNEL;
            let cut = bottom + 4. - (bottom - top + 8.) * powered;
            let shown = Rect::from_x_y_ranges(
                f32::NEG_INFINITY..=f32::INFINITY,
                moment.at(0., cut).y..=f32::INFINITY,
            );
            let lit = painter.with_clip_rect(painter.clip_rect().intersect(shown));
            quad(&lit, &kit.bar_lit, moment, Vec2::ZERO, light(out));
            if powered < 1. {
                let head = bottom + (top - bottom) * powered;
                quad(painter, &kit.head, moment, vec2(0., head), light(out));
            }
        }
    }

    for index in 0..QUEUE_X.len() {
        app(painter, kit, look, moment, index);
    }

    if (GLINT.0..=GLINT.1).contains(&t) {
        let x = -125. + 250. * span(t, GLINT.0, GLINT.1);
        glint(
            painter,
            &kit.metal,
            moment,
            x,
            (0.66 - 0.30 * moment.charge) * out,
        );
    }
}

/// The glint: one light stripe on the 30:-17 axis whose centre crosses the horizontal axis of
/// the mark at `x`, drawn through the silhouette of the steel.
fn glint(painter: &Painter, metal: &Sprite, moment: &Moment, x: f32, strength: f32) {
    let across = vec2(30., -17.).normalized() * 15.;
    let along = vec2(17., 30.).normalized();
    let [_, top, _, bottom] = BOUNDS;
    let shine = Color32::WHITE.gamma_multiply(strength.clamp(0., 1.));
    let size = metal.rect.size();
    let mut mesh = Mesh::with_texture(metal.texture.id());
    for y in [top, bottom] {
        let middle = vec2(x, 0.) + along * (y / along.y);
        for (offset, color) in [
            (-1., Color32::TRANSPARENT),
            (0., shine),
            (1., Color32::TRANSPARENT),
        ] {
            let local = (middle + across * offset) * MARK_SCALE;
            mesh.vertices.push(Vertex {
                pos: moment.center + local * moment.flight,
                uv: ((local - metal.rect.min.to_vec2()) / size).to_pos2(),
                color,
            });
        }
    }
    for band in 0..2 {
        mesh.add_triangle(band, band + 1, band + 3);
        mesh.add_triangle(band + 1, band + 4, band + 3);
    }
    let bounds = Rect::from_min_max(
        moment.at(metal.rect.min.x / MARK_SCALE, metal.rect.min.y / MARK_SCALE),
        moment.at(metal.rect.max.x / MARK_SCALE, metal.rect.max.y / MARK_SCALE),
    );
    // Only where the silhouette is: outside it the stripe would sample the texture's edge.
    apart(painter, bounds).add(mesh);
}

/// One app of the queue: its tile slides into place, then its switch flips on as the boot
/// reaches it, the app lights up and a tick rings out from the switch.
fn app(painter: &Painter, kit: &Kit, look: &Look, moment: &Moment, index: usize) {
    let t = moment.t;
    let start = CARD_START + CARD_STAGGER * index as f32;
    let opacity = ease(t, start, start + 160.) * moment.out;
    if opacity <= 0. {
        return;
    }
    // Each app joins the queue from the right and settles into its place.
    let away = 1. - SPRING.at(span(t, start, start + CARD_RISE));
    let slide = vec2(56., 10.) * away;
    let (x, y) = (QUEUE_X[index] + slide.x, QUEUE_Y[index] + slide.y);
    quad(
        painter,
        &kit.slots[index],
        moment,
        slide,
        moment.steel(look, opacity),
    );

    let on_at = stage(index);
    let lit = DECELERATE.at(span(t, on_at + 30., on_at + 260.));
    if lit > 0. {
        // The app comes on like a screen: its light opens from the centre of the pane.
        let open = 0.35 + 0.65 * lit;
        let pane = &kit.pane;
        let place = |corner: Pos2| {
            moment.at(
                x + corner.x / MARK_SCALE * open,
                y + corner.y / MARK_SCALE * open,
            )
        };
        painter.image(
            pane.texture.id(),
            Rect::from_min_max(place(pane.rect.min), place(pane.rect.max)),
            UV,
            light(lit * (0.72 + 0.28 * moment.charge) * opacity),
        );
        quad(
            painter,
            &kit.glyphs[index],
            moment,
            slide,
            light(lit * opacity),
        );
    }

    let flip = BACK.at(span(t, on_at, on_at + 220.));
    let on = ease(t, on_at, on_at + 140.);
    let (width, height) = SWITCH;
    let travel = width - height;
    let knob = (x - travel * 0.5 + travel * flip, y + SWITCH_Y);
    if on > 0. {
        let shown = Rect::from_x_y_ranges(
            f32::NEG_INFINITY..=moment.at(knob.0 + height * 0.5, 0.).x,
            f32::NEG_INFINITY..=f32::INFINITY,
        );
        let fill = painter.with_clip_rect(painter.clip_rect().intersect(shown));
        quad(&fill, &kit.fills[index], moment, slide, light(on * opacity));
    }
    let tick = span(t, on_at + 60., on_at + 380.);
    if tick > 0. && tick < 1. {
        let center = moment.at(knob.0, knob.1);
        let radius = (4.5 + 10. * DECELERATE.at(tick)) * MARK_SCALE * moment.flight;
        apart(
            painter,
            Rect::from_center_size(center, Vec2::splat(2. * radius + 4.)),
        )
        .circle_stroke(
            center,
            radius,
            Stroke::new(
                1.2_f32 * MARK_SCALE,
                fade(look.lamp, 0.75 * (1. - tick).powi(2) * opacity),
            ),
        );
    }
    quad(
        painter,
        &kit.knob,
        moment,
        vec2(knob.0, knob.1),
        moment.steel(look, opacity),
    );
}

const UV: Rect = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));

/// Draws `sprite` moved by `offset` (design units) with the mark's flight.
fn quad(painter: &Painter, sprite: &Sprite, moment: &Moment, offset: Vec2, tint: Color32) {
    let corner = |at: Pos2| moment.at(at.x / MARK_SCALE + offset.x, at.y / MARK_SCALE + offset.y);
    painter.image(
        sprite.texture.id(),
        Rect::from_min_max(corner(sprite.rect.min), corner(sprite.rect.max)),
        UV,
        tint,
    );
}

/// Reveals the part of a ring's `sprite` between two angles (degrees, y down), as a fan from
/// the centre of the ring, grown by `grow`.
fn fan(
    painter: &Painter,
    sprite: &Sprite,
    moment: &Moment,
    grow: f32,
    from: f32,
    to: f32,
    tint: Color32,
) {
    let steps = ((to - from).abs() / 5.).ceil().max(1.) as u32;
    let mut mesh = Mesh::with_texture(sprite.texture.id());
    let size = sprite.rect.size();
    let mut vertex = |x: f32, y: f32| {
        let local = vec2(x, y) * MARK_SCALE;
        mesh.vertices.push(Vertex {
            pos: moment.center + local * moment.flight * grow,
            uv: ((local - sprite.rect.min.to_vec2()) / size).to_pos2(),
            color: tint,
        });
    };
    vertex(0., 0.);
    // Past the caps, where the textures are clear.
    let reach = RING_REACH - 1.;
    for step in 0..=steps {
        let angle = (from + (to - from) * step as f32 / steps as f32).to_radians();
        vertex(reach * angle.cos(), reach * angle.sin());
    }
    for step in 0..steps {
        mesh.add_triangle(0, step + 1, step + 2);
    }
    painter.add(mesh);
}
