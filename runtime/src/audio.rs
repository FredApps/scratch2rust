use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use std::{io::Cursor, sync::Arc, time::Duration};

#[derive(Clone)]
pub struct Clip { channels: usize, rate: u32, data: Arc<[i16]> }
impl Clip {
    /// Decodifica WAV (PCM/ADPCM), MP3 ou OGG no carregamento; som inválido vira silêncio.
    pub fn decode(bytes: Vec<u8>) -> Clip {
        match Decoder::new(Cursor::new(bytes)) {
            Ok(d) => { let (channels, rate) = (d.channels().max(1) as usize, d.sample_rate()); Clip { channels, rate, data: d.collect::<Vec<i16>>().into() } }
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

pub struct Audio { out: Option<(OutputStream, OutputStreamHandle)>, pub clips: Vec<Clip>, active: Vec<(u64, usize, usize, Sink)>, next: u64 }
impl Audio {
    pub fn new(clips: Vec<Clip>) -> Audio { Audio { out: OutputStream::try_default().ok(), clips, active: vec![], next: 0 } }
    pub fn play(&mut self, clip: usize, owner: usize, volume: f64, pitch: f64, pan: f64) -> u64 {
        self.next += 1;
        // o Scratch reinicia o mesmo som do mesmo ator
        self.active.retain(|a| !a.3.empty() && !(a.1 == owner && a.2 == clip));
        let Some((_, handle)) = &self.out else { return self.next };
        if let Ok(sink) = Sink::try_new(handle) {
            let p = (pan as f32 / 100.).clamp(-1., 1.);
            sink.set_volume(volume as f32 / 100.);
            sink.set_speed(2f32.powf(pitch as f32 / 120.));
            sink.append(Play { clip: self.clips[clip].clone(), pos: 0, gain: [(1. - p).min(1.), (1. + p).min(1.)] });
            self.active.push((self.next, owner, clip, sink));
        }
        self.next
    }
    pub fn playing(&self, id: u64) -> bool { self.active.iter().any(|a| a.0 == id && !a.3.empty()) }
    pub fn volume(&mut self, owner: usize, v: f64) { self.active.iter().filter(|a| a.1 == owner).for_each(|a| a.3.set_volume(v as f32 / 100.)) }
    pub fn stop_all(&mut self) { self.active.clear() }
}
