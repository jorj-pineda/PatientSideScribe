//! The real microphone. Nothing in the tests touches this source.

use std::time::{Duration, SystemTime};

use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    ErrorKind, FromSample, SampleFormat, SizedSample, SupportedStreamConfig,
};

use crate::{
    consent::ConsentReceipt,
    recording::{Interruption, Microphone, OpenInput, Signals, Sink},
};

const OPEN_LIMIT: Duration = Duration::from_secs(5);

pub struct SystemMicrophone;

impl Microphone for SystemMicrophone {
    fn open(&self, _consent: &ConsentReceipt, sink: Sink) -> Result<OpenInput, Interruption> {
        #[cfg(target_os = "macos")]
        permission::wait_for_permission(&sink)?;
        if sink.ended() {
            return Err(Interruption::NothingRecorded);
        }

        let device = cpal::default_host()
            .default_input_device()
            .ok_or(Interruption::NoMicrophone)?;
        let config = device.default_input_config().map_err(cannot_open)?;
        let signals = sink.signals();
        if signals.ended() {
            return Err(Interruption::NothingRecorded);
        }
        let stream = match config.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, &config, sink),
            SampleFormat::F64 => build::<f64>(&device, &config, sink),
            SampleFormat::I8 => build::<i8>(&device, &config, sink),
            SampleFormat::I16 => build::<i16>(&device, &config, sink),
            SampleFormat::I24 => build::<cpal::I24>(&device, &config, sink),
            SampleFormat::I32 => build::<i32>(&device, &config, sink),
            SampleFormat::U8 => build::<u8>(&device, &config, sink),
            SampleFormat::U16 => build::<u16>(&device, &config, sink),
            _ => return Err(Interruption::NoMicrophone),
        }
        .map_err(cannot_open)?;
        if signals.ended() {
            return Err(Interruption::NothingRecorded);
        }
        stream.play().map_err(cannot_open)?;
        Ok(OpenInput {
            sample_rate: config.sample_rate(),
            stream: Box::new(stream),
        })
    }
}

fn build<T: SizedSample>(
    device: &cpal::Device,
    config: &SupportedStreamConfig,
    mut sink: Sink,
) -> Result<cpal::Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels());
    let signals = sink.signals();
    device.build_input_stream(
        config.config(),
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            sink.push(SystemTime::now(), data.chunks_exact(channels).map(to_mono));
        },
        move |error| report(&signals, error.kind()),
        Some(OPEN_LIMIT),
    )
}

fn to_mono<T: SizedSample>(frame: &[T]) -> i16
where
    f32: FromSample<T>,
{
    let sum: f32 = frame.iter().map(|sample| f32::from_sample_(*sample)).sum();
    // The cast limits values that are out of range.
    (sum / frame.len() as f32 * 32767.0) as i16
}

fn cannot_open(error: cpal::Error) -> Interruption {
    match error.kind() {
        ErrorKind::PermissionDenied => Interruption::PermissionDenied,
        _ => Interruption::NoMicrophone,
    }
}

/// Anything that may have changed the source ends the recording. Two reports
/// do not: a brief overload, and a refused scheduling priority.
fn report(signals: &Signals, error: ErrorKind) {
    match error {
        ErrorKind::Xrun => signals.add_possible_gap(),
        ErrorKind::RealtimeDenied => {}
        ErrorKind::PermissionDenied => signals.interrupt(Interruption::PermissionDenied),
        _ => signals.interrupt(Interruption::DeviceLost),
    }
}

/// macOS gives an app without permission a stream of silence instead of an
/// error, so the app has to ask first.
#[cfg(target_os = "macos")]
mod permission {
    use std::{
        sync::mpsc::{channel, RecvTimeoutError},
        time::{Duration, Instant},
    };

    use block2::RcBlock;
    use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};

    use crate::recording::{Interruption, Sink};

    /// Everyone's answer goes stale if the system prompt sits unanswered.
    const ANSWER_LIMIT: Duration = Duration::from_secs(120);

    pub fn wait_for_permission(sink: &Sink) -> Result<(), Interruption> {
        // SAFETY: AVFoundation defines this constant for the life of the process.
        let audio = unsafe { AVMediaTypeAudio }.ok_or(Interruption::NoMicrophone)?;
        // SAFETY: `audio` is one of the two media types this method accepts.
        match unsafe { AVCaptureDevice::authorizationStatusForMediaType(audio) } {
            AVAuthorizationStatus::Authorized => return Ok(()),
            AVAuthorizationStatus::NotDetermined => {}
            _ => return Err(Interruption::PermissionDenied),
        }

        let (answer, answered) = channel();
        let handler = RcBlock::new(move |granted: objc2::runtime::Bool| {
            let _ = answer.send(granted.as_bool());
        });
        // SAFETY: As above. The handler may run on any thread and only sends.
        unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &handler) };
        let asked = Instant::now();
        loop {
            match answered.recv_timeout(Duration::from_millis(100)) {
                Ok(true) => return Ok(()),
                Err(RecvTimeoutError::Timeout)
                    if !sink.ended() && asked.elapsed() < ANSWER_LIMIT => {}
                _ => return Err(Interruption::PermissionDenied),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixes_channels_down_without_wrapping() {
        assert_eq!(to_mono(&[0.5_f32, -0.5]), 0);
        assert_eq!(to_mono(&[1.0_f32, 0.0]), 16383);
        assert_eq!(to_mono(&[3.0_f32]), i16::MAX);
        assert_eq!(to_mono(&[-3.0_f32]), i16::MIN);
        assert_eq!(to_mono(&[i16::MIN / 2]), -16383);
    }

    #[test]
    fn only_harmless_reports_keep_the_recording_going() {
        for error in [ErrorKind::Xrun, ErrorKind::RealtimeDenied] {
            let signals = Signals::default();
            report(&signals, error);
            assert!(!signals.ended(), "{error:?}");
        }
        for error in [
            ErrorKind::DeviceNotAvailable,
            ErrorKind::DeviceChanged,
            ErrorKind::StreamInvalidated,
            ErrorKind::PermissionDenied,
            ErrorKind::Other,
        ] {
            let signals = Signals::default();
            report(&signals, error);
            assert!(signals.ended(), "{error:?}");
        }
    }
}
