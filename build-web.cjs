// AXI Live Wallpaper: exact import of AXI-OS source; browser-only extension adaptation.
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const { stripTypeScriptTypes } = require('node:module');
const base = __dirname;
const source = JSON.parse(fs.readFileSync(path.join(base,'source-manifest.json'),'utf8'));
for (const [file, info] of Object.entries(source.files)) {
  const b = fs.readFileSync(path.join(base,file));
  const sha = crypto.createHash('sha1').update('blob '+b.length+'\0').update(b).digest('hex');
  if (sha !== info.sha) throw new Error('Original hash mismatch: '+file);
}
const dest = path.join(base,'dist','content');
fs.mkdirSync(path.join(dest,'xmb'),{recursive:true});
for (const name of fs.readdirSync(path.join(base,'original','xmb'))) {
  if (!name.endsWith('.ts')) continue;
  const src = fs.readFileSync(path.join(base,'original','xmb',name),'utf8');
  // Node transpiles types without introducing third-party JS code. Browser ESM requires file suffix.
  const js = stripTypeScriptTypes(src,{mode:'transform'}).replace(/(\bfrom\s*['"])(\.[^'"]+)(['"])/g,(_,a,b,c)=>a+b+(b.endsWith('.js')?'':'.js')+c);
  fs.writeFileSync(path.join(dest,'xmb',name.replace(/\.ts$/,'.js')),js,'utf8');
}
fs.writeFileSync(path.join(dest,'intro.js'),stripTypeScriptTypes(fs.readFileSync(path.join(base,'original','intro.ts'),'utf8'),{mode:'transform'}),'utf8');
for (const name of ['index.html','wallpaper.css','wallpaper.js']) fs.copyFileSync(path.join(base,'app',name),path.join(dest,name));
fs.copyFileSync(path.join(base,'original','wave-params-ps3.json'),path.join(dest,'wave-params-ps3.json'));
console.log('PASS: all '+Object.keys(source.files).length+' source blobs match; offline renderer built.');
