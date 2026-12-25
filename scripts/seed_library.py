#!/usr/bin/env python3
"""Generate the AETHER demo library.

Synthesises original, royalty-free tracks (synthwave / phonk / K-pop / afrobeats
/ city pop / reggaeton / filmi / ...) as real MP3s with ID3v2 tags and generated
cover art, so the player has a global library to show off on first run.

    python3 scripts/seed_library.py                 # -> ./library
    python3 scripts/seed_library.py --out ~/Music/aether-demo

Requires: numpy, lameenc, pillow, mutagen  (pip install -r scripts/requirements.txt)
"""

from __future__ import annotations

import argparse
import math
import random
import sys
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np

SR = 22050


# --------------------------------------------------------------------------
# album definitions
# --------------------------------------------------------------------------

@dataclass
class Album:
    title: str
    artist: str
    album_artist: str
    language: str          # ISO 639-2 (3 letter, valid for ID3 TLAN)
    language_code: str     # ISO 639-1 (used by the UI)
    region: str
    genre: str
    year: int
    bpm: int
    root: int              # MIDI root note
    scale: str
    wave: str
    tracks: list[str] = field(default_factory=list)
    hue: int = 190


SCALES = {
    "minor": [0, 2, 3, 5, 7, 8, 10],
    "major": [0, 2, 4, 5, 7, 9, 11],
    "dorian": [0, 2, 3, 5, 7, 9, 10],
    "phrygian": [0, 1, 3, 5, 7, 8, 10],
    "hirajoshi": [0, 2, 3, 7, 8],
    "penta": [0, 3, 5, 7, 10],
}

ALBUMS: list[Album] = [
    Album("Neon District", "AETHER CORE", "AETHER CORE", "eng", "en", "north_america",
          "Phonk", 2024, 132, 45, "minor", "saw",
          ["Night Run", "Chrome Hearts", "Redline", "Afterhours"]),
    Album("Midnight Drive", "Vector Seven", "Vector Seven", "eng", "en", "north_america",
          "Synthwave", 2023, 102, 43, "minor", "saw",
          ["Sunset Grid", "Palm Static", "Turbo", "Home by Dawn"]),
    Album("Rythme du Matin", "Amara Diallo", "Amara Diallo", "fra", "fr", "europe",
          "Afro House", 2024, 122, 48, "dorian", "square",
          ["Lever de Soleil", "Dakar Nights", "Sabliers", "Dernière Danse"]),
    Album("Flammes", "Lina Varen", "Lina Varen", "fra", "fr", "europe",
          "French Pop", 2022, 96, 50, "major", "tri",
          ["Cendres", "Flammes", "Verre Fumé", "Fin d'Été"]),
    Album("Sangam", "Anirudh Ravi", "Anirudh Ravi", "tam", "ta", "south_asia",
          "Filmi", 2024, 126, 46, "hirajoshi", "saw",
          ["Kaadhal", "Mann Vaasam", "Thunivu", "Neruppu"]),
    Album("Naatral", "Kadal Noise", "Kadal Noise", "tam", "ta", "south_asia",
          "Indie", 2023, 108, 44, "penta", "tri",
          ["Kadal", "Mazhai", "Naatral", "Oram"]),
    Album("Mann Ki Awaaz", "Priya Sharma", "Priya Sharma", "hin", "hi", "south_asia",
          "Bollywood", 2024, 118, 47, "penta", "saw",
          ["Baahon Mein", "Mann Ki Awaaz", "Chandni", "Ishq Binaire"]),
    Album("Dil Se", "Zaeden Ray", "Zaeden Ray", "hin", "hi", "south_asia",
          "Sufi Rock", 2022, 92, 45, "dorian", "tri",
          ["Dil Se", "Riyaaz", "Sama", "Bhedi"]),
    Album("Hallyu Nights", "SEOUL CIRCUIT", "SEOUL CIRCUIT", "kor", "ko", "east_asia",
          "K-Pop", 2024, 124, 49, "major", "square",
          ["Neo Seoul", "Glass Shoes", "Ddaeng", "Midnight Bus"]),
    Album("Tokyo Driftwood", "Kaito Mori", "Kaito Mori", "jpn", "ja", "east_asia",
          "City Pop", 2023, 104, 48, "dorian", "tri",
          ["Plastic Love Lane", "Shibuya Rain", "Driftwood", "Yūyake"]),
    Album("Yue Hua", "Lin Xiaoya", "Lin Xiaoya", "zho", "zh", "east_asia",
          "C-Pop", 2024, 112, 46, "penta", "tri",
          ["Yuè Huā", "Qīngxīn", "Cháng'ān", "Guīlái"]),
    Album("Fuego Lento", "Valentina Ríos", "Valentina Ríos", "spa", "es", "latin_america",
          "Reggaetón", 2024, 96, 43, "minor", "square",
          ["Fuego Lento", "Dembow", "Sin Prisa", "La Noche"]),
    Album("Coração Elétrico", "Bia Monteiro", "Bia Monteiro", "por", "pt", "latin_america",
          "Funk", 2023, 130, 45, "minor", "square",
          ["Coração Elétrico", "Baile", "Trovão", "Madrugada"]),
    Album("Naija Frequency", "Oluwaseun Ade", "Oluwaseun Ade", "yor", "yo", "africa",
          "Afrobeats", 2024, 108, 47, "major", "tri",
          ["Naija Frequency", "Jollof", "Sungba", "Lagos Lights"]),
    Album("Sahara Skies", "Yasmine Tazi", "Yasmine Tazi", "ara", "ar", "middle_east",
          "Arabic Pop", 2023, 116, 44, "phrygian", "saw",
          ["Sahara Skies", "Najm", "Qamar", "Rihla"]),
    Album("Anadolu Rüzgarı", "Deniz Kaya", "Deniz Kaya", "tur", "tr", "middle_east",
          "Anatolian Rock", 2022, 100, 46, "hirajoshi", "saw",
          ["Anadolu Rüzgarı", "Yollar", "Deniz", "Son Vapuru"]),
    Album("Banjar", "Gurkiran Singh", "Gurkiran Singh", "pan", "pa", "south_asia",
          "Bhangra", 2024, 128, 45, "penta", "square",
          ["Banjar", "Jugni", "Mirza", "Dhol Vajda"]),
    Album("Melayu Makmur", "Siti Nurhaliza", "Siti Nurhaliza", "msa", "ms", "southeast_asia",
          "Pop", 2023, 98, 48, "major", "tri",
          ["Melayu Makmur", "Bintang", "Senja", "Pulang"]),
    Album("Monsoon Garage", "Prashant Iyer", "Prashant Iyer", "tel", "te", "south_asia",
          "Indie Rock", 2024, 118, 45, "dorian", "saw",
          ["Monsoon Garage", "Cyclone", "Filter Coffee", "Western Ghats"]),
    Album("Aurora", "Sigrid Bakken", "Sigrid Bakken", "nno", "no", "europe",
          "Dream Pop", 2023, 90, 47, "major", "tri",
          ["Aurora", "Isbjørn", "Nordlys", "Vinter"]),
]


# --------------------------------------------------------------------------
# synthesis
# --------------------------------------------------------------------------

def hz(midi: float) -> float:
    return 440.0 * (2.0 ** ((midi - 69.0) / 12.0))


def waveform(kind: str, phase: np.ndarray) -> np.ndarray:
    p = phase - np.floor(phase)
    if kind == "saw":
        return 2.0 * (p - 0.5)
    if kind == "square":
        return np.where(np.sin(2 * np.pi * p) >= 0, 0.6, -0.6)
    if kind == "tri":
        return 2.0 * np.abs(2.0 * (p - 0.5)) - 1.0
    return np.sin(2 * np.pi * p)


def adsr(n: int, attack: float, decay: float, sustain: float, release: float) -> np.ndarray:
    env = np.ones(n)
    a = max(1, int(attack * n))
    d = max(1, int(decay * n))
    r = max(1, int(release * n))
    env[:a] = np.linspace(0, 1, a)
    if a + d < n:
        env[a:a + d] = np.linspace(1, sustain, d)
        env[a + d:n - r] = sustain
    if n - r > 0:
        env[n - r:] = np.linspace(max(sustain, 0.001), 0.0, r)
    return env


def render_track(album: Album, track_index: int, seed: int) -> np.ndarray:
    rng = np.random.default_rng(seed)
    beat = 60.0 / album.bpm
    bars = 8
    total = int(bars * 4 * beat * SR)
    mix = np.zeros(total, dtype=np.float64)

    scale = SCALES[album.scale]
    progression = [0, 5, 3, 4] if album.scale in ("minor", "dorian", "phrygian") else [0, 3, 4, 3]
    root = album.root
    wave = album.wave

    def chord_midi(degree: int, octave: int = 0) -> list[int]:
        idx = degree % len(scale)
        oct_shift = degree // len(scale)
        base = root + 12 + scale[idx] + 12 * (octave + oct_shift)
        third = root + 12 + scale[(idx + 2) % len(scale)] + 12 * octave
        fifth = root + 12 + scale[(idx + 4) % len(scale)] + 12 * octave
        return [base, third, fifth]

    # ---- drums ------------------------------------------------------------
    kick = np.zeros(total)
    snare = np.zeros(total)
    hats = np.zeros(total)
    for bar in range(bars):
        for b in range(4):
            start = int((bar * 4 + b) * beat * SR)
            n = int(0.14 * SR)
            if start + n > total:
                continue
            t = np.arange(n) / SR
            f = 120 * np.exp(-t * 26) + 42
            ph = 2 * np.pi * np.cumsum(f) / SR
            kick[start:start + n] += 0.85 * np.sin(ph) * np.exp(-t * 18)
            if b in (1, 3):
                ns = int(0.18 * SR)
                t2 = np.arange(ns) / SR
                noise = rng.uniform(-1, 1, ns) * np.exp(-t2 * 22)
                snare[start:start + ns] += 0.42 * noise
                snare[start:start + ns] += 0.25 * np.sin(2 * np.pi * 190 * t2) * np.exp(-t2 * 30)
            for e in range(2):
                hs = start + int(e * beat * 0.5 * SR)
                hn = int(0.05 * SR)
                if hs + hn <= total:
                    t3 = np.arange(hn) / SR
                    hats[hs:hs + hn] += 0.14 * rng.uniform(-1, 1, hn) * np.exp(-t3 * 70)

    # ---- bass -------------------------------------------------------------
    bass = np.zeros(total)
    for bar in range(bars):
        deg = progression[bar % len(progression)]
        note = root + scale[deg % len(scale)] - 12
        for e in range(8):
            start = int((bar * 4 + e * 0.5) * beat * SR)
            n = int(0.42 * beat * SR)
            if start + n > total:
                continue
            t = np.arange(n) / SR
            ph = 2 * np.pi * hz(note) * t
            tone = np.tanh(1.6 * waveform("saw", ph / (2 * np.pi)))
            bass[start:start + n] += 0.34 * tone * np.exp(-t * 4.0)

    # ---- pad --------------------------------------------------------------
    pad = np.zeros(total)
    for bar in range(bars):
        deg = progression[bar % len(progression)]
        notes = chord_midi(deg, 0)
        start = int(bar * 4 * beat * SR)
        n = int(4 * beat * SR)
        if start + n > total:
            n = total - start
        if n <= 0:
            continue
        t = np.arange(n) / SR
        env = adsr(n, 0.18, 0.25, 0.7, 0.3)
        acc = np.zeros(n)
        for note in notes:
            for det in (-6, 5):
                ph = 2 * np.pi * hz(note) * (1 + det / 1000.0) * t
                acc += waveform(wave, ph / (2 * np.pi))
        pad[start:start + n] += 0.09 * acc * env

    # ---- arpeggio ---------------------------------------------------------
    arp = np.zeros(total)
    for bar in range(bars):
        deg = progression[bar % len(progression)]
        notes = chord_midi(deg, 1) + [chord_midi(deg, 2)[0]]
        for s in range(16):
            note = notes[s % len(notes)]
            start = int((bar * 4 + s * 0.25) * beat * SR)
            n = int(0.20 * beat * SR)
            if start + n > total:
                continue
            t = np.arange(n) / SR
            ph = 2 * np.pi * hz(note) * t
            arp[start:start + n] += 0.13 * waveform("square", ph / (2 * np.pi)) * np.exp(-t * 9)

    # ---- lead -------------------------------------------------------------
    lead = np.zeros(total)
    phrase = [scale[(i * 3 + track_index) % len(scale)] for i in range(16)]
    for bar in range(bars):
        deg = progression[bar % len(progression)]
        for s in range(8):
            idx = (bar * 8 + s) % len(phrase)
            note = root + 24 + phrase[idx] + (12 if s % 4 == 3 else 0) + 12 * (deg // 7)
            start = int((bar * 4 + s * 0.5) * beat * SR)
            n = int(0.55 * beat * SR)
            if start + n > total:
                continue
            t = np.arange(n) / SR
            vib = 1 + 0.006 * np.sin(2 * np.pi * 5.5 * t)
            ph = 2 * np.pi * hz(note) * vib * t
            env = adsr(n, 0.05, 0.2, 0.6, 0.35)
            lead[start:start + n] += 0.16 * waveform("tri", ph / (2 * np.pi)) * env

    mix = kick + snare + hats + bass + pad + arp + lead
    mix = np.tanh(mix * 0.9)
    fade = int(0.25 * SR)
    if fade > 0:
        mix[:fade] *= np.linspace(0, 1, fade)
        mix[-fade:] *= np.linspace(1, 0, fade)
    peak = np.max(np.abs(mix)) or 1.0
    return (mix / peak * 0.88).astype(np.float32)


# --------------------------------------------------------------------------
# encoding + tags
# --------------------------------------------------------------------------

def encode_mp3(samples: np.ndarray, path: Path) -> None:
    import lameenc
    stereo = np.repeat(samples, 2)
    pcm = (np.clip(stereo, -1, 1) * 32767).astype("<i2").tobytes()
    enc = lameenc.Encoder()
    enc.set_bit_rate(96)
    enc.set_in_sample_rate(SR)
    enc.set_channels(2)
    enc.set_quality(2)
    data = enc.encode(pcm) + enc.flush()
    path.write_bytes(data)


def tag_mp3(path: Path, album: Album, track: str, index: int, cover: bytes) -> None:
    from mutagen.id3 import ID3, TIT2, TPE1, TALB, TPE2, TCON, TLAN, TRCK, TYER, TPOS, COMM, APIC, TXXX, ID3NoHeaderError

    try:
        tags = ID3(path)
    except ID3NoHeaderError:
        tags = ID3()
    tags.delall("TIT2")
    tags.add(TIT2(encoding=3, text=track))
    tags.delall("TPE1")
    tags.add(TPE1(encoding=3, text=album.artist))
    tags.delall("TALB")
    tags.add(TALB(encoding=3, text=album.title))
    tags.delall("TPE2")
    tags.add(TPE2(encoding=3, text=album.album_artist))
    tags.delall("TCON")
    tags.add(TCON(encoding=3, text=album.genre))
    tags.delall("TLAN")
    tags.add(TLAN(encoding=3, text=album.language))
    tags.delall("TRCK")
    tags.add(TRCK(encoding=3, text=f"{index + 1}/{len(album.tracks)}"))
    tags.delall("TYER")
    tags.add(TYER(encoding=3, text=str(album.year)))
    tags.delall("TPOS")
    tags.add(TPOS(encoding=3, text="1/1"))
    tags.delall("TXXX::Region")
    tags.add(TXXX(encoding=3, desc="Region", text=album.region))
    tags.delall("COMM")
    tags.add(COMM(encoding=3, lang="eng", desc="", text=f"AETHER demo release — original generative audio."))
    tags.delall("APIC")
    tags.add(APIC(encoding=3, mime="image/jpeg", type=3, desc="cover", data=cover))
    tags.save(path, v2_version=3)


def make_cover(album: Album) -> bytes:
    from PIL import Image, ImageDraw, ImageFont

    size = 640
    img = Image.new("RGB", (size, size))
    draw = ImageDraw.Draw(img)
    hue = album.hue
    top = _hsl(hue, 0.95, 0.60)
    bottom = _hsl((hue + 220) % 360, 0.85, 0.22)
    for y in range(size):
        t = y / size
        r = int(top[0] * (1 - t) + bottom[0] * t)
        g = int(top[1] * (1 - t) + bottom[1] * t)
        b = int(top[2] * (1 - t) + bottom[2] * t)
        draw.line([(0, y), (size, y)], fill=(r, g, b))

    rng = random.Random(album.title)
    for _ in range(7):
        cx, cy = rng.randint(0, size), rng.randint(0, size)
        rad = rng.randint(60, 220)
        col = _hsl((hue + rng.randint(-40, 40)) % 360, 0.9, 0.55)
        overlay = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        ImageDraw.Draw(overlay).ellipse(
            [cx - rad, cy - rad, cx + rad, cy + rad], fill=col + (40,)
        )
        img = Image.alpha_composite(img.convert("RGBA"), overlay).convert("RGB")
        draw = ImageDraw.Draw(img)

    for i in range(5):
        y = int(size * (0.15 + 0.18 * i))
        draw.line([(0, y), (size, y + 60)], fill=(255, 255, 255, 18), width=2)

    font_path = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
    thin_path = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
    try:
        big = ImageFont.truetype(font_path, 54)
        mid = ImageFont.truetype(thin_path, 30)
        small = ImageFont.truetype(thin_path, 22)
    except OSError:
        big = mid = small = ImageFont.load_default()

    title = album.title
    artist = f"{album.artist}  ·  {album.genre}"
    lang = f"{album.language.upper()} / {album.region.replace('_', ' ').upper()}"
    draw.text((40, size - 190), title, font=big, fill=(255, 255, 255))
    draw.text((42, size - 122), artist, font=mid, fill=(235, 235, 235))
    draw.text((42, size - 74), lang, font=small, fill=(210, 210, 210))

    import io
    buf = io.BytesIO()
    img.save(buf, format="JPEG", quality=88)
    return buf.getvalue()


def _hsl(h: int, s: float, l: float) -> tuple[int, int, int]:
    h = h % 360
    c = (1 - abs(2 * l - 1)) * s
    x = c * (1 - abs((h / 60.0) % 2 - 1))
    m = l - c / 2
    if h < 60:
        r, g, b = c, x, 0
    elif h < 120:
        r, g, b = x, c, 0
    elif h < 180:
        r, g, b = 0, c, x
    elif h < 240:
        r, g, b = 0, x, c
    elif h < 300:
        r, g, b = x, 0, c
    else:
        r, g, b = c, 0, x
    return (
        int((r + m) * 255),
        int((g + m) * 255),
        int((b + m) * 255),
    )


# --------------------------------------------------------------------------
# main
# --------------------------------------------------------------------------

def main() -> int:
    parser = argparse.ArgumentParser(description="Generate the AETHER demo library")
    parser.add_argument("--out", default="library", help="output directory")
    parser.add_argument("--albums", type=int, default=0, help="limit to N albums")
    parser.add_argument("--seed", type=int, default=20261225)
    args = parser.parse_args()

    try:
        import lameenc  # noqa: F401
        import PIL  # noqa: F401
        import mutagen  # noqa: F401
    except ImportError as exc:  # pragma: no cover
        sys.stderr.write(
            f"missing dependency: {exc.name}\n"
            "install with:  pip install -r scripts/requirements.txt\n"
        )
        return 2

    out = Path(args.out).expanduser().resolve()
    albums = ALBUMS[: args.albums] if args.albums else ALBUMS
    out.mkdir(parents=True, exist_ok=True)

    total = sum(len(a.tracks) for a in albums)
    done = 0
    print(f"aether seed: {len(albums)} albums / {total} tracks -> {out}")
    for album in albums:
        cover = make_cover(album)
        safe_album = _safe(album.title)
        safe_artist = _safe(album.artist)
        folder = out / f"{safe_artist} - {safe_album}" / f"{album.language}-{album.region}"
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "cover.jpg").write_bytes(cover)
        for i, track in enumerate(album.tracks):
            rng = random.Random(args.seed + hash((album.title, track)) % 100000)
            samples = render_track(album, i, rng.randrange(2**31))
            path = folder / f"{i + 1:02d} - {_safe(track)}.mp3"
            encode_mp3(samples, path)
            tag_mp3(path, album, track, i, cover)
            done += 1
            print(f"  [{done:3d}/{total}] {album.artist} - {track}")
    print(f"done. point AETHER at it with:  aether serve --library {out}")
    return 0


def _safe(name: str) -> str:
    keep = "-_().,'"
    return "".join(c if (c.isalnum() or c in keep or c == " ") else "_" for c in name).strip()


if __name__ == "__main__":
    raise SystemExit(main())
