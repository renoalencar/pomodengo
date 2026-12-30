#!/usr/bin/env python3
"""Gera as folhas de pixel art dos sete pets em assets/sprites (requer numpy e Pillow).

Cada parte do corpo é uma máscara de pixels sem suavização; a luz vem do alto e é reduzida a
quatro tons por cor; olhos, focinho e boca são mapas desenhados à mão, logo abaixo. O contorno
de 1 px sai da silhueta final. O app só lê o PNG e o sprites.json: dá para editar as folhas à mão
(Aseprite, LibreSprite, Krita), mas rodar este script de novo sobrescreve as edições.
"""
import json, math, pathlib
import numpy as np
from PIL import Image, ImageFilter

ROOT = pathlib.Path(__file__).resolve().parent.parent
W, H, GX, GY = 124, 102, 58, 96              # quadro e posição do chão dentro dele
OUT = (30, 20, 22)
Y0, X0 = np.mgrid[0:H, 0:W].astype(float); X0 -= GX; Y0 -= GY
XX, YY, SC = X0, Y0, 1.0
def scale(s):
    """Porte do pet. Muda a geometria do corpo; o contorno e os mapas do rosto continuam pixel a pixel."""
    global XX, YY, SC
    XX, YY, SC = X0 / s, Y0 / s, s
# Porte de cada um: altura do ombro inspirada na real (Tina, chihuahua anã < Kim < gatos < Duque < Pretinho).
# A diferença foi suavizada: em proporção exata, o rosto da Tina teria poucos pixels.
SIZE = dict(tina=.78, kim=.76, belinha=.84, bob=.84, juju=.84, duque=1.2, pretinho=1.2)
hexa = lambda s: [tuple(int(c[i:i + 2], 16) for i in (0, 2, 4)) for c in s.split()]

# rampas: sombra funda, sombra, base, luz
KIM = dict(name="kim",
    coat=hexa("a98f92 d3bfb8 f3e8de fffaf2"), far=hexa("8b7379 ab9597 cbb8b2 dccbc4"),
    patch=hexa("3a221f 54322a 71483a 8e6049"), cream=hexa("a87c5a cda37a e9c9a0 f5dfbd"),
    pink=hexa("8d5052 b87270 d99a90 ecbcae"), paw=hexa("a98084 d0a9a4 efd3c8 fbe8de"),
    collar=hexa("2f5670 3f7393 5a96b8 86bcd6"), nose=hexa("45262a 6b3f3b 8f5b50 c79a8c"))
TINA = dict(name="tina",
    coat=hexa("38201c 523027 74493a 96664c"), far=hexa("2b1816 3d2420 54342b 6a4638"),
    patch=hexa("4b2b24 6b4334 8c5d45 ad7d5c"), cream=hexa("9a6a48 c09066 ddb383 efd0a4"),
    white=hexa("b39a8c dccabb f7ecdf fffdf8"), pink=hexa("7d5452 a37a74 c7a299 dfc4b8"),
    paw=hexa("8e5f42 b8865c d9ad7c ebc99c"), nose=hexa("45262a 6b3f3b 8f5b50 c79a8c"),
    collar=hexa("2f5670 3f7393 5a96b8 86bcd6"))

NAVY = hexa("0b0b0e 131418 1d1f25 5a4a40")
KIM.update(kind="kim", eyes="tina", k=1, rc=7.2, rh=6.8, boot=(3.4, KIM["paw"]), spry=1.0)
TINA.update(kind="tina", eyes="mini", k=.84, rc=7.3, rh=6.9, boot=(8.5, TINA["cream"]), spry=.45)

# Duque: cocker dourado, orelhas longas, franjas claras nas patas, branco da idade no focinho e nos olhos
DUQUE = dict(name="duque", kind="duque", k=1.1, rc=8.2, rh=7.6, spry=.8,
    coat=hexa("5f2b14 86431b ab602a cc8442"), far=hexa("47200f 632f14 80451e 98592b"),
    gold=hexa("9a6430 c48d4c e2b673 f6d9a2"), white=hexa("a98f7c d2bba6 efe1d0 fffaf2"),
    paw=hexa("9a6430 c48d4c e2b673 f6d9a2"), nose=hexa("17100f 2c1f1e 453634 7d6c69"))
DUQUE["boot"] = (8.5, DUQUE["gold"])
# Pretinho: preto e branco, faixa no focinho, patas salpicadas, ponta do rabo branca, coleira preta, olhos âmbar
PRETINHO = dict(name="pretinho", kind="pretinho", k=1.14, rc=7.4, rh=6.8, spry=1.0,
    coat=hexa("0e0f13 1b1d24 2c2f39 4c5160"), far=hexa("08090c 131419 1f2129 31343f"),
    white=hexa("8f8f98 c0bfc4 ebe8e6 ffffff"), pink=hexa("33292d 4a3a3f 66504f 7c625f"),
    paw=hexa("8f8f98 c0bfc4 ebe8e6 ffffff"), nose=hexa("151113 2a2326 433a3c 8a7d7c"), collar=NAVY)
PRETINHO["boot"] = (7.5, PRETINHO["white"])
# Os três gatos do TrioMiau, com as cores de lá
CAT = dict(kind="cat", k=.94, rc=6.5, rh=6.3)
BELINHA = dict(CAT, name="belinha", spry=.6, coat=hexa("775641 967053 b8926a dcbd94"), far=hexa("4d3a2f 665049 8a6748 a8835e"),
    points=hexa("150f10 231a1a 33272a 4b3a38"), pink=hexa("33272a 4b3a38 5b4440 6d5148"), iris=(142, 200, 236), lid=(226, 196, 150), whisk=(240, 226, 206))
BOB = dict(CAT, name="bob", spry=.5, coat=hexa("b38c68 caa681 ead3b2 fffaf0"), far=hexa("8a6653 a07c5c caa681 dcbd94"),
    points=hexa("1f1513 38251f 523930 6f5041"), pink=hexa("5e3f38 74504a 8d6257 a17468"), iris=(78, 160, 226), lid=(240, 214, 170), whisk=(255, 250, 240))
JUJU = dict(CAT, name="juju", spry=.9, coat=hexa("0d0e16 181a26 262a3b 434a66"), far=hexa("08090f 10111a 1a1d2a 2a2e40"),
    points=hexa("0d0e16 181a26 262a3b 434a66"), pink=hexa("3a2f38 4a3a44 5a4650 6d4d50"), iris=(214, 226, 90), lid=(170, 178, 204), whisk=(170, 178, 204))
for c in (BELINHA, BOB, JUJU): c["paw"] = c["points"]; c["boot"] = (8.0, c["points"])
PETS = [TINA, KIM, DUQUE, PRETINHO, BELINHA, BOB, JUJU]

# --------------------------------------------------------------- formas
def ell(x, y, rx, ry, a=0):
    c, s = math.cos(a), math.sin(a); u, v = (XX - x) * c + (YY - y) * s, -(XX - x) * s + (YY - y) * c
    return (u / rx) ** 2 + (v / ry) ** 2 <= 1.0
def poly(*pts):
    m = np.zeros((H, W), bool); n = len(pts)
    for i in range(n):
        (x1, y1), (x2, y2) = pts[i], pts[(i + 1) % n]
        if y1 == y2: continue
        m ^= ((y1 > YY) != (y2 > YY)) & (XX < (x2 - x1) * (YY - y1) / (y2 - y1) + x1)
    return m
def limb(*pts):  # (x, y, raio): curva suave com espessura variável
    m = np.zeros((H, W), bool); P = [np.array(p, float) for p in pts]; g = lambda i: P[max(0, min(len(P) - 1, i))]
    for i in range(len(P) - 1):
        for t in np.linspace(0, 1, 14):
            a, b, c, d = g(i - 1), g(i), g(i + 1), g(i + 2)
            x, y, r = .5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3)
            m |= (XX - x) ** 2 + (YY - y) ** 2 <= r * r
    return m
def grow(m):
    o = m.copy(); o[1:] |= m[:-1]; o[:-1] |= m[1:]; o[:, 1:] |= m[:, :-1]; o[:, :-1] |= m[:, 1:]; return o

class Frame:
    def __init__(s): s.px = np.zeros((H, W, 4), np.uint8); s.late = []
    def light(s, m, blur):
        blur *= SC; im = Image.fromarray((m * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(blur)); b = np.asarray(im, float) / 255
        gy, gx = np.gradient(b); v = (gx * .55 + gy * .95) * blur * 2.1
        return np.where(v > .42, 3, np.where(v > -.30, 2, np.where(v > -.72, 1, 0)))
    def part(s, m, ramp, marks=(), blur=2.6, line=None, lo=0, hi=3):
        """line = cor do traço que separa esta parte do que já está pintado atrás dela."""
        if line is not None:
            edge = grow(m) & ~m & (s.px[..., 3] > 0); s.px[edge] = (*line, 255)
        lv = np.clip(s.light(m, blur), lo, hi)
        for r, mk in [(ramp, m), *[(r, m & k) for k, r in marks]]:
            for i in range(4): s.px[mk & (lv == i)] = (*r[i], 255)
    def stamp(s, x, y, rows, pal):  # o mapa não muda de tamanho; só o centro dele acompanha o porte
        w, h = max(map(len, rows)) / 2, len(rows) / 2; x, y = (x + w) * SC - w, (y + h) * SC - h
        for j, r in enumerate(rows):
            for i, c in enumerate(r):
                if c in pal:
                    X, Y = int(round(x)) + i + GX, int(round(y)) + j + GY
                    if 0 <= X < W and 0 <= Y < H: s.px[Y, X] = (*pal[c], 255)
    def finish(s):
        a = s.px[..., 3] > 0; s.px[grow(a) & ~a] = (*OUT, 255)
        for q in s.late: s.stamp(*q)  # bigodes: finos demais para ter contorno
        return Image.fromarray(s.px)

# --------------------------------------------------------------- rosto, à mão
EYES = {  # olho direito da personagem na tela; o esquerdo usa "side" quando aberto
 "kim": {
  "open":  ([" ooooo ", "ookkkoo", "okhhkko", "okhkkko", "obkkkwo", " obbbo ", "  ooo  "], 7),
  "side":  ([" ooooo ", "ookkkoo", "okhhkko", "okhkkko", "owkkkbo", " obbbo ", "  ooo  "], 7),
  "half":  (["       ", " ooooo ", "ooooooo", "okhkkko", "obkkkwo", " obbbo ", "  ooo  "], 7),
  "shut":  (["       ", "       ", "       ", "o     o", "oo   oo", " ooooo ", "       "], 7),
  "happy": (["       ", "       ", " ooooo ", "oo   oo", "o     o", "       ", "       "], 7)},
 "tina": {
  "open":  ([" oooo ", "ohhkko", "ohkkko", "okkkko", "obbbbo", " oooo "], 6),
  "side":  ([" oooo ", "ohhkko", "ohkkko", "okkkko", "obbbbo", " oooo "], 6),
  "half":  (["      ", " oooo ", "oooooo", "ohkkko", "obbbbo", " oooo "], 6),
  "shut":  (["      ", "      ", "o    o", "oo  oo", " oooo ", "      "], 6),
  "happy": (["      ", " oooo ", "oo  oo", "o    o", "      ", "      "], 6)},
}
NOSE = ["nmmn", "nNNn", " nn "]
MOUTHS = {"shut": ["o  o  o", " oo oo "], "open": ["ooooooo", "orrrrro", " otTto ", "  ooo  "]}

def head_chi(f, D, x, y, eye="open", mouth="shut", ear=0.0, face=1.4, look=(0, 0)):
    """x, y = centro do crânio. ear > 0 baixa as orelhas; face = quanto o rosto vira para a frente."""
    kim = D["name"] == "kim"; dark, line = D["patch"], D["patch"][0] if kim else D["coat"][0]
    r, q, e = (12.6, 10.4, 1.0) if kim else (10.6, 9.0, .86)
    for s in (-1, 1):  # orelhas enormes, abertas para os lados
        d = ear * 5; tip = (x + s * (17.6 + d * .7) * e, y + (-20.5 + d * 1.7) * e); a = (x + s * 3.2 * e, y - 8.0 * e); b = (x + s * 11.8 * e, y + (0.2 + d * .2) * e)
        mid1 = (x + s * (10 + d * .3) * e, y + (-18 + d) * e); mid2 = (x + s * (17.4 + d * .5) * e, y + (-8.5 + d) * e)
        m = poly(a, mid1, tip, mid2, b)
        if not kim:  # franjas da Tina
            for k, (dx, dy) in enumerate([(19.5, -15), (20.8, -10.5), (19.8, -6), (17.6, -1.6), (14.6, 2.4)]):
                bx, by = x + s * (dx - 6.5 + d * .5) * e, y + (dy - 3 + d) * e
                m |= poly((bx, by - 1.6), (x + s * (dx + 1.6 + d * .5) * e, y + (dy + 2.6 + d) * e), (bx - s * 1.5, by + 4.4))
        f.part(m, dark if kim else D["patch"], blur=1.6, line=OUT)
        c = lambda p, k: (p[0] * k + (x + s * 9.4 * e) * (1 - k), p[1] * k + (y - 8.6 * e) * (1 - k))
        f.part(poly(c(a, .50), c(mid1, .62), c(tip, .66), c(mid2, .56), c(b, .50)), D["pink"], blur=1.4, hi=2)
    skull = ell(x, y, r, q) | ell(x + face * .5, y + 5.2 * e, r * .74, 5.6 * e)
    fx = x + face
    if kim:
        blaze = (np.abs(XX - fx + (YY - y) * .02) < 2.1 + np.clip((YY - y + 2) * .32, 0, 9)) | (YY > y + 5.2)
        cheek = (np.abs(XX - fx) > 6.6) & (YY > y + 3.6) & (YY < y + 8.6)
        marks = [(~blaze, D["patch"]), (cheek, D["cream"])]; ramp = D["coat"]
    else:
        m = m2 = (np.abs(XX - fx) < 1.0 + np.clip((YY - y + 1.0) * .82, 0, 9)) & (YY > y - 1.2)
        cheek = (np.abs(XX - fx) > 4.9) & (YY > y + 4.0)
        marks = [(cheek, D["cream"]), (m, D["white"])]; ramp = D["coat"]
        for s in (-1, 1):  # bochechas peludas
            for dy, l in ((1.2, 2.6), (4.2, 2.6), (7.0, 1.8)): skull |= poly((x + s * (r - 2.2), y + dy - 1.8), (x + s * (r + l - .3), y + dy + 1.9), (x + s * (r - 3.4), y + dy + 2.6))
    f.part(skull, ramp, marks, blur=3.2, line=OUT)
    who = D["eyes"]; E, w = EYES[who][eye]; pal = dict(o=(28, 15, 17), k=(20, 11, 13), h=(255, 255, 255), b=(122, 72, 44) if kim else (104, 58, 36), w=(246, 238, 230))
    gap = 3.4 if kim else 2.6; ey = y - (3 if kim else 2.4)
    for s in (-1, 1):
        ex = fx + (gap if s > 0 else -gap - w + 1) + (0 if s > 0 else .2)
        rows = E if s > 0 else (EYES[who]["side"][0] if eye == "open" else E)
        f.stamp(ex - .5, ey, rows, pal)
        br = D["cream"][3]; f.stamp(ex + (2.5 if kim else 1.5), ey - 2.4, ["bbb" if kim else "bb"], {"b": br})
    N = D["nose"]; f.stamp(fx - 1.8, y + 3.2 * e, NOSE, dict(n=N[0], N=N[1], m=N[2]))
    mo = MOUTHS[mouth]; f.stamp(fx - 3.4, y + 3.2 * e + 3, mo, dict(o=(74, 40, 40), r=(122, 46, 52), t=(232, 134, 138), T=(246, 170, 168)))

EYES["mini"] = {
  "open":  ([" ooo ", "ohhko", "ohkko", "obbbo", " ooo "], 5), "side":  ([" ooo ", "ohhko", "ohkko", "obbbo", " ooo "], 5), "half":  (["     ", "ooooo", "ohkko", "obbbo", " ooo "], 5),
  "shut":  (["     ", "     ", "o   o", " ooo ", "     "], 5), "happy": (["     ", " ooo ", "o   o", "     ", "     "], 5)}
ROUND = {  # olhos do Duque e do Pretinho
  "open":  ([" ooo ", "ohhko", "ohkko", "obbbo", " ooo "], 5), "wide": ([" ooo ", "owwwo", "owkwo", "owwwo", " ooo "], 5),
  "half":  (["     ", "ooooo", "ohkko", "obbbo", " ooo "], 5), "shut": (["     ", "     ", "o   o", " ooo ", "     "], 5), "happy": (["     ", " ooo ", "o   o", "     ", "     "], 5)}
CATEYE = {
  "open":  ([" ooo ", "oikho", "oikko", "oiiio", " ooo "], 5), "wide": ([" ooo ", "oiiio", "oikio", "oiiio", " ooo "], 5), "sly": (["     ", "ooooo", "oikho", " iii ", "     "], 5),
  "half":  (["     ", "ooooo", "oikko", " ooo ", "     "], 5), "shut": (["     ", "     ", "l   l", " lll ", "     "], 5), "happy": (["     ", " lll ", "l   l", "     ", "     "], 5)}
RED = dict(o=(74, 40, 40), r=(122, 46, 52), t=(232, 134, 138), T=(246, 170, 168))

def eyes(f, tab, eye, fx, ey, gap, pal):
    rows, w = tab[eye]
    for s in (-1, 1): f.stamp(fx + (gap if s > 0 else -gap - w + 1) - .5, ey, rows, pal)

def head_duque(f, D, x, y, eye="open", mouth="shut", ear=0.0, face=1.4):
    fx = x + face; coat, gold, white = D["coat"], D["gold"], D["white"]
    skull = ell(x, y, 11.4, 10.4) | ell(fx + .3, y + 6.4, 7.6, 5.8)
    muzzle = ell(fx, y + 7.0, 6.6, 5.6) | (np.abs(XX - fx) < 1.6 + np.clip((YY - y - 1) * .7, 0, 6)) & (YY > y - 1)
    grey = ell(fx - 5.6, y + .2, 4.2, 3.9) | ell(fx + 5.6, y + .2, 4.2, 3.9)
    f.part(skull, coat, [(ell(x, y - 8, 8, 4.4), [coat[1], coat[2], coat[3], gold[2]]), (grey, [gold[1], gold[2], gold[3], white[2]]), (muzzle, white)], blur=3.2, line=OUT)
    v = max(0, ear, .42 if y > -27 * D["k"] else 0) * 1.25  # orelhas: caem pesadas, e voam quando ele corre
    for s in (-1, 1):
        p = [(x + s * 9.6, y - 5.4, 2.8), (x + s * (12.6 + v * 5), y + 1.5 - v * 4, 4.2), (x + s * (13.4 + v * 11), y + 10 - v * 11, 4.8), (x + s * (12.8 + v * 15), y + 15.5 - v * 15, 3.6)]
        m = limb(*p); ex, ey = p[3][:2]
        for dx, dy in ((-3, 4.4), (.4, 5.4), (3.4, 3.6)): m |= poly((ex + dx - 2, ey), (ex + dx + s * v * 2, ey + dy * (1 - v * .4)), (ex + dx + 2.2, ey))
        m |= poly((ex + s * 2, ey - 7), (ex + s * 6.4, ey - 1.6), (ex + s * 1, ey - .5))
        m &= YY < -.6; f.part(m, coat, [((XX - ex) ** 2 + (YY - ey) ** 2 < 44, gold)], blur=2.2, line=OUT)
        for k in range(3):  # ondas do pelo
            wx, wy = p[2][0] + (k - 1) * 2.2, p[2][1] - 3 + k * 2; f.stamp(wx, wy, ["a", " a", "a"], {"a": gold[1]}) if wy < -4 else None
    eyes(f, dict(EYES["tina"], wide=([" wwww ", "wwwwww", "wwkkww", "wwkkww", "wwwwww", " wwww "], 6)), eye, fx, y - 3.4, 2.4, dict(o=(34, 18, 14), k=(18, 10, 10), h=(255, 255, 255), b=(92, 52, 28), w=(250, 244, 236)))
    N = D["nose"]; f.stamp(fx - 2.4, y + 3.4, [" mNN ", "NmNNn", "nNNnn", " nnn "], dict(n=N[0], N=N[1], m=N[3]))
    if mouth == "open": f.stamp(fx - 2.6, y + 8.4, ["ooooo", "otTto", "otTto", " ttt ", " ooo "], RED)
    else: f.stamp(fx - 3.4, y + 8.4, ["o  o  o", " oo oo "], {"o": (96, 66, 56)})

def head_pretinho(f, D, x, y, eye="open", mouth="shut", ear=0.0, face=1.4):
    fx = x + face; coat, white = D["coat"], D["white"]
    for s in (-1, 1):  # orelhas pequenas, com a ponta dobrada
        d = ear * 4
        f.part(poly((x + s * 4.4, y - 7.6), (x + s * 9.4, y - 14.6 + d), (x + s * 15.4, y - 12.4 + d * 1.6), (x + s * 13, y - 5), (x + s * 9.8, y - 2)), coat, blur=1.5, line=OUT)
        f.part(poly((x + s * 9.4, y - 14.6 + d), (x + s * 16.4, y - 12.6 + d * 1.6), (x + s * 17.2, y - 4.4 + d * 1.4), (x + s * 12.6, y - 8.4 + d)), D["pink"] if ear < 0 else [coat[1], coat[2], coat[3], coat[3]], blur=1.3, line=coat[0])
    skull = ell(x, y, 11.0, 10.0) | ell(fx + .3, y + 6.8, 6.9, 5.8)
    blaze = (np.abs(XX - fx - .4) < 1.2 + np.clip((YY - y - 1.5) * .85, 0, 6.6)) & (YY > y - 9)
    f.part(skull, coat, [(blaze, white)], blur=3.0, line=OUT)
    f.stamp(fx - 4, y + 7, ["g", "", " g"], {"g": white[1]}); f.stamp(fx + 4, y + 8, ["g"], {"g": white[1]})
    eyes(f, ROUND, eye, fx, y - 2.8, 2.6, dict(o=(6, 6, 8) if eye not in ("shut", "happy") else (150, 156, 172), k=(14, 10, 10), h=(255, 255, 255), b=(206, 134, 58), w=(250, 240, 220)))
    if eye in ("open", "half"): f.stamp(fx + 5.4, y - .8, ["b"], {"b": (206, 134, 58)}); f.stamp(fx - 6.4, y - .8, ["b"], {"b": (206, 134, 58)})
    N = D["nose"]; f.stamp(fx - 2, y + 3.8, [" mNN ", "nNNNn", " nnn "], dict(n=N[0], N=N[1], m=N[3]))
    if mouth == "open": f.stamp(fx - 2.6, y + 8.0, ["ooooo", "orrro", "otTto", " ttt ", " ooo "], RED)
    else: f.stamp(fx - 3.4, y + 8.0, ["o  o  o", " oo oo "], {"o": (70, 62, 66)})

def head_cat(f, D, x, y, eye="open", mouth="shut", ear=0.0, face=1.0):
    fx = x + face; coat, pt = D["coat"], D["points"]; n = D["name"]; eye = "sly" if n == "belinha" and eye == "open" else eye
    for s in (-1, 1):
        d = max(0, ear) * 9; a, tip, b = (x + s * 2.6, y - 6.6), (x + s * (8.8 + d * .8), y - 16.6 + d), (x + s * 10.2, y - 2.6)
        f.part(poly(a, tip, b), pt, blur=1.5, line=OUT); c = lambda p, k: (p[0] * k + (x + s * 7.4) * (1 - k), p[1] * k + (y - 6) * (1 - k))
        f.part(poly(c(a, .5), c(tip, .66), c(b, .5)), D["pink"], blur=1.2, hi=2)
    skull = ell(x, y, 10.6, 8.8) | ell(x, y + 2.4, 10.4, 6.8); marks = []
    if n == "belinha":
        stripes = (YY < y - 2.4) & (np.round(np.abs(XX - fx)).astype(int) % 3 == 0); marks = [(stripes, pt), (ell(fx, y + 3.0, 9.0, 6.9), pt)]
    elif n == "bob": marks = [(ell(fx, y + 2.9, 6.3, 5.7), pt), (ell(fx, y - 2.4, 2.4, 3), pt)]
    f.part(skull, coat, marks, blur=2.9, line=OUT)
    eyes(f, CATEYE, eye, fx, y - 2.0, 1.9 if n != "juju" else 2.1, dict(o=pt[0], i=D["iris"], k=(10, 8, 10), h=(255, 255, 255), l=D["lid"]))
    f.stamp(fx - .6, y + 3.4, ["nn"], {"n": (150, 98, 92)})
    if mouth == "open": f.stamp(fx - 1.6, y + 4.4, ["wrrw", " tt "], dict(r=(122, 46, 52), t=(232, 134, 138), w=(255, 252, 244)))
    elif mouth == "lick": f.stamp(fx - .6, y + 4.4, ["tt", "tt"], {"t": (232, 134, 138)})
    else: f.stamp(fx - 1.6, y + 4.4, ["o  o", " oo "], {"o": pt[0]})
    for s in (-1, 1): f.late += [(x + s * 11 - (1 if s < 0 else 0), y + 2.4, ["ww"], {"w": D["whisk"]}), (x + s * 10.6 - (1 if s < 0 else 0), y + 5.4, ["ww"], {"w": D["whisk"]})]

HEADS = dict(kim=head_chi, tina=head_chi, duque=head_duque, pretinho=head_pretinho, cat=head_cat)
def head(f, D, x, y, **o):
    if D["kind"] in ("kim", "tina"):
        if o.get("mouth") == "lick": o["mouth"] = "open"
        if o.get("eye") == "wide": o["eye"] = "open"
    elif o.get("mouth") == "lick" and D["kind"] != "cat": o["mouth"] = "open"
    HEADS[D["kind"]](f, D, x, y, **o)

# --------------------------------------------------------------- corpo
def tail(f, D, x, y, ang, curl, n=1.0):
    kind = D["kind"]
    if kind not in ("kim", "tina"):
        rad, L = {"duque": ([2.2, 2.9, 3.0, 2.2, .6], 18.5), "pretinho": ([2.5, 2.3, 2.2, 2.1, 1.7], 20), "cat": ([2.2, 2.1, 2.0, 1.9, 1.8], 22)}[kind]; pts, a = [], ang; curl *= 1.25 if kind == "cat" else 1
        for i in range(5): pts.append((x, min(y, -rad[i]), rad[i])); x += math.cos(a) * L * n / 4; y += math.sin(a) * L * n / 4; a += curl
        m = limb(*pts); ex, ey = pts[4][:2]
        if kind == "duque":
            for i in (1, 2, 3): m |= poly((pts[i][0] - 2, pts[i][1] + 1), (pts[i][0] - 2.6, min(-1, pts[i][1] + 5)), (pts[i][0] + 2, pts[i][1] + 1.4))
            f.part(m, D["coat"], [((XX - ex) ** 2 + (YY - ey) ** 2 < 40, D["gold"])], blur=1.8, line=OUT)
        elif kind == "pretinho": f.part(m, D["coat"], [((XX - ex) ** 2 + (YY - ey) ** 2 < 17, D["white"])], blur=1.8, line=OUT)
        else: f.part(m, D["points"], blur=1.8, line=OUT)
        return
    pts, a, L = [], ang, (17 if D["name"] == "kim" else 15) * n; rad = [2.6, 2.3, 2.1, 1.9, 1.6] if D["name"] == "kim" else [2.4, 3.8, 4.6, 3.8, 1.6]
    for i in range(5): pts.append((x, min(y, -rad[i]), rad[i])); x += math.cos(a) * L / 4; y += math.sin(a) * L / 4; a += curl
    m = limb(*pts)
    if D["name"] == "tina":
        for i in (2, 3, 4):  # pontas soltas da pluma
            px, py, r = pts[i]; m |= poly((px - 2, py + r - 1), (px - 3.6, py + r + 2.4 if py < -8 else py + r - .5), (px + 1.6, py + r - .6)) | poly((px - 1.5, py - r + 1), (px - 3.4, py - r - 1.8), (px + 2, py - r + .6))
        f.part(m, D["patch"], blur=2, line=OUT)
    else:
        bx, by = pts[1][:2]; f.part(m, D["coat"], [((XX - bx) ** 2 + (YY - by) ** 2 < 10, D["patch"])], blur=1.8, line=OUT)

def body(D, C, Hp, hd, nf, ff, nh, fh, tl=(-2.0, .28), lie=0, arch=0, lift=0, **face):
    """C peito, Hp quadril, hd cabeça; nf/ff patas da frente (perto/longe); nh/fh patas de trás."""
    f = Frame(); kind, k = D["kind"], D["k"]; kim, tina = kind == "kim", kind == "tina"
    g = lambda p: (p[0] * k, p[1] * k * (.95 if tina and not lie else 1) + lift)
    C, Hp, hd, nf, ff, nh, fh = map(g, (C, Hp, hd, nf, ff, nh, fh))
    rc, rh = D["rc"], D["rh"]; coat = D["coat"]; ln = OUT if tina else coat[0]; boot, bramp = D["boot"]
    def leg(top, foot, hind, ramp, line, far):
        x, y = foot
        if hind and not lie:
            hock = (x - 2.6 * k, y - 6.2 * k); knee = ((top[0] + hock[0]) / 2 + 3.2 * k, (top[1] + hock[1]) / 2 + .6)
            m = limb((*top, 4.6 if not far else 3.8), (*knee, 3.5), (*hock, 2.1), (x - .6, y - 2, 1.9))
        elif hind: m = limb((x - 6 * k, y - 2.4, 2.2), (x - 1, y - 2.2, 2.0))
        else: m = limb((*top, 3.4), ((top[0] + x) / 2 - (1.0 if not lie else -1), (top[1] + y) / 2 + (0 if not lie else 1.5), 2.5), (x - .4, y - 2.2, 2.1))
        p = ell(x + .9, y - 1.5, 3.1 * {"tina": .95, "duque": 1.25, "pretinho": 1.12, "cat": .92}.get(kind, 1), 1.95); mk = [(YY > y - boot, bramp)]
        if kind == "duque":  # franjas nas patas
            for q in (2, 5): p |= poly((x - 1, y - q - 2.4), (x - 4.6, y - q + 1.6), (x + .5, y - q + .4))
            p &= YY <= y + .4
        if kind == "pretinho": mk.append(((YY > y - boot) & (YY < y - 2) & ((np.round(XX * 3 + YY * 5).astype(int) % 11) == 0), coat))
        f.part(m | p, ramp, mk, blur=1.7, line=line, hi=2 if far else 3)
        f.stamp(x + 1.4, y - 1, ["l"], {"l": D["paw"][0 if kind != "cat" else 3]})
    far = D["far"]; 
    tail(f, D, Hp[0] - rh + 1.4, Hp[1] - (2.4 if not lie else -2.2), *tl)
    leg((Hp[0] + 1.5, Hp[1] + 1), fh, True, far, OUT, True); leg((C[0] + 1.5, C[1] + 2), ff, False, far, OUT, True)
    mid = ((C[0] + Hp[0]) / 2, (C[1] + Hp[1]) / 2 - arch * k)
    torso = limb((*Hp, rh), (*mid, (rc + rh) / 2 - (.9 if arch < 4 else 1.6)), (*C, rc))
    neck = limb((C[0] + .5, C[1] - 1, rc - .8), ((C[0] + hd[0]) / 2 + .3, (C[1] + hd[1]) / 2, 5.6 * k), (hd[0], hd[1] + 3, 5.2 * k))
    if kind in ("tina", "duque"):
        for i in range(3): torso |= poly((Hp[0] - rh + 1 + i, Hp[1] - 2 + i * 3.4), (Hp[0] - rh - 1.6 + i * .8, Hp[1] + 1.4 + i * 3.4), (Hp[0] - rh + 3 + i, Hp[1] + 2 + i * 3.4))
    spots = []
    if kim:
        spots = [((ell(Hp[0] - 1.8, Hp[1] - .6, 3.2, 4.8, .5) | ell(Hp[0] + .4, Hp[1] + .8, 2.6, 2.4)) | ell(Hp[0] + 4.6, Hp[1] - 5.2, 2.0, 1.6), D["patch"]), (ell(mid[0] + 2, mid[1] - 6.2, 4.4, 1.4), [coat[1]] * 2 + [coat[1], coat[2]])]
    elif tina: spots = [(YY > max(C[1], Hp[1]) + 4.6, D["cream"])]
    elif kind == "duque":
        spots = [(YY > max(C[1], Hp[1]) + 5.4, D["gold"])]
        if not lie and arch < 4:
            for q in range(4): bx = mid[0] - 6 + q * 4; torso |= poly((bx - 2.4, mid[1] + 5), (bx - .6, mid[1] + 10.4), (bx + 2.6, mid[1] + 5))
    elif kind == "pretinho": spots = [(YY > max(C[1], Hp[1]) + 5.0, D["white"]), (neck & (YY < C[1] + 4) & (YY - C[1] < (XX - C[0]) * 1.2 + 2.5), D["white"])]
    f.part(torso | neck, coat, spots, blur=3.4, line=OUT)
    # coxa
    th = ell(Hp[0] + .6, Hp[1] + 1.6, 6.6 * k, 6.0 * k, .25) if lie else None
    if lie:
        f.part(th, coat, [((ell(Hp[0] - 1.8, Hp[1] - .6, 3.2, 4.8, .5) | ell(Hp[0] + .4, Hp[1] + .8, 2.6, 2.4)), D["patch"])] if kim else [((YY > -3.4) & (XX > Hp[0]), D["white"])] if kind == "pretinho" else [], blur=2.6, line=None); arc = grow(th) & ~th & torso & (XX > Hp[0] + 1); f.px[arc] = (*coat[0], 255)
        leg(Hp, nh, True, coat, ln, False)
    else:
        leg((Hp[0] + .4, Hp[1] + 1.4), nh, True, coat, None, False)
        if kim: f.part((ell(Hp[0] - 1.8, Hp[1] - .6, 3.2, 4.8, .5) | ell(Hp[0] + .4, Hp[1] + .8, 2.6, 2.4)) & torso, D["patch"], blur=3, lo=1)
        edge = (np.abs(XX - (Hp[0] + 5.6 * k)) < .6) & (YY > Hp[1] + 1) & (YY < Hp[1] + 5.2); f.px[edge & (f.px[..., 3] > 0)] = (*coat[1 if kim else 0], 255)
    m0 = f.px.copy(); leg((C[0] + .4, C[1] + 3), nf, False, coat, ln, False)
    keep = (YY < C[1] + 3.4) & (m0[..., 3] > 0); f.px[keep] = m0[keep]  # o ombro se funde ao peito
    if kind == "duque":  # peito franjado
        x, y = C[0] + 3.2, C[1] - 1; up = 1 if hd[1] < C[1] - 9 else .4
        f.part(poly((x - 6, y - 6 * up), (x - 6, y + 4), (x - 4, y + 3), (x - 2.6, y + 8), (x - .6, y + 5.6), (x + 1.2, y + 8.6), (x + 2.6, y + 4.6), (x + 5, y + 4.4), (x + 5, y - 6 * up)) & (YY < -2.5), D["gold"], blur=2.2)
    if tina:  # peito branco e juba
        x, y = C[0] + 3.4, C[1] - 2.4; up = 1 if hd[1] < C[1] - 9 else .55
        f.part(poly((x - 6, y - 5 * up), (x - 5.4, y + 2.4), (x - 3.8, y + 1.8), (x - 3, y + 6.6), (x - .8, y + 4.6), (x + .8, y + 7.6), (x + 2.2, y + 4), (x + 4.6, y + 4.4), (x + 4.4, y - 5 * up)) & (YY < -2.5), D["white"], blur=2.2)
    if hd[1] < C[1] - 12.5 * k:
        a = math.atan2(hd[1] - C[1], hd[0] - C[0]); cx, cy = C[0] * .66 + hd[0] * .34, C[1] * .66 + hd[1] * .34
        t = (XX - cx) * math.cos(a) + (YY - cy) * math.sin(a); band = (np.abs(t) < (1.2 if kim else 1.6)) & (torso | neck) & (YY < C[1] + 1)
        if "collar" in D and not tina: f.part(band, D["collar"], blur=2.4, lo=1)
    head(f, D, *hd, **face); return f.finish()

# --------------------------------------------------------------- poses e animações
S, PI = math.sin, math.pi
def belly(D, i=0):
    """Barriga para cima, patas balançando."""
    f, k, kind = Frame(), D["k"], D["kind"]; coat = D["coat"]; tum = D.get("white") or D.get("cream") or coat; tum = coat if kind == "cat" else tum
    tail(f, D, -14 * k, -4, PI - .15 + .2 * S(i * 1.6), -.12)
    ramp = D["points"] if kind == "cat" else D["boot"][1]
    for n, (bx, tx) in enumerate(((-9, -12), (4, 2), (-5, -5), (8, 8))):
        w = S(i * PI / 2 + n * 1.7) * 1.6; far = n < 2; tx, ty = tx * k + w, (-21 + (n % 2) * 1.5) * k
        m = limb((bx * k, -9 * k, 3.6 * k), ((bx + tx / k) / 2 * k + 1.6, -15 * k, 2.6), (tx, ty, 2.2)) | ell(tx + .6, ty - .6, 2.9, 2.2); f.part(m, D["far"] if far else coat, [(YY < ty + 5, ramp)], blur=1.7, line=OUT)
    body_ = limb((-10 * k, -D["rh"] + .4, D["rh"]), (0, -7.0 * k, 6.6 * k), (9 * k, -D["rc"] + .3, D["rc"])); f.part(body_, coat, [(ell(-1 * k, -12.4 * k, 9.5 * k, 3.6), tum)], blur=3.2, line=OUT)
    head(f, D, 17 * k, -10.5 * k + (1 if i % 2 else 0), eye="happy", mouth="open" if kind != "cat" else "shut", ear=.35); return f.finish()
def stand(D, i=0, **o):
    d = dict(C=(9, -18), Hp=(-9, -17), hd=(14, -34), nf=(8, 0), ff=(13, 0), nh=(-10, 0), fh=(-5, 0)); d.update(o); return body(D, **d)
def lying(D, b=0, **o):
    d = dict(C=(6, -9 - b), Hp=(-11, -8.4 - b * .6), hd=(12, -25 - b), nf=(17, 0), ff=(20, -.6), nh=(-2, 0), fh=(1, -.5), lie=1, tl=(PI - .1, .12)); d.update(o); return body(D, **d)
def sitting(D, b=0, **o):
    d = dict(C=(5, -18 - b), Hp=(-5, -8), hd=(9, -35 - b), nf=(8, 0), ff=(13, 0), nh=(3, 0), fh=(6, -.4), lie=1, tl=(PI + .1, .42)); d.update(o); return body(D, **d)

def step(k):  # ciclo da pata: 60% no chão, 40% no ar
    k %= 1; return (7 - k / .6 * 14, 0) if k < .6 else (-7 + (k - .6) / .4 * 14, -S((k - .6) / .4 * PI) * 5)
def walk(D, k, **o):
    a, b, c, d = step(k), step(k + .5), step(k + .75), step(k + .25); h = round(S(k * 4 * PI) * .8)
    return stand(D, nf=(8 + a[0], a[1]), ff=(12 + b[0], b[1]), nh=(-10 + c[0], c[1]), fh=(-6 + d[0], d[1]), hd=(14, -34 + h), C=(9, -18 + h * .5), tl=(-2.1 + .15 * S(k * 2 * PI), .3), **o)
def run(D, k, **o):
    e, c = S(k * 2 * PI), math.cos(k * 2 * PI); up = lambda v: min(0, v)
    return stand(D, C=(9 + e * 2, -18 + c * 1.5), Hp=(-9 - e * 2, -18 - c * 1.5), arch=max(0, -e * 3), hd=(16 + e * 2, -32 + c), nf=(11 + e * 10, up(-4 - c * 5)), ff=(14 + e * 9, up(-2 - c * 5)),
                 nh=(-12 - e * 9, up(-3 + c * 5)), fh=(-8 - e * 9, up(-1 + c * 5)), lift=-max(0, e) * 3, tl=(PI + .5, .1), ear=.5, mouth="open", **o)

def animations(D, size=None):
    scale(size or SIZE[D["name"]])
    kim, w, A = D["spry"] > .7, D["spry"], {}; cat = D["kind"] == "cat"  # kim = ritmo ligeiro
    wag = lambda i, n, amp=.5: (-2.0 + w * amp * S(i / n * 2 * PI), .28)
    A["sleep"] = [(lying(D, b, hd=(12, -11 - b * .5), eye="shut", ear=.55, tl=(PI - .2, -.35)), d) for b, d in ((0, 900), (.6, 500), (1.2, 900), (.6, 500))]
    r = lambda **o: lying(D, **o)
    A["rest"] = [(r(), 1500), (r(b=.6), 900), (r(eye="half"), 90), (r(eye="shut"), 140 if kim else 420), (r(eye="half"), 90), (r(b=.6), 1300), (r(face=-.6), 1200), (r(b=.6, face=-.6), 900)]
    A["sit"] = [(sitting(D, .5 if i in (1, 2) else 0, tl=(PI + .1 + w * .45 * S(i / 4 * 2 * PI), .42), mouth="open" if kim and not cat else "shut", eye="happy" if i > 5 else "open"), 130 if kim else 260) for i in range(8)]
    A["stand"] = [(stand(D, tl=wag(i, 4), hd=(14, -34 - (i % 4 in (1, 2)) * .6), eye="shut" if i == 7 else "open"), 140 if kim else 260) for i in range(8)]
    A["walk"] = [(walk(D, i / 8), 85 if kim else 110) for i in range(8)]
    A["run"] = [(run(D, i / 6), 65 if kim else 80) for i in range(6)]
    bw = lambda i, **o: body(D, C=(10, -8), Hp=(-8, -18), hd=(16, -17 + (i % 2) * .6), nf=(21, 0), ff=(24, -.6), nh=(-9, 0), fh=(-4, 0), tl=(-1.8 + w * .55 * S(i / 4 * 2 * PI), .2), **o)
    hop = lambda h: stand(D, lift=-h, hd=(14, -35), nf=(12, -h * .1), ff=(17, 0), nh=(-13, 0), fh=(-9, 0), tl=(-1.7, .2), mouth="open", eye="happy", ear=.3)
    A["play"] = [(bw(i, mouth="open"), 90 if kim else 170) for i in range(8)] + [(hop(h), 75 if kim else 95) for h in ((3, 7, 9, 7, 3) if kim else (2, 4, 4, 2))]
    A["hunt"] = [(body(D, C=(8, -9), Hp=(-9 + d, -12.5), hd=(16, -20), nf=(15, 0), ff=(19, -.6), nh=(-6 + d * .4, 0), fh=(-1, 0), tl=(PI + .65 + d * .12, .05), ear=-.12), 110) for d in ((0, 0, 0, 0, 1, -1, 1, -1) if kim else (0, 0, 0, 0, 0, 0, 1, 0))]
    A["pounce"] = [(stand(D, lift=-h, C=(10, -20), Hp=(-9, -16), hd=(16, -36), nf=(19, -9), ff=(22, -7), nh=(-14, -1), fh=(-10, 0), tl=(PI + .7, .1), mouth="open", ear=.2), 90) for h in (3, 8, 11, 11, 8, 3)]
    A["bow"] = [(body(D, C=(10, -8 - b), Hp=(-8, -18), hd=(16, -14 - b), nf=(21, 0), ff=(24, -.6), nh=(-9, 0), fh=(-4, 0), tl=(-1.8 + t * w, .2), eye="shut", ear=.35), 420) for b, t in ((0, 0), (0, .2), (.7, 0), (.7, -.2))]
    A["back"] = [(body(D, C=(8, -19 - b), Hp=(-8, -15.5), hd=(13, -36 - b), nf=(8, 0), ff=(13, 0), nh=(-27, 0), fh=(-3, 0), tl=(-2.3, .25), eye="shut", ear=.15), 700) for b in (0, .7)]
    A["arch"] = [(body(D, C=(6, -16), Hp=(-10, -16), hd=(18, -17 + b), nf=(5, 0), ff=(9, 0), nh=(-9, 0), fh=(-5, 0), arch=(9 if kim else 13) + b, tl=(PI - .75, .35), eye="shut", ear=.5), 700) for b in (0, 1)]
    # pede atenção: sentado, acena com a pata
    A["beg"] = [(sitting(D, .4 if i % 2 else 0, nf=(14 + a, -11 - a), tl=(PI + .1 + w * .45 * S(i / 2 * PI), .42), mouth="shut" if cat else "open", eye="happy" if i == 3 else "open"), 170) for i, a in enumerate((0, 2, 0, 2))]
    A["belly"] = [(belly(D, i), 190) for i in range(4)]
    if cat:  # arrepiado: dorso alto, rabo em pé, orelhas para trás
        A["scared"] = [(body(D, C=(6 + d, -16), Hp=(-9 + d, -17), hd=(16 + d, -19), nf=(6, 0), ff=(10, 0), nh=(-9, 0), fh=(-5, 0), arch=8, tl=(-1.75, .02), eye="open", ear=.85, mouth="open"), 90) for d in (0, .8)]
    else:  # encolhido, tremendo, rabo baixo
        A["scared"] = [(lying(D, 0, C=(6 + d, -10), Hp=(-10 + d, -9.5), hd=(11 + d, -20), eye="wide", ear=.6 if D["kind"] != "duque" else .15, tl=(PI - .5, -.3)), 70) for d in (-.5, .5)]
    A["groom"] = [(sitting(D, 0, hd=(9, -33 + a), nf=(13, -17 + a), eye="shut", mouth="lick", tl=(PI + .1, .42)), 210) for a in (0, 1.4, 0, 1.4)]
    return A

def extras():
    P = {"o": OUT, "r": (214, 64, 84), "R": (240, 108, 118), "p": (255, 190, 190), "w": (255, 252, 244), "z": (255, 252, 244), "c": (246, 226, 190), "C": (222, 184, 136), "m": (190, 128, 84), "b": (150, 104, 74), "y": (255, 214, 120)}
    maps = {
      "heart": [[" ooo ooo ", "orRRorrro", "oRprrrrro", "orrrrrrro", " orrrrro ", "  orrro  ", "   oro   ", "    o    "]],
      "z": [["ooooooo", "ozzzzzo", "ooozzoo", " ozzo  ", "oozzooo", "ozzzzzo", "ooooooo"]],
      "moth": [[l + c + l[::-1] for l, c in f] for f in (  # metade esquerda + coluna do corpo
        [(" ooo   ", " "), ("oCCco  ", " "), ("oCmmCoo", "o"), ("oCmyCCo", "b"), (" oCCCCc", "b"), ("  oooCc", "b"), ("  occCo", "b"), (" ocmco ", "b"), ("  oco  ", "o"), ("   o   ", " ")],
        [("   oo  ", " "), ("  oCco ", " "), ("  oCmCo", "o"), ("  oCyCo", "b"), ("   oCCc", "b"), ("   oCCo", "b"), ("   ocCo", "b"), ("    oo ", "b"), ("       ", "o"), ("       ", " ")])],
    }
    P.update({"y": (255, 214, 120), "g": (150, 200, 70), "G": (190, 228, 100), "d": (104, 150, 52), "n": (74, 144, 226), "N": (140, 190, 246)})
    maps["ball"] = [["  ooooo  ", " oGGggwo ", "oGGggwggo", "oGggwgggo", "oggwggggo", "ogwggggdo", "owggggddo", " ogggddo ", "  ooooo  "], ["  ooooo  ", " owggggo ", "oGwggggdo", "oGGwggggo", "oGggwgggo", "oggggwggo", "ogggggwdo", " ogggdwo ", "  ooooo  "]]
    maps["bang"] = [["ooooo", "oyyyo", "oyyyo", "oyyyo", " oyo ", " ooo ", " oyo ", " ooo "]]
    maps["note"] = [["  oooooo", "  onnnNo", "  onoono", "  ono no", " oono no", "onNoonNo", "onnoonno", " oo  oo "]]
    # nuvem de briga de brincadeira
    cl = []; scale(1)
    for q in (0, 1):
        f = Frame(); m = ell(0, -20, 19, 11)
        for a in range(9): m |= ell(math.cos(a * .698 + q * .35) * 18, -20 + math.sin(a * .698 + q * .35) * 9.5, 9 + (a + q) % 3, 7.5 + (a * 2 + q) % 3)
        f.part(m, hexa("a9a49c cbc6bd eae6dd ffffff"), blur=3.6); [f.stamp(sx, sy, ["aa", "  a"], {"a": (120, 108, 104)}) for sx, sy in ((-14 + 3 * q, -24), (6, -28 + 4 * q), (10 - 5 * q, -15), (-6, -13))]
        im = f.finish(); cl.append(im.crop((GX - 32, GY - 42, GX + 32, GY)))
    out = {}; im = Image.new("RGBA", (128, 42)); [im.paste(c, (64 * i, 0)) for i, c in enumerate(cl)]; out["cloud"] = (im, 64, 42, 2)
    for n, frames in maps.items():
        w, h = max(len(r) for f in frames for r in f), max(len(f) for f in frames); im = Image.new("RGBA", (w * len(frames), h))
        for k, f in enumerate(frames):
            for y, r in enumerate(f):
                for x, c in enumerate(r):
                    if c in P: im.putpixel((x + k * w, y), (*P[c], 255))
        out[n] = (im, w, h, len(frames))
    return out

def main():
    dst = ROOT / "assets/sprites"; dst.mkdir(parents=True, exist_ok=True); meta = {"w": W, "h": H, "gx": GX, "gy": GY, "dogs": {}, "tall": {}, "size": {}, "span": {}, "fx": {}}
    for D in PETS:
        A = animations(D); cols = max(map(len, A.values())); sheet = Image.new("RGBA", (W * cols, H * len(A))); info = {}
        for r, (n, fr) in enumerate(A.items()):
            for c, (im, _) in enumerate(fr): sheet.paste(im, (c * W, r * H))
            info[n] = {"row": r, "ms": [d for _, d in fr]}
        sheet.quantize(255, method=Image.Quantize.FASTOCTREE).save(dst / f"{D['name']}.png", optimize=True) if len(sheet.getcolors(1 << 20)) <= 255 else sheet.save(dst / f"{D['name']}.png", optimize=True)
        box = A["sit"][0][0].getbbox(); meta["dogs"][D["name"]] = info; meta["tall"][D["name"]] = GY - box[1]
        lie = [im.getbbox() for n in ("sleep", "rest", "sit") for im, _ in A[n]]; meta["span"][D["name"]] = [GX - min(b[0] for b in lie), max(b[2] for b in lie) - GX]  # quanto ocupa para trás e para a frente
        meta["size"][D["name"]] = [round(D["k"] * SC, 3), int(D["spry"] > .7)]  # tamanho do passo e ritmo ligeiro
        for n, fr in A.items():
            for im, _ in fr: b = im.getbbox(); assert b[0] > 0 and b[1] > 0 and b[2] < W, f"{D['name']}/{n} não cabe no quadro: {b}"
    for n, (im, w, h, k) in extras().items(): im.save(dst / f"{n}.png", optimize=True); meta["fx"][n] = {"w": w, "h": h, "n": k}
    (dst / "sprites.json").write_text(json.dumps(meta, separators=(",", ":")) + "\n")  # tamanho do quadro, linha e duração (ms) de cada animação
    icons(*(animations(dict(D, eyes=D["name"]), 1)["sit"][0][0] for D in (TINA, KIM))); print("folhas em", dst)

def icons(t, k):
    """Ícone do app: as duas lado a lado, em grade de 32 px ampliada sem suavizar."""
    N, im = 64, Image.new("RGBA", (64, 64)); g = (65, 102, 90, 255); px = im.load()
    for y in range(N):
        for x in range(N):
            dx, dy = max(12 - x, x - (N - 13), 0), max(12 - y, y - (N - 13), 0)
            if dx * dx + dy * dy <= 156: px[x, y] = g if y < 54 else (55, 88, 77, 255)
    mask = im.getchannel("A"); lay = Image.new("RGBA", (N, N)); 
    tt = t.transpose(Image.Transpose.FLIP_LEFT_RIGHT); kt, ty = k.getbbox()[1], tt.getbbox()[1]
    lay.alpha_composite(k.crop((GX - 12, kt, GX + 30, kt + 56)), (23, 6)); lay.alpha_composite(tt.crop((W - GX - 28, ty, W - GX + 14, ty + 44)), (0, 20))
    im = Image.alpha_composite(im, Image.composite(lay, Image.new("RGBA", (N, N)), mask))
    dst = ROOT / "assets/icons"; big = im.resize((512, 512), Image.Resampling.NEAREST)
    big.save(ROOT / "assets/icons/pomodengo.png", optimize=True); im.resize((128, 128), 0).save(dst / "128x128.png")
    im.resize((256, 256), 0).save(dst / "icon.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])

if __name__ == "__main__": main()
