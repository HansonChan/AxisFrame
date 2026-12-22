// Silhouettes and depth breaks from the visible MSAA surface. This pass
// never enters the part geometry or the manufacturing export.
struct Uniforms { m:mat4x4<f32>, eye:vec4<f32>, dims:vec4<f32> }
@group(0) @binding(0) var<uniform> camera:Uniforms;
@group(0) @binding(1) var z:texture_depth_multisampled_2d;
@vertex fn screen(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32>{
    let p=array<vec2<f32>,3>(vec2(-1.,-1.),vec2(3.,-1.),vec2(-1.,3.));
    return vec4(p[i],0.,1.);
}
fn depth(p:vec2<i32>)->f32{
    return textureLoad(z,clamp(p,vec2(0),vec2<i32>(textureDimensions(z))-vec2(1)),0);
}
@fragment fn outline(@builtin(position) position:vec4<f32>)->@location(0) vec4<f32>{
    let p=vec2<i32>(position.xy);
    let c=depth(p);
    let dx=vec2<i32>(1,0);
    let dy=vec2<i32>(0,1);
    let bend=max(abs(depth(p+dx)+depth(p-dx)-2.*c),abs(depth(p+dy)+depth(p-dy)-2.*c));
    let threshold=select(0.000024,0.004*max(0.0002,1.-c),camera.dims.w>0.);
    let tone=mix(vec3(0.05,0.09,0.13),vec3(0.94,0.97,0.99),camera.eye.w);
    let opacity=smoothstep(threshold,threshold*3.,bend)*select(0.24,0.43,c==1.);
    return vec4(tone,opacity);
}
