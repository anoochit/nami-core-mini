---
name: multimodal-pipeline
description: Generate multimedia content (image sets, voiceover audio, music tracks, short video clips, assembled final videos) as an autonomous parallel pipeline - decompose scripts into scenes, batch-generate assets concurrently, add motion with reference images, mix narration and music onto video with ffmpeg, and report artifact names. Use when the user asks for videos, image sets, voiceovers, music, slideshows, or story-driven media.
tags: [media, video, image, tts, music, generation, pipeline, assembly]
---

# Multimodal Pipeline

Produce multimedia content (images, narration audio, background music, video) from a single topic or story using `generate_image`, `generate_tts`, `generate_music`, `generate_video`, and `assemble_audio_video` (requires `media.enabled: true` in nami.json).

## Execution Recipe (Turn by Turn)

To achieve maximum concurrency and avoid sequential timeouts, execute the pipeline across distinct turns:

### Turn 1: Script Decomposition & Asset Batching
1. Split the story into 3 to 5 focused scenes.
2. Select target aspect ratio: `"16:9"` (horizontal video/YouTube) or `"9:16"` (vertical shorts/reels/TikTok). Maintain this aspect ratio across all image and video tools.
3. For each scene, specify:
   - Visual prompt in English: subject + action + lighting/mood + camera angle (e.g. "static camera, wide shot").
   - Narration: one concise sentence (10-20 words).
4. **Batch all tool calls in a single response:**
   - Call `generate_image` for scenes 1 through N (with consistent `aspect_ratio`).
   - Call `generate_tts` for scenes 1 through N (with `text`, optional `voice_id` like Puck/Kore/Charon, and `emotion` like cheerful/dramatic).
   - Call `generate_music` for background music (returns a fixed ~30s clip; tune via `prompt` and `style`).
   *Because the media agent runs with parallel execution, all calls in this turn run concurrently.*

### Turn 2: Motion Synthesis (Video Clips)
1. Inspect the resulting image artifact names from Turn 1 (e.g. `run-<id>-image-1.png`).
2. For scenes requiring motion, call `generate_video` concurrently in a single response:
   - `prompt`: action and camera movement description.
   - `reference_image`: the artifact name of that scene's image (used as the first frame).
   - `aspect_ratio`: must match the images (`"16:9"` or `"9:16"` only).
   - `duration_seconds`: must be strictly `4`, `6`, or `8` (default 8).
   *Note: Video rendering takes 1-3 minutes per clip. Calling them concurrently in one turn prevents cumulative sequential waiting.*

### Turn 3: Multi-Scene Assembly
Combine the produced clips and audio into a unified MP4 via `assemble_audio_video`:
- `video`: comma-separated list of scene video artifacts in playback order (e.g. `"run-a-video-1.mp4, run-b-video-1.mp4, run-c-video-1.mp4"`).
- `audio`: comma-separated list of voiceover audio artifacts matching scene order (e.g. `"run-d-speech-1.wav, run-e-speech-1.wav, run-f-speech-1.wav"`).
- `music`: background music track artifact (e.g. `"run-g-music-1.mp3"`).
- `music_volume`: set between `0.2` and `0.3` to duck music under narration (`1.0` if music-only).
- `keep_video_audio`: set `false` unless original video clip audio should remain in the mix.
- `loop_video`: set `true` if working with a single video clip whose duration is shorter than the narration to prevent audio cutoff.
*The total video duration acts as the master clock by default. When loop_video is true, video loops indefinitely so the full audio duration is preserved.*

### Turn 4: Deliverables & Status Report
Present the deliverables back to the caller:
- List every final artifact name, version, file size, duration, and the local exported path under `media/` (e.g. `media/run-<id>-assembled-1.mp4`).
- Comply strictly with Nami's plain-text output policy (no markdown tables, backticks, bold, or bullet syntax in conversation replies).

## Critical Tool Constraints & Edge Cases

1. **Aspect Ratio Compatibility:**
   - `generate_video` accepts ONLY `"16:9"` or `"9:16"`. Never use `1:1`, `4:3`, or `21:9` for images intended as reference frames for video generation.
2. **Video Durations:**
   - `duration_seconds` in `generate_video` accepts ONLY `4`, `6`, or `8`. Any other integer causes a validation error.
3. **Assembly Inputs & Audio Duration:**
   - `assemble_audio_video` requires MP4 video clips. Image artifacts cannot be passed directly to the `video` parameter.
   - If audio/speech is longer than the single video clip, set `loop_video: true` so the video repeats to match the narration length instead of cutting off early.
4. **Context Cleanliness:**
   - Tools return artifact names and metadata. Never request, inspect, or paste raw binary bytes or base64 into conversation turns.
5. **Partial Failure Recovery:**
   - If an individual tool call fails (e.g. safety block or transient error), re-run only that specific failed scene with an adjusted prompt. Do not regenerate already successful assets.
