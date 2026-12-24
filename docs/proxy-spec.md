# What a proxy must be, for MagPlay

A sheet for Magvault's encoder (its PLAN "Encoder profiles" and Phase 8's proxy changes), written by MagPlay on 24 December 2026 after M4's hardware test found the real proxies keep a keyframe every ten seconds. Each rule says why MagPlay needs it, and how it is checked. `tests/proxy-check.py FILE` checks a file against every rule it can (one line per rule, `ok` or `FAIL`), with ffprobe alone; Magvault can run it on a proxy it just made, and so can a person on a proxy that plays badly. Most of this is what Magvault's `docs/magplay-answers.md` (Q1, Q2, D54) already plans; **new** marks what is not there yet.

The rule is the contract; the ffmpeg arguments are one way to meet it, lifted from the fixtures' script (`fixtures/make.py`) and checked by `tests/proxy-check.sh`, which encodes a clip with them and runs the checker on the result.

## The container

| | Rule | Why | Check |
|---|---|---|---|
| C1 | MP4. | What MagPlay's tests and the outside readers (D36) open. | `format_name` has `mp4` |
| C2 | `moov` before `mdat` (`-movflags +faststart`). | A proxy opened over the network or from a cache that is still filling shows its first frame without reading to the end; MagPlay reads the index at `open`. | the first top-level boxes |
| C3 | One video stream, first; then the audio streams; a `tmcd` timecode track is allowed and nothing else. | MagPlay takes the first video stream and every audio stream in order. | the streams' kinds |

## The picture

| | Rule | Why | Check |
|---|---|---|---|
| V1 | 320p: H.264 (High profile is fine), `yuv420p`, 8-bit. HQ: HEVC Main or Main 10, `yuv420p` or `yuv420p10le`. | What the decoder and the drawing are built and tested for. | codec and pixel format |
| V2 | 320p: height 320. HQ: the source's size. | The 320p target numbers (open, seek, CPU) are for this size. | height |
| V3 | Width and height even; **square pixels** (sample aspect 1:1): an anamorphic source is stretched to its display aspect when it is scaled (`scale=-2:320,setsar=1`). *New: the sheet says `setsar=1`.* | MagPlay draws pixels square; a proxy that keeps the source's sample aspect would show squeezed. | `sample_aspect_ratio` |
| V4 | The source's frame rate exactly, as a fraction (`30000/1001`, never 29.97), **constant** (`-fps_mode cfr`), with a time base that holds it exactly (leave the MP4 timescale to ffmpeg, which picks one; never force `90000` or `1000`). *New: `cfr` is said.* | Frame *N* is found at time *N*/fps and nowhere else (PLAN §3): a dropped or repeated frame, or a time base that rounds, shifts every frame number after it. | the rate against the average rate; every packet's time step equal |
| V5 | Progressive. An interlaced source is made progressive **one frame per frame** (`bwdif=mode=send_frame`, `deinterlace_vaapi=mode=bob:rate=frame`): 50i becomes 25p with the same frame count. | The proxy's frame numbers are the source's. | `field_order` |
| V6 | **A keyframe every second, rounded up to whole frames** (`-g N` with *N* = 24, 25, 30, 50, 60 for 23.976, 25, 29.97, 50, 59.94), the first frame a keyframe. More keyframes (scene cuts) are fine; fewer are not. **Every keyframe an IDR frame, and closed GOPs**: x264's default; **x265's is not** (`-x265-params open-gop=0:keyint=N`); VAAPI's `-g N` with `idr_interval` 0. *New: closed GOPs for HEVC.* | A seek decodes from the keyframe at or before the frame: ten seconds of frames took 130 to 185 ms on the stick, one second takes under 20. Reverse decodes a GOP whole; a ten-second GOP at 320p is 250 frames held in memory, and the frames after an open-GOP keyframe decode wrong when the seek lands on it. | the packets' keyframe flags; closed GOPs are not checkable without decoding, so they are the encoder flag's job |
| V7 | A frame index with every frame (`nb_frames` set, equal to the packet count); the frame count is the source's. | `open` reads the count from the index (`opened` `frames`); Logging's frame numbers must be the camera's. | `nb_frames` against the packets |
| V8 | The video starts at time 0. | Frame 0 at 0. | `start_time` |
| V9 | Colour tags on every proxy: matrix, primaries, transfer and range as ffprobe reads them from the source, and **BT.709 limited range when the source has none** (`-colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv`). Never graded: log footage stays log. | MagPlay converts by the tag (PLAN §3); untagged it assumes BT.709, which is right only because this rule says so. | the four tags set |

## The sound

| | Rule | Why | Check |
|---|---|---|---|
| A1 | AAC-LC, **one mono stream per source channel**, stream by stream and channel by channel in the source's order, stereo split too, silent channels kept (D54; `channelsplit` per source stream, 48 kbit/s each). | Flat channel *n* is the camera's CH*n*+1 (host guide §5); a layout label would be wrong on a camera. | every audio stream AAC with one channel |
| A2 | One sample rate for every stream, the source's (48 kHz on cameras). | One clock for the mix. | the rates |
| A3 | Every audio stream starts within a frame of 0, together with the video; the AAC encoder's delay goes in the edit list as ffmpeg writes it (`-avoid_negative_ts make_zero` is not needed and would shift it). | Sound within a frame of the picture is M2's target; MagPlay trusts the streams' times. | `start_time` |
| A4 | Each audio stream as long as the video, within two frames. | A stream that ends early goes silent; one that runs on is cut. | durations |

## The timecode and metadata

| | Rule | Why | Check |
|---|---|---|---|
| T1 | When the source has a start timecode (ffprobe: the format's or a stream's `timecode` tag, or a `tmcd` track's), write it (`-timecode HH:MM:SS:FF`, `;` before the frames when drop-frame), so the proxy carries a `timecode` stream tag. When the source has none, write none. *New: today it is carried only when ffmpeg happens to.* | MagPlay shows the file's timecode when it has one (host guide §3); Magvault sends no `start_tc` (Q2). | reported, not a failure |
| T2 | `-map_metadata 0`: the source's global tags come across. | Harmless, and a later reader may want them. | — |

## The lines, as Magvault's profiles would say them

320p on the CPU (profile `default-320p`), for a 25 fps source with one stereo and one mono stream:

```sh proxy-320p
ffmpeg -y -i "$IN" \
  -map 0:v:0 -filter_complex \
  "[0:a:0]channelsplit=channel_layout=stereo[l][r];[l]aformat=channel_layouts=mono[a0];[r]aformat=channel_layouts=mono[a1]" \
  -map "[a0]" -map "[a1]" -map 0:a:1 \
  -vf "scale=-2:320,setsar=1" -fps_mode cfr \
  -c:v libx264 -preset veryfast -crf 23 -pix_fmt yuv420p -g "$N" \
  -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv \
  -c:a aac -b:a 48k -map_metadata 0 ${TC:+-timecode "$TC"} -movflags +faststart "$OUT"
```

`$N` is the frame rate rounded up, `$TC` the source's timecode or empty, and the `channelsplit` filter is written per source stream from the channel counts ingest recorded (a mono stream is mapped as it is). The `aformat=channel_layouts=mono` after each split output is needed: `channelsplit` labels each output with its source channel (`FL`, `FR`), and the AAC encoder refuses a one-channel stream so labelled (found writing this sheet). An interlaced source adds `bwdif=mode=send_frame` before the scale; a source with colour tags keeps them in place of the `bt709` four. On the GPU (`default-320p-gpu`): the same maps and audio, `-vf "scale_vaapi=w=-2:h=320"` (with `deinterlace_vaapi=mode=bob:rate=frame` first when interlaced), `-c:v h264_vaapi -rc_mode CQP -qp 26 -g "$N" -idr_interval 0`. HQ (`hevc-hq`): `-c:v libx265 -preset medium -b:v 40M -x265-params "open-gop=0:keyint=$N"`, no scale, `setsar=1` only.

## What changes for Magvault

Against Phase 8's plan as written (Q1, D54), the sheet adds: closed GOPs for x265 (V6); `-fps_mode cfr` (V4); `setsar=1` (V3); the start timecode carried on purpose (T1); and a checker Magvault can run after each encode, or its test can run on one proxy of each profile. Frame rate, aspect, channels and the one-frame-per-frame deinterlace are already Magvault's locked rules; a keyframe every second, colour tags and the mono streams are already planned. Every 320p proxy is re-encoded once with the change (D53).

Open for Magvault's owner: whether `tests/proxy-check.py` goes into Magvault's own tests (it needs only Python 3 and ffprobe), and whether an HQ profile keeps a keyframe every second (a 40 Mbit/s HEVC at 1080p costs little for it) or every two.
