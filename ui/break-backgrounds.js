window.breakBackgrounds=(()=>{
  const animations={
    hyperspace:'Hyperspace',starfield:'Starfield','star-trails':'Star Trails',starscape:'Starscape',aurora:'Aurora',rays:'Rays',
    'plasma-marble':'Plasma Marble','plasma-ghost':'Plasma Ghost','stacked-waves':'Stacked Waves','gentle-glow':'Gentle Glow',
    'glow-dots':'Glow Dots','silk-curtain':'Silk Curtain',slipstream:'Slipstream',fireflies:'Fireflies',topography:'Topography',
    vortex:'Vortex',nebula:'Nebula',galaxy:'Galaxy'
  };
  const palettes=[
    ['#fc3090','#d89cf0','#18e4cc'],['#b4e418','#cc840c','#d81818'],['#fc7848','#d830a8','#903cfc'],
    ['#48b4f0','#e4d8fc','#e424c0'],['#48b4fc','#f0a8b4','#d83054'],['#c02460','#6c6ccc','#ccd8e4'],
    ['#0cb4d8','#a8cc6c','#e43c0c'],['#d8cce4','#7854cc','#a8243c'],['#54c0f0','#fc78cc','#fc3024'],
    ['#fccc90','#d86090','#fc6048'],['#c05490','#c090cc','#f0d8fc'],['#c0f078','#d89018','#f03030'],
    ['#603cf0','#fc3048','#f0cc3c'],['#6048e4','#2490fc','#18d8f0'],['#fc6c84','#cc9cd8','#3c84f0'],
    ['#54b4fc','#842490','#fc1848'],['#d81854','#0030e4','#78ccfc'],['#fccc9c','#fc9c6c','#fc540c'],
    ['#f0b4b4','#3cccfc','#1878d8'],['#30a8fc','#d8ccd8','#f09048'],['#a8f018','#b4d89c','#3c78e4'],
    ['#6cccf0','#3c9ce4','#3c54d8'],['#30ccfc','#60a8f0','#846cf0'],['#5418a8','#fc3048','#ffd89c'],
    ['#fcd890','#fc786c','#d848c0'],['#189ce4','#6084f0','#c078fc'],['#ffa818','#ff600c','#ff2430'],
    ['#4884f0','#9cb4fc','#9cb4a8'],['#0cc0fc','#606ccc','#d89c90'],['#18a8f0','#786cf0','#cc84e4']
  ];
  const skies=[[5,'#080d22','#263347','#5f7289'],[8,'#182c4d','#a57d8b','#e2ae9a'],[11,'#244763','#6d91b2','#accbd4'],
    [16,'#234267','#7f9db6','#b8c7ca'],[19,'#384064','#c1847b','#efb082'],[22,'#27243e','#84576f','#c99186'],[24,'#0d1021','#323751','#626280']];
  function background(a) {
    let stops=palettes[Number(a.gradient)-1];
    if(a.gradient==='custom'){
      const start=/^#[a-f0-9]{6}$/i.test(a.gradient_start)?a.gradient_start:'#46328b';
      const end=/^#[a-f0-9]{6}$/i.test(a.gradient_end)?a.gradient_end:'#fa8985';
      return 'linear-gradient(135deg,'+start+','+end+')';
    }
    if(!stops)stops=skies.find(([h])=>new Date().getHours()<h).slice(1);
    return 'radial-gradient(ellipse 75% 83% at 9% 100%,'+stops[2]+',transparent 85%),linear-gradient(150deg,'+stops[0]+','+stops[1]+')';
  }
  return {animations,palettes,background};
})();
