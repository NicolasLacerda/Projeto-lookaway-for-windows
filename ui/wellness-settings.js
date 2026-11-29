window.WellnessSettings = (() => {
  const icons = {drop:'Water',breath:'Breath',stretch:'Stretch',walk:'Walk',sun:'Sun',heart:'Heart',leaf:'Leaf',cup:'Cup'};
  const sounds = {'':'Silent','bell-start.mp3':'Bell','bubbles-start.mp3':'Bubbles','harp-start.mp3':'Harp',
    'flute-start.mp3':'Flute','piano-start.mp3':'Piano','twinkle-start.mp3':'Twinkle','whoosh-start.mp3':'Whoosh',
    'original-start.mp3':'Chime','reminder-blink-1.wav':'Blink','reminder-posture-1.wav':'Posture'};
  let current, save, form, section, draftId, displays = [];
  let captureSupport = false;
  const create = (tag, text, cls) => {
    const item = document.createElement(tag);
    if (cls) item.className = cls;
    if (text) item.textContent = text;
    return item;
  };
  const button = (txt, run) => {
    const btn = create('button', txt, 'preview-btn'); btn.type = 'button'; btn.onclick = run; return btn;
  };
  function select(entries, value, label) {
    const control = create('select'); control.setAttribute('aria-label', label);
    for (const [id, name] of Object.entries(entries)) control.add(new Option(name, id));
    control.value = value; return control;
  }
  function number(value, min, max, label) {
    const control = create('input'); control.type='number'; control.min=min; control.max=max;
    control.value=value; control.required=true; control.setAttribute('aria-label',label); return control;
  }
  function checkbox(value, name) {
    const check = create('input'); check.type='checkbox'; check.checked = value;
    check.setAttribute('aria-label',name); return check;
  }
  function row(label,control) {
    const r=create('label',null,'row wellness-field'); r.append(create('span',label,'label'), control); return r;
  }
  function paint() {
    const w = current.wellness;
    section.replaceChildren();
    const head=create('div',null,'wellness-heading');
    head.append(create('div','Custom reminders','group-title'),button('Create new',()=>edit()));
    head.lastChild.disabled=w.custom.length>=5;
    section.append(head);
    for(const reminder of w.custom) {
      const line=create('div',null,'row wellness-item');
      const title=create('div',null,'label');
      title.append(document.createTextNode(reminder.title),create('div', 'Every ' + (reminder.interval_secs / 60) + ' min · ' +
        (reminder.manual?'Until completed':w.duration_secs + ' seconds'), 'hint'));
      const controls=create('div',null,'wellness-actions');
      const enabled=checkbox(reminder.enabled,'Enable '+reminder.title);
      enabled.onchange=()=>{reminder.enabled=enabled.checked;save();};
      controls.append(enabled,button('Preview',async()=>{
        await window.__TAURI__.core.invoke('set_settings',{s:current});
        await window.__TAURI__.core.invoke('test_nudge',{kind:'custom:'+reminder.id});
      }),button('Edit',()=>edit(reminder)));
      line.append(title,controls);section.append(line);
    }
    const material=select({glass:'Glass',classic:'Classic gradient'},w.style,'Reminder appearance');
    material.onchange=()=>{w.style=material.value;save();};
    const duration=number(w.duration_secs,3,60,'Visible seconds');
    duration.onchange=()=>{if(duration.reportValidity()){w.duration_secs=+duration.value;save();paint();}};
    const size=select({75:'Small',100:'Standard',125:'Large',150:'Extra large'},w.size,'Blink and posture size');
    size.onchange=()=>{w.size=+size.value;save();};
    const ripple=checkbox(w.ripple,'Ripple on appearance');ripple.onchange=()=>{w.ripple=ripple.checked;save();};
    const combine=checkbox(w.combine,'Combine reminders due together');combine.onchange=()=>{w.combine=combine.checked;save();};
    const privacy=checkbox(w.hide_recordings,'Hide reminders from screen recordings');
    privacy.disabled=!captureSupport;
    if(!captureSupport)privacy.title='Requires Windows 10 version 2004 or later with desktop composition.';
    const captureMessage=create('div',null,'hint');
    captureMessage.setAttribute('role','status');
    privacy.onchange=async()=>{
      const requested=privacy.checked;
      privacy.disabled=true;
      try{
        await window.__TAURI__.core.invoke('set_wellness_capture',{enabled:requested});
        w.hide_recordings=requested;save();
      }catch(e){privacy.checked=!!w.hide_recordings;captureMessage.textContent=String(e);}
      finally{privacy.disabled=!captureSupport;}
    };
    const options={active:'Display with the pointer',primary:'Primary display',all:'All displays'};
    for(const display of displays)options[display.id]=display.name;
    if(w.display && !options[w.display])options[w.display]='Saved display (disconnected)';
    const monitor=select(options,w.display||'active','Reminder display');
    monitor.onchange=()=>{w.display=monitor.value;save();};
    section.append(create('div','Presentation','group-title'),row('Reminder appearance',material),row('Visible for (seconds)',duration),
      row('Blink and posture size',size),row('Reminder display',monitor),row('Ripple when reminders appear',ripple),
      row('Combine reminders due together',combine),row('Hide reminders from screen recordings',privacy),captureMessage);
  }
  function edit(existing) {
    draftId=existing?.id;
    const r=existing || {title:'',icon:'drop',interval_secs:1800,size:100,sound:'',manual:false,enabled:true};
    form.replaceChildren();
    const content=create('form');content.method='dialog';
    const title=create('input');title.type='text';title.required=true;title.maxLength=64;title.value=r.title;
    title.placeholder='Drink some water';title.setAttribute('aria-label','Reminder title');
    const icon=select(icons,r.icon,'Icon'), size=select({75:'Small',100:'Standard',125:'Large',150:'Extra large'},r.size,'Size');
    const interval=number(r.interval_secs/60,1,1440,'Interval in minutes');
    const sound=select(sounds,r.sound,'Reminder sound'),manual=checkbox(r.manual,'Wait for completion');
    const keepProgress=checkbox(!!r.keep_progress_after_break,'Keep elapsed time after breaks');
    sound.onchange=()=>{if(sound.value){const a=new Audio('assets/sounds/'+sound.value);a.volume=(current.volume_reminders??50)/100;a.play().catch(()=>{});}};
    content.append(create('h2',existing?'Edit reminder':'New reminder'),row('Title',title),row('Icon',icon),row('Size',size),
      row('Repeat every (minutes)',interval),row('Keep elapsed time after breaks',keepProgress),
      row('Sound',sound),row('Keep until I check it off',manual));
    const actions=create('div',null,'wellness-actions');
    if(existing)actions.append(button('Delete',()=>{
      current.wellness.custom=current.wellness.custom.filter(x=>x.id!==existing.id);save();form.close();paint();
    }));
    const submit=create('button','Save','preview-btn');submit.type='submit';
    actions.append(button('Cancel',()=>form.close()),submit);content.append(actions);
    content.onsubmit=event=>{
      event.preventDefault();
      if(!title.value.trim()){title.setCustomValidity('Enter a title.');title.reportValidity();return;}
      const reminders=current.wellness.custom;
      const record={...r,id:draftId || crypto.randomUUID(),title:title.value.trim(),icon:icon.value,size:+size.value,
        interval_secs:Math.round(+interval.value*60),keep_progress_after_break:keepProgress.checked,
        sound:sound.value,manual:manual.checked};
      const idx=reminders.findIndex(x=>x.id===draftId);
      if(idx>=0)reminders[idx]=record;else if(reminders.length<5)reminders.push(record);
      save();form.close();paint();
    };
    title.oninput=()=>title.setCustomValidity('');
    form.append(content);form.showModal();title.focus();
  }
  function mount() {
    const page=document.getElementById('wellness');if(!page)return false;
    const style=create('style');
    style.textContent=`
      .wellness-extra {margin:22px 0 0}.wellness-heading,.wellness-actions {display:flex;align-items:center;gap:9px}
      .wellness-heading {justify-content:space-between}.wellness-heading .group-title {margin:0}
      .wellness-extra>.group-title {margin-top:24px}.wellness-item .label {overflow-wrap:anywhere}
      .wellness-extra input[type=checkbox],.wellness-editor input[type=checkbox]{width:18px;height:18px;accent-color:#bd6d96}
      .wellness-field select,.wellness-field input:not([type=checkbox]) {display:block;max-width:55%;width:auto;min-width:70px;padding:5px 8px;color:inherit;background:var(--bg-secondary,Field);border:1px solid #8886;border-radius:7px;font:inherit}
      .wellness-field input[type=number]{width:84px}.wellness-field select option {color:FieldText;background:Field}
      .wellness-editor {position:fixed;inset:0;margin:auto;width:min(440px,94vw);padding:22px;color:inherit;background:var(--bg,#202126);border:1px solid #8886;border-radius:14px;box-shadow:0 14px 50px #0005}
      .wellness-editor::backdrop {background:#090b1080}.wellness-editor h2 {font:600 20px/1.3 'Segoe UI',sans-serif;margin:0 0 12px}
      .wellness-editor .wellness-actions {justify-content:flex-end;margin-top:14px}.wellness-editor .row {min-height:38px}
    `;
    document.head.append(style);section=create('div',null,'wellness-extra');page.append(section);
    form=create('dialog',null,'wellness-editor');document.body.append(form);
    function refreshDisplays() {
      window.__TAURI__?.core.invoke('wellness_displays').then(v=>{
        if(JSON.stringify(displays)!==JSON.stringify(v)){displays=v;paint();}
      }).catch(()=>{});
    }
    refreshDisplays();
    window.__TAURI__?.core.invoke('wellness_capture_status').then(v=>{captureSupport=!!v?.supported;paint();}).catch(()=>{});
    window.addEventListener('focus', refreshDisplays);
    return true;
  }
  return {render(settings, persist) {
    if(!settings?.wellness) return;
    current=settings;save=persist;
    if(!section && !mount())return;
    paint();
  }};
})();
