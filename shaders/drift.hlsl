// Draws Deriva: a slow fall through fog between bars of glass. Compile it with build.sh.
// uv goes from the top left corner. In R: width, height, time and grain. C: camera. O: fade, and how much of
// the blur is missing.
// S.xy: size of the target. B: four rows per bar, centre + light and three axes + half sizes.
// T: wakes of the lights, on screen. L: lights + strength. P: how far each bar has taken shape
// and the square of its radius.
// change.hlsl also uses what is not inside of #ifndef CHANGE, and tunnel.hlsl only the void.
#ifndef CHANGE
cbuffer Moment : register(b0) { float4 R, C, O, S, B[48], T[40], L[5], P[12]; };
#define HAZE_TIME R.z
#endif
Texture2D A : register(t0);
Texture2D D : register(t1);
SamplerState smooth_clamp : register(s0);
#define TEX(t,uv) t.SampleLevel(smooth_clamp,uv,0)
#define BARS 12
#define LIGHTS 5
#define TRAIL 8

float sq(float x){return x*x;}
float hash(float2 p){float3 q=frac(float3(p.x,p.y,p.x)*0.1031);q+=dot(q,q.yzx+33.33);return frac((q.x+q.y)*q.z);}
float noise(float2 p){
  float2 i=floor(p),f=frac(p);f=f*f*(3.0-2.0*f);
  return lerp(lerp(hash(i),hash(i+float2(1,0)),f.x),lerp(hash(i+float2(0,1)),hash(i+float2(1,1)),f.x),f.y);
}

/* The void: a pale haze ahead, petrol blue around it. */
float3 haze(float3 d){
  float t=HAZE_TIME;
  float2 q=d.xy/(abs(d.z)+0.6);
  float r=dot(q-float2(0.10,-0.06),q-float2(0.10,-0.06));
  float f=noise(q*2.3+float2(t*0.021,-t*0.013))*0.65+noise(q*5.1-float2(t*0.017,t*0.024))*0.35;
  float ahead=smoothstep(-0.2,0.7,d.z);
  float3 c=lerp(float3(0.0008,0.0085,0.0140),float3(0.0025,0.0520,0.1020),exp(-r*4.2)*ahead);
  c+=float3(0.030,0.170,0.255)*exp(-r*15.0)*ahead*(0.5+0.8*f);
  /* Soft light on the walls of the shaft, rising past as we fall. */
  float k=length(q)+0.02,far=1.0/k;
  float a=atan2(q.y,q.x)+0.12*sin(t*0.05);
  float panel=smoothstep(0.35,1.0,cos(a*7.0+0.6))*smoothstep(-0.35,0.95,sin(far*3.1+t*0.42));
  c+=float3(0.006,0.085,0.150)*panel*exp(-far*0.40)*smoothstep(0.10,0.50,k)*ahead;
  c*=0.55+0.85*f;
  /* A breath of violet, as on the lid of the console. */
  c+=float3(0.020,0.016,0.060)*exp(-sq(q.x-0.55)*5.0-sq(q.y+0.25)*4.0)*ahead;
  return c;
}

#ifndef TUNNEL
/* What glass sees: the void plus fluorescent panels that are never in view. */
float3 studio(float3 d,float3 p){
  float3 c=haze(d);
  float2 a=d.xz/(abs(d.y)+0.25);
  float up=smoothstep(0.10,0.45,abs(d.y));
  float w=smoothstep(0.62,0.50,abs(abs(a.x)-0.95))*smoothstep(1.15,0.95,abs(a.y-0.35));
  c+=float3(0.36,0.86,1.00)*w*up*(d.y<0.0?1.5:0.5);
  float2 b=d.yz/(abs(d.x)+0.25);
  c+=float3(0.16,0.42,0.72)*smoothstep(0.30,0.10,abs(b.x))*smoothstep(1.6,0.6,abs(b.y))*smoothstep(0.2,0.7,abs(d.x))*0.7;
  for(int i=0;i<LIGHTS;i++){
    float3 l=L[i].xyz-p;
    float k=max(dot(d,l)/length(l),0.0);
    c+=float3(0.35,0.90,1.00)*(pow(k,90.0)*3.0+pow(k,14.0)*0.30)*L[i].w;
  }
  return c;
}

/* Nearest bar hit after skipping one. Returns the distance, or 1e5. */
float trace(float3 o,float3 d,int skip,out int id,out float3 lo,out float3 ld){
  float best=1e5;id=-1;lo=o;ld=d;
  for(int i=0;i<BARS;i++){
    if(i==skip||P[i].x<0.004)continue;
    float3 e=o-B[i*4].xyz;
    /* Most rays miss the sphere around the bar. */
    float along=dot(e,d);
    if(along*along<dot(e,e)-P[i].y)continue;
    float3 u=B[i*4+1].xyz,v=B[i*4+2].xyz,w=B[i*4+3].xyz;
    float3 h=float3(B[i*4+1].w,B[i*4+2].w,B[i*4+3].w);
    float3 q=float3(dot(e,u),dot(e,v),dot(e,w)),g=float3(dot(d,u),dot(d,v),dot(d,w));
    g+=float3(1e-5,1e-5,1e-5);
    float3 m=1.0/g,n=m*q,k=abs(m)*h,a=-n-k,b=-n+k;
    float s=max(max(a.x,a.y),a.z),f=min(min(b.x,b.y),b.z);
    if(s<f&&s>0.02&&s<best){best=s;id=i;lo=q;ld=g;}
  }
  return best;
}

/* From 1 to 2 when the scene is small, so that the thin lines do not break into dots. */
float coarse(){return clamp(720.0/S.y,1.0,2.0);}

float3 sizeOf(int i){return float3(B[i*4+1].w,B[i*4+2].w,B[i*4+3].w);}
float3 toWorld(int i,float3 v){return B[i*4+1].xyz*v.x+B[i*4+2].xyz*v.y+B[i*4+3].xyz*v.z;}

/* Face normal that rolls over near the edges, so they catch the light. Also how close the edge is. */
float3 bevel(float3 p,float3 h,float w,out float edge){
  float3 g=h-abs(p);
  float3 k=smoothstep(float3(w,w,w),float3(0.0,0.0,0.0),g);
  edge=max(max(min(k.x,k.y),min(k.y,k.z)),min(k.x,k.z));
  float3 n=k*k+float3(1e-4,1e-4,1e-4);
  return normalize(n*sign(p));
}

float3 glass(int id,float3 o,float3 d,float3 p,float3 lp,float3 ld){
  float3 h=sizeOf(id);
  float e,e2;
  float wide=0.050+p.z*0.0075*coarse();
  float3 n=bevel(lp,h,wide,e);
  float f=0.035+0.965*pow(1.0-clamp(-dot(n,ld),0.0,1.0),5.0);
  float3 r=refract(ld,n,0.70);
  float3 m=1.0/(r+float3(1e-5,1e-5,1e-5)),b=-m*lp+abs(m)*h;
  float s=max(min(min(b.x,b.y),b.z),0.0);
  float3 x=lp+r*s;
  float3 n2=-bevel(x,h,wide,e2);
  /* Each colour leaves the glass at a slightly different angle. */
  float3 r1=refract(r,n2,1.40),r2=refract(r,n2,1.42),r3=refract(r,n2,1.445),back=reflect(r,n2);
  if(dot(r1,r1)<0.1)r1=back;
  if(dot(r2,r2)<0.1)r2=back;
  if(dot(r3,r3)<0.1)r3=back;
  float3 c=float3(studio(toWorld(id,r1),p).x,studio(toWorld(id,r2),p).y,studio(toWorld(id,r3),p).z);  c*=exp(-float3(1.30,0.34,0.20)*s*0.8);
  float3 up=reflect(d,toWorld(id,n));
  c=lerp(c,studio(up,p),f);
  /* The edges shine only where they face the panels above. */
  float facing=sq(clamp(0.5-0.5*toWorld(id,n).y+0.25*toWorld(id,n).x,0.0,1.0));
  c+=float3(0.10,0.44,0.58)*(e*facing*1.1+e2*0.07);
  /* Light that enters the bar and stays in it. */
  float near=0.0;
  for(int i=0;i<LIGHTS;i++){float3 l=L[i].xyz-p;near+=L[i].w/(0.6+dot(l,l)*1.6);}
  c+=float3(0.06,0.42,0.56)*near*(0.35+e+0.5*e2);
  c.x=min(c.x,c.y*0.52);c.z=max(c.z,c.y*1.02); /* Never warm. */
  c+=float3(0.42,1.05,1.20)*B[id*4].w*(0.55+0.9*e+0.4*e2+0.5*s);
  return c;
}

/* Fog far away, and nothing left just before the bar reaches us. */
float veilAt(float z){return exp(-sq(z*0.072))*smoothstep(1.0,4.6,z);}
#endif

#ifndef CHANGE
/* Colour, and in alpha how much to blur. */
float4 sceneAt(float2 uv){
  float2 q=(uv-0.5)*float2(R.x/R.y,1.0)*1.24*clamp(1.25*R.y/R.x,1.0,1.9);
  float3 o=float3(C.x,C.y,0.0),d=normalize(float3(q+C.zw,1.0));
  float3 bg=haze(d),c=bg;
  int id,id2;float3 lp,ld,lp2,ld2;
  float t=trace(o,d,-1,id,lp,ld),depth=30.0,veil=0.0,seen=0.0;
  if(id>=0){
    float3 p=o+d*t;depth=p.z;seen=P[id].x;
    float3 g=glass(id,o,d,p,lp+ld*t,ld);
    /* Another bar behind this one: seen through the glass, and plainly while this one is still faint. */
    float t2=trace(p,d,id,id2,lp2,ld2);
    if(id2>=0){
      float3 p2=p+d*t2;
      float3 g2=glass(id2,p,d,p2,lp2+ld2*t2,ld2);
      float v2=veilAt(p2.z)*P[id2].x;
      c=lerp(bg,g2,v2);
      g=lerp(g,c*float3(0.55,0.80,0.88)+g*0.45,0.6*v2);
    }
    veil=veilAt(depth)*seen;
    c=lerp(c,g,veil);
  }  /* Lights and their wakes. */
  for(int i=0;i<LIGHTS;i++){
    float glow=0.0;
    for(int j=0;j<TRAIL-1;j++){
      float4 a=T[i*TRAIL+j],b=T[i*TRAIL+j+1];
      float2 pa=q-a.xy,ba=b.xy-a.xy;
      float k=clamp(dot(pa,ba)/(dot(ba,ba)+1e-6),0.0,1.0);
      float w=lerp(a.w,b.w,k),x=length(pa-ba*k);
      float fade=1.0-(float(j)+k)/float(TRAIL-1);
      float z=lerp(a.z,b.z,k);
      float s=sq(fade)*w*w/(x*x+w*w*0.35);
      s*=smoothstep(0.45,0.0,x)*exp(-z*0.055);
      if(z>depth)s*=1.0-0.75*veil;
      glow=max(glow,s);
    }
    c+=(float3(0.10,0.62,0.85)*glow*0.55+float3(0.75,1.0,1.0)*sq(glow)*0.30)*L[i].w;
  }
  float blur=id>=0?clamp(abs(1.0/depth-1.0/8.5)*5.2,0.10*coarse(),1.0):0.22;
  /* A bar takes shape out of a blur. */
  if(depth>8.5)blur=lerp(0.40,blur,seen);
  return float4(min(c,float3(6.0,6.0,6.0)),lerp(0.22,blur,clamp(veil*40.0,0.0,1.0))*(1.0-O.y));
}

/* Two looks per pixel smooth the thin lines inside the glass. */
float4 passScene(float2 uv){
  float2 h=0.5/R.xy;
  return 0.5*(sceneAt(uv+h*float2(1.0,0.4))+sceneAt(uv-h*float2(1.0,0.4)));
}

/* Depth of field. */
float4 passLens(float2 uv,int taps){
  float4 c=TEX(A,uv);
  float2 px=float2(R.y/R.x,1.0)*0.030;
  float own=c.w,most=own;
  /* How far the blur of the neighbours reaches. */
  float turn=hash(uv*R.xy*0.5)*0.785;
  for(int j=0;j<16;j++){
    float r=j<8?0.40:0.82,a=float(j)*0.7854+(j<8?0.4:0.0)+turn;
    float o=TEX(A,uv+float2(cos(a),sin(a))*r*px).w;
    most=max(most,min(o,smoothstep(r-0.25,r+0.1,o)));
  }
  /* Wide blurs need a different pattern in each pixel, or they show steps. The grain hides it. */
  float spin=hash(uv*R.xy*0.5+17.0)*6.2832*smoothstep(0.25,0.55,most);
  float3 sum=c.xyz;float total=1.0;
  for(int i=1;i<taps;i++){
    float r=sqrt(float(i)/float(taps))*most,a=float(i)*2.39996+spin;
    float4 s=TEX(A,uv+float2(cos(a),sin(a))*r*px);
    float reach=max(s.w,lerp(min(own,s.w+0.25),own,smoothstep(0.40,0.55,own)));
    float w=smoothstep(r-0.12,r+0.10,reach);
    /* Beside something very near, what is behind counts too, so the edge melts. */
    if(s.w<own+0.1)w=max(w,smoothstep(0.10,0.40,most-own));
    sum+=s.xyz*w;total+=w;
  }
  return float4(sum/total,1.0);
}

float4 passBloom(float2 uv,float2 dir){
  float3 c=float3(0,0,0);float total=0.0;
  for(int i=-7;i<=7;i++){
    float w=exp(-sq(float(i))/18.0);
    c+=TEX(A,uv+dir*float(i)).xyz*w;total+=w;
  }
  return float4(c/total,1.0);
}

float4 passFinal(float2 uv,float2 pixel){
  float2 p=uv-0.5;
  float r=dot(p,p);
  float2 shift=p*r*0.010;
  float3 c=float3(TEX(A,uv+shift).x,TEX(A,uv).y,TEX(A,uv-shift).z);
  float3 b=TEX(D,uv).xyz;
  c=lerp(c,b,0.16)+b*0.20;
  c*=1.0-r*1.05;
  c=1.0-exp(-c*1.55);
  c=pow(max(c,float3(0,0,0)),float3(0.4545,0.4545,0.4545));
  /* Shadows lean to teal, as in a cross-processed print. */
  c+=float3(-0.012,0.016,0.020)*(1.0-c);
  float s=max(1.0,floor(R.y/1080.0+0.5));
  float2 g=floor(pixel/s)+float2(R.w*37.0,R.w*17.0);
  float grain=hash(g)+hash(g+float2(71.3,19.7))-1.0;
  float lum=dot(c,float3(0.3,0.5,0.2));
  c+=grain*(0.055-0.030*lum)*0.9;
  return float4(c*O.x,1.0);
}

float4 DriftVS(uint i : SV_VertexID) : SV_Position { return float4(i == 2 ? 3 : -1, i == 1 ? 3 : -1, 0, 1); }
float4 DriftScenePS(float4 p : SV_Position) : SV_Target { return passScene(p.xy / S.xy); }
float4 DriftSceneLightPS(float4 p : SV_Position) : SV_Target { return sceneAt(p.xy / S.xy); }
float4 DriftLensPS(float4 p : SV_Position) : SV_Target { return passLens(p.xy / S.xy, 34); }
float4 DriftLensLightPS(float4 p : SV_Position) : SV_Target { return passLens(p.xy / S.xy, 18); }
float4 DriftBloomXPS(float4 p : SV_Position) : SV_Target { return passBloom(p.xy / S.xy, float2(1.3 / S.x, 0)); }
float4 DriftBloomYPS(float4 p : SV_Position) : SV_Target { return passBloom(p.xy / S.xy, float2(0, 1.3 / S.y)); }
float4 DriftFinalPS(float4 p : SV_Position) : SV_Target { return passFinal(p.xy / S.xy, p.xy); }
#endif
