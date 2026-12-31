import { advancePs3Clock } from './xmb/clock.js';
import { evaluatePs3Frame } from './xmb/evaluate.js';
import { parsePs3WaveParams } from './xmb/parse.js';
import { createPs3Renderer } from './xmb/renderer.js';
import { BG_FADE_MS, LINE_START_MS, LINE_MS, introPlate, introReveal } from './intro.js';

const allowed = ['auto', 'yoake','day','higure','night','black','bright','coldboot1','gameboot1','initial_setting','welcome1','music_1'];
const q = new URLSearchParams(location.search);
const integer = (raw, a, b, fallback) => {
  const x = Number(raw);
  return raw !== null && Number.isInteger(x) && x >= a && x <= b ? x : fallback;
};
const look = {
  month: integer(q.get('month'),1,12,9),
  environment: allowed.includes(q.get('environment')) ? q.get('environment') : 'night',
  particles: q.get('particles') === '1',
  fps: [0,30,60].includes(Number(q.get('fps'))) && q.has('fps') ? Number(q.get('fps')) : 60,
};
const canvas = document.getElementById('wallpaper');
// Only the wallpaper beats: original 450ms plate, then original 2400ms right-to-left ribbon.
// Rebase introReveal to skip the unrelated AXI-OS logo-only pause; the curve and shader stay unchanged.
let entranceMs=0, plateValue=0, revealValue=0;
let renderer, gl, params, t=0, last=0, deadline=0, frameId=0, frames=0, paused=false, ready=false, error=null;
function post(kind, extra={}) { window.chrome?.webview?.postMessage(JSON.stringify({kind,...extra})); }
function resize() { renderer?.resize(canvas.clientWidth, canvas.clientHeight, devicePixelRatio || 1); }
function schedule() { if (ready && !paused && !frameId) frameId=requestAnimationFrame(tick); }
function fail(reason) { error=String(reason); ready=false; if (frameId) cancelAnimationFrame(frameId); frameId=0; post('error',{message:error}); }
function tick(now) {
  frameId=0;
  if (paused || !ready) return;
  if (look.fps && deadline && now < deadline-0.7) { schedule(); return; }
  const elapsed = last ? Math.max(0, now-last) : 0;
  const dt = Math.min(0.1, elapsed/1000);
  entranceMs=Math.min(BG_FADE_MS+LINE_MS,entranceMs+elapsed);
  plateValue=introPlate(entranceMs);
  revealValue=introReveal(entranceMs+LINE_START_MS-BG_FADE_MS);
  last = now;
  const interval = look.fps ? 1000/look.fps : 0;
  deadline = deadline ? Math.max(now-interval*0.5,deadline+interval) : now+interval;
  t = advancePs3Clock(t,dt,1);
  const date=new Date(), hour=date.getHours()+date.getMinutes()/60;
  const env = look.environment === 'auto' ? undefined : look.environment;
  try {
    renderer.draw(evaluatePs3Frame(t,look.month,hour,params,env),t,false,revealValue,look.particles,plateValue,false,false);
    frames++;
    if (frames===1) post('ready',{width:canvas.width,height:canvas.height,gl:gl.getParameter(gl.VERSION)});
  } catch(e) { fail(e); return; }
  schedule();
}
window.wallpaperPause = value => {
  paused=Boolean(value);
  if (paused) { if(frameId) cancelAnimationFrame(frameId); frameId=0; }
  else {last=0;deadline=0;schedule();}
};
window.wallpaperStatus = () => ({ready,paused,frames,time:t,width:canvas.width,height:canvas.height,look,error,webgl2:Boolean(gl),entranceMs,plate:plateValue,reveal:revealValue});
// Diagnostic only for the self-test runner: compare the original shader at reveal=0 and current
// reveal with all other frame inputs fixed. No desktop capture and no persistent render modification.
if(q.get('test')==='1') window.wallpaperEntranceProof=()=>{
  if(!ready||plateValue!==1||revealValue<=0.3||revealValue>=0.7)throw new Error('test must sample middle of ribbon sweep');
  const date=new Date(), hour=date.getHours()+date.getMinutes()/60;
  const frame=evaluatePs3Frame(t,look.month,hour,params,look.environment==='auto'?undefined:look.environment);
  const W=canvas.width,H=canvas.height;
  const take=(r)=>{
    renderer.draw(frame,t,false,r,look.particles,plateValue,false,false);
    const b=new Uint8Array(W*H*4);gl.readPixels(0,0,W,H,gl.RGBA,gl.UNSIGNED_BYTE,b);return b;
  };
  const b0=take(0),b1=take(revealValue);
  let left=0,right=0;
  for(let y=0;y<H;y+=8)for(let x=0;x<W;x+=8){
    const i=4*(y*W+x);
    if(b0[i]!==b1[i]||b0[i+1]!==b1[i+1]||b0[i+2]!==b1[i+2]){
      if(x<W/3)left++;else if(x>=W*2/3)right++;
    }
  }
  return {left,right,reveal:revealValue,plate:plateValue};
};
window.addEventListener('resize',resize);
canvas.addEventListener('webglcontextlost',event=>{event.preventDefault(); fail('WebGL2 context lost');});
async function boot() {
  gl=canvas.getContext('webgl2',{alpha:false,premultipliedAlpha:false});
  if (!gl) throw new Error('El equipo no ofrece WebGL2 en este WebView.');
  const response=await fetch('./wave-params-ps3.json');
  if (!response.ok) throw new Error('No se pudo cargar wave-params-ps3.json');
  params=parsePs3WaveParams(JSON.parse(await response.text()));
  renderer=createPs3Renderer(gl); resize(); ready=true; schedule();
}
boot().catch(fail);
