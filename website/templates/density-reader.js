// Run as soon as the chart markup arrives. No imports or data requests.
(()=>{
const one=(s,scope=document)=>scope.querySelector(s);
const all=(s,scope=document)=>Array.from(scope.querySelectorAll(s));
const fmt=new Intl.NumberFormat('en-AU').format;
const phone=matchMedia('(max-width:720px)');
const panel=one('.density-chart-panel'), desktop=panel.parentElement;
const aux=one('.density-aux-grid',desktop), notes=one('.phone-aux');
const tabs=all('[data-tab]',panel), list=one('[role=tablist]',panel);
const plots=tabs.map(tab=>document.getElementById(tab.getAttribute('aria-controls')));

function place(){
 panel.classList.toggle('mobile-comparisons',phone.matches);
 if(phone.matches){
  notes.before(panel);
  notes.append(aux);
 }else if(panel.parentElement!==desktop)desktop.append(panel,aux);
}
function select(index,interacting=false){
 const active=plots[index], changed=active.hidden;
 tabs.forEach((tab,i)=>{
  tab.classList.toggle('is-active',i===index);
  tab.setAttribute('aria-selected',String(i===index));
  tab.tabIndex=i===index?0:-1;
  plots[i].hidden=i!==index;
 });
 if(!interacting||!changed)return;
 history.replaceState({...history.state,densityTab:index},'');
 active.dispatchEvent(new Event('densitychange',{bubbles:true}));
 if(!phone.matches&&active.getBoundingClientRect().bottom>desktop.getBoundingClientRect().bottom){
  panel.scrollIntoView({block:'start',behavior:matchMedia('(prefers-reduced-motion: reduce)').matches?'instant':'smooth'});
 }
}
list.addEventListener('click',e=>{
 const i=tabs.indexOf(e.target.closest('[data-tab]'));
 if(i>=0)select(i,true);
});
list.addEventListener('keydown',e=>{
 const i=tabs.indexOf(e.target),n=tabs.length;
 if(i<0||!['ArrowLeft','ArrowRight','Home','End'].includes(e.key))return;
 e.preventDefault();
 const next=e.key==='Home'?0:e.key==='End'?n-1:(i+(e.key==='ArrowLeft'?-1:1)+n)%n;
 select(next,true);
 tabs[next].focus();
});
function linkedChart(){
 const index=location.hash==='#clusters'?5:location.hash==='#figures'?2:-1;
 if(index<0)return false;
 select(index);
 panel.scrollIntoView({block:'start',behavior:'instant'});
 return true;
}
place();
phone.addEventListener('change',place);
window.addEventListener('hashchange',linkedChart);
const saved=history.state?.densityTab;
if(document.documentElement.classList.contains('resuming')&&plots[saved])select(saved);
else if(!linkedChart())select(phone.matches?5:0);

// Rust supplies the same counts to the two display modes. Only aggregated
// period counts reach the browser, including a separate undated column.
function crossAnalysis(panel){
 const view=one('[data-cross-view]',panel);
 if(!view)return;
 const period=one('[data-cross-band]',panel),unit=one('[data-cross-unit]',panel);
 const fields=all('[data-sample]',panel);
 const table=one('.cluster-sources',panel);
 table.style.setProperty('--source-count',fields.length);
 one('.cross-summary',panel).dataset.sources=String(fields.length);
 function update(){
  const original=view.value==='figure';
  one('.cross-original',panel).hidden=!original;
  one('.cross-model',panel).hidden=period.hidden=unit.hidden=original;
  if(original)return;
  const value=s=>Number(s.split(' ')[period.selectedIndex]);
  let analysed=0,publicCount=0;
  const totals=fields.map(field=>{
   const total=value(field.dataset.sample),base=value(field.dataset.base);
   analysed+=total;publicCount+=base;
   field.textContent=fmt(total)+' / '+fmt(base);
   return total;
  });
  for(const cell of all('td',table)){
   const n=value(cell.dataset.series),base=totals[cell.cellIndex-1];
   const pct=base?100*n/base:0;
   const share=pct>0&&pct<.1?'<0.1%':pct.toFixed(1)+'%';
   cell.textContent=!base?'—':unit.selectedIndex?share:fmt(n);
   cell.setAttribute('aria-label',base?fmt(n)+' of '+fmt(base)+' analysed, '+share:'No analysed texts');
   cell.style.setProperty('--intensity',Math.sqrt(pct/100)*100+'%');
   cell.classList.toggle('high-share',pct>=40);
   cell.classList.toggle('no-base',!base);
  }
  one('.cross-summary',panel).textContent='MiniLM · '+fmt(analysed)+' of '+fmt(publicCount)+' records analysed';
 }
 const controls=[view,period,unit];
 controls.forEach((control,i)=>{
  const index=history.state?.densityFilters?.[i];
  if(control.options[index])control.selectedIndex=index;
 });
 one('.cross-tools',panel).addEventListener('change',()=>{
  update();
  history.replaceState({...history.state,densityTab:5,densityFilters:controls.map(c=>c.selectedIndex)},'');
 });
 update();
}

crossAnalysis(plots[5]);
})();
