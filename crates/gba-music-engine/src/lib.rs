//! # GBA Music Engine
//!
//! Real-time audio playback with GBA-style sound emulation.
//!
//! The engine synthesizes 8-bit PCM audio at 18157 Hz (native GBA rate)
//! resampled to the system's output rate. All audio runs on a dedicated
//! thread so the UI remains responsive.
//!
//! ## Usage
//!
//! ```no_run
//! use gba_music_core::Song;
//! use gba_music_engine::AudioEngine;
//!
//! let song = Song::load_from_file("song.gbasong").unwrap();
//! let engine = AudioEngine::spawn(song).unwrap();
//! engine.play();
//!
//! // The audio callback runs on a background thread.
//! // Read current_row() and current_order() without locking:
//! loop {
//!     let row = engine.current_row();
//!     let order = engine.current_order();
//!     std::thread::sleep(std::time::Duration::from_millis(16));
//! }
//! ```

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use gba_music_core::{
    midi_note_to_freq, Effect, Envelope, Instrument, Note, Panning, PatternCell, Song,
    SAMPLE_RATE as GBA_SAMPLE_RATE,
};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const OUTPUT_SAMPLE_RATE: u32 = 44100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayState {
    Stopped,
    Playing,
    Paused,
}

#[derive(Debug, Clone)]
pub struct Player {
    pub song: Song,
    pub state: PlayState,
    pub current_order: usize,
    pub current_row: u8,
    pub current_tick: u8,
    pub channels: Vec<ChannelState>,
    current_row_atomic: Arc<AtomicU8>,
    current_order_atomic: Arc<AtomicU8>,
}

#[derive(Debug, Clone)]
pub struct ChannelState {
    active: bool,
    instrument: u8,
    note: u8,
    volume: u8,
    panning: Panning,
    sample_pos: f32,
    sample_inc: f32,
    envelope_tick: u16,
    envelope_value: u8,
    arpeggio_notes: [u8; 3],
    arpeggio_phase: u8,
    vibrato_phase: f32,
    vibrato_depth: f32,
    vibrato_speed: f32,
    tremolo_phase: f32,
    tremolo_depth: u8,
    tremolo_speed: f32,
    tone_portamento_target: Option<u8>,
    tone_portamento_speed: u8,
    volume_slide_amount: i8,
    note_delay_ticks: u8,
    note_delay_note: Option<Note>,
    note_delay_instrument: u8,
    retrigger_counter: u8,
    retrigger_interval: u8,
}

impl ChannelState {
    fn new() -> Self {
        ChannelState {
            active: false,
            instrument: 0,
            note: 0,
            volume: 64,
            panning: Panning::Both,
            sample_pos: 0.0,
            sample_inc: 0.0,
            envelope_tick: 0,
            envelope_value: 64,
            arpeggio_notes: [0; 3],
            arpeggio_phase: 0,
            vibrato_phase: 0.0,
            vibrato_depth: 0.0,
            vibrato_speed: 0.0,
            tremolo_phase: 0.0,
            tremolo_depth: 0,
            tremolo_speed: 0.0,
            tone_portamento_target: None,
            tone_portamento_speed: 0,
            volume_slide_amount: 0,
            note_delay_ticks: 0,
            note_delay_note: None,
            note_delay_instrument: 0,
            retrigger_counter: 0,
            retrigger_interval: 0,
        }
    }

    pub fn reset(&mut self) {
        self.active = false;
        self.sample_pos = 0.0;
        self.envelope_tick = 0;
        self.arpeggio_phase = 0;
        self.tone_portamento_target = None;
    }

    fn trigger_note(&mut self, note: Note, instrument_idx: u8, instruments: &[Instrument]) {
        if note == Note::Off {
            self.reset();
            return;
        }
        if note == Note::Cut {
            self.active = false;
            self.volume = 0;
            return;
        }
        if let Note::On(n) = note {
            self.active = true;
            self.note = n;
            self.instrument = instrument_idx;
            self.sample_pos = 0.0;
            self.envelope_tick = 0;
            self.arpeggio_notes = [n; 3];
            self.arpeggio_phase = 0;
            self.tone_portamento_target = None;

            if let Some(inst) = instruments.get(instrument_idx as usize) {
                self.volume = inst.volume;
                self.panning = inst.panning;
                self.envelope_value = inst.volume;
                let freq = midi_note_to_freq(self.note, inst.fine_tune);
                self.sample_inc = freq / GBA_SAMPLE_RATE as f32;
            }
        }
    }
}

impl Player {
    pub fn new(song: Song) -> Self {
        let num_channels = song.header.num_channels as usize;
        Player {
            song,
            state: PlayState::Stopped,
            current_order: 0,
            current_row: 0,
            current_tick: 0,
            channels: (0..num_channels).map(|_| ChannelState::new()).collect(),
            current_row_atomic: Arc::new(AtomicU8::new(0)),
            current_order_atomic: Arc::new(AtomicU8::new(0)),
        }
    }

    pub fn play(&mut self) {
        self.state = PlayState::Playing;
    }

    pub fn stop(&mut self) {
        self.state = PlayState::Stopped;
        self.current_order = 0;
        self.current_row = 0;
        self.current_tick = 0;
        for ch in &mut self.channels {
            ch.reset();
        }
    }

    pub fn pause(&mut self) {
        if self.state == PlayState::Playing {
            self.state = PlayState::Paused;
        }
    }

    pub fn tick(&mut self) {
        if self.state != PlayState::Playing {
            return;
        }

        let pattern_idx = self
            .song
            .song_order
            .get(self.current_order)
            .copied()
            .unwrap_or(0) as usize;

        if self.current_tick == 0 {
            let row = self.current_row as usize;

            let mut cells_to_process: Vec<(usize, PatternCell)> = Vec::new();
            if let Some(pattern) = self.song.patterns.get(pattern_idx) {
                for (ch_idx, ch_data) in pattern.channels.iter().enumerate() {
                    if ch_idx >= self.channels.len() {
                        break;
                    }
                    if let Some(cell) = ch_data.rows.get(row).and_then(|c| *c) {
                        cells_to_process.push((ch_idx, cell));
                    }
                }
            }

            for (ch_idx, cell) in cells_to_process {
                self.apply_cell(ch_idx, &cell);
            }
        }

        self.process_effects();

        self.current_tick += 1;
        if self.current_tick >= self.song.header.ticks_per_row {
            self.current_tick = 0;
            self.current_row += 1;
            if self.current_row >= self.song.header.rows_per_pattern {
                self.current_row = 0;
                self.current_order += 1;
                if self.current_order >= self.song.song_order.len() {
                    self.current_order = 0;
                }
            }
        }
        self.current_row_atomic.store(self.current_row, Ordering::Relaxed);
        self.current_order_atomic.store(self.current_order as u8, Ordering::Relaxed);
    }

    fn apply_cell(&mut self, ch_idx: usize, cell: &PatternCell) {
        let ch = &mut self.channels[ch_idx];

        match cell.effect {
            Effect::Arpeggio => {
                let x = (cell.effect_param >> 4) & 0x0F;
                let y = cell.effect_param & 0x0F;
                ch.arpeggio_notes = [cell.note.to_midi().unwrap_or(0), x, y];
            }
            Effect::PortamentoUp | Effect::PortamentoDown => {
                // Simple portamento placeholder
            }
            Effect::TonePortamento => {
                ch.tone_portamento_speed = cell.effect_param;
                if let Some(target) = cell.note.to_midi() {
                    ch.tone_portamento_target = Some(target);
                }
                return;
            }
            Effect::Vibrato => {
                ch.vibrato_speed = ((cell.effect_param >> 4) & 0x0F) as f32 * 0.5;
                ch.vibrato_depth = (cell.effect_param & 0x0F) as f32 * 0.25;
            }
            Effect::Tremolo => {
                ch.tremolo_speed = ((cell.effect_param >> 4) & 0x0F) as f32 * 0.5;
                ch.tremolo_depth = cell.effect_param & 0x0F;
            }
            Effect::SetPanning => {
                ch.panning = match cell.effect_param & 0x03 {
                    0 => Panning::Left,
                    1 => Panning::Right,
                    _ => Panning::Both,
                };
            }
            Effect::PatternBreak => {
                self.current_row = cell.effect_param;
                self.current_order += 1;
                if self.current_order >= self.song.song_order.len() {
                    self.current_order = 0;
                }
            }
            Effect::JumpOrder => {
                self.current_order = (cell.effect_param as usize)
                    .min(self.song.song_order.len().saturating_sub(1));
                self.current_row = 0;
            }
            Effect::SetVolume => {
                ch.volume = cell.effect_param.min(64);
            }
            Effect::VolumeSlide => {
                let amount = cell.effect_param as i8;
                ch.volume_slide_amount = if amount >= 0x10 {
                    (amount >> 4) as i8
                } else {
                    -(amount as i8)
                };
            }
            Effect::NoteDelay => {
                ch.note_delay_ticks = cell.effect_param;
                ch.note_delay_note = Some(cell.note);
                ch.note_delay_instrument = cell.instrument;
                return;
            }
            Effect::Retrigger => {
                ch.retrigger_interval = cell.effect_param;
                ch.retrigger_counter = 0;
            }
            _ => {}
        }

        match cell.note {
            Note::Off | Note::Cut => {
                ch.trigger_note(cell.note, cell.instrument, &self.song.instruments);
            }
            Note::On(_) => {
                if cell.effect != Effect::TonePortamento || !ch.active {
                    ch.trigger_note(cell.note, cell.instrument, &self.song.instruments);
                } else {
                    ch.tone_portamento_target = cell.note.to_midi();
                    if cell.instrument > 0 {
                        ch.instrument = cell.instrument;
                    }
                }
            }
        }

        if cell.volume > 0 && cell.volume <= 64 {
            ch.volume = cell.volume;
        }
    }

    fn process_effects(&mut self) {
        let instruments = &self.song.instruments;

        for ch in &mut self.channels {
            if !ch.active {
                continue;
            }

            if ch.note_delay_ticks > 0 {
                ch.note_delay_ticks -= 1;
                if ch.note_delay_ticks == 0 {
                    if let Some(note) = ch.note_delay_note {
                        let inst = ch.note_delay_instrument;
                        ch.trigger_note(note, inst, instruments);
                    }
                    ch.note_delay_note = None;
                }
            }

            if let Some(inst) = instruments.get(ch.instrument as usize) {
                if let Some(ref env) = inst.envelope {
                    ch.envelope_tick += 1;
                    ch.envelope_value = evaluate_envelope(env, ch.envelope_tick);
                }
            }

            if ch.volume_slide_amount != 0 {
                let new_vol = ch.volume as i16 + ch.volume_slide_amount as i16;
                ch.volume = new_vol.clamp(0, 64) as u8;
            }

            if let Some(target) = ch.tone_portamento_target {
                if ch.note != target {
                    if ch.note < target {
                        ch.note = ch.note.saturating_add(ch.tone_portamento_speed);
                        if ch.note >= target {
                            ch.note = target;
                            ch.tone_portamento_target = None;
                        }
                    } else {
                        ch.note = ch.note.saturating_sub(ch.tone_portamento_speed);
                        if ch.note <= target {
                            ch.note = target;
                            ch.tone_portamento_target = None;
                        }
                    }
                    if let Some(inst) = instruments.get(ch.instrument as usize) {
                        let freq = midi_note_to_freq(ch.note, inst.fine_tune);
                        ch.sample_inc = freq / GBA_SAMPLE_RATE as f32;
                    }
                } else {
                    ch.tone_portamento_target = None;
                }
            }

            if ch.vibrato_depth > 0.0 {
                ch.vibrato_phase += ch.vibrato_speed;
            }

            if ch.tremolo_depth > 0 {
                ch.tremolo_phase += ch.tremolo_speed;
                let tremolo = (ch.tremolo_phase.sin() * ch.tremolo_depth as f32 * 0.5) as i16;
                let base_vol = ch.volume as i16;
                ch.volume = (base_vol + tremolo).clamp(0, 64) as u8;
            }

            if ch.retrigger_interval > 0 {
                ch.retrigger_counter += 1;
                if ch.retrigger_counter >= ch.retrigger_interval {
                    ch.retrigger_counter = 0;
                    ch.sample_pos = 0.0;
                }
            }
        }
    }

    pub fn render_audio(&mut self, buffer: &mut [f32], num_channels: usize) {
        let nc = num_channels.max(1);
        let samples_per_tick =
            (OUTPUT_SAMPLE_RATE as f32 * 2.5 / self.song.header.bpm as f32) as usize;
        let ticks_per_buffer = buffer.len() / (nc * samples_per_tick).max(1);

        for _ in 0..ticks_per_buffer.max(1) {
            self.tick();
        }

        let song = &self.song;
        for frame in buffer.chunks_mut(num_channels) {
            let mut left = 0.0f32;
            let mut right = 0.0f32;

            for ch in &mut self.channels {
                if !ch.active {
                    continue;
                }

                let inst_idx = ch.instrument as usize;
                let sample_val = match song.instruments.get(inst_idx) {
                    Some(inst) => {
                        let sample = match song.samples.get(inst.sample_index as usize) {
                            Some(s) => s,
                            None => {
                                ch.active = false;
                                continue;
                            }
                        };

                        let pos = ch.sample_pos;
                        let len = sample.data.len() as f32;
                        let int_pos = pos as usize;
                        let frac = pos - int_pos as f32;

                        let s0 = sample.data.get(int_pos).map(|&s| s as f32 / 128.0).unwrap_or(0.0);
                        let s1 = sample.data.get(int_pos + 1).map(|&s| s as f32 / 128.0).unwrap_or(s0);

                        ch.sample_pos += ch.sample_inc;

                        if let Some(loop_end) = sample.loop_end {
                            if ch.sample_pos >= loop_end as f32 {
                                ch.sample_pos = sample.loop_start.unwrap_or(0) as f32;
                            }
                        } else if ch.sample_pos >= len {
                            ch.active = false;
                        }

                        s0 + (s1 - s0) * frac
                    }
                    None => continue,
                };

                let vol = (ch.volume as f32 / 64.0) * (ch.envelope_value as f32 / 64.0);
                let s = sample_val * vol * 0.25;

                match ch.panning {
                    Panning::Left => left += s,
                    Panning::Right => right += s,
                    Panning::Both | Panning::Center => {
                        left += s * 0.7;
                        right += s * 0.7;
                    }
                }
            }

            frame[0] = left.tanh();
            if num_channels >= 2 {
                frame[1] = right.tanh();
            }
        }
    }
}

fn evaluate_envelope(env: &Envelope, tick: u16) -> u8 {
    if env.points.is_empty() {
        return 64;
    }

    for w in env.points.windows(2) {
        let p0 = &w[0];
        let p1 = &w[1];
        if tick >= p0.tick && tick <= p1.tick {
            let t = if p1.tick > p0.tick {
                (tick - p0.tick) as f32 / (p1.tick - p0.tick) as f32
            } else {
                1.0
            };
            return (p0.value as f32 + (p1.value as f32 - p0.value as f32) * t) as u8;
        }
    }

    env.points.last().map(|p| p.value).unwrap_or(64)
}

pub struct AudioEngine {
    player: Arc<Mutex<Player>>,
    current_row: Arc<AtomicU8>,
    current_order: Arc<AtomicU8>,
    shutdown: Arc<AtomicBool>,
    _handle: Option<std::thread::JoinHandle<()>>,
}

impl AudioEngine {
    pub fn spawn(song: Song) -> Result<Self, Box<dyn std::error::Error>> {
        let player = Arc::new(Mutex::new(Player::new(song)));
        let current_row = player.lock().unwrap().current_row_atomic.clone();
        let current_order = player.lock().unwrap().current_order_atomic.clone();
        let player_clone = player.clone();
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_clone = shutdown.clone();

        let handle = std::thread::spawn(move || {
            let host = cpal::default_host();
            let device = match host.default_output_device() {
                Some(d) => d,
                None => { eprintln!("no audio device"); return; }
            };
            let config = match device.default_output_config() {
                Ok(c) => c,
                Err(e) => { eprintln!("audio config error: {}", e); return; }
            };
            let nc = (config.channels() as usize).max(1).min(2);

            let player2 = player_clone.clone();
            let stream = match config.sample_format() {
                cpal::SampleFormat::F32 => {
                    device.build_output_stream(
                        &config.config(),
                        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                            if let Ok(mut p) = player2.lock() {
                                p.render_audio(data, nc);
                            }
                        },
                        |err| eprintln!("audio: {}", err),
                        None,
                    )
                }
                _ => return,
            };

            let stream = match stream {
                Ok(s) => s,
                Err(e) => { eprintln!("stream error: {}", e); return; }
            };

            if let Err(e) = stream.play() {
                eprintln!("play error: {}", e);
                return;
            }

            // Keep alive until shutdown
            while !shutdown_clone.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        });

        Ok(AudioEngine {
            player,
            current_row,
            current_order,
            shutdown,
            _handle: Some(handle),
        })
    }

    pub fn player(&self) -> Arc<Mutex<Player>> {
        self.player.clone()
    }

    pub fn current_row(&self) -> u8 {
        self.current_row.load(Ordering::Relaxed)
    }

    pub fn current_order(&self) -> u8 {
        self.current_order.load(Ordering::Relaxed)
    }

    pub fn play(&self) {
        if let Ok(mut player) = self.player.lock() {
            if player.state != PlayState::Playing {
                player.current_order = 0;
                player.current_row = 0;
                player.current_tick = 0;
                for ch in &mut player.channels {
                    ch.reset();
                }
                player.state = PlayState::Playing;
            }
        }
    }

    pub fn pause(&self) {
        if let Ok(mut player) = self.player.lock() {
            player.pause();
        }
    }

    pub fn stop(&self) {
        if let Ok(mut player) = self.player.lock() {
            player.stop();
        }
    }

    pub fn set_cell(
        &self,
        pattern: usize,
        channel: usize,
        row: usize,
        cell: Option<PatternCell>,
    ) {
        if let Ok(mut player) = self.player.lock() {
            if let Some(pat) = player.song.patterns.get_mut(pattern) {
                if let Some(ch) = pat.channels.get_mut(channel) {
                    if row < ch.rows.len() {
                        ch.rows[row] = cell;
                    }
                }
            }
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
    }
}
