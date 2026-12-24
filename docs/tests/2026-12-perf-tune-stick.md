# Performance tune run on the roaming stick, 24 December 2026

Not a pass/fail test: where MagPlay's CPU goes on real hardware, and what each change would buy. Prompt `docs/prompts/perf-tune-stick.md`. Tested commit `b4eba2a`, release binary sha256 `95507e1dc7ed728d…`. Same machine and screen as the M4 rounds (`docs/tests/2026-12-m4-stick.md`: Dell OptiPlex 3060, i5-8500 with six cores, Intel UHD 630, Mesa 26.2.4, one 1920×1080 screen, sway 1.11, PipeWire 1.6.2). Run open 18:47 UTC (`tests/run.sh full`) to 19:24 UTC; measurements 19:05 to 19:24. Nothing was changed on the stick.

Before: `tests/run.sh full` PASS (1014 s, the package included); `DRAWING=gpu tests/view/sway.sh` PASS.

How: CPU is the process's user plus system time from `/proc/PID/stat` over 30 s, in % of one core, with sound playing, looping, and no `--debug` unless stated. `perf` 7.0.14 with `kernel.perf_event_paranoid=1`, event `cycles` (so time spent sleeping is not sampled), `--call-graph dwarf -F 999`, 20 s; the binary as built, not rebuilt with frame pointers. Kernel symbols show only as `[unknown]` addresses with a `[k]` mark (`kptr_restrict` is 1), so the kernel's share is known but not its functions. The raw `perf report` outputs and the tables are in `docs/tests/assets/2026-12-perf-tune-stick/`.

## 1. Proxies

Four proxies made to `docs/proxy-spec.md` (Magvault's D58) are on the stick in `~/d58_proxies`: `d58_320p_25fps_q49.mp4` (568×320, 25 fps, 406 s, a keyframe every 25 frames, two mono AAC streams), `d58_320p_50fps_FS7_A019C001.mp4` (50 fps, 6 s, eight mono streams, timecode 13:38:10:10), `d58_320p_50fps_VG20_00000.mp4` (50 fps, 6 s) and `d58_hq_25fps_q49.mp4` (HEVC 1920×1080, 2 GB). `tests/proxy-check.py` (the repo's copy; the copy beside the proxies is older) says `ok` on every rule for all four (`proxy-check.txt`). One output:

```
ok   C1   d58_320p_25fps_q49.mp4: container mov,mp4,m4a,3gp,3g2,mj2
ok   C2   d58_320p_25fps_q49.mp4: boxes ftyp moov free mdat
ok   C3   d58_320p_25fps_q49.mp4: 1 video, 2 audio, 0 other streams; first is video
ok   V1   d58_320p_25fps_q49.mp4: h264 yuv420p
ok   V2   d58_320p_25fps_q49.mp4: 568x320
ok   V3   d58_320p_25fps_q49.mp4: 568x320, sample aspect 1:1
ok   V4   d58_320p_25fps_q49.mp4: rate 25 (average 25), time base 1/12800: 512 units a frame
ok   V5   d58_320p_25fps_q49.mp4: field order progressive
ok   V6   d58_320p_25fps_q49.mp4: longest run between keyframes 25 frames, allowed 25
ok   V4b  d58_320p_25fps_q49.mp4: frame times step by [512] (one is constant frame rate)
ok   V7   d58_320p_25fps_q49.mp4: 10160 frames in the index, 10160 packets
ok   V8   d58_320p_25fps_q49.mp4: video starts at 0 s
ok   V9   d58_320p_25fps_q49.mp4: space bt709 primaries bt709 transfer bt709 range tv
ok   A1   d58_320p_25fps_q49.mp4: 2 mono AAC streams
ok   A2   d58_320p_25fps_q49.mp4: sample rate 48000
ok   A3   d58_320p_25fps_q49.mp4: audio starts at 0, 0 s
ok   A4   d58_320p_25fps_q49.mp4: video 406.4 s, audio 406.357, 406.357 s
ok   T1   d58_320p_25fps_q49.mp4: no timecode tag (the source had none, or it was not carried)
```

## 2. Where the window's thread spends its time (Vulkan)

`5994-g60.mp4` looping at 1× in a 640×360 floating window, Vulkan, 20 s.

By thread (`threads-by-profile.txt`; 999 samples a second is one core busy):

| Thread | overlay hidden | overlay shown | GL, hidden |
|---|---|---|---|
| The decoder: `av:h264:df0`…`df6` (seven) | 13.3 % of a core (44 % of samples) | 12.2 % | 12.9 % |
| `magplay`, the window's thread | **9.7 %** (32 %) | **11.0 %** (36 %) | 10.3 % |
| `sound` | 2.2 % | 2.2 % | 2.1 % |
| `player` | 1.6 % | 1.9 % | 1.4 % |
| `cpal_alsa_out` and `data-loop.0` (the sound output, PipeWire's ALSA plugin) | 2.0 % | 2.0 % | 2.0 % |
| `decode` (ours, around FFmpeg) | 1.2 % | 1.1 % | 1.1 % |
| All | 29.9 % | 30.3 % | 29.7 % |

The window's thread is 9.7 % of a core at 59.94 fps, so **about 1.6 ms of CPU a frame**, in line with the cloud session's estimate.

The window's thread by library, % of its own samples (`vk-shares.txt`, from `vk-off.comm-dso.txt` and `vk-on.comm-dso.txt`):

| | hidden | shown |
|---|---|---|
| The kernel (`[unknown]`, `[k]`) | 33.7 % | 33.8 % |
| `libvulkan_intel.so` (anv) | 24.0 % | 23.8 % |
| `magplay` (ours, and wgpu, winit, calloop linked in) | 20.2 % | 22.2 % |
| `libc.so.6` | 18.5 % | 17.9 % |
| `libwayland-client` | 2.8 % | 1.5 % |

Inclusive shares, % of the window thread's samples (dwarf unwinding lost the top of some stacks, so these add up to less than the whole):

| What | hidden | shown | Reading |
|---|---|---|---|
| `wgpu_core::device::queue::Queue::submit` | **23.8 %** | 18.6 % | the frame's submission |
| `ioctl` (every caller: submit, present, acquire) | 20.7 % | 18.3 % | into the i915 driver; under it the kernel's third of the thread |
| `Device::maintain`, under submit | **8.2 %** | 5.4 % | freeing the last frame's encoder: `drop_in_place<EncoderInFlight>` → `DynCommandEncoder::reset_all` → anv → **libc `memset`** (`rep stosb` at libc+0x198713, the thread's top user-space symbol at 7 %) |
| `present_with_damage` (`vkQueuePresentKHR`) | **14.3 %** | 11.3 % | the swapchain |
| `get_current_texture` (`vkAcquireNextImageKHR`) | 8.0 % | 6.7 % | the swapchain |
| `magplay_view::picture::PictureDrawer::upload` | **12.1 %** | 9.0 % | the three planes |
| … `Queue::write_texture` under it | 8.2 % | 8.2 % | |
| … `StagingBuffer::new` under it | 2.1 % | 2.1 % | a staging buffer allocated for each upload |
| `encode_render_pass` | 9.6 % | 9.3 % | |
| `calloop::loop_logic::EventLoop::dispatch` (the event loop) | 14.6 % | 12.6 % | |
| … `calloop::sys::Poll::poll` under it | 7.9 % | 8.6 % | |
| `wl_display_read_events` | 3.2 % | 1.5 % | |
| `magplay_view::overlay::OverlayDrawer::draw` | — | **5.1 %** | |
| … `Typesetter::block` under it | — | 2.2 % | was 29 % of all samples in M4's first round and 8.8 % in the second; now 0.8 % of all samples |
| the meters | — | 1.4 % | |
| `malloc` (self) | 2.0 % | 1.9 % | small |

What this says:
- **The swapchain is not a spin.** With `cycles` as the event, a wait for the display is not sampled. `present` and `acquire` together are 22 % of the thread; the kernel time is real work under `ioctl`, not a busy wait in user space.
- **Each frame does the same four things at about equal cost:** submit (with its kernel work), present and acquire, the upload, and encoding the render pass. No one of them is most of it.
- **Two costs look avoidable:** freeing and resetting a command encoder every frame (8 %, nearly all a `memset` in anv), and a new staging buffer for every upload (2 %; `write_texture` as a whole is 8 %). Keeping one encoder or command pool and one staging buffer would save about a tenth of the thread, perhaps 1 point of a core at 59.94 fps.
- The overlay is 5 % of the thread when shown; in total CPU it costs 0.5 points at 25 fps and 2 points at 59.94 (§5.3).

## 3. GL

The same, `WGPU_BACKEND=gl`, overlay hidden (`gl-off.comm-dso.txt`): the window's thread 10.3 % of a core (Vulkan 9.7 %). By library, % of the thread: the kernel 36 %, `libgallium` (iris) 26 %, `magplay` 17 %, libc 13 %, EGL and GL dispatch 5 %, libwayland 1.5 %. **The same places as Vulkan**, with Mesa's GL driver where anv was.

## 4. Frame threading

`MAGPLAY_DECODE_THREADS`, Vulkan, overlay hidden, 640×360 floating (`threads.txt`):

| | `=1` | `=2` | unset (six cores) |
|---|---|---|---|
| CPU at 1×, the D58 25 fps proxy, 30 s | 15.1 % | 15.8 % | 15.8 % |
| CPU at 1×, `5994-g60.mp4` (59.94) | 25.7 % | 26.8 % | 27.2 % |
| CPU at 1×, the D58 50 fps proxy (VG20) | 18.0 % | 19.8 % | 19.6 % |
| Seek, worst of five (249, 120, 299, 10, 200), the D58 proxy | **30 ms** [37, 30, 30] | 39 ms [42, 39, 28] | 32 ms [31, 36, 32] |
| Seek, worst of five at the ends of GOPs (24, 1249, 5024, 7774, 10149), the D58 proxy | **44 ms** [46, 44, 33] | 30 ms [31, 30, 30] | 33 ms [41, 33, 25] |
| Seek, worst of five, `25-g250.mp4` (ten-second GOP), for comparison | 126 ms | 81 ms | 53 ms |
| Reverse at −2× for 10 s on the D58 proxy from 9000: pace | 2.00× | 2.00× | 2.00× |
| … holds of 150 ms or more in the 10 s | 6 (150 to 177 ms) | 11 (159 to 181 ms) | 7 (150 to 169 ms) |

- **On a one-second GOP the seek target (100 ms) holds on one thread**, with room: 30 to 44 ms.
- **Threads cost little at 1×:** 0.7 points at 25 fps, 1.5 points at 59.94, 1.6 at 50, against one thread. They buy 126 → 53 ms only on a ten-second GOP, which D58's proxies do not have.
- Frames shown a second in reverse cannot be counted exactly: the log says `frame N on screen` about eight times a second, not for every frame. The pace is exact (2.00×), and the holds are where the picture waits for the previous GOP's decode, about every 25 frames, 150 to 180 ms each (four to five frames at 25 fps), the same with any number of threads.

## 5. Small things

D58 25 fps proxy and `5994-g60.mp4`, 30 s each, Vulkan, overlay hidden unless stated (`small.txt`). Baseline (§4, unset): 15.8 % and 27.2 %.

| | 25 fps proxy | 59.94 fixture |
|---|---|---|
| 1. `--debug` on, 640×360 | 15.7 % | 27.5 % |
| 2. Window 160×90 | 15.9 % | 27.1 % |
| … 640×360 | 15.7 % | 27.0 % |
| … 1280×720 | 15.8 % | 27.3 % |
| … full screen 1920×1080 | 15.9 % | 27.1 % |
| 3. Overlay shown, 640×360 | 16.2 % | 29.2 % |
| 4. Paused, overlay shown | 1.5 % | |

- The log costs nothing measurable; nor does the window's size (the scaling is the GPU's).
- The overlay costs 0.5 points at 25 fps and 2 points at 59.94.
- Paused stays at 1.5 %.

Why the real proxy costs more than the fixture at 25 fps (15.8 % against 9.5 % for `25-g25.mp4` in M4's second round): `perf` by thread, 20 s each, overlay hidden. The decoder's threads are **7.6 % of a core on the proxy against 1.3 % on the fixture**; the sound threads 4.9 % against 4.3 % (two mono streams mixed); the window's thread 4.0 % against 3.7 %. The difference is decoding real footage, not MagPlay.

## The three biggest costs, in order

At 59.94 fps with the overlay hidden, 27 to 30 % of a core:

1. **Decoding the video**, 13 % of a core at 59.94 (FFmpeg's threads), and at 25 fps on a real proxy the largest share too (7.6 % of 15.8 %). FFmpeg's own work; frame threading adds 0.7 to 1.5 points at 1×.
2. **The window's thread presenting each frame**, 9.7 % of a core at 59.94 (1.6 ms a frame), 4 % at 25. Spread over submit with its kernel work (24 %), present and acquire (22 %), the event loop (15 %), the upload (12 %) and encoding the pass (10 %). The avoidable parts are the encoder reset's `memset` in anv every frame (8 %) and a new staging buffer for every upload (2 %).
3. **Sound**, about 4 % of a core: the mixer thread (2.2 %), and the output through cpal, ALSA and PipeWire's plugin (2 %).

The overlay (0.5 to 2 points), the log and the window's size are not in the top three.
