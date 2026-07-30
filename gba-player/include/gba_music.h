#ifndef GBA_MUSIC_H
#define GBA_MUSIC_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define GBA_SAMPLE_RATE 18157
#define GBA_MUSIC_MAX_CHANNELS 8
#define GBA_MUSIC_MAX_INSTRUMENTS 64
#define GBA_MUSIC_ROWS_PER_PATTERN 64
#define GBA_MUSIC_MAX_ORDER 256

typedef struct {
    uint8_t note;
    uint8_t instrument;
    uint8_t volume;
    uint8_t effect;
    uint8_t effect_param;
} GBACell;

typedef struct {
    uint8_t sample_index;
    uint8_t base_note;
    uint8_t volume;
    uint8_t panning;
    uint8_t flags;
    int8_t fine_tune;
    uint8_t reserved;
} GBAInstrument;

typedef struct {
    uint32_t length;
    uint8_t flags;
    uint8_t reserved;
    uint32_t loop_start;
    uint32_t loop_end;
    uint16_t sample_rate;
    int8_t data[];
} GBASample;

typedef struct {
    char magic[4];
    uint16_t version;
    uint8_t num_channels;
    uint8_t rows_per_pattern;
    uint16_t num_patterns;
    uint16_t num_instruments;
    uint16_t num_samples;
    uint8_t song_order_length;
    uint8_t ticks_per_row;
    uint16_t bpm;
    uint32_t song_order_offset;
    uint32_t instrument_table_offset;
    uint32_t pattern_table_offset;
    uint32_t sample_table_offset;
    uint32_t sample_data_offset;
} GBASongHeader;

typedef struct {
    uint8_t active;
    uint8_t instrument;
    uint8_t note;
    uint8_t volume;
    uint8_t panning;
    uint32_t sample_pos_fixed;
    uint32_t sample_inc_fixed;
    uint32_t envelope_tick;
    uint8_t envelope_value;

    uint8_t arpeggio_phase;
    uint8_t arpeggio_notes[3];

    uint8_t tone_portamento_speed;
    uint8_t tone_portamento_target;
    uint8_t has_portamento;

    uint8_t vibrato_phase;
    uint8_t vibrato_depth;
    uint8_t vibrato_speed;

    uint8_t tremolo_phase;
    uint8_t tremolo_depth;
    uint8_t tremolo_speed;

    int8_t volume_slide;

    uint8_t note_delay_ticks;
    uint8_t note_delay_note;

    uint8_t retrigger_counter;
    uint8_t retrigger_interval;
} GBAChannel;

typedef void (*GBAMusicRenderCallback)(int8_t *left, int8_t *right);

void gba_music_init(const uint8_t *song_data);
void gba_music_play(void);
void gba_music_pause(void);
void gba_music_stop(void);
void gba_music_tick(void);
void gba_music_mix(int8_t *buffer, int num_frames);
uint8_t gba_music_is_playing(void);
uint8_t gba_music_get_current_row(void);
void gba_music_set_render_callback(GBAMusicRenderCallback cb);
void gba_music_skip_to_order(uint8_t order);

#ifdef __cplusplus
}
#endif

#endif
