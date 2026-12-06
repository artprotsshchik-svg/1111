//! Процедурное аудио на Bevy Audio (`src/game/audio.ts` L1–320).
//! Все звуковые эффекты синтезируются в память в формате PCM-16 mono 44.1 кГц WAV при старте,
//! а разброс высоты тона (`gather`, `convert_tick`) задаётся через `PlaybackSettings::speed`.

use std::f64::consts::TAU;
use std::sync::Arc;

use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings};
use bevy::prelude::*;
use roymed_core::engine::{SimAbilitySound, SimSound};

pub const AUDIO_SAMPLE_RATE: u32 = 44_100;
const MASTER_SYNTH_GAIN: f64 = 3.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscShape {
    Sine,
    Triangle,
    Sawtooth,
    Square,
}

#[derive(Debug, Clone, Copy)]
pub struct SynthNoteSpec {
    pub shape: OscShape,
    pub start_sec: f64,
    pub stop_sec: f64,
    pub freq_start: f64,
    pub freq_end: f64,
    pub freq_ramp_sec: f64,
    pub gain_start: f64,
    pub gain_end: f64,
    pub gain_ramp_sec: f64,
}

impl SynthNoteSpec {
    fn osc_sample(shape: OscShape, phase: f64) -> f64 {
        let cycle = (phase / TAU).rem_euclid(1.0);
        match shape {
            OscShape::Sine => phase.sin(),
            OscShape::Triangle => {
                let shifted = (cycle + 0.25).rem_euclid(1.0);
                1.0 - 4.0 * (shifted - 0.5).abs()
            }
            OscShape::Sawtooth => 2.0 * cycle - 1.0,
            OscShape::Square => {
                if cycle < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
        }
    }
}

/// Синтезирует набор WebAudio-осцилляторов с экспоненциальными рампами в моно PCM-16 WAV буфер.
pub fn synth_notes_wav(notes: &[SynthNoteSpec], sample_rate: u32) -> Vec<u8> {
    let max_stop = notes
        .iter()
        .map(|n| n.stop_sec)
        .fold(0.0_f64, f64::max)
        .max(0.01);
    let total_samples = ((max_stop * sample_rate as f64).ceil() as usize).max(1);
    let mut mix = vec![0.0_f64; total_samples];
    let dt = 1.0 / sample_rate as f64;

    for note in notes {
        let start_idx = ((note.start_sec.max(0.0) * sample_rate as f64).floor() as usize)
            .min(total_samples);
        let stop_idx =
            ((note.stop_sec.max(note.start_sec) * sample_rate as f64).ceil() as usize)
                .min(total_samples);
        if stop_idx <= start_idx {
            continue;
        }

        let mut phase = 0.0_f64;
        for (offset, slot) in mix[start_idx..stop_idx].iter_mut().enumerate() {
            let local_t = offset as f64 * dt;

            let freq = if (note.freq_end - note.freq_start).abs() < f64::EPSILON
                || note.freq_ramp_sec <= 0.0
                || note.freq_start <= 0.0
                || note.freq_end <= 0.0
            {
                note.freq_start
            } else {
                let frac = (local_t / note.freq_ramp_sec).clamp(0.0, 1.0);
                note.freq_start * (note.freq_end / note.freq_start).powf(frac)
            };

            let gain = if note.gain_ramp_sec <= 0.0
                || note.gain_start <= 0.0
                || note.gain_end <= 0.0
            {
                note.gain_start
            } else {
                let frac = (local_t / note.gain_ramp_sec).clamp(0.0, 1.0);
                note.gain_start * (note.gain_end / note.gain_start).powf(frac)
            };

            let wave = SynthNoteSpec::osc_sample(note.shape, phase);
            *slot += wave * gain * MASTER_SYNTH_GAIN;
            phase = (phase + TAU * freq * dt).rem_euclid(TAU);
        }
    }

    let pcm: Vec<i16> = mix
        .into_iter()
        .map(|s| (s.clamp(-1.0, 1.0) * i16::MAX as f64).round() as i16)
        .collect();
    encode_wav_mono_i16(&pcm, sample_rate)
}

/// Кодирует моно PCM-16 сэмплы в валидный RIFF/WAVE буфер.
pub fn encode_wav_mono_i16(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36_u32.saturating_add(data_bytes);
    let byte_rate = sample_rate * 2;

    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16_u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1_u16.to_le_bytes()); // PCM format = 1
    out.extend_from_slice(&1_u16.to_le_bytes()); // channels = 1
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes()); // block align
    out.extend_from_slice(&16_u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

fn seq_notes(
    shape: OscShape,
    freqs: &[f64],
    stagger_sec: f64,
    gain_start: f64,
    ramp_sec: f64,
    stop_sec: f64,
) -> Vec<SynthNoteSpec> {
    freqs
        .iter()
        .enumerate()
        .map(|(i, &freq)| SynthNoteSpec {
            shape,
            start_sec: i as f64 * stagger_sec,
            stop_sec: i as f64 * stagger_sec + stop_sec,
            freq_start: freq,
            freq_end: freq,
            freq_ramp_sec: 0.0,
            gain_start,
            gain_end: 0.001,
            gain_ramp_sec: ramp_sec,
        })
        .collect()
}

pub fn build_gather_wav() -> Vec<u8> {
    synth_notes_wav(
        &[SynthNoteSpec {
            shape: OscShape::Sine,
            start_sec: 0.0,
            stop_sec: 0.085,
            freq_start: 520.0,
            freq_end: 760.0,
            freq_ramp_sec: 0.06,
            gain_start: 0.04,
            gain_end: 0.001,
            gain_ramp_sec: 0.08,
        }],
        AUDIO_SAMPLE_RATE,
    )
}

pub fn build_swing_wav() -> Vec<u8> {
    synth_notes_wav(
        &[SynthNoteSpec {
            shape: OscShape::Triangle,
            start_sec: 0.0,
            stop_sec: 0.11,
            freq_start: 300.0,
            freq_end: 145.0,
            freq_ramp_sec: 0.095,
            gain_start: 0.05,
            gain_end: 0.001,
            gain_ramp_sec: 0.1,
        }],
        AUDIO_SAMPLE_RATE,
    )
}

pub fn build_token_pickup_wav() -> Vec<u8> {
    synth_notes_wav(
        &seq_notes(OscShape::Sine, &[660.0, 988.0], 0.045, 0.045, 0.12, 0.13),
        AUDIO_SAMPLE_RATE,
    )
}

pub fn build_sell_honey_wav() -> Vec<u8> {
    synth_notes_wav(
        &seq_notes(
            OscShape::Triangle,
            &[523.25, 659.25, 783.99, 1046.5],
            0.05,
            0.05,
            0.22,
            0.24,
        ),
        AUDIO_SAMPLE_RATE,
    )
}

pub fn build_gate_open_wav() -> Vec<u8> {
    synth_notes_wav(
        &seq_notes(
            OscShape::Triangle,
            &[440.0, 554.37, 659.25, 880.0],
            0.065,
            0.055,
            0.28,
            0.30,
        ),
        AUDIO_SAMPLE_RATE,
    )
}

pub fn build_ability_bomb_wav() -> Vec<u8> {
    let notes = [180.0_f64, 95.0]
        .iter()
        .enumerate()
        .map(|(i, &freq)| SynthNoteSpec {
            shape: OscShape::Sawtooth,
            start_sec: i as f64 * 0.045,
            stop_sec: i as f64 * 0.045 + 0.22,
            freq_start: freq,
            freq_end: 55.0,
            freq_ramp_sec: 0.22,
            gain_start: 0.058,
            gain_end: 0.001,
            gain_ramp_sec: 0.20,
        })
        .collect::<Vec<_>>();
    synth_notes_wav(&notes, AUDIO_SAMPLE_RATE)
}

pub fn build_ability_bolt_wav() -> Vec<u8> {
    synth_notes_wav(
        &seq_notes(
            OscShape::Triangle,
            &[660.0, 990.0, 1320.0],
            0.045,
            0.048,
            0.20,
            0.22,
        ),
        AUDIO_SAMPLE_RATE,
    )
}

pub fn build_ability_buff_wav() -> Vec<u8> {
    synth_notes_wav(
        &seq_notes(
            OscShape::Triangle,
            &[440.0, 554.0, 659.0, 880.0],
            0.045,
            0.048,
            0.20,
            0.22,
        ),
        AUDIO_SAMPLE_RATE,
    )
}

pub fn build_convert_tick_wav() -> Vec<u8> {
    synth_notes_wav(
        &[SynthNoteSpec {
            shape: OscShape::Sine,
            start_sec: 0.0,
            stop_sec: 0.09,
            freq_start: 800.0,
            freq_end: 1000.0,
            freq_ramp_sec: 0.07,
            gain_start: 0.036,
            gain_end: 0.001,
            gain_ramp_sec: 0.08,
        }],
        AUDIO_SAMPLE_RATE,
    )
}

pub fn build_success_wav() -> Vec<u8> {
    synth_notes_wav(
        &seq_notes(
            OscShape::Triangle,
            &[523.25, 659.25, 783.99, 1046.5],
            0.06,
            0.052,
            0.28,
            0.30,
        ),
        AUDIO_SAMPLE_RATE,
    )
}

pub fn build_hit_wav() -> Vec<u8> {
    synth_notes_wav(
        &[SynthNoteSpec {
            shape: OscShape::Triangle,
            start_sec: 0.0,
            stop_sec: 0.095,
            freq_start: 190.0,
            freq_end: 75.0,
            freq_ramp_sec: 0.08,
            gain_start: 0.048,
            gain_end: 0.001,
            gain_ramp_sec: 0.09,
        }],
        AUDIO_SAMPLE_RATE,
    )
}

pub fn build_hurt_wav() -> Vec<u8> {
    synth_notes_wav(
        &[SynthNoteSpec {
            shape: OscShape::Sawtooth,
            start_sec: 0.0,
            stop_sec: 0.18,
            freq_start: 160.0,
            freq_end: 65.0,
            freq_ramp_sec: 0.16,
            gain_start: 0.058,
            gain_end: 0.001,
            gain_ramp_sec: 0.17,
        }],
        AUDIO_SAMPLE_RATE,
    )
}

pub fn build_sprinkler_place_wav() -> Vec<u8> {
    synth_notes_wav(
        &seq_notes(OscShape::Sine, &[587.33, 880.0], 0.04, 0.045, 0.14, 0.15),
        AUDIO_SAMPLE_RATE,
    )
}

pub fn build_quest_complete_wav() -> Vec<u8> {
    synth_notes_wav(
        &seq_notes(
            OscShape::Triangle,
            &[523.25, 659.25, 783.99, 1046.5, 1318.5],
            0.055,
            0.055,
            0.34,
            0.36,
        ),
        AUDIO_SAMPLE_RATE,
    )
}

pub fn build_meteor_impact_wav() -> Vec<u8> {
    synth_notes_wav(
        &[SynthNoteSpec {
            shape: OscShape::Sine,
            start_sec: 0.0,
            stop_sec: 0.19,
            freq_start: 340.0,
            freq_end: 110.0,
            freq_ramp_sec: 0.16,
            gain_start: 0.045,
            gain_end: 0.001,
            gain_ramp_sec: 0.18,
        }],
        AUDIO_SAMPLE_RATE,
    )
}

pub fn build_memory_flip_wav(matched: bool) -> Vec<u8> {
    let notes: &[f64] = if matched {
        &[523.25, 659.25, 783.99]
    } else {
        &[440.0]
    };
    synth_notes_wav(
        &seq_notes(OscShape::Triangle, notes, 0.045, 0.048, 0.14, 0.15),
        AUDIO_SAMPLE_RATE,
    )
}

pub fn build_ant_wave_wav() -> Vec<u8> {
    synth_notes_wav(
        &seq_notes(
            OscShape::Square,
            &[330.0, 440.0, 554.37],
            0.05,
            0.032,
            0.14,
            0.15,
        ),
        AUDIO_SAMPLE_RATE,
    )
}

/// Состояние звукового движка (1:1 `SoundEngine.muted` + детерминированный jitter для `gather`/`convert_tick`).
#[derive(Resource, Debug, Clone)]
pub struct SoundEngineState {
    muted: bool,
    rng_state: u32,
}

impl Default for SoundEngineState {
    fn default() -> Self {
        Self {
            muted: false,
            rng_state: 0x1357_2468,
        }
    }
}

impl SoundEngineState {
    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    pub fn toggle_muted(&mut self) -> bool {
        self.muted = !self.muted;
        self.muted
    }

    pub fn next_unit_f32(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = if x == 0 { 0x9E37_79B9 } else { x };
        (self.rng_state as f64 / u32::MAX as f64) as f32
    }
}

/// Предварительно синтезированный банк WAV-буферов в `Assets<AudioSource>`.
#[derive(Resource, Debug, Clone)]
pub struct SoundBank {
    pub gather: Handle<AudioSource>,
    pub swing: Handle<AudioSource>,
    pub token_pickup: Handle<AudioSource>,
    pub sell_honey: Handle<AudioSource>,
    pub gate_open: Handle<AudioSource>,
    pub ability_bomb: Handle<AudioSource>,
    pub ability_bolt: Handle<AudioSource>,
    pub ability_buff: Handle<AudioSource>,
    pub convert_tick: Handle<AudioSource>,
    pub success: Handle<AudioSource>,
    pub hit: Handle<AudioSource>,
    pub hurt: Handle<AudioSource>,
    pub sprinkler_place: Handle<AudioSource>,
    pub quest_complete: Handle<AudioSource>,
    pub meteor_impact: Handle<AudioSource>,
    pub memory_flip_match: Handle<AudioSource>,
    pub memory_flip_miss: Handle<AudioSource>,
    pub ant_wave: Handle<AudioSource>,
}

fn add_wav_asset(assets: &mut Assets<AudioSource>, bytes: Vec<u8>) -> Handle<AudioSource> {
    assets.add(AudioSource {
        bytes: Arc::from(bytes.into_boxed_slice()),
    })
}

impl SoundBank {
    pub fn build(assets: &mut Assets<AudioSource>) -> Self {
        Self {
            gather: add_wav_asset(assets, build_gather_wav()),
            swing: add_wav_asset(assets, build_swing_wav()),
            token_pickup: add_wav_asset(assets, build_token_pickup_wav()),
            sell_honey: add_wav_asset(assets, build_sell_honey_wav()),
            gate_open: add_wav_asset(assets, build_gate_open_wav()),
            ability_bomb: add_wav_asset(assets, build_ability_bomb_wav()),
            ability_bolt: add_wav_asset(assets, build_ability_bolt_wav()),
            ability_buff: add_wav_asset(assets, build_ability_buff_wav()),
            convert_tick: add_wav_asset(assets, build_convert_tick_wav()),
            success: add_wav_asset(assets, build_success_wav()),
            hit: add_wav_asset(assets, build_hit_wav()),
            hurt: add_wav_asset(assets, build_hurt_wav()),
            sprinkler_place: add_wav_asset(assets, build_sprinkler_place_wav()),
            quest_complete: add_wav_asset(assets, build_quest_complete_wav()),
            meteor_impact: add_wav_asset(assets, build_meteor_impact_wav()),
            memory_flip_match: add_wav_asset(assets, build_memory_flip_wav(true)),
            memory_flip_miss: add_wav_asset(assets, build_memory_flip_wav(false)),
            ant_wave: add_wav_asset(assets, build_ant_wave_wav()),
        }
    }

    pub fn resolve_sim_sound(
        &self,
        sound: SimSound,
        state: &mut SoundEngineState,
    ) -> (Handle<AudioSource>, f32) {
        match sound {
            SimSound::Gather(pitch_scale) => {
                let jitter = 0.92 + state.next_unit_f32() * 0.16;
                let speed = (pitch_scale as f32 * jitter).clamp(0.4, 2.5);
                (self.gather.clone(), speed)
            }
            SimSound::Swing => (self.swing.clone(), 1.0),
            SimSound::TokenPickup => (self.token_pickup.clone(), 1.0),
            SimSound::SellHoney => (self.sell_honey.clone(), 1.0),
            SimSound::GateOpen => (self.gate_open.clone(), 1.0),
            SimSound::Ability(SimAbilitySound::Bomb) => (self.ability_bomb.clone(), 1.0),
            SimSound::Ability(SimAbilitySound::Bolt) => (self.ability_bolt.clone(), 1.0),
            SimSound::Ability(SimAbilitySound::Buff) => (self.ability_buff.clone(), 1.0),
            SimSound::ConvertTick => {
                // TS: base = 680 + rng * 240, от эталона 800 Гц
                let speed = ((680.0 + state.next_unit_f32() * 240.0) / 800.0).clamp(0.5, 2.0);
                (self.convert_tick.clone(), speed)
            }
            SimSound::Success => (self.success.clone(), 1.0),
            SimSound::Hit => (self.hit.clone(), 1.0),
            SimSound::Hurt => (self.hurt.clone(), 1.0),
            SimSound::SprinklerPlace => (self.sprinkler_place.clone(), 1.0),
            SimSound::QuestComplete => (self.quest_complete.clone(), 1.0),
            SimSound::MeteorImpact => (self.meteor_impact.clone(), 1.0),
            SimSound::AntWave => (self.ant_wave.clone(), 1.0),
        }
    }
}

/// Воспроизводит `SimSound` через Bevy `AudioPlayer`, если звук не замьючен.
pub fn play_sim_sound(
    commands: &mut Commands,
    bank: &SoundBank,
    state: &mut SoundEngineState,
    sound: SimSound,
) {
    if state.is_muted() {
        return;
    }
    let (handle, speed) = bank.resolve_sim_sound(sound, state);
    commands.spawn((
        AudioPlayer::new(handle),
        PlaybackSettings::DESPAWN.with_speed(speed),
    ));
}

pub fn play_memory_flip_sound(
    commands: &mut Commands,
    bank: &SoundBank,
    state: &SoundEngineState,
    matched: bool,
) {
    if state.is_muted() {
        return;
    }
    let handle = if matched {
        bank.memory_flip_match.clone()
    } else {
        bank.memory_flip_miss.clone()
    };
    commands.spawn((AudioPlayer::new(handle), PlaybackSettings::DESPAWN));
}

pub struct GameAudioPlugin;

impl Plugin for GameAudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SoundEngineState>()
            .add_systems(Startup, init_sound_bank_system);
    }
}

fn init_sound_bank_system(
    mut commands: Commands,
    mut audio_assets: ResMut<Assets<AudioSource>>,
) {
    let bank = SoundBank::build(&mut audio_assets);
    commands.insert_resource(bank);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header_and_payload_are_valid() {
        let wav = build_gather_wav();
        assert!(wav.len() > 44);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(&wav[36..40], b"data");
        let data_bytes = u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]);
        assert_eq!(data_bytes as usize + 44, wav.len());
    }

    #[test]
    fn all_synthesized_sounds_contain_nonzero_audio() {
        let clips = [
            build_gather_wav(),
            build_swing_wav(),
            build_token_pickup_wav(),
            build_sell_honey_wav(),
            build_gate_open_wav(),
            build_ability_bomb_wav(),
            build_ability_bolt_wav(),
            build_ability_buff_wav(),
            build_convert_tick_wav(),
            build_success_wav(),
            build_hit_wav(),
            build_hurt_wav(),
            build_sprinkler_place_wav(),
            build_quest_complete_wav(),
            build_meteor_impact_wav(),
            build_memory_flip_wav(true),
            build_memory_flip_wav(false),
            build_ant_wave_wav(),
        ];
        for wav in clips {
            let has_signal = wav[44..]
                .chunks_exact(2)
                .any(|c| i16::from_le_bytes([c[0], c[1]]) != 0);
            assert!(has_signal);
        }
    }
}
