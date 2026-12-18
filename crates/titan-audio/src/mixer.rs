use std::io::Cursor;
use std::sync::Arc;

use rodio::buffer::SamplesBuffer;
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use thiserror::Error;

use crate::synth::{SoundBank, SoundId, SAMPLE_RATE};

#[derive(Debug, Error)]
pub enum MixerError {
    #[error("audio output device unavailable: {0}")]
    Device(String),
    #[error("audio playback error: {0}")]
    Playback(String),
}

pub struct AudioMixer {
    _stream: OutputStream,
    handle: OutputStreamHandle,
    loop_sink: Option<Sink>,
    speech_sink: Option<Sink>,
    sfx_sinks: Vec<Sink>,
}

impl AudioMixer {
    pub fn new() -> Result<Self, MixerError> {
        let (stream, handle) =
            OutputStream::try_default().map_err(|e| MixerError::Device(e.to_string()))?;
        Ok(Self {
            _stream: stream,
            handle,
            loop_sink: None,
            speech_sink: None,
            sfx_sinks: Vec::new(),
        })
    }

    pub fn play_sfx(&mut self, bank: &mut SoundBank, id: SoundId) -> Result<(), MixerError> {
        self.sfx_sinks.retain(|s| !s.empty());
        if self.sfx_sinks.len() >= 24 {
            let oldest = self.sfx_sinks.remove(0);
            oldest.stop();
        }
        let samples = bank.synthesize(id);
        let sink = Sink::try_new(&self.handle).map_err(|e| MixerError::Playback(e.to_string()))?;
        sink.append(SamplesBuffer::new(1, SAMPLE_RATE, (*samples).clone()));
        self.sfx_sinks.push(sink);
        Ok(())
    }

    pub fn play_loop(&mut self, bank: &mut SoundBank, id: SoundId) -> Result<(), MixerError> {
        self.stop_loop();
        let samples = bank.synthesize(id);
        let sink = Sink::try_new(&self.handle).map_err(|e| MixerError::Playback(e.to_string()))?;
        sink.append(SamplesBuffer::new(1, SAMPLE_RATE, (*samples).clone()).repeat_infinite());
        self.loop_sink = Some(sink);
        Ok(())
    }

    pub fn stop_loop(&mut self) {
        if let Some(sink) = self.loop_sink.take() {
            sink.stop();
        }
    }

    pub fn play_mp3_bytes(&mut self, bytes: Arc<Vec<u8>>) -> Result<(), MixerError> {
        self.stop_speech();
        let cursor = Cursor::new((*bytes).clone());
        let decoder =
            Decoder::new_mp3(cursor).map_err(|e| MixerError::Playback(e.to_string()))?;
        let sink = Sink::try_new(&self.handle).map_err(|e| MixerError::Playback(e.to_string()))?;
        sink.append(decoder);
        self.speech_sink = Some(sink);
        Ok(())
    }

    pub fn stop_speech(&mut self) {
        if let Some(sink) = self.speech_sink.take() {
            sink.stop();
        }
    }
}
