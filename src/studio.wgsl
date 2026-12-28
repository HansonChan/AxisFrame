struct Uniforms { m:mat4x4<f32>, eye:vec4<f32>, dims:vec4<f32>, lens:vec4<f32> }
@group(0) @binding(0) var<uniform> camera:Uniforms;
struct Out {
 @builtin(position) clip:vec4<f32>,
 @location(0) world:vec3<f32>,
 @location(1) norm:vec3<f32>,
 @location(2) paint:vec4<f32>,
 @location(3) @interpolate(linear) bary:vec3<f32>
}
@vertex fn vs(@builtin(vertex_index) i:u32,@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec4<f32>)-> Out {
 var o:Out; o.world=p; o.norm=n; o.paint=c;
 o.bary=vec3(0.);o.bary[i%3u]=1.;
 o.clip=camera.m*vec4(p,1.0);return o;
}
fn hash(p:vec2<f32>)->f32{
 let a=fract(vec3(p.xyx)*0.1031);
 let b=a+dot(a,a.yzx+33.33);
 return fract((b.x+b.y)*b.z);
}
fn noise(p:vec2<f32>)->f32{
 let a=floor(p);let t=fract(p);let u=t*t*(3.0-2.0*t);
 return mix(mix(hash(a),hash(a+vec2(1.,0.)),u.x),mix(hash(a+vec2(0.,1.)),hash(a+vec2(1.,1.)),u.x),u.y);
}
@fragment fn fs(in:Out)->@location(0) vec4<f32>{
 let p=in.world;let n=normalize(in.norm);var e=camera.eye.xyz;
 if(camera.lens.w>0.){e=normalize(e-(p-camera.lens.xyz)*camera.lens.w);}
 let dims=camera.dims.xy;let typ=round(in.paint.w);
 let post=length(abs(p.xz)-(dims-36.0));
 let grid=abs(fract(p.xz/50.+0.5)-0.5)/max(fwidth(p.xz/50.),vec2(0.0001));
 let width=max(fwidth(in.bary),vec3(0.00001));
 if(camera.dims.z<0.){
    let dist=in.bary/width;
    if(min(min(dist.x,dist.y),dist.z)>0.65){discard;}
    let ink=select(vec3(0.1,0.14,0.18),vec3(0.86,0.92,1.),camera.eye.w>0.);
    return vec4(select(ink,vec3(0.27,0.85,0.08),typ==5.||typ==6.||typ==8.),1.);
 }
 if(typ==3.0){
    let q=max(abs(p.xz-vec2(20.,-12.))-dims*0.77,vec2(0.));
    let shadow=0.125*exp(-dot(q,q)/18000.)+0.21*exp(-post*post/520.);
    let fade=1.-smoothstep(0.45,1.65,length(p.xz)/max(dims.x*2.,camera.dims.z));
    let lines=(1.-smoothstep(0.0,1.,min(grid.x,grid.y)))*0.085*camera.eye.w*fade;
    return vec4(vec3(0.941,0.949,0.96)-shadow-lines,1.);
 }
 let l=normalize(vec3(-0.45,0.83,0.35));
 let light=0.77+0.13*n.y+0.21*max(dot(n,l),0.)+0.08*n.z;
 var c=in.paint.xyz*light;
 if(typ==1.0 || typ==5.0){
    let r=reflect(-e,n);
    let band=sin(atan2(r.z,r.x)*3.0+0.5);
    let strip=pow(max(band,0.),9.0)+0.45*pow(max(-band,0.),12.);
    let sheen=pow(max(0.0,cos(6.0*r.y-2.0*r.x)),10.);
    let env=0.51+0.23*band+0.22*n.y+0.11*n.z-0.16*n.x;
    c=in.paint.rgb*clamp(env,0.22,0.96)+strip*0.38+0.12*sheen;
    if(typ==5.){c=mix(c,vec3(0.44,0.96,0.14),0.61);}
 }else if(typ>=2.0){
    if(typ==2. || typ==6.){
        let uv=vec2(p.x*0.008,p.z*0.18+p.y*0.34);
        let bend=noise(uv*vec2(0.55,0.15))*3.;
        let v=uv+vec2(0.,bend);
        c*=0.94+0.084*noise(v)+0.04*noise(v*2.5);
        if(abs(n.y)<0.1){c*=0.97+0.046*sin(p.y*2.4);}
    }
    if(typ==2. || typ==6.){c*=1.-0.19*exp(-post*post/740.);}
    if(typ>=7.){
        if(dot(n,e)<0.){discard;}
        let edge=pow(1.-abs(dot(n,e)),3.); c=mix(c,vec3(1.),edge*0.6);
    }
    if(typ==6.||typ==8.){c=mix(c,vec3(0.45,0.92,0.18),select(0.85,0.14,abs(n.y)>0.9));}
 }
 if(typ>=7.){
    let rim=pow(1.-clamp(abs(dot(n,e)),0.,1.),2.);
    let opacity=select(0.32,0.62,in.paint.r<0.5 || in.paint.g<0.6);
    return vec4(c,min(0.9,opacity+0.48*rim));
 }
 return vec4(c,1.);
}
