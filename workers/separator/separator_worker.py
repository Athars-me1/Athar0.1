import argparse
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

def eprint(message: str) -> None:
    print(message, file=sys.stderr, flush=True)

def find_ffmpeg() -> str:
    explicit = os.environ.get("CLIPFORGE_FFMPEG")
    if explicit and Path(explicit).is_file():
        return explicit
    found = shutil.which("ffmpeg")
    if found:
        return found
    local = Path(__file__).with_name("ffmpeg.exe")
    if local.is_file():
        return str(local)
    raise RuntimeError("ffmpeg was not found. Set CLIPFORGE_FFMPEG or put ffmpeg on PATH.")

def ensure_wav(ffmpeg: str, source: Path, destination: Path) -> None:
    destination.parent.mkdir(parents=True, exist_ok=True)
    cmd = [
        ffmpeg,
        "-y",
        "-hide_banner",
        "-nostdin",
        "-i",
        str(source),
        "-vn",
        "-acodec",
        "pcm_s16le",
        "-ar",
        "44100",
        "-ac",
        "2",
        str(destination),
    ]
    subprocess.run(cmd, check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)

def run_audio_separator(input_path: Path, output_dir: Path, model_dir: Path, mode: str) -> tuple[Path, Path]:
    try:
        from audio_separator.separator import Separator
    except Exception as exc:
        raise RuntimeError(
            "audio-separator is not installed inside the worker environment. "
            "Run scripts/package-separator-worker.ps1 before building release."
        ) from exc

    model_map = {
        "safe": "mdx-vocals-light.onnx",
        "balanced": "mdx-vocals-balanced.onnx",
        "hq_slow": "mdx-vocals-hq.onnx",
    }
    model_name = model_map.get(mode, "mdx-vocals-light.onnx")
    model_path = model_dir / model_name
    if not model_path.is_file():
        raise RuntimeError(f"Required model missing: {model_path}")

    output_dir.mkdir(parents=True, exist_ok=True)
    separator = Separator(
        output_dir=str(output_dir),
        model_file_dir=str(model_dir),
        log_level=20,
        normalization_threshold=0.9,
        amplification_threshold=0.0,
        output_format="WAV",
    )
    separator.load_model(model_filename=model_name)
    generated = separator.separate(str(input_path))

    vocals = None
    instrumental = None
    for item in generated:
        path = output_dir / item
        lower = item.lower()
        if "vocals" in lower or "(vocals)" in lower:
            vocals = path
        elif "instrumental" in lower or "karaoke" in lower or "no_vocals" in lower:
            instrumental = path

    if vocals is None or instrumental is None:
        files = list(output_dir.glob("*.wav"))
        if len(files) >= 2:
            vocals = vocals or files[0]
            instrumental = instrumental or files[1]

    if vocals is None or instrumental is None:
        raise RuntimeError("audio-separator did not produce both vocals and instrumental files.")

    final_vocals = output_dir / "vocals.wav"
    final_instrumental = output_dir / "instrumental.wav"
    if vocals != final_vocals:
        shutil.move(str(vocals), final_vocals)
    if instrumental != final_instrumental:
        shutil.move(str(instrumental), final_instrumental)
    return final_vocals, final_instrumental

def main() -> int:
    parser = argparse.ArgumentParser(description="ClipForge CPU vocal-separation worker")
    parser.add_argument("--input", required=True)
    parser.add_argument("--output-dir", required=True)
    parser.add_argument("--model-dir", required=True)
    parser.add_argument("--mode", choices=["safe", "balanced", "hq_slow"], default="safe")
    parser.add_argument("--format", default="wav")
    parser.add_argument("--segment-seconds", type=int, default=20)
    parser.add_argument("--threads", type=int, default=2)
    args = parser.parse_args()

    os.environ.setdefault("OMP_NUM_THREADS", str(max(1, args.threads)))
    os.environ.setdefault("MKL_NUM_THREADS", str(max(1, args.threads)))
    os.environ.setdefault("NUMEXPR_NUM_THREADS", str(max(1, args.threads)))

    input_path = Path(args.input).resolve()
    output_dir = Path(args.output_dir).resolve()
    model_dir = Path(args.model_dir).resolve()

    try:
        if not input_path.is_file():
            raise RuntimeError(f"Input file not found: {input_path}")

        wav_input = input_path
        temp_wav = None
        if input_path.suffix.lower() != ".wav":
            ffmpeg = find_ffmpeg()
            temp_wav = output_dir / "_input.wav"
            ensure_wav(ffmpeg, input_path, temp_wav)
            wav_input = temp_wav

        vocals, instrumental = run_audio_separator(wav_input, output_dir, model_dir, args.mode)

        if temp_wav and temp_wav.exists():
            temp_wav.unlink()

        print(json.dumps({
            "ok": True,
            "vocalsPath": str(vocals),
            "instrumentalPath": str(instrumental),
            "mode": args.mode
        }), flush=True)
        return 0
    except Exception as exc:
        eprint(str(exc))
        print(json.dumps({"ok": False, "error": str(exc)}), flush=True)
        return 2

if __name__ == "__main__":
    raise SystemExit(main())
