// A deterministic ambient scene at the panel's physical resolution. Drawing depends
// only on the chosen scene, elapsed time and viewport, so reduced motion keeps a still.
window.breakAmbient=(()=>{
  const canvas=document.getElementById('ambient'), ctx=canvas.getContext('2d');
  const reduced=matchMedia('(prefers-reduced-motion: reduce)');
  const tau=Math.PI*2, frac=x=>x-Math.floor(x);
  let seed=341618305;const random=()=>((seed=(Math.imul(1664525,seed)+1013904223)>>>0)+.5)/4294967296;
  const stars=Array.from({length:400},()=>[random(),random(),random(),random()]);
  const themes={
    hyperspace:['#050921','#16204a','#87b5ff'],starfield:['#050817','#142344','#dbe9ff'],'star-trails':['#080e22','#16183a','#93addd'],starscape:['#172337','#5b4d6e','#e6d3bb'],
    aurora:['#071e31','#123947','#63efbc'],rays:['#071e32','#184757','#a0dba7'],'plasma-marble':['#11102a','#653373','#e78cbd'],
    'plasma-ghost':['#12132c','#3d3b7a','#9de0fa'],'stacked-waves':['#251c3e','#88609a','#f5adba'],'gentle-glow':['#19192e','#865980','#eba1a1'],
    'glow-dots':['#141a34','#3e4264','#c9aadf'],'silk-curtain':['#1b122b','#693453','#f199ac'],slipstream:['#08142b','#263968','#93a8ef'],
    fireflies:['#061b20','#0e393a','#ecf7a0'],topography:['#142735','#23434c','#a9cdc1']
  };
  let current='',origin=0,last=-1000,frame=0;
  function glow(x,y,r,color,alpha){
    const gradient=ctx.createRadialGradient(x,y,0,x,y,r);gradient.addColorStop(0,color);gradient.addColorStop(1,color+'00');
    ctx.globalAlpha=alpha;ctx.fillStyle=gradient;ctx.fillRect(x-r,y-r,r*2,r*2);ctx.globalAlpha=1;
  }
  function night(mode,w,h,t,c){
    const size=Math.max(w,h);
    if(mode==='starscape')glow(w*.5,h*1.15,size*.71,c[2],.38);
    for(const [x,y,z,phase] of stars){
      const a=phase*tau,depth=frac(z+t*(mode==='hyperspace'?.10:.022)), r=.018+depth*depth*.77;
      let px=x*w,py=y*h;
      ctx.globalAlpha=.3+.68*z;
      ctx.beginPath();
      if(mode==='hyperspace'){
        const cx=w*.5,cy=h*.46;ctx.moveTo(cx+Math.cos(a)*r*size,cy+Math.sin(a)*r*size);
        ctx.lineTo(cx+Math.cos(a)*(r+.001+depth**4*.045)*size,cy+Math.sin(a)*(r+.001+depth**4*.045)*size);
        ctx.lineWidth=.25+depth*1.35;ctx.strokeStyle=c[2];ctx.stroke();
      }else if(mode==='star-trails'){
        const start=a+t*.018;ctx.arc(w*.31,h*.62,size*(.018+x*.95),start,start+.009+z*.10);
        ctx.lineWidth=.35+z*1.1;ctx.strokeStyle=c[2];ctx.stroke();
      }else{
        const drift=mode==='starfield'?.004:.0006;
        px=frac(x+t*drift*(.2+z))*w;py=frac(y+t*drift*.3*(.2+z))*h;
        ctx.globalAlpha=.30+.65*(.6+.4*Math.sin(t*.7+phase*36))*z;
        ctx.fillStyle=z>.92?'#fff6dc':c[2];ctx.arc(px,py,.38+z*z*1.45,0,tau);ctx.fill();
      }
    }
    ctx.globalAlpha=1;
    if(mode==='starscape'){
      for(let k=0;k<3;k++){
        ctx.beginPath();ctx.moveTo(0,h);for(let i=0;i<=130;i++){
          const x=i/130,y=.74+.065*k+.027*Math.sin(x*14+k*2)+.018*Math.sin(x*37+k)+.009*Math.cos(x*71+k);
          ctx.lineTo(x*w,y*h);
        }
        ctx.lineTo(w,h);ctx.closePath();ctx.fillStyle=['#49435c','#302f47','#25263a'][k];ctx.fill();
      }
    }
  }
  function lights(mode,w,h,t,c){
    const size=Math.max(w,h);
    if(mode==='gentle-glow'){
      for(let i=0;i<6;i++)glow(w*(.5+.54*Math.sin(i*2.7+t*.09)),h*(.5+.52*Math.cos(i*1.8+t*.075)),size*(.34+.1*Math.sin(i)),i%2?c[2]:c[1],.42);
      return;
    }
    if(mode==='rays'){
      ctx.save();ctx.translate(w*.23,-h*.24);ctx.rotate(-.15+.055*Math.sin(t*.09));
      for(let i=0;i<23;i++){
        const a=(i-9)*.047+.013*Math.sin(i*4+t*.11),r=size*1.5;
        const g=ctx.createLinearGradient(0,0,0,r);g.addColorStop(0,c[2]+'50');g.addColorStop(1,c[2]+'00');
        ctx.beginPath();ctx.moveTo(0,0);ctx.lineTo(Math.sin(a)*r,Math.cos(a)*r);ctx.lineTo(Math.sin(a+.016)*r,Math.cos(a+.016)*r);ctx.fillStyle=g;ctx.fill();
      }ctx.restore();return;
    }
    for(let i=0;i<(mode==='fireflies'?92:55);i++){
      const [x,y,z,p]=stars[i],px=(x+.025*Math.sin(t*.21+z*8))*w, py=frac(y-.012*t*z+.018*Math.sin(t*.3+p*9))*h;
      const r=mode==='fireflies'?1.3+2.4*z:2.8+12*z*z;const a=.42+.38*Math.sin(t*.64+p*30);
      glow(px,py,r*4,c[2],a*.50);
      ctx.globalAlpha=a;ctx.beginPath();ctx.arc(px,py,r,0,tau);ctx.fillStyle=c[2];ctx.fill();ctx.globalAlpha=1;
    }
  }
  function lines(mode,w,h,t,c){
    if(mode==='topography'){
      const cx=w*.45,cy=h*.53,edge=Math.max(w,h)*.008;
      ctx.lineWidth=Math.max(.8,w/1350);ctx.strokeStyle=c[2];
      for(let i=3;i<97;i++){
        ctx.globalAlpha=i%6===0?.62:.32;ctx.beginPath();
        for(let k=0;k<=156;k++){
          const a=k*tau/156;
          const r=i*edge*(1+.13*Math.sin(3*a+t*.07)+.1*Math.cos(5*a+i*.02)+.06*Math.sin(2*a-i*.04-t*.05));
          const x=cx+Math.cos(a)*r*1.35,y=cy+Math.sin(a)*r;
          if(k===0)ctx.moveTo(x,y);else ctx.lineTo(x,y);
        }ctx.closePath();ctx.stroke();
      }ctx.globalAlpha=1;return;
    }
    const n=mode==='stacked-waves'?22:mode==='aurora'?85:115;
    for(let i=0;i<n;i++){
      const k=i/(n-1),speed=t*.11;
      ctx.beginPath();
      for(let j=0;j<=125;j++){
        const x=j/125;
        let y;
        if(mode==='aurora')y=.25+.24*k+.13*Math.sin(x*4+speed)+.055*Math.sin(x*10-2*k+speed*.5) + k*k*.06*Math.sin(x*24+speed);
        else if(mode==='silk-curtain')y=.48+.43*(k-.5)+.20*Math.sin(x*9+speed+k*3)+.14*Math.sin(x*18+k*4-speed);
        else if(mode==='plasma-marble')y=.46+.63*(k-.5)+.15*Math.sin(x*7+k*5+speed)+.07*Math.sin(x*16+8*k+Math.sin(x*5-speed)*3);
        else if(mode==='plasma-ghost')y=.47+.18*Math.sin(k*tau+x*7-speed)+.18*Math.sin(x*4+k*3+speed)+.08*Math.cos(k*10-x*12);
        else if(mode==='slipstream')y=.58+(k-.5)*(.17+.74*x*x)-.24*x+.12*Math.sin(x*7-2*k+speed);
        else y=.32+.033*i+.090*Math.sin(x*5+k*6+speed)+.030*Math.sin(x*11-speed+k*2);
        if(j===0)ctx.moveTo(x*w,y*h);else ctx.lineTo(x*w,y*h);
      }
      if(mode==='stacked-waves'){
        ctx.lineTo(w,h);ctx.lineTo(0,h);ctx.closePath();
        ctx.fillStyle='hsl('+(282+k*43)+' '+(28+k*15)+'% '+(28+22*(1-k))+'%)';ctx.fill();
      }else{
        let alpha=.14+.21*(.5+.5*Math.sin(k*12+speed));
        if(mode==='aurora')alpha=.055+.22*(1-k)**2;
        ctx.strokeStyle=k<.5?c[2]:c[1];ctx.globalAlpha=alpha;ctx.lineWidth=h*(mode==='aurora'?.014:.0026)+.55;ctx.stroke();ctx.globalAlpha=1;
      }
    }
  }
  function draw(ms){
    frame=0;if(!current||document.hidden)return;
    if(!reduced.matches)frame=requestAnimationFrame(draw);
    if(ms-last<40)return;last=ms;
    const dpr=Math.min(devicePixelRatio,2,5120/Math.max(innerWidth,innerHeight));
    const w=innerWidth,h=innerHeight;
    if(canvas.width!==Math.round(w*dpr)||canvas.height!==Math.round(h*dpr)){canvas.width=Math.round(w*dpr);canvas.height=Math.round(h*dpr);}
    ctx.setTransform(dpr,0,0,dpr,0,0);
    const c=themes[current],t=reduced.matches?0:(ms-origin)*.001;
    const bg=ctx.createLinearGradient(w*.05,0,w*.80,h);bg.addColorStop(0,c[0]);bg.addColorStop(1,c[1]);ctx.fillStyle=bg;ctx.fillRect(0,0,w,h);
    if(['hyperspace','starfield','star-trails','starscape'].includes(current))night(current,w,h,t,c);
    else if(['rays','gentle-glow','glow-dots','fireflies'].includes(current))lights(current,w,h,t,c);
    else lines(current,w,h,t,c);
  }
  function refresh(){cancelAnimationFrame(frame);last=-1000;if(current)draw(performance.now());}
  function set(name){const next=Object.hasOwn(themes,name)?name:'';if(current===next)return;current=next;origin=performance.now();canvas.hidden=!current;refresh();}
  reduced.addEventListener('change',refresh);document.addEventListener('visibilitychange',refresh);addEventListener('resize',refresh);
  return {set};
})();
