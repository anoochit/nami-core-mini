# Use Case: Multimodal Content Production & Video Automation

Modern developer outreach, product launches, and educational content require rich visual, audio, and video assets. Coordinating graphic designers, voice artists, background music, video editors, and copywriters often takes days.

Nami Mini embeds a complete **Multimodal Media Pipeline** powered by Google Imagen, Gemini Speech (TTS), Lyria Music, Veo Video, and FFmpeg assembly, all orchestrated through the `media` sub-agent.

---

## Scenario: Producing a Complete Video & Social Campaign for a Feature Launch

Suppose you just released Nami Mini v0.3.0 featuring autonomous swarm pipelines. You want to generate:
1. High-resolution scene illustrations (16:9 widescreen).
2. Professional voiceover narration.
3. An ambient, rhythmic electronic background music track.
4. Animated video sequences based on the scene illustrations.
5. A fully assembled and volume-ducked MP4 ready for publishing.
6. Engaging social media posts formatted for X, LinkedIn, and developer forums.

---

## Prerequisites

Ensure FFmpeg is installed and accessible on your system `PATH`:

```bash
ffmpeg -version
```

Verify that `"media": { "enabled": true }` is configured in `nami.json`, and that your `GOOGLE_API_KEY` is set in `.env`.

---

## Step 1: Trigger the Media Pipeline via `/media`

In `nami chat`:

```text
> /media "launch announcement for Nami Mini v0.3.0 highlighting autonomous swarm pipelines and self-growing wiki knowledge"
```

The root agent automatically delegates the request to the `media` specialist sub-agent using `transfer_to_agent`.

### How the `media` Specialist Operates:

Following the auto-loaded `.skills/multimodal-pipeline/SKILL.md`:
1. **Scene Scripting**: Decomposes the narrative into 3–4 concise scenes:
   - *Scene 1: Introduction* — The challenge of brittle agent architectures.
   - *Scene 2: Swarm Pipelines* — Autonomous peer review between coders, reviewers, and testers.
   - *Scene 3: Knowledge Base* — Self-growing SQLite wiki with zero external infrastructure.
2. **Parallel Tool Invocation**:
   Instead of running tools sequentially, the agent issues batched tool calls:
   - `generate_image` (Scene 1, Scene 2, Scene 3 prompts, aspect ratio `16:9`).
   - `generate_tts` (Narration text for Scene 1, 2, and 3 using voices like `Puck` or `Aoede`).
   - `generate_music` (Background track: "lo-fi energetic synthwave rhythm, 110 bpm").
3. **Motion Generation via `generate_video`**:
   The agent passes the generated image artifact name as `reference_image` to `generate_video` to produce dynamic camera movements and visual effects (strictly `4`, `6`, or `8` seconds, matching the image aspect ratio).
4. **Assembly via `assemble_audio_video`**:
   The agent invokes FFmpeg to mix narration audio, duck the background music, concatenate multi-scene video streams, and produce the assembled video.

---

## Step 2: Inspecting Output Deliverables

Nami adheres strictly to the Plain Text Policy. The model never dumps base64 binary chunks into the conversation stream. Instead, it reports concise artifact names, durations, and file paths:

```text
Generated media assets saved to the artifact store:
- run-3f2a9c11-image-1.png (1920x1080, 2.1 MB) -> media/run-3f2a9c11-image-1.png
- run-3f2a9c11-speech-1.wav (34.2s, 5.8 MB) -> media/run-3f2a9c11-speech-1.wav
- run-3f2a9c11-music-1.mp3 (30.0s, 720 KB) -> media/run-3f2a9c11-music-1.mp3
- run-3f2a9c11-video-1.mp4 (8.0s, 4.3 MB) -> media/run-3f2a9c11-video-1.mp4
- run-3f2a9c11-assembled-1.mp4 (34.2s, 18.5 MB) -> media/run-3f2a9c11-assembled-1.mp4
- run-3f2a9c11-manifest.json (Run execution record and timings)
```

### Where the Video Files Live on Disk

1. **Auto-Exported Output Directory (Instant Playback)**:
   By default (`media.auto_export: true`), every generated media asset is automatically exported to `./media/` as soon as it is generated:
   `./media/run-3f2a9c11-assembled-1.mp4`
   You can play or edit this file immediately with your standard desktop media player.

2. **Artifact Store (Durable & Versioned)**:
   All generated media outputs are preserved as versioned binary artifacts under `storage.artifacts_dir` (default: `./artifacts/`):
   ```text
   artifacts/<app_name>/<user_id>/<session_id>/<artifact_name>/v1.json
   ```
   For example:
   `artifacts/nami/user/ses_12345/run-3f2a9c11-assembled-1.mp4/v1.json`
   Inside `v1.json`, the video binary data is safely serialized with crash-safe atomic versioning.

3. **Transient Scratch Directory**:
   During generation and FFmpeg assembly, temporary files are staged in `media.output_dir/.scratch/<run_id>/` (default `./media/.scratch/<run_id>/`). This directory is automatically wiped after the tool call finishes.

4. **Downloading or Exporting Artifacts**:
   - **Via Local File**: Open `./media/<artifact_name>` directly.
   - **Via REPL Export**: Use `/artifact export <name> [target_path]` (e.g. `/artifact export run-3f2a9c11-assembled-1.mp4 ./output.mp4`).
   - **Via HTTP REST API**:
     ```bash
     curl "http://127.0.0.1:8080/api/sessions/nami/user/<session_id>/artifacts/run-3f2a9c11-assembled-1.mp4" -o final_video.mp4
     ```

---

## Step 3: Generating Accompanying Social Posts (`/post`)

Once the video is rendered, generate targeted social copy for your distribution channels:

```text
> /post "Nami Mini v0.3.0 is out with multi-agent peer review swarms and self-growing SQLite knowledge. Watch the preview video run-3f2a9c11-assembled-1.mp4"
```

Nami produces tailored copy for:
- **X (Twitter)**: Short, hook-driven, bullet points with relevant hashtags.
- **LinkedIn**: Professional narrative highlighting developer velocity, reliability, and architectural principles.
- **Hacker News / Reddit**: Direct, technical explanation detailing single-binary design, zero `unsafe`, and vendored `adk-rust` architecture.

---

## Customizing Generation Parameters

You can guide specific artistic parameters directly in your prompts:

```text
> /media "cyberpunk terminal workstation, aspect 9:16, voice Fenrir, intense orchestral soundtrack"
```

| Parameter | Options | Description |
| --------- | ------- | ----------- |
| `aspect_ratio` | `16:9`, `9:16`, `1:1`, `4:3`, `3:4` | Dimensions for `generate_image`. |
| `voice` | `Aoede`, `Charon`, `Fenrir`, `Kore`, `Puck` | Gemini Speech voices. |
| `music_prompt` | Natural language text | Genre, tempo, instruments, and mood. |
| `duration_secs` | `4` to `8` | Duration for each video clip in `generate_video`. |
| `loop_video` | `true`, `false` | When `true`, loops video track indefinitely until narration ends. |

---

## Key Best Practices

- **Batching saves time**: The `media` specialist is instructed to invoke generation tools in parallel within a single turn, reducing total waiting time by 60–70%.
- **Use reference images for consistent video**: Passing `reference_image: "scene1.png"` to `generate_video` ensures visual continuity across video clips.
- **Check audio mixing & video looping**: The `assemble_audio_video` tool automatically ducks background music during speech sections so voiceover remains clear and intelligible. When narration exceeds video length, pass `loop_video: true` so the video loops smoothly until narration completes.
