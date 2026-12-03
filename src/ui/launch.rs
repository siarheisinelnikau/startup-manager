//! The finite launch scene shares the ordinary window and inventory worker.

use crate::{appearance::Colors, branding::NAME, i18n::Language};
use egui::{
    Align, Color32, Context, Rect, RichText, Stroke, StrokeKind, TextureHandle, Ui, pos2, vec2,
};
use std::{io::Cursor, time::Duration};

const RUN_TIME: f64 = 1.94;
const HANDOFF: f32 = 0.74;
const FRAME_INTERVAL: Duration = Duration::from_millis(33);
const WHOLE_IMAGE: Rect = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
const STAGE: Color32 = Color32::from_rgb(15, 20, 36);
const LIGHT: Color32 = Color32::from_rgb(165, 181, 244);

#[derive(Debug)]
enum Clock {
    Live(Option<f64>),
    Frozen(f32),
}

pub(super) struct Splash {
    deck: TextureHandle,
    apps: [TextureHandle; 3],
    clock: Clock,
}

impl Splash {
    fn new(ctx: &Context, clock: Clock) -> Self {
        Self {
            deck: load(
                ctx,
                "launch-deck",
                include_bytes!("../../assets/launch-deck.png"),
            ),
            apps: [
                load(
                    ctx,
                    "launch-browser",
                    include_bytes!("../../assets/launch-browser.png"),
                ),
                load(
                    ctx,
                    "launch-files",
                    include_bytes!("../../assets/launch-files.png"),
                ),
                load(
                    ctx,
                    "launch-music",
                    include_bytes!("../../assets/launch-music.png"),
                ),
            ],
            clock,
        }
    }

    pub(super) fn live(ctx: &Context) -> Self {
        Self::new(ctx, Clock::Live(None))
    }

    pub(super) fn frozen(ctx: &Context, phase: f32) -> Self {
        Self::new(ctx, Clock::Frozen(phase))
    }

    pub(super) fn presented(&mut self, time: f64) {
        if let Clock::Live(start) = &mut self.clock {
            start.get_or_insert(time);
        }
    }

    pub(super) fn frame(&self, ctx: &Context) -> Option<Frame> {
        let progress = match self.clock {
            Clock::Frozen(progress) => progress,
            Clock::Live(start) => {
                let (now, predicted_dt) = ctx.input(|input| (input.time, input.predicted_dt));
                let elapsed = start.map_or(0., |start| (now - start).max(0.));
                if elapsed >= RUN_TIME {
                    return None;
                }
                let wait = FRAME_INTERVAL.min(Duration::from_secs_f64(RUN_TIME - elapsed));
                // egui subtracts the predicted frame time before passing the deadline to the host.
                let prediction = Duration::try_from_secs_f32(predicted_dt).unwrap_or_default();
                ctx.request_repaint_after(wait + prediction);
                (elapsed / RUN_TIME) as f32
            }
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
        let handoff = frame.handoff();
        let scene = Rect::from_center_size(
            bounds.center() + vec2(0., handoff * bounds.height() * 0.53),
            vec2(
                bounds.width().min(944.) - 24.,
                bounds.height().min(452.) - 16.,
            ),
        );
        let previous_clip = ui.clip_rect();
        ui.set_clip_rect(previous_clip.intersect(frame.curtain(bounds)));
        let painter = ui.painter();
        painter.rect_filled(frame.curtain(bounds), 0, colors.bg);
        painter.rect(
            scene,
            20,
            STAGE,
            Stroke::new(1_f32, LIGHT.gamma_multiply(0.35)),
            StrokeKind::Inside,
        );

        let line = |top, height| {
            Rect::from_min_size(
                pos2(scene.left() + 24., scene.top() + top),
                vec2(scene.width() - 48., height),
            )
        };
        ui.put(
            line(21., 40.),
            egui::Label::new(
                RichText::new(NAME)
                    .size(31.)
                    .strong()
                    .color(Color32::from_rgb(241, 244, 255)),
            )
            .halign(Align::Center),
        );
        let status = if busy {
            "Reading startup entries…"
        } else {
            "Opening the startup list…"
        };
        ui.put(
            line(62., 22.),
            egui::Label::new(
                RichText::new(language.text(status))
                    .size(15.)
                    .color(Color32::from_rgb(179, 190, 218)),
            )
            .halign(Align::Center),
        );

        let deck_width = scene.width() * (0.735 - handoff * 0.18);
        let deck_height = (deck_width / 3.16).min(scene.height() * 0.51);
        let deck = Rect::from_center_size(
            pos2(scene.center().x, scene.top() + scene.height() * 0.59),
            vec2(deck_width, deck_height * (1. - handoff * 0.26)),
        );
        self.paint_queue(ui, deck, frame);

        let skipped = !frame.handing_off()
            && ui
                .put(
                    Rect::from_center_size(
                        pos2(scene.center().x, scene.bottom() - 34.),
                        vec2(154., 30.),
                    ),
                    egui::Button::new(
                        egui::RichText::new(language.text("Skip intro"))
                            .color(Color32::from_rgb(226, 232, 252)),
                    )
                    .fill(Color32::from_rgb(27, 35, 57))
                    .stroke(Stroke::new(1_f32, Color32::from_rgb(78, 91, 123))),
                )
                .clicked();
        ui.set_clip_rect(previous_clip);
        skipped
    }

    fn paint_queue(&self, ui: &Ui, deck: Rect, frame: Frame) {
        let painter = ui.painter();
        painter.image(self.deck.id(), deck, WHOLE_IMAGE, Color32::WHITE);
        let handoff = frame.handoff();
        // Each window slides into its own bay, briefly lights it, then stays docked.
        for (index, ((arrival, drift), sprite)) in [(0., -0.115), (0.215, 0.145), (0.43, 0.115)]
            .into_iter()
            .zip(&self.apps)
            .enumerate()
        {
            let age = frame.progress - arrival;
            if age < -0.045 {
                continue;
            }
            let fly = smooth(age / 0.174);
            let launch = smooth((age - 0.168) / 0.065);
            let pulse = launch * (1. - smooth((age - 0.223) / 0.125));
            let visibility = if index == 0 {
                1.
            } else {
                smooth((age + 0.045) / 0.085)
            };
            let slot = pos2(
                deck.left() + deck.width() * (0.19 + index as f32 * 0.31),
                deck.center().y,
            );
            let size = deck.width() * (0.205 + (1. - fly) * 0.052 + pulse * 0.035);
            let image = Rect::from_center_size(
                slot + vec2(
                    deck.width() * drift * (1. - fly),
                    -deck.height() * (0.48 * (1. - fly) + pulse * 0.075),
                ),
                vec2(size, size / 1.37 * (1. - 0.35 * handoff)),
            );
            if launch > 0. {
                let bay =
                    Rect::from_center_size(slot, vec2(deck.width() * 0.257, deck.height() * 0.70));
                painter.rect_stroke(
                    bay,
                    10,
                    Stroke::new(
                        1. + pulse * 2.,
                        LIGHT.gamma_multiply(0.55 * launch + 0.45 * pulse),
                    ),
                    StrokeKind::Inside,
                );
            }
            painter.image(
                sprite.id(),
                image,
                WHOLE_IMAGE,
                Color32::WHITE.gamma_multiply(visibility),
            );
            if launch > 0. {
                let marker = pos2(slot.x + deck.width() * 0.111, slot.y + deck.height() * 0.26);
                let radius = 8. + pulse * 3.;
                painter.circle_filled(marker, radius, Color32::from_rgb(33, 54, 53));
                painter.circle_stroke(
                    marker,
                    radius,
                    Stroke::new(
                        1_f32,
                        Color32::from_rgb(154, 199, 183).gamma_multiply(launch),
                    ),
                );
                painter.line_segment(
                    [marker + vec2(-3.2, 0.), marker + vec2(-1., 2.4)],
                    Stroke::new(
                        1.5_f32,
                        Color32::from_rgb(206, 229, 218).gamma_multiply(launch),
                    ),
                );
                painter.line_segment(
                    [marker + vec2(-1., 2.4), marker + vec2(3.4, -2.7)],
                    Stroke::new(
                        1.5_f32,
                        Color32::from_rgb(206, 229, 218).gamma_multiply(launch),
                    ),
                );
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    progress: f32,
}

impl Frame {
    pub(super) fn handing_off(self) -> bool {
        self.progress > HANDOFF
    }

    fn handoff(self) -> f32 {
        smooth((self.progress - HANDOFF) / (1. - HANDOFF))
    }

    fn curtain(self, bounds: Rect) -> Rect {
        Rect::from_min_max(
            pos2(
                bounds.left(),
                bounds.top() + self.handoff() * bounds.height(),
            ),
            bounds.max,
        )
    }
}

fn smooth(progress: f32) -> f32 {
    let t = progress.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn load(ctx: &Context, name: &str, bytes: &[u8]) -> TextureHandle {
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
    ctx.load_texture(name, image, egui::TextureOptions::LINEAR)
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
