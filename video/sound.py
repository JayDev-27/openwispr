"""Music and sound effects for the launch film, made from scratch. Usage: sound.py out.wav (needs numpy)"""
import sys, wave
import numpy as np
SR, L = 48000, 34.0; N = int(SR * L); rng = np.random.default_rng(7)
music, drums, fx, send = (np.zeros((N, 2)) for _ in range(4))
T = lambda d: np.arange(int(d * SR)) / SR
hz = lambda m: 440 * 2 ** ((m - 69) / 12)
def put(bus, t, s, g=1.0, pan=0.0, wet=0.0):
    i = int(t * SR); s = s[: max(0, N - i)]
    if i < 0 or not len(s): return
    st = np.stack([s * np.cos((pan + 1) * np.pi / 4), s * np.sin((pan + 1) * np.pi / 4)], 1) * g * 1.414
    bus[i:i + len(s)] += st
    if wet: send[i:i + len(s)] += st * wet
def band(x, lo, hi):  # zero-phase band filter with soft edges
    X = np.fft.rfft(x, axis=0); f = np.fft.rfftfreq(len(x), 1 / SR) + 1e-9
    m = 1 / (1 + (lo / f) ** 4) / (1 + (f / hi) ** 4); return np.fft.irfft(X * (m if x.ndim == 1 else m[:, None]), len(x), axis=0)
noise = lambda d: rng.standard_normal(int(d * SR))
def fade(s, a=0.004, r=0.02):
    n, m = max(1, int(a * SR)), max(1, int(r * SR)); s = s.copy(); s[:n] *= np.linspace(0, 1, n); s[-m:] *= np.linspace(1, 0, m); return s

# ---- instruments
def kick(): t = T(0.34); return fade(np.tanh(1.8 * np.sin(2 * np.pi * (46 * t + 105 * 0.028 * (1 - np.exp(-t / 0.028)))) * np.exp(-t * 11)), 0.001)
def clap(): t = T(0.24); e = sum(np.exp(-np.maximum(t - d, 0) * 70) * (t >= d) for d in (0, .011, .022)) + 0.7 * np.exp(-t * 17); return fade(band(noise(0.24), 900, 7500) * e * 0.5, 0.001)
def hat(o=0): d = 0.2 if o else 0.055; t = T(d); return fade(band(noise(d), 7500, 17000) * np.exp(-t * (18 if o else 75)), 0.001)
def pluck(m, d=0.55, b=1.0): t = T(d); f = hz(m); return fade((np.sin(2*np.pi*f*t + 2.2*b*np.exp(-t*16)*np.sin(2*np.pi*f*2*t)) + .28*np.sin(2*np.pi*f*3.99*t)*np.exp(-t*22)) * np.exp(-t * 6.5), 0.002)
def keys(m, d): t = T(d); f = hz(m); v = 1 + .06*np.sin(2*np.pi*4.6*t); return fade((np.sin(2*np.pi*f*t + 1.1*np.exp(-t*3)*np.sin(2*np.pi*f*t)) + .25*np.sin(2*np.pi*f*2*t)*np.exp(-t*4)) * np.exp(-t*1.1) * v, 0.008, 0.12)
def pad(m, d):
    t = T(d); s = sum(np.sin(2*np.pi*hz(m + c)*k*t + p) / k**1.7 for c, p in ((-.07, 0), (.07, 1.3)) for k in (1, 2, 3, 4)); return fade(s * .3, min(.5, d/3), min(.6, d/3))
def bass(m, d): t = T(d); f = hz(m); return fade(np.tanh(1.5*(np.sin(2*np.pi*f*t) + .35*np.sin(4*np.pi*f*t)*np.exp(-t*9))) * np.exp(-t*2.2), 0.004, 0.04)
# ---- effects
def sweep(d, lo, hi, up=True, peak=.8):  # airy whoosh
    n = noise(d); t = np.linspace(0, 1, len(n)); a, b, c = band(n, lo, lo*3), band(n, lo*2.5, hi*.6), band(n, hi*.45, hi); p = t if up else 1 - t
    return (a*(1-p) + b*np.sin(np.pi*p) + c*p*.8) * np.where(t < peak, (t/peak)**2.4, ((1-t)/(1-peak))**1.6)
def pop(m, d=.12): t = T(d); return fade(np.sin(2*np.pi*(hz(m)*t + hz(m)*.5*.012*(1-np.exp(-t/.012)))) * np.exp(-t*38), .001)
def click(f=2600, d=.05): t = T(d); return fade(band(noise(d), 1500, 9000)*np.exp(-t*210)*.8 + np.sin(2*np.pi*f*t)*np.exp(-t*140)*.35, .0005)
def thock(up=False): t = T(.13); return fade(np.sin(2*np.pi*(230 if up else 165)*t)*np.exp(-t*48) + band(noise(.13), 1200, 6000)*np.exp(-t*150)*.7, .0005)
def boom(d=1.4): t = T(d); return fade(np.tanh(1.6*np.sin(2*np.pi*(38*t + 70*.06*(1-np.exp(-t/.06)))) * np.exp(-t*3.2)), .002, .2)
def shimmer(ms, d=1.6): return sum(np.pad(pluck(m, d, .5), (int(i*.045*SR), 0))[:int(d*SR)] for i, m in enumerate(ms))

# ---- the song: 120 beats a minute, so every cut in the film lands on a beat
CH = [([53, 60, 64, 67, 69], 41), ([52, 59, 62, 67, 71], 40), ([50, 57, 60, 64, 65], 38), ([55, 59, 62, 65, 69], 43)]
B = .5; pump = np.ones(N)
def groove(a, b, full=True):
    for k in range(int(a / B), int(b / B)):
        t = k * B; put(drums, t, kick(), .8); n = int(.3 * SR); i = int(t * SR); m = min(n, N - i); pump[i:i+m] = np.minimum(pump[i:i+m], .38 + .62*np.linspace(0, 1, n)[:m]**.7)
        if k % 2: put(drums, t, clap(), .5, wet=.12)
        if full:
            put(drums, t + .25, hat(1), .22, .2)
            for q, g in ((0, .1), (.125, .15), (.375, .17)): put(drums, t + q + (.012 if q % .25 else 0), hat(), g, -.25)
for bar in range(17):
    t0 = bar * 2; notes, root = CH[bar % 4]
    quiet = bar in (6,); last = bar == 16
    for i, m in enumerate(notes): put(music, t0, pad(m, 2.5 if not last else 2.0), .075 if not quiet else .05, (i-2)*.3, .35)
    if bar >= 1 and not quiet and not last:
        for q in (0, .75, 1.25): [put(music, t0 + q, keys(m + 12, .6), .055, (i-2)*.22, .2) for i, m in enumerate(notes[1:])]
        for q, d, o in ((0, .4, 0), (.5, .2, 0), (.75, .25, 12), (1.25, .3, 0), (1.625, .3, 7)): put(music, t0 + q, bass(root, d) if not o else bass(root + o, d), .3)
    if bar >= 2 and not quiet and not last:
        for k, s in enumerate([4, 2, 3, 1, 4, 3, 2, 4]): put(music, t0 + k*.25 + (.01 if k % 2 else 0), pluck(notes[s] + 12 + (12 if k in (0, 5) else 0)), .062 if not 8 <= bar < 9 else .09, .5*np.sin(bar*8+k), .4)
groove(2, 11.5); groove(14, 30); groove(30.5, 32)
for m in (41, 53, 60, 64, 67, 69, 76): put(music, 32, keys(m, 2), .12, wet=.5)

# ---- effects, at the film's own times
put(fx, 0, boom(1.8), .55); put(fx, 0.02, shimmer([76, 79, 83, 88]), .07, wet=.8)
def flood(t, d=.56): put(fx, t, sweep(d, 250, 9000, True, .85), .34); put(fx, t + d - .02, boom(.9), .5)
put(fx, 1.1, sweep(.95, 200, 7000, True, .75), .3)
def letters(t, n, m=72, st=.038): [put(fx, t + i*st, pop(m + [0, 2, 4, 7, 9, 12, 14, 16][i % 8]), .1, (i/n - .5)*.8, .15) for i in range(n)]
letters(1.99, 11); put(fx, 2.5, sweep(.5, 2500, 9000, True, .6), .07)
put(fx, 3.6, sweep(.62, 300, 8000, False, .5), .28)
letters(4.3, 4, 67); put(fx, 4.46, thock(), .65, -.4); put(fx, 6.38, thock(True), .55, -.4); letters(5.04, 5, 69)
for i in range(10): put(fx, 4.8 + i*.145, pop(79 + [0, 3, 5, 7, 10][i % 5], .08), .1, -.4 + i*.08, .1)
put(fx, 6.42, sweep(.3, 1800, 9000, False, .3), .16); letters(6.74, 4, 84, .05); put(fx, 7.12, shimmer([84, 91], .7), .13, wet=.5)
put(fx, 7.99, click(), .55, .3); flood(8.04)
letters(8.6, 7, 64); put(fx, 9.5, pop(60, .2), .3); put(fx, 9.5, pop(72, .2), .16); letters(10.25, 10, 67, .03); flood(11.12, .5)
t = T(1.95); f = 660 * 2 ** (-2.6 * t / 1.95); put(fx, 12.05, fade(np.sin(2*np.pi*np.cumsum(f)/SR) * (.4 + .6*(np.sin(2*np.pi*15*t) > 0)), .05, .05), .05, wet=.5)
for i in range(28): put(fx, 12.05 + 1.95*(i/28)**.85, click(3400 - i*70, .03), .16, np.sin(i)*.5)
put(fx, 14, boom(1.6), .75); put(fx, 14, shimmer([72, 79, 84, 88, 91], 2), .13, wet=.9); flood(15.05)
put(fx, 15.5, sweep(.5, 200, 5000, False, .4), .2); put(fx, 15.5, band(noise(2.7), 1500, 9000) * (rng.random(int(2.7*SR)) > .9994) * 6, .12); letters(15.85, 9, 65); letters(16.18, 13, 69, .03)
put(fx, 18.05, sweep(.55, 300, 8000, True, .8), .26)
for i in range(1, 7): put(fx, 18.4 + i, sweep(.42, 350, 9000, bool(i % 2), .55), .24, (-1)**i*.3)
for i in range(16): put(fx, 18.6 + i*.045, click(3000 + (i % 3)*300, .03), .13, .2)
put(fx, 19.92, pop(76), .25); put(fx, 20.62, sweep(.2, 2000, 8000), .12); put(fx, 20.98, pop(84, .2), .28, wet=.3)
for a in (21.62, 21.92, 22.2): put(fx, a, click(2200), .35)
put(fx, 22.92, pop(72), .25); [put(fx, 23.8 + i*.07, pop(76 + i*4), .2, .3) for i in range(4)]; put(fx, 24.8, sweep(.24, 500, 5000), .1, -.4); put(fx, 25.05, thock(), .3, -.5)
flood(25.2, .42); [put(fx, 25.66 + i*.09, click(1500 + (i % 2)*500, .04), .3*(1 - i/34), .4, .1) for i in range(20)]; put(fx, 25.72, thock(), .5); put(fx, 25.98, thock(), .5); flood(27.2, .42)
put(fx, 27.6, boom(1.2), .55); letters(27.62, 19, 72, .024); put(fx, 27.62, shimmer([77, 81, 84, 88, 93]), .1, wet=.7); [put(fx, 27.65 + i*.03, pop(60 + i*2), .07, rng.uniform(-.8, .8)) for i in range(14)]
flood(30.1, .5); put(fx, 30.66, pop(60, .2), .35); letters(30.86, 10, 72); put(fx, 31.5, pop(79), .16); put(fx, 31.78, click(), .3); put(fx, 32, shimmer([77, 84, 88, 93, 96], 1.9), .12, wet=.9)

# ---- mix: a short bright room, side-chained music, gentle limiting
n = int(1.7 * SR); ir = rng.standard_normal((n, 2)) * np.exp(-np.arange(n) / SR * 3.6)[:, None]; ir = band(ir, 250, 7000); ir /= np.sqrt((ir**2).sum(0)); M = N + n
wet = np.fft.irfft(np.fft.rfft(send, M, axis=0) * np.fft.rfft(ir, M, axis=0), M, axis=0)[:N]
dull = band(music, 20, 900); mix_open = np.interp(np.arange(N)/SR, [0, 1.2, 2, 11.4, 11.8, 13.5, 14], [.15, .5, 1, 1, .1, .35, 1])[:, None]  # the music closes for the dark scene, opens on zero
music = (dull * (1 - mix_open) + music * mix_open) * pump[:, None]
out = music * 1.15 + drums * .8 + fx * .85 + wet * .5; out = np.tanh(out * 1.05); out[-int(.35*SR):] *= np.linspace(1, 0, int(.35*SR))[:, None]; out *= .89 / np.abs(out).max()
hook, send = np.zeros((int(3.5 * SR), 2)), np.zeros((int(3.5 * SR), 2)); N = int(3.5 * SR)  # before the song: two questions, the answer, the dive
put(hook, 0, boom(1.1), .55); put(hook, 0, keys(50, 1.4) + keys(57, 1.4), .12); [(put(hook, a, sweep(.16, 1500, 9000), .22), put(hook, a + .1, thock(), .5)) for a in (.62, .92)]; put(hook, 1.2, sweep(.3, 400, 9000, True, .9), .3)
put(hook, 1.5, boom(.9), .5); put(hook, 1.5, keys(53, .9) + keys(60, .9), .12); put(hook, 2.16, sweep(.32, 400, 9000, True, .9), .3)
put(hook, 2.46, boom(1.0), .6); put(hook, 2.46, clap(), .35)
for i in range(18): put(hook, 2.47 + i*.012*2, pop(72 + [0, 4, 7, 12][i % 4]), .06, (i/18 - .5))
put(hook, 2.9, sweep(.6, 150, 11000, True, .96), .55)
out = np.concatenate([np.tanh(hook) * .85, out])
w = wave.open(sys.argv[1], 'wb'); w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR); w.writeframes((out * 32767).astype('<i2').tobytes()); w.close()
r = [np.sqrt((out[int(i*SR):int((i+1)*SR)]**2).mean()) for i in range(36)]; print('rms per second', ' '.join(f'{20*np.log10(x+1e-9):.0f}' for x in r))
