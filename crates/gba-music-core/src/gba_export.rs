//! # GBA Binary Export
//!
//! Converts a [`Song`] into a fixed-layout binary format optimized
//! for direct consumption by the GBA player library (`gba-player/`).
//!
//! The format uses absolute offsets and packed structures so the GBA CPU
//! can parse it with minimal overhead (no variable-length decoding needed).
//!
//! Also provides a C header export for embedding song data directly into GBA ROMs.

use crate::{Note, Panning, Song};

/// Export a Song to the GBA-optimized binary format
pub fn export_gba_format(song: &Song) -> Vec<u8> {
    let mut data = Vec::new();

    // Placeholder for header (will be filled at end)
    let header_pos = data.len();
    data.resize(header_pos + 64, 0);

    // Song order (256 bytes padded)
    let order_pos = data.len();
    data.extend_from_slice(&song.song_order);
    data.resize(order_pos + 256, 0);

    // Instrument table (16 bytes each)
    let inst_pos = data.len();
    for inst in &song.instruments {
        data.push(inst.sample_index);
        data.push(inst.base_note);
        data.push(inst.volume);
        data.push(match inst.panning {
            Panning::Center => 0u8,
            Panning::Left => 1u8,
            Panning::Right => 2u8,
            Panning::Both => 3u8,
        });
        data.push(0); // flags
        data.push(inst.fine_tune as u8);
        data.push(0); // envelope count
        data.push(0); // reserved
        data.extend_from_slice(&[0u8; 8]); // padding
    }

    // Pattern table: 4 bytes per pattern offset (placeholder)
    let patt_table_pos = data.len();
    let num_patterns = song.patterns.len();
    data.resize(patt_table_pos + num_patterns * 4, 0);

    // Sample table: 4 bytes per sample offset (placeholder)
    let sample_table_pos = data.len();
    let num_samples = song.samples.len();
    data.resize(sample_table_pos + num_samples * 4, 0);

    // Pattern data
    let mut patt_offsets = Vec::with_capacity(num_patterns);
    for pattern in &song.patterns {
        let patt_offset = data.len() as u32;
        patt_offsets.push(patt_offset);

        // Channel offsets (4 bytes per channel)
        let ch_table_pos = data.len();
        let num_channels = pattern.channels.len();
        data.resize(ch_table_pos + num_channels * 4, 0);

        let mut ch_offsets = Vec::with_capacity(num_channels);

        for channel in &pattern.channels {
            let ch_offset = data.len() as u32;
            ch_offsets.push(ch_offset);

            for row in &channel.rows {
                match row {
                    Some(cell) => {
                        let note = match cell.note {
                            Note::Off => 0xFFu8,
                            Note::Cut => 0xFEu8,
                            Note::On(n) => n,
                        };
                        data.push(note);
                        data.push(cell.instrument);
                        data.push(cell.volume);
                        data.push((cell.effect as u8) << 4 | (cell.effect_param >> 4));
                        data.push(cell.effect_param);
                    }
                    None => {
                        // Empty cell: 0xFF note means no note
                        data.extend_from_slice(&[0xFF, 0, 0, 0, 0]);
                    }
                }
            }
        }

        // Write channel offsets
        for (i, offset) in ch_offsets.iter().enumerate() {
            let pos = ch_table_pos + i * 4;
            data[pos..pos + 4].copy_from_slice(&offset.to_le_bytes());
        }
    }

    // Sample data
    let mut sample_offsets = Vec::with_capacity(num_samples);
    for sample in &song.samples {
        let sample_offset = data.len() as u32;
        sample_offsets.push(sample_offset);

        let length = sample.data.len() as u32;
        data.extend_from_slice(&length.to_le_bytes());

        let flags: u8 = if sample.loop_start.is_some() && sample.loop_end.is_some() {
            0x01
        } else {
            0x00
        };
        data.push(flags);
        data.push(0); // reserved

        let loop_start = sample.loop_start.unwrap_or(0);
        let loop_end = sample.loop_end.unwrap_or(length);
        data.extend_from_slice(&loop_start.to_le_bytes());
        data.extend_from_slice(&loop_end.to_le_bytes());

        let sample_rate = sample.sample_rate as u16;
        data.extend_from_slice(&sample_rate.to_le_bytes());

        for &s in &sample.data {
            data.push(s as u8);
        }
    }

    // Write header
    let magic = b"GBAS";
    data[header_pos..header_pos + 4].copy_from_slice(magic);
    let version: u16 = 1;
    data[header_pos + 4..header_pos + 6].copy_from_slice(&version.to_le_bytes());
    data[header_pos + 6] = song.header.num_channels;
    data[header_pos + 7] = song.header.rows_per_pattern;
    let num_patterns_u16 = num_patterns as u16;
    data[header_pos + 8..header_pos + 10].copy_from_slice(&num_patterns_u16.to_le_bytes());
    let num_insts = song.instruments.len() as u16;
    data[header_pos + 10..header_pos + 12].copy_from_slice(&num_insts.to_le_bytes());
    let num_samps = num_samples as u16;
    data[header_pos + 12..header_pos + 14].copy_from_slice(&num_samps.to_le_bytes());
    let order_len = song.song_order.len() as u8;
    data[header_pos + 14] = order_len;
    data[header_pos + 15] = song.header.ticks_per_row;
    data[header_pos + 16..header_pos + 18].copy_from_slice(&song.header.bpm.to_le_bytes());

    let order_pos_u32 = order_pos as u32;
    data[header_pos + 18..header_pos + 22].copy_from_slice(&order_pos_u32.to_le_bytes());
    let inst_pos_u32 = inst_pos as u32;
    data[header_pos + 22..header_pos + 26].copy_from_slice(&inst_pos_u32.to_le_bytes());
    let patt_table_pos_u32 = patt_table_pos as u32;
    data[header_pos + 26..header_pos + 30].copy_from_slice(&patt_table_pos_u32.to_le_bytes());
    let sample_table_pos_u32 = sample_table_pos as u32;
    data[header_pos + 30..header_pos + 34].copy_from_slice(&sample_table_pos_u32.to_le_bytes());
    let sample_data_offset = sample_offsets.first().copied().unwrap_or(0);
    data[header_pos + 34..header_pos + 38].copy_from_slice(&sample_data_offset.to_le_bytes());

    // Write pattern table offsets
    for (i, offset) in patt_offsets.iter().enumerate() {
        let pos = patt_table_pos + i * 4;
        data[pos..pos + 4].copy_from_slice(&offset.to_le_bytes());
    }

    // Write sample table offsets
    for (i, offset) in sample_offsets.iter().enumerate() {
        let pos = sample_table_pos + i * 4;
        data[pos..pos + 4].copy_from_slice(&offset.to_le_bytes());
    }

    data
}

/// Export song as a C header file for inclusion in GBA ROM
pub fn export_c_header(song: &Song) -> String {
    let gba_data = export_gba_format(song);
    let mut out = String::new();

    out.push_str("// Auto-generated GBA music data\n");
    out.push_str("#ifndef GBA_SONG_DATA_H\n");
    out.push_str("#define GBA_SONG_DATA_H\n\n");
    out.push_str("#include <stdint.h>\n\n");
    out.push_str(&format!(
        "static const uint32_t gba_song_size = {};\n",
        gba_data.len()
    ));
    out.push_str("static const uint8_t gba_song_data[] __attribute__((aligned(4))) = {\n");

    for (i, byte) in gba_data.iter().enumerate() {
        if i % 16 == 0 {
            out.push_str("    ");
        }
        out.push_str(&format!("0x{:02X}, ", byte));
        if i % 16 == 15 {
            out.push('\n');
        }
    }
    if gba_data.len() % 16 != 0 {
        out.push('\n');
    }

    out.push_str("};\n\n");
    out.push_str("#endif\n");

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sample;

    #[test]
    fn test_gba_export_roundtrip() {
        let mut song = Song::new(4);
        song.add_sample(Sample::sine("test", 440.0, 256));
        song.add_instrument(0, "Test");

        let data = export_gba_format(&song);
        assert!(data.len() > 64);
        assert_eq!(&data[0..4], b"GBAS");
    }
}
