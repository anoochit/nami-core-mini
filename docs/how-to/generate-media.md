# How-to: Generate Media

Produce images, narration, music, video clips, and an assembled MP4 from one topic.

## Prerequisites

1. `"media": { "enabled": true }` in `nami.json` (the shipped file already has this).
2. `GOOGLE_API_KEY` set in `.env` — required for image, TTS, music, and video. The placeholder
   `your_gemini_api_key_here` is rejected.
3. `ffmpeg` on `PATH` — required only for `output_format: "mp3"` and for
   `assemble_audio_video`. Verify with `ffmpeg -version`.

## Run the pipeline

The fastest path is the built-in shortcut, which delegates to the `media` sub-agent:

```text
/media A 30-second explainer about ownership in Rust
```

Or ask conversationally — the root agent transfers to the `media` specialist on its own:

```text
Make three scenes about a lighthouse keeper: images, narration, music, and a short video
```

The `media` sub-agent follows `.skills/multimodal-pipeline`:

1. **Decompose** the topic into 3–6 scenes; each scene gets a visual prompt and a one-sentence
   narration.
2. **Batch generation** — call `generate_image` and `generate_tts` for every scene, plus one
   `generate_music`, in a single response. All of these tools are concurrency-safe, so they run in
   parallel.
3. **Motion** — for scenes that need movement, call `generate_video` with
   `reference_image` set to the *artifact name* of that scene's image; the image becomes the first
   frame. Several `generate_video` calls in one response render in parallel.
4. **Assembly** — `assemble_audio_video` with the video, narration, and music artifacts.
5. **Report** — return artifact names and metadata only, never bytes.

A single tool call is also available directly to any sub-agent whose `tools` array contains
`"media"`.

## Tool parameters

### `generate_image`

| Parameter | Required | Notes |
| --------- | -------- | ----- |
| `prompt` | yes | Non-empty after trimming. |
| `aspect_ratio` | no | `1:1`, `2:3`, `3:2`, `3:4`, `4:3`, `4:5`, `5:4`, `9:16`, `16:9`, `21:9`. |
| `style_preset` | no | Appended to the prompt (Gemini image has no native style parameter). |

### `generate_tts`

| Parameter | Required | Notes |
| --------- | -------- | ----- |
| `text` | yes | Keep clips to 1–3 sentences so scene audio stays in sync. |
| `voice_id` | no | Defaults to `media.tts_voice` (`Kore`). |
| `emotion` | no | Passed via `systemInstruction` so the delivery tone is styled without the model speaking instructions aloud. |
| `output_format` | no | `wav` (default) or `mp3` (requires ffmpeg). |

### `generate_music`

| Parameter | Required | Notes |
| --------- | -------- | ----- |
| `prompt` | yes | Describe the track. |
| `style` | no | Appended as `Style: ...`. |

The clip is always ~30 seconds; the API rejects duration parameters.

### `generate_video`

| Parameter | Required | Notes |
| --------- | -------- | ----- |
| `prompt` | yes | Scene description. |
| `duration_seconds` | no | `4`, `6`, or `8` (whitelist). Prompt hint only. |
| `aspect_ratio` | no | `16:9` or `9:16`. Prompt hint only. |
| `reference_image` | no | Artifact name of a stored image, or a workspace path (`.png`, `.jpg`, `.jpeg`, `.webp`). |

Renders take minutes. The tool reports progress and honours cancellation; the deadline is
`media.timeout_secs` (600 s by default).

### `assemble_audio_video`

| Parameter | Required | Notes |
| --------- | -------- | ----- |
| `video` | yes | Artifact name, workspace path, or **comma-separated list of video clips to concatenate in sequence** (e.g. `"run-1-video-1.mp4, run-1-video-2.mp4"`). |
| `audio` | no | Narration (output of `generate_tts`), or **comma-separated list of voiceover clips to concatenate in sequence**. |
| `music` | no | Background track (output of `generate_music`). |
| `music_volume` | no | `0.0`–`1.0`; defaults to `0.3` when mixed, `1.0` for music only. |
| `keep_video_audio` | no | Default `false`; keeps the source video's own audio track. |
| `loop_video` | no | Default `false` (alias `loop`). When `true`, loops the video track indefinitely until audio ends, preventing narration from being cut short. |

At least one of `audio`, `music`, or `keep_video_audio: true` is required. When multiple videos are provided, ffmpeg concatenates them in order without re-encoding (`-c copy`). By default, the combined video length is the master: audio is padded or trimmed to match. When `loop_video: true` is specified, the video loops repeatedly via `-stream_loop -1` until the audio track finishes. Outputs are saved as artifacts and automatically exported to `./media/` for instant viewing.

## Reading the results

Every successful call returns:

```json
{
  "status": "ok",
  "model": "gemini-3.1-flash-image",
  "manifest": "run-3f2a9c11-manifest.json",
  "outputs": [
    { "artifact": "run-3f2a9c11-image-1.png", "version": 1, "mime_type": "image/png", "bytes": 482113 }
  ],
  "duration_ms": 4210
}
```

Retrieve the bytes through the artifact API:

```bash
curl "http://127.0.0.1:8080/api/sessions/nami/user/<session_id>/artifacts/run-3f2a9c11-image-1.png"
```

or inspect the run record with `/artifact view run-3f2a9c11-manifest.json` in the REPL.

## Troubleshooting

| Symptom | Cause and fix |
| ------- | ------------- |
| `GOOGLE_API_KEY not set — media generation requires a Google API key in .env` | Missing or placeholder key in `.env`. |
| `ffmpeg not found in PATH — install ffmpeg (https://ffmpeg.org)` | Install ffmpeg and restart the shell; needed for mp3 conversion and assembly. |
| `Unsupported aspect_ratio "..."` | Use one of the ten supported image ratios. |
| `unsupported duration_seconds 5 — supported: 4, 6, 8` | Video durations are a fixed whitelist. |
| `video generation timed out after 600s` | Raise `media.timeout_secs` in `nami.json`. |
| `artifact store is not configured — media outputs cannot be saved` | `storage.artifacts_dir` could not be initialized at boot; check the path and permissions. |
| Sub-agent reports no media tools | `media.enabled` is `false`; look for the startup warning naming the sub-agent. |

## Related reading

- [media-pipeline.md](../explanation/media-pipeline.md) — how the pipeline works internally.
- [configuration.md](../reference/configuration.md) — every `media.*` key and default.
