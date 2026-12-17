//! 音频引擎：cpal 输出 + symphonia 解码。
//!
//! 线程模型：
//! - 一个常驻音频线程持有 `cpal::Stream`（`Stream` 非 Send，不能放进 Tauri State）；
//! - UI 侧只持有 `Player`（命令通道 + 只读快照），天然 Send + Sync；
//! - 音频线程用 4ms 轮询处理命令和解码，避免命令被解码阻塞。
//!
//! 采样率统一在解码侧线性重采样到设备输出率，位置统计用「已消费输出帧数」，
//! 所以进度条和歌词不会随重采样漂移。

use std::collections::VecDeque;
use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

use crate::http_source::HttpMediaSource;
use crate::model::{AudioDevice, PlayerState};
use crate::{CoreError, Result};

const BUFFER_LIMIT_FRAMES: usize = 48_000 * 4; // 最多缓冲 4 秒

pub enum Cmd {
    Play {
        path: String,
        track_id: i64,
        start_ms: u64,
        duration_hint: i64,
        /// 在线播放时边播边写的缓存；(临时文件, 完成后文件)
        cache: Option<(std::path::PathBuf, std::path::PathBuf)>,
    },
    Pause,
    Resume,
    /// 跳转。`reply` 回传引擎实际落点（毫秒）；失败时回传跳转前的位置。
    Seek { ms: u64, reply: Sender<i64> },
    Volume(f32),
    Muted(bool),
    Device(Option<String>),
    Stop,
}

pub enum Event {
    Ended,
    Error(String),
}

pub struct Snapshot {
    buf: Mutex<VecDeque<f32>>,
    playing: AtomicBool,
    volume: AtomicU32,
    muted: AtomicBool,
    consumed: AtomicU64,
    base_ms: AtomicU64,
    duration_ms: AtomicU64,
    out_rate: AtomicU32,
    status: Mutex<String>,
    track_id: AtomicI64,
    error: Mutex<Option<String>>,
}

impl Snapshot {
    fn new() -> Self {
        Self {
            buf: Mutex::new(VecDeque::with_capacity(BUFFER_LIMIT_FRAMES * 2)),
            playing: AtomicBool::new(false),
            volume: AtomicU32::new((0.8f32).to_bits()),
            muted: AtomicBool::new(false),
            consumed: AtomicU64::new(0),
            base_ms: AtomicU64::new(0),
            duration_ms: AtomicU64::new(0),
            out_rate: AtomicU32::new(48_000),
            status: Mutex::new("idle".to_string()),
            track_id: AtomicI64::new(0),
            error: Mutex::new(None),
        }
    }

    fn volume(&self) -> f32 {
        let raw = f32::from_bits(self.volume.load(Ordering::Relaxed));
        if self.muted.load(Ordering::Relaxed) {
            0.0
        } else {
            raw
        }
    }

    fn position_ms(&self) -> i64 {
        let status = self.status.lock().map(|s| s.clone()).unwrap_or_default();
        if status == "idle" {
            return 0;
        }
        let rate = self.out_rate.load(Ordering::Relaxed).max(1) as u64;
        let consumed = self.consumed.load(Ordering::Relaxed);
        let base = self.base_ms.load(Ordering::Relaxed);
        let duration = self.duration_ms.load(Ordering::Relaxed);
        let pos = base + consumed * 1000 / rate;
        if duration > 0 {
            pos.min(duration) as i64
        } else {
            pos as i64
        }
    }

    pub fn state(&self) -> PlayerState {
        let track_id = self.track_id.load(Ordering::Relaxed);
        PlayerState {
            status: self.status.lock().map(|s| s.clone()).unwrap_or_default(),
            track_id: if track_id == 0 { None } else { Some(track_id) },
            position_ms: self.position_ms(),
            duration_ms: self.duration_ms.load(Ordering::Relaxed) as i64,
            volume: (f32::from_bits(self.volume.load(Ordering::Relaxed)) * 100.0).round() as i64,
            muted: self.muted.load(Ordering::Relaxed),
            error: self.error.lock().ok().and_then(|e| e.clone()),
        }
    }
}

pub struct Player {
    cmd: Mutex<Sender<Cmd>>,
    snap: Arc<Snapshot>,
}

impl Player {
    pub fn snapshot(&self) -> PlayerState {
        self.snap.state()
    }

    fn send(&self, cmd: Cmd) {
        if let Ok(tx) = self.cmd.lock() {
            let _ = tx.send(cmd);
        }
    }

    pub fn play(&self, path: String, track_id: i64, start_ms: u64, duration_hint: i64) {
        self.play_with_cache(path, track_id, start_ms, duration_hint, None);
    }

    /// 在线播放支持把读到的字节同时写进缓存文件。
    pub fn play_with_cache(
        &self,
        path: String,
        track_id: i64,
        start_ms: u64,
        duration_hint: i64,
        cache: Option<(std::path::PathBuf, std::path::PathBuf)>,
    ) {
        self.send(Cmd::Play {
            path,
            track_id,
            start_ms,
            duration_hint,
            cache,
        });
    }
    pub fn pause(&self) {
        self.send(Cmd::Pause);
    }
    pub fn resume(&self) {
        self.send(Cmd::Resume);
    }
    /// 跳转到指定位置，返回引擎实际落点（毫秒）。
    ///
    /// 同步等待音频线程处理结果：在线流 seek 需要重连 + 解码，可能耗时；
    /// 只有拿到了真实落点，前端才能准确校准进度条，避免心跳把位置推回去。
    /// 音频线程无响应时 2 秒后放弃，返回请求值让前端至少能乐观前进。
    pub fn seek(&self, ms: u64) -> i64 {
        let (tx, rx) = std::sync::mpsc::channel();
        if let Ok(cmd) = self.cmd.lock() {
            if cmd.send(Cmd::Seek { ms, reply: tx }).is_err() {
                return ms as i64;
            }
        } else {
            return ms as i64;
        }
        rx.recv_timeout(Duration::from_secs(2)).unwrap_or(ms as i64)
    }
    pub fn set_volume(&self, percent: f32) {
        self.send(Cmd::Volume((percent / 100.0).clamp(0.0, 1.0)));
    }
    pub fn set_muted(&self, muted: bool) {
        self.send(Cmd::Muted(muted));
    }
    pub fn set_device(&self, id: Option<String>) {
        self.send(Cmd::Device(id));
    }
    pub fn stop(&self) {
        self.send(Cmd::Stop);
    }
}

/// 当前默认输出设备的采样率；打不开设备时按 48k 估算，仅用于调试输出。
pub fn probe_output_rate() -> u32 {
    let host = cpal::default_host();
    host.default_output_device()
        .and_then(|d| d.default_output_config().ok())
        .map(|cfg| cfg.sample_rate().0)
        .unwrap_or(48_000)
}

/// 只解码不播放，返回前若干个包的解码结果，用来排查单个文件能不能播。
pub fn decode_probe(path: &Path, out_rate: u32, packets: usize) -> Result<String> {
    decode_probe_source(&path.to_string_lossy(), out_rate, packets)
}

/// 同上，但接受任意来源：本地路径或 http(s) 地址。
pub fn decode_probe_source(source: &str, out_rate: u32, packets: usize) -> Result<String> {
    let mut decoder = TrackDecoder::open(source, out_rate, None)?;
    let mut total_frames = 0usize;
    let mut blocks = 0usize;
    while blocks < packets {
        match decoder.next_block() {
            Some(samples) => {
                total_frames += samples.len() / 2;
                blocks += 1;
            }
            None => break,
        }
    }
    Ok(format!(
        "{blocks} 包 / {total_frames} 帧 / 元数据时长 {} ms",
        decoder.duration_ms
    ))
}

pub fn devices() -> Vec<AudioDevice> {
    let host = cpal::default_host();
    let mut list = Vec::new();
    if let Ok(outputs) = host.output_devices() {
        for (i, device) in outputs.enumerate() {
            let name = device
                .name()
                .unwrap_or_else(|_| format!("输出设备 {}", i + 1));
            list.push(AudioDevice {
                id: name.clone(),
                description: name,
            });
        }
    }
    list
}

/// 启动音频线程。返回的 Player 立即可用，命令会被排队。
pub fn spawn(event_tx: Sender<Event>) -> Player {
    let snap = Arc::new(Snapshot::new());
    let (tx, rx) = std::sync::mpsc::channel();

    let thread_snap = snap.clone();
    let builder = std::thread::Builder::new().name("audigo-audio".into());
    let spawned = builder.spawn(move || {
        let mut inner = Inner::new(thread_snap, rx, event_tx);
        loop {
            inner.drain_commands();
            inner.pump();
            std::thread::sleep(Duration::from_millis(4));
        }
    });

    if spawned.is_err() {
        if let Ok(mut guard) = snap.status.lock() {
            *guard = "error".into();
        }
        if let Ok(mut err) = snap.error.lock() {
            *err = Some("无法创建音频线程".into());
        }
    }

    Player {
        cmd: Mutex::new(tx),
        snap,
    }
}

struct Inner {
    snap: Arc<Snapshot>,
    rx: Receiver<Cmd>,
    events: Sender<Event>,
    stream: Option<cpal::Stream>,
    out_rate: u32,
    device_name: Option<String>,
    decoder: Option<TrackDecoder>,
    finished: bool,
}

impl Inner {
    fn new(snap: Arc<Snapshot>, rx: Receiver<Cmd>, events: Sender<Event>) -> Self {
        let mut inner = Self {
            snap,
            rx,
            events,
            stream: None,
            out_rate: 48_000,
            device_name: None,
            decoder: None,
            finished: false,
        };
        inner.ensure_stream();
        inner
    }

    fn set_status(&self, status: &str) {
        if let Ok(mut guard) = self.snap.status.lock() {
            *guard = status.to_string();
        }
    }

    fn fail(&self, message: String) {
        self.snap.playing.store(false, Ordering::Relaxed);
        self.set_status("error");
        if let Ok(mut err) = self.snap.error.lock() {
            *err = Some(message.clone());
        }
        let _ = self.events.send(Event::Error(message));
    }

    fn clear_error(&self) {
        if let Ok(mut err) = self.snap.error.lock() {
            *err = None;
        }
    }

    fn ensure_stream(&mut self) {
        if self.stream.is_some() {
            return;
        }
        match build_stream(&self.snap, self.device_name.as_deref()) {
            Ok((stream, rate)) => {
                self.out_rate = rate;
                self.snap.out_rate.store(rate, Ordering::Relaxed);
                self.stream = Some(stream);
            }
            Err(err) => {
                self.fail(format!("音频设备不可用: {err}"));
            }
        }
    }

    fn drain_commands(&mut self) {
        while let Ok(cmd) = self.rx.try_recv() {
            self.handle(cmd);
        }
    }

    fn handle(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Play {
                path,
                track_id,
                start_ms,
                duration_hint,
                cache,
            } => {
                self.ensure_stream();
                let opened = TrackDecoder::open(&path, self.out_rate, cache);
                match opened {
                    Ok(mut decoder) => {
                        if start_ms > 0 {
                            let _ = decoder.seek(start_ms);
                        }
                        let duration = if duration_hint > 0 {
                            duration_hint
                        } else {
                            decoder.duration_ms
                        };
                        if let Ok(mut buf) = self.snap.buf.lock() {
                            buf.clear();
                        }
                        self.snap.consumed.store(0, Ordering::Relaxed);
                        self.snap.base_ms.store(start_ms, Ordering::Relaxed);
                        self.snap
                            .duration_ms
                            .store(duration.max(0) as u64, Ordering::Relaxed);
                        self.snap.track_id.store(track_id, Ordering::Relaxed);
                        self.decoder = Some(decoder);
                        self.finished = false;
                        self.clear_error();
                        self.set_status("playing");
                        self.snap.playing.store(true, Ordering::Relaxed);
                    }
                    Err(err) => self.fail(format!("无法播放: {err}")),
                }
            }
            Cmd::Pause => {
                self.snap.playing.store(false, Ordering::Relaxed);
                self.set_status("paused");
            }
            Cmd::Resume => {
                if self.decoder.is_some() {
                    self.snap.playing.store(true, Ordering::Relaxed);
                    self.set_status("playing");
                }
            }
            Cmd::Seek { ms, reply } => {
                // 跳转前的位置：失败时回传它，让前端知道没跳成，把进度条拉回真实位置。
                let before = self.snap.position_ms();
                let landed = if let Some(decoder) = self.decoder.as_mut() {
                    match decoder.seek(ms) {
                        Ok(()) => {
                            if let Ok(mut buf) = self.snap.buf.lock() {
                                buf.clear();
                            }
                            self.snap.consumed.store(0, Ordering::Relaxed);
                            self.snap.base_ms.store(ms, Ordering::Relaxed);
                            self.finished = false;
                            ms as i64
                        }
                        Err(e) => {
                            // 跳转失败不能静默：通知前端真实位置，避免进度条卡在假位置。
                            crate::debugln!("[audio] 跳转失败: {e}");
                            before
                        }
                    }
                } else {
                    before
                };
                let _ = reply.send(landed);
            }
            Cmd::Volume(v) => {
                self.snap.volume.store(v.to_bits(), Ordering::Relaxed);
                if v > 0.0 {
                    self.snap.muted.store(false, Ordering::Relaxed);
                }
            }
            Cmd::Muted(muted) => {
                self.snap.muted.store(muted, Ordering::Relaxed);
            }
            Cmd::Device(name) => {
                self.stop_playback();
                self.device_name = name;
                self.stream = None;
                self.ensure_stream();
            }
            Cmd::Stop => {
                self.stop_playback();
            }
        }
    }

    fn stop_playback(&mut self) {
        self.snap.playing.store(false, Ordering::Relaxed);
        self.decoder = None;
        if let Ok(mut buf) = self.snap.buf.lock() {
            buf.clear();
        }
        self.snap.consumed.store(0, Ordering::Relaxed);
        self.snap.base_ms.store(0, Ordering::Relaxed);
        self.set_status("idle");
    }

    /// 解码补水：只在缓冲低于水位时补，最多一次补 4 个包，避免长时间占住线程。
    fn pump(&mut self) {
        if !self.snap.playing.load(Ordering::Relaxed) || self.finished {
            return;
        }
        let Some(decoder) = self.decoder.as_mut() else {
            return;
        };

        let mut decoded_packets = 0;
        loop {
            let buffered = self.snap.buf.lock().map(|b| b.len()).unwrap_or(0) / 2;
            if buffered >= BUFFER_LIMIT_FRAMES || decoded_packets >= 4 {
                break;
            }
            match decoder.next_block() {
                Some(samples) => {
                    if let Ok(mut buf) = self.snap.buf.lock() {
                        buf.extend(samples);
                    }
                    decoded_packets += 1;
                }
                None => {
                    self.finished = true;
                    if let Ok(mut buf) = self.snap.buf.lock() {
                        buf.clear();
                    }
                    self.snap.playing.store(false, Ordering::Relaxed);
                    self.snap.consumed.store(0, Ordering::Relaxed);
                    self.snap.base_ms.store(0, Ordering::Relaxed);
                    self.set_status("idle");
                    self.decoder = None;
                    let _ = self.events.send(Event::Ended);
                    break;
                }
            }
        }
    }
}

fn build_stream(snap: &Arc<Snapshot>, device_name: Option<&str>) -> Result<(cpal::Stream, u32)> {
    let host = cpal::default_host();
    let device = pick_device(&host, device_name)?;
    let supported = device
        .default_output_config()
        .map_err(|e| CoreError::Audio(format!("读取设备配置失败: {e}")))?;
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.config();
    let rate = config.sample_rate.0;

    let stream = match format {
        cpal::SampleFormat::F32 => build_typed::<f32>(&device, &config, snap),
        cpal::SampleFormat::I16 => build_typed::<i16>(&device, &config, snap),
        cpal::SampleFormat::U16 => build_typed::<u16>(&device, &config, snap),
        cpal::SampleFormat::I32 => build_typed::<i32>(&device, &config, snap),
        cpal::SampleFormat::F64 => build_typed::<f64>(&device, &config, snap),
        other => Err(CoreError::Audio(format!("不支持的输出格式: {other:?}"))),
    }?;

    stream
        .play()
        .map_err(|e| CoreError::Audio(format!("启动音频流失败: {e}")))?;
    Ok((stream, rate))
}

fn pick_device(host: &cpal::Host, name: Option<&str>) -> Result<cpal::Device> {
    if let Some(target) = name {
        if let Ok(list) = host.output_devices() {
            for device in list {
                if device.name().map(|n| n == target).unwrap_or(false) {
                    return Ok(device);
                }
            }
        }
    }
    host.default_output_device()
        .ok_or_else(|| CoreError::Audio("没有可用的音频输出设备".into()))
}

fn build_typed<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    snap: &Arc<Snapshot>,
) -> Result<cpal::Stream>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let data_snap = snap.clone();
    let err_snap = snap.clone();

    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                render::<T>(data, channels, &data_snap);
            },
            move |err| {
                if let Ok(mut slot) = err_snap.error.lock() {
                    *slot = Some(format!("音频流错误: {err}"));
                }
            },
            None,
        )
        .map_err(|e| CoreError::Audio(format!("创建音频流失败: {e}")))
}

fn render<T>(data: &mut [T], channels: usize, snap: &Snapshot)
where
    T: SizedSample + FromSample<f32>,
{
    if channels == 0 {
        return;
    }
    let frames = data.len() / channels;
    let volume = snap.volume();
    let playing = snap.playing.load(Ordering::Relaxed);

    let mut pulled: Vec<f32> = Vec::with_capacity(frames * 2);
    if playing {
        if let Ok(mut buf) = snap.buf.lock() {
            let available = buf.len() / 2;
            let take = frames.min(available);
            for _ in 0..take {
                pulled.push(buf.pop_front().unwrap_or(0.0));
                pulled.push(buf.pop_front().unwrap_or(0.0));
            }
            snap.consumed.fetch_add(take as u64, Ordering::Relaxed);
        }
    }

    for frame in 0..frames {
        let l = pulled.get(frame * 2).copied().unwrap_or(0.0) * volume;
        let r = pulled.get(frame * 2 + 1).copied().unwrap_or(0.0) * volume;
        let base = frame * channels;
        if channels == 1 {
            data[base] = T::from_sample((l + r) * 0.5);
        } else {
            data[base] = T::from_sample(l);
            data[base + 1] = T::from_sample(r);
            for ch in 2..channels {
                data[base + ch] = T::from_sample(0.0f32);
            }
        }
    }
}

/// 线性重采样到目标采样率，跨包保留相位，避免每个包边界爆音。
struct Resampler {
    step: f64,
    pos: f64,
    last: [f32; 2],
    primed: bool,
}

impl Resampler {
    fn new(src_rate: u32, dst_rate: u32) -> Self {
        let step = if dst_rate == 0 {
            1.0
        } else {
            src_rate as f64 / dst_rate as f64
        };
        Self {
            step,
            pos: 0.0,
            last: [0.0, 0.0],
            primed: false,
        }
    }

    fn reset(&mut self) {
        self.pos = 0.0;
        self.primed = false;
        self.last = [0.0, 0.0];
    }

    fn push(&mut self, current: [f32; 2], out: &mut Vec<f32>) {
        if !self.primed {
            self.last = current;
            self.primed = true;
            return;
        }
        while self.pos < 1.0 {
            let t = self.pos as f32;
            out.push(self.last[0] + (current[0] - self.last[0]) * t);
            out.push(self.last[1] + (current[1] - self.last[1]) * t);
            self.pos += self.step;
        }
        self.pos -= 1.0;
        self.last = current;
    }
}

struct TrackDecoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    resampler: Resampler,
    sample_buf: Option<SampleBuffer<f32>>,
    eof: bool,
    duration_ms: i64,
}

impl TrackDecoder {
    /// `source` 既可以是本地文件路径，也可以是 http(s) 地址。
    /// `cache` 只对 http(s) 生效，传 (临时文件, 完成后文件)。
    fn open(
        source: &str,
        out_rate: u32,
        cache: Option<(std::path::PathBuf, std::path::PathBuf)>,
    ) -> Result<Self> {
        let mut hint = Hint::new();
        let mss = if is_remote(source) {
            if let Some(ext) = url_extension(source) {
                hint.with_extension(&ext);
            }
            MediaSourceStream::new(
                Box::new(HttpMediaSource::new_with_cache(source, cache)?),
                Default::default(),
            )
        } else {
            let path = Path::new(source);
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                hint.with_extension(ext);
            }
            let file = File::open(path)?;
            MediaSourceStream::new(Box::new(file), Default::default())
        };

        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .map_err(|e| CoreError::Audio(format!("无法识别音频格式: {e}")))?;

        let format = probed.format;
        let track = format
            .default_track()
            .ok_or_else(|| CoreError::Audio("文件里没有可播放音轨".into()))?;
        let track_id = track.id;
        let params = track.codec_params.clone();

        let decoder = symphonia::default::get_codecs()
            .make(&params, &DecoderOptions::default())
            .map_err(|e| CoreError::Audio(format!("无法创建解码器: {e}")))?;

        let src_rate = params.sample_rate.unwrap_or(out_rate);
        let duration_ms = match (params.n_frames, params.sample_rate) {
            (Some(frames), Some(rate)) if rate > 0 => (frames * 1000 / rate as u64) as i64,
            _ => 0,
        };

        Ok(Self {
            format,
            decoder,
            track_id,
            resampler: Resampler::new(src_rate, out_rate),
            sample_buf: None,
            eof: false,
            duration_ms,
        })
    }

    fn seek(&mut self, ms: u64) -> Result<()> {
        let time = Time::new(ms / 1000, (ms % 1000) as f64 / 1000.0);
        self.format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|e| CoreError::Audio(format!("跳转失败: {e}")))?;
        self.decoder.reset();
        self.resampler.reset();
        self.eof = false;
        Ok(())
    }

    /// 解出下一块立体声 f32（已重采样到输出采样率）
    fn next_block(&mut self) -> Option<Vec<f32>> {
        if self.eof {
            return None;
        }
        loop {
            let packet = match self.format.next_packet() {
                Ok(packet) => packet,
                Err(SymError::IoError(err)) if err.kind() == std::io::ErrorKind::UnexpectedEof => {
                    self.eof = true;
                    return None;
                }
                Err(other) => {
                    crate::debugln!("[audio] next_packet 失败: {other:?}");
                    self.eof = true;
                    return None;
                }
            };
            // 单音轨容器里 packet/track id 可能对不上，直接解码即可；
            // 多轨（如带视频的 mp4）会走 DecodeError 分支被跳过。
            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = *decoded.spec();
                    let channels = spec.channels.count();
                    let capacity = decoded.capacity() as u64;
                    let need_new = self
                        .sample_buf
                        .as_ref()
                        .map(|b| b.capacity() < capacity as usize)
                        .unwrap_or(true);
                    if need_new {
                        self.sample_buf = Some(SampleBuffer::<f32>::new(capacity.max(1), spec));
                    }
                    let Some(sample_buf) = self.sample_buf.as_mut() else {
                        continue;
                    };
                    sample_buf.copy_interleaved_ref(decoded);
                    let samples = sample_buf.samples();
                    let frames = samples.len().checked_div(channels).unwrap_or(0);
                    let mut out: Vec<f32> = Vec::with_capacity(frames * 2);
                    for i in 0..frames {
                        let l = samples[i * channels];
                        let r = if channels >= 2 {
                            samples[i * channels + 1]
                        } else {
                            l
                        };
                        self.resampler.push([l, r], &mut out);
                    }
                    if out.is_empty() {
                        continue;
                    }
                    return Some(out);
                }
                Err(SymError::DecodeError(_)) => continue,
                Err(SymError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(other) => {
                    crate::debugln!("[audio] 解码失败: {other:?}");
                    self.eof = true;
                    return None;
                }
            }
        }
    }
}

fn is_remote(source: &str) -> bool {
    source.starts_with("http://") || source.starts_with("https://")
}

/// 从 URL 里取扩展名给 symphonia 提示格式（`.../x.flac?auth=...` → `flac`）。
fn url_extension(url: &str) -> Option<String> {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let name = path.rsplit('/').next().unwrap_or(path);
    let ext = name.rsplit_once('.')?.1;
    if ext.len() >= 2 && ext.len() <= 5 && ext.chars().all(|c| c.is_ascii_alphanumeric()) {
        Some(ext.to_ascii_lowercase())
    } else {
        None
    }
}
