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
   The agent passes the generated image artifact name as `reference_image` to `generate_video` to produce dynamic 5-second camera movements and visual effects.
4. **Assembly via `assemble_audio_video`**:
   The agent invokes FFmpeg to mix narration audio, duck the background music, align the video streams, and produce `final_cut.mp4`.

---

## Step 2: Inspecting Output Deliverables

Nami adheres strictly to the Plain Text Policy. The model never dumps base64 binary chunks into the conversation stream. Instead, it reports concise artifact names and file sizes:

```text
Generated media assets in output/media/:
- scene1_art.png (1920x1080, 2.1 MB)
- scene2_art.png (1920x1080, 2.4 MB)
- narration_full.wav (34.2s, 5.8 MB)
- bg_music.mp3 (30.0s, 720 KB)
- scene1_motion.mp4 (5.0s, 4.3 MB)
- final_announcement.mp4 (34.2s, 18.5 MB)
```

You can inspect the generated files directly in `output/media/` or open them with your default media player.

---

## Step 3: Generating Accompanying Social Posts (`/post`)

Once the video is rendered, generate targeted social copy for your distribution channels:

```text
> /post "Nami Mini v0.3.0 is out with multi-agent peer review swarms and self-growing SQLite knowledge. Watch the preview video in output/media/final_announcement.mp4"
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

---

## Key Best Practices

- **Batching saves time**: The `media` specialist is instructed to invoke generation tools in parallel within a single turn, reducing total waiting time by 60–70%.
- **Use reference images for consistent video**: Passing `reference_image: "scene1.png"` to `generate_video` ensures visual continuity across video clips.
- **Check audio mixing**: The `assemble_audio_video` tool automatically ducks background music during speech sections so voiceover remains clear and intelligible.
