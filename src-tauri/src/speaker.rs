//! The real audio output. Nothing in the tests touches it.

use std::time::Duration;

use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    ErrorKind, FromSample, SampleFormat, SizedSample, SupportedStreamConfig,
};

use crate::playback::{OutputStream, Signals, Source, Speaker};

const OPEN_LIMIT: Duration = Duration::from_secs(5);

pub struct SystemSpeaker;

impl Speaker for SystemSpeaker {
    fn open(&self, source: Source) -> Option<OutputStream> {
        let device = cpal::default_host().default_output_device()?;
        let config = device.default_output_config().ok()?;
        let stream = match config.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, &config, source),
            SampleFormat::F64 => build::<f64>(&device, &config, source),
            SampleFormat::I8 => build::<i8>(&device, &config, source),
            SampleFormat::I16 => build::<i16>(&device, &config, source),
            SampleFormat::I24 => build::<cpal::I24>(&device, &config, source),
            SampleFormat::I32 => build::<i32>(&device, &config, source),
            SampleFormat::U8 => build::<u8>(&device, &config, source),
            SampleFormat::U16 => build::<u16>(&device, &config, source),
            _ => return None,
        }
        .ok()?;
        stream.play().ok()?;
        Some(Box::new(stream))
    }
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: &SupportedStreamConfig,
    mut source: Source,
) -> Result<cpal::Stream, cpal::Error> {
    let channels = usize::from(config.channels());
    let output_rate = config.sample_rate();
    let signals = source.signals();
    device.build_output_stream(
        config.config(),
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            for frame in data.chunks_mut(channels) {
                frame.fill(T::from_sample_(source.next_sample(output_rate)));
            }
        },
        move |error| report(&signals, error.kind()),
        Some(OPEN_LIMIT),
    )
}

/// A changed output stops playback, so unplugging headphones does not play a
/// visit out loud.
fn report(signals: &Signals, error: ErrorKind) {
    if !matches!(error, ErrorKind::Xrun | ErrorKind::RealtimeDenied) {
        signals.output_lost();
    }
}
