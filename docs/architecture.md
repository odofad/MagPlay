# MagPlay architecture

A five-minute map of the code, and who owns what. As Magvault's `docs/architecture.md`. `PLAN.md` §3 has the design; the coding rulebook (§2) has the layout. Written 19 December 2026, at M0.1: most modules below do not exist yet. Each row is filled in by the step that builds it.

## The map

```
host ──stdin──▶ magplay (binary) ──Command──▶ magplay-core ──frames──▶ magplay-view ──▶ window (Wayland)
     ◀─stdout── protocol writer  ◀──Event────  player, decode,         ◀──keys────────
                                               clocks, audio ──▶ cpal ──▶ PipeWire
```

- **`magplay`** (binary): reads JSON Lines into `Command`s, writes `Event`s as JSON Lines. No player logic.
- **`magplay-core`** (library): opening, decoding, the frame cache, the clocks, sound, and the player state machine that applies `Command`s. No window. Runs headless in tests.
- **`magplay-view`** (library): the Wayland window, drawing (`wgpu`), the overlay, keys. Draws the frame it is given; keeps no playback state.

Threads (PLAN §3): decode, audio (the `cpal` callback), window (`winit`'s event loop), protocol. They talk through bounded channels of typed messages (coding rulebook §17).

## Owners: where each thing lives

Each thing below has one owner. Everyone else goes through what the "Others use" column names, and never around it. The "Check" column says what fails when someone does: a compliance measure (`tests/compliance.sh`), a test, or "review only" where nothing can count it yet.

A change that adds a thing with one owner adds its row here in the same commit, with a measure or a test when one can be written (coding rulebook §2). A change that moves an owner updates its row. The compliance script checks that this table and its baseline name the same measures (M0.2). Paths marked *(planned)* are filled in when their step is built.

| Thing | Owner | Others use | Check |
|---|---|---|---|
| Standard output (protocol lines) | The protocol writer, `Writer` in `magplay/src/protocol` | Send it an `Event` | Clippy `print_stdout`; measure `stdout_writers`; test `each_event_is_one_line`; the contract transcripts |
| Standard input (host lines) and the order of replies | The `host-lines` thread (`spawn_reader`, `parse`, at most `MAX_LINE` bytes a line) and the loop in `magplay/src/run.rs`: a command's events, then its `ok`; `bad_command` for a line that is not a command | `Player::apply` and `Player::tick`, never the player's fields | test `a_line_over_the_limit_is_dropped_whole_and_reading_goes_on`; test `lines_that_are_not_commands_are_bad_command`; test `a_commands_events_come_before_its_ok`; the contract transcripts (`tests/contract/run.sh`) |
| The protocol's vocabulary: commands, events, fields, error codes, key names | `magplay-core`: `command/` (`Request`, `Command`, `event::Event`, `key::Key`) and `error.rs` (`ErrorCode`) | The types and their `serde` names; `Command::validate` for ranges | measure `protocol_literals`; tests that every command and event of PLAN §4 reads and writes as the exact JSON |
| Error codes and exit codes | `ErrorCode` and `Error` in `magplay-core/src/error.rs`; exit codes in `magplay/src/main.rs` (0 after `quit` or when the host goes, 1 when MagPlay cannot start, 2 for an unknown switch; written into PLAN §4 at M4.5) | `ErrorCode`, never a message's text | measure `error_text_matches`; the contract transcripts, which mark `message` and match `code` |
| Log lines (stderr and the daily file) | `magplay-core/src/log.rs`, the one global sink (rulebook §23) | `log_info!`, `log_warn!`, `log_error!`, `log_debug!`: the module's name comes from `module_path!()` | Clippy `print_stderr`; measure `prints_in_libraries`; unit tests of the line format, escaping, daily files, pruning and the fallback |
| Frame ↔ time conversions | `magplay-core/src/time` (`Timeline`) | `FrameNumber`, `Pts`, `FrameRate`, `TimeBase`, and `Timeline`'s `pts_of`, `frame_nearest`, `frame_showing_at`, `seconds_of`, `frame_at_seconds` | review only for `f64` frame maths; unit tests at five rates, four time bases and four starts |
| The channel list (flat numbers, at most 16, `channels_total`) | `MediaInfo::channels` and `MediaInfo::opened` in `magplay-core/src/media`; `MAX_CHANNELS` | `Opened.audio`, `Opened.channels_total` | test `opened_lists_every_channel_of_every_stream_in_flat_order`; test `a_clip_with_more_than_16_channels_lists_the_first_16_and_says_how_many` |
| Opening a clip and reading what it holds | `magplay-core/src/media` (`probe`, `MediaInfo`); FFmpeg's unsafe calls in `media/sys.rs` | `media::probe`, and `MediaInfo::opened` for the event | tests of every fixture against its manifest, and of the broken files' codes |
| Decoding audio, one stream at a time, to `f32` at the device's rate | `magplay-core/src/media/audio.rs` (`AudioDecoder`, `AudioChunk`); every channel kept, planar, with the first sample's position at the device's rate | `AudioDecoder::open(path, info, stream, rate)` and `next_chunk` | test `every_channel_of_every_stream_carries_its_own_tone` (Goertzel, 48 and 44.1 kHz; a downmix fails it); test `the_stream_ends_once_and_its_samples_follow_on_without_gaps` |
| Decoding video, and frame numbers from time stamps | `magplay-core/src/media/decode.rs` (`VideoDecoder`, `spawn`, the `decode` thread) | `VideoFrame` and its `plane` accessor; never FFmpeg directly | tests that each frame's number is the number burnt into it, at every rate and keyframe spacing |
| Timecode, drop-frame included | `time/timecode` *(M3.5)* | Its parse and format | unit tests at every boundary |
| Clocks for playback | `magplay-core/src/clock.rs` (`Clock`; `MonotonicClock`; `ManualClock` for tests); the audio clock in `audio` *(M2.6)* | A `Clock` given to the player; `Timeline::pts_after` to turn its time into stream time | review only for `SystemTime` or `Instant` in playback; unit tests |
| What is heard: the mixer and the sound choice | `magplay-core/src/sound/mixer.rs` (`Mixer`, `SoundChoice`); the choice is the player's (`Player::sound`), kept across opens; `audio` and `Shift+M` change it; each side's channels at 1/√n | `Player::apply` with `audio`; `Mixer::set_choice`; `Mixer::push` and `mix_into` | test `mix_puts_every_chosen_channel_on_both_sides`; test `lr_goes_left_right_in_camera_order_whatever_order_is_asked`; test `one_channel_under_lr_plays_on_both_sides`; test `audio_is_kept_from_one_open_to_the_next_and_checked_against_the_clip` |
| The ring to the audio callback, and the sink | `magplay-core/src/sound`: `ring.rs` (`ring`, `Producer`, `Consumer`: one writer, one reader, atomics, no allocation after it is made), `AudioSink`, `NullAudioSink` | `Producer::push`; a sink's `played` and `underruns` | test `a_writer_and_a_reader_on_two_threads_agree`; test `the_callbacks_path_does_not_allocate` (a counting allocator) |
| From the frame due to the screen, and decode failures during playback | `magplay-core/src/player/feed.rs` (`FrameFeed`: frames in order from the `decode` thread, each handed out once; a failure kept until `take_failure`, sent by the loop as `Event::error_during_playback`; a stream that ends before the clip's last frame is one, said in a person's words), driven by the loop in `magplay/src/run` after every input and tick; `run::Screen` is the window or `NoScreen` | `FrameFeed::take_due` with the player's frame; `Screen::show` | test `at_1x_every_frame_is_shown_once_in_order_at_every_rate`; test `while_decoding_is_behind_nothing_earlier_than_the_frame_due_is_shown`; test `a_failure_mid_clip_is_passed_on_once_and_the_last_good_frame_stays`; test `a_decode_failure_mid_clip_goes_to_the_host_once_with_the_clip_and_the_frame`; test `a_file_that_ends_before_its_last_frame_is_said_in_a_persons_words`; `tests/view/sway.sh` (a clip opened by protocol shows its bars and plays to its end) |
| Player state | `magplay-core/src/player` (`Player`) | `Player::apply` with a `Command`, and `Player::tick`; nothing else changes the state (rulebook §13) | review only; headless tests on a `ManualClock` |
| Keys MagPlay owns, and their commands | The one key map, `magplay-view/src/keys.rs` (`command`), as `docs/key-command-parity.md`; built: `Space`, `f`, `Esc`, `Shift+M`; the state a value needs is `keys::Now`, which the window is told of (`Handle::set_muted`) | The `Command` it gives, sent to the player thread as `Input::Own` and answered like a line with no `id` | test `f_sets_full_screen_to_the_opposite_of_now`; test `esc_leaves_full_screen_only_while_full_screen`; test `keys_go_the_same_way_as_lines_with_no_ok`; one test per row as rows are built |
| Key names sent to the host | The key-name map in `magplay-view` *(M4.2)* | The names of PLAN §4 | test that every named key maps; the contract transcripts |
| The graphics adapter | `magplay-view/src/adapter.rs` (`choose`, `rank`, `drawing_of`); `WGPU_BACKEND` can hold it to one backend | The `Chosen` adapter, and its `backend` and `drawing` for `hello` | test `the_order_is_gpu_vulkan_gpu_gl_software_vulkan_software_gl`; test `a_real_gpu_on_gl_comes_before_software_vulkan`; test `an_8_bit_surface_is_chosen_over_a_float_one_vulkan_offers_first`; `tests/view/sway.sh` (software Vulkan and GL); real GPUs on the stick |
| Colour conversion, the picture's textures and the letterbox | `magplay-view`: the colour table `colour.rs` (`Conversion`), the shader `shaders/picture.wgsl`, and `picture.rs` (`PictureDrawer`, `letterbox`); textures made once per size and layout | `window::Handle::show` with a `VideoFrame` and the stream's `Colour` | test `every_bar_of_every_colour_fixture_comes_back_as_its_rgb`; test `the_shader_parses_and_validates`; `tests/view/sway.sh` reads the bars back from a screenshot on software Vulkan and GL; real GPUs on the stick |
| The window, its surface, the Wayland app id `magplay`, and the debug lines a test reads (`frame N on screen`, `surface …`, `key …`, `full screen …`; rulebook §9) | `magplay-view/src/window.rs` (`APP_ID`, `run`, `Handle`): the main thread's `winit` loop; present mode `Fifo`; the surface format by `adapter::surface_format` (8-bit, not sRGB, first); `no_display`, `no_gpu` | `window::run` with a callback for when it can draw; `Handle::close` | `tests/view/sway.sh` reads the app id and the present mode in a headless sway; transcript `no_wayland_session` |
| The audio callback | The device module in `magplay-core/src/audio` *(M2.5)* | The ring it reads | test with a counting allocator *(M2.3)*; review only for locks and logging |
| Mixing and the channel map | `audio/mix` *(M2.4)* | The `audio` command | headless tests by tone |
| The state file | One module in `magplay-view` *(M4.4)* | Its read and write | round-trip test |
| Reading a fixture's frame number, and its manifest (test support) | `magplay-core`: `blockcode.rs`, `fixture.rs` | `blockcode::read`, `fixture::Manifest`; never the index the code under test computed | tests on drawn codes and on every frame of the GOP-1 fixtures |
| `unsafe` code | The `sys` module of each crate | Its safe functions | measure `unsafe_outside_sys`; Clippy `undocumented_unsafe_blocks` |
| The crates and their licences | `Cargo.lock`, listed in `share/third-party.txt` | — | `tests/third-party.sh` in the fast suite |

## Checks with no single owner

The other compliance measures of coding rulebook §1 (`tests/compliance.sh --explain` says what each one counts):

- Sizes: measure `functions_over_60_lines`, measure `functions_over_100_lines`, measure `files_over_800_lines`.
- Errors: measure `unwrap_calls`, measure `ignored_results`, measure `read_errors_as_defaults`, measure `text_decisions` (rulebook §4's two rules from Magvault's audit; `text_decisions` does not yet count names: `docs/prompts/m1-stick-check.md`, the test session's answers).
- Style and state: measure `bool_parameters`, measure `global_statics`, measure `unexplained_suppressions`.
- Docs and tests: measure `modules_without_docs`, measure `modules_without_unit_tests`, measure `fixed_sleeps_in_tests`.
