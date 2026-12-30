#!/usr/bin/env python3
"""Sintetiza os sons embutidos do Pomodengo (só biblioteca padrão; nenhum áudio de terceiros)."""
import math, struct, wave, pathlib

SR = 44100
OUT = pathlib.Path(__file__).resolve().parent.parent / "assets" / "sounds"

def note(freq, dur, decay, partials):
    n = int(SR * dur)
    return [sum(a * math.sin(2 * math.pi * freq * m * i / SR) * math.exp(-i / SR * decay * (1 + 0.55 * (m - 1))) for m, a in partials)
            * min(1, i / (SR * 0.006)) * min(1, (n - i) / (SR * 0.05)) for i in range(n)]

def mix(events, dur):
    buf = [0.0] * int(SR * dur)
    for at, s in events:
        o = int(at * SR)
        for i, v in enumerate(s):
            if o + i < len(buf): buf[o + i] += v
    for d, g in ((0.071, 0.22), (0.127, 0.14), (0.193, 0.08)):  # um pouco de sala
        k = int(d * SR)
        for i in range(k, len(buf)): buf[i] += buf[i - k] * g
    return buf

def save(name, buf, peak):
    m = max(abs(v) for v in buf)
    with wave.open(str(OUT / name), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(SR)
        w.writeframes(b"".join(struct.pack("<h", int(v / m * peak * 32767)) for v in buf))

KALIMBA = [(1, 1.0), (2, 0.18), (5.4, 0.10), (3, 0.06)]
SINO = [(1, 1.0), (2.01, 0.35), (2.98, 0.16), (4.1, 0.07)]
D5, E5, G5, A5, B5, D6 = 587.3, 659.3, 784.0, 880.0, 987.8, 1174.7

if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    k = lambda f: note(f, 1.4, 4.2, KALIMBA)
    save("foco.wav", mix([(0, k(D5)), (0.16, k(G5)), (0.32, k(B5))], 1.8), 0.7)
    save("pausa.wav", mix([(0, note(G5, 2.4, 1.9, SINO)), (0.38, note(D5, 2.4, 1.7, SINO))], 2.8), 0.7)
    save("fim.wav", mix([(0, k(B5)), (0.14, k(A5)), (0.28, k(D6))], 1.7), 0.65)
    save("tique.wav", mix([(0, note(1850, 0.045, 95, [(1, 1), (2.7, 0.3)])), (0.002, note(620, 0.05, 80, [(1, 0.6)]))], 0.09), 0.6)
