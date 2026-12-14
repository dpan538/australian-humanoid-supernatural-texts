// One local tab. Compare the rendered metrics with the published records.
import {readFileSync} from 'node:fs';
import {chromium} from 'playwright';
import {strict as assert} from 'node:assert';
const origin='http://127.0.0.1:'+Number(process.env.PORT||3187);
const browser=await chromium.launch({channel:process.env.CHANNEL||'chrome',headless:true});
try{
 const c=await browser.newContext({baseURL:origin,viewport:{width:1680,height:962},reducedMotion:'reduce'});
 await c.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort());
 const p=await c.newPage(),errors=[];
 p.on('pageerror',e=>errors.push(e.message));
 p.setDefaultTimeout(5000);
 const q=s=>p.locator(s);
 const all=JSON.parse(readFileSync(new URL('../dist/current/data/frontend-data.json',import.meta.url),'utf8'));
 const pct=(v,n)=>(100*v/n).toFixed(1)+'%';
 const validateTable=async()=>{
  const table=q('.diversity:visible');
  assert.equal(await table.locator('td').count(),18);
  const bands=all.date_bands.filter(b=>b.id!=='undated');
  for(const b of bands){
   const records=all.records.filter(r=>r.date_band===b.id);
   const groups=new Map();
   for(const r of records)groups.set(r.source_id,(groups.get(r.source_id)||0)+1);
   const top=[...groups.values()].sort((a,b)=>b-a).slice(0,3).reduce((x,y)=>x+y,0);
   assert.deepEqual(await table.locator('td[data-period-key="'+b.id+'"]').allTextContents(),
    [String(groups.size),pct(top,records.length),pct(records.filter(r=>r.has_strict_map_point).length,records.length)]);
  }
 };
 await p.goto('/dashboard');
 await validateTable();
 const compare=q('.dashboard-console [data-compare=federation_era]');
 await compare.hover();
 await q('g.is-reading[data-period-key=federation_era]').waitFor({state:'attached'});
 await compare.click();
 await q('[data-scope="federation_era"] [data-compare][aria-pressed=true]').waitFor();
 await validateTable();
 await compare.press('Enter');
 await q('[data-scope=all]').waitFor();
 await q('.dashboard-expand-right').click();
 await q('.dashboard-console.is-expanded').waitFor();
 await validateTable();
 const bands=all.date_bands.filter(b=>b.id!=='undated');
 const readProfiles=()=>q('.source-rank-row').evaluateAll(rows=>rows.map(r=>({
  name:r.firstElementChild.firstChild.textContent,
  count:Number(r.querySelector('b').textContent.split(' · ')[0].replaceAll(',','')),
  cells:[...r.querySelectorAll('.source-profile-cell')].map(cell=>({
   key:cell.dataset.periodKey,
   count:Number(cell.querySelector('strong').textContent.replaceAll(',','')),
   active:cell.getAttribute('aria-current')==='true',
   level:parseFloat(cell.style.getPropertyValue('--level'))
  }))
 })));
 const profiles=await readProfiles();
 assert(profiles.every(r=>r.cells.length===bands.length&&!r.cells.some(v=>v.active)));
 for(const [i,band] of bands.entries()){
  await q('.dashboard-console [data-band="'+band.id+'"]').click();
  await q('.dashboard-console.is-expanded[data-scope="'+band.id+'"]').waitFor();
  const ranked=await readProfiles();
  assert.equal(ranked.reduce((sum,row)=>sum+row.count,0),band.record_count);
  assert.equal(ranked.length,profiles.filter(r=>r.cells[i].count).length);
  for(const row of ranked){
   const full=profiles.find(r=>r.name===row.name);
   assert.equal(row.count,full.cells[i].count);
   assert.deepEqual(row.cells,full.cells.map(cell=>({...cell,active:cell.key===band.id})));
  }
  assert.equal(await q('.source-period-ribbon g').evaluateAll(gs=>gs.filter(g=>g.querySelector('rect[height]:not([height="0"])')).length),bands.length);
  if(i===4){
   const target=q('.source-rank-row[data-source-family=modern_web] .source-profile-cell').last();
   await target.focus();
   await q('.source-ranked-module .dashboard-tooltip').waitFor();
   assert.match(await q('.dashboard-tooltip').textContent(),/1,555 of 2,427/);
   for(const width of [1680,1440,1280,1200,1100,1024]){
    await p.setViewportSize({width,height:962});
    const overflow=await q('.source-rank-row,.source-profile-cell,.source-profile-cell span').evaluateAll(ns=>ns.some(el=>el.scrollWidth>el.clientWidth+1));
    assert(!overflow,'profile overflow at '+width);
   }
   await p.setViewportSize({width:1680,height:962});
  }
 }
 await q('.dashboard-console [data-band="'+bands.at(-1).id+'"]').click();
 await q('.dashboard-console[data-scope=all]').waitFor();
 await p.keyboard.press('Escape');
 await q('.dashboard-console:not(.is-expanded)').waitFor();
 for(const [width,height] of [[1920,1080],[1680,962],[1440,900],[1366,768],[1280,720],[1200,800],[1024,768],[768,800],[390,844],[320,740]]){
  await p.setViewportSize({width,height});
  await p.waitForTimeout(100);
  assert(await q('.diversity:visible').count());
  for(const s of ['.diversity','.diversity table','.time-cutter-grid','.dashboard-console']){
   const overflow=await q(s+':visible').evaluateAll(nodes=>nodes.map(n=>n.scrollWidth-n.clientWidth));
   assert(overflow.every(v=>v===0),s+' overflow '+overflow+'px at '+width);
  }
  if(width>=1200){
   const last=await q('.diversity tbody tr:last-child td').last().boundingBox();
   const panel=await q('.dashboard-console').boundingBox();
   assert(last.y+last.height<=panel.y+panel.height+1,'last metric clipped at '+width);
   const offsets=await p.evaluate(()=>[...document.querySelectorAll('.source-period-ribbon g')].map((g,i)=>{
    const c=document.querySelectorAll('.dashboard-console .diversity th[data-period-key]')[i].getBoundingClientRect();
    const r=g.querySelector('rect').getBoundingClientRect();return Math.abs(c.x+c.width/2-r.x-r.width/2)
   }));
   assert(Math.max(...offsets)<2,'alignment '+offsets);
  }
 }
 await validateTable();
 await q('.diversity:visible [data-compare=digital_era]').click();
 const digitalTotal=all.records.filter(r=>r.date_band==='digital_era').length.toLocaleString('en-AU');
 assert((await q('.diversity:visible p').textContent()).includes(digitalTotal+' records'));
 console.log('Six periods, full and filtered scopes, buttons, alignment and overflow OK');
 await p.setViewportSize({width:1680,height:962});
 const setView=async mode=>{
  await q('.console-tabs [data-mode='+mode+']').click();
  await q('.dashboard-console[data-field-mode='+mode+']').waitFor();
 };
 await q('.theme-mode-control:visible').click();
 for(const band of [{id:'all'},...bands]){
  await setView('records');
  if(band.id!=='all'){
   await q('.time-cutter-grid [data-band="'+band.id+'"]').click();
   await q('.dashboard-console[data-scope="'+band.id+'"]').waitFor();
  }
  const records=all.records.filter(r=>band.id==='all'||r.date_band===band.id);
  const dated=records.filter(r=>r.year);
  const mapped=records.filter(r=>r.has_strict_map_point);
  const periods=await q('.mix thead th[aria-label]').evaluateAll(ns=>ns.map(th=>th.getAttribute('aria-label').split('–').map(Number)));
  const cells=await q('.mix tbody tr').evaluateAll(rs=>rs.map(r=>[...r.cells].slice(1).map(el=>+el.textContent.replaceAll(',',''))));
  assert.equal(cells.reduce((sum,row)=>sum+row.at(-1),0),dated.length);
  for(const [i,[a,b]] of periods.entries()){
   assert.equal(cells.reduce((sum,row)=>sum+row[i],0),dated.filter(r=>r.year>=a&&r.year<=b).length,band.id+' '+a);
  }
  if(band.id==='late_twentieth_century'){
   const first=q('.mix td[tabindex="0"]');
   await first.focus();
   await q('.mix .dashboard-tooltip').waitFor();
   const label=await first.getAttribute('aria-label');
   await p.keyboard.press('ArrowRight');
   assert.notEqual(await first.getAttribute('aria-label'),label);
   assert(await first.evaluate(el=>el===document.activeElement));
  }
  await setView('locations');
  assert.equal(await q('.state-coverage-mark').count(),8);
  const list=await q('.precision-strip li b').allTextContents();
  assert.equal(list.reduce((s,n)=>s+Number(n.replaceAll(',','')),0),mapped.length);
  const rows=await q('.state-index tbody tr').evaluateAll(rs=>rs.map(r=>[...r.cells].map(c=>c.textContent)));
  for(const [region,,n,m,rate] of rows){
   const actual=records.filter(r=>r.state_territory===region);
   assert.equal(+n.replaceAll(',',''),actual.length);
   assert.equal(+m.replaceAll(',',''),actual.filter(r=>r.has_strict_map_point).length);
   assert.equal(rate,actual.length?Math.round(100*actual.filter(r=>r.has_strict_map_point).length/actual.length)+'%':'—');
  }
 }
 await q('.theme-mode-control:visible').click();
 console.log('Dated matrix totals, year boundaries, state rates and mapped precision OK');
 await p.goto('/source');
 const picker=q('.field-lab select');
 await q('.open-plots').click();
 const data=JSON.parse(await q('.lab-values').textContent());
 const familyById=new Map(data.map(s=>[s.id,s.family]));
 for(const profile of profiles){
  const family=all.records.filter(r=>familyById.get(r.source_id)===profile.name);
  assert.equal(profile.count,family.length,profile.name);
  for(const cell of profile.cells){
   const value=family.filter(r=>r.date_band===cell.key).length;
   assert.equal(cell.count,value);
   assert(Math.abs(cell.level-100*value/family.length)<.0001);
  }
 }
 const rows=new Map();
 for(const r of all.records){
  const row=rows.get(r.source_id)||{n:0,m:0};
  row.n++;row.m+=Number(r.has_strict_map_point);rows.set(r.source_id,row);
 }
 let n=0,m=0;
 assert.equal(data.length,rows.size);
 for(const d of data){
  assert.deepEqual(rows.get(d.id),{n:d.n,m:d.mapped});
  assert.equal(d.regions.reduce((v,r)=>v+r.count,0),d.mapped);
  n+=d.n;m+=d.mapped;
  assert.deepEqual(d.cumulative,[pct(n,all.records.length),pct(m,all.map_flags.length)]);
 }
 await picker.selectOption('12');
 assert.match(await q('[data-mapping]').textContent(),/90.5%/);
 assert.equal(await q('.source-split-layout .is-selected').getAttribute('data-source-id'),'12');
 const stacked=q('.lab-point').filter({hasText:/47 sources/}).first();
 await stacked.click();
 const id=await picker.inputValue();
 await stacked.click();
 assert.notEqual(id,await picker.inputValue());
 assert.match(await q('[data-regional]').textContent(),/No mapped/);
 await q('[data-registry]').click();
 const filter=q('.source-split-layout input');
 await filter.fill('abc');
 await filter.fill('definitely-absent-search-121');
 assert(await picker.isDisabled());
 await filter.press('Escape');
 assert(await picker.isEnabled());
 await filter.fill('Internet Archive');
 await q('.open-plots').click();
 assert.match(await q('[data-selected-name]').textContent(),/Internet Archive/i);
 await filter.fill('');
 assert.equal(await q('[data-example]').count(),10);
 for(const button of await q('[data-example]').all()){
  await button.click();
  const cards=q('.text-pairs article:visible');
  const shared=Number(await button.getAttribute('data-example'))<3;
  assert.equal(await cards.count(),shared?3:1);
  assert.equal(await q('.text-pairs article.is-current:visible').getAttribute('id'),await button.getAttribute('aria-controls'));
  for(const a of await cards.locator('a').all()){
   const res=await c.request.get(await a.getAttribute('href'));
   assert(res.ok());await res.dispose();
  }
 }
 for(const width of [1680,1280,390,320]){
  await p.setViewportSize({width,height:844});await p.waitForTimeout(100);
  for(let t=0;t<2;t++){
   assert(await q('.field-lab').isVisible());
   const fits=await q('.field-lab').evaluate(l=>l.clientWidth>250&&l.scrollWidth===l.clientWidth);
   assert(fits,'field width '+width);
   // Read both rectangles in the same frame, including during scroll anchoring.
   const [chevron,box]=await picker.evaluate(n=>[n.parentElement.querySelector('svg'),n].map(e=>e.getBoundingClientRect().toJSON()));
   assert(Math.abs(box.x+box.width-chevron.x-chevron.width-14)<1,'chevron inset at '+width);
   assert(Math.abs(box.y+box.height/2-chevron.y-chevron.height/2)<1,'vertical centring at '+width+' '+JSON.stringify({box,chevron}));
   assert.equal(await q('.lab-select svg').evaluate(e=>getComputedStyle(e).pointerEvents),'none');
   await q(width<=720?'.mobile-theme-button:visible':'.theme-mode-control:visible').first().click();
  }
 }
 console.log('Register, concentration, grouped scatter, regional series, text comparisons, both themes OK');
 // Simulate a full document return as well as the browser's Back operation.
 for(const [width,hash] of [[1680,''],[390,'#matches']]){
  await p.setViewportSize({width,height:864});
  // A hash-only navigation reuses the previous page with its excerpts still open.
  await p.goto('/about');
  await p.goto('/source'+hash);
  await p.evaluate(()=>document.fonts.ready);
  await q('[data-score=wording]').click();
  await q('[data-example="0"]').click();
  assert.deepEqual(await q('.shared-cases article:visible header span').allTextContents(),['Sydney','Guyra','City Hall']);
  assert.equal(await q('.shared-cases [data-rank]:visible').count(),6);
  await q('.shared-cases button').click();
  assert.equal(await q('.shared-cases .pair-links a span:visible').count(),6);
  await q('[data-example="1"]').click();
  const picked=q('[data-example][aria-pressed=true]');
  const choice=await picked.getAttribute('data-example');
  assert.notEqual(choice,'0');
  const target=q('.shared-cases article:visible a').last();
  await target.evaluate(a=>a.scrollIntoView({block:'center',behavior:'instant'}));
  const y=(await target.boundingBox()).y;
  await target.click();
  await p.waitForURL('**/records/**');
  await p.goBack();
  for(const reload of [false,true]){
   if(reload)await p.reload();
   await q('.text-pairs a:focus').waitFor();
   assert.equal(await picked.getAttribute('data-example'),choice);
   assert.equal(await q('.shared-cases button').getAttribute('aria-expanded'),'true');
   assert(await target.evaluate(n=>n===document.activeElement));
   assert.equal(await q('[data-score=wording]').getAttribute('aria-pressed'),'true');
   assert(Math.abs((await target.boundingBox()).y-y)<3,'reading position at '+width);
  }
 }
 await p.setViewportSize({width:1680,height:962});
 await p.goto('/about');
 assert.equal(await q('.edition-section[open]').count(),0);
 for(const trigger of await q('.desktop-about-shell .edition-section summary').all()){
  await trigger.click();
  assert.equal(await q('.desktop-about-shell .edition-section[open]').count(),1);
  assert(await trigger.locator('..').locator('.edition-chapter').first().isVisible());
  await trigger.click();
 }
 assert.deepEqual((await q('.edition-series b').allTextContents()).map(x=>+x.replaceAll(',','')),bands.map(b=>b.record_count));
 assert.equal(await q('.about-scope-period-bars em').count(),bands.length);
 const figures=JSON.parse(readFileSync(new URL('../dist/current/dictionary.json',import.meta.url),'utf8'));
 const indexed=figures.reduce((n,f)=>n+f.total,0);
 const undated=all.records.filter(r=>!r.year);
 for(const section of ['.mobile-about-copy','.desktop-about-shell']){
  const text=(await q(section).allTextContents()).join(' ');
  assert(text.includes(indexed.toLocaleString('en-AU')+' public records under '+figures.length+' labels'));
  assert(text.includes('ALL adds '+undated.filter(r=>r.has_strict_map_point).length+' undated'));
 }
 await q('#about-boundary-title').click();
 assert.equal(await q('.desktop-about-shell .archive-limits li').count(),6);
 await q('.theme-mode-control:visible').click();
 assert.equal(await q('.archive-limits:visible').count(),1);
 await q('#about-boundary-title').click();
 await q('#about-citation-title').click();
 assert.equal(await q('.edition-section .citation-sample button:visible').count(),4);
 await p.goto('/records/3831-medicine-man-in-native-tribes-of-the-northern-territory-of-australia');
 const link=q('.publication-record-list a').first();
 for(let i=0;i<2;i++){
  await p.evaluate(()=>document.fonts.ready);
  await link.evaluate(a=>a.scrollIntoView({block:'center',behavior:'instant'}));
  await p.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
  await link.hover();
  const hovered=q('.publication-record-list a:hover').first();
  await p.waitForFunction(()=>{
   const card=document.querySelector('.publication-record-list a:hover');
   return card&&getComputedStyle(card).backgroundColor!=='rgba(0, 0, 0, 0)';
  });
  const colours=await hovered.evaluate(a=>[a,...a.querySelectorAll('span,b,strong')].map(el=>getComputedStyle(el).color));
  assert.equal(new Set(colours).size,1,colours.join(' / '));
  await q('.theme-mode-control:visible').click();
 }
 await p.goto('/figures/yowie');
 assert.match(await q('[data-card-id=figure-distribution] .mobile-expand-trigger').textContent(),/18 sources/);
 assert.match(await q('.mobile-figures-intro').textContent(),/18 source entries/);
 await p.setViewportSize({width:1680,height:962});
 assert.match(await q('.figure-dictionary-kpi-grid').textContent(),/1,120 dated · 1 undated/);
 assert.deepEqual(errors,[]);
 console.log('Six-period profiles, selector inset, About and Figures coverage OK');
}finally{await browser.close()}
