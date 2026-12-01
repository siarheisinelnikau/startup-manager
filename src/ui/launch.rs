//! The startup window shows this state only while its first inventory is pending.

use crate::{appearance::Colors, branding::NAME, i18n::Language};
use egui::{Align, Align2, Layout, RichText, TextureHandle, Ui, UiBuilder, Vec2};

pub(super) fn show(ui: &mut Ui, brand: &TextureHandle, language: Language, colors: &Colors) {
    let available = ui.available_rect_before_wrap();
    let content = Align2::CENTER_CENTER
        .align_size_within_rect(Vec2::new(available.width().min(480.), 145.), available);
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(content)
            .layout(Layout::top_down(Align::Center)),
        |ui| {
            ui.image((brand.id(), Vec2::splat(64.)));
            ui.add_space(12.);
            ui.heading(RichText::new(NAME).size(27.).color(colors.text));
            ui.add_space(4.);
            ui.label(
                RichText::new(language.text("Reading startup entries…"))
                    .size(15.)
                    .color(colors.muted),
            );
        },
    );
}
