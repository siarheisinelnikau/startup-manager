//! The window and the interface use the same artwork as the executable resource.

pub(crate) const NAME: &str = "Startup Manager";

pub(crate) fn load_mark(ctx: &egui::Context) -> egui::TextureHandle {
    const SIZE: u32 = 64;
    ctx.load_texture(
        "startup-manager-mark",
        egui::ColorImage::from_rgba_unmultiplied(
            [SIZE as usize; 2],
            &crate::icon_pixels::rgba(SIZE),
        ),
        egui::TextureOptions::LINEAR,
    )
}

pub fn window_icon() -> egui::IconData {
    egui::IconData {
        rgba: crate::icon_pixels::rgba(32),
        width: 32,
        height: 32,
    }
}
