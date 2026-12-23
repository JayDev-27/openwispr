# Launch film

The launch film is code: [film.js](film.js) draws every frame, [sound.py](sound.py) makes the music and effects, and [render.mjs](render.mjs) puts them together.

You need Node, ffmpeg, Google Chrome, Python with `numpy`, and the `three` and `playwright` packages. Point `NODE_MODULES` at the folder that holds them, ending in a slash.

```bash
python3 video/sound.py sound.wav
node video/render.mjs film film.mp4 sound.wav
```

To check a stretch of it without a full render, `node video/render.mjs sheet 4 9 20` saves 20 frames between seconds 4 and 9 as `sheet.jpg`.
