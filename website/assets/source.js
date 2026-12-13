// Rust renders the complete table and one inspector per organisation.
export function start({one,all,animate,mobile,reduced}){
 const root=one('.source-display'),bar=one('[role="separator"]',root),store='source-terminal-left-width';
 const inputs=all('.source-filter-line input',root),buttons=all('.source-registry-row',root);
 const plots=linkPlots({one,all,root,select,mobile,reduced,applyFilter:filter});
 function filter(value){
  const q=value.trim().toLowerCase();
  for(const input of inputs)if(input.value!==value)input.value=value;
  for(const pane of all('.source-registry-pane',root)){
   let count=0;
   for(const item of all('[data-source-id]',pane)){
    item.hidden=!item.dataset.search.includes(q);
    if(!item.hidden)count++;
   }
   one('.source-filter-line em',pane).textContent=count+' shown';
   one('.source-registry-scroll',pane).scrollTop=0;
  }
  plots.filter();
 }
 inputs.forEach(input=>input.addEventListener('input',()=>filter(input.value)));
 document.addEventListener('keydown',e=>{
  if(e.key==='Escape'&&inputs.includes(e.target)){e.preventDefault();filter('')}
  if(e.key==='/'&&!e.metaKey&&!e.ctrlKey&&!e.altKey&&!e.target.matches('input,textarea,select,[contenteditable]')){
   const input=inputs.find(el=>el.getClientRects().length);
   if(input){e.preventDefault();input.focus()}
  }
 });
 function select(id){
  const content=document.getElementById('source-'+id);
  if(!content)return;
  plots.select(id);
  for(const row of buttons){
   row.classList.toggle('is-selected',row.dataset.sourceId===id);
   row.setAttribute('aria-pressed',String(row.dataset.sourceId===id));
  }
  for(const prev of all('.source-inspector',root)){
   const view=content.content.firstElementChild.cloneNode(true);
   prev.replaceWith(view);
   if(view.getClientRects().length)animate(view,[{opacity:.7,transform:'translateY(3px)'},{opacity:1,transform:'none'}],235);
  }
 }
 const source=new URLSearchParams(location.search).get('source');
 if(source&&/^\d+$/.test(source))select(source);
 root.addEventListener('click',e=>{
  const row=e.target.closest('[data-source-id]');
  if(row)select(row.dataset.sourceId);
  const tab=e.target.closest('[role=tab]');
  if(tab){
   for(const t of all('[role=tab]',root)){t.classList.toggle('active',t===tab);t.setAttribute('aria-selected',String(t===tab))}
   one('.source-split-layout',root).dataset.mobilePane=tab.textContent==='ROLLUP'?'rollup':'registry';
  }
 });
 let ratio=28,x=0,frame,drag;
 function apply(n,persist){
  const width=root.clientWidth;
  ratio=Math.max(28,Math.min(58,width?100-42000/width:58,n));
  root.style.setProperty('--source-left-width',ratio+'%');
  bar.setAttribute('aria-valuenow',String(Math.round(ratio)));
  if(persist)try{localStorage.setItem(store,String(Math.round(ratio)))}catch{}
 }
 try{const n=Number(localStorage.getItem(store));apply(Number.isFinite(n)?n:38)}catch{}
 bar.addEventListener('keydown',e=>{
  const step=e.shiftKey?8:2;
  const move={Home:28,End:58,ArrowLeft:ratio-step,ArrowRight:ratio+step,Enter:38};
  if(Object.hasOwn(move,e.key)){e.preventDefault();apply(move[e.key],true)}
 });
 bar.addEventListener('dblclick',()=>apply(38,true));
 const resizing=active=>{
  root.classList.toggle('is-dragging',active);
  document.documentElement.classList.toggle('source-pane-resizing',active);
 };
 bar.addEventListener('pointerdown',e=>{
  if(!e.isPrimary||e.button!==0)return;
  e.preventDefault();drag=e.pointerId;bar.setPointerCapture(drag);resizing(true);
 });
 function update(){
  frame=null;
  const rect=root.getBoundingClientRect();
  const gutter=document.documentElement.dataset.theme==='light'?bar.getBoundingClientRect().left+bar.offsetWidth/2-one('.source-rollup-pane',bar.parentElement).getBoundingClientRect().right:0;
  apply((x-rect.left-gutter)/rect.width*100);
 }
 bar.addEventListener('pointermove',e=>{
  if(drag!==e.pointerId)return;
  x=e.clientX;
  frame??=requestAnimationFrame(update);
 });
 bar.addEventListener('lostpointercapture',e=>{
  if(drag!==e.pointerId)return;
  if(frame!=null){cancelAnimationFrame(frame);update()}
  drag=null;resizing(false);apply(ratio,true);
 });
 new ResizeObserver(()=>apply(ratio)).observe(root);
}


// Rust supplies rank, share, and profile geometry. Hover previews a source,
// activation pins it in the register. A coincident mark cycles its members.
function linkPlots({one,all,root,select,mobile,reduced,applyFilter}){
 const lab=one('.field-lab'),desktop=one('.desktop-shell .source-view'),phone=one('.mobile-source-view');
 const mount=()=>{
  const cases=one('.text-pairs',lab);
  (mobile.matches?one('.phone-lab',phone):desktop).append(lab);
  if(cases){
   if(mobile.matches)lab.prepend(cases);
   else lab.append(cases);
  }
 };
 mount();mobile.addEventListener('change',mount);
 const find=one('.phone-find',phone);
 const entries=all('.phone-entry',phone);
 find.addEventListener('input',()=>{
  const term=find.value.trim().toLowerCase();
  for(const row of entries)row.hidden=!one('summary span',row).textContent.toLowerCase().includes(term);
  one('.phone-empty',phone).hidden=entries.some(row=>!row.hidden);
 });
 phone.addEventListener('click',e=>{
  const button=e.target.closest('[data-inspect]');
  if(!button)return;
  applyFilter('');select(button.dataset.inspect);
  one('.lab-layout',lab).scrollIntoView({block:'start',behavior:reduced.matches?'instant':'smooth'});
  picker.focus({preventScroll:true});
 });
 const modes=all('[data-plot]',lab);
 const views=all('[data-plot-view]',lab);
 for(const mode of modes)mode.addEventListener('click',()=>{
  for(const b of modes)b.setAttribute('aria-pressed',String(b===mode));
  for(const v of views)v.classList.toggle('is-shown',v.dataset.plotView===mode.dataset.plot);
 });
 const data=JSON.parse(one('.lab-values',lab).textContent);
 const picker=one('select',lab),options=Array.from(picker.options);
 const choices=all('.source-split-layout .source-registry-row',root);
 const curve=one('.lab-curve',lab),scatter=one('.lab-scatter',lab);
 const regionRows=all('[data-state-index]',lab);
 const groups=all('.lab-point',scatter);
 const marks=new Map();
 for(const mark of groups){
  mark.ranks=mark.dataset.pick.split(' ').map(Number);
  for(const k of mark.ranks)marks.set(k,mark);
 }
 let pinned=0,shown=-1,visible=data.map((_,k)=>k);
 const write=(q,v)=>one(q,lab).textContent=v;
 const place=(node,x,y)=>{node.setAttribute('cx',x);node.setAttribute('cy',y)};
 const metric=(key,value,context)=>{
  const box=one('[data-'+key+']',lab);
  one('strong',box).textContent=value;
  one('[data-plot="'+key+'"] b',lab).textContent=value==='No mapped records'?'—':value;
  one('span',box).textContent=context;
 };
 const pair=one('.semantic-pick',lab),pager=one('.reading-pager',lab);
 const samples=new Map(all('template[data-semantic-source]',lab).map(t=>[t.dataset.semanticSource,Array.from(t.content.children)]));
 const positions=new Map();
 let highlight=true;
 function reading(step=0){
  if(!pair)return;
  const id=String(data[shown].id),rows=samples.get(id)||[],size=rows.length;
  const i=size?((positions.get(id)||0)+step+size)%size:0;
  positions.set(id,i);
  for(const b of all('button',pager))b.hidden=size<2;
  one('span',pager).textContent=size?'Pair '+(i+1)+' of '+size:'No matches';
  pair.replaceChildren(...(size?Array.from(rows[i].cloneNode(true).children):['No cross-source match met the threshold for this source.']));
  one('.match-terms',pair)?.setAttribute('aria-pressed',String(highlight));
 }
 pager?.addEventListener('click',e=>{
  const turn=e.target.closest('[data-turn]');
  if(turn)reading(+turn.dataset.turn);
 });
 pair?.addEventListener('click',e=>{
  const toggle=e.target.closest('.match-terms');
  if(toggle)toggle.setAttribute('aria-pressed',String(highlight=!highlight));
 });
 lab.addEventListener('keydown',e=>{
  const step=e.key==='ArrowRight'?1:e.key==='ArrowLeft'?-1:0;
  if(!step||e.altKey||e.ctrlKey||e.metaKey)return;
  if(e.target.closest('.reading-pager')){
   e.preventDefault();reading(step);
  }else if(e.target.matches('[data-example]')){
   e.preventDefault();
   const choices=all('[data-example]',matches);
   const next=choices[(choices.indexOf(e.target)+step+choices.length)%choices.length];
   next.click();next.focus();
  }
 });
 function display(k){
  if(k===shown||!data[k])return;
  shown=k;
  const d=data[k],marker=marks.get(k);
  lab.style.setProperty('--entry',d.ink);
  reading();
  write('[data-selected-name]',d.name);
  write('[data-selected-info]',d.family+'  /  '+d.n.toLocaleString('en-AU')+' records  /  '+d.undated+' undated');
  const guide=one('.lab-guide',curve);
  for(const a of ['x1','x2'])guide.setAttribute(a,d.rankX);
  place(one('.lab-cursor.lab-a',curve),d.rankX,d.y1);
  place(one('.lab-cursor.lab-b',curve),d.rankX,d.y2);
  metric('cumulative',d.cumulative[0],'Top '+(k+1)+' · '+d.cumulative[1]+' of mapped');
  place(one('.lab-target',scatter),...d.point);
  one('.lab-target',scatter).setAttribute('r',7+1.65*Math.log2(marker.ranks.length));
  metric('mapping',d.rate,d.mapped.toLocaleString('en-AU')+' / '+d.n.toLocaleString('en-AU')+' mapped');
  write('[data-coincidence]',marker.ranks.length>1?marker.ranks.length+' sources at this point. Select again to cycle through matching sources.':d.type+' · '+(d.n<5?'Small sample.':'Rank '+(k+1)+' of '+data.length+' by volume.'));
  let peak=-1,detail,area;
  for(const row of regionRows){
   const v=d.regions[row.dataset.stateIndex];
   one('.lab-link',row).setAttribute('x2',d.mapped?v.x:one('.lab-link',row).getAttribute('x1'));
   one('.lab-state',row).setAttribute('cx',v.x);
   one('.lab-state',row).style.visibility=d.mapped?'visible':'hidden';
   one('.lab-state-share',row).textContent=d.mapped?v.share:'–';
   one('title',row).textContent=row.dataset.label+' / '+v.count+' mapped · '+row.dataset.overall+' of archive map';
   if(Math.abs(v.delta)>peak){
    peak=Math.abs(v.delta);
    area=row.dataset.label;detail=(v.delta>0?'+':'')+v.delta.toFixed(1)+' pp';
   }
  }
  metric('regional',d.mapped?detail:'No mapped records',d.mapped?area+' vs archive':'Archive only');
  write('[data-exclusion]',d.mapped?'Largest share difference in percentage points. '+(d.n-d.mapped).toLocaleString('en-AU')+' unmapped records excluded.':'Only the archive distribution is shown. No regional shares can be estimated.');
 }
 function pin(id){
  const k=data.findIndex(d=>String(d.id)===String(id));
  if(k<0)return;
  pinned=k;picker.value=String(id);display(k);
 }
 function choose(k){
  if(!visible.includes(k))return;
  select(String(data[k].id));
  const row=choices[k],list=row.parentElement;
  if(!mobile.matches)list.scrollTop+=row.getBoundingClientRect().top-list.getBoundingClientRect().top-list.clientHeight/2+row.offsetHeight/2;
 }
 function filter(){
  const allowed=new Set(choices.filter(row=>!row.hidden).map(row=>row.dataset.sourceId));
  visible=[];
  options.forEach((option,k)=>{
   option.hidden=option.disabled=!allowed.has(option.value);
   if(!option.hidden)visible.push(k);
  });
  for(const el of all('[data-pick]',lab)){
   const keys=el.ranks||[Number(el.dataset.pick)];
   el.classList.toggle('is-muted',!keys.some(k=>allowed.has(String(data[k].id))));
  }
  for(const el of all('select,[data-delta]',lab))el.disabled=!visible.length;
  lab.classList.toggle('empty-filter',!visible.length);
  if(visible.length&&!visible.includes(pinned))select(String(data[visible[0]].id));
 }
 function step(n){
  const i=visible.indexOf(pinned);
  if(visible.length)choose(visible[(i+n+visible.length)%visible.length]);
 }
 picker.addEventListener('change',()=>choose(picker.selectedIndex));
 for(const btn of all('[data-delta]',lab))btn.addEventListener('click',()=>step(+btn.dataset.delta));
 for(const plot of [curve,scatter]){
  function pick(e,commit){
   const el=e.target.closest('[data-pick]');
   if(!el||el.classList.contains('is-muted'))return;
   const keys=(el.ranks||[Number(el.dataset.pick)]).filter(k=>visible.includes(k));
   const i=keys.indexOf(pinned);
   const k=keys[i<0?0:commit?(i+1)%keys.length:i];
   if(commit)choose(k);else display(k);
  }
  plot.addEventListener('pointerover',e=>{if(e.pointerType!=='touch')pick(e,false)});
  plot.addEventListener('pointerleave',()=>display(pinned));
  plot.addEventListener('click',e=>pick(e,true));
 }
 const jump=node=>node.scrollIntoView({block:'start',behavior:reduced.matches?'instant':'smooth'});
 one('.open-plots',root).addEventListener('click',e=>{jump(lab);if(!e.detail)picker.focus({preventScroll:true})});
 one('[data-registry]',lab).addEventListener('click',()=>{
  jump(root);(visible.length?choices[pinned]:one('.source-split-layout input',root)).focus({preventScroll:true});
 });
 const matches=one('.text-pairs',lab);
 function rankBy(key){
  const menu=one('.pair-menu',matches);
  const score=b=>Number(b.dataset[key])||0;
  for(const button of all('[data-score]',matches))button.setAttribute('aria-pressed',String(button.dataset.score===key));
  const items=all('[data-example]',menu).sort((a,b)=>score(b)-score(a)||a.dataset.example-b.dataset.example);
  for(const item of items){
   one('b',item).textContent=item.dataset[key];
   item.style.setProperty('--score',score(item)*100+'%');
  }
  menu.replaceChildren(...items);
 }
 if(matches){
  const examples=all('[data-example]',matches);
  for(const button of examples){
   const article=document.getElementById(button.getAttribute('aria-controls'));
   for(const method of ['context','wording']){
    const value=document.createElement('output');
    value.setAttribute('aria-label',method==='context'?'MiniLM':'TF-IDF');
    value.textContent=button.dataset[method];
    value.style.setProperty('--value',100*(Number(value.textContent)||0)+'%');
    button.append(value);
   }
   for(const field of all('[data-rank]',article)){
    const key=field.dataset.rank,value=Number(button.dataset[key]);
    const rank=1+examples.filter(b=>Number(b.dataset[key])>value).length;
    field.textContent=Number.isFinite(value)?'Rank '+rank+' of '+examples.length:'Unavailable';
   }
  }
  const group=one('.shared-cases',matches);
  const toggle=group?.querySelector('button');
  toggle?.addEventListener('click',()=>{
   const show=toggle.getAttribute('aria-expanded')!=='true';
   toggle.setAttribute('aria-expanded',String(show));
   toggle.textContent=show?'Hide excerpts':'Show excerpts';
  });
  showCase(examples.find(b=>b.getAttribute('aria-pressed')==='true'));
  rankBy('context');
 }
 function showCase(choice){
  const selected=document.getElementById(choice.getAttribute('aria-controls'));
  const group=one('.shared-cases',matches);
  if(group)group.hidden=!group.contains(selected);
  for(const b of all('[data-example]',matches))b.setAttribute('aria-pressed',String(b===choice));
  for(const card of all('article',matches)){
   card.hidden=card!==selected&&!group?.contains(card);
   card.classList.toggle('is-current',card===selected);
  }
 }
 matches?.addEventListener('click',e=>{
  const mode=e.target.closest('[data-score]');
  if(mode)return rankBy(mode.dataset.score);
  const choice=e.target.closest('[data-example]');
  if(!choice)return;
  showCase(choice);
 });
 pin(data[0].id);
 // The register scrolls inside the page. Remember the chosen case and its
 // viewport offset on this history entry alone, including on a cold Back.
 const scope=()=>mobile.matches?phone:desktop;
 function readingLink(){
  const section=location.hash==='#distribution'?one('.lab-layout',lab):location.hash==='#matches'?matches:location.hash==='#text-similarity'?one('.semantic-source',lab):null;
  section?.scrollIntoView({block:'start',behavior:'instant'});
 }
 window.addEventListener('hashchange',readingLink);
 lab.addEventListener('click',e=>{
  const link=e.target.closest('a[href]');
  if(!link||e.defaultPrevented||e.ctrlKey||e.metaKey||e.shiftKey||e.altKey)return;
  const article=link.closest('article');
  const state={
   source:data[pinned].id,filter:one('.source-filter-line input',root)?.value||'',
   page:positions.get(String(data[pinned].id))||0,highlight,
   mode:one('[data-plot][aria-pressed=true]',lab)?.dataset.plot,
   rank:one('[data-score][aria-pressed=true]',lab)?.dataset.score,
   example:one('[data-example][aria-pressed=true]',lab)?.dataset.example,
   excerpts:one('.shared-cases button',lab)?.getAttribute('aria-expanded'),
   anchor:article?.id||'',href:link.getAttribute('href'),
   y:link.getBoundingClientRect().top,width:innerWidth
  };
  history.replaceState({...history.state,sourceReading:state},'');
 });
 function restore(saved){
  if(!saved)return;
  highlight=saved.highlight;
  positions.set(String(saved.source),saved.page);
  applyFilter(saved.filter);
  select(saved.source);reading();
  modes.find(m=>m.dataset.plot===saved.mode)?.click();
  if(matches){
   rankBy(saved.rank||'context');
   const toggle=one('.shared-cases button',matches);
   if(toggle&&saved.excerpts&&toggle.getAttribute('aria-expanded')!==saved.excerpts)toggle.click();
   all('[data-example]',matches).find(b=>b.dataset.example===saved.example)?.click();
  }
  document.fonts.ready.then(()=>requestAnimationFrame(()=>{
   const section=document.getElementById(saved.anchor)||pair||scope();
   const link=all('a',section).find(a=>a.getAttribute('href')===saved.href);
   const target=link||section;
   target.scrollIntoView({block:'center',behavior:'instant'});
   if(saved.width===innerWidth){
    let parent=target.parentElement;
    while(parent&&!(parent.scrollHeight>parent.clientHeight&&/auto|scroll/.test(getComputedStyle(parent).overflowY)))parent=parent.parentElement;
    const container=parent||document.scrollingElement;
    container.scrollBy({top:target.getBoundingClientRect().top-saved.y,behavior:'instant'});
   }
   link?.focus({preventScroll:true});
  }));
 }
 window.addEventListener('pageshow',e=>{if(e.persisted)restore(history.state?.sourceReading)});
 const saved=history.state?.sourceReading;
 if(saved)queueMicrotask(()=>restore(saved));
 else if(location.hash)document.fonts.ready.then(()=>requestAnimationFrame(readingLink));
 return {select:pin,filter};
}
