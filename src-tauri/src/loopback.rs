use rustfft::{num_complex::Complex32, Fft, FftPlanner};
use std::{
    ptr,
    sync::Arc,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows::{
    core::{Error, Result, HRESULT},
    Win32::{
        Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
        Media::Audio::*,
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
                COINIT_MULTITHREADED,
            },
            Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, WaitForSingleObject},
        },
    },
};

const SIZE: usize = 2048;
const FRAME: Duration = Duration::from_micros(33_334);
const BOUNDS: [f32; 9] = [
    28.0, 65.0, 130.0, 260.0, 520.0, 1_050.0, 2_600.0, 6_000.0, 18_000.0,
];

#[derive(Clone, Copy, Default)]
pub struct Signal {
    pub energy: f32,
    pub bands: [f32; 8],
    pub waveform: [f32; 32],
    pub fallback: bool,
}

struct EventHandle(usize);

impl EventHandle {
    fn new() -> Result<Self> {
        unsafe { CreateEventW(None, false, false, None).map(|handle| Self(handle.0 as usize)) }
    }
    fn raw(&self) -> HANDLE {
        HANDLE(self.0 as _)
    }
}

impl Drop for EventHandle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.raw()) };
    }
}

pub struct Capture {
    stop: Arc<EventHandle>,
    worker: Option<JoinHandle<()>>,
}

impl Capture {
    pub fn start(publish: impl Fn(Signal) + Send + 'static) -> Result<Self> {
        let stop = Arc::new(EventHandle::new()?);
        let signal = stop.clone();
        let worker = thread::Builder::new()
            .name("beru-loopback".into())
            .spawn(move || {
                if let Err(error) = capture(&signal, &publish) {
                    eprintln!("BERU loopback: {error}");
                    while unsafe { WaitForSingleObject(signal.raw(), FRAME.as_millis() as u32 + 1) }
                        != WAIT_OBJECT_0
                    {
                        publish(Signal {
                            fallback: true,
                            ..Signal::default()
                        });
                    }
                }
            })
            .map_err(|error| Error::new(HRESULT(0x80004005u32 as i32), error.to_string()))?;
        Ok(Self {
            stop,
            worker: Some(worker),
        })
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = unsafe { SetEvent(self.stop.raw()) };
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct Apartment;

impl Apartment {
    fn new() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        }
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

struct MixFormat(*mut WAVEFORMATEX);

impl Drop for MixFormat {
    fn drop(&mut self) {
        unsafe {
            CoTaskMemFree(Some(self.0.cast()));
        }
    }
}

struct AudioStream(IAudioClient);

impl Drop for AudioStream {
    fn drop(&mut self) {
        let _ = unsafe { self.0.Stop() };
    }
}

fn capture(stop: &EventHandle, publish: &impl Fn(Signal)) -> Result<()> {
    let _apartment = Apartment::new()?;
    let data = EventHandle::new()?;
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let endpoint = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let client: IAudioClient = endpoint.Activate(CLSCTX_ALL, None)?;
        let format = MixFormat(client.GetMixFormat()?);
        let sample = SampleFormat::read(format.0)?;
        let channels = (*format.0).nChannels as usize;
        let sample_rate = (*format.0).nSamplesPerSec;
        let stride = (*format.0).nBlockAlign as usize;
        if channels == 0 || stride < channels * sample.bytes() || sample_rate == 0 {
            return Err(Error::new(
                HRESULT(0x80070057u32 as i32),
                "Invalid loopback mix format",
            ));
        }
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
            0,
            0,
            format.0,
            None,
        )?;
        client.SetEventHandle(data.raw())?;
        let packets: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let _stream = AudioStream(client);
        let mut analyzer = Analyzer::new(sample_rate);
        let mut next = Instant::now();
        let handles = [stop.raw(), data.raw()];
        loop {
            let wait = next.saturating_duration_since(Instant::now());
            let status =
                WaitForMultipleObjects(&handles, false, wait.as_millis().min(34) as u32 + 1);
            if status == WAIT_OBJECT_0 {
                return Ok(());
            }
            while packets.GetNextPacketSize()? > 0 {
                let (mut buffer, mut frames, mut flags) = (ptr::null_mut(), 0, 0);
                packets.GetBuffer(&mut buffer, &mut frames, &mut flags, None, None)?;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || buffer.is_null() {
                    for _ in 0..frames {
                        analyzer.push(0.0);
                    }
                } else {
                    for frame in 0..frames as usize {
                        let start = buffer.add(frame * stride);
                        let sum = (0..channels)
                            .map(|channel| sample.sample(start.add(channel * sample.bytes())))
                            .sum::<f32>();
                        analyzer.push(sum / channels as f32);
                    }
                }
                packets.ReleaseBuffer(frames)?;
            }
            let now = Instant::now();
            if now >= next {
                publish(analyzer.frame());
                next = now + FRAME;
            }
        }
    }
}

#[derive(Clone, Copy)]
enum SampleFormat {
    Float,
    Pcm16,
    Pcm24,
    Pcm32,
    Pcm8,
}

impl SampleFormat {
    unsafe fn read(format: *const WAVEFORMATEX) -> Result<Self> {
        let mut tag = (*format).wFormatTag as u32;
        if tag == 0xfffe && (*format).cbSize >= 22 {
            let extended = format.cast::<WAVEFORMATEXTENSIBLE>();
            tag = ptr::addr_of!((*extended).SubFormat.data1).read_unaligned();
        }
        match (tag, (*format).wBitsPerSample) {
            (3, 32) => Ok(Self::Float),
            (1, 16) => Ok(Self::Pcm16),
            (1, 24) => Ok(Self::Pcm24),
            (1, 32) => Ok(Self::Pcm32),
            (1, 8) => Ok(Self::Pcm8),
            _ => Err(Error::new(
                HRESULT(0x80004001u32 as i32),
                "Unsupported loopback sample format",
            )),
        }
    }

    fn bytes(self) -> usize {
        match self {
            Self::Pcm8 => 1,
            Self::Pcm16 => 2,
            Self::Pcm24 => 3,
            _ => 4,
        }
    }

    unsafe fn sample(self, data: *const u8) -> f32 {
        let sample = match self {
            Self::Float => data.cast::<f32>().read_unaligned(),
            Self::Pcm16 => data.cast::<i16>().read_unaligned() as f32 / 32_768.0,
            Self::Pcm24 => {
                i32::from_le_bytes([0, *data, *data.add(1), *data.add(2)]) as f32 / 2_147_483_648.0
            }
            Self::Pcm32 => data.cast::<i32>().read_unaligned() as f32 / 2_147_483_648.0,
            Self::Pcm8 => (*data as f32 - 128.0) / 128.0,
        };
        if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }
}

struct Analyzer {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    scratch: Vec<Complex32>,
    bins: Vec<Complex32>,
    samples: [f32; SIZE],
    ranges: [(usize, usize); 8],
    cursor: usize,
    fresh: bool,
    smooth: Signal,
}

impl Analyzer {
    fn new(sample_rate: u32) -> Self {
        let fft = FftPlanner::new().plan_fft_forward(SIZE);
        let index = |hz| ((hz * SIZE as f32 / sample_rate as f32) as usize).clamp(1, SIZE / 2);
        let ranges = std::array::from_fn(|band| (index(BOUNDS[band]), index(BOUNDS[band + 1])));
        Self {
            scratch: vec![Complex32::default(); fft.get_inplace_scratch_len()],
            fft,
            window: (0..SIZE)
                .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / SIZE as f32).cos())
                .collect(),
            bins: vec![Complex32::default(); SIZE],
            samples: [0.0; SIZE],
            ranges,
            cursor: 0,
            fresh: false,
            smooth: Signal::default(),
        }
    }

    fn push(&mut self, sample: f32) {
        self.samples[self.cursor] = sample;
        self.cursor = (self.cursor + 1) % SIZE;
        self.fresh = true;
    }

    fn frame(&mut self) -> Signal {
        let mut energy = 0.0;
        let mut bands = [0.0; 8];
        self.smooth.waveform.fill(0.0);
        if self.fresh {
            self.fresh = false;
            // Average the latest 256 samples into 32 points for the short scope trace.
            for (index, point) in self.smooth.waveform.iter_mut().enumerate() {
                let start = self.cursor + SIZE - 256 + index * 8;
                *point = (0..8)
                    .map(|offset| self.samples[(start + offset) % SIZE])
                    .sum::<f32>()
                    / 8.0;
            }
            for (i, (bin, &window)) in self.bins.iter_mut().zip(&self.window).enumerate() {
                let sample = self.samples[(i + self.cursor) % SIZE];
                energy += sample * sample;
                *bin = Complex32::new(sample * window, 0.0);
            }
            energy = (energy / SIZE as f32).sqrt().mul_add(3.0, 0.0).min(1.0);
            self.fft
                .process_with_scratch(&mut self.bins, &mut self.scratch);
            for ((start, end), band) in self.ranges.into_iter().zip(&mut bands) {
                let power: f32 = self.bins[start..end.max((start + 1).min(SIZE / 2))]
                    .iter()
                    .map(|value| value.norm_sqr())
                    .sum();
                *band = (power.sqrt() / SIZE as f32 * 14.0).min(1.0);
            }
        }
        let smooth =
            |prior: f32, next: f32| prior + (next - prior) * if next > prior { 0.48 } else { 0.16 };
        self.smooth.energy = smooth(self.smooth.energy, energy);
        for (prior, value) in self.smooth.bands.iter_mut().zip(bands) {
            *prior = smooth(*prior, value);
        }
        self.smooth
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_and_high_tones_light_up_different_bands() {
        for (frequency, expected) in [(90.0, 1), (9_000.0, 7)] {
            let mut analyzer = Analyzer::new(48_000);
            for i in 0..SIZE {
                analyzer
                    .push(0.3 * (std::f32::consts::TAU * frequency * i as f32 / 48_000.0).sin());
            }
            let active = analyzer.frame();
            let index = active
                .bands
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .unwrap()
                .0;
            assert_eq!(index, expected);
            assert!(active.energy > 0.1);
            let decay = analyzer.frame();
            assert!(decay.energy < active.energy && decay.energy > 0.0);
        }
    }
}
