use gba_music_core::{Effect, Instrument, Note, Panning, PatternCell, Sample, Song};
use gba_music_engine::AudioEngine;
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut song = Song::new(4);

    // Create some basic waveforms
    let sine = Sample::sine("Sine", 440.0, 4096);
    let square = Sample::square("Square", 220.0, 4096);
    let saw = Sample::sawtooth("Saw", 220.0, 4096);
    let noise = Sample::noise("Noise", 2048);

    let s_idx = song.add_sample(sine);
    let sq_idx = song.add_sample(square);
    let sw_idx = song.add_sample(saw);
    let n_idx = song.add_sample(noise);

    // Create instruments pointing to samples
    let lead = song.add_instrument(s_idx, "Lead");
    let bass = song.add_instrument(sq_idx, "Bass");
    let pad = song.add_instrument(sw_idx, "Pad");
    let drums = song.add_instrument(n_idx, "Drums");

    // Build a simple melody
    let melody = [60, 62, 64, 65, 67, 69, 71, 72, 71, 69, 67, 65, 64, 62, 60, 0];
    let bassline = [36, 36, 36, 36, 48, 48, 48, 48, 43, 43, 43, 43, 41, 41, 41, 41];

    if let Some(pattern) = song.patterns.get_mut(0) {
        for (i, &note) in melody.iter().enumerate() {
            let row = i * 4;
            if row < 64 {
                // Lead melody
                if note > 0 {
                    pattern.channels[0].rows[row] = Some(PatternCell {
                        note: Note::On(note),
                        instrument: lead,
                        volume: 48,
                        effect: Effect::None,
                        effect_param: 0,
                    });
                }

                // Bassline
                pattern.channels[1].rows[row] = Some(PatternCell {
                    note: Note::On(bassline[i]),
                    instrument: bass,
                    volume: 40,
                    effect: Effect::None,
                    effect_param: 0,
                });

                // Drums on every other beat
                if i % 2 == 0 {
                    pattern.channels[3].rows[row] = Some(PatternCell {
                        note: Note::On(60),
                        instrument: drums,
                        volume: 32,
                        effect: Effect::None,
                        effect_param: 0,
                    });
                }
            }
        }
    }

    // Save the song
    song.save_to_file("example_song.gbasong")?;
    println!("Created example_song.gbasong");

    // Play it
    let engine = AudioEngine::spawn(song)?;
    engine.play();

    println!();
    println!("Playing... Press Enter to stop.");

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;

    engine.stop();
    println!("Done!");

    Ok(())
}
