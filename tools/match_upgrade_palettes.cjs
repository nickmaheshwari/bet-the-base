// Run from the repository root with pngjs and sharp available to Node
// PALETTE_OUT points to a local review folder containing the original backups
// Repeated runs read those backups so the correction never compounds
// Set PALETTE_ONLY to a folder name such as roulette to process just that tower
const fs = require('fs')
const path = require('path')
const crypto = require('crypto')
const { PNG } = require('pngjs')
const sharp = require('sharp')
const sets = [
 ['Card Dealer', 'dealer_tower', 'card_dealer_v2'],
 ['Dice Cannon', 'dice_cannon_tower', 'dice_cannon'],
 ['Card Shark', 'card_shark_tower', 'card_shark'],
 ['Cold Deck', 'cold_deck_tower', 'cold_deck'],
 ['High Roller', 'high_roller_tower', 'high_roller'],
 ['Lady Luck', 'lady_luck_tower', 'lady_luck'],
 ['Slot Machine', 'slot_machine_tower', 'slot_machine'],
 ['Roulette', 'roulette_wheel_tower', 'roulette'],
 ['Pit Boss', 'pitboss_tower', 'pit_boss'],
 ['Croupier', 'croupier_tower', 'croupier'],
 ['Oracle', 'oracle_tower', 'oracle'],
 ['Jester', 'jester', 'jester'],
 ['Gunslinger', 'gunslinger', 'gunslinger'],
 ['Mobster', 'mobster_tower', 'mobster'],
 ['Showgirl', 'showgirl_tower', 'showgirl'],
 ['Whale', 'whale_tower', 'whale'],
 ['Robo-Dealer', 'robo_dealer_tower', 'robo_dealer']
].filter(([, , folder]) => !process.env.PALETTE_ONLY || folder === process.env.PALETTE_ONLY)
const out = process.env.PALETTE_OUT
if (!out) throw Error('Set PALETTE_OUT to a local backup and review folder')
const clamp = (x,a=0,b=1) => Math.max(a,Math.min(b,x))
const hash = data => crypto.createHash('sha256').update(data).digest('hex')
function lab(rgb) {
 const [r,g,b]=rgb.map(x=>{x/=255;return x<=.04045?x/12.92:((x+.055)/1.055)**2.4})
 const l=Math.cbrt(.4122214708*r+.5363325363*g+.0514459929*b)
 const m=Math.cbrt(.2119034982*r+.6806995451*g+.1073969566*b)
 const s=Math.cbrt(.0883024619*r+.2817188376*g+.6299787005*b)
 return [.2104542553*l+.793617785*m-.0040720468*s,1.9779984951*l-2.428592205*m+.4505937099*s,.0259040371*l+.7827717662*m-.808675766*s]
}
function rgb([L,a,b]) {
 const l=(L+.3963377774*a+.2158037573*b)**3,m=(L-.1055613458*a-.0638541728*b)**3,s=(L-.0894841775*a-1.291485548*b)**3
 return [4.0767416621*l-3.3077115913*m+.2309699292*s,-1.2684380046*l+2.6097574011*m-.3413193965*s,-.0041960863*l-.7034186147*m+1.707614701*s].map(v=>Math.round(255*clamp(v<=.0031308?12.92*v:1.055*Math.max(0,v)**(1/2.4)-.055)))
}
function palette(im) {
 const bins=new Map()
 for(let i=0;i<im.data.length;i+=4) {
  if(im.data[i+3]<240)continue
  const c=[...im.data.subarray(i,i+3)],key=c.map(x=>x>>3).join(',')
  if(!bins.has(key))bins.set(key,{n:0,sum:[0,0,0]})
  const b=bins.get(key);b.n++;c.forEach((x,j)=>b.sum[j]+=x)
 }
 return [...bins.values()].sort((a,b)=>b.n-a.n).slice(0,220).map(b=>lab(b.sum.map(x=>x/b.n)))
}
function match(c,p,folder) {
 let src=lab(c),[L,a,b]=src,C=Math.hypot(a,b),h=Math.atan2(b,a)
 // Match the robot's dark display to its original screen rather than its bright cards
 if(folder==='robo_dealer'&&p.faceTone&&c[2]>c[0]+8&&c[2]>c[1]&&L>.18&&L<.5) {
  const t=p.faceTone,angle=Math.atan2(t[2],t[1])-h
  h+=Math.atan2(Math.sin(angle),Math.cos(angle))*.85
  C+=(Math.hypot(t[1],t[2])-C)*.8
  src=[L,Math.cos(h)*C,Math.sin(h)*C]
 }
 // Keep distinct tier hues, but bring shared greens back to the original olive cloth
 if((folder==='lady_luck'||folder==='card_dealer_v2')&&h>1.75&&h<2.85&&C>.045) {
  h+=(1.95-h)*.7
  C*=folder==='lady_luck'?.7:.85
  src=[L,Math.cos(h)*C,Math.sin(h)*C]
 }
 const nearest=p.map(v=>({v,d:1.3*(v[0]-src[0])**2+(v[1]-src[1])**2+(v[2]-src[2])**2})).sort((x,y)=>x.d-y.d).slice(0,4)
 let target=[0,0,0],total=0
 for(const {v,d} of nearest){const w=1/(d+.0002)**2;total+=w;v.forEach((x,j)=>target[j]+=x*w)}
 target=target.map(x=>x/total)
 const tc=Math.hypot(target[1],target[2])
 let dh=Math.atan2(target[2],target[1])-h
 dh=Math.atan2(Math.sin(dh),Math.cos(dh))
 const supported=C<.035 || (tc>.025 && Math.abs(dh)<.9)
 if(supported) {
  const strength=.86
  L+=clamp(target[0]-L,-.055,.055)*strength
  C+=clamp(tc-C,-.075,.035)*strength
  h+=clamp(dh,-.5,.5)*strength
 } else {
  // Unshared accents retain their hue with the same subdued finish as the base art
  C*=.82
 }
 if(L<.29) {
  const outline=lab([52,42,55]),mix=clamp((.29-L)/.1)*.55
  return rgb([L,Math.cos(h)*C*(1-mix)+outline[1]*mix,Math.sin(h)*C*(1-mix)+outline[2]*mix])
 }
 return rgb([L,Math.cos(h)*C,Math.sin(h)*C])
}
;(async()=>{
 fs.mkdirSync(out,{recursive:true})
 const manifest={bases:{},files:[]}
 for(const [name,prefix,folder] of sets){
  const basePath='assets/sprites/'+prefix+'.png',baseBytes=fs.readFileSync(basePath),base=PNG.sync.read(baseBytes),p=palette(base)
  if(folder==='robo_dealer') {
   const tones=[]
   for(let y=38;y<67;y++)for(let x=44;x<90;x++) {
    const i=(y*base.width+x)*4,c=[...base.data.subarray(i,i+3)]
    if(base.data[i+3]>220&&c[0]<105&&c[1]<130&&c[2]<150&&c[2]>c[0]+2)tones.push(lab(c))
   }
   p.faceTone=[0,1,2].map(j=>tones.reduce((sum,t)=>sum+t[j],0)/tones.length)
  }
  manifest.bases[basePath]=hash(baseBytes)
  const dest=path.join(out,'originals',folder);fs.mkdirSync(dest,{recursive:true})
  const cache=new Map()
  for(let a=0;a<4;a++)for(let b=0;b<4;b++){
   if(a+b===0||a+b===6)continue
   const file='assets/sprites/upgrades/'+folder+'/'+prefix+'_'+a+'_'+b+'.png'
   const backup=path.join(dest,path.basename(file))
   if(!fs.existsSync(backup))fs.copyFileSync(file,backup)
   const bytes=fs.readFileSync(backup),im=PNG.sync.read(bytes)
   for(let i=0;i<im.data.length;i+=4){
    if(!im.data[i+3])continue
    const key=(im.data[i]<<16)|(im.data[i+1]<<8)|im.data[i+2]
    let c=cache.get(key)
    if(!c){c=match([...im.data.subarray(i,i+3)],p,folder);cache.set(key,c)}
    c.forEach((x,j)=>im.data[i+j]=x)
   }
   fs.writeFileSync(file,PNG.sync.write(im))
   const check=PNG.sync.read(fs.readFileSync(file)),original=PNG.sync.read(bytes)
   if(check.width!==original.width||check.height!==original.height)throw Error('Dimensions changed '+file)
   for(let i=3;i<check.data.length;i+=4)if(check.data[i]!==original.data[i])throw Error('Alpha changed '+file)
   manifest.files.push({file,original:hash(bytes),corrected:hash(fs.readFileSync(file)),width:im.width,height:im.height})
  }
  console.log(name+': 14 strips corrected; alpha and dimensions unchanged')
 }
 for(const [file,digest] of Object.entries(manifest.bases))if(hash(fs.readFileSync(file))!==digest)throw Error('Base changed '+file)
 fs.writeFileSync(path.join(out,'verification.json'),JSON.stringify(manifest,null,2))
 // Compare base, previous upgrade and corrected upgrade for each tower
 for(const tiers of [[0,1],[3,2]]){
  let layers=[],svg='<svg width="900" height="'+sets.length*195+'"><rect width="100%" height="100%" fill="#282730"/><g fill="#eee" font-family="Arial" font-size="17">'
  for(let j=0;j<sets.length;j++){
   const [name,prefix,folder]=sets[j],file=prefix+'_'+tiers.join('_')+'.png'
   svg+='<text x="12" y="'+(j*195+22)+'">'+name+' '+tiers.join('-')+' — Base / Previous / Matched</text>'
   const paths=['assets/sprites/'+prefix+'.png',path.join(out,'originals',folder,file),'assets/sprites/upgrades/'+folder+'/'+file]
   for(let i=0;i<3;i++){
    const m=await sharp(paths[i]).metadata()
    const input=await sharp(paths[i]).extract({left:0,top:0,width:m.width/8,height:128}).resize({width:270,height:160,fit:'contain',background:{r:40,g:39,b:48,alpha:1}}).png().toBuffer()
    layers.push({input,left:i*300+15,top:j*195+30})
   }
  }
  svg+='</g></svg>'
  await sharp(Buffer.from(svg)).composite(layers).png().toFile(path.join(out,'comparison-'+tiers.join('-')+'.png'))
 }
})().catch(e=>{console.error(e);process.exitCode=1})

