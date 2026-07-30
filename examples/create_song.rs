/// Example: Using gba-music-core types in your own Rust code
/// This demonstrates the library API without audio playback.

use gba_music_core::{
    Effect, Instrument, Note, Panning, PatternCell,
    Sample, Song,
};

fn main() {
    // Create a new 4-channel song
    let mut song = Song::new(4);

    // Add samples (waveforms)
    let sine_id = song.add_sample(Sample::sine("sine_wave", 440.0, 2048));
    let saw_id = song.add_sample(Sample::sawtooth("saw_wave", 220.0, 1024));
    let sq_id = song.add_sample(Sample::square("square_wave", 110.0, 2048));

    // Add instruments
    let lead_inst = song.add_instrument(sine_id, "Lead Synth");
    let bass_inst = song.add_instrument(saw_id, "Bass");
    let pad_inst = song.add_instrument(sq_id, "Pad");

    // Build a simple pattern
    if let Some(pattern) = song.patterns.get_mut(0) {
        // C major arpeggio on channel 0
        let notes = [Note::On(60), Note::On(64), Note::On(67), Note::On(72)];
        for (i, &note) in notes.iter().enumerate() {
            pattern.channels[0].rows[i * 16] = Some(PatternCell {
                note,
                instrument: lead_inst,
                volume: 48,
                effect: Effect::None,
                effect_param: 0,
            });
        }

        // Bass on channel 1
        pattern.channels[1].rows[0] = Some(PatternCell {
            note: Note::On(36),
            instrument: bass_inst,
            volume: 40,
            effect: Effect::None,
            effect_param: 0,
        });
        pattern.channels[1].rows[32] = Some(PatternCell {
            note: Note::On(36),
            instrument: bass_inst,
            volume: 40,
            effect: Effect::None,
            effect_param: 0,
        });

        // Pad chord on channel 2
        pattern.channels[2].rows[0] = Some(PatternCell {
            note: Note::On(48),
            instrument: pad_inst,
            volume: 32,
            effect: Effect::None,
            effect_param: 0,
        });
    }

    // Serialize to disk
    song.save_to_file("my_music.gbasong").expect("Failed to save");

    // Export for GBA hardware
    let gba_data = gba_music_core::gba_export::export_gba_format(&song);
    std::fs::write("my_music.gba", gba_data).expect("Failed to write GBA data");

    // Export as C header for ROM inclusion
    let c_header = gba_music_core::gba_export::export_c_header(&song);
    std::fs::write("my_music.h", c_header).expect("Failed to write C header");

    println!("Generated: my_music.gbasong, my_music.gba, my_music.h");
    println!("Use my_music.h in your GBA ROM with:");
    println!("  #include \"my_music.h\"");
    println!("  #include \"gba_music.h\"");
    println!("  gba_music_init(gba_song_data);");
    println!("  gba_music_play();");
}
