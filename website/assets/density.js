// Rust supplies the same counts to the two display modes. Only aggregated
// period counts reach the browser, including a separate undated column.
function crossAnalysis(panel,one,all,fmt){
 const view=one('[data-cross-view]',panel);
 if(!view)return;
 const period=one('[data-cross-band]',panel),unit=one('[data-cross-unit]',panel);
 const fields=all('[data-sample]',panel);
 const table=one('.cluster-sources',panel);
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
 one('.cross-tools',panel).addEventListener('change',update);
 update();
}

function linkMarks(pair,all){
 const marks=all('[data-key]',pair);
 let pinned=null;
 function highlight(key){
  for(const item of marks){
   item.classList.toggle('linked',item.dataset.key===key);
   item.classList.toggle('muted',!!key&&item.dataset.key!==key);
  }
 }
 const keyOf=target=>target?.closest?.('[data-key]')?.dataset.key;
 function pin(key){
  pinned=key===pinned?null:key;
  for(const button of all('button',pair))button.setAttribute('aria-pressed',String(keyOf(button)===pinned));
  highlight(pinned);
 }
 pair.addEventListener('click',e=>{const key=keyOf(e.target);if(key)pin(key)});
 pair.addEventListener('keydown',e=>{if(e.key==='Escape')pin(null)});
 for(const type of ['pointerover','focusin'])pair.addEventListener(type,e=>highlight(keyOf(e.target)||pinned));
 for(const type of ['pointerleave','focusout'])pair.addEventListener(type,()=>highlight(pinned));
}

function frequency(panel,one,all){
 const bubbles=all('.bubble',panel),rows=all('.disc-field button',panel);
 const marks=[...bubbles,...rows],note=one('.bubble-note',panel);
 let start=0,caption=note.textContent;
 function page(offset){
  const pages=Math.ceil(rows.length/8);
  start=8*((start/8+offset+pages)%pages);
  rows.forEach((row,i)=>row.hidden=i<start||i>=start+8);
  one('.bubble-pager span',panel).textContent=(start+1)+'–'+Math.min(start+8,rows.length)+' of '+rows.length;
 }
 function preview(item){
  for(const mark of marks)mark.classList.toggle('is-reading',!!item&&mark.dataset.figure===item.dataset.figure);
  const bubble=bubbles.find(b=>b.dataset.figure===item?.dataset.figure);
  note.textContent=bubble?.getAttribute('aria-label')||caption;
 }
 for(const mark of marks){
  mark.addEventListener('pointerenter',()=>preview(mark));
  mark.addEventListener('pointerleave',()=>preview(null));
  mark.addEventListener('focus',()=>preview(mark));
  mark.addEventListener('blur',()=>preview(null));
 }
 panel.addEventListener('click',e=>{
  const button=e.target.closest('button');
  if(button?.dataset.page){page(Number(button.dataset.page));return}
  if(!button?.dataset.area)return;
  const mapped=button.dataset.area==='mapped';
  for(const b of all('[data-area]',panel))b.setAttribute('aria-pressed',String(b===button));
  for(const bubble of bubbles){
   const fill=one('.fill',bubble);
   fill.setAttribute('r',mapped?fill.dataset.mapped:one('.outline',bubble).getAttribute('r'));
  }
  panel.classList.toggle('mapped-area',mapped);
  note.textContent=caption=mapped?'Fill shows mapped records. Outlines show public totals.':'Select a circle or name to open a figure.';
 });
}

export function start({one,all,fmt,chart,mobile}){
 frequency(one('#chart-2 .frequency'),one,all);
 crossAnalysis(one('#chart-5'),one,all,fmt);
 for(const pair of all('[data-link-chart]'))linkMarks(pair,all);
 // Move, rather than copy, all six charts below the phone overview.
 const desktop=one('.desktop-shell .density-chart-panel');
 const phone=one('.mobile-comparisons');
 const tabs=all('[data-tab]',desktop),aux=one('.density-aux-grid',desktop.parentElement);
 let first=true;
 const place=()=>{
  const panel=mobile.matches?phone:desktop;
  (mobile.matches?one('.phone-aux'):desktop.parentElement).append(aux);
  for(const tab of tabs){
   one('[role=tablist]',panel).append(tab);
   panel.append(document.getElementById(tab.getAttribute('aria-controls')));
  }
  chart(first&&mobile.matches?tabs.at(-1):one('[aria-selected=true]',panel)||tabs[0],false);
  first=false;
 };
 if(mobile.matches)place();
 mobile.addEventListener('change',place);
 const openFigures=()=>{
  if(location.hash==='#clusters'){
   chart(tabs.at(-1),false);
  }else if(location.hash==='#figures')chart(tabs[2],false);
  else return;
  tabs[0].closest('.density-chart-panel').scrollIntoView({block:'start',behavior:'instant'});
 };
 window.addEventListener('hashchange',openFigures);
 if(location.hash)document.fonts.ready.then(()=>requestAnimationFrame(openFigures));
}
