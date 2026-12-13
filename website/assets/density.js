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

export function start({one,all}){
 frequency(one('#chart-2 .frequency'),one,all);
 for(const pair of all('[data-link-chart]'))linkMarks(pair,all);
}
