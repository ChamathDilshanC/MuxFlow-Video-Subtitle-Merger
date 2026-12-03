"""Offline MuxFlow translation helper.

This executable is deliberately a small JSON adapter around CTranslate2 and
the local NLLB tokenizer.  It never downloads model files at runtime.  The
Rust application owns process cancellation and validates the returned segment
identity/order before writing subtitles.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path
from typing import Any, NoReturn


def fail(message: str) -> NoReturn:
    print(f"muxflow-translator: {message}", file=sys.stderr)
    raise SystemExit(2)


def load_payload(path: Path) -> dict[str, Any]:
    try:
        payload = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as error:
        fail(f"cannot read input JSON: {error}")
    if not isinstance(payload, dict):
        fail("input JSON must be an object")
    segments = payload.get("segments")
    if not isinstance(segments, list) or not segments:
        fail("input JSON must contain a non-empty segments array")
    for position, segment in enumerate(segments):
        if not isinstance(segment, dict):
            fail(f"segment {position} is not an object")
        if not isinstance(segment.get("id"), str) or not segment["id"]:
            fail(f"segment {position} has no string id")
        if not isinstance(segment.get("text"), str):
            fail(f"segment {position} has no string text")
    model_path = Path(str(payload.get("modelPath", ""))).expanduser()
    if not model_path.is_dir():
        fail(f"local translation model directory does not exist: {model_path}")
    source_language = payload.get("sourceLanguage")
    target_language = payload.get("targetLanguage")
    if not isinstance(source_language, str) or not source_language:
        fail("sourceLanguage is required")
    if not isinstance(target_language, str) or not target_language:
        fail("targetLanguage is required")
    return payload


def translate(payload: dict[str, Any]) -> list[dict[str, str]]:
    try:
        import ctranslate2
        import sentencepiece as spm
    except ImportError as error:
        fail(f"translator runtime is incomplete: {error}")

    model_path = Path(str(payload["modelPath"])).expanduser()
    source_language = str(payload["sourceLanguage"])
    target_language = str(payload["targetLanguage"])
    segments = payload["segments"]

    try:
        tokenizer = spm.SentencePieceProcessor(
            model_file=str(model_path / "sentencepiece.bpe.model")
        )
        translator = ctranslate2.Translator(
            str(model_path),
            device="cpu",
            inter_threads=1,
            intra_threads=max(1, min(6, (os.cpu_count() or 2) - 1)),
        )
    except Exception as error:  # runtime errors are returned to Rust as a failed process
        fail(f"cannot load local translation model: {error}")

    source_tokens = [
        [source_language, *tokenizer.encode(segment["text"], out_type=str), "</s>"]
        for segment in segments
    ]
    try:
        results = translator.translate_batch(
            source_tokens,
            target_prefix=[[target_language]] * len(source_tokens),
            beam_size=4,
            max_decoding_length=256,
        )
    except Exception as error:
        fail(f"translation failed: {error}")
    if len(results) != len(segments):
        fail(f"runtime returned {len(results)} results for {len(segments)} segments")

    translated: list[dict[str, str]] = []
    for segment, result in zip(segments, results):
        if not result.hypotheses:
            fail(f"runtime returned no hypothesis for segment {segment['id']}")
        tokens = result.hypotheses[0]
        if tokens and tokens[0] == target_language:
            tokens = tokens[1:]
        text = tokenizer.decode(
            [token for token in tokens if token not in ("</s>", "<unk>")]
        ).strip()
        if not text:
            fail(f"runtime returned empty translation for segment {segment['id']}")
        translated.append({"id": segment["id"], "text": text})
    return translated


def main() -> int:
    parser = argparse.ArgumentParser(description="MuxFlow offline translation helper")
    parser.add_argument("--input-json", required=True, type=Path)
    parser.add_argument("--output-json", required=True, type=Path)
    parser.add_argument("--version", action="version", version="muxflow-translator 1.0.0")
    args = parser.parse_args()
    payload = load_payload(args.input_json)
    segments = translate(payload)
    output = {"segments": segments}
    args.output_json.parent.mkdir(parents=True, exist_ok=True)
    temporary = args.output_json.with_suffix(args.output_json.suffix + ".partial")
    temporary.write_text(json.dumps(output, ensure_ascii=False, indent=2), encoding="utf-8")
    temporary.replace(args.output_json)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
