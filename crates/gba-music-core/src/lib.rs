//! # GBA Music Core
//!
//! Data types, binary format, and serialization for GBA tracker music.
//!
//! A song consists of:
//! - A header with tempo, channel count, and timing
//! - A song order list (sequence of pattern indices)
//! - Pattern data (note cells arranged in rows per channel)
//! - Instruments (mapping sample indices to playback parameters)
//! - Samples (raw 8-bit signed PCM waveforms)
//!
//! ## Quick start
//!
//! ```no_run
//! use gba_music_core::{Song, Sample, Note, PatternCell, Effect};
//!
//! let mut song = Song::new(4);
//! song.add_sample(Sample::sine("sine", 440.0, 4096));
//! song.add_instrument(0, "Lead");
//!
//! song.patterns[0].channels[0].rows[0] = Some(PatternCell {
//!     note: Note::On(60), instrument: 0, volume: 48,
//!     effect: Effect::None, effect_param: 0,
//! });
//! song.save_to_file("song.gbasong").unwrap();
//! ```

use serde::{Deserialize, Serialize};

pub mod gba_export;

/// GBA native sample rate in Hz.
pub const SAMPLE_RATE: u32 = 18157;
pub const MAX_CHANNELS: usize = 8;
pub const MAX_PATTERNS: usize = 256;
pub const MAX_INSTRUMENTS: usize = 256;
pub const ROWS_PER_PATTERN: usize = 64;
pub const MAX_SONG_ORDER: usize = 256;

pub const MAGIC: &[u8; 4] = b"GBAS";
pub const VERSION: u16 = 1;

/// The complete song data structure.
///
/// Contains all patterns, instruments, samples, and playback parameters
/// for a GBA tracker module.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Song {
    pub header: SongHeader,
    pub song_order: Vec<u8>,
    pub instruments: Vec<Instrument>,
    pub patterns: Vec<Pattern>,
    pub samples: Vec<Sample>,
}

/// Playback timing and channel configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SongHeader {
    pub ticks_per_row: u8,
    pub bpm: u16,
    pub num_channels: u8,
    pub rows_per_pattern: u8,
}

/// An instrument binds a sample to playback parameters such as volume,
/// panning, base pitch, and optional volume/pitch envelopes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instrument {
    pub name: String,
    pub sample_index: u8,
    pub volume: u8,
    pub panning: Panning,
    pub base_note: u8,
    pub fine_tune: i8,
    pub envelope: Option<Envelope>,
    pub pitch_envelope: Option<PitchEnvelope>,
}

/// Stereo panning.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum Panning {
    Center = 0,
    Left = 1,
    Right = 2,
    Both = 3,
}

/// A volume envelope defined by a list of (tick, value) points.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Envelope {
    pub points: Vec<EnvelopePoint>,
    pub sustain_point: Option<u8>,
    pub loop_start: Option<u8>,
    pub loop_end: Option<u8>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct EnvelopePoint {
    pub tick: u16,
    pub value: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PitchEnvelope {
    pub points: Vec<PitchEnvelopePoint>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PitchEnvelopePoint {
    pub tick: u16,
    pub semitones: i8,
    pub fine: i8,
}

/// A pattern is a grid of cells: channels × rows.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pattern {
    pub channels: Vec<Channel>,
}

/// One channel's worth of note data within a pattern.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Channel {
    pub rows: Vec<Option<PatternCell>>,
}

/// A single note event at one position in the pattern grid.
///
/// Contains the note pitch, instrument index, volume level,
/// effect type, and effect parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatternCell {
    pub note: Note,
    pub instrument: u8,
    pub volume: u8,
    pub effect: Effect,
    pub effect_param: u8,
}

/// MIDI note (0-95) or a special event (off, cut).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Note {
    Off,
    Cut,
    On(u8),
}

impl Note {
    pub fn from_midi(midi: u8) -> Self {
        if midi > 95 {
            Note::Off
        } else {
            Note::On(midi)
        }
    }

    pub fn to_midi(&self) -> Option<u8> {
        match self {
            Note::On(n) => Some(*n),
            Note::Off | Note::Cut => None,
        }
    }

    pub fn name(&self) -> String {
        match self {
            Note::Off => "...".into(),
            Note::Cut => "===".into(),
            Note::On(n) => {
                let notes = ["C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-"];
                let octave = n / 12;
                let note_idx = (n % 12) as usize;
                format!("{}{}", notes[note_idx], octave)
            }
        }
    }
}

/// Tracker effect type (arpeggio, vibrato, portamento, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    None = 0,
    Arpeggio = 1,
    PortamentoUp = 2,
    PortamentoDown = 3,
    TonePortamento = 4,
    Vibrato = 5,
    Tremolo = 6,
    SetPanning = 7,
    SetSpeed = 8,
    PatternBreak = 9,
    JumpOrder = 10,
    SetVolume = 11,
    VolumeSlide = 12,
    NoteCut = 13,
    NoteDelay = 14,
    Retrigger = 15,
}

impl Effect {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Effect::None,
            1 => Effect::Arpeggio,
            2 => Effect::PortamentoUp,
            3 => Effect::PortamentoDown,
            4 => Effect::TonePortamento,
            5 => Effect::Vibrato,
            6 => Effect::Tremolo,
            7 => Effect::SetPanning,
            8 => Effect::SetSpeed,
            9 => Effect::PatternBreak,
            10 => Effect::JumpOrder,
            11 => Effect::SetVolume,
            12 => Effect::VolumeSlide,
            13 => Effect::NoteCut,
            14 => Effect::NoteDelay,
            15 => Effect::Retrigger,
            _ => Effect::None,
        }
    }
}

/// An 8-bit signed PCM audio sample. GBA DirectSound uses signed 8-bit.
///
/// Includes optional loop points for sustained instruments.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sample {
    pub data: Vec<i8>,
    pub sample_rate: u32,
    pub loop_start: Option<u32>,
    pub loop_end: Option<u32>,
    pub name: String,
    pub base_note: u8,
}

impl Sample {
    pub fn new_empty(name: &str) -> Self {
        Sample {
            data: vec![0i8; 32],
            sample_rate: SAMPLE_RATE,
            loop_start: None,
            loop_end: None,
            name: name.to_string(),
            base_note: 60,
        }
    }

    pub fn sine(name: &str, freq: f32, length: u32) -> Self {
        let samples = length as usize;
        let mut data = Vec::with_capacity(samples);
        for i in 0..samples {
            let t = i as f32 / SAMPLE_RATE as f32;
            let v = (t * freq * 2.0 * std::f32::consts::PI).sin();
            data.push((v * 127.0) as i8);
        }
        Sample {
            data,
            sample_rate: SAMPLE_RATE,
            loop_start: None,
            loop_end: None,
            name: name.to_string(),
            base_note: 60,
        }
    }

    pub fn square(name: &str, freq: f32, length: u32) -> Self {
        let samples = length as usize;
        let period = SAMPLE_RATE as f32 / freq;
        let mut data = Vec::with_capacity(samples);
        for i in 0..samples {
            let v = if (i as f32 % period) < period / 2.0 { 127 } else { -128 };
            data.push(v);
        }
        Sample {
            data,
            sample_rate: SAMPLE_RATE,
            loop_start: None,
            loop_end: None,
            name: name.to_string(),
            base_note: 60,
        }
    }

    pub fn sawtooth(name: &str, freq: f32, length: u32) -> Self {
        let samples = length as usize;
        let period = SAMPLE_RATE as f32 / freq;
        let mut data = Vec::with_capacity(samples);
        for i in 0..samples {
            let phase = (i as f32 % period) / period;
            let v = ((phase * 256.0) as i32 - 128).clamp(-128, 127) as i8;
            data.push(v);
        }
        Sample {
            data,
            sample_rate: SAMPLE_RATE,
            loop_start: None,
            loop_end: None,
            name: name.to_string(),
            base_note: 60,
        }
    }

    pub fn noise(name: &str, length: u32) -> Self {
        let mut state: u16 = 1;
        let mut data = Vec::with_capacity(length as usize);
        for _ in 0..length {
            let bit0 = (state & 1) as u16;
            let bit1 = ((state >> 1) & 1) as u16;
            let bit2 = ((state >> 2) & 1) as u16;
            let feedback = bit0 ^ bit1 ^ bit2;
            state = (state >> 1) | (feedback << 14);
            let v = if (state & 1) != 0 { 64i8 } else { -64i8 };
            data.push(v);
        }
        Sample {
            data,
            sample_rate: SAMPLE_RATE,
            loop_start: None,
            loop_end: None,
            name: name.to_string(),
            base_note: 60,
        }
    }
}

impl Song {
    pub fn new(num_channels: u8) -> Self {
        let pattern = Pattern {
            channels: (0..num_channels)
                .map(|_| Channel {
                    rows: vec![None; ROWS_PER_PATTERN],
                })
                .collect(),
        };
        Song {
            header: SongHeader {
                ticks_per_row: 6,
                bpm: 125,
                num_channels,
                rows_per_pattern: ROWS_PER_PATTERN as u8,
            },
            song_order: vec![0],
            instruments: vec![],
            patterns: vec![pattern],
            samples: vec![],
        }
    }

    pub fn add_pattern(&mut self) -> u8 {
        let idx = self.patterns.len() as u8;
        self.patterns.push(Pattern {
            channels: (0..self.header.num_channels)
                .map(|_| Channel {
                    rows: vec![None; self.header.rows_per_pattern as usize],
                })
                .collect(),
        });
        idx
    }

    pub fn add_instrument(&mut self, sample_index: u8, name: &str) -> u8 {
        let idx = self.instruments.len() as u8;
        self.instruments.push(Instrument {
            name: name.to_string(),
            sample_index,
            volume: 64,
            panning: Panning::Both,
            base_note: 60,
            fine_tune: 0,
            envelope: None,
            pitch_envelope: None,
        });
        idx
    }

    pub fn add_sample(&mut self, sample: Sample) -> u8 {
        let idx = self.samples.len() as u8;
        self.samples.push(sample);
        idx
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        bincode::serialize(self).unwrap_or_default()
    }

    pub fn from_bytes(data: &[u8]) -> Option<Self> {
        bincode::deserialize(data).ok()
    }

    pub fn save_to_file(&self, path: &str) -> std::io::Result<()> {
        std::fs::write(path, self.to_bytes())
    }

    pub fn load_from_file(path: &str) -> std::io::Result<Self> {
        let data = std::fs::read(path)?;
        Self::from_bytes(&data).ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid song file")
        })
    }
}

pub fn midi_note_to_freq(midi_note: u8, fine_tune: i8) -> f32 {
    let base = 440.0 * 2.0f32.powf((midi_note as f32 - 69.0) / 12.0);
    let fine = 2.0f32.powf(fine_tune as f32 / (12.0 * 128.0));
    base * fine
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_note_names() {
        assert_eq!(Note::On(0).name(), "C-0");
        assert_eq!(Note::On(12).name(), "C-1");
        assert_eq!(Note::On(1).name(), "C#0");
        assert_eq!(Note::Off.name(), "...");
    }

    #[test]
    fn test_note_to_freq() {
        let a4 = midi_note_to_freq(69, 0);
        assert!((a4 - 440.0).abs() < 0.5);
    }

    #[test]
    fn test_song_roundtrip() {
        let song = Song::new(4);
        let bytes = song.to_bytes();
        let song2 = Song::from_bytes(&bytes).unwrap();
        assert_eq!(song2.header.num_channels, 4);
    }

    #[test]
    fn test_sample_generation() {
        let sine = Sample::sine("test", 440.0, 256);
        assert_eq!(sine.data.len(), 256);
    }
}
