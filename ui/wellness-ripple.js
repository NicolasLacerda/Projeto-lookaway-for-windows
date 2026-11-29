// Refract a local desktop sample along the wave front. Geometry stays in CSS
// pixels; the drawing buffer and the sampled desktop use the monitor's pixels.
window.WellnessRipple = (() => {
  let renderer, animation, revision = 0;
  function init() {
    const canvas=document.createElement('canvas');
    canvas.className='ripple-surface';
    const gl=canvas.getContext('webgl2',{alpha:true,antialias:false,premultipliedAlpha:false,depth:false,stencil:false});
    if(!gl)return null;
    function shader(type,source) {
      const result=gl.createShader(type);gl.shaderSource(result,source);gl.compileShader(result);
      if(!gl.getShaderParameter(result,gl.COMPILE_STATUS))return null;
      return result;
    }
    const vertex=shader(gl.VERTEX_SHADER,`#version 300 es
    void main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(p*2.-1.,0.,1.);}`);
    const fragment=shader(gl.FRAGMENT_SHADER,`#version 300 es
      precision highp float;
      uniform sampler2D scene;
      uniform vec2 size;
      uniform float dpr;
      uniform float time;
      uniform vec4 bounds[7];
      uniform vec4 lenses[7];
      uniform int count;
      out vec4 color;
      // Signed distance to a capsule with a circular or rectangular middle.
      float capsule(vec2 local,vec2 halfsize,out vec2 normal) {
        float radius=min(halfsize.x,halfsize.y);
        vec2 q=abs(local)-max(halfsize-radius,vec2(0.));
        vec2 outside=max(q,vec2(0.));
        normal=length(outside)>.01 ? normalize(outside)*sign(local)
          : (q.x>q.y ? vec2(sign(local.x),0.) : vec2(0.,sign(local.y)));
        return length(outside)+min(max(q.x,q.y),0.)-radius;
      }
      void main(){
        vec2 p=vec2(gl_FragCoord.x/dpr,size.y-gl_FragCoord.y/dpr);
        float opacity=0., dispersion=0.; vec2 shift=vec2(0.);
        for(int i=0;i<7;i++){
          if(i>=count)break;
          vec2 normal; float r=min(bounds[i].z,bounds[i].w);
          float dist=capsule(p-bounds[i].xy,bounds[i].zw,normal);
          float front=mix(-.36*r,1.12*r,1.-pow(1.-time,1.65));
          float width=max(1.1,.082*r);
          float t=(dist-front)/width, second=(dist-front+.32*r)/width;
          float crest=exp(-t*t*.48), wake=exp(-second*second*.48)*smoothstep(.10,.31,time);
          float fade=smoothstep(0.,.08,time)*(1.-smoothstep(.52,1.,time));
          float wave=max(crest,.77*wake)*fade;
          if(wave>opacity){
            shift=normal*r*.15*(sin(t*1.12)*crest+.72*sin(second*1.12)*wake)*fade;
            opacity=wave; dispersion=.24;
          }
          vec4 lens=lenses[i];
          float lr=min(lens.z,lens.w);
          if(lr<2.)continue;
          float inner=capsule(p-lens.xy,lens.zw,normal);
          float depth=clamp(-inner/lr,0.,1.);
          float rim=(1.-smoothstep(.05,.70,depth))*smoothstep(.0,.085,depth);
          float bend=rim*(1.-smoothstep(.70,1.,time));
          if(bend>opacity) {
            shift=-normal*lr*(.12+.34*depth)*bend;
            opacity=bend; dispersion=.32;
          }
        }
        if(opacity<.008){color=vec4(0.);return;}
        vec2 uv=p/size, off=shift/size;
        color=vec4(texture(scene,uv+off*(1.+dispersion)).r,texture(scene,uv+off).g,
                   texture(scene,uv+off*(1.-dispersion)).b,opacity);
      }`);
    if(!vertex || !fragment)return null;
    const program=gl.createProgram();gl.attachShader(program,vertex);gl.attachShader(program,fragment);gl.linkProgram(program);
    gl.deleteShader(vertex);gl.deleteShader(fragment);
    if(!gl.getProgramParameter(program,gl.LINK_STATUS))return null;
    gl.useProgram(program);
    const loc={};for(const key of ['scene','size','dpr','time','bounds[0]','count'])loc[key]=gl.getUniformLocation(program,key);
    document.body.prepend(canvas);
    return {canvas,gl,loc,texture:null};
  }
  function stop() {
    revision++;cancelAnimationFrame(animation);
    if(!renderer)return;
    renderer.canvas.hidden=true;
    if(renderer.texture){renderer.gl.deleteTexture(renderer.texture);renderer.texture=null;}
  }
  async function start(url, slots) {
    stop();
    if(!url || !slots.length || matchMedia('(prefers-reduced-motion: reduce)').matches)return;
    const ticket=revision;
    renderer ||= init();if(!renderer)return;
    const img=new Image();img.src=url;
    try{await img.decode();}catch{return;}
    if(ticket!==revision)return;
    const {gl,loc,canvas}=renderer;
    const width=innerWidth,height=innerHeight,dpr=devicePixelRatio||1;
    canvas.width=Math.round(width*dpr);canvas.height=Math.round(height*dpr);canvas.hidden=false;
    gl.viewport(0,0,canvas.width,canvas.height);
    const tex=gl.createTexture();renderer.texture=tex;
    gl.activeTexture(gl.TEXTURE0);gl.bindTexture(gl.TEXTURE_2D,tex);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
    gl.texImage2D(gl.TEXTURE_2D,0,gl.RGB,gl.RGB,gl.UNSIGNED_BYTE,img);
    img.removeAttribute('src');
    document.querySelector('#pill')?.classList.add('has-wave-sample');
    const surfaces=slots.slice(0,7).map(slot=>slot.querySelector('.reminder-track,.capsule-skin')||slot);
    const boxes=[];
    for(const el of slots.slice(0,7)){
      const box=el.getBoundingClientRect();
      boxes.push(box.x+box.width/2,box.y+box.height/2,box.width/2,box.height/2);
    }
    gl.uniform1i(loc.scene,0);gl.uniform2f(loc.size,width,height);gl.uniform1f(loc.dpr,dpr);
    gl.uniform4fv(loc['bounds[0]'],boxes);gl.uniform1i(loc.count,boxes.length/4);
    const begin=performance.now();
    function frame(now){
      if(ticket!==revision)return;
      const t=Math.max(0,(now-begin)/950);
      if(t>=1){stop();return;}
      const lens=[];
      for(const surface of surfaces){
        const box=surface.getBoundingClientRect();
        lens.push(box.x+box.width/2,box.y+box.height/2,box.width/2,box.height/2);
      }
      gl.uniform4fv(loc['lenses[0]'],lens);
      gl.uniform1f(loc.time,t);gl.drawArrays(gl.TRIANGLES,0,3);
      animation=requestAnimationFrame(frame);
    }
    frame(begin);
  }
  return {start,stop};
})();
