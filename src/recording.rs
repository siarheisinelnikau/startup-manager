//! Opt-in recording of frames presented in the native application window.

use anyhow::{Result, ensure};
use serde::Serialize;
use std::{fs, path::PathBuf, time::Instant};

// At up to 45 Hz for the 1.7 second intro, this leaves headroom for extra native repaints.
const MAX_FRAMES: usize = 80;

pub struct LaunchRecording {
    path: PathBuf,
    first: Option<Instant>,
    size: [u32; 2],
    frames: Vec<(f64, Vec<[u8; 4]>)>,
    complete: bool,
}

#[derive(Serialize)]
struct Frame {
    file: String,
    seconds: f64,
}

impl LaunchRecording {
    pub fn new(path: PathBuf) -> Result<Self> {
        ensure!(
            path.is_absolute() && !path.exists(),
            "Recording needs a fresh absolute directory"
        );
        Ok(Self {
            path,
            first: None,
            size: [0; 2],
            frames: Vec::new(),
            complete: false,
        })
    }

    pub fn present(&mut self, now: Instant, splash: bool, size: [u32; 2], pixels: &[[u8; 4]]) {
        if self.complete || (splash && self.frames.len() >= MAX_FRAMES - 1) {
            return;
        }
        if self.first.is_none() {
            if !splash || size[0] > 1700 || size[1] > 1200 {
                return;
            }
            self.size = size;
        }
        if self.size == size {
            let first = *self.first.get_or_insert(now);
            let seconds = now.duration_since(first).as_secs_f64();
            // Extra native paints need not consume a frame slot. Always keep the handoff.
            if splash
                && self
                    .frames
                    .last()
                    .is_some_and(|(previous, _)| seconds - previous < 1. / 45.)
            {
                return;
            }
            self.frames.push((seconds, pixels.to_vec()));
            self.complete = !splash;
        }
    }

    pub fn write(self) -> Result<()> {
        ensure!(
            self.complete,
            "Launch recording did not reach the inventory at a fixed size"
        );
        fs::create_dir(&self.path)?;
        let mut timeline = Vec::with_capacity(self.frames.len());
        for (index, (seconds, pixels)) in self.frames.into_iter().enumerate() {
            let file = format!("frame-{index:03}.png");
            let mut encoder = png::Encoder::new(
                fs::File::create(self.path.join(&file))?,
                self.size[0],
                self.size[1],
            );
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_compression(png::Compression::Fast);
            let rgb: Vec<u8> = pixels
                .into_iter()
                .flat_map(|[b, g, r, _]| [r, g, b])
                .collect();
            let mut writer = encoder.write_header()?;
            writer.write_image_data(&rgb)?;
            writer.finish()?;
            timeline.push(Frame { file, seconds });
        }
        fs::write(
            self.path.join("timeline.json"),
            serde_json::to_vec_pretty(&timeline)?,
        )?;
        Ok(())
    }
}
