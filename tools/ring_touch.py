#!/usr/bin/env python3
# SPDX-License-Identifier: MIT-0
# Copyright (c) 2026 Koen De Vleeschauwer
"""The touch on the round panel, for the ring as a rotary encoder: the
samples of boards/esp32c3's ring_touch firmware (lines `s MS DOWN X Y`)
per stroke, from the touch-down to the lift.

    tools/ring_touch.py /dev/ttyACM0 LOG   record into LOG until Ctrl-C, then analyse
    tools/ring_touch.py LOG                analyse a log

Per stroke: the samples, the interval, the radius (min, mean, max), the
travel along the ring in degrees (net, and the path, back and forth
counted), the distance from the touch-down, a
kind: tap (never 15 px from the touch-down), rest (the same, held longer
than 300 ms) or drag. Then, over all strokes: the radii of the samples,
the largest reached (the edge a finger reaches); the jitter of the rests
(after their first 100 ms) in pixels and in degrees at their radius; the
drags: their travel in degrees (Samsung: 4 to 5 detents of 15 degrees a
motion) and their spread in radius (the band a finger keeps to).

Needs pyserial to record."""

import math
import statistics as st
import sys

CX = CY = 119.5
TAP_PX = 15
TAP_MS = 300


def record(port, path):
    import serial

    with serial.Serial(port, 115200, timeout=0.1) as s, open(path, "w") as f:
        print(f"recording {port} into {path}; Ctrl-C to stop")
        try:
            while True:
                line = s.readline().decode(errors="replace")
                if line:
                    f.write(line)
                    f.flush()
                    print(line, end="")
        except KeyboardInterrupt:
            print()


def strokes(path):
    out, cur = [], []
    for line in open(path, errors="replace"):
        p = line.split()
        if len(p) != 5 or p[0] != "s":
            continue
        ms, down, x, y = (int(v) for v in p[1:])
        cur.append((ms, down, x, y))
        if not down:
            out.append(cur)
            cur = []
    return out


def polar(x, y):
    dx, dy = x - CX, y - CY
    return math.hypot(dx, dy), math.degrees(math.atan2(dy, dx)) % 360


def travel(angles):
    t = 0.0
    for a, b in zip(angles, angles[1:]):
        t += (b - a + 180) % 360 - 180
    return t


def path_deg(angles):
    return sum(abs((b - a + 180) % 360 - 180) for a, b in zip(angles, angles[1:]))


def runs(angles, back=5.0):
    """The runs of one direction: a reversal ends a run once the finger
    has gone back more than `back` degrees; the length of each run."""
    out, run, extreme, sign = [], 0.0, 0.0, 0
    pos = 0.0
    for a, b in zip(angles, angles[1:]):
        step = (b - a + 180) % 360 - 180
        pos += step
        if sign == 0:
            if abs(pos) > back:
                sign = 1 if pos > 0 else -1
                extreme = pos
                start = 0.0
            continue
        if (pos - extreme) * sign > 0:
            extreme = pos
        elif (extreme - pos) * sign > back:
            out.append(abs(extreme - start))
            start, sign, extreme = extreme, -sign, pos
    if sign:
        out.append(abs(extreme - start))
    return out


def q(v):
    v = sorted(v)
    return f"min {v[0]:.1f} q1 {v[len(v) // 4]:.1f} median {st.median(v):.1f} q3 {v[3 * len(v) // 4]:.1f} max {v[-1]:.1f}"


def analyse(path):
    rows, rests, drags, radii = [], [], [], []
    for s in strokes(path):
        d = [p for p in s if p[1]] or s
        t0, _, x0, y0 = d[0]
        pol = [polar(x, y) for _, _, x, y in d]
        r = [a for a, _ in pol]
        radii += r
        far = max(math.hypot(x - x0, y - y0) for _, _, x, y in d)
        ms = s[-1][0] - t0
        dt = [b[0] - a[0] for a, b in zip(s, s[1:])]
        kind = "drag" if far > TAP_PX else ("rest" if ms > TAP_MS else "tap")
        ang = [a for _, a in pol]
        tr, pa = travel(ang), path_deg(ang)
        rows.append((kind, len(s), ms, st.median(dt) if dt else 0, min(r), st.mean(r), max(r), tr, pa, far))
        if kind == "rest":
            held = [p for p in d if p[0] - t0 >= 100]
            if len(held) > 2:
                xs, ys = [p[2] for p in held], [p[3] for p in held]
                rm = st.mean(polar(x, y)[0] for _, _, x, y in held)
                sx, sy = st.pstdev(xs), st.pstdev(ys)
                rests.append((rm, sx, sy, math.degrees(math.hypot(sx, sy) / max(rm, 1))))
        if kind == "drag":
            drags.append((abs(tr), max(r) - min(r), st.mean(r), pa, runs(ang)))

    print("kind  samples    ms   dt   r min  mean   max   net   path  from down")
    for k, n, ms, dt, a, m, b, tr, pa, far in rows:
        print(f"{k:5} {n:7} {ms:5} {dt:4}  {a:6.1f} {m:5.1f} {b:5.1f} {tr:6.1f} {pa:6.1f} {far:6.1f}")
    print()
    if radii:
        print(f"radius of all samples: {q(radii)}")
        bins = {}
        for r in radii:
            bins[int(r) // 8 * 8] = bins.get(int(r) // 8 * 8, 0) + 1
        for b in sorted(bins):
            print(f"  r {b:3}..{b + 7:3}: {bins[b]}")
    if rests:
        print("rests: radius, jitter x, y (px, std), in degrees at the radius")
        for rm, sx, sy, deg in rests:
            print(f"  r {rm:5.1f}: {sx:.2f} {sy:.2f} px, {deg:.2f} deg")
    if drags:
        print(f"drags: net travel, degrees: {q([d[0] for d in drags])}")
        print(f"drags: path, degrees: {q([d[3] for d in drags])}")
        rl = [x for d in drags for x in d[4]]
        if rl:
            print(f"runs of one direction (reversal > 5 deg), degrees: {q(rl)} ({len(rl)} runs)")
        print(f"drags: spread in radius, px: {q([d[1] for d in drags])}")
        print(f"drags: mean radius, px: {q([d[2] for d in drags])}")


def main():
    a = sys.argv[1:]
    if len(a) == 2 and a[0].startswith("/dev/"):
        record(a[0], a[1])
        analyse(a[1])
    elif len(a) == 1:
        analyse(a[0])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
