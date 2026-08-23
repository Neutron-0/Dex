//! Multi-frame animated GIF decoder and texture sequencer for sprite-based pet themes.

use std::io::Cursor;
use std::time::Duration;

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use image::codecs::gif::GifDecoder;
use image::AnimationDecoder;

/// A single decoded frame in an animated sequence.
#[derive(Clone)]
pub struct SpriteFrame {
    pub image: ColorImage,
    pub duration: Duration,
}

/// An in-memory animated sprite containing decoded RGBA frames and loop duration.
#[derive(Clone)]
pub struct AnimatedSprite {
    pub frames: Vec<SpriteFrame>,
    pub total_duration: Duration,
}

impl AnimatedSprite {
    /// Decode an animated GIF from a raw byte slice into RGBA color images.
    pub fn from_gif_bytes(bytes: &[u8]) -> Result<Self, String> {
        let decoder = GifDecoder::new(Cursor::new(bytes)).map_err(|e| format!("GIF decode error: {e}"))?;
        let raw_frames = decoder
            .into_frames()
            .collect_frames()
            .map_err(|e| format!("GIF frame collection error: {e}"))?;

        if raw_frames.is_empty() {
            return Err("GIF contains no frames".to_string());
        }

        let mut frames = Vec::new();
        let mut total_duration = Duration::ZERO;

        for frame in raw_frames {
            let delay: Duration = frame.delay().into();
            let duration = if delay.is_zero() {
                Duration::from_millis(100)
            } else {
                delay
            };
            total_duration += duration;

            let buffer = frame.into_buffer();
            let (width, height) = buffer.dimensions();
            let raw_rgba = buffer.into_raw();
            let color_image =
                ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &raw_rgba);

            frames.push(SpriteFrame {
                image: color_image,
                duration,
            });
        }

        Ok(Self {
            frames,
            total_duration,
        })
    }

    /// Allocate all frame textures in the egui context.
    pub fn to_texture_player(&self, ctx: &Context, name_prefix: &str) -> TexturePlayer {
        let mut textures = Vec::new();
        for (i, frame) in self.frames.iter().enumerate() {
            let handle = ctx.load_texture(
                format!("{name_prefix}_{i}"),
                frame.image.clone(),
                TextureOptions::LINEAR,
            );
            textures.push((handle, frame.duration));
        }

        TexturePlayer {
            textures,
            total_duration: self.total_duration,
        }
    }
}

/// An active texture player managing cached egui TextureHandles for zero-allocation 60 FPS playback.
pub struct TexturePlayer {
    pub textures: Vec<(TextureHandle, Duration)>,
    pub total_duration: Duration,
}

impl TexturePlayer {
    /// Return the active texture handle corresponding to elapsed time in the animation cycle.
    pub fn get_texture(&self, elapsed: Duration) -> Option<&TextureHandle> {
        if self.textures.is_empty() {
            return None;
        }
        if self.total_duration.is_zero() {
            return Some(&self.textures[0].0);
        }

        let offset_ms = (elapsed.as_millis() % self.total_duration.as_millis()) as u64;
        let mut accum_ms = 0;

        for (tex, dur) in &self.textures {
            accum_ms += dur.as_millis() as u64;
            if offset_ms < accum_ms {
                return Some(tex);
            }
        }

        Some(&self.textures[0].0)
    }
}
