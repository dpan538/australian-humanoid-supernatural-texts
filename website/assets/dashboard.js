// Rust renders complete chart states. This module swaps one panel at a time,
// synchronises focus/keyboard navigation and animates the rendered geometry.
export function start({one,all,animate,mobile,reduced,resuming,fragment}){
 const root=one('.dashboard-view'),key='aus-archive-dashboard-';
 let left=one('[data-dashboard-panel="left"]',root),right=one('[data-dashboard-panel="right"]',root);
 let layout='balanced',mode='sources',band='all',job=0,timer,relation='0',locked,tip,marked;
 const read=(name,options,defaultValue)=>{
  try{const value=localStorage.getItem(key+name);return options.includes(value)?value:defaultValue}catch{return defaultValue}
 };
 const paper=()=>document.documentElement.dataset.theme==='light'&&!mobile.matches;
 const save=(name,value)=>{try{localStorage.setItem(key+name,value)}catch{}};
 const resize=new ResizeObserver(entries=>{
  for(const entry of entries)entry.target.style.setProperty('--dashboard-panel-width',Math.round(entry.contentRect.width)+'px');
 });
 function size(){
  left.style.flexBasis=layout==='balanced'?'54%':layout==='left-expanded'?'100%':'0%';
  right.style.flexBasis=layout==='balanced'?'46%':layout==='right-expanded'?'100%':'0%';
  left.classList.toggle('is-contracted',layout==='right-expanded');
  right.classList.toggle('is-contracted',layout==='left-expanded');
  root.dataset.dashboardLayout=layout;
  resize.disconnect();resize.observe(left);resize.observe(right);
 }
 function motion(el){
  if(reduced.matches||mobile.matches||!el.offsetWidth)return;
  const panel=one('.dashboard-field-view',el)||el;
  animate(panel,[{opacity:.72,transform:'translateY(10px)'},{opacity:1,transform:'translateY(0)'}],460);
  all('.dashboard-draw-path',panel).forEach((p,i)=>{
   const length=p.getTotalLength();
   if(length){
    animate(p,[{strokeDasharray:String(length),strokeDashoffset:length},{strokeDasharray:String(length),strokeDashoffset:0}],640,Math.min(14,i)*12);
   }
  });
  all('.relation-node,[data-animate]',panel).forEach((p,i)=>{
   if(p.matches('.source-profile-cell,.precision-dot')||p.closest('details:not([open])'))return;
   const bar=p.matches('.source-ribbon-segment,.record-timeline-bar');
   animate(p,[{opacity:.15,transform:bar?'scaleY(.08)':'translateY(5px)'},{opacity:1,transform:bar?'scaleY(1)':'translateY(0)'}],bar?510:320,Math.min(i,12)*12);
  });
 }
 function highlight(id='0',force=false){
  const choice=one('.route-tools option[value="'+id+'"]',left);
  if(!choice)return;
  if(force||relation!==id){
   const nodes=new Set(choice.dataset.nodes.split(' ')),halos=one('.relation-active-path',left);
   halos.replaceChildren();
   for(const p of all('[data-from]',left)){
    const x=nodes.has(p.dataset.from),y=nodes.has(p.dataset.to);
    p.classList.toggle('is-active',x&&y);p.classList.toggle('is-related',x!==y);
    if(x&&y){
     const halo=document.createElementNS('http://www.w3.org/2000/svg','path');
     halo.setAttribute('class','relation-edge-halo');halo.setAttribute('d',p.getAttribute('d'));
     halos.append(halo);
    }
   }
   for(const node of all('[data-node]',left))node.classList.toggle('is-active',nodes.has(node.dataset.node));
   one('.route-tools select',left).value=id;
   const summary=one('.route-summary',left),name=choice.textContent.split(' · ')[0];
   one('span',summary).textContent=name;
   const n=Number(choice.dataset.count);
   one('strong',summary).textContent=n.toLocaleString('en-AU')+(n===1?' record':' records');
   let open=one('.pair-example',summary);
   if(!open){
    open=document.createElement('button');open.type='button';
    open.className='pair-example';open.textContent='Read one text ↗';summary.append(open);
   }
   const ids=choice.dataset.examples;
   open.hidden=!ids;
   Object.assign(open.dataset,{recordId:ids.split(',')[0],examples:ids,selection:name});
   relation=id;
  }
 }
 // A selection belongs to the pair, independent of how it is plotted.
 const explorer=one('.pair-explorer',left),compact=one('.mobile-pairs');
 const selected={all:'0',source:'0',region:'0',origin:'0'};
 // Only the label anchors change at breakpoints. All marks and links keep
 // their identities, including while resizing with a pair selected.
 const maps={
  phone:[390,632,[[170,38,-1],[211,107,-1],[171,176,-1],[219,245,1],[175,314,1],[219,383,1],[170,452,-1],[210,521,-1],[170,590,-1]]],
  column:[724,474,[[175,52,-1],[267,134,-1],[181,214,-1],[532,54,1],[456,144,1],[545,229,1],[189,357,-1],[364,406,0],[542,367,1]]],
  wide:[980,460,[[188,87,-1],[395,66,1],[239,206,-1],[710,70,1],[798,196,1],[647,233,1],[283,352,-1],[482,402,0],[695,365,1]]]
 };
 function placeMap(svg,layout){
  const [width,height,anchors]=maps[layout];
  svg.setAttribute('viewBox','0 0 '+width+' '+height);
  const points=[],labels=[];
  const dots=all('.pair-mark',svg);
  for(const dot of dots){
   const name=one('text',dot);
   if(!name)continue;
   const [x,y,side]=anchors[dot.dataset.slot];
   const r=one('.pair-disc',dot).r.baseVal.value;
   const dx=side*(r+10),dy=side?-4:32;
   name.setAttribute('text-anchor',side<0?'end':side?'start':'middle');
   name.setAttribute('x',dx);name.setAttribute('y',dy);
   one('tspan',name).setAttribute('x',dx);
   const box=name.getBBox();
   labels.push({x:x+box.x-6,y:y+box.y-6,w:box.width+12,h:box.height+12});
   points[dot.dataset.pair]={x,y,r};
  }
  for(const dot of dots){
   const i=dot.dataset.pair;
   if(!points[i]){
    const [cx,cy,side]=anchors[dot.dataset.slot],r=one('.pair-disc',dot).r.baseVal.value;
    // A fixed spiral makes the map stable through tab changes and resizes.
    for(let step=0;step<3000;step++){
     const a=step*2.399963+i*1.618,dist=27+5*Math.sqrt(step);
     const x=cx+dist*Math.cos(a)-side*19,y=cy+dist*Math.sin(a)-(side?0:20),m=r+7;
     if(x<m||x>width-m||y<m||y>height-m)continue;
     if(labels.some(l=>x+m>l.x&&x-m<l.x+l.w&&y+m>l.y&&y-m<l.y+l.h))continue;
     if(points.some(p=>Math.hypot(x-p.x,y-p.y)<p.r+m+3))continue;
     points[i]={x,y,r};break;
    }
   }
   const {x,y}=points[i];
   dot.setAttribute('transform','translate('+x+' '+y+')');
  }
  for(const line of all('[data-ends]',svg)){
   const [a,b]=line.dataset.ends.split(' ').map(i=>points[i]);
   for(const key of ['x','y']){
    line.setAttribute(key+'1',a[key]);line.setAttribute(key+'2',b[key]);
   }
  }
  svg.classList.add('laid-out');
 }
 const charts=new ResizeObserver(entries=>{
  for(const {target,contentRect} of entries){
   if(!contentRect.width)continue;
   const size=contentRect.width<548?'phone':contentRect.width<720?'column':'wide';
   if(target.dataset.size!==size){
    target.dataset.size=size;
    placeMap(target,size);
   }
  }
 });
 for(const map of all('.pair-map',explorer))charts.observe(map);

 let dimension='all',lens='clusters';
 function inspect(id){
  selected[dimension]=id;
  const layer=one('.pair-layer:not([hidden])',explorer);
  if(!layer)return;
  const caption=one('.deviations>small',layer);
  if(caption.classList.contains('has-point')){
   caption.textContent=caption.dataset.note;
   caption.classList.remove('has-point');
  }
  one('select',layer).value=id;
  for(const details of all('[data-stats]',layer))details.hidden=details.dataset.stats!==id;
  for(const dot of all('[data-pair]',layer))dot.setAttribute('aria-pressed',String(dot.dataset.pair===id));
  for(const mark of all('[data-delta-pair]',layer)){
   mark.setAttribute('aria-pressed',String(mark.dataset.deltaPair===id));
  }
  for(const line of all('[data-ends]',layer))line.classList.toggle('chosen',line.dataset.ends.split(' ').includes(id));
 }
 function drawPairs(){

  compact.dataset.view=left.dataset.view=lens;
  const paths=lens==='paths';
  one('.path-view',left).hidden=!paths;
  one('.pair-layers',explorer).hidden=paths;
  const axis=one('.pair-dimension',explorer);
  axis.hidden=paths;
  axis.value=dimension;
  for(const button of all('[data-lens]',explorer))button.setAttribute('aria-pressed',String(button.dataset.lens===lens));
  for(const layer of all('[data-scope-pair]',explorer))layer.hidden=layer.dataset.scopePair!==dimension;
  inspect(selected[dimension]);
 }
 const mount=one('.phone-fields'),details=one('.phone-console'),stage=root.parentNode;
 function placePairs(){
  // Both widths share the very same marks, controls and selection.
  if(mobile.matches){
   if(layout==='left-expanded')compact.open=true;
   if(root.parentNode!==mount){mount.append(root);root.append(details,compact)}
   if(right.parentNode!==details)details.append(right);
   if(left.parentNode!==compact)compact.append(left);
   if(explorer.parentNode!==compact)one('summary',compact).after(explorer);
  }else{
   if(root.parentNode!==stage){
    stage.append(root);root.append(left,right);mount.append(details,compact);
   }
   one('.path-view',left).before(explorer);
  }
  drawPairs();
 }
 mobile.addEventListener('change',placePairs);
 explorer.addEventListener('change',e=>{
  const t=e.target;
  if(t.matches('.pair-dimension')){dimension=t.value;drawPairs()}
  if(t.matches('.pair-reading select'))inspect(t.value);
 });
 // Each dot is selectable, but the chart occupies a single tab stop.
 explorer.addEventListener('focusin',e=>{
  const cell=e.target.closest('[data-delta-pair]');
  if(!cell)return;
  const active=one('[data-delta-pair][tabindex="0"]',cell.closest('.delta-chart'));
  if(active)active.tabIndex=-1;
  cell.tabIndex=0;
 });
 explorer.addEventListener('keydown',e=>{
  const cell=e.target.closest('[data-delta-pair]');
  if(cell&&['ArrowLeft','ArrowRight','ArrowUp','ArrowDown','Home','End'].includes(e.key)){
   e.preventDefault();
   const dots=all('[data-delta-pair]',cell.closest('.delta-chart'));
   const step=['ArrowRight','ArrowDown'].includes(e.key)?1:-1;
   const i=e.key==='Home'?0:e.key==='End'?dots.length-1:(dots.indexOf(cell)+step+dots.length)%dots.length;
   dots[i].focus();
   return;
  }
  const dot=e.target.closest('[data-pair]');
  if(dot&&(e.key===' '||e.key==='Enter')){e.preventDefault();inspect(dot.dataset.pair)}
 });
 // Keep the six-column reference visible when the time cutter filters a panel.
 function readPeriod(panel,id){
  const table=panel===phone?one(':scope > .diversity',phone):one('.diversity',panel);
  const current=panel.dataset.scope||(table&&one('[data-compare][aria-pressed=true]',table)?.dataset.compare);
  const active=id||current;
  for(const cell of all('[data-cluster-band]',panel)){
   cell.classList.toggle('is-current',cell.dataset.clusterBand===current);
  }
  if(!table)return;
  for(const el of all('[data-period-key]',panel)){
   el.classList.toggle('is-reading',el.dataset.periodKey===active);
  }
  const note=one('p',table);
  const brief=active&&one('[data-compare="'+active+'"]',table)?.dataset.brief;
  const next=brief||note.dataset.default;
  if(note.textContent!==next)note.textContent=next;
 }
 const phone=one('.mobile-dashboard-view');
 for(const scope of [root,phone]){
  for(const event of ['focusin','pointerover','focusout','pointerout']){
   scope.addEventListener(event,e=>{
    if(scope===phone&&root.contains(e.target))return;
    const panel=scope===phone?phone:right;
    const from=e.target.closest?.('[data-period-key],[data-band]');
    if(!from||!panel.contains(from))return;
    const el=event.endsWith('out')?e.relatedTarget?.closest?.('[data-period-key],[data-band]'):from;
    if(event.endsWith('out')&&el===from)return;
    readPeriod(panel,el?.dataset.periodKey||el?.dataset.band);
   });
  }
 }
 phone.addEventListener('click',e=>{
  if(root.contains(e.target))return;
  const id=e.target.closest('[data-period-key]')?.dataset.periodKey;
  if(!id)return;
  for(const b of all(':scope > .diversity [data-compare]',phone))b.setAttribute('aria-pressed',String(b.dataset.compare===id));
  readPeriod(phone,id);
 });
 // The heatmap is one tab stop. Skip empty cells when moving by column or row.
 root.addEventListener('keydown',e=>{
  const cell=e.target.closest('.mix tbody td[style]');
  if(!cell||e.altKey||e.ctrlKey||e.metaKey)return;
  const delta={ArrowUp:[-1,0],ArrowDown:[1,0],ArrowLeft:[0,-1],ArrowRight:[0,1]}[e.key];
  if(!delta)return;
  e.preventDefault();
  const rows=cell.closest('tbody').rows;
  const [dy,dx]=delta;
  for(let i=cell.parentElement.sectionRowIndex+dy,j=cell.cellIndex+dx;rows[i]?.cells[j];i+=dy,j+=dx){
   const next=rows[i].cells[j];
   if(!next.hasAttribute('tabindex'))continue;
   cell.tabIndex=-1;next.tabIndex=0;next.focus();break;
  }
 });
 root.addEventListener('change',e=>{
  if(e.target.matches('.route-tools select')){locked=e.target.value;highlight(locked)}
 });
 const fromNode=e=>e.target.closest?.('[data-node]');
 function lock(node){
  locked=locked===node.dataset.relation?null:node.dataset.relation;
  highlight(locked||'0');
 }
 let frame,latest,tipSize;
 function clearHint(){
  if(frame){cancelAnimationFrame(frame);frame=0}
  latest=null;
  if(!marked)return;
  tip?.remove();tip=null;marked=null;tipSize=null;
  for(const el of all('.source-donut-segment.is-active',right))el.classList.remove('is-active');
  for(const el of all('.source-donut-primary text[data-original]',right))el.textContent=el.dataset.original;
 }
 const hintSelector='.mix td[style],[data-delta-pair],.pair-mark,.state-coverage-mark,.source-ribbon-segment,.source-donut-segment,.source-donut-legend span,.source-rank-row,.source-rank-row i,.source-profile-cell';
 function hint(e){
  const el=e.target.closest?.(hintSelector);
  if(!el?.isConnected){clearHint();return}
  if(marked!==el){
   clearHint();marked=el;
   // The legend already shows each count and share. Link it to the ring
   // without covering neighbouring rows with a copy of the same figures.
   if(!el.closest('.source-donut-legend')){
    tip=document.createElement('span');tip.className='dashboard-tooltip';
    // The same label is already exposed on the mark to assistive technology.
    tip.setAttribute('aria-hidden','true');
    tip.setAttribute('popover','manual');
    tip.textContent=el.getAttribute('aria-label');
    const host=tip.showPopover?el.closest('.dashboard-chart-module,.pair-plot,.deviations,.mix'):document.body;
    host.append(tip);
    tip.showPopover?.();
    tipSize=tip.getBoundingClientRect();
   }
   if(el.closest('.source-donut-module')){
    const family=el.dataset.slice||el.dataset.sourceFamily;
    const targets=all('.source-donut-segment',right).filter(x=>x.dataset.slice===family);
    for(const item of targets)item.classList.add('is-active');
    const primary=targets.find(item=>item.closest('.source-donut-primary'));
    if(primary)all('.source-donut-primary text',right).forEach((text,i)=>{
     text.dataset.original??=text.textContent;
     text.textContent=i?primary.dataset.value:primary.dataset.center;
    });
   }
  }
  if(!tip)return;
  const {width,height}=tipSize;
  const box=e.clientX==null?el.getBoundingClientRect():null;
  const gap=box?8:16,edge=12;
  const x=box?box.left+box.width/2:e.clientX;
  const above=(box?box.top:e.clientY)-height-gap;
  const below=(box?box.bottom:e.clientY)+gap;
  const clamp=(n,max)=>Math.round(Math.max(edge,Math.min(n,max-edge)));
  const left=clamp(x-width/2,innerWidth-width);
  const top=clamp(above>=edge?above:below,innerHeight-height);
  tip.style.transform='translate('+left+'px,'+top+'px)';
 }
 for(const type of ['pointerover','focusin']){
  explorer.addEventListener(type,e=>{
   const item=e.target.closest('[data-pair],[data-delta-pair]');
   if(!item)return;
   const id=item.dataset.pair??item.dataset.deltaPair;
   for(const peer of all('[data-pair="'+id+'"],[data-delta-pair="'+id+'"]',item.closest('.pair-layer')))peer.classList.add('linked');
  });
 }
 for(const type of ['pointerout','focusout']){
  explorer.addEventListener(type,()=>{
   for(const el of all('.linked',explorer))el.classList.remove('linked');
  });
 }
 compact.addEventListener('focusin',hint);
 compact.addEventListener('focusout',clearHint);
 root.addEventListener('pointermove',e=>{
  latest=e;
  if(!frame)frame=requestAnimationFrame(()=>{
   frame=0;hint(latest);latest=null;
  });
 },{passive:true});
 root.addEventListener('focusin',e=>{clearHint();hint(e)});
 root.addEventListener('scroll',()=>{
  if(!marked)return;
  // Tab can scroll the target into view just after focusin.
  if(marked===document.activeElement){
   const box=marked.getBoundingClientRect(),view=root.getBoundingClientRect();
   if(box.bottom>view.top&&box.top<view.bottom)return hint({target:marked});
  }
  clearHint();
 },true);
 window.addEventListener('resize',clearHint);
 root.addEventListener('focusout',clearHint);root.addEventListener('pointerleave',clearHint);
 let previousScroll=0;
 let requestedMode=mode,requestedBand=band;
 function change(next,tab,scope,focus,restore=false){
  clearTimeout(timer);
  requestedMode=tab;requestedBand=scope;
  const ticket=++job;
  const apply=()=>renderSelection(ticket,next,tab,scope,focus,restore);
  if(restore)apply();else timer=setTimeout(apply,110);
 }
 async function renderSelection(ticket,next,tab,scope,focus,restore){
  const get=async path=>{
   const template=document.createElement('template');template.innerHTML=await fragment('dashboard/'+path);
   return template.content.firstElementChild;
  };
  try{
   const switchLeft=(next==='left-expanded')!==(layout==='left-expanded');
   const switchRight=(next==='right-expanded')!==(layout==='right-expanded')||mode!==tab||scope!==band;
   const [a,b]=await Promise.all([
    switchLeft?get('network/'+(next==='left-expanded'?'wide':'base')):left,
    switchRight?get(tab+'/'+scope+'/'+(next==='right-expanded'?'wide':'base')):right
   ]);
   if(ticket!==job)return;
   root.removeAttribute('data-status');
   const changed=layout!==next;
   if(switchLeft&&paper()&&next==='left-expanded')previousScroll=root.scrollTop;
   clearHint();
   if(switchLeft){
    one('.pair-explorer',a).remove();
    left.replaceWith(a);left=a;
   }
   if(switchRight){
    const offset=focus?.startsWith('[data-compare')?(paper()?root:right).scrollTop:0;
    right.replaceWith(b);right=b;readPeriod(right);
    const cells=all('.mix tbody td[style]',right);
    cells.forEach((cell,i)=>cell.tabIndex=i===0?0:-1);
    if(paper()||offset)(paper()?root:right).scrollTop=offset;
   }
   layout=next;mode=tab;band=scope;size();
   save('layout',layout);save('mode',mode);save('band',scope);
   if(switchLeft){
    if(!one('.route-tools option[value="'+relation+'"]',left)){relation='0';locked=null}
    highlight(relation,true);placePairs();
   }
   if(switchLeft&&paper())root.scrollTop=next==='left-expanded'?0:previousScroll;
   if(next!=='left-expanded'&&switchLeft&&location.hash==='#relations')history.replaceState(history.state,'',location.pathname+location.search);
   if(focus)one(focus,root)?.focus({preventScroll:true});
   if(!restore){if(changed)motion(left);if(changed||switchRight)motion(right)}
  }catch(e){
   if(ticket===job){requestedMode=mode;requestedBand=band;root.setAttribute('data-status','unavailable')}
  }
 }
 explorer.addEventListener('click',e=>{
  clearHint();
  const near=e.target.closest('[data-near]');
  if(near){
   inspect(near.dataset.near);
   one('.pair-layer:not([hidden]) select',explorer).focus({preventScroll:true});
   return;
  }
  const dot=e.target.closest('[data-pair],[data-delta-pair]');
  if(dot){
   inspect(dot.dataset.pair??dot.dataset.deltaPair);
   if(dot.hasAttribute('data-delta-pair')){
    const caption=one('.deviations>small',dot.closest('.pair-layer'));
    caption.dataset.note=caption.textContent;
    caption.classList.add('has-point');
    caption.textContent=dot.getAttribute('aria-label');
   }
   return;
  }
  const view=e.target.closest('[data-lens]');
  if(view){lens=view.dataset.lens;drawPairs();return}
 });
 root.addEventListener('click',e=>{
  const node=fromNode(e);
  if(node)return lock(node);
  const period=e.target.closest('.diversity [data-period-key]')?.dataset.periodKey;
  if(period)return change(layout,requestedMode,period===requestedBand?'all':period,'[data-compare="'+period+'"]');
  const b=e.target.closest('button');if(!b)return;
  const t=b.dataset;
  if(b.matches('.network-links')){
   const allLinks=left.classList.toggle('show-links');
   b.setAttribute('aria-pressed',String(allLinks));
   b.textContent=allLinks?'Selected links':'Show all links';
   return;
  }
  if(b.matches('.network-jump')){
   if(mobile.matches){compact.open=true;compact.scrollIntoView();return}
   if(layout!=='left-expanded')change('left-expanded',mode,band,'.dashboard-expand-left');
   return;
  }
  if(b.matches('.topic-jump')){
   const topics=one('.topics',right);
   topics.focus({preventScroll:true});
   topics.scrollIntoView({block:'start'});
   return;
  }
  if(t.recordId)return;
  if(t.mode){
   const zone=b.closest('.output-switch')?'.output-switch':'.console-tabs';
   return change(layout,t.mode,requestedBand,zone+' [data-mode="'+t.mode+'"]');
  }
  if(t.band)return change(layout,requestedMode,t.band===requestedBand?'all':t.band,'[data-band="'+t.band+'"]');
  if(b.matches('.dashboard-expand-control')){
   const side=b.classList.contains('dashboard-expand-left')?'left':'right';
   const value=side+'-expanded';
   const focus=side==='left'&&layout===value&&paper()?'.network-jump':'.dashboard-expand-'+side;
   change(layout===value?'balanced':value,mode,band,focus);
  }
 });
 window.addEventListener('keydown',e=>{
  if(one('.record-overlay,.mobile-search-overlay')||e.defaultPrevented)return;
  if(e.key==='Escape')clearHint();
  if(e.key==='Escape'&&layout!=='balanced')return void change('balanced',mode,band,layout==='left-expanded'?(paper()?'.network-jump':'.dashboard-expand-left'):'.dashboard-expand-right');
  const node=fromNode(e);if(node&&(e.key==='Enter'||e.key===' ')){e.preventDefault();lock(node)}
 });
 reduced.addEventListener('change',()=>{
  if(!reduced.matches)return;
  root.getAnimations({subtree:true}).forEach(a=>a.cancel());
  for(const p of all('.dashboard-draw-path',root))p.style.removeProperty('stroke-dasharray');
 });
 size();placePairs();
 const saved=[read('layout',['right-expanded'],layout),read('mode',['sources','records','locations'],mode),read('band',all('[data-band]',right).map(t=>t.dataset.band),band)];
 function relationLink(){
  if(location.hash!=='#relations')return;
  lens='clusters';drawPairs();
  if(mobile.matches){compact.open=true;compact.scrollIntoView({block:'start',behavior:'instant'})}
  else if(layout!=='left-expanded')change('left-expanded',mode,band);
  else{root.scrollTop=0;left.scrollTop=0}
 }
 window.addEventListener('hashchange',relationLink);
 if(location.hash==='#relations'&&!mobile.matches)saved[0]='left-expanded';
 if(location.hash==='#relations'&&mobile.matches)requestAnimationFrame(relationLink);
 document.dispatchEvent(new Event('dashboard-ready'));
 if(right.dataset.pendingMode||right.dataset.pendingBand){
  saved[1]=right.dataset.pendingMode||mode;
  saved[2]=right.dataset.pendingBand||band;
  delete right.dataset.pendingMode;delete right.dataset.pendingBand;
 }
 if(saved[0]!==layout||saved[1]!==mode||saved[2]!==band)change(...saved,null,resuming);
 else if(!resuming){motion(left);motion(right)}
}
