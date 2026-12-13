// Local functional assertions in addition to the screenshot comparisons.
import {chromium} from 'playwright';
import {strict as assert} from 'node:assert';
const origin='http://127.0.0.1:'+Number(process.env.PORT||3187);
const browser=await chromium.launch({channel:process.env.CHANNEL||'chrome',headless:true});
const errors=[];
try{
 for(const width of [1440,390]){
  const c=await browser.newContext({baseURL:origin,isMobile:width===390,hasTouch:width===390,
   viewport:{width,height:width===390?844:900},deviceScaleFactor:width===390?2:1});
  await c.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort());
  const p=await c.newPage();
  p.setDefaultTimeout(5500);
  p.on('pageerror',e=>errors.push(e.message));
  p.on('response',r=>{if(r.status()>=400)errors.push(r.status()+' '+r.url())});
  await p.goto('/');
  const click=async q=>p.locator(q+':visible').first().click();
  const press=key=>p.keyboard.press(key);
  if(width===1440){
   const manifest=await (await c.request.get('/data/snapshot.json')).json();
   const m=manifest.progress.mapped_records.current;
   const dots=p.locator('.record-flag-layer [data-record-id]');
   assert.equal(await dots.count(),m);
   const timeline=p.locator('.map-time:visible input');
   await timeline.waitFor();
   const steps=await (await c.request.get('/data/annual.json')).json();
   const visible=()=>p.locator('.map-cohort:not(.is-future) [data-record-id]').count();
   assert.equal(await timeline.getAttribute('max'),String(steps.length));
   const initial=Number(await timeline.inputValue());
   assert(initial<steps.length/4);
   await p.waitForTimeout(800);
   assert(Number(await timeline.inputValue())>initial);
   await p.locator('.record-flag-layer.flags-grown').waitFor({state:'attached',timeout:14000});
   assert.equal(await visible(),m);
   await timeline.press('ArrowLeft');
   assert.equal(await visible(),steps.reduce((sum,r)=>sum+r.mapped,0));
   assert.equal(await p.locator('[data-year=undated]').isVisible(),false);
   await timeline.press('Home');
   assert.equal(await visible(),steps[0].mapped);
   const first=p.locator('.map-cohort:not(.is-future) [data-record-id]').first();
   await first.focus();await press('Enter');
   await p.getByRole('dialog').waitFor();
   assert(await p.locator('.record-card-nav-next').isDisabled());
   await press('Escape');
   await timeline.press('End');
   assert.equal(await visible(),m);
   assert.equal(await dots.evaluateAll(ds=>ds.filter(d=>getComputedStyle(d).opacity==='1').length),m);
   const dot=dots.last();
   const id=await dot.getAttribute('data-record-id');
   await dot.focus();
   await press('Enter');
   const dialog=p.getByRole('dialog');
   await dialog.waitFor();
   assert.equal(await dialog.getAttribute('aria-labelledby'),'record-card-title-'+id);
   const next=await p.locator('.record-card-nav-next').getAttribute('data-record-id');
   assert.notEqual(id,next);
   await press('ArrowRight');
   await p.locator('#record-card-title-'+next).waitFor();
   await press('Escape');
   await dialog.waitFor({state:'detached'});
   assert.equal(await p.evaluate(()=>document.activeElement.dataset.recordId),id);
   await p.reload();
   await p.emulateMedia({reducedMotion:'reduce'});
   await p.locator('.record-flag-layer.ready').waitFor({state:'attached'});
   assert.equal(await dots.evaluateAll(ds=>ds.filter(d=>getComputedStyle(d).opacity==='1').length),m);
   console.log('map',m,'calendar playback, dated cutoff, keyboard navigation and reduced motion OK');
   await p.goto('/density');
   const tabs=p.getByRole('tab');
   assert.equal(await tabs.count(),6);
   await tabs.first().focus();
   for(let i=1;i<=6;i++){
    await press('ArrowRight');
    assert.equal(await tabs.nth(i%6).getAttribute('aria-selected'),'true');
    assert.equal(await p.getByRole('tabpanel').count(),1);
   }
   await p.goto('/dashboard');
   await click('.dashboard-expand-right');
   await p.locator('[data-dashboard-layout="right-expanded"]').waitFor();
   await p.locator('.source-donut-segment').first().focus();
   await p.locator('.dashboard-tooltip').waitFor();
   await press('Escape');
   await p.locator('[data-dashboard-layout="balanced"]').waitFor();
   assert(await p.locator('.dashboard-expand-right:focus').count());
   console.log('6 density tabs, donut focus and Escape OK');
  }else{
   const slider=p.locator('.map-time:visible input');
   await slider.waitFor();
   const rect=await slider.boundingBox();
   const touch=await c.newCDPSession(p);
   const move=(type,f)=>touch.send('Input.dispatchTouchEvent',{
    type,touchPoints:type==='touchEnd'?[]:[{x:rect.x+rect.width*f,y:rect.y+rect.height/2}]
   });
   await move('touchStart',.05);
   for(let i=1;i<=7;i++)await move('touchMove',i/10);
   await move('touchEnd');
   await touch.detach();
   const pos=Number(await slider.inputValue())/Number(await slider.getAttribute('max'));
   assert(Math.abs(pos-.7)<.05);
   assert.equal(await p.locator('.map-time-play:visible').getAttribute('data-action'),'play');
   await slider.press('End');
   await click('.mobile-map-region-bars button');
   assert.equal(await p.locator('.mobile-map-region-bars button[aria-pressed=true]').count(),1);
   await click('.mobile-top-search');
   await p.locator('.mobile-search-overlay input').fill('hairy');
   await p.locator('.mobile-search-result b').filter({hasText:/hairy/i}).first().waitFor();
   await press('Escape');
   await p.locator('.mobile-top-search:focus').waitFor();
   await click('.mobile-theme-button');
   await p.waitForFunction(()=>document.documentElement.dataset.theme==='light'&&!document.documentElement.hasAttribute('data-wipe'));
   const theme=await p.locator('html').getAttribute('data-theme');
   await p.goto('/density');
   assert.equal(await p.locator('html').getAttribute('data-theme'),theme);
   const buttons=p.locator('.mobile-expand-trigger:visible');
   await buttons.first().click();
   await buttons.nth(1).click();
   assert.equal(await buttons.first().getAttribute('aria-expanded'),'false');
   assert.equal(await buttons.nth(1).getAttribute('aria-expanded'),'true');
   await click('.mobile-annual-flip');
   assert.equal(await p.locator('.mobile-annual-flip:visible').getAttribute('aria-pressed'),'true');
   console.log('mobile map, typeahead, theme, exclusive expansion and chart flip OK');
  }
  await c.close();
 }
 assert.deepEqual(errors,[]);
}finally{await browser.close()}
