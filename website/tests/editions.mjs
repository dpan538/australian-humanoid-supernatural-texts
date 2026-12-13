// Run against a local build with a single page. Decorations must never
// participate in hit testing or alter the set of public map locations.
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
const origin='http://127.0.0.1:'+Number(process.env.PORT||3187);
const browser=await chromium.launch({channel:process.env.CHANNEL||'chrome',headless:true});
try{
 const c=await browser.newContext({baseURL:origin,reducedMotion:'reduce'});
 await c.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort());
 await c.addInitScript(()=>{
  window.panelAnimations=[];
  window.addEventListener('pagereveal',e=>{
   e.viewTransition?.ready.then(()=>{
    window.panelAnimations=document.getAnimations().map(a=>a.animationName);
   },()=>{});
  });
 });
 const p=await c.newPage(),q=s=>p.locator(s);
 p.setDefaultTimeout(6000);
 const errors=[];
 p.on('pageerror',e=>errors.push(e.message));
 const slider=q('.map-time:visible input'),play=q('.map-time-play:visible');
 const points=q('.map-cohort:not(.is-future) [data-record-id]');
 const snapshot=()=>points.evaluateAll(ns=>ns.map(n=>n.dataset.recordId+'@'+n.getAttribute('cx')+','+n.getAttribute('cy')));
 const seek=async year=>slider.evaluate((n,year)=>{
  const series=JSON.parse(document.querySelector('#map-series').textContent);
  n.value=series.findIndex(v=>v.year===year);
  n.dispatchEvent(new Event('input',{bubbles:true}));
 },year);
 const checkCue=async (theme)=>{
  const rain=theme==='light',name=rain?'rain':'locate';
  await p.waitForFunction(cls=>document.querySelector('.map-cues .'+cls+' path'),name);
  const state=await q('.map-cues').evaluate(node=>{
   const batch=node.lastElementChild;
   const drop=getComputedStyle(batch.querySelector('path'));
   const ring=getComputedStyle(batch.querySelector('circle'));
   return {
    batches:node.childElementCount, max:Math.max(...Array.from(node.children,b=>b.childElementCount)),
    themes:[...new Set(Array.from(node.children,b=>b.getAttribute('class')))],
    animation:[drop.animationName,ring.animationName],
    hit:[drop.pointerEvents,ring.pointerEvents],stroke:ring.stroke
   };
  });
  assert.deepEqual(state.themes,[name]);
  assert.deepEqual(state.animation,rain?['drop-fall','drop-wake']:['pin-lock','pin-signal']);
  assert.deepEqual(state.hit,['none','none']);
  assert.notEqual(state.stroke,'none');
  assert(state.batches<=12&&state.max<=8);
 };
 for(const width of [1680,390]){
  await p.setViewportSize({width,height:width===390?844:962});
  await p.goto('/');
  await slider.waitFor();
  const theme=q(width===390?'.mobile-theme-button:visible':'.theme-mode-control:visible').first();
  if(await q('html').getAttribute('data-theme')==='light')await theme.click();
  const all=await snapshot();
  assert.equal(all.length,JSON.parse(await q('#map-series').textContent()).at(-1).mapped);
  assert.equal(await q('.map-cues > g').count(),0);
  await p.emulateMedia({reducedMotion:'no-preference'});
  await seek(1960);
  await play.click();
  await checkCue('dark');
  await theme.click();
  await checkCue('light');
  await play.click();
  const paused=await slider.inputValue();
  await p.waitForFunction(()=>!document.querySelector('.map-cues > g,.map-cohort.arriving'));
  assert.equal(await slider.inputValue(),paused);
  await play.click();
  await checkCue('light');
  await seek(1951);
  assert.equal(await q('.map-cues > g,.map-cohort.arriving').count(),0);
  const subset=await snapshot();
  assert(subset.length>0&&subset.length<all.length);
  await theme.click();
  await p.waitForFunction(()=>document.documentElement.dataset.theme==='dark'&&!document.documentElement.hasAttribute('data-wipe'));
  assert.deepEqual(await snapshot(),subset);
  await play.click();
  await checkCue('dark');
  await p.emulateMedia({reducedMotion:'reduce'});
  await p.waitForFunction(()=>document.querySelector('.map-time-play').dataset.action==='replay');
  assert.deepEqual(await snapshot(),all);
  assert.equal(await q('.map-cues > g,.map-cohort.arriving').count(),0);
 }
 // The light page moves vertically. The framed horizontal transition
 // belongs to the dark edition (covered by timeline.mjs).
 await p.setViewportSize({width:1680,height:962});
 await p.emulateMedia({reducedMotion:'no-preference'});
 await q('.theme-mode-control:visible').first().click();
 await p.waitForFunction(()=>document.documentElement.dataset.theme==='light'&&!document.documentElement.hasAttribute('data-wipe'));
 await slider.press('End');
 // Labels must clear nearby dots in the fully populated desktop map.
 const obscured=await p.evaluate(()=>{
  const plane=document.querySelector('.map-flag-plane');
  const pts=[...plane.querySelectorAll('[data-record-id]')].map(n=>{
   const {x,y}=new DOMPoint(n.cx.baseVal.value,n.cy.baseVal.value).matrixTransform(plane.getScreenCTM());
   return {x,y};
  });
  return [...plane.querySelectorAll('.state-label')].filter(n=>{
   const b=n.getBoundingClientRect();
   return pts.some(({x,y})=>x>b.left&&x<b.right&&y>b.top&&y<b.bottom);
  }).map(n=>n.textContent);
 });
 assert.deepEqual(obscured,[]);
 await p.goto('/dashboard');
 for(const path of ['/figures','/']){
  await q('.view-cycle-button:visible').first().click();
  await p.waitForURL(origin+path);
  await p.waitForTimeout(650);
  assert.equal(await q('html').getAttribute('data-theme'),'light');
  const names=await p.evaluate(()=>window.panelAnimations);
  console.log(path,[...new Set(names.filter(name=>/^(leaf|route)-/.test(name)))]);
  if(await q('html').evaluate(n=>n.classList.contains('page-transition'))){
   assert(names.includes('leaf-in')&&names.includes('leaf-out'),JSON.stringify(names));
  }
  assert.equal(await q('.terminal-stage > .view-area:visible').evaluate(n=>getComputedStyle(n).borderTopWidth),'0px');
 }
 assert.deepEqual(errors,[]);
 console.log('Light and dark map cues, cleanup, hit testing and coordinate stability OK');
}finally{await browser.close()}
