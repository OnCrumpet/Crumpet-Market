#!/usr/bin/env python3
"""Pack a soundtrack for Crumpet Market's player (crates/app/src/music.rs).

    python3 scripts/music-pack.py <folder with the .wav files> <timing file.json> <out.tar>

The music itself is made elsewhere, as code. What comes in: one 48 kHz stereo .wav for each
layer, all exactly one loop long, the two chimes, the sounds of moving about, and the timing
file the music's own build writes. What comes out is one .tar with a Vorbis file for each and
`track.json`, which says how they are played. The last line printed is its size and SHA-256,
for `PACK` in music.rs.

Needs ffmpeg with libvorbis. Two things are done to every layer:

- Half a second from the other end of the loop is put before and after it, and left out
  again by the player, so that the place where it starts over is coded like any other.
- It is made as loud as it goes before coding, and the player turns it back down by the same
  amount. Vorbis leaves out what it takes to be too quiet to hear, and these are so quiet as
  they stand that it would take away some of the music.
"""

import hashlib
import io
import json
import re
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

LEAD = 24_000
QUALITY = "6"
# The room tone is noise, fifty dB down: what coding does to it is not heard, and at the
# others' quality it alone would be a third of the pack.
LOWER = {"texture": "2"}
# The loudest a layer is made, in dB under full: coding moves the peaks a little.
CEILING = -3.0
LAYERS = ["pads", "drone", "melody", "bell-highpad", "texture", "pulse-beats", "pulse-offbeats", "pulse-high"]
# What the player calls each short sound, and its file.
SOUNDS = {
    "finished": "install-finished.wav",
    "failed": "install-failed.wav",
    "started": "ui/install-started.wav",
    "move-1": "ui/focus-tick-1.wav",
    "move-2": "ui/focus-tick-2.wav",
    "move-3": "ui/focus-tick-3.wav",
    "select": "ui/select-ok.wav",
    "back": "ui/back.wav",
}


def ffmpeg(*args: str) -> str:
    done = subprocess.run(["ffmpeg", "-hide_banner", "-nostdin", *args], capture_output=True, text=True)
    if done.returncode != 0:
        sys.exit(f"ffmpeg: {done.stderr[-2000:]}")
    return done.stderr


def headroom(wav: Path) -> float:
    """By how many dB it can be raised."""
    said = ffmpeg("-i", str(wav), "-af", "volumedetect", "-f", "null", "-")
    return CEILING - float(re.search(r"max_volume: (-?[\d.]+) dB", said)[1])


def encode(wav: Path, ogg: Path, gain: float, loop: int | None, quality: str) -> None:
    raise_it = f"volume={gain}dB:precision=double"
    if loop:
        graph = (
            f"[0]{raise_it},asplit=3[a][b][c];"
            f"[a]atrim=start_sample={loop - LEAD},asetpts=N/SR/TB[before];[b]asetpts=N/SR/TB[whole];"
            f"[c]atrim=end_sample={LEAD},asetpts=N/SR/TB[after];[before][whole][after]concat=n=3:v=0:a=1[out]"
        )
    else:
        graph = f"[0]{raise_it}[out]"
    ffmpeg(
        "-y", "-i", str(wav), "-filter_complex", graph, "-map", "[out]", "-map_metadata", "-1",
        "-c:a", "libvorbis", "-q:a", quality, "-serial_offset", "1", "-fflags", "+bitexact", "-flags:a", "+bitexact", str(ogg),
    )  # fmt: skip


def main() -> None:
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    folder, timing, out = Path(sys.argv[1]), json.loads(Path(sys.argv[2]).read_text()), Path(sys.argv[3])
    loop, rules = timing["loop_samples"], timing["adaptive"]
    assert timing["sample_rate"] == 48_000
    track = {
        "format": 1,
        "track": timing["track"],
        "loop": loop,
        "lead": LEAD,
        "beat": timing["samples_per_beat"],
        "layers": {},
        "sounds": {},
        # Where the track itself fades to almost nothing and comes back. (Crumpet Market up to
        # 0.12.0 had the sounds of moving about fade with it; nothing in it reads this now.)
        "breaths": [
            {
                "down": b["fade_start_sample"],
                "low": b["trough_start_sample"],
                "up": b["return_start_sample"],
                "back": b["back_sample"],
                "depth_db": b["depth_db"],
            }
            for b in timing["breaths"]
        ],
        "rules": {
            "bells_db": rules["install"]["pulse_db"],
            "octave_db": rules["install"]["octave_db"],
            "octave_from_to": rules["install"]["octave_from_to"],
            "duck_db": rules["install"]["duck_db"],
            "chime_db": rules["ending"]["chime_gain_db"],
            "idle_db": rules["idle"]["db"],
            "idle_back_s": rules["idle"]["back_s"],
        },
    }
    with tempfile.TemporaryDirectory() as coded:
        jobs = [("layers", n, folder / f"{n}.wav", loop) for n in LAYERS]
        jobs += [("sounds", n, folder / f, None) for n, f in SOUNDS.items()]
        for kind, name, wav, length in jobs:
            gain = round(headroom(wav), 1)
            encode(wav, Path(coded) / f"{name}.ogg", gain, length, LOWER.get(name, QUALITY))
            track[kind][name] = {"file": f"{name}.ogg", "gain_db": -gain}
        with tarfile.open(out, "w", format=tarfile.USTAR_FORMAT) as tar:

            def add(name: str, data: bytes) -> None:
                about = tarfile.TarInfo(name)
                about.size, about.mode = len(data), 0o644
                tar.addfile(about, io.BytesIO(data))

            add("track.json", json.dumps(track, indent=1).encode())
            for _, name, _, _ in jobs:
                add(f"{name}.ogg", (Path(coded) / f"{name}.ogg").read_bytes())
    data = out.read_bytes()
    print(f"{out}: {len(data)} bytes, sha256 {hashlib.sha256(data).hexdigest()}")


if __name__ == "__main__":
    main()
