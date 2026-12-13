//! Play baked sounds from the command line, to judge them by ear.
//!
//! usage: cargo run -p ll-audio --example listen -- <BAKE>/audio [ID[:SLOT]|music:ID]...
//!   with no ids it plays every effect in turn; `music:title` plays a track for 20 s.

use std::time::Duration;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(
        args.next()
            .unwrap_or("assets/baked/shadowlands/audio".into()),
    );
    let mut audio = ll_audio::Audio::open(&dir)?;
    let mut ids: Vec<String> = args.collect();
    if ids.is_empty() {
        ids = (0..=255u8)
            .filter(|&i| audio.has_effect(i))
            .map(|i| i.to_string())
            .collect();
    }
    for id in ids {
        if let Some(m) = id.strip_prefix("music:") {
            println!("music {m}");
            audio.play_music(m)?;
            std::thread::sleep(Duration::from_secs(20));
            audio.stop_music();
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        let (e, slot) = match id.split_once(':') {
            Some((e, s)) => (e.parse()?, Some(s.parse()?)),
            None => (id.parse()?, None),
        };
        println!("effect {e} {slot:?}");
        audio.play_effect(e, slot, ll_audio::Placement::CENTRE);
        std::thread::sleep(Duration::from_millis(1200));
    }
    Ok(())
}
