// Creates the fixtures from the "content" folder that version 0.2.1 installs.
// Usage: node make.mjs <content folder with a package.json of type "module"> <output folder>
import fs from 'node:fs'
const d=process.argv[2]; const o=process.argv[3]
const {createSplineReversePipeline,LINKEV_SPLINE_SETTINGS:S}=await import(d+'/xmb/spline-reverse.js')
const {buildParticleSeeds}=await import(d+'/xmb/particle-field.js')
const {evaluatePs3Frame}=await import(d+'/xmb/evaluate.js'); const {parsePs3WaveParams}=await import(d+'/xmb/parse.js')
const {introPlate,introReveal,LINE_START_MS,BG_FADE_MS}=await import(d+'/intro.js')
const P=parsePs3WaveParams(JSON.parse(fs.readFileSync(d+'/wave-params-ps3.json','utf8')))
// Alturas: 40 fotogramas seguidos y se guardan tres, uno de cada 23 texels.
const p=createSplineReversePipeline(),b=new Float32Array(256*64),h=[]
for(let f=0;f<40;f++){const t=f===39?5000.25:f*0.35;p.writeDisplacementTexture(S,t,b,256,64);if(f===0||f===20||f===39)for(let i=0;i<b.length;i+=23)h.push(b[i])}
fs.writeFileSync(o+'/heights.bin',Buffer.from(new Float32Array(h).buffer))
fs.writeFileSync(o+'/sparks.bin',Buffer.from(buildParticleSeeds(1500).buffer))
const envs=['auto','yoake','day','higure','night','black','bright','coldboot1','gameboot1','initial_setting','welcome1','music_1'],l=[]
for(let m=1;m<=12;m++)envs.forEach((e,i)=>{for(const hr of [0,3.99,4,4.5,6,12,15.99,16,18,19.25,20,23.98]){const f=evaluatePs3Frame(0,m,hr,P,e==='auto'?undefined:e);l.push(...f.clearA,...f.clearB,...f.dir,f.tMin,f.tSpan,f.spline.brightness,f.spline.fresnelScale)}})
for(let ms=0;ms<=3000;ms+=50)l.push(introPlate(ms),introReveal(ms+LINE_START_MS-BG_FADE_MS))
fs.writeFileSync(o+'/looks.bin',Buffer.from(new Float64Array(l).buffer))
const N=600;let t0=performance.now();for(let f=0;f<N;f++)p.writeDisplacementTexture(S,f/60,b,256,64);console.log('JS ms/frame',(performance.now()-t0)/N)
