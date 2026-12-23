# ext/browser/media

Pure-Terrane, Z3-verified browser audio, speech, capture, recording, and codec APIs (`Only: alloc, dom`)
lowered over `ext/browser/js`: WebAudio (`AudioContext`, `OscillatorNode`, `GainNode`, `AudioWorklet`),
Web Speech (TTS `SpeechSynthesis` and STT `SpeechRecognition`), screen sharing (`getDisplayMedia`),
device enumeration & camera/mic switching (`enumerateDevices`), `MediaRecorder` (direct raw `bytes`
chunks), and WebCodecs (`VideoEncoder`/`VideoDecoder`/`AudioEncoder`/`AudioDecoder`).

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `audio_ctx_new() -> int`
Constructs a WebAudio `AudioContext` (or `webkitAudioContext`) handle (`0` if unsupported).
- Unchecked: `browser WebAudio host FFI`

### `audio_ctx_resume(ctx: int, cb: ext/browser/js::TextCallback) -> bool`
Resumes a suspended `AudioContext`, delivering `"ok"` or `"err"` to `cb`.
- Unchecked: `browser WebAudio host FFI`

### `audio_ctx_close(ctx: int) -> unit`
Closes `AudioContext` handle `ctx` and drops the handle.
- Unchecked: `browser WebAudio host FFI`

### `audio_destination(ctx: int) -> int`
Returns the `ctx.destination` audio output node handle.
- Unchecked: `browser WebAudio host FFI`

### `audio_osc_new(ctx: int, wave_type: bytes, freq_hz: bytes) -> int`
Creates an `OscillatorNode` with waveform `wave_type` (`"sine"`, `"square"`, `"sawtooth"`, `"triangle"`)
and frequency `Number(freq_hz)`.
- Unchecked: `browser WebAudio host FFI`

### `audio_gain_new(ctx: int, gain_val: bytes) -> int`
Creates a `GainNode` with initial gain `Number(gain_val)`.
- Unchecked: `browser WebAudio host FFI`

### `audio_connect(src_node: int, dst_node: int) -> unit`
Connects audio graph node `src_node.connect(dst_node)`.
- Unchecked: `browser WebAudio host FFI`

### `audio_beep(ctx: int, wave_type: bytes, freq_hz: bytes, gain_val: bytes, dur_sec: bytes) -> bool`
Synthesizes and plays a short oscillator tone through a `GainNode` into `ctx.destination` for
`Number(dur_sec)` seconds.
- Unchecked: `browser WebAudio host FFI`

### `audio_worklet_add_module(ctx: int, module_url: bytes, cb: ext/browser/js::TextCallback) -> bool`
Loads an `AudioWorklet` processor module via `ctx.audioWorklet.addModule(module_url)`.
- Unchecked: `browser AudioWorklet host FFI`

### `audio_worklet_node(ctx: int, processor_name: bytes) -> int`
Constructs `new AudioWorkletNode(ctx, processor_name)` (`0` if unsupported).
- Unchecked: `browser AudioWorklet host FFI`

### `speech_speak(text: bytes, lang: bytes, rate: bytes, cb: ext/browser/js::TextCallback) -> bool`
Speaks `text` via `window.speechSynthesis.speak(...)`, delivering `"end"` or `"err"` to `cb`.
- Unchecked: `browser Web Speech TTS host FFI`

### `speech_cancel() -> unit`
Cancels queued and active `speechSynthesis` utterances.
- Unchecked: `browser Web Speech TTS host FFI`

### `speech_listen(lang: bytes, cb: ext/browser/js::TextCallback) -> int`
Starts Web Speech recognition (`SpeechRecognition` / `webkitSpeechRecognition`), delivering
recognized transcripts (or `"err:<code|msg>"`) to `cb`, and returns the live recognizer handle.
- Unchecked: `browser Web Speech STT host FFI`

### `speech_stop(rec: int) -> unit`
Stops an active `SpeechRecognition` handle and drops it.
- Unchecked: `browser Web Speech STT host FFI`

### `display_media_start(video_sel: bytes, audio: bool, cb: ext/browser/js::HandleCallback) -> bool`
Starts screen capture via `navigator.mediaDevices.getDisplayMedia`, optionally attaches to
`<video>` matching `video_sel`, and delivers the retained `MediaStream` handle (or `0`) to `cb`.
- Unchecked: `browser getDisplayMedia host FFI`

### `media_enumerate_devices(cb: ext/browser/js::TextCallback) -> bool`
Calls `navigator.mediaDevices.enumerateDevices()` and delivers newline-delimited
`kind|deviceId|label` lines to `cb`.
- Unchecked: `browser enumerateDevices host FFI`

### `media_start_device(video_sel: bytes, video_device_id: bytes, audio_device_id: bytes, cb: ext/browser/js::HandleCallback) -> bool`
Requests a specific camera and/or microphone by exact `deviceId` via `getUserMedia`, attaches
to `video_sel` if non-empty, and delivers the retained `MediaStream` handle (or `0`) to `cb`.
- Unchecked: `browser getUserMedia device selection host FFI`

### `stream_stop(stream: int) -> unit`
Stops every track on `MediaStream` handle `stream` and drops the handle.
- Unchecked: `browser MediaStream host FFI`

### `recorder_start(stream: int, mime_type: bytes, timeslice_ms: int, on_chunk: ext/browser/js::BytesCallback, on_stop: ext/browser/js::TextCallback) -> int`
Starts a `MediaRecorder` on `stream`, delivering raw encoded `bytes` chunks directly via
`ArrayBuffer` to `on_chunk` and `"stopped"` to `on_stop`, returning the live recorder handle.
- Unchecked: `browser MediaRecorder host FFI`

### `recorder_stop(rec: int) -> unit`
Stops a `MediaRecorder` handle and drops it.
- Unchecked: `browser MediaRecorder host FFI`

### `webcodecs_supported() -> bool`
Returns `true` iff `VideoEncoder` and `VideoDecoder` are exposed on `globalThis`.
- Unchecked: `browser WebCodecs host FFI`

### `video_encoder_new(on_chunk: ext/browser/js::HandleCallback, on_err: ext/browser/js::TextCallback) -> int`
Constructs a WebCodecs `VideoEncoder` delivering retained encoded chunk handles to `on_chunk`.
- Unchecked: `browser WebCodecs host FFI`

### `video_decoder_new(on_frame: ext/browser/js::HandleCallback, on_err: ext/browser/js::TextCallback) -> int`
Constructs a WebCodecs `VideoDecoder` delivering retained decoded frame handles to `on_frame`.
- Unchecked: `browser WebCodecs host FFI`

### `audio_encoder_new(on_chunk: ext/browser/js::HandleCallback, on_err: ext/browser/js::TextCallback) -> int`
Constructs a WebCodecs `AudioEncoder` delivering retained encoded chunk handles to `on_chunk`.
- Unchecked: `browser WebCodecs host FFI`

### `audio_decoder_new(on_data: ext/browser/js::HandleCallback, on_err: ext/browser/js::TextCallback) -> int`
Constructs a WebCodecs `AudioDecoder` delivering retained decoded audio handles to `on_data`.
- Unchecked: `browser WebCodecs host FFI`

### `codec_configure(codec: int, config_json: bytes) -> bool`
Configures a WebCodecs encoder/decoder handle using `JSON.parse(config_json)`.
- Unchecked: `browser WebCodecs host FFI`

### `codec_close(codec: int) -> unit`
Closes a WebCodecs encoder/decoder handle and drops it.
- Unchecked: `browser WebCodecs host FFI`
