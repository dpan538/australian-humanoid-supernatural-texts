// Loopback sample, one new context and one page at a time. No network throttling.
import {chromium} from 'playwright';
import {strict as assert} from 'node:assert';
const port=Number(process.env.PORT||3187);
const origin='http://127.0.0.1:'+port;
const browser=await chromium.launch({channel:process.env.CHANNEL||'chrome',headless:true});
const ns=Number(process.env.SAMPLES||4);
try {
 console.log('width,path,n,lcp_p75_ms,cls_p75,encoded_body_bytes,js_body_bytes,content_dom_p75_ms');
 for(const width of [390,1440]){
  for(const path of ['/','/density','/dashboard','/source','/figures']){
   const runs=[];
   for(let n=0;n<ns;n++){
    const c=await browser.newContext({baseURL:origin,viewport:{width,height:width===390?844:900},
       isMobile:width===390,deviceScaleFactor:1,reducedMotion:'no-preference'});
    try{
     await c.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort());
     await c.addInitScript(({width,path})=>{
      window.metrics={lcp:0,cls:0,content:0};
      // LCP can refer to a loading screen. Time the first frame in which
      // the route's main data elements are in the DOM, separately.
      const selectors=width===390?
       {'/':'.mobile-map-region-bars button:last-child','/density':'.mobile-density-overview-card',
        '/dashboard':'.mobile-dashboard-analysis-grid article','/source':'.phone-lab [data-example] output, .mobile-source-visual-grid','/figures':'.mobile-figure-directory-card'}:
       {'/':'.record-flag-layer circle:last-child','/density':'.density-chart-path',
        '/dashboard':'.pair-islands .pair-mark','/source':'.source-registry-row','/figures':'.figure-dictionary-results'};
      const sample=()=>{
       if(document.readyState!=='loading'&&document.querySelector(selectors[path]))window.metrics.content=performance.now();
       else requestAnimationFrame(sample);
      };
      requestAnimationFrame(sample);
      new PerformanceObserver(list=>{
       for(const e of list.getEntries())window.metrics.lcp=e.startTime;
      }).observe({type:'largest-contentful-paint',buffered:true});
      new PerformanceObserver(list=>{
       for(const e of list.getEntries())if(!e.hadRecentInput)window.metrics.cls+=e.value;
      }).observe({type:'layout-shift',buffered:true});
     },{width,path});
     const p=await c.newPage();
     const errors=[];
     p.on('pageerror',e=>errors.push(e.message));
     const res=await p.goto(path,{waitUntil:'networkidle',timeout:15000});
     assert.equal(res.status(),200);
     await p.evaluate(()=>document.fonts.ready);
     await p.waitForFunction(()=>window.metrics.content>0,undefined,{timeout:10000});
     await p.waitForTimeout(350);
     const r=await p.evaluate(()=>{
      const resources=[...performance.getEntriesByType('navigation'),...performance.getEntriesByType('resource')];
      const sum=rows=>rows.reduce((a,b)=>a+b.encodedBodySize,0);
      return {...window.metrics,body:sum(resources),js:sum(resources.filter(e=>new URL(e.name).pathname.endsWith('.js'))),
       full:resources.some(e=>e.name.includes('frontend-data.json'))};
     });
     assert.deepEqual(errors,[]);
     assert(r.lcp>0 && r.body>0 && r.content>0, [path,width,JSON.stringify(r)].join(' '));
     if(port===3187)assert(!r.full);
     runs.push(r);
    }finally{await c.close()}
   }
   const p75=key=>runs.map(x=>x[key]).sort((a,b)=>a-b)[Math.ceil(ns*.75)-1];
   console.log([width,path,ns,Math.round(p75('lcp')),p75('cls').toFixed(5),p75('body'),p75('js'),Math.round(p75('content'))].join(','));
  }
 }
}finally{await browser.close()}
