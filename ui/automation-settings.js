(() => {
  const style = document.createElement('link');
  style.rel = 'stylesheet';
  style.href = 'automation-settings.css';
  document.head.append(style);
  const call = (cmd, args = {}) => window.__TAURI__.core.invoke(cmd, args);
  const days = ['Sun','Mon','Tue','Wed','Thu','Fri','Sat'];
  const actions = {break:'Take the next break',short:'Take a short break',long:'Take a long break',snooze1:'Snooze for one minute',snooze:'Snooze for five minutes',snooze15:'Snooze for fifteen minutes',skip:'Skip or end break',pause:'Pause or resume',quick:'Show quick status',settings:'Open settings'};
  const icons = ['☕','🌿','🚶','🍽️','🌙','☀️','🧘','💧','📖','🎧','◷'];
  let state, settingsModel, persist, last = '', issues = {}, initialized = false;
  const groups = {};
  const node = (tag, cls, text) => {
    const el = document.createElement(tag);
    if (cls) el.className = cls;
    if (text !== undefined) el.textContent = text;
    return el;
  };
  function button(label, fn, cls) {
    const el = node('button',cls,label);
    el.type='button'; el.onclick=fn; return el;
  }
  function group(page, title) {
    const el=node('div','automation-group');
    const heading=node('div','group-title',title);
    const body=node('div');
    el.append(heading,body);
    document.getElementById(page).append(el);
    return body;
  }
  function row(root,title,detail) {
    const el=node('div','au-row'), text=node('div'), controls=node('div','au-actions');
    text.append(node('div','au-name',title));
    if(detail)text.append(node('div','au-detail',detail));
    el.append(text,controls);root.append(el);return controls;
  }
  function changed() {persist(); redraw();}
  function input(type, value) {const el=node('input');el.type=type;el.value=value;return el;}
  function field(label, el) {const l=node('label','',label);l.append(el);return l;}
  function checked(label, initial) {
    const el=input('checkbox','');el.checked=initial;
    const l=node('label','au-check');l.append(el,document.createTextNode(' '+label));return [l,el];
  }
  function dialog(title) {
    const modal=node('dialog','automation-dialog');
    const form=node('form'), error=node('div','au-error'), footer=node('footer');
    error.setAttribute('role','alert');
    modal.append(node('h2','',title),form);
    document.body.append(modal);
    modal.addEventListener('close',()=>modal.remove());
    const finish = (save, text='Save', remove) => {
      if(remove)footer.append(button('Delete',()=>{remove();modal.close();}));
      const submit = node('button','',text);submit.type='submit';
      footer.append(node('span','au-spacer'),button('Cancel',()=>modal.close()),submit);
      form.append(error,footer);
      form.onsubmit=async e=>{
        e.preventDefault();submit.disabled=true;
        try { await save();modal.close(); } catch(err){error.textContent=String(err.message||err);}
        finally {submit.disabled=false;}
      };
      modal.showModal();
    };
    return {form,finish};
  }
  const hhmm = mins => String(Math.floor(mins/60)).padStart(2,'0')+':'+String(mins%60).padStart(2,'0');
  function intervals(p) {
    const slots=[];
    for(let d=0;d<7;d++) if(p.days&(1<<d)){
      const begin=d*1440+p.minute,end=begin+p.duration/60;
      slots.push([begin,end]);
      if(end>10080)slots.push([0,end-10080]);
    }
    return slots;
  }
  function overlaps(a,b) {
    return intervals(a).some(([start,end])=>intervals(b).some(([s,e])=>start<e && end>s));
  }
  function editPlan(existing) {
    const p=existing||{id:crypto.randomUUID(),title:'',icon:'☕',minute:720,duration:900,days:62,enabled:true};
    const ui=dialog(existing?'Edit planned break':'New planned break');
    const title=input('text',p.title);title.maxLength=80;title.required=true;title.placeholder='Afternoon walk';
    const start=input('time',hhmm(p.minute));start.required=true;
    const length=input('number',p.duration/60);length.required=true;length.min=1;length.max=120;
    const grid=node('div','au-grid');grid.append(field('Start time',start),field('Duration (minutes)',length));
    const icon=node('select');
    for(const sym of new Set([p.icon,...icons])) {const opt=node('option','',sym);opt.value=sym;icon.append(opt);}
    const daysField=node('fieldset'), daySet=node('div','au-days'), checks=[];
    daysField.append(node('legend','','Repeat on'),daySet);
    days.forEach((name,i)=>{
      const box=input('checkbox','');box.checked=Boolean(p.days&(1<<i));checks.push(box);
      const label=node('label');label.append(box,node('span','',name));daySet.append(label);
    });
    const [enabledLabel,enabled]=checked('Enabled',p.enabled);
    ui.form.append(field('Name',title),grid,daysField,field('Icon',icon),enabledLabel);
    ui.finish(()=>{
      const [h,m]=start.value.split(':').map(Number), mask=checks.reduce((n,c,i)=>n+(c.checked?1<<i:0),0);
      if(!mask)throw Error('Choose at least one day.');
      if(!title.value.trim())throw Error('Enter a name for the break.');
      const next={id:p.id,title:title.value.trim(),icon:icon.value,minute:h*60+m,duration:Number(length.value)*60,days:mask,enabled:enabled.checked};
      if(next.enabled && state.plans.some(other=>other.id!==p.id && other.enabled && overlaps(next,other)))throw Error('Another break already uses part of this time.');
      const index=state.plans.findIndex(x=>x.id===p.id);
      if(index<0)state.plans.push(next);else state.plans[index]=next;
      changed();
    },'Save',existing?()=>{state.plans=state.plans.filter(x=>x.id!==p.id);changed();}:null);
  }
  function customBreak(){
    const ui=dialog('Take a custom break'), title=input('text','Custom break'),length=input('number',5);
    title.maxLength=80;length.min=1;length.max=120;length.required=true;
    ui.form.append(field('Name',title),field('Duration (minutes)',length));
    ui.finish(()=>call('custom_break',{minutes:Number(length.value),title:title.value}),'Start now');
  }
  function appDialog(kind){
    const focus=kind==='focus_apps', ui=dialog(focus?'Add a deep focus app':'Exclude an app');
    const name=input('text','');name.required=true;name.placeholder='Application.exe';
    const picker=input('file','');picker.accept='.exe';picker.hidden=true;
    picker.onchange=()=>{if(picker.files.length)name.value=picker.files[0].name;};
    const mode=node('select');
    for(const [value,caption] of [['front','When in front'],['fullscreen','When in front and fullscreen'],['open','Whenever open']])mode.add(new Option(caption,value));
    ui.form.append(field('Application name',name),picker,button('Choose an executable…',()=>picker.click()));
    if(focus)ui.form.append(field('Pause breaks',mode));
    ui.finish(()=>{
      const exe=name.value.trim().split(/[\\/#]/).pop().toLowerCase();
      if(!exe)throw Error('Choose an application.');
      if(focus && /^gazeoff(?:[._-].*)?\.exe$/i.test(exe))throw Error('Choose a different application for deep focus.');
      if(state[kind].some(x=>(focus?x.exe:x)===exe))throw Error('This application is already listed.');
      state[kind].push(focus?{exe,fullscreen:mode.value==='fullscreen',when_open:mode.value==='open'}:exe);changed();
    },'Add');
  }
  function apps(kind, root) {
    for(const item of state[kind]){
      const focus=kind==='focus_apps',exe=focus?item.exe:item;
      const controls=row(root,exe,focus?(item.when_open?'Whenever open':item.fullscreen?'When in front and fullscreen':'When in front'):'');
      controls.append(button('Remove',()=>{state[kind]=state[kind].filter(x=>x!==item);changed();}));
    }
    root.append(button('Add app…',()=>appDialog(kind),'au-add'));
  }
  function pickShortcut(key) {
    const ui=dialog(actions[key]),capture=button('Press a shortcut',()=>capture.focus()),error=node('div','au-detail');
    let combo=state.shortcuts[key]||'';
    capture.textContent=combo||'Press a shortcut';capture.autofocus=true;
    capture.onkeydown=e=>{
      if(e.key==='Tab' || e.key==='Escape')return;
      e.preventDefault();e.stopPropagation();
      if(['Control','Shift','Alt','Meta'].includes(e.key))return;
      const keyName=e.code.startsWith('Key')?e.code.slice(3):e.code.startsWith('Digit')?e.code.slice(5):e.key.toUpperCase();
      const mods=[e.ctrlKey?'Ctrl':'',e.altKey?'Alt':'',e.shiftKey?'Shift':'',e.metaKey?'Win':''].filter(Boolean);
      if(!mods.length||!/^([A-Z0-9]|F([1-9]|1[0-9]|2[0-4]))$/.test(keyName)||keyName==='F12'){
        error.textContent='Use a modifier with a letter, number, or function key other than F12.';return;
      }
      combo=[...mods,keyName].join('+');capture.textContent=combo;error.textContent='';
    };
    ui.form.append(capture,error,button('Clear binding',()=>{combo='';capture.textContent='Unassigned';}));
    ui.finish(async()=>{await call('assign_shortcut',{action:key,combo});
      if(combo)state.shortcuts[key]=combo;else delete state.shortcuts[key];
      delete issues[key];redraw();
    });
  }
  function editTask(when) {
    const fieldName=when==='start'?'task_start':'task_end';
    const ui=dialog(when==='start'?'When a break starts':'When a break ends');
    const name=input('text',state[fieldName]||'');
    name.maxLength=260;name.placeholder='\\Health\\Stretch';
    ui.form.append(field('Existing Windows Task Scheduler task',name));
    ui.finish(async()=>{
      state[fieldName]=await call('assign_break_task',{when,task:name.value});
      redraw();
    });
  }
  function timingChoice(root,title,key,options){
    const choice=node('select'); choice.setAttribute('aria-label',title);
    for(const [value,label] of options)choice.add(new Option(label,value));
    choice.value=String(state.timing[key]);
    choice.onchange=()=>{state.timing[key]=typeof state.timing[key]==='number'?Number(choice.value):choice.value;changed();};
    row(root,title).append(choice);
  }
  function timingToggle(root,title,key){
    const el=input('checkbox','');el.setAttribute('aria-label',title);el.checked=state.timing[key];
    el.onchange=()=>{state.timing[key]=el.checked;changed();};
    row(root,title).append(el);
  }
  async function chooseCalendars(){
    const ui=dialog('Choose calendars'), selects=new Map(),old=state.outlook_folders;
    let folders=[];
    try{folders=await call('outlook_folders');}catch(err){ui.form.append(node('p','au-detail',String(err)));ui.finish(()=>{},'Close');return;}
    for(const f of folders){
      const [label,box]=checked(f.name,old?old.includes(f.id):f.is_default);ui.form.append(label);selects.set(f.id,box);
    }
    ui.finish(()=>{
      state.outlook_folders=(old||[]).filter(id=>!selects.has(id));
      for(const [id,box] of selects)if(box.checked)state.outlook_folders.push(id);
      changed();
    });
  }
  async function chooseMics(){
    const ui=dialog('Microphones for meeting detection'), selected=new Map(), old=state.timing.ignored_mics||[];
    let devices;
    try{devices=await call('input_devices');}catch(err){devices=[];ui.form.append(node('p','au-detail',String(err)));}
    if(!devices.length)ui.form.append(node('p','au-detail','No connected microphones available.'));
    for(const d of devices){
      const [label,box]=checked(d.name,!old.includes(d.id));ui.form.append(label);selected.set(d.id,box);
    }
    ui.finish(()=>{
      state.timing.ignored_mics=old.filter(id=>!selected.has(id));
      for(const [id,box] of selected)if(!box.checked)state.timing.ignored_mics.push(id);
      changed();
    });
  }
  function timingControls(){
    const t=state.timing; if(!t)return;
    timingToggle(groups.timing,'Enable longer breaks','long_enabled');
    const presets=row(groups.timing,'Break profiles','Apply a suggested schedule.');
    const configurations=[['Balanced',20,20,0,0],['Deep Focus',45,30,5,3],['Eye Care',15,15,3,4],['Wellness',25,45,5,2]];
    for(const [label,interval,length,long,every] of configurations){
      presets.append(button(label,()=>{
        settingsModel.interval_secs=interval*60;settingsModel.short_secs=length;
        t.long_enabled=long>0;if(long){settingsModel.long_secs=long*60;settingsModel.long_every=every;}
        changed();if(typeof window.show==='function')window.show();
      }));
    }
    timingChoice(groups.advance,'Visible for','advance_visible',[3,5,10,15,30,60].map(n=>[n,n+' seconds']));
    timingChoice(groups.advance,'Position','advance_position',[['top_left','Top left'],['top_center','Top center'],['top_right','Top right']]);
    timingToggle(groups.advance,'Allow skipping an upcoming break','advance_skip');
    if(t.advance_skip){
      const count=input('number',t.advance_skip_limit);count.min=0;count.max=99;
      count.setAttribute('aria-label','Advance skips per day');count.onchange=()=>{t.advance_skip_limit=Math.max(0,Math.min(99,Number(count.value)||0));changed();};
      row(groups.advance,'Advance skips per day','0 allows unlimited skips. Each advance skip deducts four points from your screen score.').append(count);
    }
    timingToggle(groups.meetings,'Detect microphone use','microphone');
    if(t.microphone)row(groups.meetings,'Monitored microphones').append(button('Choose microphones…',chooseMics));
    timingToggle(groups.meetings,'Detect camera use','camera');
    timingToggle(groups.pause,'Show an alert when I return','idle_return_alert');
    timingChoice(groups.pause,'Cooldown after high engagement','cooldown',[[0,'Off'],[60,'1 minute'],[120,'2 minutes'],[300,'5 minutes'],[600,'10 minutes']]);
    const details=node('details'), title=node('summary','','Activity detection alerts');details.append(title);
    for(const [key,label] of [['meeting','Meetings or calls'],['video','Video playback'],['game','Fullscreen games'],['capture','Screen recording or sharing'],['calendar','Calendar events'],['focus','Deep focus apps']]){
      const box=input('checkbox','');box.checked=(t.smart_alerts||[]).includes(key);
      box.onchange=()=>{t.smart_alerts=(t.smart_alerts||[]).filter(x=>x!==key);if(box.checked)t.smart_alerts.push(key);changed();};
      row(details,label).append(box);box.setAttribute('aria-label',label);
    }
    groups.pause.append(details);
    timingToggle(groups.pause,'Screen overtime alerts','overtime');
    if(t.overtime)timingToggle(groups.pause,'Show overtime alerts while timers are paused','overtime_while_paused');
    timingToggle(groups.hours,'Use work schedule','office_enabled');
    const hoursStart=document.getElementById('hours_start'), hoursEnd=document.getElementById('hours_end');
    for(const el of [hoursStart,hoursEnd]) {const legacy=el?.closest('.row');if(legacy)legacy.hidden=true;}
    if(!t.office_enabled)return;
    const periods=t.office_periods||Array.from({length:7},()=>[settingsModel.hours_start*60,settingsModel.hours_end*60]);
    const same=!t.office_by_day, mode=input('checkbox','');mode.checked=!same;
    mode.setAttribute('aria-label','Set hours per day');
    mode.onchange=()=>{t.office_by_day=mode.checked;t.office_periods=mode.checked?periods:periods.map(()=>[...periods[0]]);changed();};
    row(groups.hours,'Set hours per day').append(mode);
    const minutes=v=>v.split(':').reduce((h,m)=>h*60+Number(m),0);
    for(const i of (same?[0]:[0,1,2,3,4,5,6].filter(i=>settingsModel.days&(1<<i)))){
      const c=row(groups.hours,same?'Every active day':days[i]);
      const from=input('time',hhmm(periods[i][0]%1440)),to=input('time',hhmm(periods[i][1]%1440));
      from.setAttribute('aria-label','Start time');to.setAttribute('aria-label','End time');
      from.onchange=to.onchange=()=>{
        if(!from.value||!to.value)return;
        const next=[minutes(from.value),minutes(to.value)];
        t.office_periods=periods.map((p,day)=>same||day===i?[...next]:[...p]);changed();
      };
      c.append(from,node('span','','–'),to);
    }
  }

  function redraw() {
    const signature=JSON.stringify([state,issues,settingsModel?.days]);
    if(last===signature)return;
    last=signature;
    for(const body of Object.values(groups))body.replaceChildren();
    timingControls();
    for(const p of [...state.plans].sort((a,b)=>a.minute-b.minute)){
      const weekdays=p.days===127?'Every day':p.days===62?'Weekdays':p.days===65?'Weekends':days.filter((_,i)=>p.days&(1<<i)).join(', ');
      const detail=hhmm(p.minute)+' · '+p.duration/60+' min · '+weekdays+(p.enabled?'':' · Off');
      row(groups.plans,p.icon+' '+p.title,detail).append(button('Edit',()=>editPlan(p)));
    }
    groups.plans.append(button('Add planned break…',()=>editPlan(),'au-add'));
    row(groups.custom,'Take a custom break','Choose a duration and start now.').append(button('Start…',customBreak));
    apps('focus_apps',groups.focus);
    apps('meeting_exclusions',groups.meetings);
    const video=row(groups.video,'Include video playing in the background','Uses playback status from apps that report video to Windows.');
    const [videoLabel,background]=checked('Enabled',state.background_video);
    video.append(videoLabel);
    background.onchange=()=>{state.background_video=background.checked;changed();};
    if(state.video_exclusions){groups.video.append(node('p','au-detail','Exclude video editors or music apps from playback detection.'));apps('video_exclusions',groups.video);}
    const calendar=row(groups.calendar,'Events in classic Outlook','Pause during Busy and Out of Office events in the calendars you select.');
    const [calLabel,calOn]=checked('Enabled',state.outlook_calendar);
    calendar.append(calLabel);
    calOn.onchange=()=>{state.outlook_calendar=calOn.checked;changed();};
    if(state.outlook_calendar){
      row(groups.calendar,'Calendars',state.outlook_folders?state.outlook_folders.length+' selected':'Default calendar').append(button('Choose calendars…',chooseCalendars));
      const accepted=row(groups.calendar,'Only pause for accepted invitations');
      const [acceptedLabel,acceptedBox]=checked('Enabled',state.outlook_accepted_only);accepted.append(acceptedLabel);
      acceptedBox.onchange=()=>{state.outlook_accepted_only=acceptedBox.checked;changed();};
      const allday=row(groups.calendar,'Include all-day events','');
      const [allLabel,allBox]=checked('Enabled',state.outlook_all_day);
      allday.append(allLabel);
      allBox.onchange=()=>{state.outlook_all_day=allBox.checked;changed();};
      const status=node('div','au-detail','Checking Outlook…');
      status.id='automation-calendar-status';status.setAttribute('role','status');groups.calendar.append(status);
      updateCalendarStatus();
    }
    const controls=row(groups.capture,'Screen recording or sharing','Detect capture sessions reported by Windows.');
    const [label,box]=checked('Enabled',state.pause_recording);
    controls.append(label);
    box.onchange=()=>{state.pause_recording=box.checked;changed();};
    if(state.pause_recording)apps('recording_exclusions',groups.capture);
    for(const [id,title] of Object.entries(actions))row(groups.keys,title,issues[id]||'')
      .append(button(state.shortcuts[id]||'Set shortcut…',()=>pickShortcut(id),'au-shortcut'));
    for(const [when,label] of [['start','When a break starts'],['end','When a break ends']]){
      const value=state['task_'+when];
      row(groups.tasks,label,value||'No task selected').append(button(value?'Edit…':'Choose task…',()=>editTask(when)));
    }
    const cli=node('details'),summary=node('summary','','Command-line controls');
    const example=node('code','','& ".\\GazeOff.exe" --status | ConvertFrom-Json');
    cli.append(summary,node('p','au-detail','Run these PowerShell commands beside the executable while GazeOff is open.'),example,
      node('p','au-detail','Use --break-seconds 20 "Rest your eyes" for a custom break, --pause-seconds 90 to pause, or --postpone-seconds 30 to delay. Use --restart to reset the cycle. --stats accepts YYYY-MM-DD. See --help for every command.'));
    groups.tasks.append(cli);
  }
  window.GazeAutomation={show(settings,push){
    if(!settings?.automation)return;
    state=settings.automation;settingsModel=settings;persist=push;
    if(!initialized){
      Object.assign(groups,{
        timing:group('schedule','Break timing'),advance:group('general','Upcoming break alert options'),
        hours:group('general','Work schedule'),pause:group('pause','After a pause'),
        plans:group('schedule','Planned breaks'), custom:group('schedule','On-demand breaks'),
        focus:group('pause','Deep focus apps'),meetings:group('pause','Meeting detection and app exclusions'),
        capture:group('pause','Screen capture'),video:group('pause','Video playback'),calendar:group('pause','Calendar events'),
        keys:group('general','Global keyboard shortcuts'),tasks:group('general','Automations'),
      });initialized=true;
      call('shortcut_issues').then(value=>{issues=value;redraw();}).catch(()=>{});
      setInterval(()=>{if(!document.hidden && state.outlook_calendar)updateCalendarStatus();},5000);
    }
    redraw();
  }};
  async function updateCalendarStatus(){
    const status=document.getElementById('automation-calendar-status');if(!status)return;
    try {
      const result=await call('outlook_status');
      status.textContent=({connected:'Connected to classic Outlook.',closed:'Open classic Outlook to connect its calendar.',unavailable:'The default Outlook calendar is unavailable.'})[result]||'Checking Outlook…';
    } catch {status.textContent='The default Outlook calendar is unavailable.';}
  }
})();
