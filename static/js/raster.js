// What a recognition model gets to see: one piece (a line, a cell, a label) drawn as black ink on
// white, scaled so its writing size lands where each model reads best.
//
// text (Qwen3-VL): symbols about 64 px tall, 0.75 symbol of white around the ink, at most 1.5 MP.
// math (Uni-MuMER): symbols about 80 px with a tight 0.25 margin, and between 65,536 and 262,144 px
// in all, the range of its training images. Targets from Mathboard (MIT, github.com/mrcal17/mathboard).
export const TARGETS = {
  text: { symbol: 64, margin: 0.75, minArea: 0, maxArea: 3 << 19 },
  math: { symbol: 80, margin: 0.25, minArea: 1 << 16, maxArea: 1 << 18 },
};

// Page coordinates -> image: x_img = (x - ox) * k. lw is the ink width in pixels.
export function frame(box, S, target) {
  const t = typeof target === 'string' ? TARGETS[target] : target;
  S = Math.max(4, S);
  let k = t.symbol / S;
  const m = t.margin * S;
  let w = (box[2] - box[0] + 2 * m) * k, h = (box[3] - box[1] + 2 * m) * k;
  if (w * h > t.maxArea) {
    const f = Math.sqrt(t.maxArea / (w * h));
    k *= f; w *= f; h *= f;
  }
  let px = 0, py = 0;
  if (w * h < t.minArea) {
    const f = Math.sqrt(t.minArea / (w * h));
    px = (w * f - w) / 2; py = (h * f - h) / 2;
    w *= f; h *= f;
  }
  const W = Math.max(32, Math.round(w)), H = Math.max(32, Math.round(h));
  px += (W - w) / 2; py += (H - h) / 2;
  return { w: W, h: H, k, ox: box[0] - m - px / k, oy: box[1] - m - py / k, lw: Math.max(1.5, 0.075 * S * k) };
}

// The writing size to scale text by. S comes from stroke sizes, which assumes one stroke per symbol;
// in joined-up writing a stroke is a whole word and S comes out too big. A line's height is about
// 2.6 symbols (ascenders to descenders) either way, so stay near that.
export function textSize(box, S) {
  return Math.min(1.25 * S, Math.max(0.6 * S, (box[3] - box[1]) / 2.6));
}

export function inkBox(strokes) {
  const b = [Infinity, Infinity, -Infinity, -Infinity];
  for (const s of strokes) for (const p of s.pts) {
    if (p[0] < b[0]) b[0] = p[0];
    if (p[1] < b[1]) b[1] = p[1];
    if (p[0] > b[2]) b[2] = p[0];
    if (p[1] > b[3]) b[3] = p[1];
  }
  return b;
}

// Draw onto a 2D canvas context (browser canvas or OffscreenCanvas).
export function drawPiece(ctx, strokes, f) {
  ctx.fillStyle = '#fff';
  ctx.fillRect(0, 0, f.w, f.h);
  ctx.strokeStyle = '#000';
  ctx.fillStyle = '#000';
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  ctx.lineWidth = f.lw;
  for (const s of strokes) {
    const q = s.pts.map(p => [(p[0] - f.ox) * f.k, (p[1] - f.oy) * f.k]);
    if (q.length === 1 || q.every(p => Math.hypot(p[0] - q[0][0], p[1] - q[0][1]) < f.lw / 2)) {
      ctx.beginPath();
      ctx.arc(q[0][0], q[0][1], f.lw * 0.6, 0, 2 * Math.PI);
      ctx.fill();
      continue;
    }
    ctx.beginPath();
    ctx.moveTo(q[0][0], q[0][1]);
    for (let i = 1; i < q.length - 1; i++) {
      const mx = (q[i][0] + q[i + 1][0]) / 2, my = (q[i][1] + q[i + 1][1]) / 2;
      ctx.quadraticCurveTo(q[i][0], q[i][1], mx, my);
    }
    ctx.lineTo(q[q.length - 1][0], q[q.length - 1][1]);
    ctx.stroke();
  }
}

// Both images for a piece, as PNG data URLs. makeCanvas(w, h) returns a canvas with getContext and
// toDataURL (or convertToBlob for OffscreenCanvas, handled by the caller).
export function renderPiece(strokes, S, makeCanvas, kinds = ['text', 'math']) {
  const box = inkBox(strokes);
  const out = {};
  for (const kind of kinds) {
    const f = frame(box, kind === 'text' ? textSize(box, S) : S, kind);
    const c = makeCanvas(f.w, f.h);
    drawPiece(c.getContext('2d'), strokes, f);
    out[kind] = c.toDataURL('image/png');
  }
  return out;
}
