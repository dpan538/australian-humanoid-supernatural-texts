// Exercise the shipped markup, including a touch device with no hover support.
import assert from 'node:assert/strict';
import {chromium} from 'playwright';

const origin=process.env.ORIGIN || 'http://127.0.0.1:'+Number(process.env.PORT||3187);
const browser=await chromium.launch({channel:process.env.CHANNEL||'chrome',headless:true});
try {
 const c=await browser.newContext({
  baseURL:origin,viewport:{width:390,height:844},hasTouch:true,isMobile:true,reducedMotion:'reduce'
 });
 await c.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort());
 const p=await c.newPage(),q=s=>p.locator(s),errors=[];
 p.setDefaultTimeout(5000);
 p.on('pageerror',e=>errors.push(e.message));
 const control=q('.mobile-theme-button:visible');
 async function checkMode(mode) {
  const light=mode==='light';
  await p.waitForSelector('html[data-theme='+mode+']:not([data-wipe])');
  assert.equal(await control.getAttribute('aria-pressed'),String(light));
  assert.equal(await control.getAttribute('aria-label'),'Switch to '+(light?'dark':'light')+' mode');
  assert.deepEqual(await control.locator('[data-symbol]:visible').evaluateAll(nodes=>nodes.map(n=>n.dataset.symbol)),[light?'sun':'moon']);
  const rect=await control.boundingBox();
  assert(rect.width>=40&&rect.height>=40,JSON.stringify(rect));
 }
 const noOverflow=async()=>assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1),p.url());
 async function checkStats(){
  const cells=await q('.mobile-figures-intro-stats>div').evaluateAll(nodes=>nodes.map(el=>{
   const box=el.getBoundingClientRect(),value=el.querySelector('dd');
   return [box.top,value.getBoundingClientRect().left-box.left,
     value.scrollWidth-value.clientWidth,getComputedStyle(el).borderTopWidth];
  }));
  assert.equal(cells.length,3);
  assert(cells.every(([y,inset,overflow,border])=>y===cells[0][0]&&inset>=8&&overflow<=1&&border==='0px'),JSON.stringify(cells));
 }
 const record='/records/3831-medicine-man-in-native-tribes-of-the-northern-territory-of-australia';
 for(const width of [320,390,430,720]) {
  await p.setViewportSize({width,height:844});
  for(const path of ['/','/density','/dashboard','/source','/about','/figures','/figures/yowie','/figures/ghost',record]) {
   await p.goto(path);
   await checkMode('dark');
   await noOverflow();
   if(path.startsWith('/figures/'))await checkStats();
   await control.tap();
   await checkMode('light');
   await noOverflow();
   if(path.startsWith('/figures/'))await checkStats();
   await control.tap();
   await checkMode('dark');
  }
  console.log('Both modes, icons and page width at',width);
 }
 await p.setViewportSize({width:390,height:844});
 await p.goto('/about');
 assert.equal(await q('.mobile-about-copy .edition-section').count(),8);
 await q('#phone-about-boundary-title').tap();
 assert.equal(await q('.archive-limits li:visible').count(),6);
 await p.emulateMedia({reducedMotion:'no-preference'});
 await control.tap();
 await checkMode('light');
 await p.reload();
 await checkMode('light');
 await q('.mobile-about-copy .edition-section[open]').waitFor();
 await control.evaluate(b=>{b.click();b.click();b.click()});
 await checkMode('dark');
 await p.emulateMedia({reducedMotion:'reduce'});
 await p.goto('/source');
 await control.tap();
 await p.goBack();
 await checkMode('light');
 await p.goto('/source');
 await q('.phone-lab .text-pairs').waitFor();
 await q('.phone-lab [data-example] output').first().waitFor();
 assert.equal(await q('.phone-lab [data-example] output:visible').count(),20);
 const find=q('.phone-find');
 assert.equal(await q('.phone-entry').count(),199);
 await find.locator('..').locator(':scope > summary').tap();
 await find.fill('Internet Archive');
 const row=q('.phone-entry:visible').first();
 await row.locator('summary').first().tap();
 await row.locator('[data-inspect]').tap();
 await noOverflow();
 // Hold every external module until the reader has already used the chart.
 let release;
 const pending=new Promise(resolve=>{release=resolve});
 const delayed=new Set();
 const defer=async route=>{
  delayed.add(new URL(route.request().url()).pathname);
  await pending;
  await route.continue();
 };
 await p.route('**/assets/*.js',defer);
 const tabs=q('.mobile-comparisons [data-tab]');
 const unit=q('[data-cross-unit]'),band=q('[data-cross-band]');
 try{
  await p.goto('/density',{waitUntil:'commit'});
  await tabs.first().waitFor();
  assert.equal(await q('.mobile-density-view .phone-volume>div').count(),7);
  assert.equal(await tabs.count(),6);
  assert.match(await q('.cross-summary').innerText(),/MiniLM/);
  await q('[data-tab="2"]').tap();
  await q('#chart-2').waitFor();
  await tabs.last().tap();
  await band.selectOption({index:5});
  await unit.selectOption({index:1});
  assert.match(await q('.cluster-sources td:not(.no-base)').first().innerText(),/%$/);
  assert(delayed.has('/assets/site.js'));
  await noOverflow();
 }finally{release()}
 await p.waitForLoadState('load');
 await p.unroute('**/assets/*.js',defer);
 await p.reload();
 assert.equal(await band.evaluate(el=>el.selectedIndex),5);
 assert.equal(await unit.evaluate(el=>el.selectedIndex),1);
 const grid=q('.cross-model .matrix-scroll');
 const pinned=await grid.evaluate(el=>{
  const row=el.querySelector('tbody th'),col=el.querySelector('thead th:last-child');
  const left=row.getBoundingClientRect().left,top=col.getBoundingClientRect().top;
  el.scrollTo(el.scrollWidth,el.scrollHeight);
  return el.scrollLeft>0&&Math.abs(row.getBoundingClientRect().left-left)<4
    &&Math.abs(col.getBoundingClientRect().top-top)<4;
 });
 assert(pinned,'Keep row and column labels in sight');
 console.log('Comparison and filters available before external scripts, selections restored after reload');
 for(const tab of await tabs.all()){
  await tab.tap();
  assert.equal(await tab.getAttribute('aria-selected'),'true');
  await noOverflow();
 }
 await p.goto('/dashboard');
 await q('.phone-console .dashboard-console').waitFor({state:'attached'});
 await q('.phone-console>summary').tap();
 for(const mode of ['locations','sources','records']){
  await q('.phone-console [data-mode='+mode+']:visible').first().tap();
  await q('.phone-console [data-field-mode='+mode+']').waitFor();
  await noOverflow();
 }
 await q('.mobile-pairs>summary').tap();
 await q('.mobile-pairs [data-lens=paths]').tap();
 await q('.mobile-pairs .path-view svg').first().waitFor();
 await noOverflow();
 for(const [path,pattern] of [['/robots.txt',/Sitemap: .*sitemap.xml/],['/llms.txt',/MiniLM/],['/llms-full.txt',/TF-IDF/],['/data/methods.json',/lexical_cosine_min/],['/source',/MiniLM/]]){
  const res=await c.request.get(path);
  assert.equal(res.status(),200,path);
  assert.match(await res.text(),pattern);
 }
 assert.equal((await c.request.get('/site.sqlite')).status(),404);
 assert.deepEqual(errors,[]);
 console.log('Touch, rapid switching, reload, history, mobile comparisons and crawler metadata OK');
} finally {
 await browser.close();
}
