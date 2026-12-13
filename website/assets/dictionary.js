// Search is ranked and rendered by the same Rust model as the directory.
export function start({one,all,animate}){
 const zone=one('.figure-dictionary-search-zone'),input=one('input',zone);
 const field=one('.figure-dictionary-term-field'),results=one('.figure-dictionary-results');
 const initial=location.pathname.split('/')[2]||one('a.is-active',field)?.pathname.split('/')[2]||'';
 const directory=one('.mobile-figure-directory'),intro=one('.mobile-figure-directory-intro');
 const original=intro&&one('p',intro).textContent;
 const popup=document.createElement('div'),clear=document.createElement('button');
 popup.className='figure-dictionary-suggestions';popup.id=input.getAttribute('aria-controls');
 popup.setAttribute('role','listbox');popup.setAttribute('aria-label','Highest probability fuzzy matches');
 popup.innerHTML='<header><span>HIGHEST PROBABILITY</span><b>FUZZY MATCH</b></header><ol></ol>';
 clear.type='button';clear.setAttribute('aria-label','Clear figure search');clear.textContent='CLEAR';
 let active=initial,job,timer,page=0;
 const focus=on=>{
  zone.classList.toggle('is-focused',on);
  const show=on&&!!one('li',popup);
  if(show){if(!popup.isConnected)zone.append(popup)}else popup.remove();
  input.setAttribute('aria-expanded',String(show));
 };
 zone.addEventListener('focusin',()=>focus(true));
 zone.addEventListener('focusout',e=>{if(!zone.contains(e.relatedTarget))focus(false)});
 popup.addEventListener('mousedown',e=>e.preventDefault());
 clear.addEventListener('click',()=>{input.value='';input.focus();update()});
 input.addEventListener('keydown',e=>{
  if(e.key==='Escape'){e.preventDefault();input.blur()}
  if(e.key==='ArrowDown'&&popup.isConnected){e.preventDefault();one('a',popup)?.focus()}
  if(e.key==='Enter'&&popup.isConnected)one('a',popup)?.click();
 });
 const pad=i=>String(i).padStart(2,'0');
 function showPage(data,q,scroll){
  const list=one('.mobile-figure-directory-list',directory);
  page=data.page;
  list.innerHTML=data.rows;
  one('strong',intro).textContent=data.total;
  one('.mobile-top-route').textContent='FIGURES · '+data.total;
  one('p',intro).textContent=q?data.total+' figure matches for “'+q+'”. Open a result or refine the archive search.':original;
  one('b',intro).textContent=pad(page+1)+' / '+pad(data.pages);
  const nav=one('.mobile-figure-pagination',directory);
  one(':scope>span',nav).innerHTML='PAGE <b>'+(page+1)+'</b> OF '+data.pages;
  const [prev,next]=all('button',nav);
  prev.disabled=!page;next.disabled=page+1>=data.pages;
  if(scroll)intro.scrollIntoView({block:'start'});
  all('article',list).forEach((el,i)=>animate(el,[{opacity:0,transform:'translateY(8px)'},{opacity:1,transform:'none'}],250,i*22));
 }
 async function search(pageIndex=0,scroll=false){
  job?.abort();job=new AbortController();
  const {signal}=job,q=input.value.trim();
  const params=new URLSearchParams({page:pageIndex,q,figure:initial});
  try{
   const res=await fetch('/api/dictionary?'+params,{signal});
   if(!res.ok)throw Error();
   const data=await res.json();
   if(signal.aborted)return;
   one('header span',field).textContent=q?'FUZZY MATCH TERMS':'HIGH-FREQUENCY TERMS';
   one('header b',field).textContent=q?'SELECT A MATCH':'DIRECT ACCESS';
   field.lastElementChild.outerHTML=data.total?'<div>'+data.tags+'</div>':data.tags;
   one('ol',popup).innerHTML=data.suggestions;
   focus(zone.contains(document.activeElement));
   if(directory)showPage(data,q,scroll);
   if(active===data.slug||!data.slug)return;
   const view=await fetch('/parts/dictionary/'+encodeURIComponent(data.slug),{signal});
   if(!view.ok)throw Error();
   const html=await view.text();
   if(signal.aborted)return;
   results.innerHTML=html;active=data.slug;
   animate(results.firstElementChild,[{opacity:.25,transform:'translateY(6px)'},{opacity:1,transform:'none'}],210);
   if(!directory){
    const phone=await fetch('/parts/mobile-figures/'+encodeURIComponent(active),{signal});
    if(!phone.ok)throw Error();
    const body=await phone.text();
    if(!signal.aborted)one('.mobile-figures-shell').outerHTML=body;
   }
  }catch(e){
   if(!signal.aborted){one('ol',popup).replaceChildren();focus(false);one('header span',field).textContent='SEARCH UNAVAILABLE'}
  }
 }
 function update(){
  job?.abort();clearTimeout(timer);
  if(input.value)input.after(clear);else clear.remove();
  one('ol',popup).replaceChildren();focus(zone.contains(document.activeElement));
  timer=setTimeout(search,70);
 }
 input.addEventListener('input',e=>{if(!e.isComposing)update()});
 input.addEventListener('compositionend',update);
 if(directory)all('.mobile-figure-pagination button').forEach((b,i)=>b.addEventListener('click',()=>search(page+(i?1:-1),true)));
 document.addEventListener('click',e=>{
  const button=e.target.closest('.mobile-figures-summary-toggle');
  if(!button)return;
  const open=button.classList.toggle('is-expanded');
  button.setAttribute('aria-expanded',String(open));
  button.setAttribute('aria-label',(open?'Collapse':'Expand')+' archive summary for '+one('.mobile-figures-intro h2').textContent);
  one('.mobile-figures-summary-action',button).firstChild.textContent=open?'Show less':'Read full archive summary';
 });
 const q=new URL(location.href).searchParams.get('q');
 if(q){input.value=q;update()}
}
