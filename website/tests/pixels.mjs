// Local snapshot comparison. No screenshots or font data leave this machine.
import sharp from 'sharp';
import {fileURLToPath} from 'node:url';
import {readdir} from 'node:fs/promises';
const dir=fileURLToPath(new URL('../.work/',import.meta.url));
const old=process.env.BEFORE||'legacy', now=process.env.AFTER||'rust';
const names=(await readdir(dir+now)).filter(n=>n.endsWith('.png')&&(!process.argv[2]||new RegExp(process.argv[2]).test(n)));
let max=0;
if(process.env.CSV)console.log('state,width,height,changed_over_8,percent_over_8,any_difference,mean_absolute_channel_error');
for (const name of names) {
 const read=async folder=>sharp(dir+folder+'/'+name).removeAlpha().raw().toBuffer({resolveWithObject:true});
 const a=await read(old),b=await read(now);
 const {width:w,height:h,channels:f}=a.info;
 if(b.info.width!==w||b.info.height!==h)throw Error('Incompatible image size '+name);
 let x0=w,y0=h,x1=0,y1=0,pixels=0,total=0,tiny=0;
 const diff=Buffer.alloc(a.data.length);
 for(let i=0;i<w*h;i++){
  let delta=0;
  for(let k=0;k<f;k++){
   const p=i*f+k,d=Math.abs(a.data[p]-b.data[p]);
   delta=Math.max(delta,d);total+=d;
   diff[p]=Math.min(255,d*3);
  }
  if(delta>0)tiny++;
  if(delta<=8)continue;
  const x=i%w,y=Math.floor(i/w);
  x0=Math.min(x0,x);x1=Math.max(x1,x);y0=Math.min(y0,y);y1=Math.max(y1,y);pixels++;
 }
 const share=pixels/(w*h);
 max=Math.max(max,share);
 if(process.env.CSV)console.log([name.slice(0,-4),w,h,pixels,(100*share).toFixed(5),tiny,(total/a.data.length).toFixed(5)].join(','));
 else console.log(name.replace('.png',''),(100*share).toFixed(4)+'%',tiny+' exact differences', pixels?'at '+[x0,y0,x1,y1].join(','):'', 'MAE '+(total/a.data.length).toFixed(4));
 if(process.env.DIFF&&pixels)await sharp(diff,{raw:{width:w,height:h,channels:f}}).png().toFile(dir+'diff-'+name);
}
if(!names.length||max>Number(process.env.PIXEL_LIMIT||1))process.exitCode=1;
