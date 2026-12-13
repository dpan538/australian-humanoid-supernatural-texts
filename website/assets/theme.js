try {
  const stored = sessionStorage.getItem('aus-archive-theme');
  if (stored === 'light') document.documentElement.dataset.theme = 'light';
} catch {}
const html=document.documentElement;
document.querySelector('meta[name=theme-color]').content=html.dataset.theme==='light'?'#fffefa':'#030504';
html.classList.add('enhanced');
const navigationType=performance.getEntriesByType('navigation')[0]?.type;
if(navigationType==='reload'||navigationType==='back_forward')html.classList.add('resuming');
// Let cross-document transitions own the panel, with a CSS entrance elsewhere.
window.addEventListener('pagereveal',e=>{
  document.documentElement.classList.toggle('page-transition',!!e.viewTransition);
});
