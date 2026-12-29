//! Optional graphics for an intentionally reduced browser bundle.
//! Real files always take precedence. No audio, levels, or physics are substituted.
use std::sync::{Arc, OnceLock};

const FALLBACKS: [(&str, u32, u32); 3] = [
    ("square", 8, 8),
    ("gravityLine_001", 16, 64),
    ("streak_01_001", 16, 16),
];

pub fn effect(name: &str) -> Option<Arc<Vec<u8>>> {
    let stem = name.strip_suffix(".png")?;
    let stem = stem.strip_suffix("@2x").or_else(|| stem.strip_suffix("-hd")).unwrap_or(stem);
    let at = FALLBACKS.iter().position(|(key, _, _)| *key == stem)?;
    static CACHE: [OnceLock<Arc<Vec<u8>>>; 3] = [const { OnceLock::new() }; 3];
    Some(CACHE[at].get_or_init(|| {
        let (_, w, h) = FALLBACKS[at];
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let fade_x = 1.0 - (2.0 * (x as f32 + 0.5) / w as f32 - 1.0).abs();
                let fade_y = 1.0 - (2.0 * (y as f32 + 0.5) / h as f32 - 1.0).abs();
                let a = match at {
                    0 => 255,
                    1 => (180.0 * fade_x * fade_y) as u8,
                    _ => (255.0 * fade_x) as u8,
                };
                pixels.extend_from_slice(&[255, 255, 255, a]);
            }
        }
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.write_header().unwrap().write_image_data(&pixels).unwrap();
        }
        Arc::new(out)
    }).clone())
}

pub fn density_aliases(name: &str) -> Option<[String; 3]> {
    let (stem, ext) = name.rsplit_once('.')?;
    if !matches!(ext, "png" | "plist") { return None }
    let base = ["@2x", "-hd", "-uhd"].iter().find_map(|s| stem.strip_suffix(s)).unwrap_or(stem);
    if !base.starts_with("icons/") && !(ext == "png" && FALLBACKS.iter().any(|(key, _, _)| *key == base)) { return None }
    Some([format!("{base}-hd.{ext}"), format!("{base}@2x.{ext}"), format!("{base}.{ext}")])
}

/// Adapt a default cosmetic atlas only if an exact or matching-density atlas is absent.
pub fn icon_default(name: &str) -> Option<(&str, String, &str)> {
    let (stem, ext) = name.strip_prefix("icons/")?.rsplit_once('.')?;
    if !matches!(ext, "png" | "plist") { return None }
    let stem = ["@2x", "-hd", "-uhd"].iter().find_map(|s| stem.strip_suffix(s)).unwrap_or(stem);
    let (family, id) = stem.rsplit_once('_')?;
    if !matches!(family, "player" | "player_ball" | "ship" | "bird" | "dart" | "robot" | "spider" | "swing" | "jetpack")
        || id.is_empty() || !id.bytes().all(|c| c.is_ascii_digit()) { return None }
    let default = format!("{family}_01");
    if stem == default { return None }
    Some((stem, default, ext))
}
