import {chromium} from 'playwright';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const origin='http://127.0.0.1:'+Number(process.env.PORT||3187);
const browser=await chromium.launch({channel:process.env.CHANNEL||'chrome',headless:true});
try{
 const c=await browser.newContext({baseURL:origin,viewport:{width:1680,height:962},reducedMotion:'reduce'});
 await c.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort());
 const p=await c.newPage(),q=s=>p.locator(s);
 p.setDefaultTimeout(5000);
 const errors=[];p.on('pageerror',e=>errors.push(e.message));
 const json=file=>JSON.parse(readFileSync(new URL('../dist/current/'+file,import.meta.url)));
 const corpus=json('data/frontend-data.json'),audit=json('semantic-audit.json');
 const records=new Map(corpus.records.map(r=>[r.record_id,r]));
 const bands=corpus.date_bands.filter(b=>b.id!=='undated');
 async function fits(sel){
  const overflow=await q(sel).evaluateAll(ns=>ns.filter(n=>n.clientWidth&&n.scrollWidth>n.clientWidth+1).map(n=>[n.className,n.scrollWidth-n.clientWidth]));
  assert.deepEqual(overflow,[],sel+' '+JSON.stringify(overflow));
 }
 for(const url of ['/semantic-audit.json','/assets/minilm-v1.bin','/data/minilm-v1.bin']){
  const response=await c.request.get(url);assert.equal(response.status(),404,url);await response.dispose();
 }
 await p.goto('/density');
 const open=()=>q('.topic-open:visible').click();
 await open();
 const dialog=q('.topic-dialog');
 assert(await dialog.isVisible());
 const rows=dialog.locator('.topic-row');
 assert.equal(await rows.count(),audit.groups.length);
 for(const [i,g] of audit.groups.entries()){
  const expected=bands.map(b=>g.ids.filter(id=>records.get(id).date_band===b.id).length);
  const actual=await rows.nth(i).locator('[data-n]').evaluateAll(ns=>ns.map(n=>+n.dataset.n));
  assert.deepEqual(actual,expected);
 }
 const peakRows=dialog.locator('.peak-reading details,.peak-reading .peak-empty');
 assert.equal(await peakRows.count(),bands.length);
 for(const [i,b] of bands.entries()){
  const year=json('data/annual.json').filter(r=>r.year>=b.start&&r.year<=b.end).sort((a,b)=>b.recorded-a.recorded)[0];
  assert.match(await peakRows.nth(i).innerText(),new RegExp(year.year+'\\s+'+year.recorded+' records'));
 }
 await rows.first().locator('summary').click();
 assert(await rows.first().locator('a').first().isVisible());
 await dialog.locator('[data-peak] summary').first().click();
 assert.equal(await dialog.locator('[data-peak][open] a').count(),2);
 await p.keyboard.press('Escape');
 assert(await q('.topic-open:focus').count());
 for(const width of [1680,1280,390,320]){
  await p.setViewportSize({width,height:844});
  for(let theme=0;theme<2;theme++){
   await open();
   await fits('.topic-dialog,.topic-dialog .topics,.topic-dialog .topic-grid,.topic-dialog [data-cluster-band],.topic-dialog .peak-reading');
   await p.keyboard.press('Escape');
   await q(width<=720?'.mobile-theme-button:visible':'.theme-mode-control:visible').first().click();
  }
 }
 console.log('Cluster cells, six annual peaks, keyboard and theme widths OK');
 await p.setViewportSize({width:1680,height:962});
 await p.goto('/dashboard');
 await q('.dashboard-expand-right').click();
 await q('.dashboard-console.is-expanded .topic-jump').click();
 assert(await q('.dashboard-console .topics:focus').count());
 const filter=bands[4].id;
 await q('.dashboard-console [data-band="'+filter+'"]').click();
 await q('.dashboard-console[data-scope="'+filter+'"] .topics .is-current').first().waitFor();
 assert.equal(await q('.dashboard-console .topics .is-current').count(),1+audit.groups.length);
 await p.goto('/figures/yowie');
 const groups=q('.figure-reading .figure-topics details');
 assert.equal(await groups.count(),4);
 await groups.first().locator('summary').click();
 assert(await groups.first().locator('a').first().isVisible());
 await q('.region-backup>summary').click();
 assert(await q('.region-backup[open]').count());
 await p.goto('/source');
 const firstPair=await q('.semantic-pick').textContent();
 await q('[data-turn="1"]').click();
 assert.notEqual(await q('.semantic-pick').textContent(),firstPair);
 await p.keyboard.press('ArrowLeft');
 assert.equal(await q('.semantic-pick').textContent(),firstPair);
 assert(await q('.semantic-pick mark').count()>0);
 await q('.semantic-pick .match-terms').click();
 assert.equal(await q('.semantic-pick .match-terms').getAttribute('aria-pressed'),'false');
 const pick=q('[data-example][aria-pressed=true]');
 const topic=await pick.getAttribute('data-example');
 for(const key of ['wording','context']){
  await q('[data-score="'+key+'"]').click();
  const scores=await q('[data-example] b').allTextContents();
  assert.deepEqual(scores.map(Number),scores.map(Number).sort((a,b)=>b-a));
  assert.equal(await pick.getAttribute('data-example'),topic);
 }
 const sources=JSON.parse(await q('.lab-values').textContent());
 const keys=await q('template[data-semantic-source]').evaluateAll(ns=>ns.map(n=>+n.dataset.semanticSource));
 for(const present of [false,true]){
  const index=sources.findIndex(s=>keys.includes(s.id)===present);
  if(index<0)continue;
  await q('.lab-select select').selectOption({index});
  assert.equal(await q('.semantic-pick a').count(),present?2:0);
 }
 assert.match(await q('.semantic-pick .match-terms').textContent(),/Shared terms · .+/);
 for(const width of [1680,1280,900,760]){
  await p.setViewportSize({width,height:844});
  for(let theme=0;theme<2;theme++){
   await fits('.source-split-layout .source-rollup-scroll:visible,.semantic-source,.semantic-pick,.text-pairs,.pair-menu,.reading-scores');
   await q('.theme-mode-control:visible').first().click();
  }
 }
 await p.setViewportSize({width:1680,height:962});
 const record=await q('.semantic-pick a').first().getAttribute('href');
 const hit=await q('.semantic-pick a').last().getAttribute('href');
 await p.goto(record);
 for(const width of [1680,390,320]){
  await p.setViewportSize({width,height:844});
  await q('.semantic-record:visible').first().waitFor();
  assert.equal(await q('.semantic-record:visible a').first().getAttribute('href'),hit);
  await fits('.semantic-record:visible,.semantic-record:visible article');
 }
 assert.deepEqual(errors,[]);
 console.log('Dashboard context, figure details, private files and linked record candidates OK');
}finally{await browser.close()}
