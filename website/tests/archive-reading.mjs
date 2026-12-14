// Check computed colours, real stacked pointer hits, reader navigation and races.
import {chromium} from 'playwright';
import {strict as assert} from 'node:assert';
const baseURL=process.env.ORIGIN||'http://127.0.0.1:3187';
const browser=await chromium.launch({channel:process.env.CHANNEL||'chrome'});
try{
 const page=await browser.newPage({baseURL,viewport:{width:1440,height:910},reducedMotion:'reduce'});
 const q=selector=>page.locator(selector);
 const failed=[],requests=[];
 page.on('pageerror',e=>failed.push(e.message));
 page.on('requestfailed',r=>{if(r.url().includes('/parts/'))failed.push(r.url())});
 page.on('request',r=>{if(/\/(parts|api)\//.test(r.url()))requests.push(new URL(r.url()).pathname)});
 page.setDefaultTimeout(15000);
 const screenshot=async name=>{if(process.env.SHOTS)await page.screenshot({path:process.env.SHOTS+'/'+name+'.png'})};
 async function visit(path,status=200){
  assert.equal((await page.goto(path)).status(),status,path);
  assert.equal(await page.getByRole('main').count(),1,path);
  assert.equal(await page.getByRole('heading',{level:1}).count(),1,path);
  assert.equal(await q('a:not([href]),a[href=""],a[href="#"]').count(),0,path);
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1),path);
 }
 async function contrast(){
  await q('.record-card-body p').waitFor();
  const value=await q('.record-card-body p').evaluate(el=>{
   function luminance(rgb){
    const channels=rgb.match(/\d+/g).slice(0,3).map(v=>v/255).map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4);
    return channels.reduce((a,x,i)=>a+x*[.2126,.7152,.0722][i],0);
   }
   const ink=luminance(getComputedStyle(el).color),paper=luminance(getComputedStyle(el.parentElement).backgroundColor);
   return (Math.max(ink,paper)+.05)/(Math.min(ink,paper)+.05);
  });
  assert(value>=4.5,'Note contrast '+value);
  assert(!await q('.record-card-grid b').evaluateAll(nodes=>nodes.some(n=>n.textContent.includes('_'))));
  console.log(page.url(),await q('html').getAttribute('data-theme'),value.toFixed(2));
 }
 await visit('/');
 await q('.map-time:visible input').press('End');
 await q('.flags-grown').waitFor({state:'attached'});
 const point=await page.evaluate(()=>{
  for(const dot of document.querySelectorAll('.record-flag-dot')){
   const r=dot.getBoundingClientRect(),x=r.x+r.width/2,y=r.y+r.height/2;
   const hits=document.elementsFromPoint(x,y);
   if(hits[0]?.matches('.record-flag-dot')&&hits.filter(e=>e.matches('.record-flag-dot')).length>1)return {x,y};
  }
 });
 assert(point);
 await page.mouse.click(point.x,point.y);
 await contrast();
 await screenshot('map-dark');
 const select=q('.point-switch');
 const id=await select.locator('option:not(:checked)').first().getAttribute('value');
 await select.selectOption(id);
 await q('#record-card-title-'+id).waitFor();
 await page.keyboard.press('Escape');
 await visit('/density');
 for(const theme of ['dark','light']){
  if(theme==='light')await q('.theme-mode-control:visible').first().click();
  await q('.density-band.clickable-record:visible').first().click();
  await contrast();
  await screenshot('density-'+theme);
  await page.keyboard.press('Escape');
 }
 // Delay hydration, not the document. Input must survive the gap.
 const hold=async file=>{
  let release;
  const gate=new Promise(resolve=>{release=resolve});
  await page.route('**/assets/'+file+'.js',async route=>{await gate;await route.continue()});
  return release;
 };
 const releaseDictionary=await hold('dictionary');
 await page.goto('/figures',{waitUntil:'domcontentloaded'});
 requests.length=0;
 const input=q('.figure-dictionary-search-zone input:visible');
 await input.pressSequentially('bunyip',{delay:45});
 releaseDictionary();
 await page.waitForFunction(()=>document.querySelector('.figure-dictionary-results')?.innerText.toLowerCase().includes('bunyip'));
 await page.waitForTimeout(380);
 assert.equal(requests.filter(r=>r==='/api/dictionary').length,1);
 assert.equal(await q('h1').count(),1);
 // Force the first response to arrive after the second. It must not paint.
 await page.route('**/api/dictionary?*',async route=>{
  if(new URL(route.request().url()).searchParams.get('q')==='ghost'){
   await new Promise(done=>setTimeout(done,750));
  }
  await route.continue();
 });
 await input.fill('ghost');
 await page.waitForRequest(r=>r.url().includes('q=ghost'));
 await input.fill('yowie');
 await page.waitForFunction(()=>document.querySelector('.figure-dictionary-results .display-title')?.textContent.toLowerCase().includes('yowie'));
 await page.waitForTimeout(820);
 assert.match(await q('.figure-dictionary-results .display-title').first().textContent(),/yowie/i);
 const releaseDashboard=await hold('dashboard');
 await page.goto('/dashboard',{waitUntil:'domcontentloaded'});
 requests.length=0;
 await page.evaluate(()=>{
  for(const mode of ['locations','sources','locations','sources','records'])document.querySelector('.dashboard-view [data-mode="'+mode+'"]').click();
 });
 releaseDashboard();
 await q('[data-mode=records][aria-pressed=true]:visible').first().waitFor();
 assert.equal(requests.filter(r=>r.startsWith('/parts/dashboard/')).length,1);
 requests.length=0;
 await page.evaluate(()=>{
  for(const mode of ['sources','records','locations'])document.querySelector('.console-tabs [data-mode="'+mode+'"]').click();
  document.querySelector('.dashboard-console [data-band="digital_era"]').click();
 });
 await q('.dashboard-console[data-field-mode=locations][data-scope=digital_era]').waitFor();
 assert.equal(requests.filter(r=>r.startsWith('/parts/dashboard/')).length,1);
 for(const width of [1440,390]){
  await page.setViewportSize({width,height:900});
  await visit('/records/53');
  const check=q('.score-check:visible').first();
  await check.locator('summary').click();
  assert(await check.locator('p').isVisible());
  await visit('/data#title-sensitivity');
  assert(await q('.title-audit').isVisible());
  await screenshot('data'+width);
  for(const path of ['/records/5531' ,'/sources','/sources/99-yowie-central','/search?q=yowie%20central','/privacy','/contact','/terms','/source','/about','/not-found']){
   await visit(path,path==='/not-found'?404:200);
   if(path==='/records/5531')assert(!await q('.publication-stats').evaluate(n=>n.textContent.includes('2,026')));
   if(path==='/sources/99-yowie-central')assert(await q('a[href^="/records/5531-"]').count());
   if(path==='/search?q=yowie%20central')assert(await q('a[href="/sources/99-yowie-central"]').count());
   if(path.startsWith('/search')||path==='/sources'||path==='/not-found')await screenshot(path.split('?')[0].slice(1)+width);
  }
 }
 assert.deepEqual(failed,[]);
 console.log('Both readers, stacked targets, landmarks, navigation and request coalescing OK');
}finally{await browser.close()}
