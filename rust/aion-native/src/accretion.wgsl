struct View {
    frame: vec4f,   // viewport, focal scale, time
    center: vec4f,  // local origin, dissolve, eye distance
    right: vec4f,
    down: vec4f,
    towards: vec4f,
}
@group(0) @binding(0) var<uniform> v: View;
@group(0) @binding(1) var field: texture_3d<f32>;
@group(0) @binding(2) var linear: sampler;

fn noise(p:vec3f)->f32 {
    return textureSampleLevel(field,linear,p/64.,0.).r;
}
fn fbm(p:vec3f)->f32 {
    return noise(p)*0.54+noise(2.11*p)*0.26+noise(4.31*p)*0.14+noise(p*9.53)*0.06;
}
fn square(a:f32)->f32 {return a*a;}
fn corner(i:u32)->vec2f {return vec2f(f32(i&1u),f32(i>>1u))*2.-1.;}
fn depth(t:f32)->f32 {return clamp(t/16.,0.,1.);}
struct Screen {
    @builtin(position) pos:vec4f,
    @location(0) uv:vec2f,
}
@vertex fn rays(@builtin(vertex_index) i:u32)->Screen {
    let c=corner(i);
    return Screen(vec4f(c.x,-c.y,0.,1.),((c*0.5+0.5)*v.frame.xy-v.center.xy)/v.frame.z);
}

// Spiral shear grows toward the hot inner edge. Cylindrical coordinates keep
// the turbulence continuous across the angular seam and fixed to the disk.
fn plasma(p:vec3f)->vec3f {
    let r=max(length(p.xz),0.02);
    let a=atan2(p.z,p.x)-v.frame.w*0.079/(r+0.19);
    let winding=a-5.2*log(r);
    let f=vec3f(cos(winding),sin(winding),r*29.);
    let warp=(fbm(f*vec3f(1.7,1.7,0.38))-0.5);
    let u=r+warp*0.055*r;
    let band=vec3f(f.xy*2.4,u*68.);
    let spiral=pow(0.5+0.5*cos(winding*13.+warp*6.),3.);
    let ridges=fbm(band)+0.12*spiral+0.12*noise(band*vec3f(3.,3.,6.));
    let lace=pow(max(ridges*1.51,0.),4.);
    let rings=0.5+0.5*cos(194.*u+4.*sin(6.*winding)+warp*7.);
    let gap=smoothstep(0.264,0.292,r);
    let heat=exp(-max(0.,r-0.325)*4.9);
    let light=(0.14+lace*(0.68+0.68*rings)+0.42*spiral)*heat;
    let edge=exp(-abs(r-0.296)*129.);
    let tail=exp(-max(0.,r-0.33)*1.85);
    let energy=vec3f(1.21,0.81,0.5)*light+vec3f(1.05,0.74,0.46)*edge
        +vec3f(0.335,0.121,0.053)*tail*(0.31+0.92*lace);
    return energy*gap;
}

// Integrate a turbulent outer cloud bank towards the viewer. A second
// density sample along the light path casts shadows inside each billow.
fn clouds(eye:vec3f,dir:vec3f,stop:f32,base:vec3f)->vec3f {
    let up=select(-1.,1.,eye.y>0.);
    let slope=-dir.y*up;
    if slope<0.001 {return base;}
    let mid=abs(eye.y)/slope;
    let start=max(0.25,mid-0.51/slope);
    let end=min(stop,mid+0.35/slope);
    if end<start {return base;}
    let step=(end-start)/30.;
    let jitter=fract(52.982*fract(dot(floor(dir.xy*1900.),vec2f(0.0671,0.00584))));
    var trans=1.;
    var color=vec3f(0.);
    for(var k=0;k<30;k++){
        let dist=start+step*(f32(k)+0.4+0.19*jitter);
        let p=eye+dist*dir;
        let r=length(p.xz);
        if r<1.22 || r>5.1 {continue;}
        let h=abs(p.y+0.038*up);
        let front=smoothstep(-0.4,1.8,v.center.w-dist);
        let q=p*vec3f(3.1,4.2,3.1)+vec3f(0.012*v.frame.w,0.,0.);
        let curl=vec3f(noise(q+vec3f(7.1)),noise(q+vec3f(19.7)),noise(q+vec3f(4.8)))-vec3f(0.5);
        let plume=q+0.58*curl;
        let low=noise(plume*0.61);
        let shape=0.087+0.52*(low-0.49)-h+0.035*front;
        if shape< -0.19 {continue;}
        let n=fbm(plume*1.88);
        let density=smoothstep(0.,0.19,shape+0.49*(n-0.5))*smoothstep(1.22,2.53,r);
        let opacity=(1.-exp(-density*step*15.))*(1.-smoothstep(3.7,5.1,r));
        let light=noise(plume*1.88-0.78*normalize(p));
        let shade=smoothstep(0.04,0.5,n-light+0.12-shape*0.83);
        let lit=mix(vec3f(0.19,0.21,0.246),vec3f(0.066,0.071,0.115),front)
            +shade*vec3f(0.77,0.51,0.316)*(0.13+0.87*front)*(0.3+low);
        color+=trans*opacity*lit*(0.56+n*0.65);
        trans*=1.-opacity;
        if trans<0.02 {break;}
    }
    return mix(base,base*trans+color,smoothstep(0.001,0.082,slope)*smoothstep(0.06,0.61,abs(eye.y)));
}

struct Volume {
    @location(0) rgb: vec4f,
    @builtin(frag_depth) z:f32,
}
@fragment fn gas(in:Screen)->Volume {
    let eye=v.towards.xyz*v.center.w;
    let dir=normalize(in.uv.x*v.right.xyz+in.uv.y*v.down.xyz-eye);
    let dist=-dot(eye,dir);
    let near=eye+dir*dist;
    let up=select(-1.,1.,eye.y>0.);
    let axis=near.y*up;
    let impact=length(near);
    let axial=abs(dot(near.xz,normalize(vec2f(eye.z,-eye.x))));
    let sky=fbm(near*2.1+vec3f(0.,0.,v.frame.w*0.006));
    var c=vec3f(0.046,0.017,0.033)+vec3f(0.066,0.037,0.047)*sky;
    c+=vec3f(0.18,0.19,0.22)*exp(-square((axis-0.64)*2.45))*(sky+0.34);
    var z=16.;
    // Intersect the ray with a foreshortened oblate shadow and the
    // emitting plane. The foreground of the disk crosses the near limb.
    let inv=vec3f(1./0.28,1./0.137,1./0.28);
    let o=eye*inv;
    let d=dir*inv;
    let t=-dot(o,d)/dot(d,d);
    let q=length(o+t*d);
    var core=16.;
    if q<1. {core=t-sqrt((1.-q*q)/dot(d,d));}
    let plane=-eye.y/select(dir.y,0.0001,abs(dir.y)<0.0001);
    let p=eye+dir*plane;
    let r=length(p.xz);
    if core<16. {
        c=vec3f(0.047,0.014,0.009)+vec3f(0.18,0.087,0.042)*pow(q,3.);
        z=core;
    }
    if plane>0. && plane<core && r>0.26 && r<4. {
        c*=1.-0.68*smoothstep(0.26,0.34,r)*(1.-smoothstep(0.47,1.7,r));
        c+=plasma(p);
        if r<0.58 && r>0.29 {z=plane+0.044;}
    }
    // Soft emission from gas above and below the plane.
    let thick=max(0.04,abs(dir.y));
    let midpoint=clamp(plane,dist-1.9,dist+1.9);
    let delta=min(0.36,0.051/thick);
    for(var j=-2;j<=2;j++){
        let len=midpoint+f32(j)*delta;
        let s=eye+dir*len;
        let rad=length(s.xz);
        if len>core || rad<0.27 {continue;}
        let fall=exp(-square(s.y/(0.035+0.059*rad))-2.23*(rad-0.27));
        c+=vec3f(0.22,0.114,0.056)*fall*(0.22+noise(s*28.));
    }
    let beacon=exp(-square(axial*8.4)-square((axis-0.15)*6.));
    let glow=exp(-abs(q-1.)*27.)*smoothstep(-0.02,0.12,axis);
    let beam=exp(-square(axial/(0.036+abs(axis)*0.041)))*smoothstep(0.09,0.26,axis)*exp(-axis*1.5);
    c+=vec3f(1.2,0.83,0.48)*(glow*(0.19+beacon)+0.29*beacon)
       +vec3f(0.43,0.201,0.068)*beam;
    c=clouds(eye,dir,min(z,12.),c)+vec3f(0.29,0.168,0.08)*beam;
    c+=vec3f(0.28,0.157,0.091)*exp(-impact*2.36)
       +vec3f(0.41,0.29,0.19)*exp(-axial*4.4-abs(axis-0.19)*4.7);
    c*=1.-0.55*smoothstep(0.65,2.4,impact);
    c=clamp(c,vec3f(0.),vec3f(1.));
    return Volume(vec4f(c,1.)*v.center.z,depth(z));
}

struct Dust {
    @builtin(position) pos:vec4f,
    @location(0) offset:vec2f,
    @location(1) color:vec3f,
}
@vertex fn grain(@builtin(vertex_index) i:u32,@location(0) data:vec4f)->Dust {
    let r=data.x;
    let a=data.y+v.frame.w*0.079/(r+0.19);
    let p=vec3f(r*cos(a),data.z,r*sin(a));
    let z=dot(v.towards.xyz,p);
    let scale=v.frame.z/(1.-z/v.center.w);
    let center=v.center.xy+scale*vec2f(dot(p,v.right.xyz),dot(p,v.down.xyz));
    let c=corner(i);
    let size=(0.0021+0.0077*pow(data.w,7.))*(1.+max(z,0.)*0.47);
    let screen=center+c*max(1.5,scale*size);
    let ndc=screen/v.frame.xy*2.-1.;
    let energy=(0.10+pow(data.w,4.)*1.07)*(1.-smoothstep(0.74,2.25,r)*0.86);
    let tint=mix(vec3f(1.,0.41,0.12),vec3f(1.,0.88,0.62),data.w*data.w);
    let t=length(v.towards.xyz*v.center.w-p);
    return Dust(vec4f(ndc.x,-ndc.y,depth(t),1.),c,tint*energy*v.center.z);
}
@fragment fn spark(in:Dust)->@location(0) vec4f {
    let d=dot(in.offset,in.offset);
    return vec4f(in.color*(exp(-14.*d)+0.18*exp(-3.6*d)),0.);
}
