window.activitySettings=(()=>{
  let model,commit,mounted=false;
  const $=id=>document.getElementById(id);
  function mount(){
    const parent=$('alerts');if(!parent)return;
    const block=document.createElement('div');block.id='desktopActivitySettings';
    block.innerHTML=`
      <div class="group-title" style="margin-top:32px">Desktop activity <button type="button" class="preview-btn" id="previewDesktopActivity">Show preview</button></div>
      <label class="row"><span class="label">Floating countdown<span class="hint" style="display:block">Shows your timer on the unlocked Windows desktop.</span></span><span class="switch"><input id="desktopActivityEnabled" type="checkbox"><span class="knob"></span></span></label>
      <label class="row"><span class="label">Show countdown</span><select id="desktopActivityVisibility"><option value="always">During work and breaks</option><option value="breaks">During breaks only</option></select></label>
      <label class="row"><span class="label">Position on primary display</span><select id="desktopActivityCorner">
        <option value="top_left">Top left</option><option value="top_center">Top center</option><option value="top_right">Top right</option>
        <option value="bottom_left">Bottom left</option><option value="bottom_center">Bottom center</option><option value="bottom_right">Bottom right</option>
      </select></label>`;
    parent.append(block);
    $('desktopActivityEnabled').onchange=e=>{model.activity.enabled=e.target.checked;commit();};
    $('desktopActivityVisibility').onchange=e=>{model.activity.visibility=e.target.value;commit();};
    $('desktopActivityCorner').onchange=e=>{model.activity.corner=e.target.value;commit();};
    $('previewDesktopActivity').onclick=()=>window.__TAURI__.core.invoke('preview_desktop_activity',{corner:model.activity.corner});
    window.__TAURI__?.event?.listen('desktop-activity-disabled',()=>{
      if(model?.activity){model.activity.enabled=false;$('desktopActivityEnabled').checked=false;}
    });
    mounted=true;
  }
  function show(s,save){
    model=s;commit=save;
    if(!mounted)mount();
    if(!mounted)return;
    model.activity??={enabled:false,visibility:'always',corner:'top_right'};
    $('desktopActivityEnabled').checked=model.activity.enabled;
    $('desktopActivityVisibility').value=model.activity.visibility;
    $('desktopActivityCorner').value=model.activity.corner;
  }
  return {show};
})();
