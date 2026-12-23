use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use std::{io::Cursor, sync::Arc, time::Duration};

#[derive(Clone)]
pub struct Clip { pub channels: usize, pub rate: u32, pub data: Arc<[i16]> }
impl Clip {
    pub fn mono(rate: u32, data: Vec<i16>) -> Clip { Clip { channels: 1, rate, data: data.into() } }
    pub fn truncate(&mut self, frames: usize) {
        // sampleCount comes from the project file: frames * channels can wrap
        // in release builds (e.g. 2^63+1 frames, 2 channels -> 2 samples).
        let Some(n) = frames.checked_mul(self.channels) else { return };
        if n > 0 && n < self.data.len() { self.data = self.data[..n].into(); }
    }
    /// Amostra interpolada do primeiro canal.
    pub fn at(&self, frame: f64) -> f64 {
        let i = frame as usize;
        let get = |i: usize| self.data.get(i * self.channels).map_or(0., |&v| v as f64);
        get(i) + (frame - i as f64) * (get(i + 1) - get(i))
    }
    /// Decodifica WAV (PCM/ADPCM), MP3 ou OGG no carregamento; som inválido vira silêncio.
    pub fn decode(bytes: Vec<u8>) -> Clip {
        match Decoder::new(Cursor::new(bytes)) {
            Ok(d) => { let (channels, rate) = (d.channels().max(1) as usize, d.sample_rate());
                // Cap decoded length (about 10 minutes of stereo at 44.1 kHz) so a
                // hostile or accidental huge sound cannot exhaust memory.
                Clip { channels, rate, data: d.take(44_100 * 2 * 600).collect::<Vec<i16>>().into() } }
            Err(e) => { eprintln!("Som inválido: {e}"); Clip { channels: 1, rate: 22050, data: Vec::new().into() } }
        }
    }
}
/// Lê o clipe compartilhado sem copiá-lo, aplicando o balanço estéreo.
struct Play { clip: Clip, pos: usize, gain: [f32; 2] }
impl Iterator for Play {
    type Item = i16;
    fn next(&mut self) -> Option<i16> {
        let (frame, side) = (self.pos / 2, self.pos % 2);
        let s = *self.clip.data.get(frame * self.clip.channels + side.min(self.clip.channels - 1))?;
        self.pos += 1;
        Some((s as f32 * self.gain[side]) as i16)
    }
}
impl Source for Play {
    fn current_frame_len(&self) -> Option<usize> { None }
    fn channels(&self) -> u16 { 2 }
    fn sample_rate(&self) -> u32 { self.clip.rate }
    fn total_duration(&self) -> Option<Duration> { None }
}

pub struct Audio { out: Option<(OutputStream, OutputStreamHandle)>, pub clips: Vec<Clip>, active: Vec<(u64, usize, usize, Option<Sink>)>, next: u64, track_silent: bool }
impl Audio {
    pub fn new(clips: Vec<Clip>) -> Audio { Audio { out: OutputStream::try_default().ok(), clips, active: vec![], next: 0, track_silent: false } }
    /// No output device, but sounds stay "playing" until stopped, so tests
    /// can observe the bookkeeping without audio hardware.
    #[cfg(test)]
    pub fn silent(clips: Vec<Clip>) -> Audio { Audio { out: None, clips, active: vec![], next: 0, track_silent: true } }
    fn finished(a: &(u64, usize, usize, Option<Sink>)) -> bool { a.3.as_ref().is_some_and(|s| s.empty()) }
    pub fn play(&mut self, clip: usize, owner: usize, volume: f64, pitch: f64, pan: f64) -> u64 {
        // o Scratch reinicia o mesmo som do mesmo ator
        self.active.retain(|a| !Self::finished(a) && !(a.1 == owner && a.2 == clip));
        let data = self.clips[clip].clone();
        self.start(data, owner, clip, volume, pitch, pan)
    }
    /// Notas musicais se sobrepõem livremente.
    pub fn play_note(&mut self, clip: Clip, owner: usize, volume: f64) -> u64 {
        self.active.retain(|a| !Self::finished(a));
        if self.active.len() < 64 { self.start(clip, owner, usize::MAX, volume, 0., 0.) } else { 0 }
    }
    fn start(&mut self, clip: Clip, owner: usize, tag: usize, volume: f64, pitch: f64, pan: f64) -> u64 {
        self.next += 1;
        let Some((_, handle)) = &self.out else {
            // Without an output device nothing is tracked, so a
            // play-until-done script proceeds instead of waiting forever;
            // silent test mode tracks the entry so stops are observable.
            if self.track_silent { self.active.push((self.next, owner, tag, None)); }
            return self.next;
        };
        if let Ok(sink) = Sink::try_new(handle) {
            let p = (pan as f32 / 100.).clamp(-1., 1.);
            sink.set_volume(volume as f32 / 100.);
            sink.set_speed(2f32.powf(pitch as f32 / 120.));
            sink.append(Play { clip, pos: 0, gain: [(1. - p).min(1.), (1. + p).min(1.)] });
            self.active.push((self.next, owner, tag, Some(sink)));
        }
        self.next
    }
    pub fn playing(&self, id: u64) -> bool { self.active.iter().any(|a| a.0 == id && !Self::finished(a)) }
    /// True when the 64-voice cap is reached; checked before generating a note
    /// so a dropped note does not pay the generation cost.
    pub fn voices_full(&self) -> bool { self.active.iter().filter(|a| !Self::finished(a)).count() >= 64 }
    pub fn volume(&mut self, owner: usize, v: f64) {
        self.active.iter().filter(|a| a.1 == owner).for_each(|a| if let Some(s) = &a.3 { s.set_volume(v as f32 / 100.) })
    }
    /// Stop one playing sound by the id play()/play_note() returned.
    pub fn stop(&mut self, id: u64) { self.active.retain(|a| a.0 != id) }
    pub fn stop_all(&mut self) { self.active.clear() }
    pub fn set_paused(&self, paused: bool) {
        for (_, _, _, sink) in &self.active {
            if let Some(sink) = sink {
                if paused { sink.pause() } else { sink.play() }
            }
        }
    }
    pub fn stop_owner(&mut self, owner: usize) { self.active.retain(|a| a.1 != owner) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn truncate_with_huge_frame_count_keeps_the_clip() {
        let mut clip = Clip { channels: 2, rate: 44100, data: vec![1; 100].into() };
        clip.truncate(usize::MAX / 2 + 1);
        assert_eq!(clip.data.len(), 100);
        clip.truncate(10);
        assert_eq!(clip.data.len(), 20);
    }
}
