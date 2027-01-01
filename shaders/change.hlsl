// Draws the moments between backgrounds: bars of glass that fall until they are towers of the city,
// and the roofs of the city that swell until they are the wave. Compile it with build.sh.
// It uses the bars of drift.hlsl and the blocks of city.hlsl, and the first rows of its buffer are
// those of drift.hlsl, except that the time in R.z is the one of the city.
// The bars, the lights and q live in front of the camera, with y down; the city in its own world,
// with y up. M: where the camera looks and is, in the city. M[0].w: time of the fog of Deriva, and
// M[3].w: first row of blocks. Q: width of the view, extra fog, how much of the sky has come, and
// how far the change is, from 0 to 1. K: for each bar, how much the fog of the city covers it and
// how much it is already a tower. I: where each bar lands, and seconds since then. Grow: for each
// cell, how far it has come out of the ground, and how solid it is.
#define CHANGE
cbuffer Moment : register(b0) { float4 R, C, O, S, B[48], T[40], L[5], P[12], M[4], Q, K[12], I[12]; };
Texture2D<float2> Grow : register(t2);
#define HAZE_TIME M[0].w
#define ROW M[3].w
/* lift: how much of the block is still under the ground. solid: how much of it there is. */
static float lift=0.0,solid=1.0;
#define RAISED(y) (y+lift)
#define FIRST first>39.0&&solid>0.5
static float3 Haze=float3(0.0,0.0,0.0);
#include "drift.hlsl"
#include "city.hlsl"

float4 sceneAt(float2 uv){
  float2 q=(uv-0.5)*float2(R.x/R.y,1.0)*Q.x;
  float3 eye=float3(C.x,C.y,0.0),look=normalize(float3(q+C.zw,1.0));
  float3 d=M[0].xyz*look.x+M[1].xyz*look.y+M[2].xyz*look.z+1e-5;
  float3 o=M[3].xyz+M[0].xyz*eye.x+M[1].xyz*eye.y;
  Haze=Q.w<1.0?haze(look):float3(0.0,0.0,0.0);
  float3 sky=Q.w>0.0?lerp(Haze,air(d),Q.z):Haze;
  Haze=sky;

  /* The bars: the nearest one, and the one behind it. */
  float t1=1e5,t2=1e5,a1=0.0,a2=0.0,depth=30.0,seen=0.0;float3 g1=float3(0.0,0.0,0.0),g2=float3(0.0,0.0,0.0);
  int id=-1,id2=-1;
  if(Q.w<1.0){
    float3 lp,ld,lp2,ld2;
    t1=trace(eye,look,-1,id,lp,ld);
    if(id>=0){
      float3 p=eye+look*t1;depth=p.z;seen=P[id].x;
      g1=glass(id,eye,look,p,lp+ld*t1,ld);
      float far=trace(p,look,id,id2,lp2,ld2);
      if(id2>=0){
        float3 p2=p+look*far;t2=t1+far;
        g2=glass(id2,p,look,p2,lp2+ld2*far,ld2);
        float v2=veilAt(p2.z);
        a2=lerp(v2,smoothstep(1.0,4.6,p2.z),K[id2].x)*P[id2].x*(1.0-K[id2].y);
        g1=lerp(g1,lerp(Haze,g2,v2)*float3(0.55,0.80,0.88)+g1*0.45,0.6*v2*P[id2].x*(1.0-K[id2].y));
        g2=lerp(g2,fogColor(d,t2),fogAt(o+d*t2,t2)*K[id2].x);
      }
      g1=lerp(g1,fogColor(d,t1),fogAt(o+d*t1,t1)*K[id].x);
      a1=lerp(veilAt(depth),smoothstep(1.0,4.6,depth),K[id].x)*seen*(1.0-K[id].y);
    }
  }

  float3 sum=float3(0.0,0.0,0.0),back=sky;float left=1.0,first=40.0;
  if(Q.w>0.0){
    float reach=detail==0?36.0:(detail==1?26.0:20.0),tg=d.y<0.0?-o.y/d.y:1e5,end=min(tg,reach);
    /* The ground hides what has gone into it, as far as the fog lets us see the ground. */
    float hide=exp(-tg*tg*Q.y);
    if(t1>tg)a1*=1.0-hide;
    if(t2>tg)a2*=1.0-hide;
    float2 cell=floor(o.xz),st=sign(d.xz),inv=1.0/abs(d.xz);
    float2 next=(st*(cell-o.xz)+0.5+0.5*st)*inv;
    float3 m=1.0/d;float in_=0.0;int most=detail==0?54:(detail==1?36:27);
    for(int i=0;i<most;i++){
      if(in_>=t1&&a1>0.0){sum+=left*a1*g1;left*=1.0-a1;if(first>39.0&&a1>0.3)first=t1;a1=0.0;}
      if(in_>=t2&&a2>0.0){sum+=left*a2*g2;left*=1.0-a2;a2=0.0;}
      float go=min(next.x,next.y);
      float2 at=cell+float2(0.0,ROW);
      float n=hash(at+0.5),n2=hash(at+19.3),side=abs(cell.x-0.5);
      float2 grown=Grow.Load(int3(int2(at)&63,0));
      if(n>0.17&&grown.x>0.004&&grown.y>0.004){
        float zone=noise(at*0.16+9.0),tall=smoothstep(3.0,8.0,side)*smoothstep(0.42,0.75,zone);
        float whole=0.16+1.30*n*n*(0.45+zone)+tall*(0.6+3.1*n2*n),top=whole*grown.x;
        lift=whole-top;solid=grown.y;
        if(min(o.y+d.y*in_,o.y+d.y*go)<top){
          float2 half_=float2(0.23+0.18*n2,0.23+0.18*hash(at+41.7));
          float2 c=cell+0.5;
          bool step_=n2>0.48&&whole>0.55;
          float base=step_?max(whole*(0.50+0.25*hash(at+63.0))-lift,0.0):top;
          float3 lowMid=float3(c.x,base*0.5,c.y),lowH=float3(half_.x,base*0.5,half_.y);
          if(step_){
            float2 small=half_*float2(0.62,0.70),off=(half_-small)*(float2(hash(at+8.8),hash(at+3.3))*2.0-1.0)*0.8;
            float3 mid=float3(c.x+off.x,(base+top)*0.5,c.y+off.y),h=float3(small.x,(top-base)*0.5,small.y);
            if(d.y>0.0&&base>0.0)block(o,d,m,at,lowMid,lowH,top,n,end,sum,left,first);
            block(o,d,m,at,mid,h,top,n,end,sum,left,first);
            if(d.y<=0.0&&base>0.0)block(o,d,m,at,lowMid,lowH,top,n,end,sum,left,first);
          }else block(o,d,m,at,lowMid,lowH,top,n,end,sum,left,first);
          if(left<0.05)break;
        }
      }
      if(go>end)break;
      in_=go;
      if(next.x<next.y){cell.x+=st.x;next.x+=inv.x;}else{cell.y+=st.y;next.y+=inv.y;}
    }
    if(tg<60.0&&left>=0.05){
      float3 w=o+d*tg;w.y=0.0;
      float3 c=float3(0.0010,0.0100,0.0180)*lerp(1.0,0.5,O.y);
      c+=air(float3(d.x,-d.y*0.4,d.z))*pow(abs(1.0-abs(d.y)),4.0)*0.5;
      float r=traffic(w.xz,0.0009+tg*tg*0.00003),fog=fogAt(w,tg);
      c+=float3(0.20,1.10,1.35)*r*1.9+float3(1.0,1.2,1.2)*r*r*1.2;
      /* Each landing sends a ring of light through the ground. */
      if(Q.w<1.0)for(int i=0;i<12;i++)if(I[i].z>0.0&&I[i].z<3.0){
        float x=length(w.xz-I[i].xy)-0.3-I[i].z*2.3,y=1.0-I[i].z/3.0;
        c+=float3(0.10,0.62,0.80)*(exp(-x*x*40.0)+0.25*exp(-abs(x)*3.0)*step(x,0.0))*y*y;
      }
      back=lerp(c,fogColor(d,tg),fog);
      back+=float3(0.020,0.170,0.230)*r*fog*exp(-tg*0.05);
      back=lerp(Haze,back,exp(-tg*tg*Q.y));
      if(first>39.0)first=tg;
    }
  }
  /* Bars with nothing of the city before them. */
  if(a1>0.0){sum+=left*a1*g1;left*=1.0-a1;}
  if(a2>0.0){sum+=left*a2*g2;left*=1.0-a2;}
  float3 c=sum+left*back;

  /* Lights and their wakes. */
  float cover=id>=0?lerp(veilAt(depth),1.0,K[id].x)*seen*(1.0-K[id].y):0.0;
  if(Q.w<1.0)for(int i=0;i<LIGHTS;i++){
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
      if(z>depth)s*=1.0-0.75*cover;
      glow=max(glow,s);
    }
    c+=(float3(0.10,0.62,0.85)*glow*0.55+float3(0.75,1.0,1.0)*sq(glow)*0.30)*L[i].w;
  }

  float blur=id>=0?clamp(abs(1.0/depth-1.0/8.5)*5.2,0.10*coarse(),1.0):0.22;
  if(depth>8.5)blur=lerp(0.40,blur,seen);
  blur=lerp(0.22,blur,clamp(cover*40.0,0.0,1.0));
  return float4(min(c,float3(6.0,6.0,6.0)),lerp(blur,clamp(abs(1.0/first-1.0/7.0)*2.2,0.05,0.50),Q.w));
}

/* Two looks per pixel smooth the thin lines. */
float4 ChangeScenePS(float4 p : SV_Position) : SV_Target {
  float2 uv=p.xy/S.xy,h=0.5/R.xy;
  return 0.5*(sceneAt(uv+h*float2(1.0,0.4))+sceneAt(uv-h*float2(1.0,0.4)));
}
float4 ChangeSceneLightPS(float4 p : SV_Position) : SV_Target { detail=1; return sceneAt(p.xy/S.xy); }
float4 ChangeSceneLeastPS(float4 p : SV_Position) : SV_Target { detail=2; return sceneAt(p.xy/S.xy); }
