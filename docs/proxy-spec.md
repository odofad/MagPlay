# What a proxy must be, for MagPlay

A sheet for Magvault's encoder (its PLAN "Encoder profiles" and Phase 8's proxy changes), written by MagPlay on 24 December 2026 after M4's hardware test found the real proxies keep a keyframe every ten seconds, and **corrected the same day from Magvault's answer** (its `docs/magplay-answers.md` section I, decided as its D58): the displayed shape in V2 and V3, the range tag in V9, the audio split in A1, a repeated frame for a gap in V4 and V7, a keyframe every second in HQ too. Each rule says why MagPlay needs it, and how it is checked. `tests/proxy-check.py FILE` checks a file against every rule it can (one line per rule, `ok` or `FAIL`), with ffprobe alone; Magvault can run it on a proxy it just made, and so can a person on a proxy that plays badly. Most of this is what Magvault's `docs/magplay-answers.md` (Q1, Q2, D54) already plans; **new** marks what is not there yet.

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
| V1 | 320p: H.264 (High profile is fine), `yuv420p`, 8-bit. HQ: H.264, `yuv420p`, 8-bit, or HEVC Main, `yuv420p` (Main 10, `yuv420p10le`, is allowed and not planned): chosen for the project, not a fixed rule (owner, 26 December 2026). | What the decoder and the drawing are built and tested for. | codec and pixel format |
| V2 | 320p: height 320. HQ: the source's **displayed** size (1440×1080 with 4:3 pixels becomes 1920×1080). | The 320p target numbers (open, seek, CPU) are for this size. | height |
| V3 | Width and height even; **square pixels** (sample aspect 1:1) at the source's **displayed** shape: the width comes from the display aspect, `scale=w=round(dar*320/2)*2:h=320,setsar=1` (`dar` is the stored shape when pixels are square, so one line serves every source). `scale=-2:320` keeps the stored shape and `setsar=1` after it throws the stretch away: an HDV or XDCAM HD clip (1440×1080, 4:3 pixels, shown 16:9) would come out 426×320, a 4:3 picture (Magvault's correction 1). | MagPlay draws pixels square; a proxy at the stored shape would show squeezed. | `sample_aspect_ratio`; with `--source`, the proxy's shape against the source's displayed shape |
| V4 | The source's frame rate exactly, as a fraction (`30000/1001`, never 29.97), **constant**: `-r` at the rate recorded for the clip and `-fps_mode cfr` (without `-r`, a phone's near-30 fps clip came out as 864/29: Magvault's test), with a time base that holds it exactly (leave the MP4 timescale to ffmpeg, which picks one; never force `90000` or `1000`). Where the source has a gap (a dropout), the frame before it is repeated (D58). | Frame *N* is found at time *N*/fps and nowhere else (PLAN §3), and the sound stays in step after a dropout: a time base that rounds shifts every frame number after it. | the rate against the average rate; every packet's time step equal |
| V5 | Progressive. An interlaced source is made progressive **one frame per frame** (`bwdif=mode=send_frame`, `deinterlace_vaapi=mode=bob:rate=frame`): 50i becomes 25p with the same frame count. | The proxy's frame numbers are the source's. | `field_order` |
| V6 | **A keyframe every second, rounded up to whole frames** (`-g N` with *N* = 24, 25, 30, 50, 60 for 23.976, 25, 29.97, 50, 59.94), the first frame a keyframe. More keyframes (scene cuts) are fine; fewer are not. **Every keyframe an IDR frame, and closed GOPs**: x264's default; **x265's is not** (`-x265-params open-gop=0:keyint=N`); VAAPI's `-g N` with `idr_interval` 0. *New: closed GOPs for HEVC.* | A seek decodes from the keyframe at or before the frame: ten seconds of frames took 130 to 185 ms on the stick, one second takes under 20. Reverse decodes a GOP whole; a ten-second GOP at 320p is 250 frames held in memory, and the frames after an open-GOP keyframe decode wrong when the seek lands on it. | the packets' keyframe flags; closed GOPs are not checkable without decoding, so they are the encoder flag's job |
| V7 | A frame index with every frame (`nb_frames` set, equal to the packet count); the frame count is the source's for a source with a constant rate and no gaps. A gap is filled (V4), so a clip of 100 frames with five missing gives 105, and Magvault logs a WARN with both counts (D58). | `open` reads the count from the index (`opened` `frames`); Logging's frame numbers are the camera's where the camera dropped nothing, and the clock's where it did. | `nb_frames` against the packets |
| V8 | The video starts at time 0. | Frame 0 at 0. | `start_time` |
| V9 | Colour tags on every proxy: matrix, primaries and transfer as ffprobe reads them from the source, BT.709 when it has none (`-colorspace bt709 -color_primaries bt709 -color_trc bt709`); **the range is always limited, `-color_range tv`**, because the pixels are converted to limited range on the way to `yuv420p` (white stored as 255 is 235 in the proxy, whatever the tag; a `pc` tag copied from a full-range source would make MagPlay show it dull: Magvault's correction 2). Never graded: log footage stays log. | MagPlay converts by the tag (PLAN §3); untagged it assumes BT.709, which is right only because this rule says so. | the four tags set, the range `tv` |

## The sound

| | Rule | Why | Check |
|---|---|---|---|
| A1 | AAC-LC, **one mono stream per source channel**, stream by stream and channel by channel in the source's order, stereo split too, silent channels kept (D54), 48 kbit/s each. Split **by channel number**: `asplit=N` on the stream, then `pan=mono\|c0=cK` for channel *K*, which needs only the count ingest recorded. Not `channelsplit`: it needs a layout with a name, and 13 or 20 channels have none, so it stops (Magvault's correction 3; it checked 2 to 16 channels with a tone of its own on each, every tone in its own stream, and 13 and 20 encode too). | Flat channel *n* is the camera's CH*n*+1 (host guide §5); a layout label would be wrong on a camera. | every audio stream AAC with one channel |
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
  "[0:a:0]asplit=2[s0][s1];[s0]pan=mono|c0=c0[a0];[s1]pan=mono|c0=c1[a1]" \
  -map "[a0]" -map "[a1]" -map 0:a:1 \
  -vf "scale=w=round(dar*320/2)*2:h=320,setsar=1" -r "$RATE" -fps_mode cfr \
  -c:v libx264 -preset veryfast -crf 23 -pix_fmt yuv420p -g "$N" \
  -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv \
  -c:a aac -b:a 48k -map_metadata 0 ${TC:+-timecode "$TC"} -movflags +faststart "$OUT"
```

`$RATE` is the clip's rate as recorded at ingest (`25`, `30000/1001`), `$N` that rate rounded up, `$TC` the source's timecode or empty. The audio split is written per source stream from the channel count ingest recorded: `asplit=N`, then one `pan=mono|c0=cK` per channel (a mono stream is mapped as it is). An interlaced source adds `bwdif=mode=send_frame` before the scale; a source with colour tags keeps its matrix, primaries and transfer in place of the three `bt709`, and `-color_range tv` stays. On the GPU (`default-320p-gpu`): the same maps and audio, `scale_vaapi` at the displayed width (Magvault works it out from the stored size and the sample aspect, since `scale_vaapi` has no `dar`), `deinterlace_vaapi=mode=bob:rate=frame` first when interlaced, `-c:v h264_vaapi -rc_mode CQP -qp 26 -g "$N" -idr_interval 0`. HQ in HEVC (`hevc-hq`): `-c:v libx265 -preset medium -b:v 40M -x265-params open-gop=0` with `-g "$N"`; HQ in H.264: `-c:v libx264 -pix_fmt yuv420p` with `-g "$N"` (its GOPs are closed by default), at the profile's own bit rate; both with `scale=w=round(dar*ih/2)*2:h=ih,setsar=1` so an anamorphic source is stretched to its displayed width (1440×1080 becomes 1920×1080).

## What changes for Magvault

Against Phase 8's plan as written (Q1, D54), the sheet adds: closed GOPs for x265 (V6); `-r` and `-fps_mode cfr` (V4); the displayed shape with square pixels (V2, V3); the start timecode carried on purpose (T1); and a checker. Frame rate, aspect, channels and the one-frame-per-frame deinterlace are already Magvault's locked rules; a keyframe every second, colour tags and the mono streams are already planned.

**Magvault's owner decided (24 December 2026, D58):** every encode, 320p, HQ and custom, follows the sheet; a gap in the source is filled by repeating the frame before; the range tag is always `tv`; HQ keeps a keyframe every second too (its frames are the slowest to decode, so the short run matters most there); `tests/proxy-check.py` goes into Magvault's tests, run on a proxy of each CPU profile and by hand on the GPU's in a hardware test (serve does not run it after each encode); built now, ahead of the rest of Phase 8, and every mag encoded before it is encoded again once (D53).

## Checking a proxy

`tests/proxy-check.py [--type 320p|hq] [--source FILE] PROXY...` prints one line per rule. With `--source`, the proxy's shape is checked against the source's displayed shape (V3: a 1440×1080 source with 4:3 pixels must give 568×320, not 426×320), and the frame counts are compared (V7: equal for a source with no gaps; a difference is reported with both counts, not a failure, since Magvault logs it). `tests/proxy-check.sh` encodes a square-pixel and an anamorphic clip with the sheet's line and checks both, and checks that a proxy at the stored shape fails V3.
