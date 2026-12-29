# Third-Party Notices

Dex's own source code is proprietary/repository-licensed; the following notices
cover open-source components, reference code, and optional on-demand local
models used by Dex's dictation subsystem.

## Hex (Reference Implementation)

Portions of Dex's dictation architecture, Windows paste/clipboard restoration
safety checks, and cleanup pipeline are adapted from `anomalyco/hex`
(https://github.com/anomalyco/hex).

```text
MIT License

Copyright (c) 2026 Christopher Langton

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## transcribe.cpp (`transcribe-cpp` / `transcribe-cpp-sys`)

Local speech inference engine (`transcribe.cpp` 0.6.0, pinned at
`https://github.com/anomalyco/transcribe.cpp` rev
`e5570b1e4584eacfb075d245366dc22a940e0f6e`), statically linked for local
Parakeet GGUF transcription with Vulkan and CPU backends. Licensed under the
MIT License; vendors `ggml` (MIT), `silero-vad` runtime code (MIT), and
`miniz` (MIT).

## NVIDIA Parakeet TDT 0.6B (`parakeet-unified-en-0.6b-Q8_0.gguf`, `parakeet-tdt-0.6b-v3-Q8_0.gguf`)

Upstream weights by NVIDIA (`nvidia/parakeet-tdt-0.6b-v2`,
`nvidia/parakeet-tdt-0.6b-v3`), converted to GGUF and quantized to `Q8_0` by
`handy-computer` for `transcribe.cpp`. Downloaded on demand only after user
confirmation; weights are not bundled with Dex.

License: Creative Commons Attribution 4.0 International (CC BY 4.0) —
https://creativecommons.org/licenses/by/4.0/legalcode.en

## Cleanup Tagger (`CleanupTaggerV3.1` / `HexCleanupTagger-3-onnx.zip`)

On-device punctuation, casing, and filler tagger fine-tuned from Answer.AI's
`ModernBERT-base` and released by `anomalyco/hex`
(`model-cleanup-tagger-3`). Downloaded on demand only after user confirmation;
weights are not bundled with Dex.

License: Apache License 2.0 — https://www.apache.org/licenses/LICENSE-2.0

## tract-onnx / tract-linalg

Local ONNX inference runtime (`0.23.11`, Sonos `tract`). Dual-licensed under
MIT OR Apache-2.0.
