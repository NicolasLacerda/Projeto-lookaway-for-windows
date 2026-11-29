const invoke = window.__TAURI__?.core?.invoke || (async()=>{});
const listen = window.__TAURI__?.event?.listen || (async()=>{});
const $ = id => document.getElementById(id);
const motion = matchMedia('(prefers-reduced-motion: reduce)');
const fmt = secs => [Math.floor(secs / 60), secs % 60].map(v=>String(v).padStart(2,'0')).join(':');
const nativeClock = new Intl.DateTimeFormat([], {hour:'numeric',minute:'2-digit'});
let active=false, preview=null, previewTimer=0, lastSnap, overrideBlack=null;
let escapeAction='',escapeArmedUntil=0,escapeTimer=0;
let surfaceVisible=!window.__TAURI__?.window;
let nativeSplit=null, imageRequest='', imageUrl='';
function applyBackdrop(s) {
  const appearance=s.break_appearance || {};
  const black=overrideBlack ?? !!s.display_off_break;
  const split=appearance.style==='split' && !black;
  const image=!black && !split && (s.bg_mode==='wallpaper' || s.bg_mode==='photo');
  const key=image?s.bg_mode+(s.bg_mode==='photo'?(appearance.photo_revision||''):''):'';
  document.body.classList.toggle('split',split);
  document.body.classList.toggle('black',black);
  $('material').className='texture break-material';
  $('material').dataset.texture=appearance.texture || 'linen';
  $('material').dataset.color=appearance.color || 'tan';
  const nativeState=split+':'+motion.matches;
  if(nativeState!==nativeSplit){
    nativeSplit=nativeState;
    invoke('sync_split_desktop',{enabled:split,reducedMotion:motion.matches}).catch(()=>{});
  }
  if(image){
    const blur=s.bg_blur===false?0:Math.max(0,Math.min(48,s.bg_blur_amount??24));
    $('wallpaper').style.setProperty('--blur',blur+'px');
    $('wallpaper').style.setProperty('--scale',String(1+blur*.004));
    if(imageRequest!==key){
      imageRequest=key;imageUrl='';
      invoke(s.bg_mode==='photo'?'break_photo_data':'wallpaper_data_url').then(url=>{
        if(imageRequest!==key)return;
        imageUrl=url||'';
        $('wallpaper').style.backgroundImage=imageUrl?'url("'+imageUrl+'")':'none';
        if(active&&lastSnap)applyBackdrop(lastSnap);
      }).catch(()=>{});
    }
  }
  document.body.classList.toggle('use-wallpaper',image&&imageRequest===key&&!!imageUrl);
  document.querySelector('.backdrop').style.background=window.breakBackgrounds.background(appearance);
  const blurGradient=s.bg_mode==='gradient'&&!split&&!black&&s.bg_blur!==false;
  const sky=document.querySelector('.backdrop'),blurAmount=Math.max(0,Math.min(48,s.bg_blur_amount??24));
  sky.style.filter=blurGradient?'blur('+blurAmount+'px)':'none';
  sky.style.transform=blurGradient?'scale('+String(1+blurAmount*.004)+')':'none';
  const cosmic=!split&&!black&&['vortex','nebula','galaxy'].includes(s.bg_mode);
  document.body.classList.toggle('cosmic',cosmic);
  window.breakSky.set(cosmic?s.bg_mode:'');
  window.breakAmbient.set(split||black?'':s.bg_mode);
  $('displayOff').textContent=black?'Restore background':'Use black background';
}
function menu(open) {
  $('moreButton').setAttribute('aria-expanded',String(open));
  $('moreMenu').hidden=!open;
}
function updateHint(){
  const hint=$('hint');hint.hidden=!escapeAction;
  if(!escapeAction)return;
  const key=document.createElement('kbd');key.textContent='Esc';
  const action=escapeAction==='skip'?'skip the break':escapeAction==='end'?'end the break':escapeAction==='preview'?'close the preview':'snooze '+Number(escapeAction)/60+' min';
  const count=escapeAction==='preview'?'':performance.now()<escapeArmedUntil?' once more':' twice';
  hint.replaceChildren('Press ',key,count+' to '+action);
}
function resetEscape(){clearTimeout(escapeTimer);escapeArmedUntil=0;updateHint();}
function render(s){
  if(!s || (!surfaceVisible && s.brk))return;
  if(preview&&!s.brk)return;
  if(preview&&s.brk&&!s.preview){clearInterval(previewTimer);preview=null;}
  if(!s.brk){
    if(active){
      document.body.classList.remove('open');
      menu(false);active=false;lastSnap=null;overrideBlack=null;escapeAction='';resetEscape();
      invoke('sync_split_desktop',{enabled:false,reducedMotion:motion.matches}).catch(()=>{});
      nativeSplit=null;window.breakSky.set('');window.breakAmbient.set('');
    }
    return;
  }
  const first=!active;
  active=true;lastSnap=s;
  if(first){overrideBlack=null;imageRequest='';imageUrl='';$('error').hidden=true;}
  applyBackdrop(s);
  if(first){
    document.body.classList.remove('open');
    void document.body.offsetWidth;
    document.body.classList.add('open');
  }
  const a=s.break_appearance||{}, b=s.brk;
  const timed=Math.max(0,b.dur-b.t);
  const allowed=b.custom||b.t>=(b.skip_at||0);
  const skip=!!(s.preview || (allowed&&b.skippable) || b.custom || b.awaiting_end);
  const snooze=!!(!s.preview && allowed && b.can_delay);
  let title=b.long?'Take a longer break':'Step back, recharge';
  let message=b.long?'Stand up, stretch, and give your eyes a little distance.':'Focus on a distant point until it’s time to resume';
  if(a.rotate_messages||s.playful){
    const voice=lines[s.playful?'playful':'calm'];
    [title,message]=cycleLine(timed<=4?voice.ret:b.force_locked?voice.due:b.long?voice.long:voice.short,s);
  }
  $('headline').textContent=b.name?((b.icon?b.icon+' ':'')+b.name):(a.title||title);
  $('message').textContent=b.message||a.message||message;
  const quiet=!!s.hide_messages;
  $('headline').hidden=quiet||!!a.hide_title;$('message').hidden=quiet||!!a.hide_subtitle;
  document.body.classList.toggle('messages-off',$('headline').hidden&&$('message').hidden);
  $('time').textContent=fmt(timed);
  $('clock').textContent=nativeClock.format(Date.now());
  $('clockRow').hidden=a.show_clock===false;$('timerBlock').hidden=a.show_timer===false;
  $('mainBtn').hidden=!skip;
  const ends=b.custom||b.can_end_early||b.awaiting_end;
  $('skipText').textContent=s.preview?'Close preview':ends?'End break':'Skip break';
  $('lock').hidden=!!s.preview;
  document.querySelectorAll('[data-delay]').forEach(button=>button.hidden=!snooze);
  const preference=a.escape_action||'skip';
  let nextAction='';
  if(s.preview)nextAction='preview';
  else if(preference!=='none'){
    if(ends&&skip)nextAction='end';
    else if(skip&&preference==='skip')nextAction='skip';
    else if(snooze&&['60','300','900'].includes(preference))nextAction=preference;
  }
  if(nextAction!==escapeAction){escapeAction=nextAction;resetEscape();}else updateHint();
}
function endPreview(){
  if(!preview)return;
  clearInterval(previewTimer);preview=null;
  render({brk:null});
  invoke('close_break_preview').catch(()=>{});
}
function startPreview(s,until){
  clearInterval(previewTimer);
  preview={...s,preview:true,brk:{long:false,t:0,dur:12,skippable:true,skip_at:0,message:s.preview_message}};
  function tick(){
    if(!preview)return;
    preview.brk.t=Math.max(0,12-Math.ceil((until-Date.now())/1000));
    if(preview.brk.t>=12)endPreview();else render(preview);
  }
  tick();if(preview)previewTimer=setInterval(tick,200);
}
function finishFromButton(){
  if(preview)endPreview();
  else if(active&&!$('mainBtn').hidden)invoke(lastSnap.brk.can_end_early||lastSnap.brk.awaiting_end?'end_break_early':'skip_break');
}
$('mainBtn').onclick=finishFromButton;
$('moreButton').onclick=()=>menu($('moreMenu').hidden);
document.querySelectorAll('[data-delay]').forEach(el=>el.onclick=()=>{menu(false);invoke('delay_break',{secs:Number(el.dataset.delay)});});
$('displayOff').onclick=()=>{if(!lastSnap)return;overrideBlack=!document.body.classList.contains('black');menu(false);applyBackdrop(lastSnap);};
$('lock').onclick=()=>invoke('lock_workstation').catch(()=>{$('error').textContent='Windows could not lock this session.';$('error').hidden=false;});
document.addEventListener('click',e=>{if(!e.target.closest('.more'))menu(false);});
addEventListener('keydown',e=>{
  if(e.key==='Escape'){
    if(e.repeat)return;
    if(!$('moreMenu').hidden){menu(false);$('moreButton').focus();resetEscape();return;}
    if(!escapeAction)return;
    if(escapeAction==='preview'){finishFromButton();return;}
    if(performance.now()<escapeArmedUntil){
      const action=escapeAction;resetEscape();
      if(action==='skip'||action==='end')finishFromButton();
      else invoke('delay_break',{secs:Number(action)});
    }else{
      escapeArmedUntil=performance.now()+1400;
      clearTimeout(escapeTimer);escapeTimer=setTimeout(resetEscape,1400);updateHint();
    }
  }
});
motion.addEventListener('change',()=>{if(active)applyBackdrop(lastSnap);});
let reveal=0;
async function refreshSurface(){
  const request=++reveal;
  const [test,snap]=await Promise.all([invoke('break_preview_state'),invoke('snapshot')]);
  if(request!==reveal||!surfaceVisible)return;
  if(test && !snap?.brk)startPreview(test.snap,test.expires_at);
  else render(snap);
}
Promise.all([
  listen('break-surface-shown',()=>{surfaceVisible=true;nativeSplit=null;refreshSurface().catch(()=>{});}),
  listen('break-surface-hidden',()=>{reveal++;surfaceVisible=false;clearInterval(previewTimer);preview=null;render({brk:null});}),
  listen('break-close-request',finishFromButton),
  listen('snap',e=>render(e.payload))
]).then(async()=>{
  if(window.__TAURI__?.window)surfaceVisible=await window.__TAURI__.window.getCurrentWindow().isVisible();
  if(surfaceVisible)await refreshSurface();
}).catch(()=>{});
addEventListener('contextmenu',e=>e.preventDefault());
