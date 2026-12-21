//! (mods) For every announcer line: how loud its recording is and what the bank adds to it, in dB.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).ok_or("usage: loudness <store>")?;
    let store = mvs_store::Store::open(std::path::Path::new(&dir))?;
    let menu = mvs_ui::bundle::Bundle::load(&store, "menu")?.menu.ok_or("no menu data")?;
    let init = mvs_data::sound::load_init(&store)?;
    let (banks, sounds) = (store.kind("soundbank")?, store.kind("sound")?);
    for item in &menu.cosmetics.announcer {
        let pack = mvs_data::stored_announcer_pack(&store, &item.path)?;
        for row in &pack.rows {
            let Some(event) = init.events.get(&row.3.to_ascii_lowercase()) else { continue };
            let bytes = banks.bytes(&event.path)?;
            let bank: serde_json::Value =
                serde_json::from_slice(&bytes[8..8 + u32::from_le_bytes(bytes[4..8].try_into()?) as usize])?;
            for media in bank["media"].as_object().into_iter().flat_map(|m| m.values()) {
                let path = media["path"].as_str().ok_or("media without a path")?;
                let pcm = mvs_audio::decode::load(&sounds, Default::default(), path)?;
                // loudness over the parts that are not silence, in 50 ms pieces
                let piece = (pcm.rate as usize / 20).max(1);
                let powers: Vec<f64> = (0..pcm.channels as usize)
                    .flat_map(|c| pcm.channel(c).chunks(piece))
                    .map(|s| s.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>() / s.len() as f64)
                    .filter(|&p| p > 1e-5)
                    .collect();
                let rms = 10.0 * (powers.iter().sum::<f64>() / powers.len().max(1) as f64).max(1e-12).log10();
                let peak = 20.0 * f64::from(pcm.data.iter().fold(0f32, |a, v| a.max(v.abs()))).max(1e-9).log10();
                if let Ok(wavs) = std::env::var("MVS_WAV_DIR") {
                    // raw: u32 rate, u32 channels, then planar f32
                    let mut raw = pcm.rate.to_le_bytes().to_vec();
                    raw.extend_from_slice(&u32::from(pcm.channels).to_le_bytes());
                    raw.extend(pcm.data.iter().flat_map(|v| v.to_le_bytes()));
                    std::fs::write(format!("{wavs}/{}.raw", row.3.to_ascii_lowercase()), raw)?;
                }
                let m = mvs_data::sound::decode_medium(&sounds.bytes(path)?, path)?.header.norm;
                println!(
                    "{}",
                    serde_json::json!({ "pack": item.name, "alias": row.0, "event": row.3, "rms": rms, "peak": peak, "norm": m })
                );
            }
        }
    }
    Ok(())
}
