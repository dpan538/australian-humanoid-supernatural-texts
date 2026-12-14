// Verify that the responsive presentation and the terminal refer to the
// same Rust series. One tab, including a live transition in each direction.
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const origin='http://127.0.0.1:'+Number(process.env.PORT||3187);
const browser=await chromium.launch({channel:process.env.CHANNEL||'chrome',headless:true});
try{
 const c=await browser.newContext({baseURL:origin,viewport:{width:1680,height:962},reducedMotion:'reduce'});
 await c.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort());
 const p=await c.newPage(),q=s=>p.locator(s),errors=[];
 p.setDefaultTimeout(6500);
 p.on('pageerror',e=>errors.push(e.message));
 const toggle=async(to,animated=false)=>{
  await q('.theme-mode-control:visible').first().click();
  await p.waitForFunction(theme=>document.documentElement.dataset.theme===theme,to);
  if(animated){
   await p.waitForFunction(()=>document.getAnimations().some(a=>a.animationName==='paper-sweep'));
  }
  await p.waitForFunction(()=>!document.documentElement.hasAttribute('data-wipe'));
 };
 const checkDates=async()=>{
  const positions=await q('.time-cutter-grid button[data-band]').evaluateAll(rows=>rows.map(btn=>{
   const year=btn.querySelector('.time-cutter-period'),range=document.createRange();
   range.selectNodeContents(year);
   const date=range.getBoundingClientRect(),row=btn.getBoundingClientRect();
   return [btn.querySelector('b').getBoundingClientRect().left,date.left,date.right,btn.querySelector('em').getBoundingClientRect().right,(date.left+date.right-row.left-row.right)/2];
  }));
  assert.equal(positions.length,6);
  assert(positions.every(row=>row.every((v,i)=>Math.abs(v-positions[0][i])<.5)&&Math.abs(row[4])<1),JSON.stringify(positions));
 };
 const fits=async selectors=>{
  const bad=await q(selectors).evaluateAll(ns=>ns.filter(n=>n.clientWidth&&n.scrollWidth>n.clientWidth+2).map(n=>[n.className,n.scrollWidth-n.clientWidth]));
  assert.deepEqual(bad,[]);
 };
 // Selection is persistent. It must not pulse like a keyboard focus ring.
 const checkSelection=async selector=>{
  await p.emulateMedia({reducedMotion:'no-preference'});
  await p.mouse.move(0,0);
  const button=q(selector);
  assert(await button.evaluate(n=>{
   const s=getComputedStyle(n);
   return s.outlineStyle==='none'&&!s.animationName.includes('control-breathe')&&parseFloat(s.paddingLeft)>=7;
  }),selector);
  await p.emulateMedia({reducedMotion:'reduce'});
 };
 const checkFocus=async selector=>{
  await p.waitForFunction(s=>{
   const n=document.querySelector(s),style=getComputedStyle(n);
   return n.matches(':focus-visible')&&style.boxShadow!=='none'&&style.backgroundColor!=='rgba(0, 0, 0, 0)';
  },selector);
 };
 await p.goto('/');
 await toggle('light');
 for(const [width,height] of [[768,810],[1280,720],[1440,900],[1680,962]]){
  await p.setViewportSize({width,height});
  // Force the new viewport's type selection before awaiting the font set.
  await q('.atlas-heading').evaluate(async el=>{
   const style=getComputedStyle(el);
   await document.fonts.load(style.fontWeight+' '+style.fontSize+' '+style.fontFamily,el.textContent);
   await document.fonts.ready;
   await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));
  });
  assert(await q('.atlas-heading').evaluate(el=>{
   const r=document.createRange();r.selectNodeContents(el);
   const a=r.getBoundingClientRect(),b=el.parentElement.getBoundingClientRect();
   return a.left>=b.left&&a.top>=b.top&&a.right<=b.right&&el.parentElement.scrollWidth===el.parentElement.clientWidth;
  }),'Atlas title at '+width);
 }
 const count=await q('.map-cohort [data-record-id]').count();
 assert(count>0);
 assert.equal(await q('[data-terrain]').count(),7);
 for(const b of await q('[data-terrain]').all()){
  await b.focus();
  const key=await b.getAttribute('data-terrain');
  assert(await q('.terrain-surface-layer-'+key+'.is-reading rect').count());
  await b.press('Enter');
  assert.equal(await b.getAttribute('aria-pressed'),'true');
  await b.press('Escape');
  assert.equal(await q('.terrain-surface-layer.is-reading').count(),0);
 }
 assert.equal(await q('.map-cohort [data-record-id]').count(),count);
 await p.goto('/density');
 await checkSelection('.density-chart-switcher button.is-active');
 for(const width of [768,1280,1680]){
  await p.setViewportSize({width,height:962});
  const ticks=q('#chart-0 .density-chart-axis');
  assert.equal(await ticks.count(),10);
  assert(await ticks.evaluateAll(ns=>ns.every(n=>{
   const s=getComputedStyle(n);
   return s.stroke==='none'&&s.fill==='rgb(52, 51, 47)'&&Number(s.fontWeight)>=500&&
    parseFloat(s.fontSize)*n.getScreenCTM().a>=12;
  })));
 }
 for(const series of ['mapped','public']){
  const line=await q('#chart-0 .density-line-'+series).evaluate(n=>[getComputedStyle(n).stroke,getComputedStyle(n).opacity]);
  const swatch=await q('#chart-0 .legend-'+series).evaluate(n=>[getComputedStyle(n).backgroundColor,getComputedStyle(n).opacity]);
  assert.deepEqual(swatch,line);
 }
 for(const i of [1,5]){
  const labels=q('#chart-'+i+' svg text');
  assert(await labels.count());
  assert(await labels.evaluateAll(ns=>ns.every(n=>getComputedStyle(n).stroke==='none')));
 }
 await q('[data-tab="0"]').press('ArrowRight');
 await checkFocus('.density-chart-switcher button.is-active');
 const json=name=>JSON.parse(readFileSync(new URL('../dist/current/'+name,import.meta.url)));
 const {summary,date_bands,records:corpus}=json('data/frontend-data.json');
 const audit=json('semantic-audit.json');
 const sum=ns=>ns.reduce((a,b)=>a+b,0);
 const numbers=selector=>q(selector).evaluateAll(ns=>ns.map(n=>+n.textContent.replaceAll(',','')));
 await q('[data-tab="2"]').click();
 const discs=q('.disc-field button');
 assert.equal(await discs.count(),32);
 const bubbles=q('.bubble-pack .bubble');
 const areas=await bubbles.evaluateAll(nodes=>nodes.map(b=>[b.querySelector('.outline').r.baseVal.value**2,Number(b.querySelector('.fill').dataset.mapped)**2]));
 for(const [index,key] of ['public','mapped'].entries()){
  const counts=await numbers('.disc-field .volume-'+key);
  const peak=(await numbers('.disc-field .volume-public'))[0];
  counts.forEach((n,i)=>assert(Math.abs(areas[i][index]/100**2-n/peak)<.0001));
 }
 assert.deepEqual(await numbers('.disc-field button:visible .volume-public'),await numbers('.density-figure-rail .rail-mark span'));
 await q('[data-area=mapped]').click();
 assert(await bubbles.evaluateAll(ns=>ns.every(g=>{const c=g.querySelector('.fill');return c.getAttribute('r')===c.dataset.mapped})));
 await q('[data-page="1"]').click();
 assert.equal(await q('.bubble-pager span').textContent(),'9–16 of 32');
 await q('[data-page="-1"]').click();
 await q('[data-area=public]').click();
 for(const i of [3,4]){
  await q('[data-tab="'+i+'"]').click();
  const sel='#chart-'+i;
  for(const [index,key] of ['public','mapped'].entries()){
   const values=await numbers(sel+' .volume-'+key);
   assert.equal(sum(values),index?summary.mapped_record_count:summary.record_count);
   if(i===3){
    const arcs=await q('.source-ring').nth(index).locator('circle').evaluateAll(ns=>ns.map(n=>parseInt(n.getAttribute('stroke-dasharray'))));
    assert.deepEqual(arcs,values.filter(Boolean));
   }
  }
  const row=q(sel+' tr[data-key] button').first();
  await row.click();
  assert.equal(await q(sel+' svg .linked').count(),2);
  await row.press('Escape');
  assert.equal(await q(sel+' .linked').count(),0);
 }
 assert(await q('#chart-4').getByText('Australian Capital Territory').count());
 await q('[data-tab="5"]').click();
 const membership=new Map(corpus.map(r=>[r.record_id,r.date_band]));
 for(let i=0;i<=date_bands.length;i++){
  await q('[data-cross-band]').selectOption({index:i});
  const rows=await q('.cluster-sources tbody tr').evaluateAll(rs=>rs.map(row=>[...row.querySelectorAll('td')].map(td=>td.textContent==='—'?0:+td.textContent.replaceAll(',',''))));
  const band=date_bands[i-1];
  assert.deepEqual(rows.map(sum),audit.groups.map(g=>g.ids.filter(id=>!band||membership.get(id)===band.id).length));
  const headers=await q('[data-sample]').evaluateAll(ns=>ns.map(n=>n.textContent.replaceAll(',','').split(' / ').map(Number)));
  assert.equal(sum(headers.map(h=>h[1])),band?band.record_count:summary.record_count);
  headers.forEach(([n,base],col)=>{assert(n<=base);assert.equal(sum(rows.map(row=>row[col])),n)});
 }
 await q('[data-cross-band]').selectOption({index:0});
 await q('[data-cross-unit]').selectOption({index:1});
 assert((await q('[data-series]').first().textContent()).endsWith('%'));
 await q('[data-cross-view]').selectOption('figure');
 assert(await q('.density-heatmap-chart').isVisible());
 const series=()=>q('#chart-0 .density-chart-path').evaluateAll(ns=>ns.map(n=>n.getAttribute('points')));
 const before=await series();
 assert.equal(before.length,2);
 await toggle('dark');
 assert.deepEqual(await series(),before);
 await toggle('light');
 await p.goto('/figures');
 const link=q('.figure-dictionary-related-card a[href*="yowie"]:visible').first();
 for(const mode of ['hover','keyboard']){
  if(mode==='hover')await link.hover();
  else {await p.mouse.move(0,0);await link.focus();await link.press('Shift+Tab');await p.keyboard.press('Tab')}
  const colors=await link.evaluate(n=>[getComputedStyle(n).backgroundColor,getComputedStyle(n).color,getComputedStyle(n.querySelector('span')).color]);
  assert.deepEqual(colors,['rgb(27, 97, 196)','rgb(255, 255, 255)','rgb(255, 255, 255)']);
 }
 console.log('Terrain previews, density labels and values, curves and related links OK');
 await p.goto('/source');
 const search=q('.source-split-layout input');
 await search.fill('yowie');
 await q('.source-split-layout .source-registry-row:visible').first().click();
 const selected=()=>q('.source-split-layout .source-inspector header b').textContent();
 const name=await selected();assert.match(name,/Yowie/i);
 await p.emulateMedia({reducedMotion:'no-preference'});
 await toggle('dark',true);await toggle('light',true);
 // Reverse an unfinished wipe without losing the selected record.
 const theme=q('.theme-mode-control:visible').first();
 await theme.click();
 await p.waitForFunction(()=>document.documentElement.dataset.theme==='dark'&&document.documentElement.dataset.wipe==='dark');
 await theme.click();
 await p.waitForFunction(()=>document.documentElement.dataset.theme==='light'&&!document.documentElement.hasAttribute('data-wipe'));
 assert.equal(await search.inputValue(),'yowie');assert.equal(await selected(),name);
 await p.emulateMedia({reducedMotion:'reduce'});
 for(const width of [1680,1280,1024,768]){
  await p.setViewportSize({width,height:810});
  await fits('.source-terminal,.source-rollup-scroll,.source-registry-scroll,.source-inspector,.source-header-status');
  for(const key of ['mapping','regional','cumulative']){
   await q('[data-plot='+key+']').click();
   assert.equal(await q('[data-plot-view]:visible').count(),1);
   assert(await q('[data-plot-view='+key+'] svg').isVisible());
   assert.equal(await selected(),name);
   await fits('.lab-layout,.lab-modes,.lab-index,.lab-panels,.lab-panels article.is-shown');
  }
 }
 await p.goto('/dashboard');
 await checkSelection('.console-tabs button.active');
 await q('.console-tabs [data-mode=locations]').focus();
 await p.keyboard.press('Tab');
 await checkFocus('.console-tabs button.active');
 await q('.dashboard-expand-right').click();
 const tab=q('.console-tabs [data-mode=records]');
 await q('.dashboard-console.is-expanded .console-tabs').waitFor();
 const legend=q('.source-donut-legend [data-source-family=repository]');
 const tooltip=q('.dashboard-tooltip');
 for(const width of [768,1024,1280,1680]){
  await p.setViewportSize({width,height:810});
  await p.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
  await fits('.dashboard-index,.console-tabs button,.source-donut-layout,.source-donut-visuals,.source-donut-legend span');
 }
 await legend.hover();
 await q('.source-donut-primary [data-slice=repository].is-active').waitFor();
 assert.equal(await tooltip.count(),0);
 assert.equal(await q('.source-donut-legend [title],.source-donut-segment title,.source-ribbon-segment title').count(),0);
 const segment=q('.source-donut-primary [data-slice=repository]');
 await segment.focus();
 await tooltip.waitFor();
 assert.equal(await tooltip.count(),1);
 assert.equal(await tooltip.textContent(),await segment.getAttribute('aria-label'));
 const bounds=await tooltip.boundingBox();
 const viewport=p.viewportSize();
 assert(bounds.x>=12&&bounds.y>=12&&bounds.x+bounds.width<=viewport.width-11&&bounds.y+bounds.height<=viewport.height-11);
 await legend.focus();
 assert.equal(await tooltip.count(),0);
 await tab.click();
 const matrix=q('.narrative-matrix-grid');
 await matrix.waitFor();
 const reference=await matrix.locator('.matrix-row-fragment').evaluateAll(rows=>rows.map(r=>[...r.querySelectorAll('i')].map(n=>n.title.split(': ').pop())));
 assert(reference.length&&reference.every(row=>row.length===6));
 const bands=q('.time-cutter-grid [data-band]');
 for(const i of [0,1,2,3,5,4]){
  const b=bands.nth(i),id=await b.getAttribute('data-band');
  await b.click();
  await q('[data-scope="'+id+'"] .narrative-matrix-grid').waitFor();
  assert.deepEqual(await matrix.locator('.matrix-bubble:visible').evaluateAll(ns=>ns.map(n=>n.dataset.count)),reference.map(row=>row[i]));
  await fits('.dashboard-index,.dashboard-field-content,.narrative-matrix-grid,.period-detail-grid');
 }
 const chart=()=>q('.record-timeline-chart polyline').evaluateAll(ns=>ns.map(n=>n.getAttribute('points')));
 const lines=await chart();
 assert(lines.length>=2);
 await toggle('dark');
 assert.deepEqual(await chart(),lines);
 await toggle('light');
 assert.deepEqual(await chart(),lines);
 assert.equal(await bands.nth(4).getAttribute('aria-pressed'),'true');
 await q('.network-jump').click();
 await q('.dashboard-track-network.is-expanded').waitFor();
 const layer=q('.pair-layer:not([hidden])');
 const picker=layer.locator('select');
 const checkPoint=async id=>{
  assert.equal(await picker.inputValue(),id);
  assert.equal(await layer.locator('[data-pair][aria-pressed=true]:visible').getAttribute('data-pair'),id);
  assert.equal(await layer.locator('.pair-stats:visible').getAttribute('data-stats'),id);
 };
 assert.equal(await q('.dashboard-track-row,.track-list').count(),0);
 for(const axis of ['all','source','region','origin']){
  await q('.pair-dimension').selectOption(axis);
  const dots=layer.locator('.pair-islands [data-pair]');
  const map=layer.locator('.pair-map');
  await layer.locator('.pair-map.laid-out').waitFor();
  assert.equal(await map.count(),1);
  assert(await map.evaluate(svg=>{
   const box=svg.getBoundingClientRect();
   const marks=[...svg.querySelectorAll('.pair-disc')].map(el=>el.getBoundingClientRect());
   const labels=[...svg.querySelectorAll('.map-name')].map(el=>el.getBoundingClientRect());
   return labels.every(r=>r.left>=box.left&&r.right<=box.right&&r.top>=box.top&&r.bottom<=box.bottom&&
    !marks.some(m=>m.left<r.right&&m.right>r.left&&m.top<r.bottom&&m.bottom>r.top));
  }));
  assert(await map.locator('.bridge').count()>0);
  for(const k of [0,1,2]){
   const names=map.locator('.pair-mark.group-'+k+' text');
   assert.equal(await names.count(),3);
   for(const key of await names.all()){
    const id=await key.locator('..').getAttribute('data-pair');
    assert.equal((await key.textContent()).replace(/\s+/g,' '),await picker.locator('option[value="'+id+'"]').textContent());
    await key.locator('tspan').click();await checkPoint(id);
   }
  }
  assert.equal(await layer.locator('.fit-method[open] .delta-band').count(),6);
  const cell=layer.locator('[data-delta-pair][tabindex="0"]');
  const prev=await cell.getAttribute('data-delta-pair');
  await cell.focus();await p.keyboard.press('ArrowRight');
  const active=await cell.getAttribute('data-delta-pair');
  assert.notEqual(active,prev);
  await p.keyboard.press('Enter');await checkPoint(active);
  await layer.locator('.fit-method summary').click();
  assert.equal(await layer.locator('.deviations:visible').count(),0);
  await layer.locator('.fit-method summary').click();
  const n=await dots.count();
  assert(n>3&&await picker.locator('option').count()===n);
  assert.equal(await layer.locator('.pair-fit [data-pair]').count(),n);
  const stats=await layer.locator('.pair-stats').evaluateAll(rows=>rows.map(row=>[...row.querySelectorAll('.pair-tally b')].map(el=>Number(el.innerText.replace(/[×,]/g,'')))));
  assert(stats.every(([actual,fitted])=>actual>=10&&fitted>0));
  await dots.nth(1).focus();
  await tooltip.waitFor();
  await p.keyboard.press('Enter');
  const id=await picker.inputValue();
  assert.equal(id,await dots.nth(1).getAttribute('data-pair'));
  await q('[data-lens=fit]').click();
  await checkPoint(id);
  const nearest=layer.locator('.pair-nearest:visible');
  const next=await nearest.getAttribute('data-near');
  assert.notEqual(next,id);
  await nearest.click();
  await checkPoint(next);
  await q('[data-lens=clusters]').click();
  await checkPoint(next);
  await picker.selectOption('0');
  await checkPoint('0');
  const peer=layer.locator('.pair-peer:visible').first();
  if(await peer.count()){
   const peerId=await peer.getAttribute('data-near');
   await peer.click();await checkPoint(peerId);
   await picker.selectOption('0');
  }
 }
 async function checkReader(){
  const opener=q('.pair-example:visible');
  const ids=(await opener.getAttribute('data-examples')).split(',');
  assert(ids.length>1&&ids.length<=8);
  await opener.click();
  const card=q('.relation-reader');
  await card.waitFor();
  const first=await card.locator('h2').textContent();
  assert(await card.locator('p').evaluate(n=>n.getBoundingClientRect().top<innerHeight));
  assert((await card.locator('h2').evaluate(n=>parseFloat(getComputedStyle(n).fontSize)))<=32);
  await card.locator('.record-card-nav-next').click();
  await q('#record-card-title-'+ids[1]).waitFor();
  assert.notEqual(await card.locator('h2').textContent(),first);
  assert.equal(await card.locator('.reader-position').textContent(),'Text 2 of '+ids.length);
  await p.keyboard.press('ArrowLeft');
  await q('#record-card-title-'+ids[0]).waitFor();
  await card.locator('.record-card-nav-prev').click();
  await q('#record-card-title-'+ids.at(-1)).waitFor();
  await p.keyboard.press('ArrowRight');
  await q('#record-card-title-'+ids[0]).waitFor();
  await p.keyboard.press('Escape');
  await card.waitFor({state:'detached'});
  assert(await opener.evaluate(n=>n===document.activeElement));
 }
 await q('.pair-dimension').selectOption('source');
 await checkReader();
 await q('[data-lens=paths]').click();
 await checkReader();
 const layout=await q('.dashboard-track-network').evaluate(n=>['.dashboard-panel-title-left','.network-svg','.route-summary'].map(s=>{const r=n.querySelector(s).getBoundingClientRect();return [r.top,r.bottom]}));
 assert(layout[0][1]<=layout[1][0]&&layout[1][1]<=layout[2][0]);
 const routes=q('.route-tools option');
 assert.equal(await routes.evaluateAll(ns=>ns.reduce((n,x)=>n+Number(x.dataset.count),0)),corpus.length);
 await q('[aria-label*="node ACT,"]').click();
 assert.match(await q('.route-summary span').textContent(),/ACT$/);
 assert.equal(await q('.relation-edge.is-active').count(),3);
 assert(await q('.relation-edge').evaluateAll(paths=>paths.every(path=>{
  const box=id=>document.querySelector('[data-node="'+id+'"] .relation-node-box').getBBox();
  const a=box(path.dataset.from),b=box(path.dataset.to);
  const start=path.getPointAtLength(0),end=path.getPointAtLength(path.getTotalLength());
  return Math.abs(start.x-a.x-a.width)<.05&&Math.abs(end.x-b.x)<.05&&start.x<end.x;
 })));
 await q('.network-links').click();
 assert.equal(await q('.network-links').getAttribute('aria-pressed'),'true');
 await q('.dashboard-track-network.show-links .relation-edge:not(.is-active)').first().waitFor({state:'visible',timeout:1800});
 await q('.network-links').click();
 await q('.relation-edge:not(.is-active)').first().waitFor({state:'hidden'});
 await q('.relation-node-place').first().click();
 assert(await q('.relation-node-place').first().evaluate(n=>n.classList.contains('is-active')));
 assert.match(await q('.route-summary span').textContent(),/NSW/);
 await q('[data-lens=clusters]').click();
 await p.keyboard.press('Escape');
 await q('.dashboard-view[data-dashboard-layout=balanced]').waitFor();
 assert.equal(await q('.dashboard-track-network:visible').count(),0);
 await q('.network-jump').click();
 await q('.dashboard-track-network.is-expanded').waitFor();
 for(const width of [768,1024,1680,390,1680]){
  await p.setViewportSize({width,height:844});
  await layer.locator('.pair-plot').scrollIntoViewIfNeeded();
  await fits('.pair-explorer,.pair-plot,.pair-reading,.pair-stats,.pair-tools');
  if(width===390){
   await q('.mobile-pairs [data-lens=fit]').click();
   await picker.selectOption('1');
   await checkPoint('1');
   continue;
  }
  assert.equal(await q('.dashboard-index:visible').count(),0);
 }
 await checkPoint('1');
 await p.keyboard.press('Escape');
 await q('.dashboard-view[data-dashboard-layout=balanced]').waitFor();
 await q('.console-tabs [data-mode=locations]').click();
 await q('.state-index').waitFor();
 await checkDates();
 await q('.time-cutter-grid [data-band]').first().click();
 await p.waitForFunction(()=>document.querySelector('.time-cutter-grid button.active')===document.querySelector('.time-cutter-grid button'));
 const rows=await q('.state-index tbody tr').evaluateAll(rs=>rs.map(r=>[...r.cells].map(n=>n.textContent)));
 assert.equal(rows.length,8);
 assert.equal(rows.reduce((n,r)=>n+Number(r[3]),0),7);
 assert(rows.every(r=>r[4]===(+r[2]?Math.round(100*r[3]/r[2])+'%':'—')));
 for(const width of [1680,1280,1024,768]){
  await p.setViewportSize({width,height:810});
  await fits('.state-index,.preview-reading,.dashboard-field-content,.dashboard-index,.time-cutter');
  await checkDates();
 }
 await q('.dashboard-expand-right').click();
 await q('.dashboard-console.is-expanded .precision-ladder').waitFor();
 assert.equal(await q('.place-role-row i:visible').count(),5);
 await fits('.geo-top-row,.place-role-grid,.precision-ladder,.precision-row');
 assert.deepEqual(errors,[]);
 console.log('Source selection, two-way transition, six matrix filters, timeline, network and responsive widths OK');
}finally{await browser.close()}
