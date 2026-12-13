// Presentation and browser events only. Rust builds the views, rankings and SVG.
const root=document.documentElement, route=document.body.dataset.route;
const mobile=matchMedia('(max-width:720px)'), reduced=matchMedia('(prefers-reduced-motion: reduce)');
const one=(sel,scope=document)=>scope.querySelector(sel), all=(sel,scope=document)=>[...scope.querySelectorAll(sel)];
const format=new Intl.NumberFormat('en-AU');
const fmt=n=>format.format(n), tones=['mint','coral','sky','lime','lavender','yellow'];
const ease='cubic-bezier(.22,1,.36,1)';
const animate=(el,frames,duration,delay=0)=>!el||reduced.matches?null:el.animate(frames,{duration,delay,fill:'backwards',easing:ease});
function theme(value){
 root.dataset.theme=value;
 one('meta[name=theme-color]').content=value==='light'?'#fffefa':'#030504';
 try{sessionStorage.setItem('aus-archive-theme',value)}catch{}
 for(const b of all('.theme-mode-control,.mobile-theme-button')){
  b.dataset.mode=value;
  b.setAttribute('aria-pressed',String(value==='light'));
  b.setAttribute('aria-label','Switch to '+(value==='dark'?'light':'dark')+' mode');
  const t=one('b,span',b);
  if(t)t.textContent=b.matches('.theme-mode-control')?value.toUpperCase():value[0].toUpperCase()+value.slice(1);
 }
}
theme(root.dataset.theme);
// A theme change is one continuous page wipe. Keep only a single snapshot
// pair even on pages that animate the chart separately during navigation.
let wipe,fallback,requested=root.dataset.theme;
const resuming=root.classList.contains('resuming');
for(const aboutView of all('.about-edition,.mobile-about-copy')){
 const key=aboutView.matches('.about-edition')?'aboutView':'phoneChapters';
 const chapters=all('details',aboutView);
 const saved=history.state?.[key];
 if(saved){
  chapters.forEach((el,i)=>el.open=saved.open.includes(i));
  aboutView.scrollTop=saved.y;
  document.fonts.ready.then(()=>{aboutView.scrollTop=saved.y});
 }
 const remember=()=>{
  const open=chapters.flatMap((el,i)=>el.open?[i]:[]);
  history.replaceState({...history.state,[key]:{open,y:aboutView.scrollTop}},'');
 };
 // A reload can snapshot the history entry before pagehide.
 aboutView.addEventListener('toggle',remember,true);
 window.addEventListener('pagehide',remember);
}
window.addEventListener('pageshow',event=>{
 if(!event.persisted)return;
 let stored;
 try{stored=sessionStorage.getItem('aus-archive-theme')}catch{}
 if(['light','dark'].includes(stored)&&stored!==root.dataset.theme)theme(requested=stored);
});
function toggleTheme(){
 const next=requested=requested==='light'?'dark':'light';
 wipe?.skipTransition();fallback?.cancel();
 const update=()=>{
  if(next!==requested)return;
  const dashboard=one('.dashboard-view'),panel=one('.dashboard-console');
  const scroller=dashboard&&(root.dataset.theme==='light'?dashboard:panel);
  const offset=scroller?.scrollTop;
  const about=one('.about-edition');
  // The two editions put the period chart in different places. Retain
  // the reader’s offset from the first visible item in the open chapter.
  const item=about&&all('details[open] :is(summary,li,article,p,aside,dt)',about).find(el=>{
   const rect=el.getBoundingClientRect(),view=about.getBoundingClientRect();
   return rect.bottom>view.top&&rect.top<view.bottom;
  });
  const top=item?.getBoundingClientRect().top;
  theme(next);
  if(item)about.scrollTop+=item.getBoundingClientRect().top-top;
  if(dashboard)(next==='light'?dashboard:panel).scrollTop=offset;
 };
 if(reduced.matches||!document.startViewTransition){
  update();
  if(!reduced.matches)fallback=animate(document.body,[{opacity:.88},{opacity:1}],180);
  return;
 }
 root.dataset.wipe=next;
 const current=wipe=document.startViewTransition(update);
 // A superseded theme wipe rejects ready even when its update succeeds.
 current.ready.catch(error=>{if(error.name!=='AbortError')throw error});
 current.finished.finally(()=>{
  if(wipe!==current)return;
  wipe=null;
  delete root.dataset.wipe;
 });
}
reduced.addEventListener('change',()=>{if(reduced.matches)wipe?.skipTransition()});
const transitions=new WeakMap();
function expand(card,open){
 const panel=one('.mobile-expand-panel',card), button=one('.mobile-expand-trigger',card);
 const h=panel.getBoundingClientRect().height, opacity=Number(getComputedStyle(panel).opacity);
 transitions.get(panel)?.cancel();
 card.classList.toggle('is-open',open);
 button.setAttribute('aria-expanded',String(open));
 panel.setAttribute('aria-hidden',String(!open));
 panel.inert=!open;
 panel.style.height=open?'auto':'0px';
 panel.style.opacity=open?'1':'0';
 const end=panel.getBoundingClientRect().height;
 const motion=animate(panel,[{height:h+'px',opacity},{height:end+'px',opacity:+open}],open?620:500);
 if(motion)transitions.set(panel,motion);
 if(open)all('.mobile-card-stats>div,.mobile-card-note',panel).forEach((item,i)=>animate(item,[{opacity:0,transform:'translateY(6px)'},{opacity:1,transform:'none'}],520,48*i));
}
function chart(tab,scroll=true){
 const panel=tab.closest('.density-chart-panel');
 if(!panel)return;
 const already=tab.matches('[aria-selected=true]')&&!document.getElementById(tab.getAttribute('aria-controls')).hidden;
 for(const b of all('[data-tab]',panel)){
  const active=b===tab;
  b.classList.toggle('is-active',active);b.setAttribute('aria-selected',String(active));b.tabIndex=active?0:-1;
  document.getElementById(b.getAttribute('aria-controls')).hidden=!active;
 }
 const active=one('[role="tabpanel"]:not([hidden])',panel);
 if(!already&&(!resuming||scroll))revealChart(active);
 if(scroll&&!mobile.matches&&active.getBoundingClientRect().bottom>panel.closest('.density-view').getBoundingClientRect().bottom){
  panel.scrollIntoView({block:'start',behavior:reduced.matches?'instant':'smooth'});
 }
}
function revealChart(panel){
 if(!panel||reduced.matches)return;
 for(const line of all('.density-chart-path',panel)){
  const len=line.getTotalLength();
  if(!len)continue;
  line.getAnimations().forEach(a=>a.cancel());
  animate(line,[{strokeDasharray:String(len),strokeDashoffset:len},{strokeDasharray:String(len),strokeDashoffset:0}],560);
 }
 all('.bubble-pack,.source-ring,.region-plot,.cluster-sources',panel).forEach((el,i)=>{
  animate(el,[{opacity:.4,transform:'translateY(6px)'},{opacity:1,transform:'none'}],330,24*i);
 });
 all('rect.density-box',panel).forEach((el,i)=>{
  el.style.transformBox='fill-box';el.style.transformOrigin='left';
  animate(el,[{transform:'scaleX(.04)',opacity:.25},{transform:'scaleX(1)',opacity:1}],480,Math.min(i,14)*22);
 });
}
let panelRequest,overlay,trigger,searchRequest,debounce,mapDialog;
function closeDialog(returnFocus=true){
 panelRequest?.abort();panelRequest=null;searchRequest?.abort();clearTimeout(debounce);
 overlay?.remove();overlay=null;
 if(trigger){
  if(trigger.matches('.mobile-top-search'))trigger.setAttribute('aria-expanded','false');
  if(returnFocus)trigger.focus({preventScroll:true});
 }
 trigger=null;
}
// Relation examples have their own order. Keep the map's paging independent.
function relationReader(card,id,origin){
 const ids=origin.dataset.examples.split(','),index=ids.indexOf(id);
 if(index<0)return;
 card.classList.add('relation-reader');
 const article=one('article',card),head=element('header','reader-controls');
 const label=element('span','reader-position','Text '+(index+1)+' of '+ids.length);
 label.setAttribute('aria-live','polite');
 head.append(label);
 if(ids.length>1){
  for(const [dir,step,title] of [['prev',-1,'Previous'],['next',1,'Next']]){
   const b=one('.record-card-nav-'+dir,card);
   b.dataset.recordId=ids[(index+step+ids.length)%ids.length];
   b.setAttribute('aria-label',title+' text in this selection');
   b.textContent=step<0?'←':'→';
   head.append(b);
  }
 }else all('.record-card-nav',card).forEach(b=>b.remove());
 const close=one('[data-close]',card);
 close.textContent='Close';
 head.append(close);
 const copy=element('section','reader-copy');
 const year=one('.record-card-year',card).textContent;
 const cite=[year==='----'?'Undated':year,card.dataset.publication,card.dataset.state==='archive'?'':card.dataset.state].filter(Boolean);
 const source=one('footer a',card);
 source.textContent='Open source ↗';
 const excerpt=one('p',card);
 // Skip a leading OCR fragment when a full sentence follows nearby.
 const note=excerpt.textContent;
 const sentence=/^….{1,120}?[.!?] +(?=[A-Z])/.exec(note);
 if(sentence&&note.length-sentence[0].length>160)excerpt.textContent=note.slice(sentence[0].length);
 copy.append(element('div','reader-selection',origin.dataset.selection),one('h2',card),
  element('div','reader-citation',cite.join(' · ')),excerpt,source);
 article.replaceChildren(head,copy);
}
async function openDialog(path,opener){
 panelRequest?.abort();
 const job=panelRequest=new AbortController();
 try{
  const res=await fetch('/parts/'+path,{signal:job.signal});
  if(!res.ok)throw Error('Unavailable dialog');
  const html=await res.text();
  if(job.signal.aborted)return;
  const template=document.createElement('template');
  template.innerHTML=html.trim();
  const first=template.content.firstElementChild;
  if(!first?.matches('.record-overlay,.mobile-search-overlay'))return;
  if(!overlay)trigger=opener;
  if(path.startsWith('records/')){
   if(trigger?.dataset.examples)relationReader(first,path.slice(8),trigger);
   else mapDialog?.(first,path.slice(8));
  }
  overlay?.remove();
  overlay=first;
  const search=path==='search';
  const scope=first.matches('.figure-overlay')?'.density-view':'main';
  (opener.closest(scope)||trigger?.closest(scope)||document.body).append(overlay);
  if(search){
   trigger.setAttribute('aria-expanded','true');
   const input=one('input',overlay);
   input.focus({preventScroll:true});suggest(input);
   input.addEventListener('compositionend',()=>suggest(input));
   input.addEventListener('input',e=>{if(!e.isComposing)suggest(input)});
  }else{
   const back=opener.matches('.record-card-nav')?one(opener.matches('.record-card-nav-prev')?'.record-card-nav-prev':'.record-card-nav-next',overlay):null;
   (back||one('[data-close]',overlay))?.focus({preventScroll:true});
  }
  animate(one('article,.mobile-search-panel',overlay),[{opacity:0,transform:'translateY(12px) scale(.985)'},{opacity:1,transform:'none'}],320);
 }catch(error){
  if(job.signal.aborted)return;
  if(path!=='search')location.assign('/'+path);else location.assign('/figures');
 }finally{if(panelRequest===job)panelRequest=null}
}
function element(name,cls,text){
 const el=document.createElement(name);el.className=cls;if(text!=null)el.textContent=text;return el;
}
function suggest(input){
 clearTimeout(debounce);searchRequest?.abort();
 const q=input.value.trim();
 const job=searchRequest=new AbortController();
 one('[aria-label="Clear search"]',overlay).hidden=!q;
 one('.mobile-search-meta span',overlay).textContent=q?'BEST FUZZY MATCHES':'HIGH-FREQUENCY FIGURES';
 const list=one('.mobile-search-results',overlay);
 debounce=setTimeout(async()=>{
  try{
   const res=await fetch('/api/figures?q='+encodeURIComponent(q),{signal:job.signal});
   if(!res.ok)throw Error();
   const items=await res.json();
   if(job.signal.aborted)return;
   list.replaceChildren();
   items.slice(0,8).forEach((item,i)=>{
    const a=element('a','mobile-search-result'), copy=element('span','mobile-search-copy');
    a.href='/figures/'+item.slug;a.dataset.tone=tones[i%6];
    const span=item.earliestYear?item.earliestYear+'–'+item.latestYear:'undated span';
    copy.append(element('b','',item.name),element('small','',span+' / '+(item.aliases.slice(0,2).join(', ')||'public-text figure')));
    a.append(element('span','mobile-search-rank',String(i+1).padStart(2,'0')),copy,element('strong','',fmt(item.recordCount)));
    a.insertAdjacentHTML('beforeend','<svg aria-hidden="true" class="mobile-link-arrow" focusable="false" viewBox="0 0 24 24"><path d="M8 16 16 8"></path><path d="M9 8h7v7"></path></svg>');
    list.append(a);
    animate(a,[{opacity:0,transform:'translateY(6px)'},{opacity:1,transform:'none'}],240,i*23);
   });
   if(!items.length)list.append(element('p','mobile-search-empty','No close figure or alias match was found. Try a broader term.'));
  }catch{if(!job.signal.aborted)list.textContent='Search unavailable. Try again.'}
 },q?70:0);
}
document.addEventListener('click',e=>{
 const t=e.target;
 if(t===overlay||t.closest('[data-close],[aria-label="Close search"]'))return closeDialog();
 const clear=t.closest('[aria-label="Clear search"]');
 if(clear&&overlay){const input=one('input',overlay);input.value='';input.focus();return suggest(input)}
 const b=t.closest('button,[role="button"],[data-record-id]');
 if(!b)return;
 if(b.matches('.theme-mode-control,.mobile-theme-button'))toggleTheme();
 if(b.matches('.mobile-top-search'))openDialog('search',b);
 if(b.dataset.recordId)openDialog('records/'+b.dataset.recordId,b);
 if(b.dataset.figure)openDialog('figures/'+b.dataset.figure,b);
 if(b.matches('[data-tab]'))chart(b);
 if(b.matches('.mobile-annual-flip')){
  const flipped=b.closest('section').classList.toggle('is-flipped');
  b.setAttribute('aria-pressed',String(flipped));
  b.setAttribute('aria-label',flipped?'Show annual series chart':'Show how to read the annual series');
  one('.mobile-annual-face-front',b).setAttribute('aria-hidden',String(flipped));
  one('.mobile-annual-face-back',b).setAttribute('aria-hidden',String(!flipped));
 }
 if(b.matches('.mobile-expand-trigger')){
  const card=b.closest('.mobile-expand-card'),open=!card.classList.contains('is-open');
  for(const other of all('.mobile-expand-card.is-open',card.closest('.mobile-card-deck')||card.parentElement))if(other!==card)expand(other,false);
  expand(card,open);
 }
});
document.addEventListener('keydown',e=>{
 const t=e.target;
 if(e.key==='Escape'&&(overlay||panelRequest)){e.preventDefault();closeDialog();return}
 if(overlay){
  if(e.key==='Tab'){
   const items=all('a[href],button:not(:disabled),input',overlay).filter(b=>b.getClientRects().length);
   if((e.shiftKey&&t===items[0])||(!e.shiftKey&&t===items.at(-1))){
    e.preventDefault();items[e.shiftKey?items.length-1:0]?.focus();
   }
  }else if(!t.matches('input')&&['ArrowLeft','ArrowRight'].includes(e.key)){
   e.preventDefault();one('.record-card-nav-'+(e.key==='ArrowLeft'?'prev':'next'),overlay)?.click();
  }
  return;
 }
 if(t.matches('[role="button"]:not(button)')&&['Enter',' '].includes(e.key)){
  e.preventDefault();t.dispatchEvent(new MouseEvent('click',{bubbles:true}));
 }
 if(t.matches('[data-tab]')&&['ArrowLeft','ArrowRight','Home','End'].includes(e.key)){
  e.preventDefault();
  const tabs=all('[data-tab]',t.parentElement);
  const i=e.key==='Home'?0:e.key==='End'?tabs.length-1:(tabs.indexOf(t)+(e.key==='ArrowLeft'?-1:1)+tabs.length)%tabs.length;
  tabs[i].focus();chart(tabs[i]);
 }
});
mobile.addEventListener('change',()=>closeDialog(false));
reduced.addEventListener('change',()=>{if(reduced.matches)document.getAnimations().forEach(a=>a.cancel())});
if(route==='density'){
 // Place the server-rendered charts before loading the extra plot interactions.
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
 import('./density.js').then(m=>m.start({one,all,fmt}));
 for(const b of all('[data-tab]'))b.tabIndex=b.getAttribute('aria-selected')==='true'?0:-1;
 if(!resuming)revealChart(one(mobile.matches?'.mobile-annual-face-front':'[role="tabpanel"]:not([hidden])'));
}
if(route==='map')import('./map.js').then(m=>{mapDialog=m.start({one,all,fmt,animate,mobile,reduced})}).catch(error=>{
 console.error('Map timeline unavailable',error);
 for(const item of all('.map-cohort.is-future'))item.classList.remove('is-future');
 for(const control of all('.map-time'))control.hidden=true;
 one('.record-flag-layer')?.classList.replace('flags-growing','flags-grown');
 one('.record-flag-layer')?.classList.add('ready');
});

const accessDate=new Date();
for(const field of all('[data-access-date]'))field.textContent=accessDate.toLocaleDateString('en-AU',{year:'numeric',month:'long',day:'numeric'});
for(const field of all('[data-access-iso]'))field.textContent=accessDate.toLocaleDateString('sv-SE');
document.addEventListener('click',async event=>{
 const summary=event.target.closest('.mobile-record-summary');
 if(summary){
  const expanded=summary.classList.toggle('is-expanded');
  summary.setAttribute('aria-expanded',String(expanded));
  one('small',summary).firstChild.textContent=expanded?'Collapse summary':'Read record summary';
 }
 const copy=event.target.closest('.citation-sample button');
 if(!copy)return;
 const pre=one('pre',copy.closest('article'));
 try{await navigator.clipboard.writeText(pre.textContent);copy.textContent='COPIED'}
 catch{window.getSelection()?.selectAllChildren(pre);copy.textContent='SELECTED'}
 clearTimeout(copy.resetTimer);
 copy.resetTimer=setTimeout(()=>copy.textContent='COPY',2000);
});

if(route==='source'){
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
 import('./source.js').then(m=>m.start({one,all,animate,mobile,reduced}));
}
if(route==='figures')import('./dictionary.js').then(m=>m.start({one,all,animate}));
if(route==='dashboard')import('./dashboard.js').then(m=>m.start({one,all,animate,mobile,reduced,resuming}));

const topicDialog=one('.topic-dialog');
for(const b of all('.topic-open')){
 if(!topicDialog)b.hidden=true;
 else b.addEventListener('click',()=>topicDialog.showModal());
}
