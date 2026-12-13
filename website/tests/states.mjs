import {chromium} from 'playwright';
import {mkdir,writeFile} from 'node:fs/promises';
import {gzipSync} from 'node:zlib';
import {fileURLToPath} from 'node:url';
const port=Number(process.env.PORT||3186);
const motion=process.env.MOTION==='normal';
const run=port===3186?'legacy':process.env.RUN_NAME||'rust';
if(!/^[a-z0-9-]+$/.test(run))throw Error('Invalid run name');
const dir=fileURLToPath(new URL('../.work/'+run+(motion?'-settled':'')+'/',import.meta.url));
const origin='http://127.0.0.1:'+port;
await mkdir(dir,{recursive:true});
const browser=await chromium.launch({channel:'chrome',headless:true});
try{
for(const w of [1440,390]){
 const c=await browser.newContext({viewport:{width:w,height:w===390?844:900},isMobile:w===390,deviceScaleFactor:1,reducedMotion:motion?'no-preference':'reduce',baseURL:origin});
 await c.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort());
 const p=await c.newPage();
 p.setDefaultTimeout(3200);
 p.on('pageerror',e=>{console.error(e.message.slice(0,120));process.exitCode=1});
 const load=async u=>{await p.goto(u,{waitUntil:"networkidle",timeout:13000});await p.evaluate(()=>document.fonts.ready)};
 const snap=async key=>{
  const name=dir+w+'-'+key;
  await p.waitForTimeout(motion?(key.startsWith('dash-')?4700:2200):180);
  if(process.env.SAVE_MARKUP) {
   const text=await p.evaluate(()=>{const b=document.body.cloneNode(true);b.querySelectorAll('script,link[rel="preload"],next-route-announcer').forEach(e=>e.remove());return b.innerHTML.replaceAll('<!-- -->','')});
   await writeFile(name+'.html.gz',gzipSync(text));
  }
  await p.screenshot({path:name+'.png',animations:'disabled',caret:'hide'});
  console.log(w,key,await p.evaluate(()=>[...document.querySelectorAll('[role="dialog"],[aria-expanded="true"]')].map(e=>e.className).join('/')||document.body.innerText.slice(0,20)));
 };
 const cases=w===1440?{
  'sample':async()=>{await load('/density');await p.locator('.density-band.clickable-record').first().click()},
  'figure-modal':async()=>{await load('/density');await p.locator('.rail-mark').first().click()},
  'map-light':async()=>{await load('/');await p.locator('.theme-mode-control:visible').first().click()},
  'map-hover':async()=>{await p.locator('.theme-mode-control:visible').first().click();await p.locator('.state-mini').first().hover()},
  'rollup':async()=>{await load('/source');await p.locator('.source-split-layout input').first().fill('abc')},
  'registry-detail':async()=>{await load('/source');await p.locator('.source-split-layout .source-registry-row').nth(1).focus();await p.keyboard.press('Enter')},
  'dash-home':async()=>{await load('/dashboard')},
  'dash-network':async()=>{await load('/dashboard#relations');await p.locator('.pair-islands .pair-mark:visible').nth(1).click()},
  'dash-track':async()=>{await p.locator('.pair-example:visible').first().click()},
  'dash-reset':async()=>{await load('/dashboard');await p.locator('.dashboard-expand-right:visible').click()},
  'dash-wide-records':async()=>{await p.getByRole('button',{name:'RECORDS',exact:true}).click()},
  'dash-wide-geo':async()=>{await p.getByRole('button',{name:'GEO FIELD',exact:true}).click()},
  'dash-wide-sources':async()=>{await p.getByRole('button',{name:'SOURCE FIELD',exact:true}).click()},
  'dash-donut':async()=>{await p.locator('.source-donut-segment').first().focus()},
  'dash-narrow':async()=>{await p.keyboard.press('Escape');await p.mouse.move(0,0)},
  'dash-records':async()=>{await load('/dashboard');await p.getByRole('button',{name:'RECORDS',exact:true}).click()},
  'dash-geo':async()=>{await p.getByRole('button',{name:'GEO FIELD',exact:true}).click()},
  'dash-period':async()=>{await p.getByRole('button',{name:'Show 1851-1889 records'}).click()},
  'dash-expand':async()=>{await p.locator('.dashboard-expand-left:visible').click()},
  'directory-search':async()=>{await load('/figures');await p.locator('input:visible').first().fill('hairy')},
  'record':async()=>{await load('/records/4095-ghost-of-kelly-steps-in-ghost-of-kelly-steps')},
  'year':async()=>{await load('/periods/early-colonial')},
  'place':async()=>{await load('/places/wa')},
  'narrative':async()=>{await load('/narrative-types/ghost-legend')}
 }:{
  'mobile-search':async()=>{await load('/');await p.locator('.mobile-top-search:visible').first().click();await p.locator('.mobile-search-overlay input').fill('hairy')},
  'map-wa':async()=>{await load('/');await p.locator('.mobile-map-region-bars button').first().click()},
  'density-open':async()=>{await load('/density');await p.locator('.mobile-expand-trigger').first().click()},
  'source-open':async()=>{await load('/source');await p.locator('.mobile-expand-trigger').first().click()},
  'about-open':async()=>{await load('/about');await p.locator('.mobile-expand-trigger').first().click()},
  'record':async()=>{await load('/records/4095-ghost-of-kelly-steps-in-ghost-of-kelly-steps')},
 };
 for (const [key,fn] of Object.entries(cases)){
  if(process.env.STATES&&!new RegExp(process.env.STATES).test(key)) continue;
  try{await fn();await snap(key)}catch(e){console.error('FAILED',w,key,e.message.slice(0,148));process.exitCode=1}
 }
 await c.close()
}
}finally{await browser.close()}
