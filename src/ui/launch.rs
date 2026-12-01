//! The finite launch scene shares the ordinary window and inventory worker.

use crate::{appearance::Colors, branding::NAME, i18n::Language};
use egui::{Color32, Context, Rect, RichText, Stroke, StrokeKind, TextureHandle, Ui, pos2, vec2};
use std::{io::Cursor, time::Duration};

// The final quarter is the handoff to the inventory. Thirty frames per second are
// enough for the short scan while keeping the CPU renderer's workload bounded.
const RUN_TIME: f64 = 1.24;
const HANDOFF: f32 = 0.77;
const FRAME_INTERVAL: Duration = Duration::from_millis(33);

enum Clock {
    Live(Option<f64>),
    Frozen(f32),
}

pub(super) struct Splash {
    artwork: TextureHandle,
    brand: TextureHandle,
    clock: Clock,
}

impl Splash {
    pub(super) fn live(ctx: &Context, brand: &TextureHandle) -> Self {
        Self {
            artwork: load_artwork(ctx),
            brand: brand.clone(),
            clock: Clock::Live(None),
        }
    }

    pub(super) fn frozen(ctx: &Context, brand: &TextureHandle, phase: f32) -> Self {
        Self {
            artwork: load_artwork(ctx),
            brand: brand.clone(),
            clock: Clock::Frozen(phase),
        }
    }

    pub(super) fn frame(&mut self, ctx: &Context) -> Option<Frame> {
        let progress = match &mut self.clock {
            Clock::Live(start) => {
                let (now, predicted_dt) = ctx.input(|input| (input.time, input.predicted_dt));
                let elapsed = now - *start.get_or_insert(now);
                if elapsed >= RUN_TIME {
                    return None;
                }
                let wait = FRAME_INTERVAL.min(Duration::from_secs_f64(RUN_TIME - elapsed));
                // egui subtracts the predicted frame time before passing the deadline to the host.
                let prediction = Duration::try_from_secs_f32(predicted_dt).unwrap_or_default();
                ctx.request_repaint_after(wait + prediction);
                (elapsed / RUN_TIME) as f32
            }
            Clock::Frozen(progress) => *progress,
        };
        Some(Frame { progress })
    }

    pub(super) fn show(
        &self,
        ui: &mut Ui,
        bounds: Rect,
        frame: Frame,
        language: Language,
        colors: &Colors,
        busy: bool,
    ) -> bool {
        let curtain = frame.curtain(bounds);
        let scene = Rect::from_center_size(
            bounds.center() - vec2(0., frame.handoff() * 36.),
            vec2(bounds.width().min(936.) - 24., 348.),
        );
        let clip = curtain.intersect(ui.clip_rect());
        let previous_clip = ui.clip_rect();
        ui.set_clip_rect(clip);
        let painter = ui.painter();
        painter.rect_filled(curtain, 0, colors.bg);
        painter.rect(
            scene,
            16,
            colors.panel,
            Stroke::new(1_f32, colors.border),
            StrokeKind::Inside,
        );

        let split = scene.left() + scene.width() * 0.44;
        let image = Rect::from_min_max(
            pos2(split + 8., scene.top() + 14.),
            scene.right_bottom() - vec2(14., 14.),
        );
        self.paint_art(ui, image, frame);

        let left = scene.left() + 34.;
        let line = |top, height| {
            Rect::from_min_max(
                pos2(left, scene.top() + top),
                pos2(split - 16., scene.top() + top + height),
            )
        };
        ui.put(
            Rect::from_min_size(pos2(left, scene.top() + 45.), vec2(34., 34.)),
            egui::Image::new((self.brand.id(), vec2(34., 34.))),
        );
        ui.put(
            line(109., 53.),
            egui::Label::new(RichText::new(NAME).size(37.).strong().color(colors.text)).wrap(),
        );
        let status = if busy {
            "Reading startup entries…"
        } else {
            "Opening the startup list…"
        };
        ui.put(
            line(173., 46.),
            egui::Label::new(
                RichText::new(language.text(status))
                    .size(16.)
                    .color(colors.muted),
            )
            .wrap(),
        );

        let queue = ui.painter();
        for index in 0..3 {
            let x = left + index as f32 * 33.;
            let segment = Rect::from_min_size(pos2(x, scene.top() + 235.), vec2(25., 3.));
            queue.rect_filled(segment, 2, colors.border);
            let progress = ease((frame.progress * 5.2 - index as f32 * 0.67).clamp(0., 1.));
            if progress > 0. {
                queue.rect_filled(
                    Rect::from_min_size(segment.min, vec2(segment.width() * progress, 3.)),
                    2,
                    colors.accent,
                );
            }
        }
        let skipped = ui
            .put(
                line(266., 38.),
                egui::Button::new(language.text("Skip intro")),
            )
            .clicked();
        ui.set_clip_rect(previous_clip);
        skipped
    }

    fn paint_art(&self, ui: &Ui, image: Rect, frame: Frame) {
        let reveal = ease(((frame.progress - 0.08) / 0.43).clamp(0., 1.));
        let rail = Color32::from_rgb(146, 180, 246);
        ui.painter()
            .rect_filled(image, 12, Color32::from_rgb(13, 19, 34));
        let edge = image.left() + image.width() * (0.66 + 0.34 * reveal);
        let reveal_rect = Rect::from_min_max(image.min, pos2(edge, image.bottom()));
        let aspect = self.artwork.size()[0] as f32 / self.artwork.size()[1] as f32;
        let target = image.aspect_ratio();
        let zoom = 0.94 + reveal * 0.06;
        let crop = vec2((target / aspect).min(1.), (aspect / target).min(1.)) * zoom;
        let pan = (vec2(1., 1.) - crop) * (0.68 - 0.30 * reveal);
        let uv = Rect::from_min_size(pan.to_pos2(), crop);
        let art = egui::epaint::RectShape::filled(image, 12, Color32::WHITE)
            .with_texture(self.artwork.id(), uv);
        let clip = ui.clip_rect().intersect(reveal_rect);
        ui.painter().with_clip_rect(clip).add(art);

        if reveal < 1. {
            let inset = 24.;
            let painter = ui.painter();
            painter.line_segment(
                [
                    pos2(edge, image.top() + inset),
                    pos2(edge, image.bottom() - inset),
                ],
                Stroke::new(1_f32, rail.gamma_multiply(0.66)),
            );
            let head = pos2(edge, image.top() + image.height() * (0.27 + 0.43 * reveal));
            painter.circle_filled(head, 3., rail);
        }
        let queue = ease(((frame.progress - 0.26) / 0.43).clamp(0., 1.));
        let painter = ui.painter();
        let center = pos2(image.center().x, image.bottom() - 23.);
        for index in 0..3 {
            let rise = (queue * 3. - index as f32).clamp(0., 1.);
            let x = center.x - 26. + index as f32 * 26.;
            let y = center.y + (1. - rise) * 7.;
            let marker = Rect::from_center_size(pos2(x, y), vec2(16. + 5. * rise, 3.));
            painter.rect_filled(marker, 2, rail.gamma_multiply(0.24 + 0.65 * rise));
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Frame {
    progress: f32,
}

impl Frame {
    pub(super) fn handing_off(self) -> bool {
        self.progress > HANDOFF
    }

    fn handoff(self) -> f32 {
        ease(((self.progress - HANDOFF) / (1. - HANDOFF)).clamp(0., 1.))
    }

    fn curtain(self, bounds: Rect) -> Rect {
        Rect::from_min_max(
            bounds.min,
            pos2(
                bounds.right(),
                bounds.bottom() - self.handoff() * bounds.height(),
            ),
        )
    }
}

fn ease(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

fn load_artwork(ctx: &Context) -> TextureHandle {
    let bytes = include_bytes!("../../assets/launch-queue.png");
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().expect("valid embedded launch artwork");
    let mut pixels = vec![0; reader.output_buffer_size().expect("bounded launch artwork")];
    let frame = reader
        .next_frame(&mut pixels)
        .expect("decodable launch artwork");
    let size = [frame.width as usize, frame.height as usize];
    let image = match frame.color_type {
        png::ColorType::Rgb => egui::ColorImage::from_rgb(size, &pixels[..frame.buffer_size()]),
        png::ColorType::Rgba => {
            egui::ColorImage::from_rgba_unmultiplied(size, &pixels[..frame.buffer_size()])
        }
        _ => unreachable!("launch artwork must be in color"),
    };
    ctx.load_texture("launch-queue", image, egui::TextureOptions::LINEAR)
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
