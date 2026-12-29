import { FRAME_HEADER, type EngineLink, type FrameSource } from './engine';

/**
 * Affichage des images du moteur : un seul contexte WebGL pour toutes les vidéos
 * (WebKit limite leur nombre), recopié dans le canvas 2D de chaque vue.
 */
const VERTEX = `attribute vec2 p; varying vec2 t;
void main() { t = vec2(p.x + 1.0, 1.0 - p.y) / 2.0; gl_Position = vec4(p, 0.0, 1.0); }`;
// BT.601 plage limitée, comme les conversions de libyuv côté moteur.
const FRAGMENT = `precision mediump float; varying vec2 t; uniform sampler2D y, u, v;
void main() {
  float l = 1.1644 * (texture2D(y, t).r - 0.0627);
  float b = texture2D(u, t).r - 0.502, r = texture2D(v, t).r - 0.502;
  gl_FragColor = vec4(l + 1.596 * r, l - 0.3918 * b - 0.813 * r, l + 2.0172 * b, 1.0);
}`;

interface Painter {
  canvas: HTMLCanvasElement;
  gl: WebGLRenderingContext;
  textures: WebGLTexture[];
  sizes: string[];
}

let painter: Painter | null = null;

function getPainter(): Painter | null {
  if (painter && !painter.gl.isContextLost()) return painter;
  const canvas = document.createElement('canvas');
  const gl = canvas.getContext('webgl', {
    alpha: false,
    antialias: false,
    depth: false,
    preserveDrawingBuffer: false,
  });
  if (!gl) return null;
  const program = gl.createProgram();
  for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
    const shader = gl.createShader(type)!;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    console.error('[VOICE] video shader', gl.getProgramInfoLog(program));
    return null;
  }
  gl.useProgram(program);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(gl.getAttribLocation(program, 'p'), 2, gl.FLOAT, false, 0, 0);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  const textures = ['y', 'u', 'v'].map((name, unit) => {
    const texture = gl.createTexture();
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, texture);
    for (const wrap of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, wrap, gl.CLAMP_TO_EDGE);
    for (const f of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, f, gl.LINEAR);
    gl.uniform1i(gl.getUniformLocation(program, name), unit);
    return texture;
  });
  painter = { canvas, gl, textures, sizes: ['', '', ''] };
  return painter;
}

function paint(frame: ArrayBuffer, target: HTMLCanvasElement): boolean {
  const head = new DataView(frame);
  const w = head.getUint32(4, true);
  const h = head.getUint32(8, true);
  const cw = (w + 1) >> 1;
  const ch = (h + 1) >> 1;
  if (!w || !h || frame.byteLength < FRAME_HEADER + w * h + 2 * cw * ch) return false;
  const shared = getPainter();
  const out = target.getContext('2d', { alpha: false });
  if (!shared || !out) return false;
  const { gl, canvas, sizes } = shared;
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
  gl.viewport(0, 0, w, h);
  let offset = FRAME_HEADER;
  ([[w, h], [cw, ch], [cw, ch]] as const).forEach(([pw, ph], unit) => {
    const plane = new Uint8Array(frame, offset, pw * ph);
    offset += pw * ph;
    gl.activeTexture(gl.TEXTURE0 + unit);
    const size = `${pw}x${ph}`;
    if (sizes[unit] === size) {
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, pw, ph, gl.LUMINANCE, gl.UNSIGNED_BYTE, plane);
    } else {
      sizes[unit] = size;
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.LUMINANCE, pw, ph, 0, gl.LUMINANCE, gl.UNSIGNED_BYTE, plane);
    }
  });
  gl.drawArrays(gl.TRIANGLES, 0, 3);
  if (target.width !== w || target.height !== h) {
    target.width = w;
    target.height = h;
  }
  out.drawImage(canvas, 0, 0);
  return true;
}

const HIDDEN_POLL_MS = 500;
/**
 * Taille affichée relue au plus à ce rythme : la lire à chaque image (30 i/s par vidéo) force
 * une mise en page synchrone dès que React a touché au DOM entre deux images.
 */
const MEASURE_MS = 250;

/**
 * Affiche une vidéo dans `canvas`, à la taille affichée. Une seule image est demandée à
 * la fois : une interface lente en saute au lieu d'accumuler du retard.
 */
export function showFrames(
  link: EngineLink,
  source: FrameSource,
  canvas: HTMLCanvasElement,
  onFrame?: (width: number, height: number) => void,
): () => void {
  let seen = 0;
  let stopped = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let box: DOMRect | null = null;
  let measuredAt = 0;
  const slot = link.openSlot((frame) => {
    if (stopped) return;
    if (!frame) {
      timer = setTimeout(ask, HIDDEN_POLL_MS); // piste pas encore reçue, ou retirée
      return;
    }
    const head = new DataView(frame);
    seen = head.getUint32(12, true);
    if (paint(frame, canvas)) onFrame?.(head.getUint32(4, true), head.getUint32(8, true));
    ask();
  });
  function ask(): void {
    if (stopped) return;
    const now = performance.now();
    if (!box || now - measuredAt >= MEASURE_MS) {
      box = canvas.getBoundingClientRect();
      measuredAt = now;
    }
    if (document.hidden || box.width < 1 || box.height < 1) {
      timer = setTimeout(ask, HIDDEN_POLL_MS);
      return;
    }
    const ratio = window.devicePixelRatio || 1;
    link.send('frame', {
      slot,
      seen,
      width: Math.ceil(box.width * ratio),
      height: Math.ceil(box.height * ratio),
      ...source,
    });
  }
  ask();
  return () => {
    stopped = true;
    clearTimeout(timer);
    link.closeSlot(slot);
  };
}
