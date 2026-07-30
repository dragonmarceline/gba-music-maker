#include "gba_music.h"
#include <string.h>

#define SAMPLE_FIXED_BITS 16
#define SAMPLE_FIXED_SCALE (1 << SAMPLE_FIXED_BITS)
#define NOTE_TO_FREQ(note, fine) (gb_midi_freq_table[(note) % 96] * gb_fine_tune_table[((fine) + 128) % 256])

static const uint8_t *gb_song_data = NULL;
static const GBASongHeader *gb_header = NULL;
static const uint8_t *gb_song_order = NULL;
static const GBAInstrument *gb_instruments = NULL;
static const uint32_t *gb_pattern_table = NULL;
static const uint32_t *gb_sample_table = NULL;
static const uint8_t *gb_sample_data_base = NULL;

static GBAChannel gb_channels[GBA_MUSIC_MAX_CHANNELS];
static uint8_t gb_state = 0;
static uint8_t gb_current_order = 0;
static uint8_t gb_current_row = 0;
static uint8_t gb_current_tick = 0;

static const uint16_t gb_midi_freq_table[96] = {
    0x0100, 0x0110, 0x0120, 0x0131, 0x0144, 0x0157, 0x016C, 0x0181,
    0x0198, 0x01B0, 0x01C9, 0x01E4, 0x0201, 0x021F, 0x0240, 0x0262,
    0x0287, 0x02AE, 0x02D7, 0x0303, 0x0331, 0x0363, 0x0398, 0x03D0,
    0x040C, 0x044C, 0x0490, 0x04D8, 0x0526, 0x0578, 0x05D0, 0x062E,
    0x0692, 0x06FC, 0x076E, 0x07E7, 0x0868, 0x08F2, 0x0985, 0x0A21,
    0x0AC7, 0x0B78, 0x0C35, 0x0CFD, 0x0DD2, 0x0EB4, 0x0FA4, 0x10A3,
    0x11B1, 0x12D0, 0x1400, 0x1543, 0x169A, 0x1805, 0x1986, 0x1B1E,
    0x1CCD, 0x1E95, 0x2078, 0x2276, 0x2491, 0x26CB, 0x2924, 0x2B9F,
    0x2E3C, 0x30FE, 0x33E5, 0x36F4, 0x3A2C, 0x3D8F, 0x411F, 0x44DE,
    0x48CE, 0x4CF1, 0x514A, 0x55DA, 0x5AA4, 0x5FAB, 0x64F1, 0x6A79,
    0x7046, 0x765B, 0x7CBB, 0x836A, 0x8A6B, 0x91C2, 0x9973, 0xA182,
    0xA9F3, 0xB2CB, 0xBC0F, 0xC5C3, 0xCFED, 0xDA92, 0xE5B7, 0xF162
};

static const uint16_t gb_fine_tune_table[256] = {
    0x0100, 0x0100, 0x0101, 0x0101, 0x0101, 0x0101, 0x0102, 0x0102,
    0x0102, 0x0103, 0x0103, 0x0103, 0x0103, 0x0104, 0x0104, 0x0104,
    0x0105, 0x0105, 0x0105, 0x0106, 0x0106, 0x0106, 0x0106, 0x0107,
    0x0107, 0x0107, 0x0108, 0x0108, 0x0108, 0x0109, 0x0109, 0x0109,
    0x010A, 0x010A, 0x010A, 0x010B, 0x010B, 0x010B, 0x010C, 0x010C,
    0x010C, 0x010D, 0x010D, 0x010D, 0x010E, 0x010E, 0x010E, 0x010F,
    0x010F, 0x010F, 0x0110, 0x0110, 0x0110, 0x0111, 0x0111, 0x0111,
    0x0112, 0x0112, 0x0113, 0x0113, 0x0113, 0x0114, 0x0114, 0x0114,
    0x0115, 0x0115, 0x0115, 0x0116, 0x0116, 0x0117, 0x0117, 0x0117,
    0x0118, 0x0118, 0x0118, 0x0119, 0x0119, 0x011A, 0x011A, 0x011A,
    0x011B, 0x011B, 0x011C, 0x011C, 0x011C, 0x011D, 0x011D, 0x011E,
    0x011E, 0x011E, 0x011F, 0x011F, 0x0120, 0x0120, 0x0120, 0x0121,
    0x0121, 0x0122, 0x0122, 0x0123, 0x0123, 0x0123, 0x0124, 0x0124,
    0x0125, 0x0125, 0x0126, 0x0126, 0x0126, 0x0127, 0x0127, 0x0128,
    0x0128, 0x0129, 0x0129, 0x012A, 0x012A, 0x012A, 0x012B, 0x012B,
    0x012C, 0x012C, 0x012D, 0x012D, 0x012E, 0x012E, 0x012F, 0x012F,
    0x0100, 0x0100, 0x0101, 0x0101, 0x0101, 0x0101, 0x0102, 0x0102,
    0x0102, 0x0103, 0x0103, 0x0103, 0x0103, 0x0104, 0x0104, 0x0104,
    0x0105, 0x0105, 0x0105, 0x0106, 0x0106, 0x0106, 0x0106, 0x0107,
    0x0107, 0x0107, 0x0108, 0x0108, 0x0108, 0x0109, 0x0109, 0x0109,
    0x010A, 0x010A, 0x010A, 0x010B, 0x010B, 0x010B, 0x010C, 0x010C,
    0x010C, 0x010D, 0x010D, 0x010D, 0x010E, 0x010E, 0x010E, 0x010F,
    0x010F, 0x010F, 0x0110, 0x0110, 0x0110, 0x0111, 0x0111, 0x0111,
    0x0112, 0x0112, 0x0113, 0x0113, 0x0113, 0x0114, 0x0114, 0x0114,
    0x0115, 0x0115, 0x0115, 0x0116, 0x0116, 0x0117, 0x0117, 0x0117,
    0x0118, 0x0118, 0x0118, 0x0119, 0x0119, 0x011A, 0x011A, 0x011A,
    0x011B, 0x011B, 0x011C, 0x011C, 0x011C, 0x011D, 0x011D, 0x011E,
    0x011E, 0x011E, 0x011F, 0x011F, 0x0120, 0x0120, 0x0120, 0x0121,
    0x0121, 0x0122, 0x0122, 0x0123, 0x0123, 0x0123, 0x0124, 0x0124,
    0x0125, 0x0125, 0x0126, 0x0126, 0x0126, 0x0127, 0x0127, 0x0128,
    0x0128, 0x0129, 0x0129, 0x012A, 0x012A, 0x012A, 0x012B, 0x012B,
    0x012C, 0x012C, 0x012D, 0x012D, 0x012E, 0x012E, 0x012F, 0x012F
};

static GBAMusicRenderCallback gb_render_cb = NULL;

static const uint8_t *get_pattern_cell_ptr(uint8_t pattern, uint8_t channel, uint8_t row) {
    const uint32_t *patt_offsets = gb_pattern_table;
    uint32_t patt_offset = patt_offsets[pattern];
    const uint32_t *ch_offsets = (const uint32_t *)(gb_song_data + patt_offset);
    uint32_t ch_offset = ch_offsets[channel];
    const GBACell *cells = (const GBACell *)(gb_song_data + ch_offset);
    return (const uint8_t *)&cells[row];
}

static uint8_t cell_has_note(const GBACell *cell) {
    return cell->note != 0xFF;
}

static const GBASample *get_instrument_sample(uint8_t inst_idx) {
    const GBAInstrument *inst = &gb_instruments[inst_idx];
    const uint32_t *sample_offsets = gb_sample_table;
    uint32_t offset = sample_offsets[inst->sample_index];
    return (const GBASample *)(gb_song_data + offset);
}

void gba_music_init(const uint8_t *song_data) {
    gb_song_data = song_data;
    gb_header = (const GBASongHeader *)song_data;

    gb_song_order = song_data + gb_header->song_order_offset;
    gb_instruments = (const GBAInstrument *)(song_data + gb_header->instrument_table_offset);
    gb_pattern_table = (const uint32_t *)(song_data + gb_header->pattern_table_offset);
    gb_sample_table = (const uint32_t *)(song_data + gb_header->sample_table_offset);
    gb_sample_data_base = song_data;

    gb_state = 0;
    gb_current_order = 0;
    gb_current_row = 0;
    gb_current_tick = 0;

    memset(gb_channels, 0, sizeof(gb_channels));
}

void gba_music_play(void) {
    gb_state = 1;
    gb_current_order = 0;
    gb_current_row = 0;
    gb_current_tick = 0;
    memset(gb_channels, 0, sizeof(gb_channels));
}

void gba_music_pause(void) {
    gb_state = (gb_state == 1) ? 2 : 1;
}

void gba_music_stop(void) {
    gb_state = 0;
}

uint8_t gba_music_is_playing(void) {
    return gb_state == 1;
}

uint8_t gba_music_get_current_row(void) {
    return gb_current_row;
}

void gba_music_skip_to_order(uint8_t order) {
    gb_current_order = order;
    gb_current_row = 0;
    gb_current_tick = 0;
}

void gba_music_set_render_callback(GBAMusicRenderCallback cb) {
    gb_render_cb = cb;
}

static void trigger_note(GBAChannel *ch, uint8_t note, uint8_t instrument) {
    ch->active = 1;
    ch->note = note;
    ch->instrument = instrument;
    ch->sampled_pos_fixed = 0;
    ch->envelope_tick = 0;

    if (instrument < gb_header->num_instruments) {
        const GBAInstrument *inst = &gb_instruments[instrument];
        ch->volume = inst->volume;
        ch->panning = inst->panning;
        ch->envelope_value = inst->volume;

        uint32_t freq = NOTE_TO_FREQ(note, inst->fine_tune);
        ch->sampled_inc_fixed = (freq * SAMPLE_FIXED_SCALE) / GBA_SAMPLE_RATE;
    }
}

void gba_music_tick(void) {
    if (gb_state != 1) return;

    uint8_t patt_idx = gb_song_order[gb_current_order];

    if (gb_current_tick == 0 && patt_idx < gb_header->num_patterns) {
        uint8_t num_ch = gb_header->num_channels;
        if (num_ch > GBA_MUSIC_MAX_CHANNELS) num_ch = GBA_MUSIC_MAX_CHANNELS;

        for (uint8_t ch = 0; ch < num_ch; ch++) {
            const GBACell *cell = (const GBACell *)get_pattern_cell_ptr(patt_idx, ch, gb_current_row);

            if (!cell_has_note(cell)) continue;

            uint8_t note = cell->note;
            uint8_t inst = cell->instrument;
            uint8_t vol = cell->volume;
            uint8_t effect = cell->effect >> 4;
            uint8_t effect_param = cell->effect_param;

            GBAChannel *ch_state = &gb_channels[ch];

            switch (effect) {
                case 0: break;
                case 1: /* Arpeggio */
                    break;
                case 2: /* Portamento up */
                    break;
                case 3: /* Portamento down */
                    break;
                case 4: /* Tone portamento */
                    ch_state->tone_portamento_speed = effect_param;
                    ch_state->tone_portamento_target = note;
                    ch_state->has_portamento = 1;
                    continue;
                case 5: /* Vibrato */
                    ch_state->vibrato_speed = (effect_param >> 4) & 0xF;
                    ch_state->vibrato_depth = effect_param & 0xF;
                    break;
                case 6: /* Tremolo */
                    ch_state->tremolo_speed = (effect_param >> 4) & 0xF;
                    ch_state->tremolo_depth = effect_param & 0xF;
                    break;
                case 7: /* Set panning */
                    ch_state->panning = effect_param & 0x03;
                    break;
                case 9: /* Pattern break */
                    gb_current_row = effect_param - 1;
                    break;
                case 10: /* Jump to order */
                    if (effect_param < gb_header->song_order_length) {
                        gb_current_order = effect_param;
                        gb_current_row = 0xFF;
                    }
                    break;
                case 11: /* Set volume */
                    ch_state->volume = effect_param > 64 ? 64 : effect_param;
                    break;
                case 14: /* Note delay */
                    ch_state->note_delay_ticks = effect_param;
                    ch_state->note_delay_note = note + 1;
                    continue;
                case 15: /* Retrigger */
                    ch_state->retrigger_interval = effect_param;
                    ch_state->retrigger_counter = 0;
                    break;
            }

            trigger_note(ch_state, note, inst);

            if (vol > 0 && vol <= 64) {
                ch_state->volume = vol;
            }
        }
    }

    for (uint8_t ch = 0; ch < gb_header->num_channels; ch++) {
        GBAChannel *ch_state = &gb_channels[ch];
        if (!ch_state->active) continue;

        if (ch_state->note_delay_ticks > 0) {
            ch_state->note_delay_ticks--;
            if (ch_state->note_delay_ticks == 0 && ch_state->note_delay_note > 0) {
                trigger_note(ch_state, ch_state->note_delay_note - 1, ch_state->instrument);
                ch_state->note_delay_note = 0;
            }
        }

        if (ch_state->volume_slide != 0) {
            int16_t new_vol = (int16_t)ch_state->volume + ch_state->volume_slide;
            if (new_vol < 0) new_vol = 0;
            if (new_vol > 64) new_vol = 64;
            ch_state->volume = (uint8_t)new_vol;
        }

        if (ch_state->has_portamento && ch_state->tone_portamento_speed > 0) {
            if (ch_state->note < ch_state->tone_portamento_target) {
                uint8_t new_note = ch_state->note + ch_state->tone_portamento_speed;
                if (new_note >= ch_state->tone_portamento_target || new_note < ch_state->note) {
                    ch_state->note = ch_state->tone_portamento_target;
                    ch_state->has_portamento = 0;
                } else {
                    ch_state->note = new_note;
                }
            } else if (ch_state->note > ch_state->tone_portamento_target) {
                uint8_t new_note = ch_state->note - ch_state->tone_portamento_speed;
                if (new_note <= ch_state->tone_portamento_target) {
                    ch_state->note = ch_state->tone_portamento_target;
                    ch_state->has_portamento = 0;
                } else {
                    ch_state->note = new_note;
                }
            } else {
                ch_state->has_portamento = 0;
            }
        }

        if (ch_state->retrigger_interval > 0) {
            ch_state->retrigger_counter++;
            if (ch_state->retrigger_counter >= ch_state->retrigger_interval) {
                ch_state->retrigger_counter = 0;
                ch_state->sample_pos_fixed = 0;
            }
        }
    }

    gb_current_tick++;
    if (gb_current_tick >= gb_header->ticks_per_row) {
        gb_current_tick = 0;
        gb_current_row++;
        if (gb_current_row >= gb_header->rows_per_pattern) {
            gb_current_row = 0;
            gb_current_order++;
            if (gb_current_order >= gb_header->song_order_length) {
                gb_state = 0;
            }
        }
    }
}

void gba_music_mix(int8_t *buffer, int num_frames) {
    memset(buffer, 0, num_frames * 2);

    for (int i = 0; i < num_frames; i++) {
        int16_t left_acc = 0;
        int16_t right_acc = 0;

        for (uint8_t ch = 0; ch < gb_header->num_channels; ch++) {
            GBAChannel *ch_state = &gb_channels[ch];
            if (!ch_state->active) continue;

            if (ch_state->instrument >= gb_header->num_instruments) continue;
            const GBAInstrument *inst = &gb_instruments[ch_state->instrument];
            if (inst->sample_index >= gb_header->num_samples) continue;

            const GBASample *sample = get_instrument_sample(ch_state->instrument);
            uint32_t pos_fp = ch_state->sample_pos_fixed;
            uint32_t int_pos = pos_fp >> SAMPLE_FIXED_BITS;
            uint32_t frac = pos_fp & (SAMPLE_FIXED_SCALE - 1);

            int16_t s0, s1;

            if (int_pos < sample->length) {
                s0 = sample->data[int_pos];
            } else {
                s0 = 0;
            }

            if (int_pos + 1 < sample->length) {
                s1 = sample->data[int_pos + 1];
            } else if (sample->flags & 0x01) {
                s1 = sample->data[sample->loop_start];
            } else {
                s1 = 0;
            }

            int16_t sample_out = s0 + (((s1 - s0) * (int32_t)frac) >> SAMPLE_FIXED_BITS);

            int16_t vol = (int16_t)ch_state->volume;
            int16_t env = (int16_t)ch_state->envelope_value;
            sample_out = (sample_out * vol * env) >> 12;

            if (ch_state->panning & 0x01) {
                left_acc += sample_out;
            }
            if (ch_state->panning & 0x02) {
                right_acc += sample_out;
            }
            if (ch_state->panning == 0) {
                left_acc += sample_out >> 1;
                right_acc += sample_out >> 1;
            }

            ch_state->sample_pos_fixed += ch_state->sample_inc_fixed;

            if (sample->flags & 0x01) {
                uint32_t loop_end_fp = sample->loop_end << SAMPLE_FIXED_BITS;
                if (ch_state->sample_pos_fixed >= loop_end_fp) {
                    ch_state->sample_pos_fixed = sample->loop_start << SAMPLE_FIXED_BITS;
                }
            } else if ((ch_state->sample_pos_fixed >> SAMPLE_FIXED_BITS) >= sample->length) {
                ch_state->active = 0;
            }
        }

        if (left_acc > 127) left_acc = 127;
        if (left_acc < -128) left_acc = -128;
        if (right_acc > 127) right_acc = 127;
        if (right_acc < -128) right_acc = -128;

        buffer[i * 2] = (int8_t)left_acc;
        buffer[i * 2 + 1] = (int8_t)right_acc;
    }

    if (gb_render_cb) {
        for (int i = 0; i < num_frames; i++) {
            gb_render_cb(&buffer[i * 2], &buffer[i * 2 + 1]);
        }
    }
}
