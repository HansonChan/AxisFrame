struct Ground {
    horizontal: vec4f, // inverse projection column, pixels per point
    vertical: vec4f,   // column, light ink on dark backgrounds
    offset: vec4f,     // column, camera distance (zero for orthographic)
}
@group(0) @binding(0) var<uniform> ground: Ground;
struct Sample {
    @builtin(position) clip: vec4f,
    @location(0) projected: vec3f,
}
@vertex fn screen(@builtin(vertex_index) i:u32) -> Sample {
    let uv = array<vec2f,3>(vec2f(-1.,-1.),vec2f(3.,-1.),vec2f(-1.,3.))[i];
    let hit = ground.horizontal.xyz*uv.x + ground.vertical.xyz*uv.y + ground.offset.xyz;
    return Sample(vec4f(uv,0.,1.),hit);
}

fn lines(world:vec2f, pixel:vec2f, spacing:f32, width:f32) -> f32 {
    let dist = abs(fract(world/spacing+0.5)-0.5)*spacing/pixel;
    return 1.-smoothstep(max(0.,width-0.52),width+0.52,min(dist.x,dist.y));
}

@fragment fn floor_grid(s:Sample) -> @location(0) vec4f {
    let inv_w = s.projected.z;
    let world = s.projected.xy / max(inv_w,1e-10);
    let pixel = max(fwidth(world),vec2f(1e-6));
    let density = ground.horizontal.w;
    // Blend adjacent grids anchored at the same origin. Every fifth line
    // becomes a major line, then a minor line at the next zoom level.
    let level = log(max(pixel.x,pixel.y)*density*14.)/log(5.);
    let step = pow(5.,floor(level));
    let blend = smoothstep(0.,1.,fract(level));
    let ink = ground.vertical.w;
    let width = max(0.48,0.39*density);
    let fine = lines(world,pixel,step,width);
    let mid = lines(world,pixel,step*5.,width+0.08);
    let coarse = lines(world,pixel,step*25.,width+0.16);
    let strength = max(fine*0.46*(1.-blend),max(mid*(1.-0.54*blend),coarse));
    // The floor ends at the horizon. Reject points behind the camera.
    let fade = select(1.,smoothstep(0.,0.10,inv_w*ground.offset.w),ground.offset.w>0.);
    return vec4f(vec3f(ink),strength*mix(0.125,0.21,ink)*fade);
}
