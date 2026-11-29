// A continuous particle field drawn at the WebView's physical pixel density.
// Static seeds keep the cloud in place between countdown ticks.
window.breakSky = (() => {
  const canvas = document.getElementById('cosmos');
  const still = document.getElementById('cosmosStill');
  const motion = matchMedia('(prefers-reduced-motion: reduce)');
  let gl, program, count, mode = '', frame = 0, last = 0, origin = 0, unavailable = false;
  const locations = {};
  const styles = ['vortex', 'nebula', 'galaxy'];
  function init() {
    gl = canvas.getContext('webgl', {alpha:true, antialias:false, depth:false, premultipliedAlpha:false});
    if (!gl) return false;
    const vertex = `
      attribute vec4 seed;
      attribute vec2 grain;
      uniform vec2 viewport;
      uniform float seconds, density, style;
      varying vec3 tint;
      varying float strength;
      void main() {
        float t = seed.x;
        float theta = 0.025 + pow(t,.82)*4.6 + (seed.w>.5 ? 3.14159 : 0.);
        float radius = .14 + t*t*.60;
        float gold=smoothstep(.69,.87,t);
        if (style < .5) {
          float arm=seed.w<.333 ? -2.48 : (seed.w<.667 ? .13 : 1.39);
          float curl=seed.w<.333 ? 2.08 : (seed.w<.667 ? 1.70 : 1.48);
          theta=arm+t*curl;radius=.18+t*.65;
          gold=smoothstep(-.28,.52,-cos(t*12.8-.65));
        } else if(style < 1.5){
          theta=2.55+5.65*pow(t,.73);radius=.13+.55*t*t;
          gold=1.-smoothstep(.21,.34,t)+smoothstep(.70,.88,t);
        }
        float strand=floor(grain.y*17.);
        float filament=sin(t*59.+strand*2.2+seconds*.38)*.44+sin(t*91.+strand*.71-seconds*.21)*.27+sin(t*21.+strand*.91)*.29;
        theta+=.018*sin(t*12.+seconds*.19)+.032*filament;
        float width=.005+.023*t+.012*t*t;
        if(style<.5)width*=1.38;
        radius+=width*(seed.y+1.78*filament);
        float halo=step(.88,grain.x);
        radius+=halo*seed.z*width*1.55;
        vec2 p=vec2(cos(theta),-sin(theta))*radius;
        p+=vec2(seed.z,seed.y)*(.0007+grain.x*.0028);
        if(style>.5&&style<1.5){p.x*=.88;p.y-=.032;}
        p.x *= viewport.y/viewport.x;
        gl_Position=vec4(p*2.,0.,1.);
        gl_PointSize=density*mix(.95+pow(grain.y,4.)*7.8,24.+grain.y*142.,halo);
        tint=mix(vec3(.98,.067,.87),vec3(1.,.65,.038),clamp(gold+filament*.16,0.,1.));
        tint=mix(tint,vec3(1.,.91,.82),pow(grain.y,12.)*.75);
        tint=mix(tint,mix(vec3(.80,.13,.33),vec3(.93,.47,.06),.50+.50*gold),halo*.34);
        float knots=.5+.5*sin(t*143.+2.65*seed.y+3.4*sin(t*57.+1.8*seed.y)+seconds*.25);
        float pulse=(.39+1.25*pow(knots,3.))*(.48+.60*pow(.5+.5*sin(t*93.+strand*.39+seconds*.30),2.));
        float taper=pow(smoothstep(.005,.45,t),1.35)*(.60+t*.55);
        strength=taper*mix((.34+.89*grain.y)*pulse,.008+.011*grain.y,halo);
      }`;
    const fragment = `
      precision mediump float;
      varying vec3 tint; varying float strength;
      void main(){
        vec2 p = gl_PointCoord*2.-1.;
        float r = dot(p,p);
        if(r>=1.)discard;
        gl_FragColor=vec4(tint,strength*exp(-3.*r)*(1.-r));
      }`;
    function compile(type, source) {
      const shader = gl.createShader(type);
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader));
      return shader;
    }
    program=gl.createProgram();
    const vs=compile(gl.VERTEX_SHADER,vertex), fs=compile(gl.FRAGMENT_SHADER,fragment);
    gl.attachShader(program,vs); gl.attachShader(program,fs); gl.linkProgram(program);
    gl.deleteShader(vs); gl.deleteShader(fs);
    if(!gl.getProgramParameter(program,gl.LINK_STATUS)) return false;
    gl.useProgram(program);
    let rng=429068;
    const rand=()=>{rng=(Math.imul(1664525,rng)+1013904223)>>>0;return (rng+1)/4294967297;};
    const gaussian=()=>Math.sqrt(-2*Math.log(rand()))*Math.cos(2*Math.PI*rand());
    count=56000;
    const vertices=new Float32Array(count*6);
    for(let i=0;i<count;i++){
      vertices.set([rand(),gaussian(),gaussian(),rand(),rand(),rand()],i*6);
    }
    gl.bindBuffer(gl.ARRAY_BUFFER,gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER,vertices,gl.STATIC_DRAW);
    for(const [name,components,offset] of [['seed',4,0],['grain',2,16]]){
      const a=gl.getAttribLocation(program,name);
      gl.enableVertexAttribArray(a);gl.vertexAttribPointer(a,components,gl.FLOAT,false,24,offset);
    }
    for(const name of ['viewport','seconds','density','style']) locations[name]=gl.getUniformLocation(program,name);
    gl.enable(gl.BLEND); gl.blendFuncSeparate(gl.SRC_ALPHA,gl.ONE,gl.ONE,gl.ONE);
    return true;
  }
  function draw(time) {
    frame=0;
    if(!mode || document.hidden) return;
    if(!motion.matches) frame=requestAnimationFrame(draw);
    if(time-last<31 && last!==0) return;
    last=time;
    const dpr=Math.min(devicePixelRatio,2,4096/Math.max(innerWidth,innerHeight));
    const width=Math.max(1,Math.round(innerWidth*dpr)),height=Math.max(1,Math.round(innerHeight*dpr));
    if(canvas.width!==width||canvas.height!==height){canvas.width=width;canvas.height=height;}
    gl.viewport(0,0,width,height);
    const base=mode==='vortex'?[.045,.018,.026]:[.074,.029,.030];
    gl.clearColor(...base,1);gl.clear(gl.COLOR_BUFFER_BIT);
    gl.uniform2f(locations.viewport,width,height);
    gl.uniform1f(locations.seconds,motion.matches ? 0 : (time-origin)*.001);
    gl.uniform1f(locations.style,styles.indexOf(mode));
    gl.uniform1f(locations.density,dpr*Math.max(.7,Math.min(2.5,innerHeight/700)));
    gl.drawArrays(gl.POINTS,0,count);
  }
  function refresh() {
    cancelAnimationFrame(frame);last=0;
    canvas.hidden=!mode||unavailable;
    still.hidden=!mode||!unavailable;
    still.style.backgroundImage=still.hidden?'none':'url("assets/materials/'+mode+'.webp")';
    if(mode&&gl&&!unavailable)draw(performance.now());
  }
  function set(name){
    const next=styles.includes(name)?name:'';
    if(next===mode)return;
    mode=next;origin=performance.now();
    if(mode&&!program&&!unavailable){try{unavailable=!init();}catch{unavailable=true;}}
    refresh();
  }
  canvas.addEventListener('webglcontextlost',e=>{e.preventDefault();unavailable=true;refresh();});
  canvas.addEventListener('webglcontextrestored',()=>{program=null;unavailable=false;const previous=mode;mode='';set(previous);});
  document.addEventListener('visibilitychange',refresh);
  motion.addEventListener('change',refresh);addEventListener('resize',refresh);
  return {set};
})();
