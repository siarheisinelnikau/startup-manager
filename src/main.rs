#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod appearance;
mod branding;
mod capture;
mod engine;
mod i18n;
mod icon_pixels;
mod icons;
mod instance;
mod inventory_worker;
mod model;
mod placement;
mod recording;
mod registry;
mod repaint;
mod settings;
mod software;
mod ui;
mod updater;
mod windows_sources;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    if let Err(error) = run() {
        eprintln!("{error:#}");
        std::process::exit(1);
    }
}

fn run() -> anyhow::Result<()> {
    if updater::command_mode()? {
        return Ok(());
    }
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--capture") => {
            let path = args
                .get(2)
                .ok_or_else(|| anyhow::anyhow!("Expected absolute PNG path"))?;
            let screen = args.get(3).map_or("startup", String::as_str);
            let scale = args.get(4).map_or(Ok(1.), |s| s.parse::<f32>())?;
            let width = args.get(5).map_or(Ok(1120), |s| s.parse::<u32>())?;
            let height = args.get(6).map_or(Ok(760), |s| s.parse::<u32>())?;
            let language = i18n::Language::parse(args.get(7).map_or("en", String::as_str))
                .ok_or_else(|| {
                    anyhow::anyhow!("Unsupported capture language; use en, ru, fr, de, es or it")
                })?;
            let theme = match args.get(8).map_or("dark", String::as_str) {
                "dark" => appearance::Theme::Dark,
                "light" => appearance::Theme::Light,
                _ => anyhow::bail!("Unsupported capture theme; use dark or light"),
            };
            capture::run(
                std::path::Path::new(path),
                screen,
                [width, height],
                scale,
                language,
                theme,
            )
        }
        Some("--verify-rendering") => software::verify(
            args.get(2)
                .ok_or_else(|| anyhow::anyhow!("Expected report path"))?
                .into(),
            args.get(3).map(Into::into),
        ),
        Some("--inventory") => {
            let report = windows_sources::scan()?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            Ok(())
        }
        None | Some("--updated") | Some("--cleanup-update") => {
            let Some(instance) = instance::Instance::acquire(&settings::directory())? else {
                return Ok(());
            };
            software::run(&instance)
        }
        _ => anyhow::bail!("Unknown arguments"),
    }
}
