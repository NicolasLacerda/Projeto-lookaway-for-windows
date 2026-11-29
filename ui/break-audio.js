(() => {
  const invoke = (...args) => window.__TAURI__.core.invoke(...args);
  const choices = ['original','bell','bubbles','flute','harp','piano','twinkle','whoosh'];
  async function play(file, volume, fallback = 'original') {
    let source;
    if (file.startsWith('custom:')) {
      const slot = file.slice(7);
      const sample = await invoke('read_break_audio', {slot, withData:true});
      source = sample ? 'data:' + sample.mime + ';base64,' + sample.data : 'assets/sounds/' + fallback + '-' + slot + '.mp3';
    } else {
      source = 'assets/sounds/' + file;
    }
    const player = new Audio(source);
    player.volume = Math.max(0, Math.min(1, (volume ?? 50) / 100));
    await player.play();
  }
  let prefs, save;
  function wire(slot) {
    const host = document.querySelector('[data-audio-slot="' + slot + '"]');
    const select = host.querySelector('select'), pick = host.querySelector('input'), status = host.querySelector('[role=status]');
    const capital = v => v[0].toUpperCase()+v.slice(1);
    for (const name of choices) select.add(new Option(capital(name),name));
    const custom = new Option('Custom audio','custom');
    select.add(custom);
    const paint = name => {
      custom.disabled = !name;
      custom.textContent = name || 'Custom audio';
      select.value = prefs.break_audio[slot] || '';
    };
    let name = '', revision = 0;
    invoke('read_break_audio',{slot,withData:false}).then(sample=>{
      if (revision === 0) { name=sample?.name || ''; paint(name); }
    }).catch(err=>{status.textContent=String(err);});
    select.onchange=()=>{prefs.break_audio[slot]=select.value;save();};
    host.querySelector('.audio-preview').onclick=async()=>{
      const mode=select.value;
      const file=mode==='custom' ? 'custom:'+slot : (mode || prefs.sound_pair)+'-'+slot+'.mp3';
      try { await play(file,prefs.volume_break,prefs.sound_pair); status.textContent=''; }
      catch(err){status.textContent=String(err);}
    };
    host.querySelector('.audio-import').onclick=()=>pick.click();
    pick.onchange=async()=>{
      const file=pick.files[0]; if(!file)return;
      const id=++revision;
      try {
        if(file.size > 8*1024*1024)throw Error('Choose a file up to 8 MB.');
        const context=new AudioContext();
        try { await context.decodeAudioData(await file.arrayBuffer()); }
        finally { await context.close(); }
        const url=await new Promise((resolve,reject)=>{
          const reader=new FileReader(); reader.onload=()=>resolve(reader.result);reader.onerror=()=>reject(reader.error);reader.readAsDataURL(file);
        });
        if (id!==revision)return;
        const imported=await invoke('import_break_audio',{slot,name:file.name,data:url.split(',')[1]});
        if (id!==revision)return;
        name=imported;prefs.break_audio[slot]='custom';paint(name);save();status.textContent='';
      } catch(err){status.textContent='Could not import this sound. '+String(err);}
      finally {pick.value='';}
    };
    return ()=>paint(name);
  }
  let painters;
  window.BreakAudio={play,settings(s,push){
    if (!s.break_audio) return;
    prefs=s;save=push;
    painters??=['start','end'].map(wire);
    for(const paint of painters)paint();
  }};
})();
