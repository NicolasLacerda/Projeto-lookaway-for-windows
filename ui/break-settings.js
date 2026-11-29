window.breakScreenSettings=(()=>{
  const textureNames={linen:'Linen',leather:'Leather',mat:'Cutting mat',metal:'Brushed metal'};
  const backgroundNames={photo:'Custom image',wallpaper:'Wallpaper',gradient:'Gradient',animated:'Animated'};
  const catalog=window.breakBackgrounds;
  const colors={tan:'#805131',black:'#242429',blue:'#2c4363',green:'#315747',red:'#743f47',purple:'#51415e',gray:'#55585e'};
  const options={leather:['black','tan','blue'],mat:['green','black','gray','blue','purple']};
  const defaults={style:'cover',display:'all',texture:'linen',color:'tan',title:'',message:'',show_clock:true,show_timer:true,rotate_messages:false,end_early:false,hold_at_end:false,lock_on_start:false,hide_title:false,hide_subtitle:false,gradient:'time'};
  let state,commit,mounted=false,photoRequest='',lastScene='vortex',importing=false;
  const $=id=>document.getElementById(id);
  function tiles(items,key){
    return Object.entries(items).map(([id,label])=>`<button type="button" data-choice="${key}" data-value="${id}"><span class="break-sample ${key==='texture'?'break-material':''}" data-${key}="${id}"></span><b>${label}</b></button>`).join('');
  }
  function toggle(id,label){
    return `<label class="row"><div class="label">${label}</div><div class="switch"><input id="${id}" type="checkbox"><div class="knob"></div></div></label>`;
  }
  function mount(){
    const section=$('appearance');if(!section)return;
    const heading=section.querySelector('.group-title');
    const editor=document.createElement('div');editor.className='break-editor';
    editor.innerHTML=`
      <div class="row"><div class="label">Break style</div><div class="break-styles" aria-label="Break style">
        <button type="button" data-choice="style" data-value="cover">Cover the screen</button>
        <button type="button" data-choice="style" data-value="split">Split the screen</button></div></div>
      <label class="row"><span class="label">Show breaks on</span><select id="breakDisplays"><option value="all">All displays</option><option value="active">Active display</option><option value="primary">Primary display</option></select></label>
      <div id="breakBacks" class="break-fieldset"><div class="label">Background</div><div class="break-tiles">${tiles(backgroundNames,'bg')}</div>
        <div id="breakPhotoOptions" class="row" hidden><span class="label" id="breakPhotoName">Custom image</span><div class="break-photo-buttons"><button type="button" id="breakChoosePhoto">Choose image…</button><button type="button" id="breakRemovePhoto">Remove</button></div></div>
        <input type="file" id="breakPhotoInput" accept="image/jpeg,image/png,image/webp,image/gif,image/bmp,image/avif" hidden>
        <div id="breakImageError" role="status" class="hint" hidden></div>
        <div id="breakGradientOptions" class="break-subset" hidden><div class="label">Choose gradient</div><div class="break-gradient-palette"></div>
          <div id="breakGradientCustom" class="row" hidden><span class="label">Gradient colors</span><div class="break-photo-buttons"><input id="breakGradientFrom" type="color" aria-label="First gradient color"><input id="breakGradientTo" type="color" aria-label="Second gradient color"></div></div></div>
        <div id="breakScenes" class="break-scenes" hidden><label class="row"><span class="label">Choose animation</span><select id="breakSceneSelect"></select></label></div></div>
      <div id="breakTextures" class="break-fieldset"><div class="label">Texture</div><div class="break-tiles">${tiles(textureNames,'texture')}</div></div>
      <div id="breakPalette" class="row"><div class="label">Color</div><div class="break-colors"></div></div>
      ${toggle('breakClock','Show current time')}${toggle('breakTimer','Show break timer')}
      ${toggle('breakEndEarly','Allow ending a break after 80% is complete')}
      ${toggle('breakHold','Keep the break screen up until I press End Break')}
      <label class="row"><span class="label">Double Escape action</span><select id="breakEscapeAction"><option value="skip">Skip break</option><option value="60">Snooze 1 minute</option><option value="300">Snooze 5 minutes</option><option value="900">Snooze 15 minutes</option><option value="none">Do nothing</option></select></label>
      ${toggle('breakAutoLock','Lock Windows automatically when a break starts')}`;
    heading.after(editor);
    const preview=document.createElement('button');preview.className='preview-btn';preview.type='button';preview.textContent='▶  Show preview';
    heading.classList.add('break-appearance-header');heading.append(preview);
    preview.onclick=async()=>{
      const api=window.__TAURI__?.core;if(!api)return;
      await api.invoke('set_settings',{s:state});
      await api.invoke('preview_break_screen');
    };
    const textBox=document.createElement('div');textBox.className='break-options';
    textBox.innerHTML=`${toggle('breakHideTitle','Hide title')}${toggle('breakHideSubtitle','Hide subtitle')}${toggle('breakVary','Rotate break messages')}
      <label class="row"><span class="label">Custom title</span><input class="break-text" id="breakTitle" maxlength="90" placeholder="Step back, recharge"></label>
      <label class="row"><span class="label">Default message</span><textarea class="break-text" id="breakMessage" rows="2" maxlength="240" placeholder="Use the default message"></textarea></label>
      <details class="break-message-lists"><summary>Short and long break messages</summary>
        <p class="hint">Enter one message per line. Each break picks one from its list.</p>
        <label class="row"><span class="label">Short breaks</span><textarea class="break-text" id="breakShortMessages" rows="3"></textarea></label>
        <label class="row"><span class="label">Long breaks</span><textarea class="break-text" id="breakLongMessages" rows="3"></textarea></label>
      </details>`;
    const messages=$('hide_messages')?.closest('.row');if(messages)messages.after(textBox);else section.append(textBox);
    async function updateDisplays(){
      const available=await window.__TAURI__?.core?.invoke('break_displays').catch(()=>[]);
      const select=$('breakDisplays');
      select.querySelectorAll('[data-connected]').forEach(o=>o.remove());
      const current=state.break_appearance.display||'all';
      for(const monitor of available||[]){
        const option=new Option(monitor.name,monitor.id);option.dataset.connected='';select.add(option);
      }
      if(current.startsWith('display:')&&![...select.options].some(o=>o.value===current)){
        const absent=new Option('Disconnected display',current);absent.dataset.connected='';select.add(absent);
      }
      select.value=current;
    }
    $('breakDisplays').onfocus=updateDisplays;
    $('breakEscapeAction').onchange=()=>{state.break_appearance.escape_action=$('breakEscapeAction').value;commit();};
    $('breakDisplays').onchange=()=>{state.break_appearance.display=$('breakDisplays').value;commit();};
    updateDisplays();
    const api=window.__TAURI__?.core;
    const photoSample=editor.querySelector('[data-bg="photo"]');
    if(api){
      const swatch=editor.querySelector('[data-bg="wallpaper"]');
      const observer=new IntersectionObserver(entries=>{
        if(!entries.some(entry=>entry.isIntersecting))return;
        observer.disconnect();
        api.invoke('wallpaper_data_url').then(url=>{if(url)swatch.style.backgroundImage='url("'+url+'")';}).catch(()=>{});
      });
      observer.observe(swatch);
    }
    const setError=msg=>{const e=$('breakImageError');e.textContent=msg;e.hidden=!msg;};
    $('breakSceneSelect').replaceChildren(...Object.entries(catalog.animations).map(([value,name])=>new Option(name,value)));
    $('breakSceneSelect').onchange=()=>{state.bg_mode=lastScene=$('breakSceneSelect').value;commit();};
    const palette=$('breakGradientOptions').querySelector('.break-gradient-palette');
    for(const [i,value] of ['time',...catalog.palettes.map((_,i)=>String(i+1)),'custom'].entries()){
      const btn=document.createElement('button');
      btn.type='button';btn.dataset.choice='gradient';btn.dataset.value=value;
      const label=value==='time'?'Time-based sky':value==='custom'?'Custom colors':'Gradient '+i;
      btn.title=label;btn.setAttribute('aria-label',label);
      btn.style.background=catalog.background({gradient:value});if(value==='time')btn.textContent='◷';if(value==='custom')btn.textContent='＋';palette.append(btn);
    }
    for(const [id,key] of [['breakGradientFrom','gradient_start'],['breakGradientTo','gradient_end']]){
      $(id).oninput=()=>{state.break_appearance[key]=$(id).value;commit();};
    }
    $('breakChoosePhoto').onclick=()=>$('breakPhotoInput').click();
    $('breakPhotoInput').onchange=async()=>{
      const input=$('breakPhotoInput'),file=input.files[0];input.value='';
      if(!file||importing||!api)return;
      importing=true;$('breakChoosePhoto').disabled=true;$('breakRemovePhoto').disabled=true;setError('');
      let bitmap;
      try{
        if(file.size>50*1024*1024)throw Error('Choose an image smaller than 50 MB.');
        bitmap=await createImageBitmap(file);
        const scale=Math.min(1,8192/Math.max(bitmap.width,bitmap.height),Math.sqrt(40_000_000/(bitmap.width*bitmap.height)));
        const buffer=document.createElement('canvas');buffer.width=Math.max(1,Math.round(bitmap.width*scale));buffer.height=Math.max(1,Math.round(bitmap.height*scale));
        const c=buffer.getContext('2d');c.imageSmoothingQuality='high';c.drawImage(bitmap,0,0,buffer.width,buffer.height);
        const data=buffer.toDataURL('image/webp',.95);buffer.width=1;buffer.height=1;
        if(!data.startsWith('data:image/webp;base64,'))throw Error('Windows could not convert this image.');
        const revision=await api.invoke('import_break_photo',{image:data.split(',')[1]});
        state.break_appearance.photo_name=file.name;state.break_appearance.photo_revision=revision;state.bg_mode='photo';
        photoRequest=revision;photoSample.style.backgroundImage='url("'+data+'")';commit();
      }catch(err){setError(err?.message||String(err));}
      finally{bitmap?.close();importing=false;$('breakChoosePhoto').disabled=false;$('breakRemovePhoto').disabled=false;}
    };
    $('breakRemovePhoto').onclick=async()=>{
      if(!api||importing)return;
      try{
        await api.invoke('remove_break_photo');state.break_appearance.photo_name='';state.break_appearance.photo_revision='';
        photoRequest='';photoSample.style.removeProperty('background-image');state.bg_mode='wallpaper';setError('');commit();
      }catch(err){setError(err?.message||String(err));}
    };
    $('bg_mode')?.closest('.row')?.setAttribute('hidden','');
    for(const [id,key] of [['breakClock','show_clock'],['breakTimer','show_timer'],['breakVary','rotate_messages'],['breakEndEarly','end_early'],['breakHold','hold_at_end'],['breakAutoLock','lock_on_start'],['breakHideTitle','hide_title'],['breakHideSubtitle','hide_subtitle']]){
      $(id).onchange=()=>{state.break_appearance[key]=$(id).checked;commit();};
    }
    for(const [id,key] of [['breakTitle','title'],['breakMessage','message']]){
      $(id).oninput=()=>{state.break_appearance[key]=$(id).value;commit();};
    }
    for(const [id,key] of [['breakShortMessages','short'],['breakLongMessages','long']]){
      $(id).oninput=()=>{state.break_messages[key]=$(id).value.split('\n');commit();};
    }
    editor.onclick=e=>{
      const button=e.target.closest('[data-choice]');if(!button)return;
      const {choice,value}=button.dataset;
      if(choice==='bg'){
        if(value==='photo'&&!state.break_appearance.photo_revision){$('breakPhotoInput').click();return;}
        state.bg_mode=value==='animated'?lastScene:value;
      }
      else state.break_appearance[choice]=value;
      if(choice==='texture' && options[value] && !options[value].includes(state.break_appearance.color)){
        state.break_appearance.color=value==='mat'?'blue':'tan';
      }
      commit();
    };
    mounted=true;
  }
  function show(s,save){
    state=s;commit=save;
    if(!state.break_appearance)state.break_appearance={...defaults};
    if(!state.break_messages)state.break_messages={short:[],long:[]};
    if(!mounted)mount();
    if(!mounted)return;
    const a=state.break_appearance,split=a.style==='split';
    $('breakEscapeAction').value=a.escape_action||'skip';
    const animated=Object.hasOwn(catalog.animations,state.bg_mode);
    if(animated)lastScene=state.bg_mode;
    $('breakScenes').hidden=!animated;$('breakSceneSelect').value=lastScene;
    $('breakGradientOptions').hidden=state.bg_mode!=='gradient';
    $('breakGradientCustom').hidden=a.gradient!=='custom';
    $('breakGradientFrom').value=a.gradient_start||'#46328b';$('breakGradientTo').value=a.gradient_end||'#fa8985';
    document.querySelector('[data-bg="gradient"]').style.background=catalog.background(a);
    document.querySelector('[data-bg="animated"]').style.backgroundImage='url("assets/materials/'+lastScene+'.webp")';
    document.querySelector('[data-choice="gradient"][data-value="custom"]').style.background=catalog.background({...a,gradient:'custom'});
    $('breakPhotoOptions').hidden=state.bg_mode!=='photo';$('breakPhotoName').textContent=a.photo_name||'Custom image';
    $('breakRemovePhoto').hidden=!a.photo_revision;
    if(a.photo_revision!==photoRequest){
      photoRequest=a.photo_revision||'';
      const requested=photoRequest,el=document.querySelector('[data-bg="photo"]');el.style.removeProperty('background-image');
      if(requested)window.__TAURI__?.core?.invoke('break_photo_data').then(url=>{
        if(requested===photoRequest&&url)el.style.backgroundImage='url("'+url+'")';
      }).catch(()=>{});
    }
    $('breakDisplays').value=a.display||'all';
    $('breakBacks').hidden=split;$('breakTextures').hidden=!split;
    const palette=a.texture==='mat'&&a.color==='red'?[...options.mat,'red']:(options[a.texture]||[]);
    $('breakPalette').hidden=!split||!palette.length;
    const swatches=$('breakPalette').querySelector('.break-colors');
    if(swatches.dataset.texture!==palette.join()){
      swatches.dataset.texture=palette.join();
      swatches.innerHTML=palette.map(id=>`<button type="button" title="${id}" aria-label="${id}" data-choice="color" data-value="${id}" style="--swatch:${colors[id]}"></button>`).join('');
    }
    document.querySelectorAll('#appearance [data-choice]').forEach(el=>{
      const key=el.dataset.choice,val=key==='bg'?(animated?'animated':state.bg_mode):key==='gradient'?(a.gradient||'time'):a[key];
      el.setAttribute('aria-pressed',String(val===el.dataset.value));
    });
    document.querySelectorAll('#breakTextures .break-material').forEach(el=>el.dataset.color=a.color);
    for(const [id,key] of [['breakClock','show_clock'],['breakTimer','show_timer'],['breakVary','rotate_messages'],['breakEndEarly','end_early'],['breakHold','hold_at_end'],['breakAutoLock','lock_on_start'],['breakHideTitle','hide_title'],['breakHideSubtitle','hide_subtitle']])$(id).checked=a[key]??defaults[key];
    for(const [id,key] of [['breakTitle','title'],['breakMessage','message']])if($(id).value!==(a[key]||''))$(id).value=a[key]||'';
    for(const [id,key] of [['breakShortMessages','short'],['breakLongMessages','long']]){
      const text=(state.break_messages[key]||[]).join('\n');
      if($(id).value!==text)$(id).value=text;
    }
    const blur=split||!['wallpaper','photo','gradient'].includes(state.bg_mode);
    const blurToggle=$('bg_blur')?.closest('.row');if(blurToggle)blurToggle.hidden=blur;
    if($('blur_amount_row'))$('blur_amount_row').hidden=blur;
  }
  return {show};
})();
