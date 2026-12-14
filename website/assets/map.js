export function start({one,all,fmt,animate,mobile,reduced,openDialog}){
 const desktop=one('.desktop-shell .map-view'),small=one('.mobile-map-view');
 const plane=one('.map-flag-plane',desktop),phone=one('svg.australia-map',small);
 const points=one('.map-points',plane),layer=one('.record-flag-layer',points);
 const ring=one('.map-selected-ring',plane),label=one('.map-hover-label',plane),text=one('text',label);
 const series=JSON.parse(one('#map-series').textContent),end=series.length-1;
 const undated=series[end].mapped-series[end-1].mapped;
 const years=new Map(),sites=new Map();
 for(const halo of all('.map-site-halos circle',points))sites.set(halo.dataset.site,{halo,count:0});
 for(const group of layer.children){
  const repeated=new Map();
  for(const p of group.querySelectorAll('[data-site]')){
   const site=sites.get(p.dataset.site);
   repeated.set(site,(repeated.get(site)||0)+1);
  }
  years.set(+group.dataset.step,{group,repeated});
 }

 // Both layouts use the same projected circles. On a phone the states remain
 // the large touch targets and the points are a read-only overlay.
 function placePoints(){
  const narrow=mobile.matches;
  if(narrow)phone.insertBefore(points,one('.state-label-layer',phone));
  else plane.insertBefore(points,ring);
  if(narrow)points.setAttribute('aria-hidden','true');
  else points.removeAttribute('aria-hidden');
  for(const dot of layer.querySelectorAll('[data-record-id]'))dot.setAttribute('tabindex',narrow?'-1':'0');
  small.classList.add('has-records');
 }
 // A small overlay illustrates the newest locations only. Hit targets and
 // counts remain in the projected record layer, even while a drop is in flight.
 const cues=document.createElementNS(plane.namespaceURI,'g');
 cues.setAttribute('aria-hidden','true');
 cues.setAttribute('class','map-cues');
 points.append(cues);
 const active=new Set();
 function clearCues(){
  cues.replaceChildren();
  for(const group of active)group.classList.remove('arriving');
  active.clear();
 }
 function arrivals(group){
  if(reduced.matches||!group?.childElementCount)return;
  group.classList.add('arriving');
  active.add(group);
  const light=document.documentElement.dataset.theme==='light';
  const seen=new Set();
  const batch=document.createElementNS(plane.namespaceURI,'g');
  batch.setAttribute('class',light?'rain':'locate');
  for(const point of group.children){
   const x=+point.getAttribute('cx'),y=+point.getAttribute('cy');
   // Co-located and very dense sites get a single accent per year.
   const key=Math.floor(x/25)+':'+Math.floor(y/25);
   if(seen.has(key))continue;
   seen.add(key);
   const marker=document.createElementNS(plane.namespaceURI,'g');
   marker.setAttribute('transform','translate('+x+' '+y+')');
   marker.setAttribute('class','record-flag '+Array.from(point.classList).find(s=>s.startsWith('source-tone-')));
   const ring=document.createElementNS(plane.namespaceURI,'circle');
   ring.setAttribute('r','5');
   const mark=document.createElementNS(plane.namespaceURI,'path');
   mark.setAttribute('d',light?'M0 -11 Q-3.1 -3 -3.1 0 A3.1 3.1 0 0 0 3.1 0 Q3.1 -3 0 -11Z':'M-15 0h7M8 0h7M0 -15v7M0 8v7');
   marker.append(ring,mark);
   batch.append(marker);
   if(seen.size===8)break;
  }
  if(cues.childElementCount>=12)cues.firstElementChild.remove();
  cues.append(batch);
  batch.addEventListener('animationend',event=>{if(event.target===batch)batch.remove()});
 }
 layer.addEventListener('animationend',e=>{
  if(active.delete(e.target))e.target.classList.remove('arriving');
 });
 new MutationObserver(clearCues).observe(document.documentElement,{attributes:true,attributeFilter:['data-theme']});
 // Terrain symbols describe the existing state-clipped textures only.
 const keys=one('.map-terrain-key',desktop);
 const textures=all('.terrain-surface-layer',desktop);
 const kinds=all('[data-terrain]',keys);
 let pinned=null;
 function terrain(key){
  for(const layer of textures){
   layer.classList.toggle('is-reading',!!key&&layer.classList.contains('terrain-surface-layer-'+key.dataset.terrain));
  }
  for(const b of kinds){
   b.classList.toggle('is-reading',key===b);
   b.setAttribute('aria-pressed',String(pinned===b));
  }
 }
 for(const b of kinds){
  b.addEventListener('pointerenter',()=>terrain(b));
  b.addEventListener('pointerleave',()=>terrain(pinned));
  b.addEventListener('focus',()=>terrain(b));
  b.addEventListener('blur',()=>terrain(pinned));
  b.addEventListener('click',()=>{pinned=pinned===b?null:b;terrain(pinned)});
 }
 keys.addEventListener('keydown',e=>{
  if(e.key==='Escape'){pinned=null;terrain(null)}
 });
 const side=one('.readout-block'),read=one('strong',side),count=one('.readout-number',side);
 const shapes=all('.map-base-plane .state-shape'),buttons=all('.state-mini');
 const legend=all('[data-family]',desktop).map(el=>[el.dataset.family,one('small',el)]);
 const health=one('.map-health-note',desktop);
 const total=one('.atlas-total',health);
 const summary=one('.mobile-map-active',small);
 const share=one('b',summary),bars=all('.mobile-map-region-bars button',small);
 const caption=one('.mobile-map-analysis > p',small),description=one('#au-desc',phone);
 const regions=new Map(shapes.map(p=>[p.dataset.state,p]));
 const outline=document.createElementNS(plane.namespaceURI,'path');
 outline.setAttribute('class','state-hover-outline');outline.style.pointerEvents='none';
 let index=-1,current,state,hover,selected,transform,queued=0;
 const controls=all('.map-time').map(box=>({
  box,slider:one('input',box),play:one('button',box),mark:one('.map-time-scale b',box)
 }));
 const size=new ResizeObserver(()=>{transform=plane.getScreenCTM()});
 size.observe(plane);
 function snap(value,scale,shift){
  if(!scale)return value.toFixed(1);
  const dpr=window.devicePixelRatio||1;
  return ((Math.round((value*scale+shift)*dpr)/dpr-shift)/scale).toFixed(3);
 }
 function readRegion(){
  const frame=series[index],shape=regions.get(current);
  read.textContent=shape?.dataset.region||'Australia';
  const n=shape?(frame.regions[current]||0):frame.mapped;
  count.textContent=n;
  total.textContent=shape?'of '+fmt(frame.mapped)+' mapped nationally':'of '+fmt(frame.public)+' public records';
 }
 function hint(target){
  if(!target?.dataset.tip||target.parentElement.classList.contains('is-future')){
   label.style.visibility='hidden';return;
  }
  const n=sites.get(target.dataset.site)?.count||1;
  const x=+target.getAttribute('cx'),y=+target.getAttribute('cy');
  text.textContent=target.dataset.tip+(n>1?' · '+fmt(n)+' HERE':'');
  text.setAttribute('text-anchor',x<535?'start':'end');
  const tx=snap(x+(x<535?11:-11),transform?.a,transform?.e);
  const ty=snap(y+(y<72?20:-10),transform?.d,transform?.f);
  label.setAttribute('transform','translate('+tx+' '+ty+')');
  label.style.visibility='visible';
 }
 function highlight(){
  queued=0;
  const key=hover?.dataset.state;
  if(key!==current){
   current=key;
   const shape=regions.get(key);
   for(const b of buttons)b.classList.toggle('active',key===b.dataset.state);
   if(shape){outline.setAttribute('d',shape.getAttribute('d'));plane.prepend(outline)}
   else outline.remove();
   readRegion();
  }
  hint(hover);
 }
 function queue(target){
  hover=target;
  if(!queued)queued=requestAnimationFrame(highlight);
 }
 for(const type of ['pointerover','focusin'])desktop.addEventListener(type,e=>queue(e.target.closest('[data-state]')));
 for(const type of ['pointerleave','focusout'])desktop.addEventListener(type,()=>queue(null));
 let overlap=[];
 plane.addEventListener('click',e=>{
  const flag=e.target.closest('[data-record-id]');if(!flag)return;
  pause();
  // A populated location can have several SVG circles under one pixel.
  // Leave tab/keyboard selection and chronological previous/next intact.
  overlap=e.detail?document.elementsFromPoint(e.clientX,e.clientY)
   .filter(el=>el.matches('circle.record-flag-dot[data-record-id]')&&layer.contains(el)&&!el.closest('.is-future')):[];
  selected=flag;
  for(const k of ['cx','cy'])ring.setAttribute(k,flag.getAttribute(k));
  ring.style.visibility='visible';
 });
 function phoneSummary(){
  const frame=series[index],num=state?(frame.regions[state]||0):frame.mapped;
  const denom=state?frame.mapped:frame.public;
  one('span',summary).textContent=regions.get(state)?.dataset.region||'Australia';
  one('strong',summary).textContent=fmt(num);
  share.textContent=denom?(100*num/denom).toFixed(1)+'%':'–';
  share.nextElementSibling.textContent=state?'of mapped layer':'mapped of public';
 }
 small.addEventListener('click',e=>{
  const el=e.target.closest('[data-state]');if(!el)return;
  state=state===el.dataset.state?null:el.dataset.state;
  for(const control of all('[data-state]',small)){
   const active=state===control.dataset.state;
   control.setAttribute('aria-pressed',String(active));
   control.classList.toggle(control.matches('path')?'selected':'is-active',active);
  }
  for(const g of all('.mobile-state-marker',small))g.classList.toggle('is-selected',g.textContent===state);
  phoneSummary();
  animate(summary,[{opacity:.5,transform:'translateY(3px)'},{opacity:1,transform:'none'}],260);
 });
 const track=one('.mobile-map-signal-track'),wrap=track.parentElement;
 track.addEventListener('scroll',()=>{
  const i=Number(track.scrollLeft>track.clientWidth/2);
  if(+wrap.dataset.activeSignal===i)return;
  wrap.dataset.activeSignal=i;
  one('header div span',wrap).textContent=i?'TIME DENSITY':'REGION VOLUME';
  one('header div b',wrap).textContent=i?one('[data-leading-period]',wrap).dataset.leadingPeriod:'8 regions';
  one('.mobile-map-swipe-cue small',wrap).textContent=(i+1)+'/2';
  animate(one('header',wrap),[{opacity:.46,transform:'translateX('+(i?20:-20)+'px)'},{opacity:1,transform:'none'}],360);
 },{passive:true});
 track.addEventListener('keydown',e=>{if(['ArrowLeft','ArrowRight'].includes(e.key)){
  e.preventDefault();track.scrollTo({left:e.key==='ArrowLeft'?0:track.clientWidth,behavior:reduced.matches?'instant':'smooth'});
 }});

 // Change only year groups crossed by the handle, even when scrubbing backwards.
 // The ring encodes multiplicity at an exact coordinate, never another location.
 function reveal(to){
  const dir=to>index?1:-1,changed=new Set();
  for(let i=index;i!==to;i+=dir){
   const entry=years.get(dir>0?i+1:i);
   if(!entry)continue;
   entry.group.classList.toggle('is-future',dir<0);
   if(dir>0&&raf&&i+1===to)arrivals(entry.group);
   for(const [site,n] of entry.repeated){
    site.count+=dir*n;changed.add(site);
   }
  }
  for(const {halo,count:n} of changed){
   halo.setAttribute('r',n<2?0:(4.7+1.3*Math.log2(n)).toFixed(1));
  }
  if(selected?.parentElement.classList.contains('is-future')){
   ring.style.visibility='hidden';selected=null;
  }
  if(hover?.parentElement.classList.contains('is-future'))queue(null);
  else if(hover?.dataset.tip)hint(hover);
 }
 function render(to,force=false){
  if(to===index&&!force)return;
  reveal(to);index=to;
  const frame=series[to],complete=to===end;
  const stamp=complete?'All years, including '+undated+' undated':'Through '+frame.year;
  for(const {slider,mark} of controls){
   slider.value=String(to);
   slider.setAttribute('aria-valuetext',stamp+', '+fmt(frame.mapped)+' mapped record'+(frame.mapped===1?'':'s'));
   mark.textContent=frame.year??'ALL';
  }
  layer.classList.toggle('flags-grown',complete);
  if(!mobile.matches){
   readRegion();
   for(const item of [...shapes,...buttons]){
    const n=frame.regions[item.dataset.state]||0;
    item.setAttribute('aria-label',item.dataset.region+', '+fmt(n)+' mapped records');
    if(item.matches('button'))one('b',item).textContent=n;
   }
   for(const [family,field] of legend)field.textContent=frame.sources[family]||0;
   one('b',health).textContent=frame.mapped;
   one('small',health).textContent=frame.mapped+' mapped / '+frame.public+' public records';
   one('em',health).textContent=complete?'all years · '+undated+' undated':'through '+frame.year+' · dated only';
  }else{
   phoneSummary();
   description.textContent=stamp+', '+fmt(frame.mapped)+' mapped records. Multiple records can share a location.';
   const max=Math.max(1,...Object.values(frame.regions));
   for(const el of bars){
    const n=frame.regions[el.dataset.state]||0;
    one('i',el).style.setProperty('--map-volume',n/max);
    el.classList.toggle('is-empty',!n);
    el.setAttribute('aria-label',el.dataset.region+', '+fmt(n)+' mapped records');
   }
   for(const path of all('.state-shape',phone))path.setAttribute('aria-label',path.dataset.region+', '+fmt(frame.regions[path.dataset.state]||0)+' mapped records');
   caption.textContent=(complete?'All years include '+undated+' undated records.':'Map and regions through '+frame.year+'.')+' Period charts show all years.';
  }
 }
 let raf=0;
 function handle(pos){
  for(const {box} of controls)box.style.setProperty('--elapsed',100*pos/end+'%');
 }
 function action(name){
  for(const {play} of controls){
   play.dataset.action=name.toLowerCase();
   play.setAttribute('aria-label',name+' timeline');
   play.title=name+' timeline';
  }
 }
 function pause(){
  cancelAnimationFrame(raf);raf=0;
  handle(index);action(index===end?'Replay':'Play');
 }
 function seek(i){cancelAnimationFrame(raf);raf=0;clearCues();render(i);pause()}
 function play(){
  if(index===end)seek(0);
  const from=index,start=performance.now()+(from===0?340:0);
  action('Pause');
  let first=from===0;
  function tick(now){
   if(first&&now>=start){first=false;arrivals(years.get(0)?.group)}
   const pos=Math.min(end,from+Math.max(0,now-start)*end/10000);
   handle(pos);
   // ALL is a separate endpoint. Never assign undated records to the last year.
   render(Math.floor(pos));
   if(pos<end)raf=requestAnimationFrame(tick);
   else pause();
  }
  raf=requestAnimationFrame(tick);
 }
 for(const {box,slider,play:button} of controls){
  button.addEventListener('click',()=>raf?pause():play());
  slider.addEventListener('pointerdown',pause);
  slider.addEventListener('input',()=>seek(slider.valueAsNumber));
  slider.addEventListener('keydown',e=>{
   if(e.key===' '||e.key==='Enter'){e.preventDefault();if(!e.repeat)button.click()}
   else if(['ArrowLeft','ArrowRight','ArrowUp','ArrowDown','PageUp','PageDown','Home','End'].includes(e.key))pause();
  });
  box.hidden=false;
 }
 for(const {group} of years.values())group.classList.add('is-future');
 placePoints();
 seek(reduced.matches?end:0);
 layer.classList.add('ready');
 if(!reduced.matches)play();
 mobile.addEventListener('change',()=>{clearCues();placePoints();render(index,true)});
 reduced.addEventListener('change',()=>{if(reduced.matches){clearCues();if(raf)seek(end)}});
 layer.addEventListener('focusin',()=>{if(raf)pause()});
 document.addEventListener('visibilitychange',()=>{if(document.hidden&&raf)pause()});
 window.addEventListener('pageshow',e=>{if(e.persisted){render(index,true);pause()}});

 // Limit adjacent cards to the visible subset without touching any other route.
 return function filterDialog(card,id){
  if(overlap.length>1&&overlap.some(el=>el.dataset.recordId===id)){
   const select=document.createElement('select');
   select.className='point-switch';
   select.setAttribute('aria-label','Choose an overlapping map record');
   for(const el of overlap){
    const key=el.dataset.recordId;
    select.add(new Option('#'+key+' · '+el.getAttribute('aria-label').replace(/^Open mapped record /,''),key,false,key===id));
   }
   const label=document.createElement('label');
   label.className='map-overlap';
   label.append(overlap.length+' overlapping records',select);
   one('.record-card-table',card).after(label);
   select.addEventListener('change',()=>openDialog('records/'+select.value,select));
  }
  if(index===end)return;
  const point=one('[data-record-id="'+id+'"]',layer);
  if(!point)return;
  const code=point.dataset.state;
  const visible=all('.map-cohort:not(.is-future) [data-state="'+code+'"]',layer);
  const k=visible.indexOf(point),n=visible.length;
  if(k<0)return;
  one('.record-card-table-top span:nth-child(2)',card).textContent=regions.get(code).dataset.region+' / '+(k+1)+' / '+n;
  for(const [dir,delta] of [['prev',-1],['next',1]]){
   const el=one('.record-card-nav-'+dir,card);
   el.disabled=n<2;
   el.dataset.recordId=visible[(k+delta+n)%n].dataset.recordId;
  }
 };
}
