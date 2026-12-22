//! Notas e tambores. SB2 reproduz sound/NotePlayer.as (laço e envelope); SB3 segue scratch3_music.
use crate::{audio::Clip, load::MUSIC, music_tables::*};
use std::collections::HashMap;

const RATE: u32 = 44100;

#[derive(Default)]
pub struct Music { cache: HashMap<String, Option<Clip>> }

impl Music {
    fn sample(&mut self, name: &str) -> Option<Clip> {
        self.cache.entry(name.into()).or_insert_with(|| MUSIC.iter().find(|m| m.0 == name).map(|m| Clip::decode(m.1.to_vec()))).clone()
    }

    /// `inst` e `drum` começam em 1, como nos blocos.
    pub fn note(&mut self, sb3: bool, inst: usize, note: f64, secs: f64) -> Option<Clip> {
        if sb3 {
            let (release, keys) = SB3[inst.clamp(1, SB3.len()) - 1];
            let note = note.clamp(0., 130.);
            let key = keys.iter().rev().find(|&&k| note >= k as f64).copied().unwrap_or(keys[0]);
            let src = self.sample(&format!("i{}_{key}", inst.clamp(1, SB3.len())))?;
            let step = 2f64.powf((note - key as f64) / 12.) * src.rate as f64 / RATE as f64;
            let total = (((secs + release) * RATE as f64) as usize).min((src.data.len() as f64 / src.channels as f64 / step) as usize);
            let hold = secs * RATE as f64;
            let data = (0..total).map(|i| {
                let gain = if (i as f64) < hold { 1. } else { 1. - (i as f64 - hold) / (release * RATE as f64) };
                (src.at(i as f64 * step) * gain.max(0.)) as i16
            }).collect::<Vec<_>>();
            return Some(Clip::mono(RATE, data));
        }
        let zones = FLASH[inst.clamp(1, FLASH.len()) - 1];
        let note = note.clamp(0., 127.);
        let z = zones.iter().find(|z| note <= z.top as f64).unwrap_or(&zones[zones.len() - 1]);
        let src = self.sample(z.sample)?;
        Some(flash_voice(&src, pitch(z.key), pitch(note), z.start, z.end, z.env, secs))
    }

    /// `midi`: numeração antiga do Scratch 1.4 (35 a 81).
    pub fn drum(&mut self, sb3: bool, midi: bool, drum: i64, secs: f64) -> Option<Clip> {
        if sb3 && !midi { return self.sample(&format!("d{}", (drum - 1).rem_euclid(18) + 1)); }
        let (table, k) = if midi { (MIDI_DRUMS, drum - 35) } else { (DRUMS, drum - 1) };
        let &(name, shift, start, end, decay) = usize::try_from(k).ok().and_then(|k| table.get(k)).unwrap_or(&DRUMS[2]);
        let src = self.sample(name)?;
        Some(flash_voice(&src, pitch(60.), pitch(60. + shift), start, end, [0., 0., decay], secs))
    }
}

fn pitch(key: f64) -> f64 { 440. * 2f64.powf((key - 69.) / 12.) }

fn flash_voice(src: &Clip, mut original: f64, wanted: f64, start: i64, end: i64, env: [f64; 3], secs: f64) -> Clip {
    let len = src.data.len() / src.channels;
    let mut stop = len;
    let looped = start >= 0 && (start as usize) < len;
    let mut loop_len = 0.;
    if looped {
        if end > 0 && end as usize <= len { stop = end as usize; }
        loop_len = (stop - start as usize).max(1) as f64;
        let cycles = (loop_len / (22050. / original)).round().max(1.);
        original = 22050. / (loop_len / cycles);
    }
    let step = wanted / (2. * original);
    let attack = (env[0] * 44.1) as usize;
    let hold = attack + (env[1] * 44.1) as usize;
    let decay_count = env[2] * 44100.;
    let attack_rate = if attack > 0 { 33000f64.powf(1. / attack as f64) } else { 1. };
    let decay_rate = if decay_count == 0. { 1. } else { 33000f64.powf(-1. / decay_count) };
    let mut total = (secs * RATE as f64) as usize;
    if !looped { total = total.min((stop as f64 / step) as usize); }
    let (mut at, mut level) = (0f64, if attack > 0 { 1. / 33000. } else { 1. });
    let data = (1..=total).map(|n| {
        at += step;
        if looped && at >= stop as f64 { at = stop as f64 - loop_len + (at - stop as f64) % loop_len; }
        // o Flash divide por 100000 em vez de 32768
        let mut s = src.at(at) * 0.32768;
        let left = total - n;
        if left < 1000 { s *= left as f64 / 1000.; }
        if n < attack { level *= attack_rate } else if n == attack { level = 1. } else if n > hold && decay_rate < 1. { level *= decay_rate }
        (s * level) as i16
    }).collect::<Vec<_>>();
    Clip::mono(RATE, data)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn looped_note_lasts_the_requested_time() {
        let src = Clip::mono(22050, (0..2000).map(|i| ((i % 50) * 100) as i16).collect());
        assert_eq!(flash_voice(&src, 440., 440., 100, 1900, [0., 0., 0.], 2.).data.len(), 88200);
        assert!(flash_voice(&src, 440., 440., -1, -1, [0., 0., 0.], 2.).data.len() < 4100);
    }
}
