# Third-Party Notices

MuxFlow bundles components from the following third-party software:

## MKVToolNix

The Windows installer bundles MKVToolNix 103.0, including `mkvmerge` and related tools. The applicable GPL/LGPL terms apply to this payload. The release package includes the upstream 103.0 source archive and the license notice copied from the bundled distribution.

Project: https://mkvtoolnix.download/
Corresponding source: https://mkvtoolnix.download/sources/mkvtoolnix-103.0.tar.xz

## Tauri

Tauri is dual licensed under MIT and Apache-2.0. Tauri dependencies are governed by their respective licenses.

## React

React is MIT licensed.

## Iconoir

The MuxFlow logo is an original mark that incorporates the Iconoir `media-video` glyph, licensed under the MIT License. The glyph was sourced from the [Iconoir repository](https://github.com/iconoir-icons/iconoir/blob/39834e3f193bc0cca2c36bebb6a650471977433d/icons/regular/media-video.svg). See the [Iconoir MIT license](https://github.com/iconoir-icons/iconoir/blob/main/LICENSE).

## AI runtime and models

The AI-enabled branch bundles the official whisper.cpp Windows x64 CPU runtime and a PyInstaller-built translator helper. The helper contains CTranslate2 4.9.1 under Apache-2.0, SentencePiece 0.2.3 under Apache-2.0, NumPy under BSD-3-Clause, PyYAML under MIT, and their preserved package metadata/license files. The complete runtime notice is at `src-tauri/resources/ai/THIRD_PARTY_NOTICES.txt`. The whisper.cpp project is available at https://github.com/ggml-org/whisper.cpp.

FFmpeg/ffprobe are still discovered from the user's Windows installation or PATH and are not bundled by this branch. Whisper and NLLB model files are also separate model assets.

The Meta `facebook/nllb-200-distilled-600M` model is marked `CC-BY-NC-4.0` and its model card says it is a research model not released for production deployment. MuxFlow therefore does not bundle or automatically download it; the Model Manager treats it as an optional user-imported, non-commercial model and surfaces the license warning. See https://huggingface.co/facebook/nllb-200-distilled-600M and https://creativecommons.org/licenses/by-nc/4.0/.

## Rust and npm dependencies

Generated dependency lockfiles record package versions and transitive dependencies. Review each dependency's license before commercial or public redistribution.
