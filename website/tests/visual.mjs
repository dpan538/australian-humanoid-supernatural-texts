// Local-only regression suite. Run the previous build and archive-web on loopback.
import {chromium} from "playwright";
import {mkdir,writeFile} from "node:fs/promises";
import {gzipSync} from "node:zlib";
import {fileURLToPath} from "node:url";
import {strict as assert} from "node:assert";
const output=fileURLToPath(new URL("../.work/",import.meta.url));
const port=Number(process.env.PORT||3186);
const baseline=port===3186;
const motion=process.env.MOTION==="normal";
const id=(baseline?"legacy":process.env.RUN_NAME||"rust")+(motion?"-settled":"");
assert.match(id,/^[a-z0-9-]+$/);
const urls=(process.env.ROUTES||"/ /density /dashboard /source /figures /figures/yowie /about /records /data /cite /periods /places /narrative-types").split(" ");
const widths=(process.env.WIDTHS||"1440 390").split(" ").map(Number);
const browser=await chromium.launch({channel:process.env.CHANNEL||'chrome',headless:true});
const inventory={};
await mkdir(output+id,{recursive:true});
try{
for(const width of widths){
 const context=await browser.newContext({viewport:{width,height:width===390?844:width>=1920?1080:900},isMobile:width<=720,deviceScaleFactor:1,reducedMotion:motion?"no-preference":"reduce",baseURL:"http://127.0.0.1:"+port});
 await context.route("**/*",async r=>{const u=new URL(r.request().url());return u.hostname==="127.0.0.1"&&Number(u.port)===port ? r.continue():r.abort()});
 await context.addInitScript(()=>{sessionStorage.setItem('aus-archive-theme','dark')});
 const page=await context.newPage();
 const errors=[];
 page.on("pageerror",e=>errors.push(e.message));
 const capture=async key=>{
   await page.evaluate(()=>document.fonts.ready);
   if(motion)await page.waitForTimeout(key==="map"?7400:4900);
   const dest=output+id+'/'+width+'-'+key;
   const state=await page.evaluate(()=>({title:document.title,body:document.body.innerText.slice(0,120),w:document.documentElement.scrollWidth,classes:[...document.querySelectorAll("main")].map(e=>e.className),widgets:document.querySelectorAll("button").length}));
   inventory[width+"-"+key]=state;
   if(process.env.SAVE_MARKUP==="1"){
     const dom=await page.evaluate(()=>{const b=document.body.cloneNode(true);b.querySelectorAll('script,link[rel="preload"],next-route-announcer').forEach(e=>e.remove());return b.innerHTML.replaceAll('<!-- -->','')});
     await writeFile(dest+'.html.gz',gzipSync(dom));
   }
   await page.screenshot({path:dest+'.png',animations:"disabled",caret:"hide"});
   console.log(width,key,state.w,state.classes.join('/'),state.body.slice(0,28).replaceAll("\n"," "));
 };
 for (let path of urls) {
   const res=await page.goto(path,{waitUntil:"domcontentloaded"});
   assert.equal(res.status(),200,path);
   await page.locator("main, .publication-page").first().waitFor({state:"attached"});
   if(["/","/density","/dashboard","/source"].includes(path)){
     const selector=width<=720?".mobile-archive-page":({"/":".map-view","/density":".density-view","/source":".source-split-layout","/dashboard":".terminal-shell"})[path];
     await page.locator(selector+":visible").first().waitFor({state:"visible",timeout:10000});
   }
   await page.waitForLoadState("networkidle");
   await capture(path.slice(1).replaceAll("/","-")||"map");
   if(path==="/density" && width>720){
     const tabs=page.getByRole("tab");
     const names=await tabs.allTextContents();
     for (let i=1;i<names.length;i++){
       await tabs.nth(i).click();
       await page.locator('[role="tab"][aria-selected="true"]').filter({hasText:names[i]}).waitFor({timeout:3000});
       await capture("density-"+i);
     }
   }
 }
 await context.close();
 if(errors.length)throw Error(errors.join("\n").slice(0,600));
}
} finally{
 await writeFile(output+id+"/summary.json",JSON.stringify(inventory,null,2));
 await browser.close();
}
