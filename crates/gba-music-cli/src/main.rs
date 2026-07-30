//! # GBA Music CLI
//!
//! Command-line interface for creating, inspecting, playing, and exporting
//! `.gbasong` files.
//!
//! ```sh
//! gba-music-cli new song.gbasong 4        # Create a new 4-channel song
//! gba-music-cli info song.gbasong          # Show song info
//! gba-music-cli play song.gbasong          # Play with GBA audio emulation
//! gba-music-cli export-wav song.gbasong out.wav  # Export to WAV
//! gba-music-cli export-gba song.gbasong         # Export GBA binary
//! gba-music-cli export-header song.gbasong      # Export C header for ROMs
//! ```

use gba_music_core::Song;
use gba_music_engine::AudioEngine;
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 2 {
        print_usage();
        return Ok(());
    }

    match args[1].as_str() {
        "play" => {
            if args.len() < 3 {
                eprintln!("Usage: gba-music-cli play <file.gbasong>");
                return Ok(());
            }
            let song = Song::load_from_file(&args[2])?;
            play_song(song)?;
        }
        "new" => {
            if args.len() < 3 {
                eprintln!("Usage: gba-music-cli new <file.gbasong> [channels]");
                return Ok(());
            }
            let channels: u8 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(4);
            let song = Song::new(channels);
            song.save_to_file(&args[2])?;
            println!("Created new song: {} ({} channels)", args[2], channels);
        }
        "info" => {
            if args.len() < 3 {
                eprintln!("Usage: gba-music-cli info <file.gbasong>");
                return Ok(());
            }
            let song = Song::load_from_file(&args[2])?;
            print_info(&song);
        }
        "export-wav" => {
            if args.len() < 4 {
                eprintln!("Usage: gba-music-cli export-wav <in.gbasong> <out.wav>");
                return Ok(());
            }
            let song = Song::load_from_file(&args[2])?;
            export_wav(&song, &args[3])?;
        }
        "export-gba" => {
            if args.len() < 3 {
                eprintln!("Usage: gba-music-cli export-gba <in.gbasong> [out.gba]");
                return Ok(());
            }
            let song = Song::load_from_file(&args[2])?;
            let out_path = if args.len() >= 4 {
                args[3].clone()
            } else {
                let mut p = args[2].clone();
                if p.ends_with(".gbasong") {
                    p = p[..p.len() - 7].to_string();
                }
                format!("{}.gba", p)
            };
            let data = gba_music_core::gba_export::export_gba_format(&song);
            std::fs::write(&out_path, data)?;
            println!("Exported GBA song data to {}", out_path);
        }
        "export-header" => {
            if args.len() < 3 {
                eprintln!("Usage: gba-music-cli export-header <in.gbasong> [out.h]");
                return Ok(());
            }
            let song = Song::load_from_file(&args[2])?;
            let out_path = if args.len() >= 4 {
                args[3].clone()
            } else {
                "song_data.h".into()
            };
            let header = gba_music_core::gba_export::export_c_header(&song);
            std::fs::write(&out_path, header)?;
            println!("Exported C header to {}", out_path);
        }
        _ => print_usage(),
    }

    Ok(())
}

fn print_usage() {
    println!("GBA Music CLI");
    println!("  play <file>             Play a .gbasong file");
    println!("  new <file> [ch]         Create a new empty song");
    println!("  info <file>             Show song information");
    println!("  export-wav <in> <out>   Export song to WAV");
    println!("  export-gba <in> [out]   Export to GBA binary format");
    println!("  export-header <in> [out] Export as C header for ROMs");
}

fn print_info(song: &Song) {
    println!("Song Info:");
    println!("  Channels: {}", song.header.num_channels);
    println!("  BPM: {}", song.header.bpm);
    println!("  Ticks/Row: {}", song.header.ticks_per_row);
    println!("  Rows/Pattern: {}", song.header.rows_per_pattern);
    println!("  Patterns: {}", song.patterns.len());
    println!("  Instruments: {}", song.instruments.len());
    println!("  Samples: {}", song.samples.len());
    println!("  Song Order: {:?}", song.song_order);
}

fn play_song(song: Song) -> Result<(), Box<dyn std::error::Error>> {
    let engine = AudioEngine::spawn(song)?;
    engine.play();

    println!("Playing... Press Enter to stop");
    io::stdin().read_line(&mut String::new())?;

    engine.stop();
    Ok(())
}

fn export_wav(song: &Song, path: &str) -> Result<(), Box<dyn std::error::Error>> {
    use std::fs::File;
    use std::io::BufWriter;

    let mut player = gba_music_engine::Player::new(song.clone());
    player.play();

    let sample_rate: u32 = 44100;
    let channels = 2;
    let total_ticks = song.song_order.len() as u32 * song.header.rows_per_pattern as u32 * song.header.ticks_per_row as u32 + 100;
    let samples_per_tick = (sample_rate as f32 * 2.5 / song.header.bpm as f32) as usize;
    let total_samples = total_ticks as usize * samples_per_tick;

    let mut audio_data: Vec<f32> = vec![0.0; total_samples * channels as usize];
    player.render_audio(&mut audio_data, channels as usize);

    let file = File::create(path)?;
    let mut writer = BufWriter::new(file);

    let data_size = (audio_data.len() * 2) as u32;
    let wav_size = 36 + data_size;

    writer.write_all(b"RIFF")?;
    writer.write_all(&wav_size.to_le_bytes())?;
    writer.write_all(b"WAVE")?;

    writer.write_all(b"fmt ")?;
    writer.write_all(&16u32.to_le_bytes())?;
    writer.write_all(&1u16.to_le_bytes())?; // PCM
    writer.write_all(&(channels as u16).to_le_bytes())?;
    writer.write_all(&sample_rate.to_le_bytes())?;
    let byte_rate = sample_rate * channels as u32 * 2;
    writer.write_all(&byte_rate.to_le_bytes())?;
    writer.write_all(&(channels as u16 * 2).to_le_bytes())?;
    writer.write_all(&16u16.to_le_bytes())?;

    writer.write_all(b"data")?;
    writer.write_all(&data_size.to_le_bytes())?;

    for sample in &audio_data {
        let v = (sample * 32767.0).clamp(-32768.0, 32767.0) as i16;
        writer.write_all(&v.to_le_bytes())?;
    }

    println!("Exported to {}", path);
    Ok(())
}
