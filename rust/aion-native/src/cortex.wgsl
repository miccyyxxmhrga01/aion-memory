struct Camera {
    // viewport, world scale, zoom
    view: vec4f,
    rotation: vec4f,
    pan_time: vec4f,
    body_pull: vec4f,
    origin: vec4f,
    lag: vec4f,
    colors: array<vec4f, 8>,
    lit: array<vec4u, 16>,
}
@group(0) @binding(0) var<uniform> cam: Camera;

struct Segment {
    @location(0) a: vec3f,
    @location(1) b: vec3f,
    @location(2) style: vec4f,
}
struct Vertex {
    @builtin(position) pos: vec4f,
    @location(0) rgb: vec3f,
}

// Keep the deformation in sync with Projector::project for pointer picking.
fn camera_space(p: vec3f) -> vec3f {
    let r = cam.rotation;
    let f = clamp((p.y + 220.) / 455., 0., 1.);
    let x = r.y*p.x + r.x*p.z;
    let z = r.y*p.z - r.x*p.x;
    let wave = f*sin(1.25*cam.pan_time.z - p.y*.009 + p.x*.002);
    let pitch = vec2f((p.y+286.)*(r.w-1.)-z*r.z, z*(r.w-1.)+(p.y+286.)*r.z);
    let xy = vec2f(x,p.y+pitch.x*(1.-f)+cam.pan_time.w) + vec2f(11.,4.)*wave + f*cam.lag.xy;
    let depth = z+pitch.y*(1.-f);
    let d = p-cam.origin.xyz;
    let offset = mix(cam.body_pull.xy, cam.body_pull.zw, exp(-dot(d,d)/52000.));
    return vec3f(xy + offset*(1750.-depth)/(1750.*cam.view.z), depth);
}

fn clip(p: vec3f) -> vec4f {
    let w = 1750.-p.z;
    let xy = p.xy*(1750.*cam.view.z*cam.view.w)+cam.pan_time.xy*w;
    // Right-handed perspective with near/far planes at 800 and 2800.
    return vec4f(xy*vec2f(2.,-2.)/cam.view.xy, 1.4*(w-800.), w);
}

@vertex fn vs(s: Segment, @builtin(vertex_index) id: u32) -> Vertex {
    let a = camera_space(s.a);
    let b = camera_space(s.b);
    let t = u32(s.style.w);
    let hot = (cam.lit[t/128u][(t/32u)%4u] & (1u << (t%32u))) != 0u;
    let p = select(a,b,(id&1u)==1u);
    let facing = clamp(.52+p.z/352.,0.,1.);
    let intensity = select(.22+.66*facing, 1., hot);
    let base = clamp(cam.view.z*.72,.40,.68);
    let width = base*s.style.x*select(1.,1.4,hot);
    var color = cam.colors[u32(s.style.z)].rgb * intensity;
    // Subdue the surrounding weave so the active nerve remains visible.
    color *= 1.-.48*cam.lag.w;
    var pos = clip(p);
    if s.style.y < 0. {
        // Six-sided emissive tubes. The alternating vertices form a closed strip.
        let tangent = normalize(b-a+vec3f(.00001,0.,0.));
        let axis = select(vec3f(0.,0.,1.),vec3f(0.,1.,0.),abs(tangent.z)>.95);
        let u = normalize(cross(tangent,axis));
        let angle = f32(id/2u)*1.04719755;
        let normal = cos(angle)*u + sin(angle)*cross(tangent,u);
        var radius = .58*width/cam.view.z;
        if s.style.y <= -2. {
            let distance = -s.style.y-2.;
            let phase = fract(cam.lag.z*.5-distance/420.);
            let pulse = select(0.,1.-smoothstep(0.,.15,min(phase,1.-phase)),cam.lag.z>=0.);
            radius = max(radius, (.95+.7*pulse)/cam.view.z);
            color = mix(vec3f(.12,.86,.95),vec3f(1.,1.,1.),pulse);
        }
        pos = clip(p+normal*radius);
        let light = max(dot(normal,vec3f(-.38,-.52,.76)),0.);
        color *= .73+.42*light;
    } else if s.style.x == 0. {
        // Sparse junction glints, slightly forward of the tube surface.
        let corner = vec2f(f32(id%2u),f32(id/2u))*2.-1.;
        let size = clamp(cam.view.z*1.8,.86,1.65);
        pos = clip(p+vec3f(0.,0.,1.5));
        pos = vec4f(pos.xy+corner*size*pos.w/cam.view.xy,pos.zw);
        color *= s.style.y;
    } else {
        // Translucent filaments retain subpixel coverage at every zoom level.
        let ca = clip(a);
        let cb = clip(b);
        let dir = normalize((cb.xy/cb.w-ca.xy/ca.w)*cam.view.xy+vec2f(.00001,0.));
        let pixels = width*cam.view.w*1750./pos.w;
        let span = max(.82,pixels);
        pos = vec4f(pos.xy + vec2f(-dir.y,dir.x)*select(-1.,1.,id>=2u)*span*pos.w/cam.view.xy, pos.zw);
        color *= s.style.y*pixels/span;
    }
    return Vertex(pos,color);
}

@fragment fn fs(v: Vertex) -> @location(0) vec4f {
    return vec4f(v.rgb,1.);
}
