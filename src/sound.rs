//! 程序化音效：不依赖任何音频素材，启动时用正弦/噪声合成几个 WAV 再交给 macroquad。
//! 如果系统没有音频设备，全部退化成 None，游戏照常运行。

use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};

const RATE: u32 = 22050;

fn wav_bytes(samples: &[i16]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// kind: 0 正弦 1 方波 2 噪声
fn tone(freq: f32, dur: f32, kind: u8, gain: f32) -> Vec<i16> {
    let n = (RATE as f32 * dur) as usize;
    let mut v = Vec::with_capacity(n);
    let mut rng: u32 = 0x1234_5678;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let env = (1.0 - i as f32 / n as f32).powf(2.2);
        rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = ((rng >> 16) as f32 / 32768.0) - 1.0;
        let s = match kind {
            0 => (t * freq * std::f32::consts::TAU).sin(),
            1 => {
                if (t * freq).fract() < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            _ => noise,
        };
        v.push((s * env * gain * 32000.0) as i16);
    }
    v
}

/// 几个音按顺序拼起来
fn seq(parts: &[Vec<i16>]) -> Vec<i16> {
    let mut out = Vec::new();
    for p in parts {
        out.extend_from_slice(p);
    }
    out
}

fn mix(a: &[i16], b: &[i16]) -> Vec<i16> {
    let n = a.len().max(b.len());
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let x = *a.get(i).unwrap_or(&0) as i32;
        let y = *b.get(i).unwrap_or(&0) as i32;
        out.push(((x + y) / 2) as i16);
    }
    out
}

pub struct Sfx {
    click: Option<Sound>,
    build: Option<Sound>,
    war: Option<Sound>,
    boom: Option<Sound>,
    chime: Option<Sound>,
    alert: Option<Sound>,
    ok: bool,
}

impl Sfx {
    pub async fn load() -> Sfx {
        let click = load_sound_from_bytes(&wav_bytes(&tone(880.0, 0.05, 0, 0.5))).await.ok();
        let build = load_sound_from_bytes(&wav_bytes(&seq(&[
            tone(440.0, 0.07, 0, 0.5),
            tone(660.0, 0.09, 0, 0.5),
        ])))
        .await
        .ok();
        let war = load_sound_from_bytes(&wav_bytes(&mix(
            &tone(110.0, 0.45, 1, 0.5),
            &tone(0.0, 0.45, 2, 0.25),
        )))
        .await
        .ok();
        let boom = load_sound_from_bytes(&wav_bytes(&mix(
            &tone(70.0, 0.35, 0, 0.5),
            &tone(0.0, 0.35, 2, 0.55),
        )))
        .await
        .ok();
        let chime = load_sound_from_bytes(&wav_bytes(&seq(&[
            tone(660.0, 0.10, 0, 0.4),
            tone(880.0, 0.10, 0, 0.4),
            tone(1320.0, 0.22, 0, 0.35),
        ])))
        .await
        .ok();
        let alert = load_sound_from_bytes(&wav_bytes(&seq(&[
            tone(520.0, 0.08, 1, 0.35),
            tone(420.0, 0.14, 1, 0.35),
        ])))
        .await
        .ok();
        let ok = click.is_some();
        Sfx { click, build, war, boom, chime, alert, ok }
    }

    fn play(&self, s: &Option<Sound>, vol: f32) {
        if !self.ok {
            return;
        }
        if let Some(sd) = s {
            play_sound(sd, PlaySoundParams { looped: false, volume: vol });
        }
    }

    pub fn click(&self) {
        self.play(&self.click, 0.35);
    }
    pub fn build(&self) {
        self.play(&self.build, 0.3);
    }
    pub fn war(&self) {
        self.play(&self.war, 0.35);
    }
    pub fn boom(&self) {
        self.play(&self.boom, 0.4);
    }
    pub fn chime(&self) {
        self.play(&self.chime, 0.32);
    }
    pub fn alert(&self) {
        self.play(&self.alert, 0.3);
    }

    /// 根据编年史内容挑一个声音
    pub fn on_event(&self, text: &str, tone: u8) {
        if text.contains("奇观") {
            self.chime();
        } else if text.contains("开战") || text.contains("远征") {
            self.war();
        } else if text.contains("摧毁") || text.contains("陨石") || text.contains("旱灾") {
            self.boom();
        } else if text.contains("落成") {
            self.build();
        } else if tone == 2 {
            self.alert();
        } else if tone == 1 {
            self.click();
        }
    }
}
