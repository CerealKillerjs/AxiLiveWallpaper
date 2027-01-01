// Draws the tunnel, the inside of the wave: three sheets of silk around us, and twelve threads of
// light on the middle one. Compile it with build.sh.
// In R: width, height, time and grain. C: where the camera is and where it leans, as in drift.hlsl.
// O: fade, how much silk there is, and how much the threads sway. S.xy: size of the target.
// U[0]: how the tunnel bends (x and y by z squared, and by z cubed). U[1]: how far we have gone (0 to
// 96, where everything repeats), turn, where the ring of light is, and how strong.
// The time repeats after 4000 seconds, and everything here fits in it a whole number of times.
#define CHANGE
#define TUNNEL
cbuffer Moment : register(b0) { float4 R, C, O, S, U[2]; };
#define HAZE_TIME R.z
#include "drift.hlsl"
#define STEP 0.0654498 /* A whole turn every 96. */

float wide(){return 1.24*clamp(1.25*R.y/R.x,1.0,1.9);}
float2 middle(float z){return z*z*(U[0].xy+z*U[0].zw)-C.xy;}
float2 lean(float z){return z*(2.0*U[0].xy+3.0*z*U[0].zw);}

/* Waves in the silk, which close around the tunnel: how they slope along it and around it. */
float2 slope(float a,float s,float k){
  float x=3.0*STEP*s+2.0*a+k*2.1,y=7.0*STEP*s-3.0*a+k*1.3+0.1507964*R.z,z=17.0*STEP*s+5.0*a+k*4.0;
  return float2(0.62*3.0*STEP*cos(x)+0.34*7.0*STEP*cos(y)+0.13*17.0*STEP*cos(z),0.62*2.0*cos(x)-0.34*3.0*cos(y)+0.13*5.0*cos(z));
}

/* Goes on from z to where this look first meets the sheet of radius r. No step can go through it, as
   each one counts on the tunnel bending as much as it can. */
float meet(float2 q,float r,float z){
  for(int i=0;i<12;i++){
    float left=max(r-length(q*z-middle(z)),0.0),c=length(q-lean(z))+0.002,b=length(U[0].xy)+4.0*z*length(U[0].zw)+1e-5;
    z=min(z+1.9*left/(c+sqrt(c*c+4.0*b*left)),80.0);
  }
  return z;
}

/* One sheet of radius r, met at z. clear: 0 where we see it edge on, as where the tunnel bends out of
   sight. */
float3 silk(float2 q,float r,float k,inout float z,out float a,out float s,out float clear){
  float2 v,c;float l,g;
  for(int i=0;i<3;i++){v=q*z-middle(z);c=q-lean(z);l=length(v)+1e-4;g=dot(v/l,c);z=clamp(z+clamp((r-l)/max(g,0.06),-0.5,0.5),0.3,80.0);}
  v=q*z-middle(z);l=length(v)+1e-4;c=q-lean(z);
  clear=smoothstep(0.08,0.60,dot(v/l,c)/(length(c)+1e-4));
  float2 n=v/l;a=atan2(-v.x,v.y)+U[1].y;s=z+U[1].x;
  float2 w=slope(a,s,k);
  float3 face=float3(n+float2(-n.y,n.x)*w.y/r,-dot(n,lean(z))+w.x);
  float f=1.0-abs(dot(face,float3(q,1.0)))/(length(face)*length(float3(q,1.0)));
  /* Fine lines that gather and part, as in the ribbon. None is ever thinner than a pixel. */
  float x=a*9.5493+2.6*sin(STEP*s+2.0*a+k)+1.2*sin(3.0*STEP*s-3.0*a+2.0*k),id=floor(x+0.5);x-=id;id-=60.0*floor(id/60.0);
  float w1=max(0.020,z*wide()/S.y*1.4*9.5493/r),h=hash(float2(id,k*7.0+3.0));
  float fine=exp(-x*x/(w1*w1))*h*h*(0.5+0.5*sin((2.0+floor(h*4.0))*STEP*s+h*40.0))*1.5*min(1.0,0.020/w1+0.25);
  float fold=0.5+0.5*sin(STEP*s*2.0+a*2.0+k*2.0+R.z*0.0706858);
  float glow=sq(sq(f))*(0.25+0.75*fold);
  /* The crest of each fold catches the light, with a clear edge, and fades to one side only. */
  float turn=2.0*a+STEP*3.0*s+k*2.1+0.6*sin(3.0*a-STEP*2.0*s+R.z*0.0502655),side=frac(turn*0.1591549-0.25);
  float crest=(0.75*exp(-side*9.0)+0.55*exp(-side*70.0))*smoothstep(0.0,0.0025+z*0.0005,side);
  return float3(0.014,0.125,0.185)*glow*(0.35+1.5*crest)+float3(0.020,0.120,0.160)*crest*(0.35+0.65*f)*0.55+float3(0.060,0.300,0.380)*fine*(0.10+0.90*fold*fold)+float3(0.030,0.022,0.070)*glow*smoothstep(0.1,0.9,sin(a+1.0));
}

float4 sceneAt(float2 uv){
  float2 q=(uv-0.5)*float2(R.x/R.y,1.0)*wide()+C.zw;
  /* Where this look meets each sheet. */
  float near=meet(q,3.1,0.5),z=meet(q,4.0,near),far=meet(q,5.2,z);
  float2 end=26.0*(U[0].xy+26.0*U[0].zw);
  float3 c=haze(normalize(float3(q-end*0.8,1.0)))*lerp(1.0,0.62,O.y);
  /* The light at the end, which we never reach. */
  float away=dot(q-end,q-end);
  c+=(float3(0.022,0.150,0.205)*exp(-away*15.0)+float3(0.030,0.100,0.115)*exp(-away*90.0))*O.y;
  float a,s,clear,veil;
  [branch] if(O.y>0.0){
    float3 back=silk(q,5.2,2.0,far,a,s,clear);
    c+=back*clear*exp(-far*far*0.0036)*smoothstep(1.0,7.0,far)*0.8*O.y;
  }
  float3 mid=silk(q,4.0,0.0,z,a,s,clear);
  veil=clear*exp(-z*z*0.0038)*smoothstep(0.8,5.5,z);
  float ring=exp(-sq((z-U[1].z)*0.30))*U[1].w;
  c=c*(1.0-0.16*veil*O.y)+(mid*veil*(1.0+3.0*ring)+float3(0.010,0.085,0.120)*ring*veil)*O.y;
  /* The threads sway a little, each in its own way. */
  float t=a*1.9098593,id=floor(t+0.5),light=0.0,w=max(0.016,z*wide()/S.y*1.3);
  for(int i=-1;i<=1;i++){
    float k=id+float(i);k-=12.0*floor(k/12.0);
    float h=hash(float2(k,5.0)),sway=(0.24*sin(2.0*STEP*s+k*1.9)+0.03*sin(5.0*STEP*s+k*4.1))*O.z;
    float x=(t-id-float(i)-sway)*2.0944;
    /* Lights that come towards us along it. */
    float run=frac(s*3.0/96.0+R.z*(0.0300+0.0025*floor(h*12.0))+h*9.0),run2=frac(run+0.43);
    float shine=0.26+1.5*pow(1.0-run,9.0)*smoothstep(0.0,0.025,run)+0.5*pow(1.0-run2,22.0)*smoothstep(0.0,0.02,run2)+0.9*ring;
    light+=(exp(-x*x/(w*w))+0.035*exp(-x*x/(w*w*40.0)))*shine*(0.55+0.45*h);
  }
  c+=(float3(0.16,0.78,0.95)*light+float3(0.70,0.85,0.85)*light*light*0.55)*veil*0.9;
  [branch] if(O.y>0.0){
    float3 front=silk(q,3.1,4.0,near,a,s,clear);
    veil=clear*exp(-near*near*0.0055)*smoothstep(1.2,5.0,near)*O.y;
    c=c*(1.0-0.10*veil)+front*veil*0.7;
  }
  return float4(min(c,float3(6.0,6.0,6.0)),1.0);
}

/* As in drift.hlsl, but sharp: hardly any glow, and little grain. */
float4 passFinal(float2 uv,float2 pixel){
  float2 p=uv-0.5;
  float r=dot(p,p);
  float3 c=TEX(A,uv).xyz+TEX(D,uv).xyz*0.07;
  c*=1.0-r*1.05;
  c=1.0-exp(-c*1.55);
  c=pow(max(c,float3(0,0,0)),float3(0.4545,0.4545,0.4545));
  c+=float3(-0.012,0.016,0.020)*(1.0-c);
  float s=max(1.0,floor(R.y/1080.0+0.5));
  float2 g=floor(pixel/s)+float2(R.w*37.0,R.w*17.0);
  float grain=hash(g)+hash(g+float2(71.3,19.7))-1.0;
  c+=grain*(0.055-0.030*dot(c,float3(0.3,0.5,0.2)))*0.35;
  return float4(c*O.x,1.0);
}

float4 TunnelScenePS(float4 p : SV_Position) : SV_Target { return sceneAt(p.xy / S.xy); }
float4 TunnelFinalPS(float4 p : SV_Position) : SV_Target { return passFinal(p.xy / S.xy, p.xy); }