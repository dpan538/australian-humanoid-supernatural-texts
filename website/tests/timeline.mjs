// Exercise actual navigation and pointer input, one loopback page at a time.
import {chromium} from 'playwright';
import {strict as assert} from 'node:assert';
const origin='http://127.0.0.1:'+Number(process.env.PORT||3187);
const browser=await chromium.launch({channel:process.env.CHANNEL||'chrome',headless:true});
const errors=[];
try{
 const c=await browser.newContext({viewport:{width:1680,height:962},baseURL:origin});
 await c.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort());
 await c.addInitScript(()=>{
  window.motion=[];
  window.firstFrame=[];
  document.addEventListener('animationstart',e=>{
   window.motion.push(e.animationName);
   if(e.animationName==='panel-in')window.firstFrame.push(Number(getComputedStyle(e.target).opacity));
  },true);
  window.addEventListener('pagereveal',e=>{
   if(e.viewTransition)e.viewTransition.ready.then(()=>{
    window.motion.push(...document.getAnimations().map(a=>a.animationName).filter(Boolean));
   },()=>{});
  });
 });
 const p=await c.newPage();
 p.on('pageerror',e=>errors.push(e.message));
 p.on('console',e=>{if(e.type()==='error')errors.push(e.text())});
 p.setDefaultTimeout(5000);
 const annual=await (await c.request.get('/data/annual.json')).json();
 const manifest=await (await c.request.get('/data/snapshot.json')).json();
 const end=annual.length, m=manifest.progress.mapped_records.current;
 const slider=p.locator('.map-time:visible input');
 const play=p.locator('.map-time-play:visible');
 const active=p.locator('.map-cohort:not(.is-future) [data-record-id]');
 const check=async()=>{
  const i=Number(await slider.inputValue());
  const n=i===end?m:annual.slice(0,i+1).reduce((sum,v)=>sum+v.mapped,0);
  assert.equal(await active.count(),n);
  assert.equal(await p.locator('.map-site-halos circle').evaluateAll(halos=>{
   const hits=new Map();
   for(const dot of document.querySelectorAll('.map-cohort:not(.is-future) [data-site]')){
    const id=dot.dataset.site;
    hits.set(id,(hits.get(id)||0)+1);
   }
   return halos.every(h=>(+h.getAttribute('r')>0)===((hits.get(h.dataset.site)||0)>1));
  }),true);
  const value=await p.locator('.map-time:visible .map-time-scale b').textContent();
  assert.equal(value,i===end?'ALL':String(annual[i].year));
  if(p.viewportSize().width>720){
   for(const rows of ['.state-mini b','.map-source-legend-row small']){
    assert.equal(await p.locator(rows).evaluateAll(ns=>ns.reduce((s,n)=>s+Number(n.textContent),0)),n);
   }
   assert.equal(await p.locator('.map-health-note b').textContent(),String(n));
  }else{
   assert.equal(await p.locator('.mobile-map-canvas .map-cohort:not(.is-future) circle').count(),n);
   assert.equal(Number((await p.locator('.mobile-map-active strong').textContent()).replaceAll(',','')),n);
  }
  return i;
 };
 const scrub=async fraction=>{
  const r=await slider.boundingBox();
  const x=r.x+r.width*fraction,y=r.y+r.height/2;
  await p.mouse.move(r.x+r.width/2,y);
  await p.mouse.down();await p.mouse.move(x,y,{steps:8});await p.mouse.up();
  const i=await check();
  assert(Math.abs(i/end-fraction)<.05);
  await p.waitForTimeout(150);
  assert.equal(await slider.inputValue(),String(i));
  assert.equal(await play.getAttribute('data-action'),'play');
 };
 const navigate=async(path,link)=>{
  await p.locator(link+':visible').first().click();
  await p.waitForURL(origin+path);
  await p.waitForTimeout(650);
  const names=await p.evaluate(()=>[...new Set(window.motion)].filter(x=>/^(panel-in|route-)/.test(x)));
  console.log(path,names);
  const transitioned=await p.evaluate(()=>document.documentElement.classList.contains('page-transition'));
  if(transitioned){
   assert(names.includes('route-fade'),'Expected a cross-document fade');
   assert(!names.includes('panel-in'),'Do not replay the page entrance inside a transition');
   if(p.viewportSize().width>720)assert(names.includes('route-in')&&names.includes('route-out'));
  }else{
   assert(names.includes('panel-in'));
   assert.deepEqual(await p.evaluate(()=>window.firstFrame),[1]);
  }
 };
 await p.goto('/dashboard');
 await p.waitForTimeout(650);
 assert.deepEqual(await p.evaluate(()=>window.firstFrame),[1],'Content must be opaque on first arrival');
 await navigate('/figures','.view-cycle-button');
 await navigate('/','.view-cycle-button');
 await slider.waitFor();
 assert.equal(await play.getAttribute('data-action'),'pause');
 await scrub(.72);
 await scrub(.32);
 await slider.press('End');
 assert.equal(await check(),end);
 await slider.press('ArrowLeft');
 assert.equal(await check(),end-1);
 await slider.press('End');
 await play.click();assert(Number(await slider.inputValue())<4);
 await p.waitForTimeout(550);
 await play.click();
 const paused=await check();assert(paused>0);
 await p.waitForTimeout(170);assert.equal(await check(),paused);
 await p.reload();await slider.waitFor();
 assert(Number(await slider.inputValue())<4);
 await slider.press('End');
 const bigSite=await p.evaluate(()=>{
  const ids={};
  for(const n of document.querySelectorAll('.map-cohort [data-site]'))ids[n.dataset.site]=(ids[n.dataset.site]||0)+1;
  return Object.entries(ids).sort((a,b)=>b[1]-a[1])[0];
 });
 const dot=p.locator('.map-cohort [data-site="'+bigSite[0]+'"]').first();
 await dot.focus();
 await p.waitForTimeout(75);
 assert.match(await p.locator('.map-hover-label text').textContent(),new RegExp(bigSite[1]+' HERE'));
 for(const [width,height] of [[1920,800],[1440,900],[1366,768],[1080,680],[880,820],[390,844],[320,712],[390,844]]){
  await p.setViewportSize({width,height});
  await p.waitForTimeout(125);
  const bounds=await slider.boundingBox();
  assert(bounds.width>=100&&bounds.y+bounds.height<=height);
  if(width>720){
   const key=await p.locator('.map-terrain-key').boundingBox();
   const button=await play.boundingBox();
   assert(button.x>=key.x+key.width-1);
   if(width===1440){
    const theme=p.locator('.theme-mode-control:visible').first();
    await theme.click();
    await p.waitForFunction(()=>document.documentElement.dataset.theme==='light'&&!document.documentElement.hasAttribute('data-wipe'));
    assert.equal(await p.locator('html').getAttribute('data-theme'),'light');
    const lightKey=await p.locator('.map-terrain-key').boundingBox();
    assert((await play.boundingBox()).x>=lightKey.x+lightKey.width-1);
    await check();
    await theme.click();
    await p.waitForFunction(()=>document.documentElement.dataset.theme==='dark'&&!document.documentElement.hasAttribute('data-wipe'));
   }
  }
  await check();
 }
 await scrub(.37);
 await navigate('/figures','.mobile-archive-link[data-nav-view=figures]');
 await navigate('/','.mobile-archive-link[data-nav-view=map]');
 await slider.press('End');await check();
 await p.emulateMedia({reducedMotion:'reduce'});
 await p.reload();await slider.waitFor();assert.equal(await check(),end);
 await scrub(.12);
 assert.deepEqual(errors,[]);
 console.log('Map timeline, overlapping sites, replay, themes, navigation and reduced motion OK');
 await c.close();
}finally{await browser.close()}
